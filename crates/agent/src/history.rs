//! The task history sent to the model (P1.4 C3, G1, G2, A9), rebuilt from
//! `messages.jsonl` records.
//!
//! A chat's records are read once when a run starts; after that every record
//! the run stores is applied here too, so the chat files are never re-read
//! per turn.
//!
//! - `userMessage`: a user message, the span texts joined.
//! - `messageStarted` to `messageEnded`: a model message, built from the
//!   `partEnd` records (text with its full text, F6) and `toolCall` records,
//!   each with its stored provider value, in stored order. Text deltas are
//!   skipped. A model message with no parts is left out (G2).
//! - `toolResult`: the result exactly as given to the model (`modelCopy`);
//!   consecutive results form one tool message, in stored order (L2).
//! - `layer1Reask`: a harness note, sent as a user-role message that is
//!   never a `userMessage` record (V2).
//! - `harnessNote` (P1.5 W4): its text, as a user-role message at its
//!   position; a resume stores one so its request never ends on a model
//!   turn. Like every user-role message it is its own content, never merged
//!   (W5), so a history rebuilt later is byte-identical (C3).

use serde_json::{Map, Value};
use svapna_protocol::TaskRunState;
use svapna_provider::{Message, Part, Role, ToolOutcome};

use crate::records::{MODEL_COPY_FIELD, PROVIDER_FIELD};
use crate::tail::Tail;

/// The last `taskState` stored in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskMark {
    /// The task.
    pub task_id: String,
    /// Its last state.
    pub state: TaskRunState,
}

/// A chat's history as the model sees it, plus the last task state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatHistory {
    messages: Vec<Message>,
    open_model: Option<Vec<Part>>,
    last_task: Option<TaskMark>,
    tail: Tail,
}

/// The harness note a resume stores after its `taskState running` (P1.5 R3,
/// W4).
pub const RESUME_NOTE: &str = "[svapna harness note, not from the user] The previous answer was cut off by a restart. Continue from where it stopped.";

/// The harness note a widened `chat.resume` stores after a provider-error stop (P1.6 I8).
pub const PROVIDER_ERROR_NOTE: &str = "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped.";

/// How every harness note begins (H1).
pub const HARNESS_NOTE_PREFIX: &str = "[svapna harness note, not from the user]";

/// The harness note sent for a `layer1Reask` record (V2, H1): the prefix,
/// then the validation errors.
#[must_use]
pub fn harness_note(error: &str) -> String {
    format!("{HARNESS_NOTE_PREFIX} {error}")
}

impl ChatHistory {
    /// An empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The history of these stored records, in order.
    #[must_use]
    pub fn from_records(records: &[Map<String, Value>]) -> Self {
        let mut history = Self::new();
        for record in records {
            history.apply(record);
        }
        history
    }

    /// The conversation to send, oldest first. A model message still open
    /// (between `messageStarted` and `messageEnded`) is not included.
    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The last `taskState` record seen, if any.
    #[must_use]
    pub fn last_task(&self) -> Option<&TaskMark> {
        self.last_task.as_ref()
    }

    /// Where the last run stands (P1.5 R1).
    #[must_use]
    pub fn tail(&self) -> &Tail {
        &self.tail
    }

    fn close_model(&mut self) {
        if let Some(parts) = self.open_model.take()
            && !parts.is_empty()
        {
            self.messages.push(Message {
                role: Role::Model,
                parts,
            });
        }
    }

    fn push_user_text(&mut self, text: String) {
        self.close_model();
        self.messages.push(Message {
            role: Role::User,
            parts: vec![Part::Text {
                text,
                provider: None,
            }],
        });
    }

    fn push_tool_result(&mut self, part: Part) {
        self.close_model();
        if let Some(last) = self.messages.last_mut()
            && last.role == Role::Tool
        {
            last.parts.push(part);
            return;
        }
        self.messages.push(Message {
            role: Role::Tool,
            parts: vec![part],
        });
    }

    /// Applies one stored record (with or without `v` and `seq`).
    pub fn apply(&mut self, record: &Map<String, Value>) {
        self.tail.apply(record);
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        let provider = record.get(PROVIDER_FIELD).filter(|v| !v.is_null()).cloned();
        match record.get("type").and_then(Value::as_str) {
            Some("userMessage") => {
                let joined: String = record.get("spans").and_then(Value::as_array).map_or_else(
                    String::new,
                    |spans| {
                        spans
                            .iter()
                            .filter_map(|s| s.get("text").and_then(Value::as_str))
                            .collect()
                    },
                );
                self.push_user_text(joined);
            }
            Some("messageStarted") => {
                self.close_model();
                self.open_model = Some(Vec::new());
            }
            Some("partEnd") => {
                if let Some(parts) = self.open_model.as_mut() {
                    parts.push(Part::Text {
                        text: text("text").unwrap_or_default(),
                        provider,
                    });
                }
            }
            Some("toolCall") => {
                let args = record
                    .get("args")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                if let (Some(parts), Some(call_id), Some(name)) =
                    (self.open_model.as_mut(), text("callId"), text("name"))
                {
                    parts.push(Part::ToolCall {
                        call_id,
                        name,
                        args,
                        provider,
                    });
                }
            }
            Some("messageEnded") => self.close_model(),
            Some("toolResult") => {
                let outcome = record
                    .get(MODEL_COPY_FIELD)
                    .cloned()
                    .and_then(|v| serde_json::from_value::<ToolOutcome>(v).ok());
                if let (Some(call_id), Some(name), Some(outcome)) =
                    (text("callId"), text("name"), outcome)
                {
                    self.push_tool_result(Part::ToolResult {
                        call_id,
                        name,
                        outcome,
                        provider: None,
                    });
                }
            }
            Some("harnessNote") => {
                self.push_user_text(text("text").unwrap_or_default());
            }
            Some("layer1Reask") => {
                let error = text("error").unwrap_or_default();
                self.push_user_text(harness_note(&error));
            }
            Some("taskState") => {
                let state = record
                    .get("state")
                    .cloned()
                    .and_then(|v| serde_json::from_value::<TaskRunState>(v).ok());
                if let (Some(task_id), Some(state)) = (text("taskId"), state) {
                    self.last_task = Some(TaskMark { task_id, state });
                }
            }
            _ => {}
        }
    }
}
