//! The repo-access lock: reads share it, and whatever changes `memory.git` holds it alone (M1 W3).

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use svapna_store::git::modes::{Access, Operation};

#[derive(Debug, Default)]
struct Holders {
    shared: usize,
    exclusive: bool,
    /// How many wait to hold it alone; new readers let them go first.
    waiting: usize,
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

    /// Waits until `free` says so, and says whether it did before the deadline; a free lock is given even when that has passed.
    fn wait<'a>(
        &self,
        mut holders: MutexGuard<'a, Holders>,
        deadline: Option<Instant>,
        free: impl Fn(&Holders) -> bool,
    ) -> (MutexGuard<'a, Holders>, bool) {
        while !free(&holders) {
            holders = if let Some(deadline) = deadline {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return (holders, false);
                }
                self.released
                    .wait_timeout(holders, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            } else {
                self.released
                    .wait(holders)
                    .unwrap_or_else(PoisonError::into_inner)
            };
        }
        (holders, true)
    }
}

/// One daemon's lock on its memory repo. Once someone waits to hold it alone, new readers wait too, so a steady run of reads can't keep a write out.
#[derive(Debug, Clone, Default)]
pub struct RepoLock(Arc<Inner>);

impl RepoLock {
    /// Holds it with other readers; `None` when the deadline passes first.
    #[must_use]
    pub fn shared(&self, deadline: Instant) -> Option<Shared> {
        let (mut holders, free) = self.0.wait(self.0.holders(), Some(deadline), |h| {
            !h.exclusive && h.waiting == 0
        });
        if !free {
            return None;
        }
        holders.shared += 1;
        Some(Shared(Arc::new(SharedHold(Arc::clone(&self.0)))))
    }

    /// Holds it alone; `None` when the deadline passes first.
    #[must_use]
    pub fn exclusive(&self, deadline: Instant) -> Option<Exclusive> {
        self.alone(Some(deadline))
    }

    /// Holds it alone, however long that takes; every reader's hold is bounded by its own deadline.
    pub(crate) fn exclusive_wait(&self) -> Exclusive {
        loop {
            if let Some(held) = self.alone(None) {
                return held;
            }
        }
    }

    fn alone(&self, deadline: Option<Instant>) -> Option<Exclusive> {
        let mut holders = self.0.holders();
        holders.waiting += 1;
        let (mut holders, free) = self
            .0
            .wait(holders, deadline, |h| !h.exclusive && h.shared == 0);
        holders.waiting -= 1;
        if !free {
            drop(holders);
            self.0.released.notify_all();
            return None;
        }
        holders.exclusive = true;
        Some(Exclusive(Arc::new(ExclusiveHold(Arc::clone(&self.0)))))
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

#[derive(Debug)]
struct ExclusiveHold(Arc<Inner>);

impl Drop for ExclusiveHold {
    fn drop(&mut self) {
        self.0.holders().exclusive = false;
        self.0.released.notify_all();
    }
}

/// An exclusive hold, which ends when its last clone is dropped.
#[derive(Debug, Clone)]
pub struct Exclusive(#[expect(dead_code, reason = "held for its drop")] Arc<ExclusiveHold>);

/// How whoever asks the reader holds the lock; a clone goes with each request, so the lock outlives a request its caller gave up on.
#[derive(Debug, Clone)]
pub(crate) enum Hold {
    Shared(#[expect(dead_code, reason = "held for its drop")] Shared),
    /// Inside an operation whose folder checks passed.
    Exclusive(
        #[expect(dead_code, reason = "held for its drop")] Exclusive,
        Arc<Operation>,
    ),
}

impl Hold {
    pub(crate) fn access(&self) -> Access<'_> {
        match self {
            Self::Shared(_) => Access::Shared,
            Self::Exclusive(_, operation) => Access::Exclusive(operation),
        }
    }
}
