//! What dreams remember between nights, and the one commit point that makes a dream happen completely or not at all (V2.5 D1).

pub mod across;
mod asking;
pub mod bench;
mod budget;
mod caller;
mod change;
mod commit;
pub mod debate;
mod desk;
mod error;
mod evening;
mod files;
mod folder;
mod fresh;
pub mod grouping;
pub mod helping;
mod items;
mod labels;
mod ledger;
mod night;
mod numbers;
mod pending;
mod prefs;
pub mod reading;
mod recover;
mod run;
mod runner;
mod schedule;
pub mod scores;
mod settle;
mod state;
mod text;
mod writer;

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value};
use svapna_memory::MemoryRepo;
use svapna_store::{Clock, RunId};

pub use budget::{Budget, Phase, Room};
pub use caller::{
    Ask, Asked, Caller, Models, Over, Parts, Pause, PauseCheck, Reply, Role, Standing, Stop,
};
pub use change::{
    BenchState, By, Change, CorrectedBy, Event, Ids, Item, ItemStore, Items, Label, Left,
    MAX_SCORE, Origin, Pair, Touched,
};
pub use commit::Committed;
#[cfg(feature = "test-support")]
pub use commit::{MemoryChanges, Night};
pub use error::{DreamError, Reason};
pub use evening::{Dropped, Evening, Found, ended_days};
#[cfg(feature = "test-support")]
pub use files::{AfterStep, BeforeFile, DrawItemId, DrawRunId, Fault, FileOp, Seams, Step};
pub use folder::{EndReason, Trigger};
pub use labels::{
    ChatFacts, End, Evidence, Facts, Gate, GateRun, Heard, HistoryGit, Looked, Outcome,
    Provisional, Question, Questions, Reading, Review, Skipped, TaskFacts, UserMessage, Why, Words,
    active_days, closes_on, finalize, label, look, provisional, with_finals,
};
pub use night::{Spent, night_of};
pub use pending::{
    Added, Hidden, ListError, Listed, MAX_ITEMS, MAX_TEXT, PendingList, Records, Refusal,
    Remembered, Said, Saved,
};
pub use recover::{Recovery, Wait};
pub use run::{Run, Trace};
pub use runner::{Ending, Step as DreamStep, StepResult, Steps, Watch, work};
pub use schedule::{
    Due, Facts as DreamFacts, Failures, MemoryIs, NowAnswer, Way, Why as WaitingFor, answer_now,
    due, go_on, is_too_old, stay_awake, timer,
};
pub use settle::{Noted, Settled, Settling};
pub use state::{
    Bench, Blame, Day, Days, FailedPart, Fresh, Labelled, LedgerState, NodeState, Paired, SeenTask,
    SkippedPart, Source, State, Strike,
};
pub use writer::{
    Built, Decision, Decisions, Earlier, Given, Keep, Lent, NightEnd, Op, OpKey, OpKind, Seen,
    Shelf, Ties, Told, WaitsFor, applied, approved_hash, build, kept, seen_in,
};

use desk::{Desk, Shared};
use files::{Dir, Disk, Folders};
use folder::{NOTE, NOTE_CAP};
use ledger::Ledger;

/// Whether dream state can be used (I).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// It can.
    Ready,
    /// An earlier outcome isn't settled yet (X4).
    InDoubt {
        /// Its run; none for a fresh start that was cut short (SF2).
        run: Option<RunId>,
    },
    /// It can't.
    Unavailable {
        /// Why.
        reason: Reason,
    },
}

/// How a run that is over ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    /// Everything it changed is in place.
    Applied,
    /// There was nothing to change and nothing to say.
    Empty,
}

/// One run that is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    /// The run.
    pub run: RunId,
    /// What started it, when its `meta.json` can be read.
    pub trigger: Option<Trigger>,
    /// When it began, RFC 3339 in UTC, when its `meta.json` can be read.
    pub started_at: Option<String>,
    /// When it ended, RFC 3339 in UTC.
    pub ended_at: String,
    /// How it ended.
    pub end: RunEnd,
}

/// Dream state as one call sees it, with every key of the ledger known.
pub(crate) struct Current<'a> {
    pub(crate) state: &'a State,
    pub(crate) folders: &'a Folders<'a>,
    ledger: &'a Ledger,
}

impl Current<'_> {
    /// Whether the ledger has a line with this key.
    pub(crate) fn knows(&self, key: &str) -> bool {
        self.ledger.has(key)
    }
}

/// The one handle on dream state. No caller may hold memory's lock, and none of memory's callbacks may call it (C2).
pub struct DreamState {
    shared: Arc<Shared>,
}

impl DreamState {
    /// Dream state in svapna home `home`; it reads nothing yet and never fails (I).
    #[must_use]
    pub fn open(home: PathBuf, clock: Arc<dyn Clock>, memory: Arc<MemoryRepo>) -> Self {
        let disk = Disk {
            home,
            #[cfg(feature = "test-support")]
            seams: Seams::default(),
        };
        Self {
            shared: Arc::new(Shared::new(disk, clock, memory)),
        }
    }

    /// As [`DreamState::open`], with a test's seams (test-only).
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn open_with(
        home: PathBuf,
        clock: Arc<dyn Clock>,
        memory: Arc<MemoryRepo>,
        seams: Seams,
    ) -> Self {
        Self {
            shared: Arc::new(Shared::new(Disk { home, seams }, clock, memory)),
        }
    }

    /// Whether it can be used, as of the last call that changed or read it; an unavailable state is looked at again.
    #[must_use]
    pub fn status(&self) -> Status {
        self.shared.glance().status
    }

    /// The last whole state, without waiting for a commit (C1, X4).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn read(&self) -> Result<Arc<State>, DreamError> {
        self.shared.glance().state()
    }

    /// The runs that were applied or had nothing to do, oldest first (I).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn runs(&self) -> Result<Arc<Vec<RunSummary>>, DreamError> {
        let seen = self.shared.glance();
        seen.state().map(|_| seen.runs)
    }

    /// An applied run's note, if it left one (C9).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn note(&self, run: &RunId) -> Result<Option<Map<String, Value>>, DreamError> {
        let runs = self.runs()?;
        if !runs
            .iter()
            .any(|known| known.run == *run && known.end == RunEnd::Applied)
        {
            return Ok(None);
        }
        let folders = Folders::new(&self.shared.disk);
        let note = folders.read_object(&Dir::Run(run.clone()), NOTE, NOTE_CAP)?;
        Ok(note.map(|mut note| {
            note.remove("run");
            note
        }))
    }

    /// Makes the changes `f` wants after seeing the state; asking again finishes what a cut left half done (C10).
    /// # Errors
    /// Any [`DreamError`] but `Ended`, `Busy` and `NotAllowed`.
    pub fn change(&self, by: By, f: impl FnOnce(&State) -> Vec<Change>) -> Result<(), DreamError> {
        self.shared.call("change", |desk| {
            desk.settled()?;
            let changes = f(&desk.held()?.state);
            desk.make(changes, by)
        })
    }

    /// As [`DreamState::change`], for an `f` that knows the ledger's keys, gives a value and may refuse; it runs under the state lock.
    pub(crate) fn change_with<T, E: From<DreamError>>(
        &self,
        by: By,
        f: impl FnOnce(&Current<'_>) -> Result<(Vec<Change>, T), E>,
    ) -> Result<T, E> {
        self.shared.call("change", |desk| {
            desk.settled()?;
            let (changes, value) = match desk.seen(f)? {
                Ok(wanted) => wanted,
                Err(refusal) => return Ok(Err(refusal)),
            };
            desk.make(changes, by)?;
            Ok(Ok(value))
        })?
    }

    /// Shows `f` what is held, also while a run is in doubt, and changes nothing.
    pub(crate) fn look<T>(&self, f: impl FnOnce(&Current<'_>) -> T) -> Result<T, DreamError> {
        self.shared.call("look", |desk| desk.seen(f))
    }
}

impl Desk<'_> {
    fn seen<T>(&mut self, f: impl FnOnce(&Current<'_>) -> T) -> Result<T, DreamError> {
        self.held()?;
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        held.ledger.know_keys(folders)?;
        Ok(f(&Current {
            state: &held.state,
            folders,
            ledger: &held.ledger,
        }))
    }

    /// Makes the changes, if they make any.
    fn make(&mut self, changes: Vec<Change>, by: By) -> Result<(), DreamError> {
        let at = self.now();
        let plan = self.plan(changes, (by.as_str(), &at))?;
        if plan.events.is_empty() && plan.files.is_empty() {
            return Ok(());
        }
        self.carry_out(plan, by.as_str(), &at, None)
    }
}
