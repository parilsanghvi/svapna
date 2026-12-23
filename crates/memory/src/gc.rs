//! Packing the repo and dropping what nothing needs any more (M1 H).

mod repair;

use std::time::Duration;

use svapna_store::git::modes::{GitError, GuardedCall};

use crate::error::{MemoryError, NotNow};
use crate::operation::{Core, Held, Step};
use crate::repo::MemoryRepo;
use crate::state::{RepoState, StateName};

const GC_TIMEOUT: Duration = Duration::from_secs(60);

impl MemoryRepo {
    /// Runs git's housekeeping, and once more after a repair when it failed; reads that arrive while git packs wait, up to their deadlines (H1, H3).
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

fn refuse<T>(reason: NotNow) -> Result<T, MemoryError> {
    Err(MemoryError::NotNow { reason })
}

impl Core {
    fn gc(&self) -> Result<(), MemoryError> {
        match self.collect() {
            Err(
                failed @ MemoryError::Git(GitError::Exit {
                    code: Some(repair::FATAL),
                    ..
                }),
            ) => self.repair_gc(failed),
            ran => ran,
        }
    }

    fn collect(&self) -> Result<(), MemoryError> {
        let reader = &self.reader;
        reader.state.wait(None);
        let held = self.alone_and_ok()?;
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

    /// Holds the repo alone, refused unless memory is ok with nothing unfinished (H1 steps 1 to 3).
    fn alone_and_ok(&self) -> Result<Held<'_>, MemoryError> {
        let state = &self.reader.state;
        let unavailable = || matches!(state.get(), RepoState::Unavailable { .. });
        if unavailable() {
            return refuse(NotNow::State(StateName::Unavailable));
        }
        let lock = self.reader.lock.exclusive_wait();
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
        Ok(held)
    }
}
