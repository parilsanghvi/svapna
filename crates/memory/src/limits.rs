//! How much one memory may hold (M2 SZ); a text's limit counts characters unless its name says bytes.

/// A node's or a tombstone's `title`.
pub const TITLE: usize = 80;
/// A node's `summary`.
pub const SUMMARY: usize = 200;
/// A node's `openWhen`.
pub const OPEN_WHEN: usize = 160;
/// A node's body.
pub const BODY_BYTES: usize = 3_000;
/// An evidence item's `snippet`.
pub const SNIPPET: usize = 300;
/// An evidence item's `question`.
pub const QUESTION: usize = 300;
/// A code ref's `path`.
pub const REF_PATH: usize = 300;
/// A code ref's `symbol`.
pub const REF_SYMBOL: usize = 100;
/// A code ref's `branch`.
pub const REF_BRANCH: usize = 250;
/// A dream's `model`, and its `dreamLogic`.
pub const MODEL: usize = 80;
/// The `open` links of a node or a root.
pub const OPEN_LINKS: usize = 20;
/// A node's `conflicts` links.
pub const CONFLICT_LINKS: usize = 10;
/// A node's evidence items, and a tombstone's evidence hashes.
pub const EVIDENCE: usize = 5;
/// A node's code refs.
pub const CODE_REFS: usize = 10;
/// The nodes of the user scope (SZ4).
pub const USER_NODES: usize = 200;
/// The nodes of a project.
pub const PROJECT_NODES: usize = 500;
/// The entry lines of the user scope's root (SZ6).
pub const USER_ROOT_BYTES: usize = 1_800;
/// The entry lines of a project's root.
pub const PROJECT_ROOT_BYTES: usize = 3_600;
/// What `memory_open` gives for a node, whole (M2 R19).
pub const OPEN_OUTPUT_BYTES: usize = 6_000;
