//! Edits to the project's config while a task is open, as `tasks.jsonl` facts (W3; O4 E).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use svapna_policy::{ConfigEdits, Verdict};
use svapna_protocol::ProjectConfigState;
use svapna_winsys::fsinfo;

use crate::project_config::{ProjectConfigCause, ProjectConfigEvent};

/// `tasks.jsonl`'s record of one edit (W3).
pub const CONFIG_EDITED_TYPE: &str = "configEdited";
/// `tasks.jsonl`'s record of the first read in a task whose start record has no hash (Z10).
pub const CONFIG_BASELINE_TYPE: &str = "configBaseline";
/// The config's hash on a task's start record.
pub const CONFIG_HASH_FIELD: &str = "configHash";
/// The config's state on a task's start record.
pub const CONFIG_STATE_FIELD: &str = "configState";

/// What edited the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigEditKind {
    /// The app (O4 E1).
    InApp,
    /// Anything outside svapna (O4 E3).
    Outside,
    /// An agent action the user allowed (O4 E2).
    AgentWrite,
}

impl ConfigEditKind {
    fn name(self) -> &'static str {
        match self {
            Self::InApp => "inApp",
            Self::Outside => "outside",
            Self::AgentWrite => "agentWrite",
        }
    }
}

/// The config as the task last knew it (O4 E3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    /// The file's hash; `None` for no file.
    pub hash: Option<String>,
    /// Its state.
    pub state: ProjectConfigState,
}

impl Expected {
    /// Whether the config now shows an edit from outside (O4 E3).
    #[must_use]
    pub fn differs(&self, hash: Option<&str>, state: ProjectConfigState) -> bool {
        self.hash.as_deref() != hash
            || (state != ProjectConfigState::Ok && self.state == ProjectConfigState::Ok)
    }
}

/// A task's config-edit facts from its records (R5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigFacts {
    /// The last known config; `None` until something was read in the task.
    pub expected: Option<Expected>,
    in_app: bool,
    outside: bool,
    agent_write: bool,
}

impl ConfigFacts {
    /// The facts the records of `task_id` give.
    #[must_use]
    pub fn of(tasks: &[Map<String, Value>], task_id: &str) -> Self {
        let mut out = Self::default();
        for record in tasks {
            if record.get("taskId").and_then(Value::as_str) == Some(task_id) {
                out.apply(record);
            }
        }
        out
    }

    fn apply(&mut self, record: &Map<String, Value>) {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        if text("type") == Some(CONFIG_EDITED_TYPE) {
            match text("edit") {
                Some("inApp") => {
                    self.in_app |= record.get("gateChange").and_then(Value::as_bool) == Some(true);
                    self.expected = Some(Expected {
                        hash: text("hash").map(str::to_owned),
                        state: ProjectConfigState::Ok,
                    });
                }
                Some("outside") => self.outside = true,
                Some("agentWrite") => self.agent_write = true,
                _ => {}
            }
            return;
        }
        let state = record
            .get(CONFIG_STATE_FIELD)
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok());
        if let Some(state) = state.filter(|_| self.expected.is_none()) {
            self.expected = Some(Expected {
                hash: text(CONFIG_HASH_FIELD).map(str::to_owned),
                state,
            });
        }
    }

    /// The booleans O4's guard takes (O4 E5), the config as it is now telling of an edit no event did (Z8).
    #[must_use]
    pub fn edits(&self, hash: Option<&str>, state: ProjectConfigState) -> ConfigEdits {
        let missed = self
            .expected
            .as_ref()
            .is_some_and(|e| e.differs(hash, state));
        ConfigEdits {
            in_app: self.in_app,
            agent_write: self.agent_write,
            outside: self.outside || missed,
        }
    }
}

/// The fields a task's start record gains (W3).
#[must_use]
pub fn start_fields(hash: Option<&str>, state: ProjectConfigState) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(CONFIG_HASH_FIELD.to_owned(), json!(hash));
    out.insert(CONFIG_STATE_FIELD.to_owned(), json!(state));
    out
}

/// The first read in a task whose start record has no hash (Z10).
#[must_use]
pub fn baseline_record(
    task_id: &str,
    at: &str,
    hash: Option<&str>,
    state: ProjectConfigState,
) -> Map<String, Value> {
    let mut out = start_fields(hash, state);
    out.insert("type".to_owned(), Value::from(CONFIG_BASELINE_TYPE));
    out.insert("taskId".to_owned(), Value::from(task_id));
    out.insert("at".to_owned(), Value::from(at));
    out
}

fn edited(task_id: &str, at: &str, edit: ConfigEditKind) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("type".to_owned(), Value::from(CONFIG_EDITED_TYPE));
    out.insert("taskId".to_owned(), Value::from(task_id));
    out.insert("at".to_owned(), Value::from(at));
    out.insert("edit".to_owned(), Value::from(edit.name()));
    out
}

/// The record of an allowed agent action that writes the config (O4 E2).
#[must_use]
pub fn agent_write_record(task_id: &str, at: &str) -> Map<String, Value> {
    edited(task_id, at, ConfigEditKind::AgentWrite)
}

/// Whether an app write changed the gate's fields; `None` until O1's event says so (O3-P1).
fn gate_change(event: &ProjectConfigEvent) -> Option<bool> {
    let _ = event;
    None
}

/// What a config event stores on an open task (W3); `None` when it changes no fact.
#[must_use]
pub fn event_record(
    tasks: &[Map<String, Value>],
    task_id: &str,
    event: &ProjectConfigEvent,
    at: &str,
) -> Option<Map<String, Value>> {
    let hash = event.hash.as_deref();
    let with_hash = |edit| {
        let mut record = edited(task_id, at, edit);
        record.insert("hash".to_owned(), json!(hash));
        record
    };
    if event.cause == ProjectConfigCause::Set {
        let mut record = with_hash(ConfigEditKind::InApp);
        if let Some(changed) = gate_change(event) {
            record.insert("gateChange".to_owned(), Value::from(changed));
        }
        return Some(record);
    }
    let facts = ConfigFacts::of(tasks, task_id);
    let Some(expected) = &facts.expected else {
        return Some(baseline_record(task_id, at, hash, event.state));
    };
    let outside = match event.cause {
        ProjectConfigCause::Acknowledged => expected.hash.as_deref() != hash,
        _ => expected.differs(hash, event.state),
    };
    (outside && !facts.outside).then(|| with_hash(ConfigEditKind::Outside))
}

/// The task `tasks.jsonl` shows open: the last one opened, unless it ended.
#[must_use]
pub fn open_task_of(tasks: &[Map<String, Value>]) -> Option<String> {
    let last = tasks
        .iter()
        .rev()
        .find(|r| !r.contains_key("type") && r.contains_key("requestSeq"))
        .and_then(|r| r.get("taskId"))
        .and_then(Value::as_str)?;
    (!crate::task::is_ended(tasks, last)).then(|| last.to_owned())
}

/// Whether what the user allowed writes one of `files` (O1 I4): a shell command's write target or a file tool's path.
#[must_use]
pub fn writes_config(verdict: &Verdict, files: &[PathBuf]) -> bool {
    let names = |target: &str| {
        let target = Path::new(target);
        files.iter().any(|file| {
            crate::workspace::same_path(target, file)
                || final_of(file).is_some_and(|f| crate::workspace::same_path(target, &f))
        })
    };
    match &verdict.shell {
        Some(report) => report
            .commands
            .iter()
            .flat_map(|c| &c.write_targets)
            .any(|t| names(t)),
        None => crate::permit::judged_path(verdict).is_some_and(|p| names(&p)),
    }
}

/// The file's final path, through its folder when the file isn't there.
fn final_of(file: &Path) -> Option<PathBuf> {
    fsinfo::final_path(file).ok().or_else(|| {
        let folder = fsinfo::final_path(file.parent()?).ok()?;
        Some(folder.join(file.file_name()?))
    })
}
