//! svapna's project memory: a graph of Markdown files in a local git repo only svapna writes (M1).

mod check;
mod error;
mod fresh;
mod gc;
#[macro_use]
mod header;
mod ids;
pub mod layout;
mod lock;
mod node;
mod operation;
mod outside;
mod read;
mod repo;
mod start;
mod state;
mod tombstone;
mod trailers;
mod write;

#[cfg(feature = "test-support")]
pub use check::StubHook;
pub use check::{
    CheckHook, Detail, Problem, Record, RedactionValues, RefResults, TreeView, WriteInputs,
};
pub use error::{Limit, MemoryError, NotNow, Unreadable};
pub use header::{Date, Timestamp};
pub use ids::{CommitId, Hash, NodeId};
pub use layout::{MemoryPath, PathKind, Scope, ScopeKind};
pub use lock::{Exclusive, RepoLock, Shared};
pub use node::{Author, CodeRef, Evidence, Kind, Link, MAX_FILE, NodeFile, Rel, Source, new_root};
#[cfg(feature = "test-support")]
pub use operation::{Seams, Step};
pub use read::{
    EntryState, FileEntry, History, HistoryEntry, MAX_HISTORY, MemoryReader, Oddity, Outline, Tree,
    Unexpected,
};
pub use repo::MemoryRepo;
pub use state::{LiveRef, MemoryStatus, RepoState, StateCell, StateName, UnavailableReason};
pub use tombstone::{DeleteReason, Tombstone};
pub use trailers::{Action, Actor, Trailers};
pub use write::{Change, ChangeSet, MAX_CHANGES};
