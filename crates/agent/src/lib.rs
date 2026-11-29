//! svapna's agent (P1.4): the loop, layer 1, the context builder, and the
//! three read-only tools with their containment, secret, ignore and cap
//! rules.
//!
//! - [`run`]: the loop ([`run_task`]), with the [`EventSink`] the daemon
//!   gives it (L1 to L7, V1 to V4, K2, M5 to M8).
//! - [`tools`]: `read_file`, `list` and `search`, their schemas and layer 1
//!   checks (R1 to R5, V1).
//! - [`context`]: the system instruction and the token budgets (C1 to C5).
//! - [`history`]: the task history rebuilt from stored records (C3).
//! - [`records`]: stored records and the events they carry (M5, M6, G1).
//! - [`prompt`]: the system prompt and its version (C2).
//! - [`copy`]: what the user is told when a run stops (L7).
//! - [`cancel`]: a run's Stop signal (P1.5 S1, S2).
//! - [`tail`] and [`repair`]: where a chat's last run stands, and the
//!   repair of a cut-off run (P1.5 R1 to R4).
//! - Task records (T1, H7, P1.5 R3): [`task_record`], [`continued_record`],
//!   [`resumed_record`].

pub mod cancel;
pub mod context;
pub mod copy;
pub mod history;
pub mod prompt;
pub mod records;
pub mod repair;
pub mod run;
pub mod tail;
pub mod tools;

use std::path::PathBuf;

use serde_json::{Map, Value, json};

pub use cancel::CancelToken;
pub use history::{ChatHistory, PROVIDER_ERROR_NOTE, RESUME_NOTE, TaskMark};
pub use prompt::{SystemPrompt, system_prompt};
pub use repair::{RepairSettings, repair_history, repair_tail, state_of};
pub use run::{EventSink, RunEnd, RunOutcome, RunSettings, TaskRun, run_task};
pub use tail::{RunStart, Tail, is_provider_error_stop};

/// A new task id: a `UUIDv7` (T1).
#[must_use]
pub fn new_task_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// A new message id: a `UUIDv7` (M5).
#[must_use]
pub fn new_message_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// The `tasks.jsonl` record that opens a task (T1).
#[must_use]
pub fn task_record(
    task_id: &str,
    started_at: &str,
    request_seq: u64,
    system_prompt_version: u32,
    model: &str,
) -> Map<String, Value> {
    to_map(json!({
        "taskId": task_id,
        "startedAt": started_at,
        "requestSeq": request_seq,
        "systemPromptVersion": system_prompt_version,
        "model": model,
    }))
}

/// The `tasks.jsonl` record of a stopped task continued by a new message
/// (F4, H7).
#[must_use]
pub fn continued_record(task_id: &str, request_seq: u64, at: &str) -> Map<String, Value> {
    to_map(json!({
        "type": "continued",
        "taskId": task_id,
        "requestSeq": request_seq,
        "at": at,
    }))
}

/// The `tasks.jsonl` record of a resume after a restart (P1.5 R3).
#[must_use]
pub fn resumed_record(task_id: &str, at: &str) -> Map<String, Value> {
    to_map(json!({
        "type": "resumed",
        "taskId": task_id,
        "at": at,
    }))
}

fn to_map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// The global git excludes file for production (H22): git's
/// `core.excludesFile`, or its default location. Read from git's config
/// files, without running git.
#[must_use]
pub fn default_global_excludes() -> Option<PathBuf> {
    ignore::gitignore::gitconfig_excludes_path()
}
