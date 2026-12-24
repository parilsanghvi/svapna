//! Memory's typed errors; no message holds a node's text (M1 Errors, N6).

use std::fmt;
use std::path::PathBuf;

use svapna_store::git::modes::GitError;

use crate::check::Problem;
use crate::ids::CommitId;
use crate::state::{LiveRef, StateName, UnavailableReason};

/// Why a call gave no answer yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotNow {
    /// Its deadline passed first (I3).
    Deadline,
    /// Memory is in this state (B1, H1).
    State(StateName),
    /// A change to `live` isn't recorded as finished yet (H1, S1).
    Pending,
}

/// Which cap stopped a read (E5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// A node or tombstone file over 64 KiB.
    File,
    /// A commit object over 64 KiB.
    Commit,
    /// A tree object over 8 MiB.
    Tree,
    /// More than 100,000 tree entries.
    Entries,
    /// More than 64 MiB read of an outside commit.
    Total,
}

impl Limit {
    /// The cap's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Commit => "commit",
            Self::Tree => "tree",
            Self::Entries => "entries",
            Self::Total => "total",
        }
    }
}

/// What could not be read, with memory's state unchanged (E2, B7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// What `live` holds, which is no commit (X3).
    Live,
    /// The commit itself.
    Commit(CommitId),
    /// A file or folder of an outside commit; the root folder is empty text.
    Path(String),
}

/// Everything a memory call can fail with.
#[derive(Debug)]
pub enum MemoryError {
    /// Memory can't be used until it is checked again (S3, S5).
    Unavailable {
        /// Why.
        reason: UnavailableReason,
    },
    /// `live` moved without svapna, so nothing may be written (S4).
    Held {
        /// Where it is now.
        live: LiveRef,
        /// The last trusted commit, when there is one.
        last: Option<CommitId>,
    },
    /// Memory isn't held, so there is no outside change to accept or put back.
    NotHeld,
    /// Nothing was trusted before the outside change, so there is nothing to put back.
    NoLast,
    /// What the user was shown is no longer so (X3, X4).
    StaleAcknowledge {
        /// Where `live` is now.
        live: LiveRef,
    },
    /// The change was made from a commit that is no longer `live` (R20).
    StaleBase {
        /// Where `live` is now.
        live: CommitId,
    },
    /// A change set with nothing in it.
    EmptyChange,
    /// A change set that leaves every file as it was.
    NoChange,
    /// A change set that isn't one svapna makes (W1, W2).
    InvalidChange {
        /// Why.
        detail: &'static str,
    },
    /// The check refused the tree; nothing was stored (R3).
    CheckFailed {
        /// Everything wrong with it.
        problems: Vec<Problem>,
    },
    /// Not answered in time; nothing changed (I3).
    NotNow {
        /// Why.
        reason: NotNow,
    },
    /// Not a path or entry L2 allows.
    InvalidPath {
        /// The path.
        path: String,
    },
    /// The commit has no such file.
    NotFound {
        /// The path.
        path: String,
    },
    /// Not the one form svapna writes (F2).
    NotCanonical {
        /// The file.
        path: String,
        /// The first byte that differs, when the file could be parsed.
        offset: Option<usize>,
    },
    /// Written by a newer svapna (R12).
    NewerFormat {
        /// The file.
        path: String,
    },
    /// Over a cap (E5).
    TooLarge {
        /// The file or folder, or the id of a commit over its own cap.
        path: String,
        /// The cap.
        what: Limit,
    },
    /// Not readable, and not the trusted commit's fault (E2, B7).
    Unreadable {
        /// What.
        what: Unreadable,
    },
    /// git failed (G10).
    Git(GitError),
    /// A file of svapna's could not be read or written.
    Io {
        /// The file.
        path: PathBuf,
    },
}

impl MemoryError {
    pub(crate) const DEADLINE: Self = Self::NotNow {
        reason: NotNow::Deadline,
    };
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable { reason } => write!(f, "memory is unavailable: {reason}"),
            Self::Held { live, .. } => {
                write!(f, "memory was changed outside svapna; live is {live}")
            }
            Self::NotHeld => f.write_str("memory has no outside change"),
            Self::NoLast => f.write_str("memory has no earlier commit to go back to"),
            Self::StaleAcknowledge { live } => {
                write!(f, "memory's outside change moved on; live is {live}")
            }
            Self::StaleBase { live } => write!(f, "memory has moved on to {live}"),
            Self::EmptyChange => f.write_str("nothing to change"),
            Self::NoChange => f.write_str("the change leaves memory as it was"),
            Self::InvalidChange { detail } => write!(f, "not a change svapna makes: {detail}"),
            Self::CheckFailed { problems } => {
                write!(f, "the check found {} problems", problems.len())
            }
            Self::NotNow { reason } => match reason {
                NotNow::Deadline => f.write_str("memory did not answer in time"),
                NotNow::State(state) => write!(f, "not while memory is {}", state.as_str()),
                NotNow::Pending => f.write_str("not while a memory change is unfinished"),
            },
            Self::InvalidPath { path } => write!(f, "not a memory path: {path:?}"),
            Self::NotFound { path } => write!(f, "no such memory file: {path}"),
            Self::NotCanonical { path, offset } => match offset {
                Some(at) => write!(f, "{path} is not in svapna's form at byte {at}"),
                None => write!(f, "{path} is not in svapna's form"),
            },
            Self::NewerFormat { path } => write!(f, "{path} is from a newer svapna"),
            Self::TooLarge { path, what } => write!(f, "{path} is over a cap: {what:?}"),
            Self::Unreadable { what } => match what {
                Unreadable::Live => f.write_str("live can't be read"),
                Unreadable::Commit(id) => write!(f, "commit {id} can't be read"),
                Unreadable::Path(path) => write!(f, "{path:?} can't be read"),
            },
            Self::Git(e) => write!(f, "{e}"),
            Self::Io { path } => write!(f, "{} can't be read or written", path.display()),
        }
    }
}

impl std::error::Error for MemoryError {}

/// Whether `live` moved in a dream run's write that failed (V2.5 D1 MA1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// It didn't.
    No,
    /// It couldn't be read again, or holds something else now.
    Unknown,
}

/// Why a dream run's write failed.
#[derive(Debug)]
pub struct RunWriteError {
    /// The failure.
    pub error: MemoryError,
    /// Whether `live` moved.
    pub moved: Moved,
}

impl From<MemoryError> for RunWriteError {
    fn from(error: MemoryError) -> Self {
        Self {
            error,
            moved: Moved::No,
        }
    }
}

impl fmt::Display for RunWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for RunWriteError {}
