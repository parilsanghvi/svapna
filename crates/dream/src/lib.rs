//! What dreams remember between nights, and the one commit point that makes a dream happen completely or not at all (V2.5 D1).

mod budget;
mod caller;
mod change;
mod commit;
mod desk;
mod error;
mod files;
mod folder;
mod fresh;
mod items;
mod labels;
mod ledger;
mod night;
mod recover;
mod run;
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
    BenchState, By, Change, CorrectedBy, Event, Item, ItemStore, Items, Label, MAX_SCORE, Origin,
};
pub use commit::{Committed, MemoryChanges, Night};
pub use error::{DreamError, Reason};
#[cfg(feature = "test-support")]
pub use files::{AfterStep, BeforeFile, DrawRunId, Fault, FileOp, Seams, Step};
pub use folder::{EndReason, Trigger};
pub use labels::{
    ChatFacts, End, Evidence, Facts, Gate, GateRun, Heard, HistoryGit, Looked, Outcome,
    Provisional, Question, Questions, Reading, Review, Skipped, TaskFacts, UserMessage, Why, Words,
    closes_on, finalize, label, look, provisional,
};
pub use night::{Spent, night_of};
pub use recover::{Recovery, Wait};
pub use run::{Run, Trace};
pub use state::{
    Bench, Days, Fresh, Labelled, LedgerState, NodeState, SeenTask, Source, State, Strike,
};
pub use writer::{
    Built, Decision, Decisions, Earlier, Given, Keep, Op, OpKey, OpKind, Seen, Told, WaitsFor,
    applied, approved_hash, build, kept, seen_in,
};

use desk::Shared;
use files::{Dir, Disk, Folders};
use folder::{NOTE, NOTE_CAP};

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
            let at = desk.now();
            let plan = desk.plan(changes, &at)?;
            if plan.events.is_empty() && plan.files.is_empty() {
                return Ok(());
            }
            desk.carry_out(plan, by.as_str(), &at, None)
        })
    }
}
