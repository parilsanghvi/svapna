//! What dreams remember between nights, and the one commit point that makes a dream happen completely or not at all (V2.5 D1).

pub mod across;
mod asking;
pub mod bench;
mod budget;
mod caller;
mod change;
mod commit;
mod daily;
pub mod debate;
mod desk;
mod error;
mod evening;
mod files;
mod folder;
mod follow;
mod fresh;
pub mod grouping;
pub mod helping;
mod items;
mod labels;
mod ledger;
mod night;
pub mod note;
mod numbers;
mod pending;
mod prefs;
pub mod price;
mod purge;
pub mod reading;
mod recover;
mod run;
mod runner;
mod schedule;
pub mod scores;
mod settle;
mod state;
mod text;
mod told;
pub mod trial;
pub mod view;
mod writer;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value};
use svapna_memory::{MemoryRepo, NodeId};
use svapna_protocol::DreamUndoLists;
use svapna_store::{Clock, RunId};

pub use budget::{Budget, Phase, Room};
pub use caller::{
    Ask, Asked, Caller, Models, Over, Parts, Pause, PauseCheck, Reply, Role, Standing, Stop, Wanted,
};
pub use change::{
    BenchState, By, Change, CorrectedBy, Event, Ids, Item, ItemStore, Items, Label, Left,
    MAX_SCORE, Origin, Pair, Touched,
};
pub use commit::Committed;
#[cfg(feature = "test-support")]
pub use commit::{MemoryChanges, Night};
pub use daily::{Daily, log as log_daily};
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
pub use purge::{Behind, Cleaning, Resting};
pub use recover::{Recovery, Wait};
pub use run::{Run, Trace};
pub use runner::{Ending, Step as DreamStep, StepResult, Steps, Watch, work};
pub use schedule::{
    Due, Facts as DreamFacts, Failures, MemoryIs, NowAnswer, Way, Why as WaitingFor, answer_now,
    due, go_on, is_too_old, stay_awake, timer,
};
pub use settle::{Noted, Settled, Settling};
pub use state::{
    Bench, Blame, Day, Days, FailedPart, Fresh, Labelled, LedgerState, NodeState, Paired, Runs,
    SeenTask, SkippedPart, Source, State, Strike,
};
#[cfg(feature = "test-support")]
pub use told::Listener;
pub use told::Noticed;
pub use writer::without as without_chat;
pub use writer::{
    After, Asking, Built, Decision, Decisions, Earlier, Given, Keep, Lent, NightEnd, Op, OpKey,
    OpKind, Seen, Shelf, Taken, Ties, Told, WaitsFor, applied, approved_hash, build, kept, lift,
    needs, seen_in,
};

/// The versions of all that shapes a dream's requests and what is kept of the answers; a recorded run holds for one of them (V2.5 D11 RU3).
#[must_use]
pub fn logic() -> String {
    format!(
        "read {}, group {}, debate {}, bench {}, compare {}, one for both {}",
        reading::LOGIC,
        grouping::LOGIC,
        debate::LOGIC,
        bench::LOGIC,
        across::COMPARE_LOGIC,
        across::BOTH_LOGIC,
    )
}

use desk::{Desk, Shared};
use files::{Dir, Disk, Folders};
use folder::{NOTE, NOTE_CAP};
use ledger::Ledger;
use told::Teller;

/// Every answer format a dream asks for, so that each provider's translation can be checked (Claude C2 Q13).
pub const ANSWER_FORMATS: [&str; 9] = [
    reading::ANSWER_SCHEMA,
    reading::BLAME_SCHEMA,
    grouping::GROUPING_SCHEMA,
    across::SCHEMAS[0],
    across::SCHEMAS[1],
    bench::SCHEMA,
    debate::form(debate::Speaker::Advocate),
    debate::form(debate::Speaker::Skeptic),
    debate::form(debate::Speaker::Validator),
];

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
    /// It was called off.
    Cancelled,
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
    /// What the app was last shown memory as.
    shown: Mutex<Option<Arc<view::Kept>>>,
    /// The undo that the user was last shown (D10a UD4).
    previewed: Mutex<Option<DreamUndoLists>>,
    /// The tokens in and out of runs that are over and left no note.
    tokens: Mutex<BTreeMap<RunId, (u64, u64)>>,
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
            shown: Mutex::default(),
            previewed: Mutex::default(),
            tokens: Mutex::default(),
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
            shown: Mutex::default(),
            previewed: Mutex::default(),
            tokens: Mutex::default(),
        }
    }

    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build listens")
    )]
    pub(crate) fn teller(&self) -> Teller {
        Teller {
            #[cfg(feature = "test-support")]
            to: self.shared.disk.seams.told.clone(),
        }
    }

    /// Whether it can be used, as of the last call that changed or read it; an unavailable state is looked at again.
    #[must_use]
    pub fn status(&self) -> Status {
        self.shared.glance().status
    }

    /// Waits until no change of dream state is under way or in doubt.
    /// # Errors
    /// `Unapplied` when a commit can't be finished now, `Unavailable` or `Io`.
    pub fn wait_settled(&self) -> Result<(), DreamError> {
        self.shared.call("wait", |desk| {
            desk.settled()?;
            desk.held().map(|_| ())
        })
    }

    pub(crate) fn previewed(&self) -> Option<DreamUndoLists> {
        let previewed = self.previewed.lock();
        previewed.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn set_previewed(&self, lists: DreamUndoLists) {
        let previewed = self.previewed.lock();
        *previewed.unwrap_or_else(PoisonError::into_inner) = Some(lists);
    }

    /// The last whole state, without waiting for a commit (C1, X4).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn read(&self) -> Result<Arc<State>, DreamError> {
        self.shared.glance().state()
    }

    /// Whether a memory on the bench has its days there still before it, or was hidden by a dream, so that the user can't open it like a live one (D10a SM6).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn is_checking(&self, id: &NodeId) -> Result<bool, DreamError> {
        let state = self.read()?;
        let known = state.ledger.nodes.get(id);
        let bench = known.and_then(|known| known.bench.as_ref());
        Ok(bench.is_some_and(|bench| !matches!(bench.state, BenchState::None | BenchState::Stale)))
    }

    /// The runs that were applied or had nothing to do, oldest first (I).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn runs(&self) -> Result<Arc<Vec<RunSummary>>, DreamError> {
        let runs = self.ended()?;
        if runs.iter().all(|run| run.end != RunEnd::Cancelled) {
            return Ok(runs);
        }
        let runs = runs.iter().filter(|run| run.end != RunEnd::Cancelled);
        Ok(Arc::new(runs.cloned().collect()))
    }

    /// Every run that is over, those called off too, oldest first (D10a SM1).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn ended(&self) -> Result<Arc<Vec<RunSummary>>, DreamError> {
        let seen = self.shared.glance();
        seen.state().map(|_| seen.runs)
    }

    /// The open run and when it began, RFC 3339 in UTC.
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn open_run(&self) -> Result<Option<(RunId, String)>, DreamError> {
        let seen = self.shared.glance();
        seen.state().map(|_| seen.open)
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
