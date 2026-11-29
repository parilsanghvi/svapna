//! The store's typed errors.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::chat::UserMessageError;
use crate::ids::{ChatId, InvalidId};

/// Everything a store operation can fail with. Messages name store files
/// and ids, never record content.
#[derive(Debug)]
pub enum StoreError {
    /// An id or provider name outside its allowed form (D4). No file was
    /// touched.
    InvalidId(InvalidId),
    /// A record or whole file has a higher schema version `v` than this
    /// build knows (R1, S7, S29).
    NewerFormat {
        /// The file.
        file: PathBuf,
        /// The version found.
        version: u64,
    },
    /// A line that is not the last line of an append-only file cannot be
    /// read as a record (R4, S5). `line` is 1-based.
    CorruptLine {
        /// The file.
        file: PathBuf,
        /// The 1-based line number.
        line: usize,
    },
    /// A whole file (`meta.json`, a project file) is missing, unreadable,
    /// or does not match its name (S6). svapna never rebuilds it silently.
    Damaged {
        /// The file.
        file: PathBuf,
        /// What is wrong, in a few words.
        reason: &'static str,
    },
    /// The file stayed locked or shared by another process for the whole
    /// 2-second retry window (R6, S8).
    Locked {
        /// The file.
        file: PathBuf,
    },
    /// Any other I/O failure.
    Io {
        /// The file or folder.
        file: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// No chat with that id exists, or it was deleted (S20).
    ChatNotFound(ChatId),
    /// A chat delete stopped part way (S8). What it removed stays removed;
    /// `remaining` lists what is left, and a repeat delete finishes it.
    DeleteIncomplete {
        /// The chat.
        chat_id: ChatId,
        /// The files and folders still there.
        remaining: Vec<PathBuf>,
    },
    /// A user message was rejected (R7, S23).
    InvalidUserMessage(UserMessageError),
}

impl StoreError {
    /// The store file this error is about, if any.
    #[must_use]
    pub fn file(&self) -> Option<&std::path::Path> {
        match self {
            Self::NewerFormat { file, .. }
            | Self::CorruptLine { file, .. }
            | Self::Damaged { file, .. }
            | Self::Locked { file }
            | Self::Io { file, .. } => Some(file),
            _ => None,
        }
    }

    pub(crate) fn io(file: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            file: file.into(),
            source,
        }
    }

    pub(crate) fn damaged(file: impl Into<PathBuf>, reason: &'static str) -> Self {
        Self::Damaged {
            file: file.into(),
            reason,
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(e) => e.fmt(f),
            Self::NewerFormat { file, version } => write!(
                f,
                "{} has a newer format (v {version}) than this build knows",
                file.display()
            ),
            Self::CorruptLine { file, line } => {
                write!(f, "{} line {line} is not a valid record", file.display())
            }
            Self::Damaged { file, reason } => write!(f, "{} is damaged: {reason}", file.display()),
            Self::Locked { file } => write!(
                f,
                "{} is locked by another process (retried for 2 seconds)",
                file.display()
            ),
            Self::Io { file, source } => write!(f, "{}: {source}", file.display()),
            Self::ChatNotFound(id) => write!(f, "chat {id} not found"),
            Self::DeleteIncomplete { chat_id, remaining } => write!(
                f,
                "deleting chat {chat_id} stopped with {} item(s) left",
                remaining.len()
            ),
            Self::InvalidUserMessage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidId(e) => Some(e),
            Self::InvalidUserMessage(e) => Some(e),
            _ => None,
        }
    }
}

impl From<InvalidId> for StoreError {
    fn from(e: InvalidId) -> Self {
        Self::InvalidId(e)
    }
}

impl From<UserMessageError> for StoreError {
    fn from(e: UserMessageError) -> Self {
        Self::InvalidUserMessage(e)
    }
}
