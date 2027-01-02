//! svapna's project memory: a graph of Markdown files in a local git repo only svapna writes (M1).

mod error;
mod fresh;
mod gc;
#[macro_use]
mod header;
mod check;
mod copy;
mod ids;
mod index;
pub mod layout;
pub mod limits;
mod lock;
mod node;
mod operation;
mod outside;
mod read;
mod render;
mod repo;
mod resolve;
mod start;
mod state;
mod text;
mod tombstone;
mod trailers;
mod write;

#[cfg(feature = "test-support")]
pub use check::StubHook;
pub use check::{
    CheckHook, Detail, MemoryChecker, Problem, Record, RedactionValues, RefResult, RefResults,
    TreeView, Unchecked, WriteInputs, new_refs, title_key,
};
pub use error::{Limit, MemoryError, Moved, NotNow, RunWriteError, Unreadable};
pub use header::{Date, Format, Timestamp};
pub use ids::{CommitId, Hash, NodeId};
pub use index::IndexText;
pub use layout::{MemoryPath, PathKind, Scope, ScopeKind};
pub use lock::{Exclusive, RepoLock, Shared};
pub use node::{Author, CodeRef, Evidence, Kind, Link, MAX_FILE, NodeFile, Rel, Source, new_root};
#[cfg(feature = "test-support")]
pub use operation::{Seams, Step};
pub use read::{
    EntryState, FileEntry, History, HistoryEntry, Line, LineCommit, MAX_HISTORY, MemoryReader,
    Oddity, Outline, Tree, Unclear, Unexpected,
};
pub use render::{
    Conflicts, Header, Lengths, MemoryView, estimate_tokens, render_entries, render_entry,
    render_open,
};
pub use repo::MemoryRepo;
pub use resolve::{
    AtCommit, AtTip, Checkout, CheckoutGit, CheckoutRead, Head, NoHead, RefState, Resolver,
    SymbolState, Tip, Until,
};
pub use state::{LiveRef, MemoryStatus, RepoState, StateCell, StateName, UnavailableReason};
pub use text::{BadCharacter, TextKind, check_text, escape_line};
pub use tombstone::{DeleteReason, Tombstone, WITHHELD};
pub use trailers::{Action, Actor, Trailers};
pub use write::{Change, ChangeSet, MAX_CHANGES};
