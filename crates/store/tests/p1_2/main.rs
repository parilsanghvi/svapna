//! P1.2 store tests (docs/specs/p1.2-storage-tests.md); every store is rooted at its own temp folder, never the real `~/.svapna`.

mod support;

mod chats;
mod config;
mod crash;
mod git_seams;
mod ids;
mod jsonl;
mod locks;
mod projects;
mod usage;
