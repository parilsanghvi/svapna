//! Where a chat's last run stands, from one stream over its records (P1.5 R1, R2, R4, M1, W1, W8, W21).

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use svapna_protocol::{ChatMode, GateResult, ResumeCause, StopReason, TaskClosedBy, TaskRunState};

use crate::copy;
use crate::gate::{GATE_FIELD, GateBook, GateEnd, MARK_FAILED, MARK_HELD};
use crate::memory::MemoryBook;
use crate::records::{DECLINED, MODEL_COPY_FIELD, MODEL_FIELD, STOPPED_FIELD};
use crate::tools::{FINISH_TASK, PROPOSE_PROJECT_CONFIG};

/// The provider-error stops `chat.resume` also accepts (P1.6 I8).
#[must_use]
pub fn is_provider_error_stop(reason: StopReason) -> bool {
    matches!(
        reason,
        StopReason::AuthFailed
            | StopReason::QuotaExhausted
            | StopReason::RateLimited
            | StopReason::RequestTooLarge
            | StopReason::ModelNotFound
            | StopReason::Blocked
            | StopReason::Declined
            | StopReason::InvalidRequest
            | StopReason::Transient
    )
}

/// The `finishReason` of a message the user stopped (P1.5 S3).
pub const INTERRUPTED_BY_USER: &str = "interruptedByUser";

/// The text a tool result carries when a Stop interrupted it (S2, S3).
pub const INTERRUPTED_TEXT: &str = "interrupted by the user";

/// A stopped command's last lines before svapna's own notes (P2.3 R1).
const STOPPED_COMMAND: &str = "\n[stopped by the user]\ninterrupted by the user";

/// Whether a failed result's text is one of those svapna gives for a Stop (S2, S3); a command's own output may hold the same words.
fn reads_as_stop(message: &str) -> bool {
    if message == INTERRUPTED_TEXT || message == copy::NOT_RUN_USER_STOPPED {
        return true;
    }
    message
        .rsplit_once(STOPPED_COMMAND)
        .is_some_and(|(_, notes)| {
            notes.is_empty()
                || notes.strip_prefix('\n').is_some_and(|notes| {
                    notes
                        .lines()
                        .all(|note| note.starts_with('(') && note.ends_with(')'))
                })
        })
}

fn failed_text(record: &Map<String, Value>) -> Option<&str> {
    record.get(MODEL_COPY_FIELD)?.get("message")?.as_str()
}

/// Notes on a failed result whether the user's Stop ended it, where its text alone could mislead (S3).
pub(crate) fn mark_stop(stored: &mut Map<String, Value>, stopped: bool) {
    if failed_text(stored).is_some_and(|text| stopped || reads_as_stop(text)) {
        stored.insert(STOPPED_FIELD.to_owned(), Value::Bool(stopped));
    }
}

/// How the last run started (R1, R4, W21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStart {
    /// A user message, or the note of Let it try again (O3 E6), at this seq.
    User {
        /// The record's seq.
        seq: u64,
    },
    /// A `resumed` record, with its cause (R3, P1.6 I8).
    Resume {
        /// Restart for P1.5's resumes, provider error for a widened `chat.resume`.
        cause: ResumeCause,
    },
    /// An onboarding run's listing note, at this seq (O7 X3, H6).
    Onboarding {
        /// The record's seq.
        seq: u64,
    },
}

/// A model message started and not ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenMessage {
    /// Its id.
    pub message_id: String,
    /// Text parts with deltas and no `partEnd`: index to the text so far.
    pub open_parts: BTreeMap<u32, String>,
    /// How many `retrying` records it has (W8).
    pub retries: u32,
    /// The model that writes it, where its record says so.
    pub model: Option<String>,
}

/// A stored `taskFinished` or `taskDiscarded` with no terminal `taskState` after it yet (P2.5 C7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingClose {
    /// The task.
    pub task_id: String,
    /// `finished` or `discarded`.
    pub state: TaskRunState,
    /// The commit point's seq.
    pub seq: u64,
    /// The agent's `finish_task` call still needs a result; svapna's own close stores no note (P2.5 AO2).
    pub by: TaskClosedBy,
    /// The commit, for `finish_task`'s result.
    pub commit: Option<String>,
    /// How many paths changed, for its display.
    pub files: u64,
    /// The `tasks.jsonl` mirror, stored with the record.
    pub mirror: Option<Map<String, Value>>,
    /// Whether the close already stored its note (Q7, CH1).
    pub note_stored: bool,
    /// Whether a gate card's answer followed the commit point (O3 R8).
    pub card_answered: bool,
}

/// A gate run whose `finish_task` call has no result yet (O3 R2, R10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingGate {
    /// Its number in the task.
    pub run: u32,
    /// The `finish_task` call.
    pub call_id: String,
    /// How it ended; `None` with no `gateFinished`.
    pub end: Option<GateEnd>,
}

/// The newest plan, while nothing has answered it (b7 PL4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPlan {
    /// Its id.
    pub plan_id: String,
    /// The `propose_plan` call.
    pub call_id: String,
}

/// The last run's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the repair table reads"
)]
pub struct Tail {
    /// How the last run started.
    pub run_start: Option<RunStart>,
    /// Whether `taskState running` was stored after the run start.
    pub running_stored: bool,
    /// The run's terminal `taskState`, if stored: state and reason.
    pub terminal: Option<(TaskRunState, Option<StopReason>)>,
    /// The task the last `taskState`, `resumed` or `cancelRequested` named.
    pub task_id: Option<String>,
    /// The stopped task the last user message continued (P1.4 F4).
    pub continued_task: Option<String>,
    /// A model message cut off mid-stream.
    pub open_message: Option<OpenMessage>,
    /// Tool calls of the run with no stored result, in order: call id and name.
    pub unanswered: Vec<(String, String)>,
    /// The kind of the last `error` event with no `taskState` after it.
    pub pending_error: Option<StopReason>,
    /// The `type` of the last record.
    pub last_type: Option<String>,
    /// The last `messageEnded`'s finish reason, and whether its message had tool calls.
    pub last_ended: Option<(String, bool)>,
    /// Whether the run carries a user Stop marker (W1).
    pub user_stopped: bool,
    /// The highest seq seen.
    pub last_seq: u64,
    /// A prompt or init offer of the run with no answer and no cancel (P2.4 A5).
    pub pending_ask: Option<String>,
    /// The chat's mode from its last `modeChanged` record (P2.4 M2).
    pub mode: ChatMode,
    /// The model of its last `modelChanged` record (Claude C3 M3).
    pub model: Option<String>,
    /// The thinking level of its last `thinkingLevelChanged` record (TH4).
    pub thinking: Option<String>,
    /// As `model`, when the last run ended (Claude C4 S5).
    ended_on: Option<String>,
    /// Whether the chat was told, on this model, that Auto's check is off (Claude C3 J5).
    pub is_check_off_told: bool,
    /// A close or discard whose terminal `taskState` is missing (P2.5 C7).
    pub pending_close: Option<PendingClose>,
    /// A user's close or discard whose terminal `taskState` is stored and whose Q7 note is not yet.
    pub note_due: Option<(String, TaskRunState)>,
    /// A `finish_task` close whose terminal `taskState` is stored and whose handoff note is not yet (CH3).
    pub handoff_due: Option<PendingClose>,
    /// The gate run still to be answered (O3 R2, R10).
    pub pending_gate: Option<PendingGate>,
    /// Whether the gate failed or held this turn's `finish_task`, so the calls after it never run (O3 F3).
    pub gate_ended_turn: bool,
    /// The task let to try again whose note, which starts its run, is not stored yet (O3 R9).
    pub retry_due: Option<String>,
    /// The run's `propose_project_config` call with a stored `ok` result (O7 H6).
    pub proposal_ok: Option<String>,
    /// Whether the run stored its `onboardingProposal` (O7 H6).
    pub proposed: bool,
    /// Whether the run stored its last-call note (O7 R7).
    pub last_call_noted: bool,
    /// The newest plan, if nothing came after it that answers it (b7 PL4).
    pub open_plan: Option<OpenPlan>,
    /// Whether the last note on it told the model that the chat is in Plan (b7 PL1).
    pub is_plan_told: bool,
    /// The task's gate runs and cards (O3 R5).
    gate: GateBook,
    /// The chat's memory calls (M3 IF4).
    memory: MemoryBook,
    /// The gate's mark on the run's last `finish_task` result (O3 R7).
    gate_mark: Option<String>,
    /// The task whose last `finish_task` the gate failed, whichever run called it (P2.5 AO1).
    finish_failed: Option<String>,
    /// Tasks that already had their one reminder (P2.5 R2).
    reminded: Vec<String>,
    /// Init offers made in this chat, whether one was declined, and the ones answered yes (P2.4 N2, Q33).
    init_asks: Vec<String>,
    init_declined: bool,
    init_yes: Vec<String>,
    tool_calls_in_open: bool,
    user_since_terminal: bool,
    last_terminal: Option<(TaskRunState, Option<String>)>,
}

fn reason_of(record: &Map<String, Value>, key: &str) -> Option<StopReason> {
    record
        .get(key)
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
}

fn is_restart_stop(terminal: Option<(TaskRunState, Option<StopReason>)>) -> bool {
    matches!(
        terminal,
        Some((
            TaskRunState::Stopped,
            Some(StopReason::InterruptedByRestart)
        ))
    )
}

fn part_index(record: &Map<String, Value>) -> u32 {
    record
        .get("partIndex")
        .and_then(Value::as_u64)
        .and_then(|i| u32::try_from(i).ok())
        .unwrap_or(0)
}

impl Tail {
    /// An empty tail.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the task already had its one reminder (P2.5 R2).
    #[must_use]
    pub fn reminded(&self, task_id: &str) -> bool {
        self.reminded.iter().any(|t| t == task_id)
    }

    /// Whether the run's last `finish_task` returned a gate failure, which sends no reminder (O0-P 3b).
    #[must_use]
    pub fn gate_failed(&self) -> bool {
        self.gate_mark.as_deref() == Some(MARK_FAILED)
    }

    /// Whether the gate failed the task's last `finish_task`, in this run or an earlier one (P2.5 AO1).
    #[must_use]
    pub fn finish_failed(&self, task_id: &str) -> bool {
        self.finish_failed.as_deref() == Some(task_id)
    }

    /// The plan that waits for the user (b7 PL4).
    #[must_use]
    pub fn waiting_plan(&self) -> Option<&str> {
        let is_waiting = matches!(self.terminal, Some((TaskRunState::Waiting, _)));
        let plan = self.open_plan.as_ref().filter(|_| is_waiting);
        plan.map(|plan| plan.plan_id.as_str())
    }

    /// The task's gate runs and cards from the same records (O3 R5).
    #[must_use]
    pub fn gate(&self) -> &GateBook {
        &self.gate
    }

    /// The chat's memory calls from the same records (M3 IF4).
    #[must_use]
    pub fn memory(&self) -> &MemoryBook {
        &self.memory
    }

    /// Whether the run's last `finish_task` found the project's settings held (O3 R7).
    #[must_use]
    pub fn gate_held(&self) -> bool {
        self.gate_mark.as_deref() == Some(MARK_HELD)
    }

    /// Whether the user declined an init offer in this chat (P2.4 N2).
    #[must_use]
    pub fn init_declined(&self) -> bool {
        self.init_declined
    }

    /// The init offers answered yes; each counts as made only once its `initStarted` record shows P2.2 N3 started (Q33).
    #[must_use]
    pub fn init_yes(&self) -> &[String] {
        &self.init_yes
    }

    /// Whether the last run is an onboarding run (O7 H6).
    #[must_use]
    pub const fn is_onboarding(&self) -> bool {
        matches!(self.run_start, Some(RunStart::Onboarding { .. }))
    }

    /// Whether the last run was cut off (R1).
    #[must_use]
    pub fn is_cut_off(&self) -> bool {
        self.run_start.is_some() && self.terminal.is_none()
    }

    /// Whether the task resumes by itself (R3, R4): two cut-offs in a row wait for the user.
    #[must_use]
    pub fn is_auto_resumable(&self) -> bool {
        is_restart_stop(self.terminal)
            && matches!(
                self.run_start,
                Some(
                    RunStart::User { .. }
                        | RunStart::Resume {
                            cause: ResumeCause::ProviderError | ResumeCause::Stopped
                        }
                )
            )
    }

    /// Whether the last model message was declined (Claude C3 D1).
    #[must_use]
    pub fn is_declined(&self) -> bool {
        let last = self.last_ended.as_ref();
        last.is_some_and(|(reason, _)| reason == DECLINED)
    }

    /// The cause a `chat.resume` of the latest stop records, if it may resume (R3, W9, P1.6 I8, Claude C4 S5); `first` is the model the chat was created on.
    #[must_use]
    pub fn resume_cause(&self, first: Option<&str>) -> Option<ResumeCause> {
        let on = |model: &Option<String>| model.as_deref().or(first).map(str::to_owned);
        match self.terminal {
            _ if is_restart_stop(self.terminal) => Some(ResumeCause::Restart),
            Some((TaskRunState::Stopped, Some(reason))) if is_provider_error_stop(reason) => {
                Some(ResumeCause::ProviderError)
            }
            Some((
                TaskRunState::Stopped,
                Some(StopReason::UserStopped | StopReason::ContextLimit),
            )) if on(&self.model) != on(&self.ended_on) => Some(ResumeCause::Stopped),
            _ if self.is_limit_stop() => Some(ResumeCause::Stopped),
            _ => None,
        }
    }

    /// Whether the latest run stopped at the user's own daily limit (b6 R1).
    #[must_use]
    pub const fn is_limit_stop(&self) -> bool {
        matches!(
            self.terminal,
            Some((
                TaskRunState::Stopped,
                Some(StopReason::DailyLimit | StopReason::LimitUnreadable)
            ))
        )
    }

    /// Applies one stored record.
    #[expect(
        clippy::too_many_lines,
        reason = "one match over the record kinds reads best in one place"
    )]
    pub fn apply(&mut self, record: &Map<String, Value>) {
        if let Some(seq) = record.get("seq").and_then(Value::as_u64) {
            self.last_seq = self.last_seq.max(seq);
        }
        let kind = record
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        if let Some(task) = text("taskId") {
            self.task_id = Some(task);
        }
        self.gate.apply(record);
        self.memory.apply(record);
        if matches!(
            kind.as_str(),
            "userMessage" | "resumed" | "taskFinished" | "taskDiscarded"
        ) {
            self.open_plan = None;
        }
        match kind.as_str() {
            // P1.6 C14: a user message is a run start only when no run is open.
            "userMessage" if self.run_start.is_some() && self.terminal.is_none() => {}
            "userMessage" => {
                // P2.5 O1: a new message continues a task still open, stopped or waiting.
                self.continued_task = match &self.last_terminal {
                    Some((TaskRunState::Stopped | TaskRunState::Waiting, task))
                        if !self.user_since_terminal =>
                    {
                        task.clone()
                    }
                    _ => None,
                };
                self.start_run(RunStart::User {
                    seq: record.get("seq").and_then(Value::as_u64).unwrap_or(0),
                });
                self.user_since_terminal = true;
            }
            "resumed" => {
                self.continued_task = None;
                let cause = record
                    .get("cause")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or(ResumeCause::Restart);
                self.start_run(RunStart::Resume { cause });
            }
            "taskState" => self.apply_task_state(record),
            "taskFinished" | "taskDiscarded" => {
                let state = if kind == "taskFinished" {
                    TaskRunState::Finished
                } else {
                    TaskRunState::Discarded
                };
                self.pending_close = text("taskId").map(|task_id| PendingClose {
                    task_id,
                    state,
                    seq: record.get("seq").and_then(Value::as_u64).unwrap_or(0),
                    by: match record.get("by").and_then(Value::as_str) {
                        Some("agent") => TaskClosedBy::Agent,
                        Some("harness") => TaskClosedBy::Harness,
                        _ => TaskClosedBy::User,
                    },
                    commit: text("commit"),
                    files: record
                        .get("filesChanged")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                    mirror: record
                        .get(crate::task::MIRROR_FIELD)
                        .and_then(Value::as_object)
                        .cloned(),
                    note_stored: false,
                    card_answered: false,
                });
            }
            "harnessNote" => {
                if matches!(
                    record.get("kind").and_then(Value::as_str),
                    Some("closed" | "discarded" | "handoff")
                ) {
                    self.note_due = None;
                    self.handoff_due = None;
                    if let Some(pending) = self.pending_close.as_mut() {
                        pending.note_stored = true;
                    }
                }
                if record.get("kind").and_then(Value::as_str) == Some("gateRetry")
                    && !self.is_cut_off()
                {
                    self.start_run(RunStart::User {
                        seq: record.get("seq").and_then(Value::as_u64).unwrap_or(0),
                    });
                    self.continued_task = text("taskId");
                    self.user_since_terminal = true;
                }
                match record.get("kind").and_then(Value::as_str) {
                    Some("planBegan") => self.is_plan_told = true,
                    Some("planEnded") => self.is_plan_told = false,
                    Some("onboardingListing") => self.start_run(RunStart::Onboarding {
                        seq: record.get("seq").and_then(Value::as_u64).unwrap_or(0),
                    }),
                    Some("onboardingLastCall") => self.last_call_noted = true,
                    _ => {}
                }
                if record.get("kind").and_then(Value::as_str) == Some("reminder")
                    && let Some(task) = text("taskId")
                    && !self.reminded.contains(&task)
                {
                    self.reminded.push(task);
                }
            }
            "planProposed" => {
                self.open_plan = text("planId").map(|plan_id| OpenPlan {
                    plan_id,
                    call_id: text(crate::plan::CALL_FIELD).unwrap_or_default(),
                });
            }
            "planAccepted" => {
                self.open_plan = None;
                self.set_mode(record);
                let task = self.task_id.clone();
                self.start_run(RunStart::User {
                    seq: record.get("seq").and_then(Value::as_u64).unwrap_or(0),
                });
                self.continued_task = task;
                self.user_since_terminal = true;
            }
            "cancelRequested" => self.user_stopped = true,
            "onboardingProposal" => self.proposed = true,
            "messageStarted" => {
                self.open_message = Some(OpenMessage {
                    message_id: text("messageId").unwrap_or_default(),
                    model: text(MODEL_FIELD),
                    ..OpenMessage::default()
                });
                self.tool_calls_in_open = false;
                self.gate_ended_turn = false;
            }
            "gateStarted" => {
                self.pending_gate = text("callId").map(|call_id| PendingGate {
                    run: record
                        .get("run")
                        .and_then(Value::as_u64)
                        .and_then(|r| u32::try_from(r).ok())
                        .unwrap_or(0),
                    call_id,
                    end: None,
                });
            }
            "gateFinished" => {
                let end = GateEnd::of(record);
                if end
                    .as_ref()
                    .is_some_and(|e| e.result == GateResult::Stopped)
                {
                    self.user_stopped = true;
                }
                if let Some(gate) = self.pending_gate.as_mut() {
                    gate.end = end;
                }
            }
            "gateCardAnswered" => {
                if let Some(pending) = self.pending_close.as_mut() {
                    pending.card_answered = true;
                }
                if text("answer").as_deref() == Some("tryAgain") {
                    self.retry_due = self.task_id.clone();
                }
            }
            "retrying" => {
                if let Some(open) = self.open_message.as_mut() {
                    open.retries += 1;
                }
            }
            "textDelta" => {
                if let Some(open) = self.open_message.as_mut() {
                    open.open_parts
                        .entry(part_index(record))
                        .or_default()
                        .push_str(&text("text").unwrap_or_default());
                }
            }
            "partEnd" => {
                if let Some(open) = self.open_message.as_mut() {
                    open.open_parts.remove(&part_index(record));
                }
            }
            "toolCall" => {
                if let (Some(call), Some(name)) = (text("callId"), text("name")) {
                    self.unanswered.push((call, name));
                }
                self.tool_calls_in_open = true;
            }
            "messageEnded" => {
                self.open_message = None;
                let reason = text("finishReason").unwrap_or_default();
                if reason == INTERRUPTED_BY_USER {
                    self.user_stopped = true;
                }
                self.last_ended = Some((reason, self.tool_calls_in_open));
            }
            "toolResult" => {
                if let Some(call) = text("callId") {
                    self.unanswered.retain(|(c, _)| *c != call);
                    if self
                        .pending_gate
                        .as_ref()
                        .is_some_and(|g| g.call_id == call)
                    {
                        self.pending_gate = None;
                    }
                }
                if text("name").as_deref() == Some(PROPOSE_PROJECT_CONFIG)
                    && text("outcome").as_deref() == Some("ok")
                {
                    self.proposal_ok = text("callId");
                }
                let mark = text(GATE_FIELD);
                // A second `finish_task` of the turn that never ran says nothing of the gate.
                if text("name").as_deref() == Some(FINISH_TASK)
                    && text("outcome").as_deref() != Some("notRun")
                {
                    self.gate_ended_turn = mark.is_some();
                    self.gate_mark.clone_from(&mark);
                    self.finish_failed = self.task_id.clone().filter(|_| self.gate_failed());
                }
                // A record of an earlier version has only the text.
                let interrupted = record
                    .get(STOPPED_FIELD)
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| failed_text(record).is_some_and(reads_as_stop));
                // A failed check's output may hold any text.
                if interrupted && mark.is_none() {
                    self.user_stopped = true;
                }
            }
            "error" => self.pending_error = reason_of(record, "kind"),
            "permissionAsked" => self.pending_ask = text("askId"),
            "initGitOffered" => {
                self.pending_ask = text("askId");
                if let Some(id) = text("askId") {
                    self.init_asks.push(id);
                }
            }
            "permissionAnswered" | "permissionCancelled" => {
                let id = text("askId");
                if kind == "permissionAnswered"
                    && let Some(i) = id.as_ref().filter(|i| self.init_asks.contains(i))
                {
                    if record.get("answer").and_then(Value::as_str) == Some("deny") {
                        self.init_declined = true;
                    } else {
                        self.init_yes.push(i.clone());
                    }
                }
                if id.is_some() && self.pending_ask == id {
                    self.pending_ask = None;
                }
            }
            "modeChanged" => {
                self.set_mode(record);
                if self.mode != ChatMode::Plan {
                    self.open_plan = None;
                }
                return;
            }
            "modelChanged" => {
                self.model = text("model").or(self.model.take());
                self.is_check_off_told = false;
                return;
            }
            "thinkingLevelChanged" => {
                self.thinking = text("level");
                return;
            }
            "autoCheckOff" => self.is_check_off_told = true,
            "permissionRuleUndone" => return,
            _ => {}
        }
        self.last_type = Some(kind);
    }

    fn set_mode(&mut self, record: &Map<String, Value>) {
        let mode = record.get("mode").cloned();
        if let Some(mode) = mode.and_then(|v| serde_json::from_value(v).ok()) {
            self.mode = mode;
        }
    }

    fn apply_task_state(&mut self, record: &Map<String, Value>) {
        let state = record
            .get("state")
            .cloned()
            .and_then(|v| serde_json::from_value::<TaskRunState>(v).ok());
        match state {
            Some(TaskRunState::Running) => self.running_stored = true,
            Some(
                s @ (TaskRunState::Waiting
                | TaskRunState::Stopped
                | TaskRunState::Finished
                | TaskRunState::Discarded),
            ) => {
                if matches!(s, TaskRunState::Finished | TaskRunState::Discarded) {
                    let closed = self.pending_close.take().filter(|p| !p.note_stored);
                    self.note_due = closed
                        .as_ref()
                        .filter(|p| p.by == TaskClosedBy::User)
                        .map(|p| (p.task_id.clone(), s));
                    self.handoff_due = closed
                        .filter(|p| p.by == TaskClosedBy::Agent && s == TaskRunState::Finished);
                }
                self.terminal = Some((s, reason_of(record, "reason")));
                self.ended_on.clone_from(&self.model);
                self.pending_error = None;
                self.user_since_terminal = false;
                self.last_terminal = Some((s, self.task_id.clone()));
            }
            None => {}
        }
    }

    fn start_run(&mut self, start: RunStart) {
        self.note_due = None;
        self.handoff_due = None;
        self.run_start = Some(start);
        self.running_stored = false;
        self.terminal = None;
        self.open_message = None;
        self.unanswered.clear();
        self.pending_error = None;
        self.last_ended = None;
        self.tool_calls_in_open = false;
        self.user_stopped = false;
        self.pending_ask = None;
        self.pending_gate = None;
        self.gate_ended_turn = false;
        self.gate_mark = None;
        self.retry_due = None;
        self.proposal_ok = None;
        self.proposed = false;
        self.last_call_noted = false;
    }
}
