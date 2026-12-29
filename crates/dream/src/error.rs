//! Dream state's typed errors; no message holds what a file, a user or a model said (D1 F7).

use std::fmt;
use std::path::{Path, PathBuf};

use svapna_memory::MemoryError;
use svapna_store::{RunId, StoreError};

/// Why dream state can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// A file isn't what svapna writes, or is over its cap (F4, L7, N2, R3).
    Damaged {
        /// The file.
        path: PathBuf,
        /// The 1-based line, in a file of lines.
        line: Option<usize>,
    },
    /// Written by a newer svapna (F3).
    NewerFormat {
        /// The file.
        path: PathBuf,
    },
    /// A link stands where svapna's own file or folder should be (F5).
    GuardFailed {
        /// The linked entry.
        path: PathBuf,
    },
    /// It can't be read right now, as when another program holds it; the next call tries again.
    Io {
        /// The file or folder.
        path: PathBuf,
    },
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Damaged { path, line: None } => write!(f, "{} is damaged", path.display()),
            Self::Damaged {
                path,
                line: Some(line),
            } => write!(f, "{} is damaged at line {line}", path.display()),
            Self::NewerFormat { path } => {
                write!(f, "{} is from a newer svapna", path.display())
            }
            Self::GuardFailed { path } => write!(f, "{} is a link", path.display()),
            Self::Io { path } => write!(f, "{} can't be read", path.display()),
        }
    }
}

/// Everything a dream-state call can fail with.
#[derive(Debug)]
pub enum DreamError {
    /// Dream state can't be used.
    Unavailable {
        /// Why.
        reason: Reason,
    },
    /// An earlier outcome isn't settled yet (X4).
    Unapplied {
        /// Its run; none for a fresh start that was cut short (SF2).
        run: Option<RunId>,
    },
    /// The run was applied or dropped (C8).
    Ended,
    /// Another caller works on the open run (C1).
    Busy,
    /// A chat was deleted, and nothing of it may be written any more (D10a CD5).
    ChatGone,
    /// A change svapna never makes; nothing was written.
    InvalidChange {
        /// Which entry and what is wrong with it, never its content.
        detail: String,
    },
    /// A file or line would pass its cap; nothing was written (F4).
    TooLarge {
        /// The file.
        path: PathBuf,
    },
    /// Memory refused.
    Memory(MemoryError),
    /// The values no memory may hold aren't known now, so nothing was written (D3 WR9).
    SecretsUnavailable,
    /// Not in this state (SF1).
    NotAllowed,
    /// A file could not be read or written.
    Io {
        /// The file or folder.
        path: PathBuf,
    },
}

impl DreamError {
    pub(crate) fn damaged(path: &Path) -> Self {
        Self::damaged_at(path, None)
    }

    pub(crate) fn damaged_at(path: &Path, line: Option<usize>) -> Self {
        Self::Unavailable {
            reason: Reason::Damaged {
                path: path.to_path_buf(),
                line,
            },
        }
    }

    pub(crate) fn guard(path: &Path) -> Self {
        Self::Unavailable {
            reason: Reason::GuardFailed {
                path: path.to_path_buf(),
            },
        }
    }

    pub(crate) fn io(path: &Path) -> Self {
        Self::Io {
            path: path.to_path_buf(),
        }
    }

    pub(crate) fn invalid(index: usize, what: &str) -> Self {
        Self::InvalidChange {
            detail: format!("change {}: {what}", index + 1),
        }
    }

    /// The state a failed load leaves.
    pub(crate) fn reason(&self) -> Option<Reason> {
        match self {
            Self::Unavailable { reason } => Some(reason.clone()),
            Self::Io { path } => Some(Reason::Io { path: path.clone() }),
            _ => None,
        }
    }
}

impl From<StoreError> for DreamError {
    fn from(error: StoreError) -> Self {
        let path = error.file().map_or_default(Path::to_path_buf);
        match error {
            StoreError::NewerFormat { .. } => Self::Unavailable {
                reason: Reason::NewerFormat { path },
            },
            StoreError::CorruptLine { line, .. } | StoreError::LineTooLong { line, .. } => {
                Self::damaged_at(&path, Some(line))
            }
            StoreError::Damaged { .. } => Self::damaged(&path),
            error => {
                tracing::warn!(%error, "a dream file can't be read or written");
                Self::Io { path }
            }
        }
    }
}

impl From<MemoryError> for DreamError {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}

impl fmt::Display for DreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable { reason } => write!(f, "dream state is unavailable: {reason}"),
            Self::Unapplied { run: Some(run) } => write!(f, "dream run {run} isn't settled yet"),
            Self::Unapplied { run: None } => f.write_str("a fresh start isn't finished yet"),
            Self::Ended => f.write_str("the dream run has ended"),
            Self::Busy => f.write_str("another caller works on the dream run"),
            Self::ChatGone => f.write_str("a deleted chat has to leave dream state first"),
            Self::InvalidChange { detail } => write!(f, "not a change svapna makes: {detail}"),
            Self::TooLarge { path } => write!(f, "{} would be too large", path.display()),
            Self::Memory(error) => error.fmt(f),
            Self::SecretsUnavailable => {
                f.write_str("the values no memory may hold can't be read now")
            }
            Self::NotAllowed => f.write_str("not in this state"),
            Self::Io { path } => write!(f, "{} can't be read or written", path.display()),
        }
    }
}

impl std::error::Error for DreamError {}
