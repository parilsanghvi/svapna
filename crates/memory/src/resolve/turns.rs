//! Work done for those who wait for it: ended when nobody does, shared by equal requests, one at a time for a project (M2 ST7).

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use svapna_store::ProjectId;
use svapna_store::git::run::Cancel;

use crate::check::Unchecked;
use crate::resolve::stale::{Ask, RefState};

/// How often a waiter looks whether it was cancelled.
const LOOK: Duration = Duration::from_millis(20);
/// What work past its deadline gets to end its git and hand over what it has.
const GRACE: Duration = Duration::from_secs(1);

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

enum Outcome<T> {
    Working,
    Done(T),
    /// It ended without an answer.
    Broken,
}

/// One piece of work and how many wait for it.
struct Work<T> {
    state: Mutex<(usize, Outcome<T>)>,
    ended: Condvar,
}

impl<T> fmt::Debug for Work<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Work")
    }
}

impl<T> Cancel for Work<T> {
    fn is_cancelled(&self) -> bool {
        locked(&self.state).0 == 0
    }
}

impl<T: Clone + Send + 'static> Work<T> {
    /// Work with one waiter.
    fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new((1, Outcome::Working)),
            ended: Condvar::new(),
        })
    }

    /// One more waiter, unless everyone has given up already.
    fn join(&self) -> bool {
        let mut state = locked(&self.state);
        let alive = state.0 > 0;
        state.0 += usize::from(alive);
        alive
    }

    /// Does the work on a thread of its own, so that no slow disk can hold a waiter past its deadline.
    fn start(self: &Arc<Self>, work: impl FnOnce(&Self) -> T + Send + 'static) {
        let end = End(Arc::clone(self));
        let subscriber = tracing::dispatcher::get_default(Clone::clone);
        let started = thread::Builder::new().spawn(move || {
            let answer = tracing::dispatcher::with_default(&subscriber, || work(&end.0));
            locked(&end.0.state).1 = Outcome::Done(answer);
        });
        if let Err(error) = started {
            tracing::warn!(%error, "no thread could be started to read a checkout");
        }
    }

    fn wait(&self, deadline: Instant, cancel: &dyn Cancel) -> Result<T, Unchecked> {
        let mut state = locked(&self.state);
        let answer = loop {
            match &state.1 {
                Outcome::Done(answer) => break Ok(answer.clone()),
                Outcome::Broken => break Err(Unchecked::GitFailed),
                Outcome::Working if cancel.is_cancelled() => break Err(Unchecked::Cancelled),
                Outcome::Working if Instant::now() > deadline + GRACE => {
                    break Err(Unchecked::TimedOut);
                }
                Outcome::Working => {}
            }
            let waited = self.ended.wait_timeout(state, LOOK);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        };
        state.0 -= 1;
        answer
    }
}

/// Tells the waiters when the work ends, however it ends.
struct End<T>(Arc<Work<T>>);

impl<T> Drop for End<T> {
    fn drop(&mut self) {
        let mut state = locked(&self.0.state);
        if matches!(state.1, Outcome::Working) {
            state.1 = Outcome::Broken;
        }
        drop(state);
        self.0.ended.notify_all();
    }
}

/// Does `work` for one caller, who gets an answer by its deadline.
pub(super) fn on_a_thread<T: Clone + Send + 'static>(
    deadline: Instant,
    cancel: &dyn Cancel,
    work: impl FnOnce(&dyn Cancel) -> T + Send + 'static,
) -> Result<T, Unchecked> {
    if cancel.is_cancelled() {
        return Err(Unchecked::Cancelled);
    }
    let this = Work::new();
    this.start(|given_up| work(given_up));
    this.wait(deadline, cancel)
}

type States = Result<Vec<RefState>, Unchecked>;

/// A project's check that runs or waits its turn.
struct Check {
    ask: Ask,
    work: Arc<Work<States>>,
}

/// Each project's checks, the one that runs first.
#[derive(Default)]
pub(super) struct Turns {
    queues: Mutex<HashMap<ProjectId, VecDeque<Arc<Check>>>>,
    moved: Condvar,
}

impl Turns {
    /// Joins an equal check that hasn't ended, or runs `check` once the project's earlier ones have.
    pub(super) fn take(
        self: &Arc<Self>,
        project: &ProjectId,
        ask: Ask,
        deadline: Instant,
        cancel: &dyn Cancel,
        check: impl FnOnce(&Ask, &dyn Cancel) -> Vec<RefState> + Send + 'static,
    ) -> States {
        if cancel.is_cancelled() {
            return Err(Unchecked::Cancelled);
        }
        let mut queues = locked(&self.queues);
        let queue = queues.entry(project.clone()).or_default();
        let same = queue.iter().find(|c| c.ask == ask && c.work.join());
        let work = if let Some(same) = same {
            let work = Arc::clone(&same.work);
            drop(queues);
            work
        } else {
            let work = Work::new();
            let mine = Arc::new(Check {
                ask,
                work: Arc::clone(&work),
            });
            queue.push_back(Arc::clone(&mine));
            drop(queues);
            let turn = Turn {
                turns: Arc::clone(self),
                project: project.clone(),
                check: mine,
            };
            work.start(move |given_up| {
                turn.wait(deadline)?;
                Ok(check(&turn.check.ask, given_up))
            });
            work
        };
        work.wait(deadline, cancel)?
    }
}

/// A place in a project's queue, given up when dropped.
struct Turn {
    turns: Arc<Turns>,
    project: ProjectId,
    check: Arc<Check>,
}

impl Turn {
    fn wait(&self, deadline: Instant) -> Result<(), Unchecked> {
        let mut queues = locked(&self.turns.queues);
        loop {
            let first = queues.get(&self.project).and_then(VecDeque::front);
            if first.is_some_and(|first| Arc::ptr_eq(first, &self.check)) {
                return Ok(());
            }
            if self.check.work.is_cancelled() {
                return Err(Unchecked::Cancelled);
            }
            if Instant::now() > deadline {
                return Err(Unchecked::TimedOut);
            }
            let waited = self.turns.moved.wait_timeout(queues, LOOK);
            queues = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut queues = locked(&self.turns.queues);
        if let Some(queue) = queues.get_mut(&self.project) {
            queue.retain(|check| !Arc::ptr_eq(check, &self.check));
            if queue.is_empty() {
                queues.remove(&self.project);
            }
        }
        drop(queues);
        self.turns.moved.notify_all();
    }
}
