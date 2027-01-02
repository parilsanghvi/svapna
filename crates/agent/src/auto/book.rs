//! Auto's task state, rebuilt from the chat's records and updated on each append (A3 R2): pins, allow-for-task answers, sticky blocks, denials, the block count and the judge input's history.

use serde_json::{Map, Value};
use svapna_judge::{DenialBy, EarlierAction, MessageSpan, TaskDenial, UserMessage};
use svapna_protocol::{
    AutoClass, AutoOutcome, AutoStage, BlockEntry, PermissionAnswer, PromptStop, ScriptPin,
    SpanOrigin, UserMessageSpan,
};

/// The stored-only fields of an `autoVerdict` record: the call's action key and summary (A3 C3, J1).
pub const VERDICT_KEY_FIELD: &str = "actionKey";
/// See [`VERDICT_KEY_FIELD`].
pub const VERDICT_SUMMARY_FIELD: &str = "summary";
/// The stored-only field of a `toolResult` record for a call that got a verdict: `{ tool, summary }` (A3 J1).
pub const ACTION_FIELD: &str = "action";

/// A sticky block (A3 C3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sticky {
    /// The blocked action key.
    pub key: String,
    /// The first block's class.
    pub class: AutoClass,
    /// The first block's stage.
    pub stage: AutoStage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AskSeen {
    ask_id: String,
    summary: String,
}

/// One task's Auto state (A3 C3 to C5, P7, J1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskBook {
    /// The task's user messages, typed spans only.
    pub messages: Vec<UserMessage>,
    /// Every call of the task that got a verdict, in order, by call id.
    pub earlier: Vec<(String, EarlierAction)>,
    /// Keys the user denied, not since allowed.
    pub denied: Vec<String>,
    /// Sticky blocks not since lifted.
    pub sticky: Vec<Sticky>,
    /// Allow-for-task answers: key and summary.
    pub allows: Vec<(String, String)>,
    /// User denials and judge blocks, in order.
    pub denials: Vec<TaskDenial>,
    /// Every counted block, in order (C5).
    pub blocks: Vec<BlockEntry>,
    asks: Vec<AskSeen>,
}

/// A chat's Auto state (A3 R2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoBook {
    task: Option<String>,
    open: bool,
    /// Whether Claude declined a user message of the task (Claude C3 D7).
    pub message_declined: bool,
    /// The task closed after only answering, so the next one keeps its state (P2.5 AO6).
    carried: bool,
    pending: Vec<UserMessage>,
    /// The chat's pins, oldest first (S5).
    pub pins: Vec<ScriptPin>,
    /// The current task's state.
    pub current: TaskBook,
}

fn text<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}

fn parsed<T: serde::de::DeserializeOwned>(record: &Map<String, Value>, key: &str) -> Option<T> {
    record
        .get(key)
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
}

fn user_message(record: &Map<String, Value>) -> Option<UserMessage> {
    if text(record, crate::records::AUTHOR_FIELD).is_some_and(|a| a != "user") {
        return None;
    }
    let spans: Vec<UserMessageSpan> = parsed(record, "spans")?;
    let pictures = std::iter::repeat_n(MessageSpan::Picture, crate::pictures::count_of(record));
    let spans = spans.into_iter().map(|s| match s.origin {
        SpanOrigin::Typed => MessageSpan::Typed(s.text),
        SpanOrigin::Pasted => MessageSpan::Pasted,
    });
    Some(UserMessage {
        spans: pictures.chain(spans).collect(),
    })
}

impl AutoBook {
    /// The task the state belongs to.
    #[must_use]
    pub fn task(&self) -> Option<&str> {
        self.task.as_deref()
    }

    /// The live user denial for `key` (C4).
    #[must_use]
    pub fn denied(&self, key: &str) -> bool {
        self.current.denied.iter().any(|k| k == key)
    }

    /// Whether the task holds any live denial or sticky block (O3 U3).
    #[must_use]
    pub fn holds_any(&self) -> bool {
        !self.current.denied.is_empty() || !self.current.sticky.is_empty()
    }

    /// The live sticky block for `key` (C3).
    #[must_use]
    pub fn sticky(&self, key: &str) -> Option<&Sticky> {
        self.current.sticky.iter().find(|s| s.key == key)
    }

    /// The pins of a workspace-relative path, oldest first.
    pub fn pins_of<'a>(&'a self, rel: &'a str) -> impl Iterator<Item = &'a ScriptPin> + 'a {
        self.pins.iter().filter(move |p| p.path == rel)
    }

    fn earlier(&mut self, call_id: &str, tool: &str, summary: &str) {
        if tool == crate::tools::FINISH_TASK
            || self.current.earlier.iter().any(|(id, _)| id == call_id)
        {
            return;
        }
        self.current.earlier.push((
            call_id.to_owned(),
            EarlierAction {
                tool: tool.to_owned(),
                summary: summary.to_owned(),
            },
        ));
    }

    /// Applies one stored record (A3 R2).
    pub fn apply(&mut self, record: &Map<String, Value>) {
        match text(record, "type").unwrap_or_default() {
            "taskState" => {
                let Some(task) = text(record, "taskId") else {
                    return;
                };
                if self.task.as_deref() != Some(task) {
                    self.task = Some(task.to_owned());
                    if !self.carried {
                        self.current = TaskBook::default();
                        self.message_declined = false;
                    }
                    self.carried = false;
                }
                self.current.messages.append(&mut self.pending);
                self.open = text(record, "state") == Some("running");
            }
            "userMessage" => {
                if let Some(message) = user_message(record) {
                    if self.open && self.task.is_some() {
                        self.current.messages.push(message);
                    } else {
                        self.pending.push(message);
                    }
                }
            }
            "taskFinished" => self.carried = text(record, "by") == Some("harness"),
            "permissionAsked" => self.asked(record),
            "permissionAnswered" => self.answered(record),
            "autoVerdict" => self.verdict(record),
            "toolResult" => {
                if let (Some(call), Some(action)) = (
                    text(record, "callId"),
                    record.get(ACTION_FIELD).and_then(Value::as_object),
                ) {
                    let tool = text(action, "tool").unwrap_or_default().to_owned();
                    let summary = text(action, "summary").unwrap_or_default().to_owned();
                    self.earlier(call, &tool, &summary);
                }
            }
            _ => {}
        }
    }

    fn asked(&mut self, record: &Map<String, Value>) {
        let (Some(ask), Some(call)) = (text(record, "askId"), text(record, "callId")) else {
            return;
        };
        let tool = text(record, "tool").unwrap_or_default().to_owned();
        let summary = text(record, "summary").unwrap_or_default().to_owned();
        // O3 U7: a project check is not a tool call.
        if !record.contains_key("gateCheck") {
            self.earlier(call, &tool, &summary);
        }
        if let Some(PromptStop::ThirdBlock { class, .. }) = parsed(record, "stop") {
            self.current.blocks.push(BlockEntry {
                call_id: call.to_owned(),
                class,
                summary: summary.clone(),
            });
        }
        self.current.asks.push(AskSeen {
            ask_id: ask.to_owned(),
            summary,
        });
    }

    fn answered(&mut self, record: &Map<String, Value>) {
        if let Some(pins) = parsed::<Vec<ScriptPin>>(record, "pins") {
            self.pins.extend(pins);
        }
        let Some(ask) = text(record, "askId") else {
            return;
        };
        let Some(summary) = self
            .current
            .asks
            .iter()
            .find(|a| a.ask_id == ask)
            .map(|a| a.summary.clone())
        else {
            return;
        };
        let Some(answer) = parsed::<PermissionAnswer>(record, "answer") else {
            return;
        };
        let key = text(record, "actionKey").map(str::to_owned);
        let book = &mut self.current;
        if answer == PermissionAnswer::Deny {
            if let Some(key) = key
                && !book.denied.contains(&key)
            {
                book.denied.push(key);
            }
            book.denials.push(TaskDenial {
                summary,
                by: DenialBy::User,
                class: None,
            });
            return;
        }
        let Some(key) = key else {
            return;
        };
        book.denied.retain(|k| *k != key);
        book.sticky.retain(|s| s.key != key);
        if answer == PermissionAnswer::AllowForTask && !book.allows.iter().any(|(k, _)| *k == key) {
            book.allows.push((key, summary));
        }
    }

    fn verdict(&mut self, record: &Map<String, Value>) {
        let blocked = parsed::<AutoOutcome>(record, "outcome") == Some(AutoOutcome::Blocked);
        let repeat = record.get("repeat").and_then(Value::as_bool) == Some(true);
        if !blocked || repeat {
            return;
        }
        let (Some(call), Some(class), Some(stage)) = (
            text(record, "callId"),
            parsed::<AutoClass>(record, "class"),
            parsed::<AutoStage>(record, "stage"),
        ) else {
            return;
        };
        let summary = text(record, VERDICT_SUMMARY_FIELD)
            .unwrap_or_default()
            .to_owned();
        let book = &mut self.current;
        if let Some(key) = text(record, VERDICT_KEY_FIELD)
            && !book.sticky.iter().any(|s| s.key == key)
        {
            book.sticky.push(Sticky {
                key: key.to_owned(),
                class: class.clone(),
                stage,
            });
        }
        book.denials.push(TaskDenial {
            summary: summary.clone(),
            by: DenialBy::Judge,
            class: Some(class.id.clone()),
        });
        book.blocks.push(BlockEntry {
            call_id: call.to_owned(),
            class,
            summary,
        });
    }
}
