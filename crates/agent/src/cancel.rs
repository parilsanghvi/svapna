//! A run's Stop signal (P1.5 S1, S2); the tools check it at least once per entry and per 64 KB read.

use std::sync::atomic::{AtomicBool, Ordering};

use svapna_store::git::run::Cancel;
use tokio::sync::Notify;

/// A run's Stop flag. Cheap to share behind an `Arc`.
#[derive(Debug, Default)]
pub struct CancelToken {
    flag: AtomicBool,
    notify: Notify,
}

impl CancelToken {
    /// A token not yet cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops the run. Idempotent.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    /// Whether the run was stopped.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Completes once the run is stopped (at once if it already is).
    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            let mut notified = std::pin::pin!(notified);
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

impl Cancel for CancelToken {
    fn is_cancelled(&self) -> bool {
        self.is_cancelled()
    }
}
