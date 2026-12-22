//! What memory's repo can be used for right now (M1 S3); the state file and the listener come with the writes.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use svapna_store::git::GuardCheck;
use svapna_store::git::modes::GitError;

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
    },
    /// The repo or a file in it is from a newer svapna (R12).
    NewerFormat {
        /// The file.
        path: String,
    },
    /// An object the trusted commit needs is missing or isn't what its id says (E2).
    CorruptObject,
    /// The reader died three times in under a minute (E3).
    ReaderFailed,
}

impl fmt::Display for UnavailableReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GitMissing => f.write_str("gitMissing"),
            Self::GitTooOld => f.write_str("gitTooOld"),
            Self::GuardFailed { check } => write!(f, "guardFailed {check}"),
            Self::NewerFormat { path } => write!(f, "newerFormat {path}"),
            Self::CorruptObject => f.write_str("corruptObject"),
            Self::ReaderFailed => f.write_str("readerFailed"),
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

/// The state, shared by everything that works on one repo.
#[derive(Debug)]
pub struct StateCell(Mutex<RepoState>);

impl StateCell {
    /// Starts in `state`.
    #[must_use]
    pub fn new(state: RepoState) -> Self {
        Self(Mutex::new(state))
    }

    fn lock(&self) -> MutexGuard<'_, RepoState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state now.
    #[must_use]
    pub fn get(&self) -> RepoState {
        self.lock().clone()
    }

    /// Moves to `state`.
    pub fn set(&self, state: RepoState) {
        *self.lock() = state;
    }

    /// The commit reads are served from: `live` when ok, `last` when held (I3, S4).
    /// # Errors
    /// [`MemoryError::Unavailable`].
    pub fn trusted(&self) -> Result<Option<CommitId>, MemoryError> {
        match &*self.lock() {
            RepoState::Ok { live } => Ok(Some(*live)),
            RepoState::Held { last, .. } => Ok(*last),
            RepoState::Unavailable { reason } => Err(MemoryError::Unavailable {
                reason: reason.clone(),
            }),
        }
    }

    /// Makes memory unavailable, keeping the first reason, and gives the error that says so.
    pub(crate) fn fail(&self, reason: UnavailableReason) -> MemoryError {
        let mut state = self.lock();
        if let RepoState::Unavailable { reason } = &*state {
            return MemoryError::Unavailable {
                reason: reason.clone(),
            };
        }
        tracing::warn!(%reason, "memory is unavailable");
        *state = RepoState::Unavailable {
            reason: reason.clone(),
        };
        MemoryError::Unavailable { reason }
    }

    /// Takes a failed Memory-mode call: a missing or old git or a failed guard makes memory unavailable (G5, G9).
    pub(crate) fn git_failed(&self, error: GitError) -> MemoryError {
        self.fail(match error {
            GitError::NotFound => UnavailableReason::GitMissing,
            GitError::TooOld => UnavailableReason::GitTooOld,
            GitError::Guard { check } => UnavailableReason::GuardFailed { check },
            GitError::NeedsExclusive => UnavailableReason::GuardFailed {
                check: GuardCheck::Config,
            },
            GitError::NewerFormat => UnavailableReason::NewerFormat {
                path: "config".to_owned(),
            },
            other => return MemoryError::Git(other),
        })
    }
}
