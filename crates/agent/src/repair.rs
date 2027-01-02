//! Repairing a cut-off run from its records (P1.5 R1, R2, W1 to W3, W8); idempotent and blocking.

use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ChatEvent, GateCardAnswer, GateResult, OutsideLine, StopReason, TaskClosedBy, TaskRunState,
    ToolResultOutcome,
};
use svapna_provider::ToolOutcome;
use svapna_store::{Appended, ChatId, ChatState, ModelCall, Store, StoreError, rfc3339_utc};

use crate::auto::book::ACTION_FIELD;
use crate::copy;
use crate::gate::{self, GateEnd};
use crate::history::ChatHistory;
use crate::memory::StartMemory;
use crate::records::{
    DECLINED, MODEL_COPY_FIELD, MODEL_LEFT, OUTSIDE_FIELD, TEXT_FIELD, record_body,
};
use crate::tail::{
    INTERRUPTED_BY_USER, INTERRUPTED_TEXT, OpenMessage, PendingClose, RunStart, Tail, mark_stop,
};
use crate::tools::finish_task::NOT_RUN_FINISHING;
use crate::tools::outside_line::line_of_cut;

mod onboarding;

pub use onboarding::repair_onboarding;

/// The `finishReason` of a message cut off by a restart (R2).
pub const INTERRUPTED_BY_RESTART: &str = "interruptedByRestart";

/// The `error` message a repair stores before stopping a run as cut off (W3).
pub const RESTART_COPY: &str = "svapna was restarted while answering.";

/// The result of a shell command a restart cut off after its `started` record (P2.3 K2, P2.4 L8).
pub const SHELL_INTERRUPTED: &str =
    "interrupted by a restart while running; it may have partly run";

/// The result of an edit or write a restart cut off after its `started` record (P2.4 L8, Q45).
pub const FILE_INTERRUPTED: &str = "interrupted: the file may have been written; read it again";

/// The result of an outside tool's call a restart cut off after its `started` record (V2.6 MCP3 R1).
pub const OUTSIDE_INTERRUPTED: &str = "interrupted by a restart: the call may have run. Check what it did, or ask the user, before you call it again.";

/// What a repair needs besides the records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairSettings {
    /// The chat's model, for a row or record that doesn't say which was called (Claude C3 M5); `None` in a chat that has none.
    pub model: Option<String>,
    /// The system prompt's version, for a task record the repair must add.
    pub prompt_version: u32,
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

/// Stores the repair records of a cut-off run (R2), applies each to `tail` and returns them.
/// # Errors
/// A store failure; the records stored before it stay, and a second repair finishes the job.
pub fn repair_tail(
    store: &Store,
    chat: &ChatId,
    tail: &mut Tail,
    settings: &RepairSettings,
) -> Result<Vec<(Appended, ChatEvent)>, StoreError> {
    repair(store, chat, Target::Tail(tail), settings)
}

/// As [`repair_tail`], applying the records to a whole history (for `chat.send` onto a cut-off run).
/// # Errors
/// As for [`repair_tail`].
pub fn repair_history(
    store: &Store,
    chat: &ChatId,
    history: &mut ChatHistory,
    settings: &RepairSettings,
) -> Result<Vec<(Appended, ChatEvent)>, StoreError> {
    repair(store, chat, Target::History(history), settings)
}

/// The chat state the records give (M1, M3).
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
    stored: Vec<(Appended, ChatEvent)>,
    actions: HashMap<String, Value>,
}

impl Repairer<'_> {
    fn put(&mut self, event: ChatEvent, stored_only: Map<String, Value>) -> Result<(), StoreError> {
        let mut body = record_body(&event, stored_only);
        let stored = self.store.append_repair_quiet(self.chat, &body)?;
        body.insert("seq".to_owned(), Value::from(stored.seq));
        self.target.apply(&body);
        self.stored.push((stored, event));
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
                auth: None,
                declined: None,
                limit: None,
            },
            Map::new(),
        )
    }

    fn not_run(&mut self, call_id: String, name: String, text: &str) -> Result<(), StoreError> {
        self.result(call_id, name, text, ToolResultOutcome::NotRun, "not run")
    }

    fn result(
        &mut self,
        call_id: String,
        name: String,
        text: &str,
        outcome: ToolResultOutcome,
        what: &str,
    ) -> Result<(), StoreError> {
        let display = format!("{}: {what}", crate::tools::text::one_line(&name, 40));
        self.shown_result(call_id, name, text, outcome, (display, None), Map::new())
    }

    /// The result of the call whose plan is stored (b7 PL2).
    fn plan_shown(&mut self, call_id: String, name: String) -> Result<(), StoreError> {
        let mut stored = Map::new();
        stored.insert(
            MODEL_COPY_FIELD.to_owned(),
            serde_json::to_value(ToolOutcome::Ok {
                output: Value::from(crate::plan::SHOWN),
            })
            .unwrap_or(Value::Null),
        );
        let display = crate::plan::SHOWN.to_owned();
        self.put(
            ChatEvent::ToolResult {
                call_id,
                name,
                outcome: ToolResultOutcome::Ok,
                display,
                outside: None,
            },
            stored,
        )
    }

    fn shown_result(
        &mut self,
        call_id: String,
        name: String,
        text: &str,
        outcome: ToolResultOutcome,
        (display, outside): (String, Option<OutsideLine>),
        mut stored: Map<String, Value>,
    ) -> Result<(), StoreError> {
        if let Some(action) = self.actions.remove(&call_id) {
            stored.insert(ACTION_FIELD.to_owned(), action);
        }
        stored.insert(
            MODEL_COPY_FIELD.to_owned(),
            serde_json::to_value(ToolOutcome::Error {
                message: text.to_owned(),
            })
            .unwrap_or(Value::Null),
        );
        mark_stop(&mut stored, self.target.tail().user_stopped);
        self.put(
            ChatEvent::ToolResult {
                call_id,
                name,
                outcome,
                display,
                outside,
            },
            stored,
        )
    }
}

/// The stored-only fields of M2's result for `finish_task`.
pub(crate) fn cancelled_fields() -> Map<String, Value> {
    let mut stored = Map::new();
    stored.insert(
        gate::GATE_FIELD.to_owned(),
        Value::from(gate::MARK_CANCELLED),
    );
    stored.insert(
        MODEL_COPY_FIELD.to_owned(),
        serde_json::to_value(ToolOutcome::Ok {
            output: Value::from(gate::CANCELLED),
        })
        .unwrap_or(Value::Null),
    );
    stored
}

/// O3 R2, R3, R10: `finish_task`'s result for a gate run that was cut off before it was answered; true when the calls after it never run.
fn answer_gate(
    r: &mut Repairer<'_>,
    call_id: String,
    name: String,
    end: Option<&GateEnd>,
) -> Result<bool, StoreError> {
    let result = end.map(|e| e.result);
    if result == Some(GateResult::Cancelled) {
        r.put(
            ChatEvent::ToolResult {
                call_id,
                name,
                outcome: ToolResultOutcome::Ok,
                display: gate::CANCELLED_DISPLAY.to_owned(),
                outside: None,
            },
            cancelled_fields(),
        )?;
        return Ok(true);
    }
    let failure = end
        .filter(|e| e.result == GateResult::Failed)
        .and_then(|e| Some((gate::rebuilt_failure(e)?, gate::failure_fields(e))));
    if let Some(((text, display), stored)) = failure {
        r.shown_result(
            call_id,
            name,
            &text,
            ToolResultOutcome::Error,
            (display, None),
            stored,
        )?;
        return Ok(true);
    }
    let text = if result == Some(GateResult::Stopped) {
        INTERRUPTED_TEXT
    } else {
        gate::RESTARTED
    };
    r.result(call_id, name, text, ToolResultOutcome::Error, "interrupted")?;
    Ok(false)
}

/// The task a cut-off run belongs to, adding a `tasks.jsonl` record if none exists (T1, F4, H7).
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
    let model = settings.model.as_deref();
    let mut record = crate::task_record(&task, &now, seq, settings.prompt_version, model);
    let start = StartMemory {
        offered: tail.memory().called_when_offered(&records),
        ..StartMemory::not_ready()
    };
    start.record_in(&mut record);
    store.append_task(chat, &record)?;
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

/// What a `started` record says of a call that began (P2.4 L8).
enum Began {
    /// An edit or write, with its temporary file's name and folder.
    File(String, String),
    Command,
    /// An outside tool's call, with what the note says (V2.6 MCP3 R1).
    Outside(Map<String, Value>),
}

/// The calls that began, by call id.
type Started = HashMap<String, Began>;

/// What the log tells of the calls: those that began, and those that got a verdict.
fn logged_calls(store: &Store, chat: &ChatId) -> (Started, HashSet<String>) {
    let mut out = Started::new();
    let mut judged = HashSet::new();
    let Ok(log) = store.read_log(chat) else {
        return (out, judged);
    };
    for r in log {
        let Some(call) = r.get("callId").and_then(Value::as_str) else {
            continue;
        };
        match r.get("type").and_then(Value::as_str) {
            Some("permission") => {
                judged.insert(call.to_owned());
                continue;
            }
            Some("started") => {}
            _ => continue,
        }
        let text = |field: &str| r.get(field).and_then(Value::as_str).map(str::to_owned);
        let began = match text("tempName") {
            Some(temp) => Began::File(temp, text("folder").unwrap_or_default()),
            None if r.contains_key(OUTSIDE_FIELD) => Began::Outside(r.clone()),
            None => Began::Command,
        };
        out.insert(call.to_owned(), began);
    }
    (out, judged)
}

/// A3 J1: what the judge is later told of each judged call a restart cut off, from the call's own record.
fn cut_actions(
    store: &Store,
    chat: &ChatId,
    unanswered: &[(String, String)],
    mut judged: HashSet<String>,
) -> Result<HashMap<String, Value>, StoreError> {
    let mut out = HashMap::new();
    if unanswered.is_empty() {
        return Ok(out);
    }
    store.scan_messages(chat, |record| {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let Some((call, tool)) =
            text("callId").and_then(|id| unanswered.iter().find(|(call, _)| call == id))
        else {
            return ControlFlow::Continue(());
        };
        match text("type") {
            Some("toolCall") => {
                let args = record.get("args").and_then(Value::as_object);
                let summary = ["command", "path"]
                    .iter()
                    .find_map(|key| args?.get(*key)?.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(".");
                out.insert(call.clone(), json!({ "tool": tool, "summary": summary }));
            }
            Some("autoVerdict") => {
                judged.insert(call.clone());
            }
            _ => {}
        }
        ControlFlow::Continue(())
    })?;
    out.retain(|call, _| judged.contains(call));
    Ok(out)
}

/// The finish reasons P1.4 T2 maps to `waiting` when the turn had no tool call (W2).
pub(crate) fn ends_waiting(reason: &str) -> bool {
    !matches!(
        reason,
        "error" | INTERRUPTED_BY_USER | INTERRUPTED_BY_RESTART | DECLINED | MODEL_LEFT
    )
}

/// CH3: the handoff note of a `finish_task` close, from its mirror's paths; none for a task opened before the note existed.
fn handoff_of(tasks: &[Map<String, Value>], pending: &PendingClose) -> Option<ChatEvent> {
    if !crate::task::has_handoff(tasks, &pending.task_id) {
        return None;
    }
    let files = pending
        .mirror
        .as_ref()
        .and_then(|m| m.get("files").cloned())
        .or_else(|| crate::task::mirror_files(tasks, &pending.task_id, pending.seq))
        .unwrap_or(Value::Null);
    Some(crate::task::handoff_note(&pending.task_id, &files))
}

/// P2.5 C7: a stored `taskFinished` or `taskDiscarded` wins over every R2 row and over `cancelRequested`: its mirror, `finish_task`'s result and the `notRun` results after it, then its terminal `taskState`.
fn repair_close(
    store: &Store,
    chat: &ChatId,
    target: Target<'_>,
    pending: &PendingClose,
) -> Result<Vec<(Appended, ChatEvent)>, StoreError> {
    let tasks = store.read_tasks(chat)?;
    if !crate::task::has_mirror(&tasks, &pending.task_id, pending.seq)
        && let Some(mirror) = pending.mirror.clone()
    {
        store.append_task(chat, &crate::task::mirror_with_seq(mirror, pending.seq))?;
    }
    let mut r = Repairer {
        store,
        chat,
        target,
        stored: Vec::new(),
        actions: HashMap::new(),
    };
    // O3 R8: the card's answer comes right after the commit point.
    if !pending.card_answered
        && let Some((card_id, at)) = pending.mirror.as_ref().and_then(gate::mark_done_answer)
    {
        r.put(
            ChatEvent::GateCardAnswered {
                card_id,
                answer: GateCardAnswer::MarkDone,
            },
            gate::answered_fields(&at),
        )?;
    }
    if pending.by == TaskClosedBy::Agent {
        let unanswered = r.target.tail().unanswered.clone();
        let mut answered = false;
        for (call_id, name) in unanswered {
            if !answered && name == crate::tools::FINISH_TASK {
                answered = true;
                let mut stored = Map::new();
                stored.insert(
                    MODEL_COPY_FIELD.to_owned(),
                    serde_json::to_value(ToolOutcome::Ok {
                        output: Value::String(crate::tools::finish_task::result_text(
                            pending.commit.as_deref(),
                        )),
                    })
                    .unwrap_or(Value::Null),
                );
                let files = usize::try_from(pending.files).unwrap_or(usize::MAX);
                r.put(
                    ChatEvent::ToolResult {
                        call_id,
                        name,
                        outcome: ToolResultOutcome::Ok,
                        display: crate::tools::finish_task::display(files),
                        outside: None,
                    },
                    stored,
                )?;
            } else {
                r.not_run(call_id, name, crate::tools::finish_task::NOT_RUN_FINISHING)?;
            }
        }
    }
    r.task_state(&pending.task_id, pending.state, None)?;
    if pending.by == TaskClosedBy::User && !pending.note_stored {
        r.put(
            crate::task::user_action_note(&pending.task_id, pending.state),
            Map::new(),
        )?;
    }
    // CH3: a crash between `taskFinished` and the handoff note; the note is added once.
    if pending.by == TaskClosedBy::Agent
        && !pending.note_stored
        && !r.target.tail().is_onboarding()
        && let Some(note) = handoff_of(&tasks, pending)
    {
        r.put(note, Map::new())?;
    }
    Ok(r.stored)
}

#[expect(
    clippy::too_many_lines,
    reason = "R2's repair table reads best as one sequence"
)]
fn repair(
    store: &Store,
    chat: &ChatId,
    target: Target<'_>,
    settings: &RepairSettings,
) -> Result<Vec<(Appended, ChatEvent)>, StoreError> {
    if let Some(pending) = target.tail().pending_close.clone() {
        return repair_close(store, chat, target, &pending);
    }
    // Q7: a crash between a user's close and its note; the note is added once.
    if let Some((task_id, state)) = target.tail().note_due.clone() {
        let mut r = Repairer {
            store,
            chat,
            target,
            stored: Vec::new(),
            actions: HashMap::new(),
        };
        r.put(crate::task::user_action_note(&task_id, state), Map::new())?;
        return Ok(r.stored);
    }
    if let Some(pending) = target.tail().handoff_due.clone()
        && !target.tail().is_onboarding()
        && let Some(note) = handoff_of(&store.read_tasks(chat)?, &pending)
    {
        let mut r = Repairer {
            store,
            chat,
            target,
            stored: Vec::new(),
            actions: HashMap::new(),
        };
        r.put(note, Map::new())?;
        return Ok(r.stored);
    }
    let mut r = Repairer {
        store,
        chat,
        target,
        stored: Vec::new(),
        actions: HashMap::new(),
    };
    // O3 R9: Let it try again, cut before the note that starts its run.
    if let Some(task_id) = r.target.tail().retry_due.clone() {
        r.put(gate::retry_note(&task_id), Map::new())?;
    }
    if !r.target.tail().is_cut_off() {
        return Ok(r.stored);
    }
    let task_id = task_of_run(store, chat, r.target.tail(), settings)?;
    let user_stop = r.target.tail().user_stopped;
    let user_start = matches!(
        r.target.tail().run_start,
        Some(RunStart::User { .. } | RunStart::Onboarding { .. })
    );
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
        && !tail.is_onboarding()
        && !tail.gate().card_due(&task_id)
        && open.is_none()
        && tail.last_type.as_deref() == Some("messageEnded")
        && tail
            .last_ended
            .as_ref()
            .is_some_and(|(reason, calls)| !*calls && ends_waiting(reason));
    if finished_turn {
        r.task_state(&task_id, TaskRunState::Waiting, None)?;
    } else {
        // P2.4 A5: a prompt left pending is cancelled before its call's result.
        if let Some(ask_id) = r.target.tail().pending_ask.clone() {
            r.put(ChatEvent::PermissionCancelled { ask_id }, Map::new())?;
        }
        // O3 R2: the gate run a restart cut off ends before its call is answered.
        let pending_gate = r.target.tail().pending_gate.clone();
        if let Some(cut) = pending_gate.as_ref().filter(|g| g.end.is_none()) {
            r.put(
                ChatEvent::GateFinished {
                    task_id: task_id.clone(),
                    run: cut.run,
                    result: GateResult::CutOff,
                    layers: Vec::new(),
                    failed: None,
                    failed_output: None,
                },
                Map::new(),
            )?;
        }
        let mut finishing = r.target.tail().gate_ended_turn;
        // Never re-run a tool call (review 3, Rec 3).
        let unanswered = r.target.tail().unanswered.clone();
        let text = if user_stop {
            copy::NOT_RUN_USER_STOPPED
        } else {
            copy::NOT_RUN_RESTART
        };
        let (started, judged) = if unanswered.is_empty() {
            (Started::new(), HashSet::new())
        } else {
            logged_calls(store, chat)
        };
        r.actions = cut_actions(store, chat, &unanswered, judged)?;
        let plan = r.target.tail().open_plan.clone();
        for (call_id, name) in unanswered {
            if let Some(plan) = &plan {
                if plan.call_id == call_id {
                    r.plan_shown(call_id, name)?;
                } else {
                    r.not_run(call_id, name, crate::plan::NOT_RUN)?;
                }
                continue;
            }
            if let Some(gate) = pending_gate.as_ref().filter(|g| g.call_id == call_id) {
                finishing = answer_gate(&mut r, call_id, name, gate.end.as_ref())?;
                continue;
            }
            if finishing {
                r.not_run(call_id, name, NOT_RUN_FINISHING)?;
                continue;
            }
            let told = match started.get(&call_id) {
                Some(Began::File(temp, folder)) => {
                    crate::tools::files::remove_leftover(std::path::Path::new(folder), temp);
                    FILE_INTERRUPTED
                }
                Some(Began::Command) => SHELL_INTERRUPTED,
                Some(Began::Outside(began)) => {
                    let line = line_of_cut(began, user_stop);
                    let display =
                        format!("{}: interrupted", crate::tools::text::one_line(&name, 40));
                    r.shown_result(
                        call_id,
                        name,
                        OUTSIDE_INTERRUPTED,
                        ToolResultOutcome::Error,
                        (display, Some(line)),
                        Map::new(),
                    )?;
                    continue;
                }
                None => {
                    r.not_run(call_id, name, text)?;
                    continue;
                }
            };
            r.result(call_id, name, told, ToolResultOutcome::Error, "interrupted")?;
        }
        // O3 R7: a run held on the project's settings, or past its allowance, ends as it would have.
        let tail = r.target.tail();
        let card_due = tail.gate().card_due(&task_id);
        let waits =
            tail.gate_held() || card_due || plan.is_some() || tail.gate().pending_card().is_some();
        if waits && !user_stop && tail.pending_error.is_none() {
            if card_due {
                let card = tail.gate().new_card(&task_id);
                r.put(card, Map::new())?;
            }
            r.task_state(&task_id, TaskRunState::Waiting, None)?;
            cut_call_row(store, chat, settings, open.as_ref(), &task_id);
            return Ok(r.stored);
        }
        let pending = r.target.tail().pending_error;
        let reason = match pending {
            Some(kind) => kind,
            None if user_stop => {
                r.error(StopReason::UserStopped, copy::USER_STOPPED)?;
                StopReason::UserStopped
            }
            None if r.target.tail().is_declined() => {
                r.error(StopReason::Declined, copy::DECLINED)?;
                StopReason::Declined
            }
            None => {
                r.error(StopReason::InterruptedByRestart, RESTART_COPY)?;
                StopReason::InterruptedByRestart
            }
        };
        r.task_state(&task_id, TaskRunState::Stopped, Some(reason))?;
    }
    cut_call_row(store, chat, settings, open.as_ref(), &task_id);
    Ok(r.stored)
}

/// The meter row of a model call cut off with no logged usage (R2, W8, P1.2 S40).
fn cut_call_row(
    store: &Store,
    chat: &ChatId,
    settings: &RepairSettings,
    open: Option<&OpenMessage>,
    task_id: &str,
) {
    if let Some(open) = open
        && !usage_logged(store, chat, &open.message_id)
        && let Some(model) = open.model.as_ref().or(settings.model.as_ref())
    {
        let row = ModelCall {
            provider: svapna_provider::provider_of(model).into(),
            model: model.clone(),
            calls: 1,
            attempts: 1 + u64::from(open.retries),
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            cache_write_tokens: None,
            tokens_complete: false,
            role: "wake".to_owned(),
            owner: task_id.to_owned(),
            chat_id: Some(chat.clone()),
            tier: None,
        };
        if let Err(e) = store.record_model_call(&row) {
            tracing::warn!(chat = %chat, error = %e, "the repair meter row could not be written");
        }
    }
}
