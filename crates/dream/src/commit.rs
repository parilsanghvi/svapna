//! The one commit point of a run (D1 C3 to C7).

use serde::Serialize;
use serde_json::{Map, Value};
use svapna_memory::{Change as FileChange, CommitId, MemoryError, Moved, WriteInputs};
use svapna_store::RunId;

use crate::Current;
use crate::change::Change;
use crate::desk::Desk;
use crate::error::DreamError;
use crate::files::{Dir, Step, object, versioned};
use crate::folder::{EndReason, NOTE, NOTE_CAP, Outcome, RESULT, Stage, outcome_bytes};
use crate::items::{ITEMS_CAP, Plan, unreadable};
use crate::recover::{SHORT_WALK, Verdict};
use crate::run::Run;
#[cfg(feature = "test-support")]
use crate::state::State;
use crate::text;

/// What a run changes in memory's files.
pub struct MemoryChanges {
    /// The files.
    pub changes: Vec<FileChange>,
    /// What memory's check needs besides them.
    pub inputs: WriteInputs,
}

/// Everything one run wants (C4 step 2).
#[derive(Default)]
pub struct Night {
    /// The changes of dream state, in order.
    pub changes: Vec<Change>,
    /// The changes of memory, if any.
    pub memory: Option<MemoryChanges>,
    /// The note's fields, if there is something to say.
    pub note: Option<Map<String, Value>>,
}

/// How a commit ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Committed {
    /// Everything is in place.
    Applied,
    /// There was nothing to change and nothing to say; the run has ended.
    Empty,
}

#[derive(Serialize)]
struct Note<'a> {
    #[serde(with = "text")]
    run: RunId,
    #[serde(flatten)]
    fields: &'a Map<String, Value>,
}

impl Run {
    /// As a night's commit, with a test's own `build` (test-only).
    /// # Errors
    /// As for [`Run::commit_night`].
    #[cfg(feature = "test-support")]
    pub fn commit(
        &self,
        base: CommitId,
        build: impl FnOnce(&State) -> Result<Night, MemoryError>,
    ) -> Result<Committed, DreamError> {
        self.commit_with(base, |now| build(now.state))
    }

    /// Makes the run happen as one step: `build` sees the state as it is now, calls no model, and its memory changes count from `base` (C4).
    /// # Errors
    /// Any [`DreamError`] but `Busy` and `NotAllowed`; after every one but `Unapplied` and `Ended` nothing has happened and the run is still open.
    pub(crate) fn commit_with(
        &self,
        base: CommitId,
        build: impl FnOnce(&Current<'_>) -> Result<Night, MemoryError>,
    ) -> Result<Committed, DreamError> {
        self.permit
            .0
            .call("commit", |desk| desk.commit(&self.id, base, build))
    }
}

impl Desk<'_> {
    fn commit(
        &mut self,
        run: &RunId,
        base: CommitId,
        build: impl FnOnce(&Current<'_>) -> Result<Night, MemoryError>,
    ) -> Result<Committed, DreamError> {
        self.settled()?;
        let meta = self.still_open(run)?;
        // The night may have read what the user has deleted since.
        if self.shared.has_marks() {
            return Err(DreamError::ChatGone);
        }
        self.memory_ok()?;
        // The run's own commit would end the walk to what the user did meanwhile.
        self.catch_up(SHORT_WALK)?;
        let night = self.seen(build)??;
        self.shared.disk.step(&Step::Built);
        let dir = Dir::Run(run.clone());
        if night.changes.is_empty() && night.memory.is_none() && night.note.is_none() {
            self.folders.delete(&dir, NOTE)?;
            self.end_run(meta, EndReason::Empty)?;
            return Ok(Committed::Empty);
        }
        let at = self.now();
        let plan = self.plan(night.changes.clone(), (run.as_str(), &at))?;
        let note = night.note.map(|note| self.note_bytes(run, &note));
        let note = note.transpose()?;
        let outcome = Outcome {
            run: run.clone(),
            base,
            memory: night.memory.is_some(),
            at,
            changes: night.changes,
        };
        let bytes = outcome_bytes(&self.folders, &outcome)?;
        match note {
            Some(note) => self.folders.write(&dir, NOTE, &note)?,
            None => self.folders.delete(&dir, NOTE)?,
        }
        self.shared.disk.step(&Step::Checked);
        match night.memory {
            Some(memory) => self.commit_with_memory(&outcome, &bytes, &memory)?,
            None => self.commit_alone(&outcome, &bytes)?,
        }
        tracing::info!(%run, memory = outcome.memory, "a dream run was committed");
        self.finish_commit(run, plan, &outcome.at)?;
        Ok(Committed::Applied)
    }

    fn note_bytes(&self, run: &RunId, fields: &Map<String, Value>) -> Result<Vec<u8>, DreamError> {
        if ["v", "run"].iter().any(|name| fields.contains_key(*name)) {
            return Err(DreamError::InvalidChange {
                detail: "the note has a field of the file's own".to_owned(),
            });
        }
        let path = self.folders.path(&Dir::Run(run.clone()), NOTE);
        let run = run.clone();
        let bytes = versioned(&path, &Note { run, fields })?;
        if bytes.len() as u64 > NOTE_CAP {
            return Err(DreamError::TooLarge { path });
        }
        object(&path, &bytes).map_err(|_| unreadable())?;
        Ok(bytes)
    }

    fn finish_commit(&mut self, run: &RunId, plan: Plan, at: &str) -> Result<(), DreamError> {
        self.carry_out(plan, run.as_str(), at, Some(run))
            .map_err(|error| {
                tracing::warn!(%run, %error, "a dream run is only partly applied");
                self.leave_in_doubt(run)
            })
    }

    /// Writes `result.json`; whatever the write reported, the whole file in its place counts (C6).
    fn place(&self, run: &RunId, bytes: &[u8]) -> Result<(), DreamError> {
        let dir = Dir::Run(run.clone());
        let Err(error) = self.folders.write(&dir, RESULT, bytes) else {
            return Ok(());
        };
        match self.folders.read(&dir, RESULT, ITEMS_CAP) {
            Ok(Some((found, _))) if found == bytes => Ok(()),
            Ok(None) => Err(error),
            _ => Err(DreamError::Unapplied {
                run: Some(run.clone()),
            }),
        }
    }

    /// Takes the note of a run that didn't happen away; one that stays is replaced by the next commit.
    fn forget_note(&self, run: &RunId) {
        if let Err(error) = self.folders.delete(&Dir::Run(run.clone()), NOTE) {
            tracing::warn!(%run, %error, "the note of a run that didn't happen is left for later");
        }
    }

    /// What a failed [`Desk::place`] means for the run.
    fn not_placed(&mut self, run: &RunId, error: DreamError) -> DreamError {
        if matches!(error, DreamError::Unapplied { .. }) {
            return self.leave_in_doubt(run);
        }
        self.forget_note(run);
        error
    }

    /// The commit point is the appearance of `result.json`, while memory is held at `base` (C4 step 5).
    fn commit_alone(&mut self, outcome: &Outcome, bytes: &[u8]) -> Result<(), DreamError> {
        let run = &outcome.run;
        let placed = self
            .shared
            .memory
            .at_live(outcome.base, || self.place(run, bytes));
        match placed {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(self.not_placed(run, error)),
            Err(error) => {
                self.forget_note(run);
                Err(DreamError::Memory(error))
            }
        }
    }

    /// The commit point is memory's own commit (C4 step 5, C6).
    fn commit_with_memory(
        &mut self,
        outcome: &Outcome,
        bytes: &[u8],
        memory: &MemoryChanges,
    ) -> Result<(), DreamError> {
        let run = &outcome.run;
        self.place(run, bytes)
            .map_err(|error| self.not_placed(run, error))?;
        let repo = &self.shared.memory;
        let written = repo.write_run(&memory.changes, outcome.base, &memory.inputs, run);
        let Err(failed) = written else {
            return Ok(());
        };
        let verdict = if failed.moved == Moved::No && !repo.has_pending() {
            Verdict::DidNot
        } else {
            self.decide(outcome, SHORT_WALK)
        };
        match verdict {
            Verdict::Happened => Ok(()),
            Verdict::Wait(why) => {
                tracing::warn!(%run, ?why, error = %failed.error, "nobody can say yet whether a dream run happened");
                Err(self.leave_in_doubt(run))
            }
            Verdict::DidNot => {
                self.held()?
                    .set_stage(run, Stage::InDoubt(Box::new(outcome.clone())));
                if self.reopen(run).is_err() {
                    return Err(self.leave_in_doubt(run));
                }
                Err(DreamError::Memory(failed.error))
            }
        }
    }
}
