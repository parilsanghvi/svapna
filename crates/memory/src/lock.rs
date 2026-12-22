//! The repo-access lock: reads share it, and whatever changes `memory.git` holds it alone (M1 W3).

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

#[derive(Debug, Default)]
struct Holders {
    shared: usize,
    exclusive: bool,
}

#[derive(Debug, Default)]
struct Inner {
    holders: Mutex<Holders>,
    released: Condvar,
}

impl Inner {
    fn holders(&self) -> MutexGuard<'_, Holders> {
        self.holders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The holders once `free` says so, or `None` at the deadline; a free lock is given even when that has passed.
    fn wait(
        &self,
        deadline: Instant,
        free: impl Fn(&Holders) -> bool,
    ) -> Option<MutexGuard<'_, Holders>> {
        let mut holders = self.holders();
        while !free(&holders) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            holders = self
                .released
                .wait_timeout(holders, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        Some(holders)
    }
}

/// One daemon's lock on its memory repo. A waiting exclusive holder doesn't hold up shared ones.
#[derive(Debug, Clone, Default)]
pub struct RepoLock(Arc<Inner>);

impl RepoLock {
    /// Holds it with other readers; `None` when the deadline passes first.
    #[must_use]
    pub fn shared(&self, deadline: Instant) -> Option<Shared> {
        self.0.wait(deadline, |h| !h.exclusive)?.shared += 1;
        Some(Shared(Arc::new(SharedHold(Arc::clone(&self.0)))))
    }

    /// Holds it alone; `None` when the deadline passes first.
    #[must_use]
    pub fn exclusive(&self, deadline: Instant) -> Option<Exclusive> {
        self.0
            .wait(deadline, |h| !h.exclusive && h.shared == 0)?
            .exclusive = true;
        Some(Exclusive(Arc::clone(&self.0)))
    }
}

#[derive(Debug)]
struct SharedHold(Arc<Inner>);

impl Drop for SharedHold {
    fn drop(&mut self) {
        self.0.holders().shared -= 1;
        self.0.released.notify_all();
    }
}

/// A shared hold, which ends when its last clone is dropped.
#[derive(Debug, Clone)]
pub struct Shared(#[expect(dead_code, reason = "held for its drop")] Arc<SharedHold>);

/// An exclusive hold, which ends when dropped.
#[derive(Debug)]
pub struct Exclusive(Arc<Inner>);

impl Drop for Exclusive {
    fn drop(&mut self) {
        self.0.holders().exclusive = false;
        self.0.released.notify_all();
    }
}
