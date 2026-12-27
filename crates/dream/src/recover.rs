//! Finding out whether a run in doubt happened, and finishing or reopening it (D1 X).

use std::time::{Duration, Instant};

use svapna_memory::{StateName, Unclear};
use svapna_store::RunId;

use crate::DreamState;
use crate::change::ItemStore;
use crate::desk::{Desk, bad_result, trusted};
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Step};
use crate::folder::{APPLIED, META, NOTE, Outcome, RESULT, Stage};
use crate::items::scope_of;
use crate::ledger::SNAPSHOT;

/// How long the walk through memory's commits may take at start.
const LONG_WALK: Duration = Duration::from_secs(30);

/// The same in a call somebody waits for.
pub(crate) const SHORT_WALK: Duration = Duration::from_secs(5);

/// Why a run in doubt has to wait (X3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// Memory is unavailable.
    MemoryUnavailable,
    /// Memory was changed outside svapna, and the run's commit may lie under that change.
    MemoryHeld,
    /// Memory hasn't finished its last change.
    MemoryPending,
    /// Memory has no trusted commit to look from.
    NoTrustedCommit,
    /// Memory's commits can't be read right now.
    ReadFailed,
}

/// What `recover` found (I).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovery {
    /// Nothing was in doubt.
    Nothing,
    /// This run had happened, and is in place now.
    Applied {
        /// The run.
        run: RunId,
    },
    /// This run hadn't happened; it is open again, with its answers.
    Reopened {
        /// The run.
        run: RunId,
    },
    /// It can't be told yet; nothing was changed.
    Waiting {
        /// The run; none for a fresh start that was cut short (SF2).
        run: Option<RunId>,
        /// Why.
        why: Wait,
    },
}

/// Whether a run in doubt happened (X2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Happened,
    DidNot,
    Wait(Wait),
}

impl DreamState {
    /// Reads everything afresh, finishes what a cut left, and settles every run in doubt that can be settled (X).
    /// # Errors
    /// `Unavailable`, `Io`, or `Unapplied` for a run that happened and can't be applied yet.
    pub fn recover(&self) -> Result<Recovery, DreamError> {
        self.shared.call("recover", |desk| {
            *desk.held = None;
            desk.held()?;
            let mut found = Recovery::Nothing;
            for one in desk.settle(LONG_WALK, true)? {
                found = match (found, one) {
                    (_, waiting @ Recovery::Waiting { .. }) => waiting,
                    (reopened @ Recovery::Reopened { .. }, Recovery::Applied { .. }) => reopened,
                    (_, newer) => newer,
                };
            }
            if !matches!(found, Recovery::Waiting { .. })
                && let Err(error) = desk.catch_up(LONG_WALK)
            {
                tracing::warn!(%error, "what follows from the user's commits is left for later");
            }
            tracing::info!(?found, "dream state was recovered");
            Ok(found)
        })
    }
}

impl Desk<'_> {
    /// Settles what is in doubt, or refuses while that can't be done (X4).
    pub(crate) fn settled(&mut self) -> Result<(), DreamError> {
        match self.settle(SHORT_WALK, false)?.pop() {
            Some(Recovery::Waiting { run, .. }) => Err(DreamError::Unapplied { run }),
            _ => Ok(()),
        }
    }

    /// Finishes a cut fresh start, then settles the runs in doubt, oldest first, up to the first that must wait (X3, X6).
    fn settle(&mut self, walk: Duration, clean: bool) -> Result<Vec<Recovery>, DreamError> {
        if let Some(time) = self.held()?.owed {
            let status = self.shared.memory.status();
            let Ok(base) = trusted(&status) else {
                let why = match status.state {
                    StateName::Unavailable => Wait::MemoryUnavailable,
                    StateName::Held => Wait::MemoryHeld,
                    StateName::Ok => Wait::NoTrustedCommit,
                };
                return Ok(vec![Recovery::Waiting { run: None, why }]);
            };
            self.write_fresh_line(time, base)?;
        }
        if clean {
            self.clean()?;
        }
        let mut done = Vec::new();
        while let Some(run) = self.held()?.in_doubt().cloned() {
            let Some(Stage::InDoubt(outcome)) = self.held()?.runs.get(&run).map(|f| &f.stage)
            else {
                break;
            };
            let outcome = outcome.as_ref().clone();
            match self.decide(&outcome, walk) {
                Verdict::Happened => {
                    self.shared.disk.step(&Step::Decided(run.clone()));
                    self.apply_again(outcome)?;
                    done.push(Recovery::Applied { run });
                }
                Verdict::DidNot => {
                    self.reopen(&run)?;
                    tracing::info!(%run, "a dream run that didn't happen is open again");
                    done.push(Recovery::Reopened { run });
                }
                Verdict::Wait(why) => {
                    let run = Some(run);
                    done.push(Recovery::Waiting { run, why });
                    break;
                }
            }
        }
        Ok(done)
    }

    /// Asks memory whether the run's commit is there; a "no" counts only if nothing was unfinished before or after the walk (X2).
    pub(crate) fn decide(&self, outcome: &Outcome, walk: Duration) -> Verdict {
        if !outcome.memory {
            return Verdict::Happened;
        }
        if let Some(why @ (Wait::MemoryUnavailable | Wait::MemoryPending)) = self.unsure() {
            return Verdict::Wait(why);
        }
        let reader = self.shared.memory.reader();
        let found = reader.find_run(&outcome.run, outcome.base, Instant::now() + walk);
        let odd = match found {
            Ok(Some(_)) => return Verdict::Happened,
            Ok(None) => None,
            Err(Unclear::NoTrusted) => return Verdict::Wait(Wait::NoTrustedCommit),
            Err(Unclear::NotNow(error)) => {
                tracing::warn!(run = %outcome.run, %error, "memory's commits can't be read now");
                return Verdict::Wait(Wait::ReadFailed);
            }
            Err(odd) => Some(odd),
        };
        if let Some(why) = self.unsure() {
            return Verdict::Wait(why);
        }
        if let Some(odd) = odd {
            tracing::warn!(run = %outcome.run, reason = %odd, "a dream run counts as not happened");
        }
        Verdict::DidNot
    }

    /// Why a "no" wouldn't count now.
    fn unsure(&self) -> Option<Wait> {
        let memory = &self.shared.memory;
        match memory.status().state {
            StateName::Unavailable => Some(Wait::MemoryUnavailable),
            StateName::Held => Some(Wait::MemoryHeld),
            StateName::Ok => memory.has_pending().then_some(Wait::MemoryPending),
        }
    }

    /// Applies a run that happened, from its first step (C5).
    fn apply_again(&mut self, outcome: Outcome) -> Result<(), DreamError> {
        let Outcome {
            run, at, changes, ..
        } = outcome;
        let plan = self.plan(changes, (run.as_str(), &at));
        let plan = plan.map_err(|error| bad_result(&self.folders, &run, error))?;
        self.carry_out(plan, run.as_str(), &at, Some(&run))
            .map_err(|error| {
                tracing::warn!(%run, %error, "a dream run is only partly applied");
                self.leave_in_doubt(&run)
            })
    }

    /// Puts a run that didn't happen back: `result.json` first, so its note never goes missing while it is in doubt (C6).
    pub(crate) fn reopen(&mut self, run: &RunId) -> Result<(), DreamError> {
        let dir = Dir::Run(run.clone());
        self.folders.delete(&dir, RESULT)?;
        let held = self.held()?;
        held.set_stage(run, Stage::Open);
        if let Some(folder) = held.runs.get_mut(run) {
            folder.leftover = false;
        }
        self.publish();
        if let Err(error) = self.folders.delete(&dir, NOTE) {
            tracing::warn!(%run, %error, "the note of a run that didn't happen is left for later");
        }
        Ok(())
    }

    /// Deletes what cuts and old fresh starts left; what can't be deleted now stays for the next time (F2, R3, C5, SF6).
    fn clean(&mut self) -> Result<(), DreamError> {
        self.folders.sweep(&Dir::Dreams, |name| name == SNAPSHOT)?;
        for store in [ItemStore::Candidates, ItemStore::Pending] {
            self.folders
                .sweep(&Dir::Items(store), |name| scope_of(name).is_some())?;
        }
        let runs = self.held()?.runs.iter();
        let temps: Vec<_> = runs
            .filter(|(_, folder)| folder.temps)
            .map(|(run, _)| run.clone())
            .collect();
        for run in temps {
            self.folders.sweep(&Dir::Run(run), |name| {
                [META, NOTE, RESULT, APPLIED].contains(&name)
            })?;
        }
        if let Err(error) = self.clear_cut() {
            tracing::warn!(%error, "the folder of a cut run is left for later");
        }
        self.drop_leftovers();
        if let Err(error) = self.drop_set_aside(self.time()) {
            tracing::warn!(%error, "an old set-aside folder is left for later");
        }
        Ok(())
    }

    /// Deletes the `result.json` an applied run still has (C5).
    pub(crate) fn drop_leftovers(&mut self) {
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        for (run, folder) in &mut held.runs {
            if !folder.leftover || !matches!(folder.stage, Stage::Done(_)) {
                continue;
            }
            match folders.delete(&Dir::Run(run.clone()), RESULT) {
                Ok(()) => folder.leftover = false,
                Err(error) => {
                    tracing::warn!(%run, %error, "an applied run's result.json is left for later");
                }
            }
        }
    }
}

/// Whether a fresh start may answer this reason (SF1).
pub(crate) fn has_way_out(reason: &Reason) -> bool {
    matches!(reason, Reason::Damaged { .. } | Reason::NewerFormat { .. })
}
