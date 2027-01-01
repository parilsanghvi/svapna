//! The store's typed errors.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::chat::UserMessageError;
use crate::ids::{ChatId, InvalidId};

/// Everything a store operation can fail with; messages never hold record content.
#[derive(Debug)]
pub enum StoreError {
    /// An id or provider name outside its allowed form, with no file touched (D4).
    InvalidId(InvalidId),
    /// A higher schema version `v` than this build knows (R1, S7, S29).
    NewerFormat {
        /// The file.
        file: PathBuf,
        /// The version found.
        version: u64,
    },
    /// A bad line that is not the last of an append-only file; `line` is 1-based (R4, S5).
    CorruptLine {
        /// The file.
        file: PathBuf,
        /// The 1-based line number.
        line: usize,
    },
    /// A line longer than its file's lines may be; `line` is 1-based (V2.5 D1 F4).
    LineTooLong {
        /// The file.
        file: PathBuf,
        /// The line number, or for lines still to be written which of them.
        line: usize,
    },
    /// A whole file is missing, unreadable or misnamed; svapna never rebuilds it silently (S6).
    Damaged {
        /// The file.
        file: PathBuf,
        /// What is wrong, in a few words.
        reason: &'static str,
    },
    /// Still locked or shared after the 2-second retry window (R6, S8).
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
    /// A line couldn't be put on the disk, and it couldn't be taken back out of its file either (issue 340 FS3).
    LeftBehind {
        /// The file.
        file: PathBuf,
        /// Why it couldn't be put on the disk.
        source: io::Error,
    },
    /// No chat with that id exists, or it was deleted (S20).
    ChatNotFound(ChatId),
    /// The chat has a name, so it is no unused one (pol6 RN7).
    ChatNamed(ChatId),
    /// A chat delete stopped part way; a repeat delete finishes it (S8).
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
            | Self::LineTooLong { file, .. }
            | Self::Damaged { file, .. }
            | Self::Locked { file }
            | Self::Io { file, .. }
            | Self::LeftBehind { file, .. } => Some(file),
            _ => None,
        }
    }

    pub(crate) fn io(file: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            file: file.into(),
            source,
        }
    }

    /// The same error for a file whose first `skipped` lines weren't read.
    pub(crate) fn lines_later(mut self, skipped: usize) -> Self {
        if let Self::CorruptLine { line, .. } | Self::LineTooLong { line, .. } = &mut self {
            *line += skipped;
        }
        self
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
            Self::LineTooLong { file, line } => {
                write!(f, "{} line {line} is too long", file.display())
            }
            Self::Damaged { file, reason } => write!(f, "{} is damaged: {reason}", file.display()),
            Self::Locked { file } => write!(
                f,
                "{} is locked by another process (retried for 2 seconds)",
                file.display()
            ),
            Self::Io { file, source } => write!(f, "{}: {source}", file.display()),
            Self::LeftBehind { file, source } => write!(
                f,
                "{}: {source}, and the line couldn't be taken back",
                file.display()
            ),
            Self::ChatNotFound(id) => write!(f, "chat {id} not found"),
            Self::ChatNamed(id) => write!(f, "chat {id} has a name"),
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
            Self::Io { source, .. } | Self::LeftBehind { source, .. } => Some(source),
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
