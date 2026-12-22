//! svapna's project memory: a graph of Markdown files in a local git repo only svapna writes (M1).

mod error;
#[macro_use]
mod header;
mod ids;
pub mod layout;
mod lock;
mod node;
mod read;
mod state;
mod tombstone;
mod trailers;

pub use error::{Limit, MemoryError, NotNow, Unreadable};
pub use header::{Date, Timestamp};
pub use ids::{CommitId, Hash, NodeId};
pub use layout::{MemoryPath, PathKind, Scope, ScopeKind};
pub use lock::{Exclusive, RepoLock, Shared};
pub use node::{Author, CodeRef, Evidence, Kind, Link, MAX_FILE, NodeFile, Rel, Source, new_root};
pub use read::{
    EntryState, FileEntry, History, HistoryEntry, MAX_HISTORY, MemoryReader, Oddity, Outline, Tree,
    Unexpected,
};
pub use state::{LiveRef, RepoState, StateCell, UnavailableReason};
pub use tombstone::{DeleteReason, Tombstone};
pub use trailers::{Action, Actor, Trailers};
