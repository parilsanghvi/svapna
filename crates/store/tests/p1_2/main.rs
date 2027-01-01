//! P1.2 store tests (docs/specs/p1.2-storage-tests.md); every store is rooted at its own temp folder, never the real `~/.svapna`.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

mod support;

mod chats;
mod config;
mod crash;
mod d10a;
mod deletes;
mod flushed;
mod git_seams;
mod ids;
mod jsonl;
mod local_check;
mod locks;
mod o1;
mod o2;
mod o7;
mod perf_gold;
mod perf_probe;
mod perf_stream;
mod pol3;
mod projects;
mod recorder_exe;
mod sidebar;
mod ui2;
mod usage;
