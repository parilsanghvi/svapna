//! The daemon's one handle on memory: opening it, its status, and checking it again (M1 I1, I2, S7).

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use svapna_store::Clock;
use svapna_store::git::modes::GuardedGit;
use svapna_store::memory_state::{MemoryState, MemoryStateFile, read_memory_state};

use crate::check::CheckHook;
use crate::ids::CommitId;
use crate::lock::RepoLock;
use crate::operation::Core;
#[cfg(feature = "test-support")]
use crate::operation::Seams;
use crate::read::MemoryReader;
use crate::state::{MemoryStatus, StateCell};

/// svapna's memory. Every call waits for the start steps to end, a read only up to its deadline.
pub struct MemoryRepo {
    pub(crate) core: Arc<Core>,
    starting: Option<JoinHandle<()>>,
}

impl MemoryRepo {
    /// Opens the memory in svapna home `home`, making it when there is none, and returns at once; `listener` gets the first status when the start steps end, then each change, on the thread that made it, so it must not wait for memory (I1).
    #[must_use]
    pub fn open(
        home: PathBuf,
        runner: Arc<GuardedGit>,
        clock: Arc<dyn Clock>,
        hook: Arc<dyn CheckHook>,
        listener: impl Fn(MemoryStatus) + Send + Sync + 'static,
    ) -> Self {
        let reader = Self::reader_for(home, runner, &clock, listener);
        Self::start(Core {
            reader,
            hook,
            clock,
            #[cfg(feature = "test-support")]
            seams: Seams::default(),
        })
    }

    /// As [`MemoryRepo::open`], with a test's seams (test-only).
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn open_with(
        home: PathBuf,
        runner: Arc<GuardedGit>,
        clock: Arc<dyn Clock>,
        hook: Arc<dyn CheckHook>,
        listener: impl Fn(MemoryStatus) + Send + Sync + 'static,
        seams: Seams,
    ) -> Self {
        let reader = Self::reader_for(home, runner, &clock, listener);
        Self::start(Core {
            reader,
            hook,
            clock,
            seams,
        })
    }

    fn reader_for(
        home: PathBuf,
        runner: Arc<GuardedGit>,
        clock: &Arc<dyn Clock>,
        listener: impl Fn(MemoryStatus) + Send + Sync + 'static,
    ) -> Arc<MemoryReader> {
        let state = Arc::new(StateCell::starting(Arc::new(listener)));
        Arc::new(MemoryReader::new(
            home,
            runner,
            Arc::clone(clock),
            RepoLock::default(),
            state,
        ))
    }

    fn start(core: Core) -> Self {
        let core = Arc::new(core);
        let worker = Arc::clone(&core);
        let lock = core.reader.lock.exclusive_wait();
        Self {
            core,
            starting: Some(thread::spawn(move || worker.start(lock))),
        }
    }

    /// The handle that can only read (I8).
    #[must_use]
    pub fn reader(&self) -> Arc<MemoryReader> {
        Arc::clone(&self.core.reader)
    }

    /// The state now (I2).
    #[must_use]
    pub fn status(&self) -> MemoryStatus {
        self.core.reader.state.wait(None);
        self.core.reader.state.status()
    }

    /// Whether a change to `live` isn't recorded as finished, in memory or in the state file, which alone knows it after a start that stopped early (V2.5 D1 MA5); a file that can't be used says no, so ask only together with an `ok` status.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        let reader = &self.core.reader;
        reader.state.wait(None);
        reader.state.pending().is_some()
            || matches!(
                read_memory_state(&reader.home, CommitId::parse),
                MemoryStateFile::Usable(MemoryState {
                    pending: Some(_),
                    ..
                })
            )
    }

    /// Calls `listener` at each later change of state, as `open`'s is called (I2).
    pub fn on_change(&self, listener: impl Fn(MemoryStatus) + Send + Sync + 'static) {
        self.core.reader.state.wait(None);
        self.core.reader.state.listen(Arc::new(listener));
    }

    /// Runs the start steps again, with the git at `git` from now on when one is given (S7, MR17).
    #[must_use]
    pub fn recheck(&self, git: Option<PathBuf>) -> MemoryStatus {
        let reader = &self.core.reader;
        reader.state.wait(None);
        let lock = reader.lock.exclusive_wait();
        reader.state.restart();
        reader.git.look_again(git);
        self.core.start(lock);
        reader.state.status()
    }
}

impl Drop for MemoryRepo {
    fn drop(&mut self) {
        if let Some(starting) = self.starting.take() {
            let _ = starting.join();
        }
    }
}
