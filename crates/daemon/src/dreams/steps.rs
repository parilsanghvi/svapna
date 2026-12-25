//! The steps of a real dream; so far the first five (V2.5 D4 I, D5, D6 I).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use svapna_agent::shell::{Hides, redaction_values};
use svapna_dream::debate::Debating;
use svapna_dream::grouping::{self, Corrections, Grouping, Library, SaidAt, Seen};
use svapna_dream::reading::{Night, Read};
use svapna_dream::{
    Caller, Change, Committed, DreamError, EndReason, Facts, Heard, Looked, Run, State, StepResult,
    Steps, Stop, active_days, finalize, look, night_of,
};
use svapna_memory::{Checkout, RedactionValues};
use svapna_provider::clock::BoxFuture;
use svapna_store::git::run::Cancel;
use svapna_store::{ChatId, ProjectId, rfc3339_utc};

use super::{Board, locked};
use crate::chats::all_remembered;
use crate::conn::Shared;
use crate::memory::dream::checkout;
use crate::workspaces::held_keys;

/// One run's work.
pub(super) struct Dreaming {
    shared: Arc<Shared>,
    tonight: Option<Tonight>,
}

/// What the run's steps go by, as it was when it began.
struct Tonight {
    state: Arc<State>,
    facts: Facts,
    looked: Looked,
    /// What the chats gave, with what the labels need of it.
    read: Option<(Read, Heard)>,
    /// What the labels change.
    labels: Vec<Change>,
    /// What the grouping made, with memory as it was then.
    grouped: Option<(grouping::Night, Library)>,
}

/// Given up once the daemon stops.
struct Stopping(Arc<Board>);

impl fmt::Debug for Stopping {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stopping")
    }
}

impl Cancel for Stopping {
    fn is_cancelled(&self) -> bool {
        self.0.is_stopping()
    }
}

impl Dreaming {
    pub(super) const fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            tonight: None,
        }
    }

    fn stopping(&self) -> Arc<dyn Cancel + Send + Sync> {
        Arc::new(Stopping(Arc::clone(&self.shared.dreams.board)))
    }

    /// Reads the records and asks git. Blocking, on the dream's own thread.
    fn look(&mut self) -> StepResult {
        let shared = &self.shared;
        let (Some(dreams), Some(git)) = (shared.pending.dreams(), shared.memory.git()) else {
            return Ok(Some(Stop::Retry));
        };
        let store = &shared.store;
        let state = dreams.read()?;
        let facts = Facts::read(store, &state.ledger, store.clock())?;
        let given_up = self.stopping();
        let looked = look(
            store,
            &state.ledger,
            &facts,
            &*git,
            store.clock(),
            &*given_up,
        );
        self.tonight = Some(Tonight {
            state,
            facts,
            looked,
            read: None,
            labels: Vec::new(),
            grouped: None,
        });
        Ok(None)
    }

    async fn read_chats(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let clock = shared.store.clock();
        let day = night_of(clock, caller.run().started_at());
        let (Some(tonight), Some(day)) = (&self.tonight, day) else {
            return Ok(Some(Stop::Retry));
        };
        let held = held_keys(shared)().ok_or(DreamError::SecretsUnavailable)?;
        let secrets = redaction_values(&held);
        let hides = Hides::new(&secrets).ok_or(DreamError::SecretsUnavailable)?;
        let values = RedactionValues::new(secrets);
        let chats = tonight.facts.chats.iter();
        let projects: BTreeSet<ProjectId> = chats.filter_map(|chat| chat.project.clone()).collect();
        let Some(memories) = shared.memory.seen_by(projects)? else {
            return Ok(Some(Stop::Retry));
        };
        let given_up = self.stopping();
        let places: Mutex<BTreeMap<ProjectId, Option<Checkout>>> = Mutex::default();
        let exists = |project: &ProjectId, path: &str| {
            let mut places = locked(&places);
            let place = places.entry(project.clone());
            let place = place.or_insert_with(|| checkout(shared, project, &given_up));
            let memory = &shared.memory;
            place
                .as_ref()
                .is_some_and(|place| memory.is_on_default_branch(place, path, &*given_up))
        };
        let night = Night {
            store: &shared.store,
            clock,
            day: &day,
            state: &tonight.state.ledger,
            facts: &tonight.facts,
            evidence: &tonight.looked.evidence,
            questions: &tonight.looked.questions,
            memories: &memories,
            values: &values,
            redact: &|text| hides.find(text),
            exists: &exists,
        };
        let (read, stop) = night.read(caller).await?;
        tracing::info!(
            chats = read.watermarks.len(),
            observations = read.observations.len(),
            failed = read.failed.len(),
            skipped = read.skipped.len(),
            "a dream read the chats"
        );
        let heard = night.heard(&read);
        if let Some(tonight) = &mut self.tonight {
            tonight.read = Some((read, heard));
        }
        Ok(stop)
    }

    /// The labels of the tasks whose time is up (D2 E1).
    fn label(&mut self) -> Option<Stop> {
        let clock = self.shared.store.clock();
        let Some(tonight) = &mut self.tonight else {
            return Some(Stop::Retry);
        };
        let Some((_, heard)) = &tonight.read else {
            return Some(Stop::Retry);
        };
        let (state, facts) = (&tonight.state.ledger, &tonight.facts);
        tonight.labels = finalize(state, facts, &tonight.looked.evidence, heard, clock);
        None
    }

    async fn group_read(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let clock = shared.store.clock();
        let began = caller.run().started_at();
        let day = night_of(clock, began);
        let Some((tonight, day)) = self.tonight.as_ref().zip(day) else {
            return Ok(Some(Stop::Retry));
        };
        let Some((read, _)) = &tonight.read else {
            return Ok(Some(Stop::Retry));
        };
        let Some(library) = shared.memory.library()? else {
            return Ok(Some(Stop::Retry));
        };
        let (state, facts) = (&tonight.state.ledger, &tonight.facts);
        let corrections = Corrections::of(state, &tonight.labels);
        let seen = Seen {
            store: &shared.store,
            clock,
            state,
            facts,
            evidence: &tonight.looked.evidence,
            known: Mutex::default(),
        };
        let said: Mutex<BTreeMap<ChatId, BTreeMap<u64, SaidAt>>> = Mutex::default();
        let said_at = |chat: &ChatId, seq: u64| {
            let mut said = locked(&said);
            let all = said.entry(chat.clone()).or_insert_with(|| {
                let all = all_remembered(&shared.store, chat).unwrap_or_default();
                let all = all.into_iter().map(|one| {
                    let (task, at) = (one.task, Some(one.at));
                    (one.seq, SaidAt { task, at })
                });
                all.collect()
            });
            all.get(&seq).cloned()
        };
        let grouping = Grouping {
            clock,
            began: &rfc3339_utc(began),
            day: &day,
            state: &tonight.state,
            days: &active_days(state, facts, clock),
            read,
            library: &library,
            corrections: &corrections.messages,
            is_corrected: &|task| corrections.tasks.contains(task),
            had: &|chat, task, memory| seen.had(chat, task, memory),
            said_at: &said_at,
        };
        let (night, stop) = grouping.group(caller).await?;
        tracing::info!(
            candidates = night.grouped.candidates.len(),
            memories = night.grouped.evidence.len(),
            gone = night.grouped.gone.len(),
            "a dream grouped what it read"
        );
        if let Some(tonight) = &mut self.tonight {
            tonight.grouped = Some((night, library));
        }
        Ok(stop)
    }

    async fn debate_grouped(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let clock = shared.store.clock();
        let day = night_of(clock, caller.run().started_at());
        let Some((tonight, day)) = self.tonight.as_mut().zip(day) else {
            return Ok(Some(Stop::Retry));
        };
        let Some((night, library)) = &mut tonight.grouped else {
            return Ok(Some(Stop::Retry));
        };
        let held = held_keys(shared)().ok_or(DreamError::SecretsUnavailable)?;
        let values = RedactionValues::new(redaction_values(&held));
        let state = &tonight.state.ledger;
        let name = |project: &ProjectId| {
            let record = shared.store.load_project(project);
            let path = record.map(|record| record.last_known_path);
            let path = path.unwrap_or_default();
            let name = Path::new(&path).file_name();
            name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        };
        let debating = Debating {
            clock,
            day: &day,
            state: &tonight.state,
            days: &active_days(state, &tonight.facts, clock),
            library,
            texts: &|scope, id| shared.memory.texts_of(scope, id),
            name: &name,
            values: &values,
        };
        let (debated, stop) = debating.debate(caller, night).await?;
        tracing::info!(
            verdicts = debated.outcomes.len(),
            given_up = debated.given_up.len(),
            "a dream debated its candidates"
        );
        Ok(stop)
    }
}

impl Steps for Dreaming {
    fn late_facts<'a>(&'a mut self, _: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(async { self.look() })
    }

    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.read_chats(caller))
    }

    fn labels<'a>(&'a mut self, _: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(async { Ok(self.label()) })
    }

    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.group_read(caller))
    }

    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.debate_grouped(caller))
    }

    fn promotions<'a>(&'a mut self, _: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(async { Ok(None) })
    }

    // Until the steps after them are written, what was read isn't kept, and no dream runs (T1).
    fn build(&mut self, run: &Run) -> Result<Committed, DreamError> {
        run.drop_run(EndReason::Empty)?;
        Ok(Committed::Empty)
    }
}
