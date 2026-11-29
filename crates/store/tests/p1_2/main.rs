//! P1.2 store tests (storage, config, usage meter and project identity),
//! written by the test agent from docs/specs/p1.2-storage-tests.md. Each test
//! names its case id (T-P1.2-NN). Every store is rooted at its own temp
//! folder; the real `~/.svapna` is never touched.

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
