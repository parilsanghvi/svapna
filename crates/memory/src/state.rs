//! What memory's repo can be used for right now, and who hears when that changes (M1 S3, I2).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use svapna_store::git::modes::GitError;
use svapna_store::git::{GuardCheck, GuardFound, logged_path};
use svapna_store::memory_state::Pending;

use crate::check::Problem;
use crate::error::MemoryError;
use crate::ids::CommitId;

/// What `refs/heads/live` holds (E8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveRef {
    /// A commit.
    At(CommitId),
    /// Nothing: the ref is in neither ref file.
    Absent,
    /// Anything else: a symbolic ref, other content, or no readable commit.
    Foreign,
}

impl fmt::Display for LiveRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(commit) => write!(f, "{commit}"),
            Self::Absent => f.write_str("absent"),
            Self::Foreign => f.write_str("foreign"),
        }
    }
}

/// Why memory can't be used (S3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnavailableReason {
    /// git is missing or doesn't run.
    GitMissing,
    /// git is too old.
    GitTooOld,
    /// A check on the repo failed (G5, G6).
    GuardFailed {
        /// The check.
        check: GuardCheck,
        /// What it found, when it could name it.
        found: Option<GuardFound>,
        /// Whether Windows refused to open a file for now, so that another look may go well (issue 349).
        is_unread: bool,
    },
    /// svapna recorded a commit, but the repo is gone (K3).
    RepoMissing,
    /// The repo or a file in it is from a newer svapna (R12).
    NewerFormat {
        /// The file.
        path: String,
    },
    /// An object the trusted commit needs is missing or isn't what its id says (E2).
    CorruptObject,
    /// The reader died three times in under a minute (E3).
    ReaderFailed,
    /// The trusted commit failed the check at start (K8).
    StartCheckFailed {
        /// Everything wrong with it.
        problems: Vec<Problem>,
    },
    /// A file or git call svapna needs at start failed.
    IoFailed,
}

impl UnavailableReason {
    /// Whether only a file that couldn't be opened stands in the way, and nothing wrong was read.
    #[must_use]
    pub const fn is_unread(&self) -> bool {
        matches!(
            self,
            Self::GuardFailed {
                is_unread: true,
                ..
            }
        )
    }

    /// Its name, with nothing of what it holds.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::GitMissing => "gitMissing",
            Self::GitTooOld => "gitTooOld",
            Self::GuardFailed { .. } => "guardFailed",
            Self::RepoMissing => "repoMissing",
            Self::NewerFormat { .. } => "newerFormat",
            Self::CorruptObject => "corruptObject",
            Self::ReaderFailed => "readerFailed",
            Self::StartCheckFailed { .. } => "startCheckFailed",
            Self::IoFailed => "ioFailed",
        }
    }
}

impl fmt::Display for UnavailableReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())?;
        match self {
            Self::GuardFailed { check, .. } => write!(f, " {check}"),
            Self::NewerFormat { path } => write!(f, " {path}"),
            Self::StartCheckFailed { problems } => write!(f, " with {} problems", problems.len()),
            _ => Ok(()),
        }
    }
}

/// The repo's state (S3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoState {
    /// `live` is the commit svapna last wrote or the user acknowledged.
    Ok {
        /// That commit.
        live: CommitId,
    },
    /// `live` moved without svapna (Q20).
    Held {
        /// Where it is now.
        live: LiveRef,
        /// The last trusted commit, when there is one.
        last: Option<CommitId>,
    },
    /// Nothing can be read or written (S5).
    Unavailable {
        /// Why.
        reason: UnavailableReason,
    },
}

impl RepoState {
    /// The state `live` and `last` make together (K8).
    pub(crate) fn of(live: LiveRef, last: Option<CommitId>) -> Self {
        match (live, last) {
            (LiveRef::At(live), Some(last)) if live == last => Self::Ok { live },
            _ => Self::Held { live, last },
        }
    }
}

words! {
    /// The state's name.
    StateName {
        /// Reads and writes both work.
        Ok = "ok",
        /// Reads give the last trusted commit; writes are refused.
        Held = "held",
        /// Neither works.
        Unavailable = "unavailable",
    }
}

/// The state as the app shows it (I2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryStatus {
    /// Which state.
    pub state: StateName,
    /// Why, when unavailable.
    pub reason: Option<UnavailableReason>,
    /// Where `live` was when svapna last looked.
    pub live: LiveRef,
    /// The last trusted commit, when one is known.
    pub last: Option<CommitId>,
    /// Whether the user may set this memory aside and start again (B1).
    pub can_start_fresh: bool,
}

/// Called on the thread that changed the state, so it must not wait for memory.
type Listener = Arc<dyn Fn(MemoryStatus) + Send + Sync>;

struct Inner {
    state: RepoState,
    /// The start steps are running, so nobody may act on `state` yet.
    starting: bool,
    /// The state the listeners know; `None` before the first start ends.
    told: Option<RepoState>,
    /// `live` and `last` as last known, which an unavailable state doesn't say.
    known: (LiveRef, Option<CommitId>),
    pending: Option<Pending<CommitId>>,
    listeners: Vec<Listener>,
    news: VecDeque<(MemoryStatus, Vec<Listener>)>,
    telling: bool,
}

impl Inner {
    fn new(state: RepoState, starting: bool) -> Self {
        let mut inner = Self {
            told: (!starting).then(|| state.clone()),
            state: state.clone(),
            starting,
            known: (LiveRef::Absent, None),
            pending: None,
            listeners: Vec::new(),
            news: VecDeque::new(),
            telling: false,
        };
        inner.enter(state);
        inner
    }

    fn enter(&mut self, state: RepoState) {
        match &state {
            RepoState::Ok { live } => self.known = (LiveRef::At(*live), Some(*live)),
            RepoState::Held { live, last } => self.known = (*live, *last),
            RepoState::Unavailable { .. } => {}
        }
        self.state = state;
    }

    fn status(&self) -> MemoryStatus {
        let (state, reason) = match &self.state {
            RepoState::Ok { .. } => (StateName::Ok, None),
            RepoState::Held { .. } => (StateName::Held, None),
            RepoState::Unavailable { reason } => (StateName::Unavailable, Some(reason.clone())),
        };
        let (live, last) = self.known;
        let can_start_fresh = match &reason {
            Some(UnavailableReason::GitMissing | UnavailableReason::GitTooOld) => false,
            Some(_) => true,
            None => state == StateName::Held && last.is_none(),
        };
        MemoryStatus {
            state,
            reason,
            live,
            last,
            can_start_fresh,
        }
    }

    /// Queues the state for the listeners, unless they know it.
    fn announce(&mut self) {
        if self.starting || self.told.as_ref() == Some(&self.state) {
            return;
        }
        self.told = Some(self.state.clone());
        let status = self.status();
        let last = status.last.map_or_default(|id| id.to_string());
        let (state, live) = (status.state.as_str(), status.live);
        if let Some(
            reason @ UnavailableReason::GuardFailed {
                found: Some(found), ..
            },
        ) = &status.reason
        {
            let path = logged_path(&found.inside);
            let found = found.what.name();
            tracing::warn!(state, %reason, found, path, %live, last, "memory's state changed");
        } else if let Some(reason) = &status.reason {
            tracing::warn!(state, %reason, %live, last, "memory's state changed");
        } else {
            tracing::info!(state, %live, last, "memory's state changed");
        }
        self.news.push_back((status, self.listeners.clone()));
    }
}

/// The state, shared by everything that works on one repo.
pub struct StateCell {
    inner: Mutex<Inner>,
    ready: Condvar,
}

impl StateCell {
    /// Starts in `state`.
    #[must_use]
    pub fn new(state: RepoState) -> Self {
        Self {
            inner: Mutex::new(Inner::new(state, false)),
            ready: Condvar::new(),
        }
    }

    /// Starts with the start steps still to run.
    pub(crate) fn starting(listener: Listener) -> Self {
        let mut inner = Inner::new(RepoState::of(LiveRef::Absent, None), true);
        inner.listeners.push(listener);
        Self {
            inner: Mutex::new(inner),
            ready: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state now.
    #[must_use]
    pub fn get(&self) -> RepoState {
        self.lock().state.clone()
    }

    /// Moves to `state`.
    pub fn set(&self, state: RepoState) {
        self.change(|inner| inner.enter(state));
    }

    /// Moves to the commit svapna just wrote; from `ok` that is no change of state, so no listener is called.
    pub(crate) fn wrote(&self, commit: CommitId) {
        self.change(|inner| {
            let was_ok = matches!(inner.state, RepoState::Ok { .. });
            inner.enter(RepoState::Ok { live: commit });
            if was_ok && !inner.starting {
                inner.told = Some(inner.state.clone());
            }
        });
    }

    /// Takes what `live` holds now; svapna's own unrecorded move of it is no outside change (S4, X1).
    pub(crate) fn saw(&self, live: LiveRef) {
        self.change(|inner| {
            let last = match &inner.state {
                RepoState::Ok { live } => Some(*live),
                RepoState::Held { last, .. } => *last,
                RepoState::Unavailable { .. } => return,
            };
            if inner.pending.is_none_or(|p| live != LiveRef::At(p.commit)) {
                inner.enter(RepoState::of(live, last));
            }
        });
    }

    /// Starts the start steps again; everyone else waits for them to end.
    pub(crate) fn restart(&self) {
        let mut inner = self.lock();
        inner.starting = true;
        inner.pending = None;
        inner.enter(RepoState::of(LiveRef::Absent, None));
    }

    /// Forgets the memory that was only partly set aside (B5).
    pub(crate) fn lost(&self) {
        self.change(|inner| {
            inner.pending = None;
            inner.known = (LiveRef::Absent, None);
            inner.enter(RepoState::Unavailable {
                reason: UnavailableReason::IoFailed,
            });
        });
    }

    /// Ends the start steps with the state they left.
    pub(crate) fn started(&self) {
        self.change(|inner| inner.starting = false);
        self.ready.notify_all();
    }

    /// Waits for the start steps to end; `false` when the deadline passes first.
    pub(crate) fn wait(&self, deadline: Option<Instant>) -> bool {
        let mut inner = self.lock();
        while inner.starting {
            inner = if let Some(deadline) = deadline {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return false;
                }
                self.ready
                    .wait_timeout(inner, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            } else {
                self.ready
                    .wait(inner)
                    .unwrap_or_else(PoisonError::into_inner)
            };
        }
        true
    }

    pub(crate) fn status(&self) -> MemoryStatus {
        self.lock().status()
    }

    pub(crate) fn listen(&self, listener: Listener) {
        self.lock().listeners.push(listener);
    }

    /// The change that was recorded as started and not yet as finished (S1).
    pub(crate) fn pending(&self) -> Option<Pending<CommitId>> {
        self.lock().pending
    }

    pub(crate) fn set_pending(&self, pending: Option<Pending<CommitId>>) {
        self.lock().pending = pending;
    }

    fn change(&self, change: impl FnOnce(&mut Inner)) {
        let mut inner = self.lock();
        change(&mut inner);
        inner.announce();
        drop(inner);
        self.tell();
    }

    /// Calls the listeners in order, one status at a time; a change made meanwhile is told by whoever is already telling.
    fn tell(&self) {
        struct Telling<'a>(&'a StateCell);
        impl Drop for Telling<'_> {
            fn drop(&mut self) {
                self.0.lock().telling = false;
            }
        }
        loop {
            let mut inner = self.lock();
            if inner.telling {
                return;
            }
            let Some((status, listeners)) = inner.news.pop_front() else {
                return;
            };
            inner.telling = true;
            drop(inner);
            let _telling = Telling(self);
            for listener in listeners {
                listener(status.clone());
            }
        }
    }

    /// The commit reads are served from: `live` when ok, `last` when held (I3, S4).
    /// # Errors
    /// [`MemoryError::Unavailable`].
    pub fn trusted(&self) -> Result<Option<CommitId>, MemoryError> {
        match &self.lock().state {
            RepoState::Ok { live } => Ok(Some(*live)),
            RepoState::Held { last, .. } => Ok(*last),
            RepoState::Unavailable { reason } => Err(MemoryError::Unavailable {
                reason: reason.clone(),
            }),
        }
    }

    /// Makes memory unavailable, keeping the first reason, and gives the error that says so.
    pub(crate) fn fail(&self, reason: UnavailableReason) -> MemoryError {
        let mut kept = reason;
        self.change(|inner| {
            if let RepoState::Unavailable { reason } = &inner.state {
                kept = reason.clone();
            } else {
                let reason = kept.clone();
                inner.enter(RepoState::Unavailable { reason });
            }
        });
        MemoryError::Unavailable { reason: kept }
    }

    /// Makes memory unavailable for a broken object below `commit`; `None`, with no change, when that isn't the trusted commit now (MR23).
    pub(crate) fn corrupt(&self, commit: CommitId) -> Option<MemoryError> {
        let mut found = None;
        self.change(|inner| {
            let trusted = match &inner.state {
                RepoState::Ok { live } => Some(*live),
                RepoState::Held { last, .. } => *last,
                RepoState::Unavailable { reason } => {
                    found = Some(reason.clone());
                    return;
                }
            };
            if trusted == Some(commit) {
                let reason = UnavailableReason::CorruptObject;
                found = Some(reason.clone());
                inner.enter(RepoState::Unavailable { reason });
            }
        });
        found.map(|reason| MemoryError::Unavailable { reason })
    }

    /// Takes a failed Memory-mode call: a missing or old git or a failed guard makes memory unavailable (G5, G9).
    pub(crate) fn git_failed(&self, error: GitError) -> MemoryError {
        self.fail(match error {
            GitError::NotFound => UnavailableReason::GitMissing,
            GitError::TooOld => UnavailableReason::GitTooOld,
            GitError::Guard {
                check,
                found,
                is_unread,
            } => UnavailableReason::GuardFailed {
                check,
                found,
                is_unread,
            },
            GitError::NeedsExclusive => UnavailableReason::GuardFailed {
                check: GuardCheck::Config,
                found: None,
                is_unread: false,
            },
            GitError::NewerFormat => UnavailableReason::NewerFormat {
                path: "config".to_owned(),
            },
            other => return MemoryError::Git(other),
        })
    }
}
