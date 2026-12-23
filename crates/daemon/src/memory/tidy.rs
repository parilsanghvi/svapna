//! When the daemon packs memory's repo (M4 HK).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use svapna_memory::{MemoryError, StateName};
use svapna_provider::Clock;
use tokio::sync::{oneshot, watch};

use super::serve::is_stopping;
use super::{MemoryStep, TidyLook};
use crate::conn::Shared;

const LOOK_EVERY: Duration = Duration::from_mins(10);
const QUIET: Duration = Duration::from_mins(10);
const BETWEEN: Duration = Duration::from_hours(24);

#[derive(Default)]
struct Times {
    /// How many writes no tidy has covered yet.
    writes: u64,
    last_write: Option<Duration>,
    last_loop: Option<Duration>,
    last_tidy: Option<Duration>,
    /// How many methods that write or check are running.
    #[cfg(feature = "test-support")]
    working: usize,
}

/// What decides whether memory needs a tidy (HK2).
pub(super) struct Upkeep {
    clock: Arc<dyn Clock>,
    times: Mutex<Times>,
}

impl Upkeep {
    pub(super) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            times: Mutex::default(),
        }
    }

    fn times(&self) -> MutexGuard<'_, Times> {
        self.times.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A chat's loop has just ended.
    pub(super) fn loop_ended(&self) {
        self.times().last_loop = Some(self.clock.now());
    }

    /// svapna has just written, acknowledged or reverted.
    #[cfg(feature = "test-support")]
    pub(super) fn wrote(&self) {
        let mut times = self.times();
        times.writes += 1;
        times.last_write = Some(self.clock.now());
    }

    /// Counts a method that writes or checks until the guard is dropped.
    #[cfg(feature = "test-support")]
    pub(super) fn working(self: &Arc<Self>) -> Working {
        self.times().working += 1;
        Working(Arc::clone(self))
    }

    /// The writes a tidy now would cover, when it is time for one.
    fn due(&self) -> Option<u64> {
        let now = self.clock.now();
        let times = self.times();
        let since =
            |at: Option<Duration>, least| at.is_none_or(|at| now.saturating_sub(at) >= least);
        #[cfg(feature = "test-support")]
        let idle = times.working == 0;
        #[cfg(not(feature = "test-support"))]
        let idle = true;
        let due = idle
            && times.writes > 0
            && since(times.last_write, QUIET)
            && since(times.last_loop, QUIET)
            && since(times.last_tidy, BETWEEN);
        due.then_some(times.writes)
    }
}

/// A running method that writes or checks.
#[cfg(feature = "test-support")]
pub struct Working(Arc<Upkeep>);

#[cfg(feature = "test-support")]
impl Drop for Working {
    fn drop(&mut self) {
        self.0.times().working -= 1;
    }
}

/// Looks every 10 minutes whether to tidy, until shutdown (HK2).
pub async fn tidy_loop(shared: Arc<Shared>, mut shutdown: watch::Receiver<bool>) {
    let clock = Arc::clone(&shared.services.clock);
    loop {
        tokio::select! {
            () = clock.sleep(LOOK_EVERY) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
        let (done, waiting) = oneshot::channel::<()>();
        let looker = Arc::clone(&shared);
        thread::spawn(move || {
            let what = look(&looker);
            looker.memory.seams.step(MemoryStep::Looked(what));
            let _ = done.send(());
        });
        tokio::select! {
            _ = waiting => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}

fn look(shared: &Shared) -> TidyLook {
    let hub = &shared.memory;
    let quiet = hub.has_started() && !is_stopping(shared) && shared.chats.running_tasks() == 0;
    let (true, Some(writes), Some(memory)) = (quiet, hub.upkeep.due(), hub.memory()) else {
        return TidyLook::Skipped;
    };
    if memory.repo.status().state != StateName::Ok {
        return TidyLook::Skipped;
    }
    let began = hub.upkeep.clock.now();
    let ran = memory.repo.gc();
    if matches!(ran, Err(MemoryError::NotNow { .. })) {
        return TidyLook::NotNow;
    }
    let mut times = hub.upkeep.times();
    times.last_tidy = Some(began);
    if ran.is_err() {
        return TidyLook::Failed;
    }
    times.writes = times.writes.saturating_sub(writes);
    TidyLook::Tidied
}
