//! `memory.state.json`: which memory commit svapna trusts, and the change it was making (M1 S1, S2).

use std::path::Path;

use serde_json::Value;

use crate::error::StoreError;
use crate::fsx::{read_whole_file_capped, write_whole_file};
use crate::layout::memory_state_path;

/// The most of the file that is read (S2).
const MAX_STATE: u64 = 64 * 1024;

/// What the file says; `Id` is a commit's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryState<Id> {
    /// The commit svapna last wrote or the user acknowledged.
    pub last: Option<Id>,
    /// A change to `live` that was started and not recorded as finished.
    pub pending: Option<Pending<Id>>,
}

/// A change to `live` in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending<Id> {
    /// The commit `live` moves to.
    pub commit: Id,
    /// The commit it moves from.
    pub base: Id,
}

/// The file as found at start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryStateFile<Id> {
    /// There is none.
    Missing,
    /// There is one that records nothing svapna can use.
    Unusable {
        /// It says it is from a newer svapna.
        newer: bool,
    },
    /// A usable file.
    Usable(MemoryState<Id>),
}

/// Reads the file, taking each id through `id`, which refuses anything but a full one (S2).
#[must_use]
pub fn read_memory_state<Id>(root: &Path, id: impl Fn(&str) -> Option<Id>) -> MemoryStateFile<Id> {
    let unusable = MemoryStateFile::Unusable { newer: false };
    let bytes = match read_whole_file_capped(&memory_state_path(root), MAX_STATE) {
        Ok(Some(bytes)) if bytes.len() as u64 <= MAX_STATE => bytes,
        Ok(None) => return MemoryStateFile::Missing,
        Ok(Some(_)) => return unusable,
        Err(error) => {
            tracing::warn!(%error, "the memory state file can't be read");
            return unusable;
        }
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return unusable;
    };
    let version = value.get("v");
    if version.and_then(Value::as_u64) != Some(1) {
        let newer = version.and_then(Value::as_f64).is_some_and(|v| v > 1.0);
        return MemoryStateFile::Unusable { newer };
    }
    usable(&value, id).map_or(unusable, MemoryStateFile::Usable)
}

fn usable<Id>(value: &Value, id: impl Fn(&str) -> Option<Id>) -> Option<MemoryState<Id>> {
    let commit = |value: &Value| id(value.as_str()?);
    let last = match value.get("last")? {
        Value::Null => None,
        last => Some(commit(last)?),
    };
    let pending = match value.get("pending")? {
        Value::Null => None,
        pending => Some(Pending {
            commit: commit(pending.get("commit")?)?,
            base: commit(pending.get("base")?)?,
        }),
    };
    Some(MemoryState { last, pending })
}

/// Writes the file whole, in S1's exact bytes; `at` is `YYYY-MM-DDTHH:MM:SSZ`.
/// # Errors
/// [`StoreError`]; the file is then as it was.
pub fn write_memory_state<Id: std::fmt::Display>(
    root: &Path,
    state: &MemoryState<Id>,
    at: &str,
) -> Result<(), StoreError> {
    let last = state
        .last
        .as_ref()
        .map_or_else(|| "null".to_owned(), |id| format!("\"{id}\""));
    let pending = state.pending.as_ref().map_or_else(
        || "null".to_owned(),
        |p| format!("{{\"commit\":\"{}\",\"base\":\"{}\"}}", p.commit, p.base),
    );
    let text = format!("{{\"v\":1,\"last\":{last},\"pending\":{pending},\"at\":\"{at}\"}}\n");
    write_whole_file(&memory_state_path(root), text.as_bytes())
}
