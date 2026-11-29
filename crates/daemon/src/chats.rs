//! Chats (P1.4 M1 to M5, T1, F4, H7, H31, H33; P1.5 M1 to M3, S1 to S5,
//! P1 to P6, R1 to R5, T1 to T3): `chat.send`, `chat.cancel`,
//! `chat.subscribe`, `chat.unsubscribe`, `chat.resume`, `chat.list` and
//! `chat.get`; the subscriptions that carry chat events to clients; the
//! agent loops; the start-up repair and the resumes. `chat.create` lives
//! with project resolution in [`crate::conn`].
//!
//! - **Runs (L1, S1, R5, T1).** One loop per chat. A chat is claimed when a
//!   run is accepted and released when its final event is stored, before
//!   that event is sent. Each claim has its own number and Stop signal.
//!   `runningTasks` counts running loops and queued resumes.
//! - **Subscriptions (P1 to P5).** A subscription has a high-water mark: an
//!   event is sent live only if its seq is above the last seq the
//!   subscription was told about, and everything up to that mark is
//!   replayed from the file. Events published while a replay runs wait in
//!   the subscription's own bounded buffer. So every seq above `afterSeq`
//!   arrives exactly once, in order (P2, N2), and no lock is held across
//!   any file access.
//! - **Repair (R2).** At start, every chat's records are streamed once and
//!   a cut-off run is repaired, before the pipe accepts any connection
//!   (W7); `chat.send` repairs a run cut off while the daemon ran (a
//!   store failure, H38) before storing the user message.
//! - **Reads (efficiency).** `chat.send` and resumes stream the chat's
//!   records once, to rebuild the history; a replay streams the file with
//!   backpressure and never holds the chat in memory (P5, N5).

use std::collections::{HashMap, VecDeque};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value};
use svapna_agent::{
    CancelToken, ChatHistory, EventSink, RepairSettings, RunSettings, Tail, TaskRun,
    continued_record, new_message_id, new_task_id, records, repair_history, repair_tail, run_task,
    state_of, system_prompt, task_record,
};
use svapna_protocol::{
    ChatCancelResult, ChatEvent, ChatEventParams, ChatGetResult, ChatInfo, ChatListResult,
    ChatResumeResult, ChatSendResult, ChatSubscribeResult, ChatUnsubscribeResult,
    InvalidParamsReason, JsonRpcVersion, Notification, StopReason, StoredChatEvent,
    SubscriptionEndedParams, SubscriptionEndedReason, TaskRunState, method,
};
use svapna_store::{
    ChatId, ChatMeta, ChatState, Provider as MeterProvider, Store, StoreError, rfc3339_utc,
    user_message_from_wire,
};
use tokio::sync::{Notify, mpsc};

use crate::conn::Shared;
use crate::outbox::{MAX_BYTES, MAX_EVENTS, Outbox, PushError};

/// The copy and reason of a Stop (S4), also used for Quit (T3).
const USER_STOPPED: &str = svapna_agent::copy::USER_STOPPED;

/// How a subscription delivers.
#[derive(Debug)]
enum Mode {
    /// Live events with a seq above `upto` go straight to the outbox.
    Live { upto: u64 },
    /// A replay runs: events up to `upto` come from the file; later ones
    /// wait here, in seq order. `upto` is unknown until the last seq is
    /// read.
    Replay {
        upto: Option<u64>,
        buffer: VecDeque<(u64, String)>,
        bytes: usize,
    },
}

#[derive(Debug)]
struct Sub {
    id: u64,
    conn: u64,
    outbox: Arc<Outbox>,
    mode: Mode,
}

#[derive(Debug)]
struct RunRt {
    claim: u64,
    cancel: Arc<CancelToken>,
    /// The run's task, once known (for `cancelRequested`, W1).
    task_id: Option<String>,
}

#[derive(Debug, Default)]
struct ChatRt {
    run: Option<RunRt>,
    /// A queued resume, with its task (R3, R5).
    queued: Option<String>,
    subs: Vec<Sub>,
    /// Held across each append to the chat's records and its publish, so
    /// every writer's events reach subscribers in `seq` order (P2, W1).
    write: Arc<Mutex<()>>,
}

#[derive(Debug, Default)]
struct HubState {
    chats: HashMap<ChatId, ChatRt>,
    next_id: u64,
    /// Set by an accepted `replace`, and by Quit (T2, T3).
    shutting_down: bool,
}

impl HubState {
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn running_tasks(&self) -> usize {
        self.chats
            .values()
            .filter(|c| c.run.is_some() || c.queued.is_some())
            .count()
    }
}

/// The chats' runs and subscriptions.
#[derive(Debug, Default)]
pub struct ChatHub {
    state: Mutex<HubState>,
    runs_done: Notify,
}

/// The notification line ending a subscription (P5).
fn ended_line(chat: &ChatId) -> String {
    let params = SubscriptionEndedParams {
        chat_id: chat.as_str().to_owned(),
        reason: SubscriptionEndedReason::SlowClient,
    };
    notification_line(
        method::CHAT_SUBSCRIPTION_ENDED,
        serde_json::to_value(params).ok(),
    )
}

fn notification_line(name: &str, params: Option<Value>) -> String {
    let notification = Notification {
        jsonrpc: JsonRpcVersion::V2,
        method: name.to_owned(),
        params,
    };
    serde_json::to_string(&notification).unwrap_or_default()
}

/// The `chat.event` line for one stored event.
fn event_line(chat: &ChatId, seq: u64, event: &ChatEvent) -> String {
    let params = ChatEventParams {
        chat_id: chat.as_str().to_owned(),
        seq,
        event: event.clone(),
    };
    notification_line(method::CHAT_EVENT, serde_json::to_value(params).ok())
}

/// Ends a subscription for a slow client (P5): the notice goes past the
/// queue's bound.
fn end_slow(chat: &ChatId, sub: &Sub) {
    let _ = sub
        .outbox
        .push_control(method::CHAT_SUBSCRIPTION_ENDED, ended_line(chat));
}

/// Delivers one published event to one subscription; false drops it.
fn deliver(chat: &ChatId, sub: &mut Sub, seq: u64, line: &str) -> bool {
    match &mut sub.mode {
        Mode::Live { upto } => {
            if seq <= *upto {
                return true;
            }
            match sub
                .outbox
                .push_event(sub.id, method::CHAT_EVENT, line.to_owned())
            {
                Ok(()) => true,
                Err(PushError::Full) => {
                    end_slow(chat, sub);
                    false
                }
                Err(PushError::Closed) => false,
            }
        }
        Mode::Replay {
            upto,
            buffer,
            bytes,
        } => {
            if upto.is_some_and(|u| seq <= u) {
                return true;
            }
            if sub.outbox.is_closed() {
                return false;
            }
            if buffer.len() >= MAX_EVENTS || *bytes + line.len() > MAX_BYTES {
                end_slow(chat, sub);
                return false;
            }
            *bytes += line.len();
            buffer.push_back((seq, line.to_owned()));
            true
        }
    }
}

/// How `chat.cancel` found the chat.
enum Cancelled {
    /// A loop runs: its Stop signal and its task, once known (the
    /// `cancelRequested` record is stored before the signal is set, W1).
    Running {
        claim: u64,
        cancel: Arc<CancelToken>,
    },
    /// A queued resume was cancelled; the claim holds the chat while the
    /// Stop's records are stored.
    Queued { claim: u64, task_id: String },
    /// Nothing to stop.
    NotRunning,
}

impl ChatHub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many tasks are running or queued to resume (T1, R5).
    #[must_use]
    pub fn running_tasks(&self) -> u32 {
        u32::try_from(self.lock().running_tasks()).unwrap_or(u32::MAX)
    }

    /// `replace` (T2): accepted only with nothing running or queued, and
    /// then, under the same lock as every run start, nothing more starts.
    pub fn try_begin_replace(&self) -> bool {
        let mut state = self.lock();
        if state.running_tasks() == 0 {
            state.shutting_down = true;
            true
        } else {
            false
        }
    }

    /// Claims a chat for a `chat.send` run (M2, R5, T2). A queued resume is
    /// cancelled: the message continues the task.
    fn claim_send(&self, chat: &ChatId) -> Result<(u64, Arc<CancelToken>), InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.run.is_some() {
            return Err(InvalidParamsReason::ChatBusy);
        }
        rt.queued = None;
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            claim,
            cancel: Arc::clone(&cancel),
            task_id: None,
        });
        Ok((claim, cancel))
    }

    /// Records the task of a claimed run (W1).
    fn set_run_task(&self, chat: &ChatId, claim: u64, task_id: &str) {
        let mut state = self.lock();
        if let Some(run) = state
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.run.as_mut())
            .filter(|r| r.claim == claim)
        {
            run.task_id = Some(task_id.to_owned());
        }
    }

    /// For a run that still holds its claim: its task, once known (W1).
    /// `None` once the run's final record is stored (it releases the claim
    /// under the chat's write lock).
    #[expect(
        clippy::option_option,
        reason = "outer: the claim still runs; inner: its task is known yet"
    )]
    fn run_task(&self, chat: &ChatId, claim: u64) -> Option<Option<String>> {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.run.as_ref())
            .filter(|r| r.claim == claim)
            .map(|r| r.task_id.clone())
    }

    /// The chat's write lock (P2, W1).
    fn write_lock(&self, chat: &ChatId) -> Arc<Mutex<()>> {
        Arc::clone(&self.lock().chats.entry(chat.clone()).or_default().write)
    }

    /// Claims a chat for a resume (R3). `from_queue` needs a queued resume
    /// (start-up); otherwise none may be queued (`chat.resume`).
    fn claim_resume(
        &self,
        chat: &ChatId,
        from_queue: bool,
    ) -> Result<(u64, Arc<CancelToken>), InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.run.is_some() || rt.queued.is_some() != from_queue {
            return Err(InvalidParamsReason::NotResumable);
        }
        let task_id = rt.queued.take();
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            claim,
            cancel: Arc::clone(&cancel),
            task_id,
        });
        Ok((claim, cancel))
    }

    /// Queues a resume (R3).
    fn queue_resume(&self, chat: &ChatId, task_id: String) {
        self.lock().chats.entry(chat.clone()).or_default().queued = Some(task_id);
    }

    /// Releases a claim. A claim already released and replaced by a newer
    /// run's is left alone.
    fn release(&self, chat: &ChatId, claim: u64) {
        let mut state = self.lock();
        if let Some(rt) = state.chats.get_mut(chat)
            && rt.run.as_ref().is_some_and(|r| r.claim == claim)
        {
            rt.run = None;
        }
        drop(state);
        self.runs_done.notify_waiters();
    }

    /// `chat.cancel` (S1).
    fn cancel(&self, chat: &ChatId) -> Cancelled {
        let mut state = self.lock();
        let claim = state.next();
        let Some(rt) = state.chats.get_mut(chat) else {
            return Cancelled::NotRunning;
        };
        if let Some(run) = &rt.run {
            return Cancelled::Running {
                claim: run.claim,
                cancel: Arc::clone(&run.cancel),
            };
        }
        if let Some(task_id) = rt.queued.take() {
            rt.run = Some(RunRt {
                claim,
                cancel: Arc::new(CancelToken::new()),
                task_id: Some(task_id.clone()),
            });
            return Cancelled::Queued { claim, task_id };
        }
        Cancelled::NotRunning
    }

    /// Quit (T3): nothing more starts; every running loop is stopped; every
    /// queued resume is cancelled and returned (with a claim holding its
    /// chat) for its Stop records.
    #[expect(clippy::type_complexity, reason = "two plain lists, used once by Quit")]
    fn stop_everything(
        &self,
    ) -> (
        Vec<(ChatId, u64, Arc<CancelToken>)>,
        Vec<(ChatId, u64, String)>,
    ) {
        let mut state = self.lock();
        state.shutting_down = true;
        let mut running = Vec::new();
        let mut queued = Vec::new();
        for (chat, rt) in &mut state.chats {
            if let Some(run) = &rt.run {
                running.push((chat.clone(), run.claim, Arc::clone(&run.cancel)));
            } else if let Some(task_id) = rt.queued.take() {
                queued.push((chat.clone(), task_id));
            }
        }
        let mut out = Vec::new();
        for (chat, task_id) in queued {
            let claim = state.next();
            if let Some(rt) = state.chats.get_mut(&chat) {
                rt.run = Some(RunRt {
                    claim,
                    cancel: Arc::new(CancelToken::new()),
                    task_id: Some(task_id.clone()),
                });
            }
            out.push((chat, claim, task_id));
        }
        (running, out)
    }

    /// Waits until no loop runs, for at most `limit`.
    async fn wait_runs_done(&self, limit: Duration) {
        let _ = tokio::time::timeout(limit, async {
            loop {
                let notified = self.runs_done.notified();
                let mut notified = std::pin::pin!(notified);
                notified.as_mut().enable();
                if self.lock().chats.values().all(|c| c.run.is_none()) {
                    return;
                }
                notified.await;
            }
        })
        .await;
    }

    /// Starts a subscription for a connection, replacing its old one for
    /// the chat (P4). Returns its id; it waits in replay mode until
    /// [`ChatHub::set_upto`].
    fn subscribe(&self, chat: &ChatId, conn: u64, outbox: &Arc<Outbox>) -> u64 {
        let mut state = self.lock();
        let id = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        rt.subs.retain(|s| {
            let keep = s.conn != conn;
            if !keep {
                s.outbox.purge(s.id);
            }
            keep
        });
        rt.subs.push(Sub {
            id,
            conn,
            outbox: Arc::clone(outbox),
            mode: Mode::Replay {
                upto: None,
                buffer: VecDeque::new(),
                bytes: 0,
            },
        });
        id
    }

    /// Sets a replaying subscription's high-water mark: buffered events up
    /// to it are dropped (the replay sends them).
    fn set_upto(&self, chat: &ChatId, sub: u64, last: u64) {
        let mut state = self.lock();
        if let Some(s) = state
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.subs.iter_mut().find(|s| s.id == sub))
            && let Mode::Replay {
                upto,
                buffer,
                bytes,
            } = &mut s.mode
        {
            *upto = Some(last);
            while buffer.front().is_some_and(|(seq, _)| *seq <= last) {
                if let Some((_, line)) = buffer.pop_front() {
                    *bytes -= line.len();
                }
            }
        }
    }

    /// Ends a replay: the buffered live events follow it, then the
    /// subscription is live. False when the subscription is gone.
    fn finish_replay(&self, chat: &ChatId, sub: u64) -> bool {
        let mut state = self.lock();
        let Some(rt) = state.chats.get_mut(chat) else {
            return false;
        };
        let Some(pos) = rt.subs.iter().position(|s| s.id == sub) else {
            return false;
        };
        let s = &mut rt.subs[pos];
        let Mode::Replay { upto, buffer, .. } = &mut s.mode else {
            return true;
        };
        let last = upto.unwrap_or(0);
        let buffered = std::mem::take(buffer);
        s.mode = Mode::Live { upto: last };
        let mut keep = true;
        for (_, line) in buffered {
            match s.outbox.push_event(s.id, method::CHAT_EVENT, line) {
                Ok(()) => {}
                Err(PushError::Full) => {
                    end_slow(chat, s);
                    keep = false;
                    break;
                }
                Err(PushError::Closed) => {
                    keep = false;
                    break;
                }
            }
        }
        if !keep {
            rt.subs.remove(pos);
        }
        keep
    }

    /// Whether a subscription still exists.
    fn sub_alive(&self, chat: &ChatId, sub: u64) -> bool {
        self.lock()
            .chats
            .get(chat)
            .is_some_and(|rt| rt.subs.iter().any(|s| s.id == sub))
    }

    /// Drops one subscription by id; with `slow`, the client is told (P5).
    fn end_sub(&self, chat: &ChatId, sub: u64, slow: bool) {
        let mut state = self.lock();
        if let Some(rt) = state.chats.get_mut(chat)
            && let Some(pos) = rt.subs.iter().position(|s| s.id == sub)
        {
            let s = rt.subs.remove(pos);
            if slow {
                end_slow(chat, &s);
            }
        }
    }

    /// `chat.unsubscribe` (P4).
    fn unsubscribe(&self, chat: &ChatId, conn: u64) {
        let mut state = self.lock();
        if let Some(rt) = state.chats.get_mut(chat) {
            rt.subs.retain(|s| {
                let keep = s.conn != conn;
                if !keep {
                    s.outbox.purge(s.id);
                }
                keep
            });
        }
    }

    /// The sender of `chat.send` gets the chat's events from then on, unless
    /// it is already subscribed (P4, P1.4 M4).
    fn ensure_live(&self, chat: &ChatId, conn: u64, outbox: &Arc<Outbox>) {
        let mut state = self.lock();
        let id = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if !rt.subs.iter().any(|s| s.conn == conn) {
            rt.subs.push(Sub {
                id,
                conn,
                outbox: Arc::clone(outbox),
                mode: Mode::Live { upto: 0 },
            });
        }
    }

    /// A closed connection's subscriptions end with it (P4).
    pub fn drop_connection(&self, conn: u64) {
        let mut state = self.lock();
        for rt in state.chats.values_mut() {
            rt.subs.retain(|s| s.conn != conn);
        }
    }

    /// Sends one stored event to the chat's subscriptions (P1, P2).
    pub fn publish_event(&self, chat_id: &ChatId, seq: u64, event: &ChatEvent) {
        let line = event_line(chat_id, seq, event);
        let mut state = self.lock();
        if let Some(rt) = state.chats.get_mut(chat_id) {
            rt.subs.retain_mut(|sub| deliver(chat_id, sub, seq, &line));
        }
    }
}

/// One run's sink: events go to the chat's subscribers, and the chat is
/// released as soon as the run's final event is stored, before that event
/// is sent, so a client can send again at once.
struct RunSink {
    hub: Arc<ChatHub>,
    claim: u64,
}

impl EventSink for RunSink {
    fn publish(&self, chat_id: &ChatId, seq: u64, event: &ChatEvent) {
        self.hub.publish_event(chat_id, seq, event);
    }

    fn finish(&self, chat_id: &ChatId) {
        self.hub.release(chat_id, self.claim);
    }

    fn write_lock(&self, chat_id: &ChatId) -> Option<Arc<Mutex<()>>> {
        Some(self.hub.write_lock(chat_id))
    }
}

/// Appends events to a chat's records and sends each, under the chat's
/// write lock (P2, W1). Blocking.
fn append_and_publish(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    events: Vec<ChatEvent>,
) -> Result<(), StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    for event in events {
        let seq = store.append_message_quiet(chat, &records::record_body(&event, Map::new()))?;
        hub.publish_event(chat, seq, &event);
    }
    Ok(())
}

/// Releases a chat's claim when dropped (a run that ends without its final
/// event, a panic included).
struct Release {
    hub: Arc<ChatHub>,
    chat: ChatId,
    claim: u64,
}

impl Drop for Release {
    fn drop(&mut self) {
        self.hub.release(&self.chat, self.claim);
    }
}

/// Why a chat method failed, for the connection to answer.
#[derive(Debug)]
pub enum ChatError {
    /// -32602 with no reason: malformed params, or a `chatId` that is not a
    /// lowercase UUID (H33, H40).
    InvalidParams,
    /// -32602 with a reason.
    Reason(InvalidParamsReason),
    /// -32602 `seqAhead` with the chat's last seq (P3).
    SeqAhead(u64),
    /// A store failure: -32010 or -32603.
    Store(StoreError),
    /// -32603.
    Internal,
}

impl From<StoreError> for ChatError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::ChatNotFound(_) => Self::Reason(InvalidParamsReason::UnknownChat),
            other => Self::Store(other),
        }
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ChatError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| ChatError::Internal)
}

/// The `chatId` of a request (H33, H40).
fn chat_id_param(params: Option<&Value>) -> Result<ChatId, ChatError> {
    let id = params
        .filter(|p| p.is_object())
        .and_then(|p| p.get("chatId"))
        .and_then(Value::as_str)
        .ok_or(ChatError::InvalidParams)?;
    ChatId::parse(id).map_err(|_| ChatError::InvalidParams)
}

fn wire_state(state: ChatState) -> svapna_protocol::ChatState {
    match state {
        ChatState::Idle => svapna_protocol::ChatState::Idle,
        ChatState::Running => svapna_protocol::ChatState::Running,
        ChatState::Stopped => svapna_protocol::ChatState::Stopped,
        ChatState::Interrupted => svapna_protocol::ChatState::Interrupted,
    }
}

/// A chat's meta on the wire (M3).
#[must_use]
pub fn chat_info(meta: &ChatMeta) -> ChatInfo {
    ChatInfo {
        chat_id: meta.chat_id.as_str().to_owned(),
        project_id: meta.project_id.as_str().to_owned(),
        folder: meta.folder.clone(),
        state: wire_state(meta.state),
        created_at: meta.created_at.clone(),
        last_seq: meta.last_seq,
    }
}

/// `chat.list` (M3). A chat whose files cannot be read is left out, with a
/// diagnostics warning.
pub async fn list(shared: &Shared) -> Result<Value, ChatError> {
    let store = Arc::clone(&shared.store);
    let chats = blocking(move || -> Result<Vec<ChatInfo>, StoreError> {
        let mut out = Vec::new();
        for id in store.list_chats()? {
            match store.chat_meta(&id) {
                Ok(meta) => out.push(chat_info(&meta)),
                Err(e) => {
                    tracing::warn!(chat = %id, error = %e, "a chat was left out of chat.list");
                }
            }
        }
        Ok(out)
    })
    .await?
    .map_err(ChatError::Store)?;
    serde_json::to_value(ChatListResult { chats }).map_err(|_| ChatError::Internal)
}

/// `chat.get` (M3): the meta plus every stored event, stored-only fields
/// removed (M6, G1, H13).
pub async fn get(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    let store = Arc::clone(&shared.store);
    let loaded = blocking(move || store.load_chat(&id)).await??;
    let events = loaded
        .messages
        .iter()
        .filter_map(|record| {
            Some(StoredChatEvent {
                seq: records::seq_of_record(record)?,
                event: records::event_of_record(record)?,
            })
        })
        .collect();
    serde_json::to_value(ChatGetResult {
        chat: chat_info(&loaded.meta),
        events,
    })
    .map_err(|_| ChatError::Internal)
}

/// What a run needs that `chat.send` and a resume each find.
struct RunPlan {
    claim: u64,
    cancel: Arc<CancelToken>,
    task_id: String,
    history: ChatHistory,
    folder: PathBuf,
    resumed: bool,
}

/// Builds the run and starts it in the background; the chat is released
/// when its final event is stored, or when it ends without one.
fn launch(shared: &Shared, chat: ChatId, plan: RunPlan) {
    let hub = Arc::clone(&shared.chats);
    let config = &shared.config;
    let Ok(prompt) = system_prompt() else {
        hub.release(&chat, plan.claim);
        return;
    };
    let run = TaskRun {
        store: Arc::clone(&shared.store),
        provider: Arc::new(shared.services.provider.clone()),
        sink: Arc::new(RunSink {
            hub: Arc::clone(&hub),
            claim: plan.claim,
        }),
        clock: Arc::clone(&shared.services.clock),
        chat_id: chat.clone(),
        task_id: plan.task_id,
        folder: plan.folder,
        home: shared.home.clone(),
        global_excludes: shared.services.global_excludes.clone(),
        system_prompt: prompt.text.to_owned(),
        settings: RunSettings {
            model: config.wake_model().to_owned(),
            layer1_retries: config.layer1_retries(),
            budgets: config.context_budgets(),
            meter_provider: MeterProvider::Gemini,
        },
        history: plan.history,
        cancel: plan.cancel,
        resumed: plan.resumed,
        tool_hook: shared.services.tool_hook.clone(),
    };
    let release = Release {
        hub,
        chat,
        claim: plan.claim,
    };
    tokio::spawn(async move {
        let end = run_task(run).await;
        tracing::info!(chat = %release.chat, outcome = ?end.outcome, "agent run ended");
        drop(release);
    });
}

/// An accepted `chat.send`: its answer, and the run to start once the
/// answer is sent (G3).
pub struct Accepted {
    /// The answer, `{ seq, taskId }`.
    pub result: Value,
    chat: ChatId,
    plan: RunPlan,
}

impl Accepted {
    /// Starts the loop in the background. The `userMessage` event was
    /// queued before the answer was written, so the answer goes first (G3).
    pub fn launch(self, shared: &Shared) {
        launch(shared, self.chat, self.plan);
    }
}

/// What `chat.send` stored before answering.
struct Stored {
    seq: u64,
    task_id: String,
    history: ChatHistory,
    folder: PathBuf,
}

fn repair_settings(shared: &Shared, prompt_version: u32) -> RepairSettings {
    RepairSettings {
        model: shared.config.wake_model().to_owned(),
        prompt_version,
        meter_provider: MeterProvider::Gemini,
    }
}

/// Streams a chat's records into a history (one read, never the whole
/// file at once).
fn read_history(store: &Store, chat: &ChatId) -> Result<ChatHistory, StoreError> {
    let mut history = ChatHistory::new();
    store.scan_messages(chat, |record| {
        history.apply(&record);
        ControlFlow::Continue(())
    })?;
    Ok(history)
}

/// `chat.send` (M2, R7, S23, T1, F4, H7, H33; P1.5 M2, R2, R5, T2):
/// validates, repairs a cut-off run, sets the chat running, stores the user
/// message, opens or continues a task, and subscribes the connection.
pub async fn send(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<Accepted, ChatError> {
    let id = chat_id_param(params)?;
    let prompt = system_prompt().map_err(|e| {
        tracing::error!(error = %e, "the system prompt could not be parsed");
        ChatError::Internal
    })?;
    // Unknown chat first, then the message (M2, H38).
    let store = Arc::clone(&shared.store);
    let check_id = id.clone();
    blocking(move || store.chat_meta(&check_id)).await??;
    let message = params
        .and_then(|p| p.get("message"))
        .cloned()
        .unwrap_or(Value::Null);
    let spans = user_message_from_wire(&message)
        .map_err(|_| ChatError::Reason(InvalidParamsReason::InvalidMessage))?;
    let hub = Arc::clone(&shared.chats);
    let (claim, cancel) = hub.claim_send(&id).map_err(ChatError::Reason)?;
    hub.ensure_live(&id, conn, outbox);
    let store = Arc::clone(&shared.store);
    let model = shared.config.wake_model().to_owned();
    let settings = repair_settings(shared, prompt.version);
    let chat = id.clone();
    let send_hub = Arc::clone(&hub);
    let stored =
        blocking(move || store_send(&store, &send_hub, &chat, claim, &spans, &model, &settings))
            .await;
    let stored = match stored {
        Ok(Ok(stored)) => stored,
        Ok(Err(e)) => {
            hub.release(&id, claim);
            return Err(e.into());
        }
        Err(e) => {
            hub.release(&id, claim);
            return Err(e);
        }
    };
    let Ok(result) = serde_json::to_value(ChatSendResult {
        seq: stored.seq,
        task_id: stored.task_id.clone(),
    }) else {
        hub.release(&id, claim);
        return Err(ChatError::Internal);
    };
    Ok(Accepted {
        result,
        chat: id,
        plan: RunPlan {
            claim,
            cancel,
            task_id: stored.task_id,
            history: stored.history,
            folder: stored.folder,
            resumed: false,
        },
    })
}

/// The blocking part of `chat.send`, under the chat's write lock: one
/// streamed read of the chat's records, the repair of a cut-off run (R2),
/// the user message, and the task record (T1) or its continuation (F4,
/// H7). The repair's events and the `userMessage` event are queued to the
/// subscribers here, before the answer is written (G3, P2). The chat is set
/// `running` by the run, after its `taskState running` (W14).
fn store_send(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    claim: u64,
    spans: &[svapna_protocol::UserMessageSpan],
    model: &str,
    settings: &RepairSettings,
) -> Result<Stored, StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let meta = store.chat_meta(chat)?;
    let mut history = read_history(store, chat)?;
    for (seq, event) in repair_history(store, chat, &mut history, settings)? {
        hub.publish_event(chat, seq, &event);
    }
    let continued = history
        .last_task()
        .filter(|mark| mark.state == TaskRunState::Stopped)
        .map(|mark| mark.task_id.clone());
    let task_id = continued.clone().unwrap_or_else(new_task_id);
    hub.set_run_task(chat, claim, &task_id);
    let message_id = new_message_id();
    let seq = store.record_user_message_with_id(chat, &message_id, spans)?;
    let user_event = ChatEvent::UserMessage {
        message_id,
        spans: spans.to_vec(),
    };
    let mut body = records::record_body(&user_event, Map::new());
    body.insert("seq".to_owned(), Value::from(seq));
    history.apply(&body);
    hub.publish_event(chat, seq, &user_event);
    let now = rfc3339_utc(store.clock().now());
    if continued.is_some() {
        store.append_task(chat, &continued_record(&task_id, seq, &now))?;
    } else {
        store.append_task(
            chat,
            &task_record(&task_id, &now, seq, settings.prompt_version, model),
        )?;
    }
    Ok(Stored {
        seq,
        task_id,
        history,
        folder: PathBuf::from(&meta.folder),
    })
}

/// The records of a Stop for a chat with no loop running (a cancelled
/// queued resume, S1, T3, W3): `error userStopped`, then a second
/// `taskState stopped userStopped`.
fn queued_stop_events(task_id: &str) -> Vec<ChatEvent> {
    vec![
        ChatEvent::Error {
            kind: StopReason::UserStopped,
            message: USER_STOPPED.to_owned(),
        },
        ChatEvent::TaskState {
            task_id: task_id.to_owned(),
            state: TaskRunState::Stopped,
            reason: Some(StopReason::UserStopped),
        },
    ]
}

/// Stops a cancelled queued resume: its records sent, the chat `stopped`
/// (W14), then its claim released.
async fn stop_queued(shared: &Shared, chat: &ChatId, claim: u64, task_id: String) {
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = chat.clone();
    let stored = blocking(move || {
        append_and_publish(&store, &hub, &target, queued_stop_events(&task_id))?;
        store.set_chat_state(&target, ChatState::Stopped)
    })
    .await;
    if let Ok(Err(e)) = stored {
        tracing::warn!(chat = %chat, error = %e, "a queued resume's Stop could not be stored");
    }
    shared.chats.release(chat, claim);
}

/// Stops a running loop (S1, W1): the durable `cancelRequested` record
/// first, then the Stop signal. False when the run had already stored its
/// final record (the chat is no longer running).
async fn stop_running(
    shared: &Shared,
    chat: &ChatId,
    claim: u64,
    cancel: &Arc<CancelToken>,
) -> bool {
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = chat.clone();
    let signal = Arc::clone(cancel);
    // Decided under the chat's write lock, where the run stores its final
    // record and releases its claim: a Stop is accepted only before that
    // record, and then the run ends as the user's Stop (B2).
    let accepted = blocking(move || -> Result<bool, StoreError> {
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(task_id) = hub.run_task(&target, claim) else {
            return Ok(false);
        };
        if signal.is_cancelled() {
            // A second cancel while the Stop finishes (W10).
            return Ok(true);
        }
        if let Some(task_id) = task_id {
            let event = ChatEvent::CancelRequested { task_id };
            let seq =
                store.append_message_quiet(&target, &records::record_body(&event, Map::new()))?;
            hub.publish_event(&target, seq, &event);
        }
        signal.cancel();
        Ok(true)
    })
    .await;
    match accepted {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(e)) => {
            tracing::warn!(chat = %chat, error = %e, "the cancel request could not be stored");
            // The Stop still holds; only its durable record is missing.
            cancel.cancel();
            true
        }
        Err(_) => {
            cancel.cancel();
            true
        }
    }
}

/// Fails with `unknownChat` for a chat that does not exist (W10).
async fn known(shared: &Shared, chat: &ChatId) -> Result<(), ChatError> {
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    blocking(move || store.chat_meta(&target)).await??;
    Ok(())
}

/// `chat.cancel` (S1, W1, W10): the Stop is made durable, then answered;
/// the loop stops by itself (S2).
pub async fn cancel(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    known(shared, &id).await?;
    match shared.chats.cancel(&id) {
        Cancelled::Running { claim, cancel } => {
            if !stop_running(shared, &id, claim, &cancel).await {
                return Err(ChatError::Reason(InvalidParamsReason::NotRunning));
            }
        }
        Cancelled::Queued { claim, task_id } => stop_queued(shared, &id, claim, task_id).await,
        Cancelled::NotRunning => return Err(ChatError::Reason(InvalidParamsReason::NotRunning)),
    }
    serde_json::to_value(ChatCancelResult {}).map_err(|_| ChatError::Internal)
}

/// Quit (T3, W1, W17): stops every running answer and every queued resume
/// as `chat.cancel` does, all at once, and waits for the loops to store and
/// send their final events, so the caller answers after them.
pub async fn stop_all_for_quit(shared: &Shared) {
    let (running, queued) = shared.chats.stop_everything();
    // P1.1 L3, W17: all of this takes at most QUIT_STOP_WAIT. A loop still
    // not done by then is left to the next start's repair: its
    // `cancelRequested` is stored, so W1 treats it as a user Stop.
    let work = async {
        // Each Stop's own records are one quick append; the loops then
        // finish in parallel, each in its own task.
        for (chat, claim, cancel) in &running {
            let _ = stop_running(shared, chat, *claim, cancel).await;
        }
        for (chat, claim, task) in queued {
            stop_queued(shared, &chat, claim, task).await;
        }
        shared.chats.wait_runs_done(QUIT_STOP_WAIT).await;
        // A loop is released just before its final event is sent, under
        // the chat's write lock: taking the lock once waits for that send.
        let hub = Arc::clone(&shared.chats);
        let chats: Vec<ChatId> = running.iter().map(|(chat, _, _)| chat.clone()).collect();
        let _ = blocking(move || {
            for chat in chats {
                let lock = hub.write_lock(&chat);
                drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
            }
        })
        .await;
    };
    let _ = tokio::time::timeout(QUIT_STOP_WAIT, work).await;
    // Whatever happened above, every loop has its Stop signal.
    for (_, _, cancel) in &running {
        cancel.cancel();
    }
}

/// The longest Quit waits for the loops to store their Stop records (P1.1
/// L3, W17).
pub const QUIT_STOP_WAIT: Duration = Duration::from_secs(2);

/// A replay to start once the `chat.subscribe` answer is sent (P1).
pub struct Replay {
    chat: ChatId,
    sub: u64,
    after: u64,
    upto: u64,
    outbox: Arc<Outbox>,
}

/// `chat.subscribe` (P1 to P4): registers the subscription, reads the last
/// seq, and answers it; the replay starts after the answer.
pub async fn subscribe(
    shared: &Shared,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<(Value, Replay), ChatError> {
    let id = chat_id_param(params)?;
    let after = params
        .and_then(|p| p.get("afterSeq"))
        .and_then(Value::as_u64)
        .ok_or(ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let hub = &shared.chats;
    let sub = hub.subscribe(&id, conn, outbox);
    let store = Arc::clone(&shared.store);
    let target = id.clone();
    let last = match blocking(move || store.last_seq(&target)).await {
        Ok(Ok(last)) => last,
        Ok(Err(e)) => {
            hub.end_sub(&id, sub, false);
            return Err(e.into());
        }
        Err(e) => {
            hub.end_sub(&id, sub, false);
            return Err(e);
        }
    };
    if after > last {
        hub.end_sub(&id, sub, false);
        return Err(ChatError::SeqAhead(last));
    }
    hub.set_upto(&id, sub, last);
    let result = serde_json::to_value(ChatSubscribeResult { last_seq: last })
        .map_err(|_| ChatError::Internal)?;
    Ok((
        result,
        Replay {
            chat: id,
            sub,
            after,
            upto: last,
            outbox: Arc::clone(outbox),
        },
    ))
}

impl Replay {
    /// Streams the stored events `after < seq <= upto` into the outbox as
    /// it drains, then turns the subscription live (P1, P5). Runs as its
    /// own task, so it never blocks a loop or a Stop.
    pub fn start(self, shared: &Shared) {
        let store = Arc::clone(&shared.store);
        let hub = Arc::clone(&shared.chats);
        tokio::spawn(async move {
            let Self {
                chat,
                sub,
                after,
                upto,
                outbox,
            } = self;
            if upto > after {
                let (tx, mut rx) = mpsc::channel::<String>(64);
                let scan_chat = chat.clone();
                let scan = tokio::task::spawn_blocking(move || {
                    store.scan_messages(&scan_chat, |record| {
                        let Some(seq) = records::seq_of_record(&record) else {
                            return ControlFlow::Continue(());
                        };
                        if seq <= after {
                            return ControlFlow::Continue(());
                        }
                        if seq > upto {
                            return ControlFlow::Break(());
                        }
                        let Some(event) = records::event_of_record(&record) else {
                            return ControlFlow::Continue(());
                        };
                        if tx
                            .blocking_send(event_line(&scan_chat, seq, &event))
                            .is_err()
                        {
                            return ControlFlow::Break(());
                        }
                        ControlFlow::Continue(())
                    })
                });
                while let Some(line) = rx.recv().await {
                    if !outbox.wait_room().await || !hub.sub_alive(&chat, sub) {
                        return;
                    }
                    if outbox.push_event(sub, method::CHAT_EVENT, line).is_err() {
                        hub.end_sub(&chat, sub, true);
                        return;
                    }
                }
                if let Ok(Err(e)) = scan.await {
                    tracing::warn!(chat = %chat, error = %e, "a replay could not read the chat");
                }
            }
            hub.finish_replay(&chat, sub);
        });
    }
}

/// `chat.unsubscribe` (P4).
pub async fn unsubscribe(
    shared: &Shared,
    conn: u64,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    known(shared, &id).await?;
    shared.chats.unsubscribe(&id, conn);
    serde_json::to_value(ChatUnsubscribeResult {}).map_err(|_| ChatError::Internal)
}

/// Starts a resume (R3, W4, W21): claims the chat, checks the records and
/// launches the loop, which stores `resumed`, `taskState running` and the
/// harness note, then calls the model.
async fn start_resume(
    shared: &Shared,
    chat: &ChatId,
    from_queue: bool,
) -> Result<String, ChatError> {
    let hub = Arc::clone(&shared.chats);
    let (claim, cancel) = hub
        .claim_resume(chat, from_queue)
        .map_err(ChatError::Reason)?;
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    let loaded = blocking(
        move || -> Result<Option<(ChatHistory, PathBuf)>, StoreError> {
            let meta = store.chat_meta(&target)?;
            let history = read_history(&store, &target)?;
            if !history.tail().is_resumable() {
                return Ok(None);
            }
            // The run writes meta.json as running after its `taskState running` (W14).
            Ok(Some((history, PathBuf::from(&meta.folder))))
        },
    )
    .await;
    let (history, folder) = match loaded {
        Ok(Ok(Some(found))) => found,
        Ok(Ok(None)) => {
            hub.release(chat, claim);
            return Err(ChatError::Reason(InvalidParamsReason::NotResumable));
        }
        Ok(Err(e)) => {
            hub.release(chat, claim);
            return Err(e.into());
        }
        Err(e) => {
            hub.release(chat, claim);
            return Err(e);
        }
    };
    let task_id = history.tail().task_id.clone().unwrap_or_else(new_task_id);
    launch(
        shared,
        chat.clone(),
        RunPlan {
            claim,
            cancel,
            task_id: task_id.clone(),
            history,
            folder,
            resumed: true,
        },
    );
    Ok(task_id)
}

/// `chat.resume` (R3, W9): for a task whose latest terminal record is
/// `stopped interruptedByRestart` (a second cut-off included) and that is
/// not running or queued.
pub async fn resume(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    known(shared, &id).await?;
    let task_id = start_resume(shared, &id, false).await?;
    serde_json::to_value(ChatResumeResult { task_id }).map_err(|_| ChatError::Internal)
}

/// Repairs one chat at start (R2, M3, W14): its records streamed once, the
/// repair stored, and `meta.json` written when the repair stored records or
/// it differs from the records. Returns the task to resume by itself, if
/// any.
fn repair_at_start(
    store: &Store,
    chat: &ChatId,
    settings: &RepairSettings,
    queue: bool,
) -> Result<Option<String>, StoreError> {
    let meta = store.chat_meta(chat)?;
    let mut tail = Tail::new();
    store.scan_messages(chat, |record| {
        tail.apply(&record);
        ControlFlow::Continue(())
    })?;
    let repaired = repair_tail(store, chat, &mut tail, settings)?;
    let state = state_of(&tail, queue);
    if meta.state != state || !repaired.is_empty() {
        store.set_chat_state(chat, state)?;
    }
    Ok(tail
        .is_auto_resumable()
        .then(|| tail.task_id.clone())
        .flatten())
}

/// At daemon start, before the pipe accepts connections (R2, R3, M3, W7):
/// repairs every chat and queues the automatic resumes, so the first
/// `daemon.hello`'s `runningTasks` already counts them. Blocking.
pub fn repair_all(store: &Store, hub: &ChatHub, config: &svapna_store::Config) -> Vec<ChatId> {
    let queue = config.resume_after_restart();
    let Ok(prompt) = system_prompt() else {
        return Vec::new();
    };
    let settings = RepairSettings {
        model: config.wake_model().to_owned(),
        prompt_version: prompt.version,
        meter_provider: MeterProvider::Gemini,
    };
    let ids = match store.list_chats() {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!(error = %e, "the chats could not be listed for repair");
            return Vec::new();
        }
    };
    let mut resumes = Vec::new();
    for chat in ids {
        match repair_at_start(store, &chat, &settings, queue) {
            Ok(Some(task)) if queue => {
                hub.queue_resume(&chat, task);
                resumes.push(chat);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(chat = %chat, error = %e, "a chat could not be repaired"),
        }
    }
    tracing::info!(resumes = resumes.len(), "start-up repair done");
    resumes
}

/// Starts the queued resumes once the pipe is listening, all at once (R3).
/// A test may hold them behind a gate (W6).
pub async fn start_resumes(shared: Arc<Shared>, resumes: Vec<ChatId>) {
    if let Some(gate) = &shared.services.resume_gate {
        gate.wait().await;
    }
    for chat in resumes {
        if let Err(e) = start_resume(&shared, &chat, true).await {
            tracing::info!(chat = %chat, error = ?e, "a queued resume did not start");
        }
    }
}
