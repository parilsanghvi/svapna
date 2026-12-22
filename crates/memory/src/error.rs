//! Memory's typed errors; no message holds a node's text (M1 Errors, N6).

use std::fmt;
use std::path::PathBuf;

use svapna_store::git::modes::GitError;

use crate::ids::CommitId;
use crate::state::UnavailableReason;

/// Why a call gave no answer yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotNow {
    /// Its deadline passed first (I3).
    Deadline,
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

/// What could not be read, with memory's state unchanged (E2, B7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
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
    /// A file of svapna's could not be read.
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
            Self::NotNow { .. } => f.write_str("memory did not answer in time"),
            Self::InvalidPath { path } => write!(f, "not a memory path: {path:?}"),
            Self::NotFound { path } => write!(f, "no such memory file: {path}"),
            Self::NotCanonical { path, offset } => match offset {
                Some(at) => write!(f, "{path} is not in svapna's form at byte {at}"),
                None => write!(f, "{path} is not in svapna's form"),
            },
            Self::NewerFormat { path } => write!(f, "{path} is from a newer svapna"),
            Self::TooLarge { path, what } => write!(f, "{path} is over a cap: {what:?}"),
            Self::Unreadable { what } => match what {
                Unreadable::Commit(id) => write!(f, "commit {id} can't be read"),
                Unreadable::Path(path) => write!(f, "{path:?} can't be read"),
            },
            Self::Git(e) => write!(f, "{e}"),
            Self::Io { path } => write!(f, "{} can't be read", path.display()),
        }
    }
}

impl std::error::Error for MemoryError {}
