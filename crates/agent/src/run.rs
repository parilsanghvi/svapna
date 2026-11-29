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
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ChatEvent, MessageRole, ResumeCause, RetryingReason, StopReason, TaskRunState,
    ToolResultOutcome,
};
use svapna_provider::{
    CallRequest, Clock, Event, Provider, ProviderError, RetryReason, ToolOutcome, Usage,
};
use svapna_store::{
    ChatId, ChatState, ContextBudgets, ModelCall, QUEUE_ID_FIELD, QueueEntry, Store, StoreError,
    rfc3339_utc,
};

use crate::cancel::CancelToken;
use crate::context::{Slots, check_budgets, system_instruction};
use crate::copy;
use crate::history::ChatHistory;
use crate::records::{MODEL_COPY_FIELD, PROVIDER_FIELD, TEXT_FIELD, record_body};
use crate::tools::{self, Sandbox, ToolContext};

/// Text deltas of one part are coalesced into one record per window (M8,
/// H30).
pub const DELTA_WINDOW: Duration = Duration::from_millis(100);

pub use crate::tail::INTERRUPTED_BY_USER;

/// While a run is going, `meta.json` is written at most this often, on the
/// run's clock (P1.5 M3, W14).
pub const META_WRITE_INTERVAL: Duration = Duration::from_secs(1);

/// A test-only hook the tools call at each file entry and each 64 KB read
/// (P1.5 W15).
pub type ToolHook = Arc<dyn Fn() + Send + Sync>;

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

    /// As [`EventSink::finish`], with the chat state the final record leaves (P1.6 Q5, Q7).
    fn run_ended(&self, chat_id: &ChatId, state: ChatState) {
        let _ = state;
        self.finish(chat_id);
    }

    /// Takes the chat's pending queued messages at a boundary, in queue order (P1.6 Q5).
    fn take_queued(&self, chat_id: &ChatId) -> Vec<QueueEntry> {
        let _ = chat_id;
        Vec::new()
    }

    /// Puts taken messages back at the front of the pending queue, unrecorded (P1.6 C13).
    fn restore_queued(&self, chat_id: &ChatId, entries: Vec<QueueEntry>) {
        let _ = (chat_id, entries);
    }

    /// The taken messages are recorded, so the queue file may drop them (P1.6 Q3). Blocking.
    fn queue_delivered(&self, chat_id: &ChatId) {
        let _ = chat_id;
    }

    /// The chat's state was written after the record that goes with it (P1.6 I7).
    fn state_changed(&self, chat_id: &ChatId, state: ChatState, last_seq: u64) {
        let _ = (chat_id, state, last_seq);
    }

    /// The chat's write lock, held across each append and its publish, so
    /// events from every writer of the chat (the loop, `chat.cancel`) reach
    /// subscribers in `seq` order (P1.5 P2, W1).
    fn write_lock(&self, chat_id: &ChatId) -> Option<Arc<Mutex<()>>> {
        let _ = chat_id;
        None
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
    /// The run's Stop signal (P1.5 S1).
    pub cancel: Arc<CancelToken>,
    /// Set when the run resumes a task, with why (P1.5 R3, P1.6 I8).
    pub resume: Option<ResumeCause>,
    /// A test-only hook for the tools (P1.5 W15); `None` in a shipped run.
    pub tool_hook: Option<ToolHook>,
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
    /// The user stopped the answer mid-call (P1.5 S2, S3).
    Cancelled,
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
    /// The run's clock, for the meta.json limit (W14).
    clock: Arc<dyn Clock>,
    /// The run's Stop signal, checked under the write lock before a
    /// terminal record (B2).
    cancel: Arc<CancelToken>,
    /// When meta.json was last written, on that clock.
    meta_written: Option<Duration>,
}

impl Recorder {
    /// Stores `event` (with its stored-only fields), then publishes it
    /// (N3).
    async fn put(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
    ) -> Result<u64, Fault> {
        self.put_inner(event, stored_only, None, false)
            .await
            .map(|seq| seq.unwrap_or(0))
    }

    /// As [`Recorder::put`]; for the run's final event, the chat is set
    /// `idle` and the sink told the run is over between storing and
    /// publishing (T2). With `guard`, the Stop signal is checked under the
    /// chat's write lock first: if `chat.cancel` was accepted (its
    /// `cancelRequested` stored under the same lock), nothing is stored and
    /// `None` comes back, so the run ends as the user's Stop (P1.5 B2, W1).
    async fn put_inner(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
        last: Option<ChatState>,
        guard: bool,
    ) -> Result<Option<u64>, Fault> {
        let body = record_body(&event, stored_only);
        let store = Arc::clone(&self.store);
        let sink = Arc::clone(&self.sink);
        let chat = self.chat_id.clone();
        // P1.5 M3, W14: meta.json at the run's start (after `taskState
        // running`), at its end, and at most once a second between.
        let now = self.clock.now();
        let flush = last.is_none()
            && self
                .meta_written
                .is_some_and(|at| now.saturating_sub(at) >= META_WRITE_INTERVAL);
        let state = match (&event, last) {
            (_, Some(state)) => Some(state),
            (
                ChatEvent::TaskState {
                    state: TaskRunState::Running,
                    ..
                },
                None,
            ) => Some(ChatState::Running),
            _ => None,
        };
        let terminal = last.is_some();
        let cancel = Arc::clone(&self.cancel);
        let (seq, mut body) = blocking(move || {
            let lock = sink.write_lock(&chat);
            let _guard = lock
                .as_ref()
                .map(|l| l.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            if guard && cancel.is_cancelled() {
                return (Ok(None), body);
            }
            let seq = match store.append_message_quiet(&chat, &body) {
                Ok(seq) => seq,
                Err(e) => return (Err(e), body),
            };
            let mut written = None;
            if let Some(state) = state {
                match store.set_chat_state(&chat, state) {
                    // P1.6 C7: `running` was announced with the run-start record.
                    Ok(()) => written = (state != ChatState::Running).then_some(state),
                    Err(e) => log_state_error(&e),
                }
            } else if flush && let Err(e) = store.flush_meta(&chat) {
                log_state_error(&e);
            }
            if let (true, Some(state)) = (terminal, state) {
                sink.run_ended(&chat, state);
            }
            sink.publish(&chat, seq, &event);
            if let Some(state) = written {
                sink.state_changed(&chat, state, seq);
            }
            (Ok(Some(seq)), body)
        })
        .await
        .ok_or(Fault)?;
        let seq = seq.map_err(|e| {
            tracing::error!(chat = %self.chat_id, error = %e, "a chat record could not be stored; the run stops");
            Fault
        })?;
        let Some(seq) = seq else {
            return Ok(None);
        };
        if state.is_some() || flush {
            self.meta_written = Some(now);
        }
        if terminal {
            self.finished = true;
        }
        body.insert("seq".to_owned(), Value::from(seq));
        self.history.apply(&body);
        Ok(Some(seq))
    }

    /// Stores one queued message as its own user message record with its `queueId`, then publishes it (P1.6 Q3, Q5).
    async fn queued_message(&mut self, entry: QueueEntry) -> Result<(), Fault> {
        let store = Arc::clone(&self.store);
        let sink = Arc::clone(&self.sink);
        let chat = self.chat_id.clone();
        let message_id = new_message_id();
        let stored = blocking(move || -> Result<(u64, Map<String, Value>), StoreError> {
            let lock = sink.write_lock(&chat);
            let _guard = lock
                .as_ref()
                .map(|l| l.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            let seq = store.record_queued_user_message(
                &chat,
                &message_id,
                Some(&entry.queue_id),
                &entry.spans,
            )?;
            let event = ChatEvent::UserMessage {
                message_id,
                spans: entry.spans,
            };
            let mut stored_only = Map::new();
            stored_only.insert(QUEUE_ID_FIELD.to_owned(), Value::String(entry.queue_id));
            let mut body = record_body(&event, stored_only);
            body.insert("seq".to_owned(), Value::from(seq));
            sink.publish(&chat, seq, &event);
            Ok((seq, body))
        })
        .await
        .ok_or(Fault)?;
        let (_, body) = stored.map_err(|e| {
            tracing::error!(chat = %self.chat_id, error = %e, "a queued message could not be stored; the run stops");
            Fault
        })?;
        self.history.apply(&body);
        Ok(())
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

    /// Stores a `taskState`. A terminal one other than the user's Stop is
    /// guarded (B2): false when a Stop was accepted first and nothing was
    /// stored.
    async fn task_state(
        &mut self,
        state: TaskRunState,
        reason: Option<StopReason>,
    ) -> Result<bool, Fault> {
        // P1.5 M1: `waiting` leaves the chat idle, `stopped` stopped.
        let last = match state {
            TaskRunState::Running => None,
            TaskRunState::Waiting => Some(ChatState::Idle),
            TaskRunState::Stopped => Some(ChatState::Stopped),
        };
        let guard = last.is_some() && reason != Some(StopReason::UserStopped);
        self.put_inner(
            ChatEvent::TaskState {
                task_id: self.task_id.clone(),
                state,
                reason,
            },
            Map::new(),
            last,
            guard,
        )
        .await
        .map(|seq| seq.is_some())
    }

    /// The user's Stop as the run's end (S4): `error userStopped`, then
    /// `taskState stopped userStopped`, never guarded.
    async fn user_stopped(&mut self) -> Result<RunOutcome, Fault> {
        let reason = StopReason::UserStopped;
        self.put(
            ChatEvent::Error {
                kind: reason,
                message: copy::USER_STOPPED.to_owned(),
            },
            Map::new(),
        )
        .await?;
        self.task_state(TaskRunState::Stopped, Some(reason)).await?;
        Ok(RunOutcome::Stopped(reason))
    }

    /// `error` then `taskState stopped` (G3, H6). A stop for another reason
    /// that meets an accepted Stop ends as the user's Stop instead (B2).
    async fn stop(&mut self, reason: StopReason, message: String) -> Result<RunOutcome, Fault> {
        if reason == StopReason::UserStopped {
            return self.user_stopped().await;
        }
        let stored = self
            .put_inner(
                ChatEvent::Error {
                    kind: reason,
                    message,
                },
                Map::new(),
                None,
                true,
            )
            .await?;
        if stored.is_none() || !self.task_state(TaskRunState::Stopped, Some(reason)).await? {
            return self.user_stopped().await;
        }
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
    cancel: Arc<CancelToken>,
    resume: Option<ResumeCause>,
    tool_hook: Option<ToolHook>,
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

    /// Stores `messageStarted` for a new model message (M5, M7).
    async fn start_message(&mut self) -> Result<String, Fault> {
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
        Ok(id)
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
            // With no pending delta the window never closes: wait forever.
            let wait = pending
                .as_ref()
                .map(|p| p.deadline.saturating_sub(self.clock.now()));
            let sleep = async {
                match wait {
                    Some(wait) => self.clock.sleep(wait).await,
                    None => std::future::pending().await,
                }
            };
            let next = tokio::select! {
                event = events.next() => Some(event),
                () = sleep => None,
                () = self.cancel.cancelled() => break Ending::Cancelled,
                // B1: the message starts when its request is sent, so a
                // Stop or a kill before the first byte still finds it.
                () = handle.sent(), if message_id.is_none() => {
                    message_id = Some(self.start_message().await?);
                    continue;
                }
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
                message_id = Some(self.start_message().await?);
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
            Ending::Cancelled => INTERRUPTED_BY_USER.to_owned(),
        };
        if usage.attempts > 0 {
            let row = ModelCall {
                provider: self.settings.meter_provider,
                model: self.settings.model.clone(),
                calls: 1,
                attempts: u64::from(usage.attempts),
                input_tokens: usage.input_tokens,
                cached_input_tokens: usage.cached_input_tokens,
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
                    "cachedInputTokens": usage.cached_input_tokens,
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

    /// Ends the run as the user's Stop (P1.5 S3, S4): `notRun` for each
    /// unanswered call, then `error userStopped` and `taskState stopped`.
    async fn user_stop(&mut self, unanswered: &[TurnCall]) -> Result<RunOutcome, Fault> {
        for call in unanswered {
            self.rec
                .not_run(call, copy::NOT_RUN_USER_STOPPED.to_owned())
                .await?;
        }
        self.rec
            .stop(StopReason::UserStopped, copy::USER_STOPPED.to_owned())
            .await
    }

    /// Runs one valid call and stores its result (L2, R5, H32).
    async fn run_call(&mut self, call: &TurnCall) -> Result<bool, Fault> {
        let started_at = self.rec.now_rfc3339();
        let started = self.clock.now();
        let tools = Arc::clone(&self.tools);
        let (name, args) = (call.name.clone(), call.args.clone());
        let cancel = Arc::clone(&self.cancel);
        let hook = self.tool_hook.clone();
        let run = blocking(move || {
            let stop = || {
                if let Some(hook) = &hook {
                    hook();
                }
                cancel.is_cancelled()
            };
            tools::run_with_stop(&tools, &name, &args, &stop)
        })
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

    /// The request for the next model call, from the history so far.
    fn request(
        &self,
        system: &str,
        declarations: &[svapna_provider::ToolDeclaration],
    ) -> CallRequest {
        CallRequest {
            model: self.settings.model.clone(),
            system: system.to_owned(),
            messages: self.rec.history.messages().to_vec(),
            tools: declarations.to_vec(),
        }
    }

    /// A boundary (P1.6 Q5): every pending queued message, taken in order; `None` when there is none.
    fn take_queued(&self) -> Option<Vec<QueueEntry>> {
        if self.cancel.is_cancelled() {
            return None;
        }
        let entries = self.rec.sink.take_queued(&self.rec.chat_id);
        (!entries.is_empty()).then_some(entries)
    }

    /// The conversation as it would be with `entries` recorded after it (P1.6 C13).
    fn messages_with(&self, entries: &[QueueEntry]) -> Vec<svapna_provider::Message> {
        let mut preview = self.rec.history.clone();
        for entry in entries {
            let event = ChatEvent::UserMessage {
                message_id: String::new(),
                spans: entry.spans.clone(),
            };
            preview.apply(&record_body(&event, Map::new()));
        }
        preview.messages().to_vec()
    }

    /// Records the taken queued messages, in order, then lets the queue file drop them (P1.6 Q3, Q5).
    async fn deliver_queued(&mut self, entries: Vec<QueueEntry>) -> Result<(), Fault> {
        for entry in entries {
            self.rec.queued_message(entry).await?;
        }
        let sink = Arc::clone(&self.rec.sink);
        let chat = self.rec.chat_id.clone();
        let _ = blocking(move || sink.queue_delivered(&chat)).await;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the loop's turn order (G3) reads best as one sequence"
    )]
    async fn run(&mut self) -> Result<RunOutcome, Fault> {
        if let Some(cause) = self.resume {
            // P1.5 R3, W21, P1.6 I8, C11: the resume's run-start record, mirrored in tasks.jsonl, with its cause.
            let cause = (cause == ResumeCause::ProviderError).then_some(cause);
            let seq = self
                .rec
                .put(
                    ChatEvent::Resumed {
                        task_id: self.rec.task_id.clone(),
                        cause,
                    },
                    Map::new(),
                )
                .await?;
            // P1.6 C7: the chat is running from its run-start record.
            self.rec
                .sink
                .state_changed(&self.rec.chat_id, ChatState::Running, seq);
            let mut record = crate::resumed_record(&self.rec.task_id, &self.rec.now_rfc3339());
            if let Some(cause) = cause {
                record.insert(
                    "cause".to_owned(),
                    serde_json::to_value(cause).unwrap_or(Value::Null),
                );
            }
            let store = Arc::clone(&self.rec.store);
            let chat = self.rec.chat_id.clone();
            if let Some(Err(e)) = blocking(move || store.append_task(&chat, &record)).await {
                tracing::warn!(chat = %self.rec.chat_id, error = %e, "the resumed task record could not be stored");
            }
        }
        self.rec.task_state(TaskRunState::Running, None).await?;
        if let Some(cause) = self.resume {
            // W4: the note, so the request never ends on a model turn.
            let text = match cause {
                ResumeCause::Restart => crate::history::RESUME_NOTE,
                ResumeCause::ProviderError => crate::history::PROVIDER_ERROR_NOTE,
            };
            self.rec
                .put(
                    ChatEvent::HarnessNote {
                        task_id: self.rec.task_id.clone(),
                        text: text.to_owned(),
                    },
                    Map::new(),
                )
                .await?;
        }
        let declarations = tools::declarations();
        let slots = Slots::default();
        let system = system_instruction(&self.system_prompt, &slots);
        let context_tokens = self
            .provider
            .capabilities(&self.settings.model)
            .context_tokens;
        let mut reasks: u32 = 0;
        let mut repeat = RepeatGuard::default();
        // P1.6 Q5: the run's start and every finished tool turn are boundaries; a re-ask is not.
        let mut at_boundary = true;
        let prompt = self.system_prompt.clone();
        let budgets = self.settings.budgets;
        loop {
            if self.cancel.is_cancelled() {
                return self.user_stop(&[]).await;
            }
            let mut request = self.request(&system, &declarations);
            // C5, H9, H10: over budget stops before any call.
            let over = |request: &CallRequest| {
                check_budgets(&prompt, &slots, request, &budgets, context_tokens).is_err()
            };
            if over(&request) {
                return self
                    .rec
                    .stop(StopReason::ContextLimit, copy::CONTEXT_LIMIT.to_owned())
                    .await;
            }
            // P1.6 C13: queued messages go in only right before a call that is made.
            if at_boundary && let Some(entries) = self.take_queued() {
                request.messages = self.messages_with(&entries);
                if over(&request) {
                    self.rec.sink.restore_queued(&self.rec.chat_id, entries);
                    return self
                        .rec
                        .stop(StopReason::ContextLimit, copy::CONTEXT_LIMIT.to_owned())
                        .await;
                }
                self.deliver_queued(entries).await?;
                request = self.request(&system, &declarations);
            }
            at_boundary = false;
            let started_at = self.rec.now_rfc3339();
            let turn = self.model_call(request).await?;
            self.account(&turn, started_at).await;
            if let Some(id) = &turn.message_id {
                let finish_reason = match &turn.ending {
                    Ending::Finished(reason) => reason.clone(),
                    Ending::Error(_) => "error".to_owned(),
                    Ending::Cancelled => INTERRUPTED_BY_USER.to_owned(),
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
                // P1.5 S3, S4: what was produced stays; every unanswered call
                // gets `notRun`.
                Ending::Cancelled => return self.user_stop(&turn.calls).await,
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
                    if !self.rec.task_state(TaskRunState::Waiting, None).await? {
                        // B2: a Stop was accepted as the turn ended.
                        return self.rec.user_stopped().await;
                    }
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
                if self.cancel.is_cancelled() {
                    return self.user_stop(&turn.calls[i..]).await;
                }
                let ok = self.run_call(call).await?;
                if self.cancel.is_cancelled() {
                    return self.user_stop(&turn.calls[i + 1..]).await;
                }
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
            at_boundary = true;
        }
    }
}

/// Runs one task's loop to its end (L1). The caller has set the chat's
/// state to `running` (P1.5 M2); the run's terminal `taskState` sets it to
/// `idle` or `stopped` (M1).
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
        cancel,
        resume,
        tool_hook,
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
        clock: Arc::clone(&clock),
        meta_written: None,
        cancel: Arc::clone(&cancel),
    };
    let sandbox = blocking(move || Sandbox::new(&folder, &home))
        .await
        .unwrap_or_else(|| Sandbox::new(std::path::Path::new(""), std::path::Path::new("")));
    let mut agent = Loop {
        rec,
        provider,
        clock,
        settings,
        system_prompt,
        cancel,
        resume,
        tool_hook,
        tools: Arc::new(ToolContext {
            sandbox,
            global_excludes,
        }),
    };
    let outcome = agent.run().await.unwrap_or(RunOutcome::Failed);
    // A run that never stored its final event (a store failure) is cut
    // off: the repair before the next `chat.send`, or at the next start,
    // completes its records (P1.5 R2, H38). meta.json says `stopped` until
    // then, so nothing shows it as running.
    if !agent.rec.finished && set_state(ChatState::Stopped).await {
        let last = store.last_seq(&chat_id).unwrap_or(0);
        agent
            .rec
            .sink
            .state_changed(&chat_id, ChatState::Stopped, last);
    }
    RunEnd {
        outcome,
        history: agent.rec.history,
    }
}

fn log_state_error(e: &StoreError) {
    tracing::error!(error = %e, "the chat's state could not be written");
}
