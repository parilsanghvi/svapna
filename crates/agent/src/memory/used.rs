//! What a task did with memory: the stored-only fields of its memory calls' results, and the `memory` section of its `finished` record (M3 RC).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{Scope, TextKind, check_text};
use svapna_protocol::{TaskMemory, TaskMemoryScope};

use super::{MEMORY_FIELD, StartMemory};
use crate::task;
use crate::tools::{MEMORY_APPLIED, MEMORY_OPEN};

/// The stored-only field of a memory call's `toolResult` record: when it ended.
pub const AT_FIELD: &str = "at";

/// The most refusals a `finished` record keeps (RC2).
pub const MAX_REFUSED: usize = 200;

/// The most memories a `taskFinished` names (DV1).
pub const MAX_EVENT_MEMORIES: usize = 50;

/// Whose memory a recorded one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UsedScope {
    /// The user's.
    User,
    /// The project's.
    Project,
}

impl From<&Scope> for UsedScope {
    fn from(scope: &Scope) -> Self {
        match scope {
            Scope::User => Self::User,
            Scope::Project(_) => Self::Project,
        }
    }
}

impl From<UsedScope> for TaskMemoryScope {
    fn from(scope: UsedScope) -> Self {
        match scope {
            UsedScope::User => Self::User,
            UsedScope::Project => Self::Project,
        }
    }
}

/// Why a memory call gave nothing; the model is never told (MO5, MA4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// The task can see it, but was neither shown it nor opened it.
    NotOpened,
    /// No memory the task can see.
    Unknown,
    /// Memory couldn't be read.
    Unavailable,
    /// It is over its size cap.
    TooLarge,
}

/// The `memory` field of a `memory_open` result (RC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenField {
    /// The memory, when it was opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// The memories its links listed, in output order.
    #[serde(default)]
    pub listed: Vec<String>,
    /// Why it wasn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
    /// The run's model.
    pub model: String,
}

/// One id a call newly recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// The memory.
    pub id: String,
    /// Whose it is.
    pub scope: UsedScope,
    /// The task's Memory section listed it.
    pub in_root: bool,
    /// The task had opened it.
    pub opened: bool,
}

/// One id a call newly recorded, as its result keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewlyApplied {
    /// The memory and how the task had it.
    #[serde(flatten)]
    pub applied: Applied,
    /// Its title at the pinned commit, for the task's `taskFinished` alone (DV2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// One id a call didn't record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedId {
    /// The id as it was answered.
    pub id: String,
    /// Why.
    pub reason: Refusal,
}

/// The `memory` field of a `memory_applied` result (RC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedField {
    /// The ids it newly recorded.
    #[serde(default)]
    pub applied: Vec<NewlyApplied>,
    /// The ids it didn't.
    #[serde(default)]
    pub refused: Vec<RefusedId>,
    /// The agent's note, kept only with a new id (MA3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The run's model.
    pub model: String,
}

/// The stored-only fields of a memory call's result.
#[must_use]
pub fn result_fields(field: &impl Serialize, at: String) -> Map<String, Value> {
    let mut out = Map::new();
    let field = serde_json::to_value(field).unwrap_or(Value::Null);
    out.insert(MEMORY_FIELD.to_owned(), field);
    out.insert(AT_FIELD.to_owned(), Value::String(at));
    out
}

/// Whether a `toolResult` record gave the model a memory's text; one that says memory is unavailable is `ok` too, and didn't (UH3, TD7).
#[must_use]
pub fn holds_memory(record: &Map<String, Value>) -> bool {
    name_of(record) == Some(MEMORY_OPEN)
        && field_of::<OpenField>(record).is_some_and(|field| field.opened.is_some())
}

/// A memory listed by ones the task opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    /// The memory.
    pub id: String,
    /// The opened ones that listed it.
    pub by: Vec<String>,
}

/// A memory the task opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    /// The memory.
    pub id: String,
    /// When it first was.
    pub at: String,
}

/// A memory the agent said shaped its work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declared {
    /// The memory and how the task had it.
    #[serde(flatten)]
    pub applied: Applied,
    /// When it was recorded.
    pub at: String,
    /// The note of that call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The model that said so.
    pub model: String,
    /// Its title then; the `finished` record doesn't keep it (RC1).
    #[serde(skip)]
    pub title: Option<String>,
}

/// An id `memory_applied` refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    /// The id and why.
    #[serde(flatten)]
    pub refused: RefusedId,
    /// When it first was.
    pub at: String,
    /// The model that asked.
    pub model: String,
}

/// What one task did with memory, each list in first-seen order (RC2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryUse {
    /// Listed by an opened memory.
    #[serde(default)]
    pub listed: Vec<Listed>,
    /// Opened.
    #[serde(default)]
    pub opened: Vec<Opened>,
    /// Recorded with `memory_applied`.
    #[serde(default)]
    pub declared: Vec<Declared>,
    /// Refused by it, once per id and reason.
    #[serde(default)]
    pub refused: Vec<Refused>,
}

impl MemoryUse {
    /// Whether a `memory_open` of this id succeeded.
    #[must_use]
    pub fn has_opened(&self, id: &str) -> bool {
        self.opened.iter().any(|o| o.id == id)
    }

    /// Whether this id is already recorded.
    #[must_use]
    pub fn has_declared(&self, id: &str) -> bool {
        self.declared.iter().any(|d| d.applied.id == id)
    }

    fn apply(&mut self, record: &Map<String, Value>) {
        let at = text(record, AT_FIELD).unwrap_or_default();
        match name_of(record) {
            Some(MEMORY_OPEN) => {
                if let Some(field) = field_of(record) {
                    self.add_open(field, at);
                }
            }
            Some(MEMORY_APPLIED) => {
                if let Some(field) = field_of(record) {
                    self.add_applied(field, at);
                }
            }
            _ => {}
        }
    }

    fn add_open(&mut self, field: OpenField, at: &str) {
        let Some(id) = field.opened else {
            return;
        };
        for listed in field.listed {
            if let Some(known) = self.listed.iter_mut().find(|l| l.id == listed) {
                if !known.by.contains(&id) {
                    known.by.push(id.clone());
                }
            } else {
                self.listed.push(Listed {
                    id: listed,
                    by: vec![id.clone()],
                });
            }
        }
        if !self.has_opened(&id) {
            self.opened.push(Opened {
                id,
                at: at.to_owned(),
            });
        }
    }

    fn add_applied(&mut self, field: AppliedField, at: &str) {
        for NewlyApplied { applied, title } in field.applied {
            if !self.has_declared(&applied.id) {
                self.declared.push(Declared {
                    applied,
                    at: at.to_owned(),
                    note: field.note.clone(),
                    model: field.model.clone(),
                    title,
                });
            }
        }
        for refused in field.refused {
            if self.refused.len() < MAX_REFUSED
                && !self.refused.iter().any(|r| r.refused == refused)
            {
                self.refused.push(Refused {
                    refused,
                    at: at.to_owned(),
                    model: field.model.clone(),
                });
            }
        }
    }
}

/// The `memory` section of a `finished` record (RC2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedMemory {
    /// What the task started with, copied from its open record.
    #[serde(flatten)]
    pub start: StartMemory,
    /// What it did.
    #[serde(flatten)]
    pub used: MemoryUse,
}

impl FinishedMemory {
    /// The section of a closing task; `None` for one that opened without memory (RC2, RC3).
    #[must_use]
    pub fn of(start: Option<&StartMemory>, book: &MemoryBook, task_id: &str) -> Option<Self> {
        Some(Self {
            start: start?.clone(),
            used: book.used_in(task_id).cloned().unwrap_or_default(),
        })
    }

    /// The declared memories as `taskFinished` names them, and how many more there were (DV1, DV2).
    #[must_use]
    pub fn named(&self) -> (Vec<TaskMemory>, usize) {
        let declared = &self.used.declared;
        let named = declared.iter().take(MAX_EVENT_MEMORIES).map(|d| {
            let title = d.title.clone();
            TaskMemory {
                id: d.applied.id.clone(),
                scope: d.applied.scope.into(),
                title: title.filter(|title| check_text(title, TextKind::Line).is_ok()),
            }
        });
        let more = declared.len().saturating_sub(MAX_EVENT_MEMORIES);
        (named.collect(), more)
    }

    /// The section a `tasks.jsonl` record holds; `None` for any but a `finished` one with it.
    #[must_use]
    pub fn in_record(record: &Map<String, Value>) -> Option<Self> {
        (text(record, "type") == Some(task::FINISHED_TYPE))
            .then(|| field_of(record))
            .flatten()
    }
}

/// A chat's memory calls, rebuilt from its records and updated on each append (IF4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryBook {
    task: Option<String>,
    used: MemoryUse,
    callers: Vec<String>,
}

impl MemoryBook {
    /// What this task did, `None` when it isn't the chat's latest.
    #[must_use]
    pub fn used_in(&self, task_id: &str) -> Option<&MemoryUse> {
        (self.task.as_deref() == Some(task_id)).then_some(&self.used)
    }

    /// Whether a task that had the memory tools called one, so the chat's next task has them whatever memory holds (TD1).
    #[must_use]
    pub fn called_when_offered(&self, tasks: &[Map<String, Value>]) -> bool {
        self.callers
            .iter()
            .any(|caller| task::start_memory_of(tasks, caller).is_some_and(|start| start.offered))
    }

    /// Applies one stored record.
    pub fn apply(&mut self, record: &Map<String, Value>) {
        match text(record, "type") {
            Some("taskState") => {
                let task = text(record, "taskId");
                if task.is_some() && self.task.as_deref() != task {
                    self.task = task.map(str::to_owned);
                    self.used = MemoryUse::default();
                }
            }
            Some("toolCall") => {
                if let (Some(MEMORY_OPEN | MEMORY_APPLIED), Some(task)) =
                    (name_of(record), &self.task)
                    && !self.callers.contains(task)
                {
                    self.callers.push(task.clone());
                }
            }
            Some("toolResult") => self.used.apply(record),
            _ => {}
        }
    }
}

fn text<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}

fn name_of(record: &Map<String, Value>) -> Option<&str> {
    text(record, "name")
}

fn field_of<T: DeserializeOwned>(record: &Map<String, Value>) -> Option<T> {
    T::deserialize(record.get(MEMORY_FIELD)?).ok()
}
