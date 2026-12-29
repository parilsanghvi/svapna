//! What a night gathers for the scores and for the lines about its tasks, right after the labels (V2.5 D7 I, D8 RE1).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant, SystemTime};

use svapna_memory::{CommitId, Date};
use svapna_store::{RunId, Store, parse_rfc3339};

use super::facts::{Facts, TaskUse};
use super::history::{Moment, TaskMemory, moments, used};
use super::read::{Had, Wanted, read};
use crate::change::{Change, Event, UNKNOWN};
use crate::error::DreamError;
use crate::helping::{Recorder, short_hash, with_records};
use crate::labels::{Evidence, Facts as Chats, Heard, with_finals};
use crate::ledger::Ledger;
use crate::reading::Read;
use crate::state::LedgerState;
use crate::{Current, DreamState};

/// How long following one task's memory back to its last dream may take.
const FOLLOW: Duration = Duration::from_secs(30);

/// What a night knows once the chats are read.
#[derive(Clone, Copy)]
pub struct Labelling<'a> {
    /// Dream state, as it was when the night began.
    pub state: &'a LedgerState,
    /// The chats' records.
    pub chats: &'a Chats,
    /// What git says.
    pub evidence: &'a Evidence,
    /// What the user said.
    pub heard: &'a Heard,
    /// What reading gave.
    pub read: &'a Read,
    /// The lines about what was read.
    pub events: &'a [Change],
    /// The day of the night.
    pub today: &'a Date,
    /// The id of the model that decides.
    pub model: &'a str,
}

impl DreamState {
    /// The labels that are due, each with the line about its task, and what the scores are worked out from. Blocking.
    /// # Errors
    /// Dream state or memory can't be read now.
    pub fn label_night(
        &self,
        store: &Store,
        night: Labelling<'_>,
    ) -> Result<(Vec<Change>, Facts), DreamError> {
        let clock = store.clock();
        let causes = night.events.iter().filter_map(|change| match change {
            Change::Event {
                event: Event::Cause { task, .. },
                ..
            } => Some(task.clone()),
            _ => None,
        });
        let late: BTreeSet<String> = causes
            .filter(|task| night.state.labels.contains_key(task))
            .collect();
        let wanted = Wanted {
            late: &late,
            chats: &night.read.watermarks.keys().cloned().collect(),
            today: night.today,
        };
        let mut had = read(store, clock, (night.state, night.chats), wanted);
        self.add_remembered(&mut had, night.state, &late)?;
        let (labels, finals) =
            with_finals(night.state, night.chats, night.evidence, night.heard, clock);
        let known: RefCell<BTreeMap<CommitId, Option<String>>> = RefCell::default();
        let dream = |commit: CommitId| {
            if let Some(known) = known.borrow().get(&commit) {
                return Ok(known.clone());
            }
            let found = self.dream_of(commit)?;
            known.borrow_mut().insert(commit, found.clone());
            Ok(found)
        };
        let recorder = Recorder {
            store,
            facts: night.chats,
            finals: &finals,
            starts: &had.starts,
            dream: &dream,
            months: RefCell::default(),
        };
        let labels = with_records(labels, &recorder)?;
        let facts = Facts {
            model: short_hash(night.model),
            tasks: had.tasks,
            started: had.started,
            finals,
            open: had.open,
            marks: night.read.missed(),
            ..Facts::default()
        };
        Ok((labels, facts))
    }

    /// What moved the memory's score, oldest first (RP4).
    /// # Errors
    /// Dream state can't be read.
    pub fn score_history(&self, id: &svapna_memory::NodeId) -> Result<Vec<Moment>, DreamError> {
        let mut lines = Vec::new();
        self.look(|now: &Current<'_>| {
            Ledger::each(now.folders, |key, _, event| lines.push((key, event)))
        })??;
        Ok(moments(&lines, id))
    }

    /// A cause that is found long after the label, when the task's own records are gone, goes by the line written with the label (PT3).
    fn add_remembered(
        &self,
        had: &mut Had,
        state: &LedgerState,
        late: &BTreeSet<String>,
    ) -> Result<(), DreamError> {
        let is_gone = |task: &&String| had.tasks.get(*task).is_none_or(|own| own.used.is_none());
        let gone: BTreeSet<&String> = late.iter().filter(is_gone).collect();
        if gone.is_empty() {
            return Ok(());
        }
        let mut found = Vec::new();
        self.look(|now: &Current<'_>| {
            Ledger::each(now.folders, |_, _, event| {
                found.extend(used(event).filter(|(task, ..)| gone.contains(task)));
            })
        })??;
        for (task, started, TaskMemory { project, used }) in found {
            let Some(label) = state.labels.get(&task) else {
                continue;
            };
            let own = TaskUse {
                project,
                at: None,
                ended: label.ended.clone(),
                used: Some(used),
            };
            had.tasks.insert(task.clone(), own);
            had.started.insert(task, started);
        }
        Ok(())
    }

    /// The last dream in the line of a memory commit, as the line about a task names it (D8 RE1).
    fn dream_of(&self, commit: CommitId) -> Result<Option<String>, DreamError> {
        let reader = self.shared.memory.reader();
        let line = reader.commits_since_dream(commit, None, Instant::now() + FOLLOW)?;
        if let Some(odd) = line.odd {
            tracing::warn!(%commit, reason = %odd, "nobody can say which dream a task's memory had");
            return Ok(Some(UNKNOWN.to_owned()));
        }
        let first = line.commits.last();
        let run: Option<&RunId> = first.and_then(|first| first.trailers.dream_run.as_ref());
        if let Some(run) = run {
            return Ok(Some(run.to_string()));
        }
        // A memory that is younger than a dream was started fresh after it.
        let made = first.and_then(|first| first.time);
        let dreamt = self.first_dream()?;
        let is_fresh = dreamt.zip(made).is_some_and(|(dreamt, made)| dreamt < made);
        Ok(is_fresh.then(|| UNKNOWN.to_owned()))
    }

    /// When the first dream changed memory, by the ledger.
    fn first_dream(&self) -> Result<Option<SystemTime>, DreamError> {
        let mut first = None;
        self.look(|now: &Current<'_>| {
            Ledger::each(now.folders, |_, at, event| {
                if first.is_none() && matches!(event, Event::Dreamed { .. }) {
                    first = parse_rfc3339(&at);
                }
            })
        })??;
        Ok(first)
    }
}
