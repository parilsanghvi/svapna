//! The agent loop (P1.4 L1 to L7, V1 to V4, C5, K2, M5 to M8, G1 to G5,
//! H1 to H8, H30, H32).
//!
//! One loop per chat: check the context, call the provider, store and send
//! each stream event, check the turn's tool calls (layer 1), run them one
//! after another, store their results, and repeat until a turn has no tool
//! call (`waiting`) or something stops the run.
//!
//! Every event is stored before it is sent (N3): [`Recorder::put`] appends
//! the record, applies it to the in-memory history, then publishes it. The
//! chat's files are read once, before the run; nothing is re-read per turn.
//! Store and tool work runs on tokio's blocking pool.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ChatEvent, MessageRole, RetryingReason, StopReason, TaskRunState, ToolResultOutcome,
};
use svapna_provider::{
    CallRequest, Clock, Event, Provider, ProviderError, RetryReason, ToolOutcome, Usage,
};
use svapna_store::{ChatId, ChatState, ContextBudgets, ModelCall, Store, StoreError, rfc3339_utc};

use crate::context::{Slots, check_budgets, system_instruction};
use crate::copy;
use crate::history::ChatHistory;
use crate::records::{MODEL_COPY_FIELD, PROVIDER_FIELD, TEXT_FIELD, record_body};
use crate::tools::{self, Sandbox, ToolContext};

/// Text deltas of one part are coalesced into one record per window (M8,
/// H30).
pub const DELTA_WINDOW: Duration = Duration::from_millis(100);

/// K2: this many identical failing calls in a row stop the run.
pub const REPEAT_LIMIT: u32 = 3;

/// Where stored events go once they are stored: the daemon sends them to
/// the chat's subscribers (M4, M5).
pub trait EventSink: Send + Sync {
    /// Sends one stored event.
    fn publish(&self, chat_id: &ChatId, seq: u64, event: &ChatEvent);

    /// The run's final `taskState` is stored and the chat is `idle` again;
    /// called just before that event is published, so a client that reacts
    /// to it can send at once (the daemon releases the chat here).
    fn finish(&self, chat_id: &ChatId) {
        let _ = chat_id;
    }
}

/// The settings a run takes from config (L4, V3, C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSettings {
    /// `models.wake`.
    pub model: String,
    /// `agent.layer1_retries`.
    pub layer1_retries: u32,
    /// `context.budget_tokens.*`.
    pub budgets: ContextBudgets,
    /// The provider name meter rows carry.
    pub meter_provider: svapna_store::Provider,
}

/// Everything one run needs.
pub struct TaskRun {
    /// The store.
    pub store: Arc<Store>,
    /// The provider.
    pub provider: Arc<dyn Provider>,
    /// Where stored events go.
    pub sink: Arc<dyn EventSink>,
    /// The clock for the delta window (H30) and timings.
    pub clock: Arc<dyn Clock>,
    /// The chat.
    pub chat_id: ChatId,
    /// The task this run belongs to.
    pub task_id: String,
    /// The chat folder, as picked.
    pub folder: PathBuf,
    /// svapna home, which the tools never read (F3).
    pub home: PathBuf,
    /// The global git excludes file (H22).
    pub global_excludes: Option<PathBuf>,
    /// The system prompt's text (C2).
    pub system_prompt: String,
    /// Config.
    pub settings: RunSettings,
    /// The chat's history so far, user message of this run included.
    pub history: ChatHistory,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    /// A turn had no tool call (T2).
    Waiting,
    /// The run stopped, with its reason.
    Stopped(StopReason),
    /// A store write failed, so nothing more could be recorded.
    Failed,
}

/// What a run hands back.
#[derive(Debug)]
pub struct RunEnd {
    /// How it ended.
    pub outcome: RunOutcome,
    /// The history with every record of the run applied.
    pub history: ChatHistory,
}

/// A failure that ends the run without a record: the store failed.
#[derive(Debug)]
struct Fault;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(f).await.ok()
}

fn map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// A new message id: a `UUIDv7` (M5).
fn new_message_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Canonical JSON for comparing arguments (K2): object keys sorted at every
/// level.
#[must_use]
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*k).clone()).to_string());
                out.push(':');
                if let Some(v) = m.get(*k) {
                    write_canonical(v, out);
                }
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(v, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The K2 breaker: identical failing calls in a row, counted only over
/// calls that ran (G4, H8).
#[derive(Debug, Default)]
struct RepeatGuard {
    last: Option<(String, String)>,
    count: u32,
}

impl RepeatGuard {
    /// Records one call that ran; true when it is the third identical
    /// failure in a row.
    fn observe(&mut self, name: &str, args: &str, failed: bool) -> bool {
        if !failed {
            self.last = None;
            self.count = 0;
            return false;
        }
        let key = (name.to_owned(), args.to_owned());
        if self.last.as_ref() == Some(&key) {
            self.count += 1;
        } else {
            self.last = Some(key);
            self.count = 1;
        }
        self.count >= REPEAT_LIMIT
    }
}

/// One tool call of a turn.
#[derive(Debug, Clone)]
struct TurnCall {
    call_id: String,
    name: String,
    args: Map<String, Value>,
}

/// How a model call ended.
#[derive(Debug, Clone)]
enum Ending {
    Finished(String),
    Error(ProviderError),
}

/// One model call's outcome.
struct Turn {
    message_id: Option<String>,
    calls: Vec<TurnCall>,
    ending: Ending,
    usage: Usage,
}

/// A text delta waiting for its window to close (M8).
struct PendingDelta {
    part_index: usize,
    text: String,
    deadline: Duration,
}

/// Stores records, applies them to the history and publishes them.
struct Recorder {
    store: Arc<Store>,
    sink: Arc<dyn EventSink>,
    chat_id: ChatId,
    task_id: String,
    history: ChatHistory,
    /// Whether the final `taskState` was stored (and the chat set idle).
    finished: bool,
}

impl Recorder {
    /// Stores `event` (with its stored-only fields), then publishes it
    /// (N3).
    async fn put(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
    ) -> Result<u64, Fault> {
        self.put_inner(event, stored_only, false).await
    }

    /// As [`Recorder::put`]; for the run's final event, the chat is set
    /// `idle` and the sink told the run is over between storing and
    /// publishing (T2).
    async fn put_inner(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
        last: bool,
    ) -> Result<u64, Fault> {
        let body = record_body(&event, stored_only);
        let store = Arc::clone(&self.store);
        let chat = self.chat_id.clone();
        let (seq, body) = blocking(move || {
            let seq = store.append_message(&chat, &body);
            (seq, body)
        })
        .await
        .ok_or(Fault)?;
        let seq = seq.map_err(|e| {
            tracing::error!(chat = %self.chat_id, error = %e, "a chat record could not be stored; the run stops");
            Fault
        })?;
        self.history.apply(&body);
        if last {
            let store = Arc::clone(&self.store);
            let chat = self.chat_id.clone();
            if let Some(Err(e)) =
                blocking(move || store.set_chat_state(&chat, ChatState::Idle)).await
            {
                log_state_error(&e);
            }
            self.finished = true;
            self.sink.finish(&self.chat_id);
        }
        self.sink.publish(&self.chat_id, seq, &event);
        Ok(seq)
    }

    /// Appends a `log.jsonl` record. A failure is a diagnostics warning,
    /// not a stop: the log is not the transcript.
    async fn log(&self, body: Value) {
        let store = Arc::clone(&self.store);
        let chat = self.chat_id.clone();
        let body = map(body);
        let result = blocking(move || store.append_log(&chat, &body)).await;
        if let Some(Err(e)) = result {
            tracing::warn!(chat = %self.chat_id, error = %e, "a log record could not be stored");
        }
    }

    fn now_rfc3339(&self) -> String {
        rfc3339_utc(self.store.clock().now())
    }

    async fn task_state(
        &mut self,
        state: TaskRunState,
        reason: Option<StopReason>,
    ) -> Result<(), Fault> {
        let last = state != TaskRunState::Running;
        self.put_inner(
            ChatEvent::TaskState {
                task_id: self.task_id.clone(),
                state,
                reason,
            },
            Map::new(),
            last,
        )
        .await
        .map(|_| ())
    }

    /// `error` then `taskState stopped` (G3, H6).
    async fn stop(&mut self, reason: StopReason, message: String) -> Result<RunOutcome, Fault> {
        self.put(
            ChatEvent::Error {
                kind: reason,
                message,
            },
            Map::new(),
        )
        .await?;
        self.task_state(TaskRunState::Stopped, Some(reason)).await?;
        Ok(RunOutcome::Stopped(reason))
    }

    /// Stores one tool result: the event, plus the model's copy (G1).
    async fn result(
        &mut self,
        call: &TurnCall,
        outcome: ToolResultOutcome,
        model_copy: &ToolOutcome,
        display: String,
    ) -> Result<(), Fault> {
        let mut stored = Map::new();
        stored.insert(
            MODEL_COPY_FIELD.to_owned(),
            serde_json::to_value(model_copy).unwrap_or(Value::Null),
        );
        self.put(
            ChatEvent::ToolResult {
                call_id: call.call_id.clone(),
                name: call.name.clone(),
                outcome,
                display,
            },
            stored,
        )
        .await
        .map(|_| ())
    }

    /// A `notRun` result (L3, V2, G1): Gemini gets an error with the text.
    async fn not_run(&mut self, call: &TurnCall, text: String) -> Result<(), Fault> {
        let display = format!("{}: not run", tools::text::one_line(&call.name, 40));
        self.result(
            call,
            ToolResultOutcome::NotRun,
            &ToolOutcome::Error { message: text },
            display,
        )
        .await
    }
}

fn u32_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn retry_reason(reason: RetryReason) -> RetryingReason {
    match reason {
        RetryReason::RateLimited => RetryingReason::RateLimited,
        RetryReason::QuotaUnclear => RetryingReason::QuotaUnclear,
        RetryReason::Transient => RetryingReason::Transient,
    }
}

fn error_kind(error: &ProviderError) -> String {
    serde_json::to_value(error)
        .ok()
        .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "error".to_owned())
}

struct Loop {
    rec: Recorder,
    provider: Arc<dyn Provider>,
    clock: Arc<dyn Clock>,
    settings: RunSettings,
    system_prompt: String,
    tools: Arc<ToolContext>,
}

impl Loop {
    async fn flush(
        &mut self,
        message_id: &str,
        pending: &mut Option<PendingDelta>,
    ) -> Result<(), Fault> {
        if let Some(p) = pending.take() {
            self.rec
                .put(
                    ChatEvent::TextDelta {
                        message_id: message_id.to_owned(),
                        part_index: u32_of(p.part_index),
                        text: p.text,
                    },
                    Map::new(),
                )
                .await?;
        }
        Ok(())
    }

    async fn part_end(
        &mut self,
        message_id: &str,
        part_index: usize,
        text: String,
        provider: Option<Value>,
    ) -> Result<(), Fault> {
        let mut stored = Map::new();
        if let Some(p) = provider {
            stored.insert(PROVIDER_FIELD.to_owned(), p);
        }
        stored.insert(TEXT_FIELD.to_owned(), Value::String(text));
        self.rec
            .put(
                ChatEvent::PartEnd {
                    message_id: message_id.to_owned(),
                    part_index: u32_of(part_index),
                },
                stored,
            )
            .await
            .map(|_| ())
    }

    /// Runs one model call and stores its stream (M7, M8, H3, H4, H30).
    #[expect(
        clippy::too_many_lines,
        reason = "one match over the stream's event kinds reads best in one place"
    )]
    async fn model_call(&mut self, request: CallRequest) -> Result<Turn, Fault> {
        let call = self.provider.call(request);
        let mut events = call.events;
        let handle = call.usage;
        let mut message_id: Option<String> = None;
        let mut open_text: BTreeMap<usize, String> = BTreeMap::new();
        let mut pending: Option<PendingDelta> = None;
        let mut calls = Vec::new();
        let mut usage: Option<Usage> = None;
        let ending = loop {
            let next = match &pending {
                Some(p) => {
                    let wait = p.deadline.saturating_sub(self.clock.now());
                    let sleep = self.clock.sleep(wait);
                    tokio::select! {
                        event = events.next() => Some(event),
                        () = sleep => None,
                    }
                }
                None => Some(events.next().await),
            };
            let Some(event) = next else {
                // The window closed with no new event (H30).
                if let Some(id) = message_id.clone() {
                    self.flush(&id, &mut pending).await?;
                }
                continue;
            };
            let Some(event) = event else {
                // The stream ended without a final event.
                break Ending::Error(ProviderError::Transient);
            };
            // H3: a call that sent nothing starts no message.
            if message_id.is_none() {
                if let Event::Error(e) = &event
                    && handle.get().attempts == 0
                {
                    break Ending::Error(e.clone());
                }
                let id = new_message_id();
                self.rec
                    .put(
                        ChatEvent::MessageStarted {
                            message_id: id.clone(),
                            role: MessageRole::Model,
                        },
                        Map::new(),
                    )
                    .await?;
                message_id = Some(id);
            }
            let id = message_id.clone().unwrap_or_default();
            match event {
                Event::TextDelta { part_index, text } => {
                    open_text.entry(part_index).or_default().push_str(&text);
                    match &mut pending {
                        Some(p) if p.part_index == part_index => p.text.push_str(&text),
                        _ => {
                            self.flush(&id, &mut pending).await?;
                            pending = Some(PendingDelta {
                                part_index,
                                text,
                                deadline: self.clock.now() + DELTA_WINDOW,
                            });
                        }
                    }
                }
                Event::PartEnd {
                    part_index,
                    provider,
                } => {
                    self.flush(&id, &mut pending).await?;
                    let text = open_text.remove(&part_index).unwrap_or_default();
                    self.part_end(&id, part_index, text, provider).await?;
                }
                Event::ToolCall {
                    part_index,
                    call_id,
                    name,
                    args,
                    provider,
                } => {
                    self.flush(&id, &mut pending).await?;
                    let mut stored = Map::new();
                    if let Some(p) = provider {
                        stored.insert(PROVIDER_FIELD.to_owned(), p);
                    }
                    self.rec
                        .put(
                            ChatEvent::ToolCall {
                                message_id: id.clone(),
                                part_index: u32_of(part_index),
                                call_id: call_id.clone(),
                                name: name.clone(),
                                args: args.clone(),
                            },
                            stored,
                        )
                        .await?;
                    calls.push(TurnCall {
                        call_id,
                        name,
                        args,
                    });
                }
                Event::Retrying {
                    attempt,
                    wait_seconds,
                    reason,
                } => {
                    self.flush(&id, &mut pending).await?;
                    self.rec
                        .put(
                            ChatEvent::Retrying {
                                attempt,
                                wait_seconds,
                                reason: retry_reason(reason),
                            },
                            Map::new(),
                        )
                        .await?;
                }
                Event::Usage(u) => usage = Some(u),
                Event::Finished { reason } => break Ending::Finished(reason),
                Event::Error(e) => break Ending::Error(e),
            }
        };
        drop(events);
        if let Some(id) = message_id.clone() {
            self.flush(&id, &mut pending).await?;
            // H4: a part cut off by the end of the stream still gets its
            // `partEnd`, with the text that arrived.
            for (part_index, text) in std::mem::take(&mut open_text) {
                self.part_end(&id, part_index, text, None).await?;
            }
        }
        Ok(Turn {
            message_id,
            calls,
            ending,
            usage: usage.unwrap_or_else(|| handle.get()),
        })
    }

    /// The meter row, the `modelCall` log record and the diagnostics line
    /// of one call (L5, L6, H3).
    async fn account(&self, turn: &Turn, started_at: String) {
        let usage = &turn.usage;
        let ended_with = match &turn.ending {
            Ending::Finished(reason) => reason.clone(),
            Ending::Error(e) => error_kind(e),
        };
        if usage.attempts > 0 {
            let row = ModelCall {
                provider: self.settings.meter_provider,
                model: self.settings.model.clone(),
                calls: 1,
                attempts: u64::from(usage.attempts),
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
                tokens_complete: usage.complete,
                role: "wake".to_owned(),
                owner: self.rec.task_id.clone(),
                chat_id: Some(self.rec.chat_id.clone()),
            };
            let store = Arc::clone(&self.rec.store);
            if let Some(Err(e)) = blocking(move || store.record_model_call(&row)).await {
                tracing::warn!(chat = %self.rec.chat_id, error = %e, "a meter row could not be written");
            }
        }
        self.rec
            .log(json!({
                "type": "modelCall",
                "taskId": self.rec.task_id,
                "messageId": turn.message_id,
                "model": self.settings.model,
                "modelVersion": usage.model_version,
                "attempts": usage.attempts,
                "usage": {
                    "inputTokens": usage.input_tokens,
                    "outputTokens": usage.output_tokens,
                    "totalTokens": usage.total_tokens,
                    "complete": usage.complete,
                },
                "endedWith": ended_with,
                "startedAt": started_at,
            }))
            .await;
        tracing::info!(
            chat = %self.rec.chat_id,
            task = self.rec.task_id.as_str(),
            message = turn.message_id.as_deref(),
            model = self.settings.model.as_str(),
            model_version = usage.model_version.as_deref(),
            attempts = usage.attempts,
            ended_with = ended_with.as_str(),
            "model call"
        );
    }

    /// Runs one valid call and stores its result (L2, R5, H32).
    async fn run_call(&mut self, call: &TurnCall) -> Result<bool, Fault> {
        let started_at = self.rec.now_rfc3339();
        let started = self.clock.now();
        let tools = Arc::clone(&self.tools);
        let (name, args) = (call.name.clone(), call.args.clone());
        let run = blocking(move || tools::run(&tools, &name, &args))
            .await
            .unwrap_or_else(|| {
                tools::ToolRun::error(
                    "the tool failed unexpectedly".to_owned(),
                    format!("{}: failed", call.name),
                )
            });
        let duration_ms =
            u64::try_from(self.clock.now().saturating_sub(started).as_millis()).unwrap_or(u64::MAX);
        let outcome = if run.ok {
            ToolResultOutcome::Ok
        } else {
            ToolResultOutcome::Error
        };
        self.rec
            .log(json!({
                "type": "toolCall",
                "taskId": self.rec.task_id,
                "callId": call.call_id,
                "name": call.name,
                "args": call.args,
                "outcome": outcome,
                "fullResult": run.full_text,
                "startedAt": started_at,
                "durationMs": duration_ms,
            }))
            .await;
        let model_copy = if run.ok {
            ToolOutcome::Ok {
                output: Value::String(run.model_text),
            }
        } else {
            ToolOutcome::Error {
                message: run.model_text,
            }
        };
        self.rec
            .result(call, outcome, &model_copy, run.display)
            .await?;
        Ok(run.ok)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the loop's turn order (G3) reads best as one sequence"
    )]
    async fn run(&mut self) -> Result<RunOutcome, Fault> {
        self.rec.task_state(TaskRunState::Running, None).await?;
        let declarations = tools::declarations();
        let slots = Slots::default();
        let system = system_instruction(&self.system_prompt, &slots);
        let context_tokens = self
            .provider
            .capabilities(&self.settings.model)
            .context_tokens;
        let mut reasks: u32 = 0;
        let mut repeat = RepeatGuard::default();
        loop {
            let request = CallRequest {
                model: self.settings.model.clone(),
                system: system.clone(),
                messages: self.rec.history.messages().to_vec(),
                tools: declarations.clone(),
            };
            // C5, H9, H10: over budget stops before any call.
            if check_budgets(
                &self.system_prompt,
                &slots,
                &request,
                &self.settings.budgets,
                context_tokens,
            )
            .is_err()
            {
                return self
                    .rec
                    .stop(StopReason::ContextLimit, copy::CONTEXT_LIMIT.to_owned())
                    .await;
            }
            let started_at = self.rec.now_rfc3339();
            let turn = self.model_call(request).await?;
            self.account(&turn, started_at).await;
            if let Some(id) = &turn.message_id {
                let finish_reason = match &turn.ending {
                    Ending::Finished(reason) => reason.clone(),
                    Ending::Error(_) => "error".to_owned(),
                };
                self.rec
                    .put(
                        ChatEvent::MessageEnded {
                            message_id: id.clone(),
                            finish_reason,
                        },
                        Map::new(),
                    )
                    .await?;
            }
            // Layer 1 (V1, V2, G5): every call of the turn is checked first.
            let failure = match &turn.ending {
                Ending::Error(ProviderError::MalformedToolCall) => {
                    let errors = vec![copy::MALFORMED_TOOL_CALL.to_owned()];
                    let results: Vec<Option<String>> = turn.calls.iter().map(|_| None).collect();
                    Some((errors, results, Some(copy::MALFORMED_TOOL_CALL)))
                }
                Ending::Error(e) => {
                    let reason = copy::provider_reason(e);
                    for call in &turn.calls {
                        self.rec
                            .not_run(call, copy::not_run_stopped(reason))
                            .await?;
                    }
                    let message = copy::provider_copy(e, &self.settings.model);
                    return self.rec.stop(reason, message).await;
                }
                Ending::Finished(_) if turn.calls.is_empty() => {
                    self.rec.task_state(TaskRunState::Waiting, None).await?;
                    return Ok(RunOutcome::Waiting);
                }
                Ending::Finished(_) => {
                    let results: Vec<Option<String>> = turn
                        .calls
                        .iter()
                        .map(|c| tools::validate(&c.name, &c.args).err())
                        .collect();
                    let errors: Vec<String> = results.iter().flatten().cloned().collect();
                    (!errors.is_empty()).then_some((errors, results, None))
                }
            };
            if let Some((errors, results, malformation)) = failure {
                for (call, error) in turn.calls.iter().zip(&results) {
                    match error {
                        Some(e) => {
                            let display =
                                format!("{}: invalid call", tools::text::one_line(&call.name, 40));
                            self.rec
                                .result(
                                    call,
                                    ToolResultOutcome::Error,
                                    &ToolOutcome::Error { message: e.clone() },
                                    display,
                                )
                                .await?;
                        }
                        None => {
                            self.rec
                                .not_run(call, copy::not_run_invalid_turn(malformation))
                                .await?;
                        }
                    }
                }
                let joined = errors.join("; ");
                // V3, F5, H2: the turn that exhausts layer 1 gets no re-ask.
                if reasks >= self.settings.layer1_retries {
                    return self
                        .rec
                        .stop(
                            StopReason::Layer1RetriesExhausted,
                            copy::layer1_exhausted(&joined),
                        )
                        .await;
                }
                reasks += 1;
                self.rec
                    .put(
                        ChatEvent::Layer1Reask {
                            attempt: reasks,
                            error: joined,
                        },
                        Map::new(),
                    )
                    .await?;
                self.rec
                    .log(json!({
                        "type": "layer1Reask",
                        "taskId": self.rec.task_id,
                        "attempt": reasks,
                        "errors": errors,
                    }))
                    .await;
                continue;
            }
            reasks = 0;
            // L2: the turn's calls, one after another, in the model's order.
            for (i, call) in turn.calls.iter().enumerate() {
                let ok = self.run_call(call).await?;
                let args = canonical_json(&Value::Object(call.args.clone()));
                if repeat.observe(&call.name, &args, !ok) {
                    let reason = StopReason::RepeatedToolFailure;
                    for rest in &turn.calls[i + 1..] {
                        self.rec
                            .not_run(rest, copy::not_run_stopped(reason))
                            .await?;
                    }
                    let shown = tools::text::one_line(&args, 200);
                    return self
                        .rec
                        .stop(reason, copy::repeated_failure(&call.name, &shown))
                        .await;
                }
            }
        }
    }
}

/// Runs one task's loop to its end (L1). Sets the chat's state to `running`
/// for the run and back to `idle` after it (T2).
pub async fn run_task(run: TaskRun) -> RunEnd {
    let TaskRun {
        store,
        provider,
        sink,
        clock,
        chat_id,
        task_id,
        folder,
        home,
        global_excludes,
        system_prompt,
        settings,
        history,
    } = run;
    let set_state = |state: ChatState| {
        let store = Arc::clone(&store);
        let chat = chat_id.clone();
        async move {
            match blocking(move || store.set_chat_state(&chat, state)).await {
                Some(Ok(())) => true,
                Some(Err(e)) => {
                    log_state_error(&e);
                    false
                }
                None => false,
            }
        }
    };
    let rec = Recorder {
        store: Arc::clone(&store),
        sink,
        chat_id: chat_id.clone(),
        task_id,
        history,
        finished: false,
    };
    if !set_state(ChatState::Running).await {
        return RunEnd {
            outcome: RunOutcome::Failed,
            history: rec.history,
        };
    }
    let sandbox = blocking(move || Sandbox::new(&folder, &home))
        .await
        .unwrap_or_else(|| Sandbox::new(std::path::Path::new(""), std::path::Path::new("")));
    let mut agent = Loop {
        rec,
        provider,
        clock,
        settings,
        system_prompt,
        tools: Arc::new(ToolContext {
            sandbox,
            global_excludes,
        }),
    };
    let outcome = agent.run().await.unwrap_or(RunOutcome::Failed);
    // A run that never stored its final event (a store failure) still
    // leaves the chat idle.
    if !agent.rec.finished {
        let _ = set_state(ChatState::Idle).await;
    }
    RunEnd {
        outcome,
        history: agent.rec.history,
    }
}

fn log_state_error(e: &StoreError) {
    tracing::error!(error = %e, "the chat's state could not be written");
}
