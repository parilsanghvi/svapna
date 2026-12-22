//! Packing the repo and dropping what nothing needs any more (M1 H).

use std::time::Duration;

use svapna_store::git::modes::GuardedCall;

use crate::error::{MemoryError, NotNow};
use crate::operation::{Core, Step};
use crate::repo::MemoryRepo;
use crate::state::{RepoState, StateName};

const GC_TIMEOUT: Duration = Duration::from_secs(60);

impl MemoryRepo {
    /// Runs git's housekeeping; reads that arrive meanwhile wait, up to their deadlines (H1).
    /// # Errors
    /// [`MemoryError`], `NotNow` unless memory is ok with nothing unfinished.
    pub fn gc(&self) -> Result<(), MemoryError> {
        let ran = self.core.gc();
        match &ran {
            Ok(()) => tracing::info!("memory's housekeeping ran"),
            Err(error) => tracing::warn!(%error, "memory's housekeeping didn't run to its end"),
        }
        ran
    }
}

impl Core {
    fn gc(&self) -> Result<(), MemoryError> {
        let reader = &self.reader;
        let state = &reader.state;
        let refuse = |reason| Err(MemoryError::NotNow { reason });
        let unavailable = || matches!(state.get(), RepoState::Unavailable { .. });
        state.wait(None);
        if unavailable() {
            return refuse(NotNow::State(StateName::Unavailable));
        }
        let lock = reader.lock.exclusive_wait();
        if unavailable() {
            return refuse(NotNow::State(StateName::Unavailable));
        }
        let held = self.begin(lock)?;
        held.look()?;
        if !matches!(state.get(), RepoState::Ok { .. }) {
            return refuse(NotNow::State(state.status().state));
        }
        if state.pending().is_some() {
            return refuse(NotNow::Pending);
        }
        reader.stop();
        self.step(Step::ReaderStopped);
        let call = GuardedCall::new([
            "-c",
            "gc.writeCommitGraph=false",
            "gc",
            "--prune=2.weeks.ago",
        ]);
        let ran = held.within(call.timeout(self.limit(GC_TIMEOUT)));
        self.step(Step::Collected);
        ran.map(drop).map_err(|e| reader.git_failed(e))
    }
}
