//! svapna's agent (P1.4): the loop, layer 1, the context builder and the read tools; chat clones (P2.2), shell execution (P2.3), the coding tools with layer 2 and the rules files (P2.4), and the task lifecycle (P2.5).

pub mod auto;
pub mod cancel;
pub mod context;
pub mod copy;
pub mod decline;
pub mod gate;
pub mod history;
pub mod memory;
pub mod permit;
pub mod plan;
pub mod project_config;
pub mod prompt;
pub mod records;
pub mod repair;
pub mod rules;
pub mod run;
#[cfg(feature = "test-support")]
pub mod seams;
pub mod shell;
pub mod summary;
pub mod tail;
pub mod task;
pub mod tools;
pub mod workspace;

use std::path::PathBuf;

use serde_json::{Map, Value, json};

pub use cancel::CancelToken;
pub use history::{ChatHistory, PROVIDER_ERROR_NOTE, RESUME_NOTE, STOPPED_NOTE, TaskMark};
pub use project_config::{
    ProjectConfigBook, ProjectConfigCause, ProjectConfigError, ProjectConfigEvent,
    ProjectConfigListener, ProjectConfigStatusListener, ProjectConfigView, config_from_wire,
    project_config_summary,
};
pub use prompt::{SystemPrompt, onboarding_prompt, system_prompt};
pub use repair::{RepairSettings, repair_history, repair_onboarding, repair_tail, state_of};
pub use rules::{RulesBook, RulesError, RulesView};
pub use run::{
    AnswerRequest, EventSink, Fullness, HeldKeysSource, InitFuture, InitGit, MarkDone,
    MarkDoneFault, OpenAsk, OutsideTools, RunEnd, RunMode, RunOutcome, RunServices, RunSettings,
    RunWorkspace, TaskRun, Writable, run_task,
};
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

/// The `tasks.jsonl` record that opens a task (T1); `model` is `None` in a chat that has none yet (Claude C3 M1).
#[must_use]
pub fn task_record<'a>(
    task_id: &str,
    started_at: &str,
    request_seq: u64,
    system_prompt_version: u32,
    model: impl Into<Option<&'a str>>,
) -> Map<String, Value> {
    let model: Option<&str> = model.into();
    to_map(json!({
        "taskId": task_id,
        "startedAt": started_at,
        "requestSeq": request_seq,
        "systemPromptVersion": system_prompt_version,
        "model": model,
    }))
}

/// The `tasks.jsonl` record of a stopped task continued by a new message (F4, H7).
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

/// Git's `core.excludesFile` or its default (H22), read from git's config files without running git.
#[must_use]
pub fn default_global_excludes() -> Option<PathBuf> {
    ignore::gitignore::gitconfig_excludes_path()
}
