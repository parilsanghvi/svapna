//! Checks memory again by itself after Windows refused to open one of its files (issue 349).

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use svapna_memory::{MemoryStatus, StateName, UnavailableReason};
use tokio::sync::{oneshot, watch};

use super::serve::is_stopping;
use crate::conn::Shared;

const LOOK_EVERY: Duration = Duration::from_secs(20);
/// How long memory has been unread, or how long ago the last try was, when it is checked again.
const WAITS: [Duration; 3] = [
    Duration::from_mins(1),
    Duration::from_mins(5),
    Duration::from_mins(15),
];

/// The tries since memory was last usable.
#[derive(Debug, Default)]
struct Tries {
    done: usize,
    since: Option<Duration>,
}

impl Tries {
    /// Whether to check memory again at `now`.
    fn is_due(&mut self, status: &MemoryStatus, now: Duration) -> bool {
        if status.state != StateName::Unavailable {
            *self = Self::default();
            return false;
        }
        let is_unread = status
            .reason
            .as_ref()
            .is_some_and(UnavailableReason::is_unread);
        let Some(wait) = WAITS.get(self.done).filter(|_| is_unread) else {
            return false;
        };
        let since = *self.since.get_or_insert(now);
        now.saturating_sub(since) >= *wait
    }

    fn tried(&mut self, now: Duration) {
        self.done += 1;
        self.since = Some(now);
    }
}

/// Looks until shutdown whether memory only couldn't be read, and checks it again up to three times.
pub async fn check_again_loop(shared: Arc<Shared>, mut shutdown: watch::Receiver<bool>) {
    let clock = Arc::clone(&shared.services.clock);
    let mut tries = Tries::default();
    loop {
        tokio::select! {
            () = clock.sleep(LOOK_EVERY) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
        let hub = &shared.memory;
        let Some(memory) = hub.memory().filter(|_| hub.has_started()) else {
            continue;
        };
        if is_stopping(&shared) || !tries.is_due(&memory.repo.status(), clock.now()) {
            continue;
        }
        let working = hub.upkeep.working();
        let (done, waiting) = oneshot::channel::<()>();
        thread::spawn(move || {
            let status = memory.repo.recheck(None);
            tracing::info!(
                state = status.state.as_str(),
                "memory was checked again by itself"
            );
            drop(working);
            let _ = done.send(());
        });
        tokio::select! {
            _ = waiting => tries.tried(clock.now()),
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
