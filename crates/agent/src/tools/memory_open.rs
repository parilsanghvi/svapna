//! `memory_open { id }` (M3 MO): one memory at the task's commit; the loop reads it, never the tool runner.

use serde::Deserialize;

/// The arguments of `memory_open`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "Open one svapna memory by its id, taken from the Memory section or from another memory's links. Returns its text, code references and links. Memories are notes from past work: check them against the code before you rely on them."
)]
pub struct MemoryOpenArgs {
    /// The memory's 8-character id.
    pub id: String,
}

/// The one answer for every id the task can't open, whatever the reason (MO5).
pub const NO_SUCH_MEMORY: &str = "No such memory.";

/// The answer for a memory over its size cap (MO6).
pub const TOO_LARGE: &str = "That memory is too large to open.";

/// The display of an id that names no memory at all (MO8).
pub const NO_SUCH_DISPLAY: &str = "memory_open: no such memory";

/// The display of every other call; earlier tasks' stubs copy it, so it holds no memory text (MO8).
#[must_use]
pub fn display(id: &str) -> String {
    format!("memory_open {id}")
}
