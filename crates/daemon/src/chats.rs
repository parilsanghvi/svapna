//! Chats (P1.4 M1 to M5, T1, F4, H7, H31, H33): `chat.send`, `chat.list`
//! and `chat.get`, the subscriptions that carry chat events to clients, and
//! the agent loops. `chat.create` lives with project resolution in
//! [`crate::conn`].
//!
//! - **Subscriptions (M4).** The connection that sends `chat.send` receives
//!   that chat's events from then on. Each connection has an outbox the
//!   [`ChatHub`] sends into; a closed connection's outbox is dropped from
//!   the list the next time an event is sent, and the loop keeps running
//!   and storing (H31).
//! - **One loop per chat (L1).** A chat is claimed when `chat.send` is
//!   accepted and released when its loop ends; a second `chat.send` while
//!   claimed is `chatBusy`.
//! - **Reads (efficiency).** `chat.send` reads the chat's records once, to
//!   rebuild the history and find the last task's state; the loop keeps the
//!   history in memory while it runs and drops it when it ends.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use svapna_agent::{
    ChatHistory, EventSink, RunSettings, TaskRun, continued_record, new_message_id, new_task_id,
    records, run_task, system_prompt, task_record,
};
use svapna_protocol::{
    ChatEvent, ChatEventParams, ChatGetResult, ChatInfo, ChatListResult, ChatSendResult,
    InvalidParamsReason, JsonRpcVersion, Notification, StoredChatEvent, TaskRunState, method,
};
use svapna_store::{
    ChatId, ChatMeta, ChatState, Provider as MeterProvider, Store, StoreError, rfc3339_utc,
    user_message_from_wire,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::conn::Shared;

/// A connection's outbox for notifications.
pub type Outbox = UnboundedSender<Notification>;

#[derive(Default)]
struct HubState {
    /// Each chat's subscribers: connection id and outbox (M4).
    subscribers: HashMap<ChatId, Vec<(u64, Outbox)>>,
    /// Chats whose loop is running, each with its claim number (L1, M2).
    running: HashMap<ChatId, u64>,
    /// The next claim number.
    next_claim: u64,
}

/// The chats' subscriptions and running loops.
#[derive(Default)]
pub struct ChatHub {
    state: Mutex<HubState>,
}

impl ChatHub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Subscribes a connection to a chat's events (M4). Subscribing twice
    /// does nothing.
    pub fn subscribe(&self, chat: &ChatId, conn: u64, outbox: &Outbox) {
        let mut state = self.lock();
        let list = state.subscribers.entry(chat.clone()).or_default();
        if !list.iter().any(|(c, _)| *c == conn) {
            list.push((conn, outbox.clone()));
        }
    }

    /// Claims a chat for a loop: its claim number, or `None` when one is
    /// running (M2).
    fn claim(&self, chat: &ChatId) -> Option<u64> {
        let mut state = self.lock();
        if state.running.contains_key(chat) {
            return None;
        }
        state.next_claim += 1;
        let claim = state.next_claim;
        state.running.insert(chat.clone(), claim);
        Some(claim)
    }

    /// Releases a chat's claim. A claim already released, and replaced by a
    /// newer run's, is left alone.
    fn release(&self, chat: &ChatId, claim: u64) {
        let mut state = self.lock();
        if state.running.get(chat) == Some(&claim) {
            state.running.remove(chat);
        }
    }
}

/// One run's sink: events go to the chat's subscribers, and the chat is
/// released as soon as the run's final event is stored and the chat is
/// idle, before that event is sent, so a client can send again at once.
struct RunSink {
    hub: Arc<ChatHub>,
    claim: u64,
}

impl EventSink for RunSink {
    fn publish(&self, chat_id: &ChatId, seq: u64, event: &ChatEvent) {
        self.hub.publish(chat_id, seq, event);
    }

    fn finish(&self, chat_id: &ChatId) {
        self.hub.release(chat_id, self.claim);
    }
}

impl EventSink for ChatHub {
    fn publish(&self, chat_id: &ChatId, seq: u64, event: &ChatEvent) {
        let params = ChatEventParams {
            chat_id: chat_id.as_str().to_owned(),
            seq,
            event: event.clone(),
        };
        let Ok(params) = serde_json::to_value(params) else {
            return;
        };
        let mut state = self.lock();
        if let Some(list) = state.subscribers.get_mut(chat_id) {
            list.retain(|(_, outbox)| {
                outbox
                    .send(Notification {
                        jsonrpc: JsonRpcVersion::V2,
                        method: method::CHAT_EVENT.to_owned(),
                        params: Some(params.clone()),
                    })
                    .is_ok()
            });
        }
    }
}

/// Why a chat method failed, for the connection to answer.
#[derive(Debug)]
pub enum ChatError {
    /// -32602 with no reason: malformed params, or a `chatId` that is not a
    /// lowercase UUID (H33).
    InvalidParams,
    /// -32602 with a reason.
    Reason(InvalidParamsReason),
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

/// The `chatId` of a request (H33).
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

/// An accepted `chat.send`: its answer, and the run to start once the
/// answer is sent (G3).
pub struct Accepted {
    /// The answer, `{ seq, taskId }`.
    pub result: Value,
    run: TaskRun,
    hub: Arc<ChatHub>,
    claim: u64,
    user_event: ChatEvent,
    seq: u64,
}

impl Accepted {
    /// Sends the `userMessage` event, then starts the loop in the
    /// background (G3). The chat is released when the loop ends.
    pub fn launch(self) {
        let Self {
            run,
            hub,
            claim,
            user_event,
            seq,
            ..
        } = self;
        hub.publish(&run.chat_id, seq, &user_event);
        let chat = run.chat_id.clone();
        // The chat is released however the loop ends, a panic included.
        let release = Release { hub, chat, claim };
        tokio::spawn(async move {
            let end = run_task(run).await;
            tracing::info!(chat = %release.chat, outcome = ?end.outcome, "agent run ended");
            drop(release);
        });
    }
}

/// Releases a chat's claim when dropped.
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

/// What `chat.send` stored before answering.
struct Stored {
    seq: u64,
    task_id: String,
    history: ChatHistory,
    folder: PathBuf,
    user_event: ChatEvent,
}

/// `chat.send` (M2, R7, S23, T1, F4, H7, H33): validates, stores the user
/// message, opens or continues a task, and subscribes the connection.
pub async fn send(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Outbox,
    params: Option<&Value>,
) -> Result<Accepted, ChatError> {
    let id = chat_id_param(params)?;
    let prompt = system_prompt().map_err(|e| {
        tracing::error!(error = %e, "the system prompt could not be parsed");
        ChatError::Internal
    })?;
    // Unknown chat first, then the message (M2).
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
    let Some(claim) = hub.claim(&id) else {
        return Err(ChatError::Reason(InvalidParamsReason::ChatBusy));
    };
    hub.subscribe(&id, conn, outbox);
    let store = Arc::clone(&shared.store);
    let model = shared.config.wake_model().to_owned();
    let version = prompt.version;
    let chat = id.clone();
    let stored = blocking(move || store_send(&store, &chat, &spans, &model, version)).await;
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
    let result = serde_json::to_value(ChatSendResult {
        seq: stored.seq,
        task_id: stored.task_id.clone(),
    })
    .map_err(|_| {
        hub.release(&id, claim);
        ChatError::Internal
    })?;
    let config = &shared.config;
    let run = TaskRun {
        store: Arc::clone(&shared.store),
        provider: Arc::new(shared.services.provider.clone()),
        sink: Arc::new(RunSink {
            hub: Arc::clone(&hub),
            claim,
        }),
        clock: Arc::clone(&shared.services.clock),
        chat_id: id,
        task_id: stored.task_id,
        folder: stored.folder,
        home: shared.home.clone(),
        global_excludes: shared.services.global_excludes.clone(),
        system_prompt: prompt.text.to_owned(),
        settings: RunSettings {
            model: config.wake_model().to_owned(),
            layer1_retries: config.layer1_retries(),
            budgets: config.context_budgets(),
            meter_provider: MeterProvider::Gemini,
        },
        history: stored.history,
    };
    Ok(Accepted {
        result,
        run,
        hub,
        claim,
        user_event: stored.user_event,
        seq: stored.seq,
    })
}

/// The blocking part of `chat.send`: one read of the chat's records, the
/// user message, and the task record (T1) or its continuation (F4, H7).
fn store_send(
    store: &Store,
    chat: &ChatId,
    spans: &[svapna_protocol::UserMessageSpan],
    model: &str,
    prompt_version: u32,
) -> Result<Stored, StoreError> {
    let loaded = store.load_chat(chat)?;
    let mut history = ChatHistory::from_records(&loaded.messages);
    drop(loaded.messages);
    let continued = history
        .last_task()
        .filter(|mark| mark.state == TaskRunState::Stopped)
        .map(|mark| mark.task_id.clone());
    let message_id = new_message_id();
    let seq = store.record_user_message_with_id(chat, &message_id, spans)?;
    let user_event = ChatEvent::UserMessage {
        message_id,
        spans: spans.to_vec(),
    };
    history.apply(&records::record_body(&user_event, serde_json::Map::new()));
    let now = rfc3339_utc(store.clock().now());
    let task_id = if let Some(task_id) = continued {
        store.append_task(chat, &continued_record(&task_id, seq, &now))?;
        task_id
    } else {
        let task_id = new_task_id();
        store.append_task(
            chat,
            &task_record(&task_id, &now, seq, prompt_version, model),
        )?;
        task_id
    };
    Ok(Stored {
        seq,
        task_id,
        history,
        folder: PathBuf::from(&loaded.meta.folder),
        user_event,
    })
}
