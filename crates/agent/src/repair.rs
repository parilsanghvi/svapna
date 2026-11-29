//! Repairing a cut-off run from its records (P1.5 R1, R2, W1 to W3, W8).
//! Idempotent: repairing a repaired chat stores nothing more. Blocking:
//! callers run it off the async runtime.
//!
//! | Last records found | Repair |
//! | --- | --- |
//! | A terminal `taskState` | Nothing; the caller fixes `meta.json` from the records |
//! | A user Stop marker (W1) | The S3 records still missing, then `error userStopped`, `taskState stopped userStopped`; never resumed |
//! | User message, no `taskState running` | `taskState running` (and the task record if it is missing), then as below |
//! | Text deltas with no `partEnd` | `partEnd` with the stored text |
//! | `messageStarted` with no `messageEnded` | `messageEnded interruptedByRestart`, and a repair meter row if no usage was logged (W8) |
//! | `messageEnded` that P1.4 T2 maps to `waiting`, nothing after (W2) | `taskState waiting` (the run had finished) |
//! | Tool calls with no stored result | `notRun` "not run: interrupted by a restart"; never re-run |
//! | An `error` with no `taskState` after | `taskState stopped` with that reason |
//! | Anything else | `error interruptedByRestart` (W3), then `taskState stopped interruptedByRestart` |

use serde_json::{Map, Value};
use svapna_protocol::{ChatEvent, StopReason, TaskRunState, ToolResultOutcome};
use svapna_provider::ToolOutcome;
use svapna_store::{ChatId, ChatState, ModelCall, Store, StoreError, rfc3339_utc};

use crate::copy;
use crate::history::ChatHistory;
use crate::records::{MODEL_COPY_FIELD, TEXT_FIELD, record_body};
use crate::tail::{INTERRUPTED_BY_USER, RunStart, Tail};

/// The `finishReason` of a message cut off by a restart (R2).
pub const INTERRUPTED_BY_RESTART: &str = "interruptedByRestart";

/// The `error` message a repair stores before stopping a run as cut off
/// (W3).
pub const RESTART_COPY: &str = "svapna was restarted while answering.";

/// What a repair needs besides the records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairSettings {
    /// The model the repair meter row names (`models.wake`).
    pub model: String,
    /// The system prompt's version, for a task record the repair must add.
    pub prompt_version: u32,
    /// The provider meter rows carry.
    pub meter_provider: svapna_store::Provider,
}

/// Where a repaired record goes besides the store.
enum Target<'a> {
    Tail(&'a mut Tail),
    History(&'a mut ChatHistory),
}

impl Target<'_> {
    fn tail(&self) -> &Tail {
        match self {
            Self::Tail(t) => t,
            Self::History(h) => h.tail(),
        }
    }

    fn apply(&mut self, record: &Map<String, Value>) {
        match self {
            Self::Tail(t) => t.apply(record),
            Self::History(h) => h.apply(record),
        }
    }
}

/// Stores the repair records of a cut-off run (R2) and applies each to
/// `tail`. Returns the stored events with their seqs, in order, for the
/// caller to send. Nothing is stored for a run that is not cut off.
///
/// # Errors
///
/// A store failure; the records stored before it stay (a second repair
/// finishes the job).
pub fn repair_tail(
    store: &Store,
    chat: &ChatId,
    tail: &mut Tail,
    settings: &RepairSettings,
) -> Result<Vec<(u64, ChatEvent)>, StoreError> {
    repair(store, chat, Target::Tail(tail), settings)
}

/// As [`repair_tail`], applying the records to a whole history (for
/// `chat.send` onto a cut-off run, R2).
///
/// # Errors
///
/// As for [`repair_tail`].
pub fn repair_history(
    store: &Store,
    chat: &ChatId,
    history: &mut ChatHistory,
    settings: &RepairSettings,
) -> Result<Vec<(u64, ChatEvent)>, StoreError> {
    repair(store, chat, Target::History(history), settings)
}

/// The chat state the records give (M1, M3): `idle` after `waiting` or with
/// no run, `stopped` after `stopped`, `interrupted` for a task whose
/// automatic resume is queued, `running` for a run not finished.
#[must_use]
pub fn state_of(tail: &Tail, queue_resume: bool) -> ChatState {
    match tail.terminal {
        _ if tail.is_auto_resumable() && queue_resume => ChatState::Interrupted,
        Some((TaskRunState::Stopped, _)) => ChatState::Stopped,
        None if tail.run_start.is_some() => ChatState::Running,
        Some(_) | None => ChatState::Idle,
    }
}

struct Repairer<'a> {
    store: &'a Store,
    chat: &'a ChatId,
    target: Target<'a>,
    stored: Vec<(u64, ChatEvent)>,
}

impl Repairer<'_> {
    fn put(&mut self, event: ChatEvent, stored_only: Map<String, Value>) -> Result<(), StoreError> {
        let mut body = record_body(&event, stored_only);
        let seq = self.store.append_message_quiet(self.chat, &body)?;
        body.insert("seq".to_owned(), Value::from(seq));
        self.target.apply(&body);
        self.stored.push((seq, event));
        Ok(())
    }

    fn task_state(
        &mut self,
        task_id: &str,
        state: TaskRunState,
        reason: Option<StopReason>,
    ) -> Result<(), StoreError> {
        self.put(
            ChatEvent::TaskState {
                task_id: task_id.to_owned(),
                state,
                reason,
            },
            Map::new(),
        )
    }

    fn error(&mut self, kind: StopReason, message: &str) -> Result<(), StoreError> {
        self.put(
            ChatEvent::Error {
                kind,
                message: message.to_owned(),
            },
            Map::new(),
        )
    }

    fn not_run(&mut self, call_id: String, name: String, text: &str) -> Result<(), StoreError> {
        let mut stored = Map::new();
        stored.insert(
            MODEL_COPY_FIELD.to_owned(),
            serde_json::to_value(ToolOutcome::Error {
                message: text.to_owned(),
            })
            .unwrap_or(Value::Null),
        );
        let display = format!("{}: not run", crate::tools::text::one_line(&name, 40));
        self.put(
            ChatEvent::ToolResult {
                call_id,
                name,
                outcome: ToolResultOutcome::NotRun,
                display,
            },
            stored,
        )
    }
}

/// The task a cut-off run belongs to: the one its records named since it
/// started, else its `tasks.jsonl` record, else a record the repair adds
/// now as `chat.send` would have (T1, F4, H7).
fn task_of_run(
    store: &Store,
    chat: &ChatId,
    tail: &Tail,
    settings: &RepairSettings,
) -> Result<String, StoreError> {
    let Some(RunStart::User { seq }) = tail.run_start else {
        return Ok(tail.task_id.clone().unwrap_or_else(crate::new_task_id));
    };
    if (tail.running_stored || tail.user_stopped)
        && let Some(task) = &tail.task_id
    {
        return Ok(task.clone());
    }
    let records = store.read_tasks(chat)?;
    if let Some(task) = records
        .iter()
        .rev()
        .filter(|r| r.get("requestSeq").and_then(Value::as_u64) == Some(seq))
        .find_map(|r| r.get("taskId").and_then(Value::as_str))
    {
        return Ok(task.to_owned());
    }
    let now = rfc3339_utc(store.clock().now());
    if let Some(task) = &tail.continued_task {
        store.append_task(chat, &crate::continued_record(task, seq, &now))?;
        return Ok(task.clone());
    }
    let task = crate::new_task_id();
    store.append_task(
        chat,
        &crate::task_record(&task, &now, seq, settings.prompt_version, &settings.model),
    )?;
    Ok(task)
}

/// Whether the log holds a `modelCall` record for this message (W8).
fn usage_logged(store: &Store, chat: &ChatId, message_id: &str) -> bool {
    store.read_log(chat).is_ok_and(|log| {
        log.iter().any(|r| {
            r.get("type").and_then(Value::as_str) == Some("modelCall")
                && r.get("messageId").and_then(Value::as_str) == Some(message_id)
        })
    })
}

/// The finish reasons P1.4 T2 maps to `waiting` when the turn had no tool
/// call (W2): everything but an error or a Stop.
fn ends_waiting(reason: &str) -> bool {
    !matches!(
        reason,
        "error" | INTERRUPTED_BY_USER | INTERRUPTED_BY_RESTART
    )
}

fn repair(
    store: &Store,
    chat: &ChatId,
    target: Target<'_>,
    settings: &RepairSettings,
) -> Result<Vec<(u64, ChatEvent)>, StoreError> {
    if !target.tail().is_cut_off() {
        return Ok(Vec::new());
    }
    let task_id = task_of_run(store, chat, target.tail(), settings)?;
    let mut r = Repairer {
        store,
        chat,
        target,
        stored: Vec::new(),
    };
    let user_stop = r.target.tail().user_stopped;
    let user_start = matches!(r.target.tail().run_start, Some(RunStart::User { .. }));
    if user_start && !r.target.tail().running_stored {
        r.task_state(&task_id, TaskRunState::Running, None)?;
    }
    let open = r.target.tail().open_message.clone();
    if let Some(open) = &open {
        for (index, text) in &open.open_parts {
            let mut stored = Map::new();
            stored.insert(TEXT_FIELD.to_owned(), Value::String(text.clone()));
            r.put(
                ChatEvent::PartEnd {
                    message_id: open.message_id.clone(),
                    part_index: *index,
                },
                stored,
            )?;
        }
        let finish_reason = if user_stop {
            INTERRUPTED_BY_USER
        } else {
            INTERRUPTED_BY_RESTART
        };
        r.put(
            ChatEvent::MessageEnded {
                message_id: open.message_id.clone(),
                finish_reason: finish_reason.to_owned(),
            },
            Map::new(),
        )?;
    }
    let tail = r.target.tail();
    let finished_turn = !user_stop
        && open.is_none()
        && tail.last_type.as_deref() == Some("messageEnded")
        && tail
            .last_ended
            .as_ref()
            .is_some_and(|(reason, calls)| !*calls && ends_waiting(reason));
    if finished_turn {
        r.task_state(&task_id, TaskRunState::Waiting, None)?;
    } else {
        // Never re-run a tool call (review 3, Rec 3).
        let unanswered = r.target.tail().unanswered.clone();
        let text = if user_stop {
            copy::NOT_RUN_USER_STOPPED
        } else {
            copy::NOT_RUN_RESTART
        };
        for (call_id, name) in unanswered {
            r.not_run(call_id, name, text)?;
        }
        let pending = r.target.tail().pending_error;
        let reason = match pending {
            Some(kind) => kind,
            None if user_stop => {
                r.error(StopReason::UserStopped, copy::USER_STOPPED)?;
                StopReason::UserStopped
            }
            None => {
                r.error(StopReason::InterruptedByRestart, RESTART_COPY)?;
                StopReason::InterruptedByRestart
            }
        };
        r.task_state(&task_id, TaskRunState::Stopped, Some(reason))?;
    }
    // A model call cut off with no logged usage (R2, W8, P1.2 S40).
    if let Some(open) = &open
        && !usage_logged(store, chat, &open.message_id)
    {
        let row = ModelCall {
            provider: settings.meter_provider,
            model: settings.model.clone(),
            calls: 1,
            attempts: 1 + u64::from(open.retries),
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            tokens_complete: false,
            role: "wake".to_owned(),
            owner: task_id,
            chat_id: Some(chat.clone()),
        };
        if let Err(e) = store.record_model_call(&row) {
            tracing::warn!(chat = %chat, error = %e, "the repair meter row could not be written");
        }
    }
    Ok(r.stored)
}
