//! Chats: the chat methods, their subscriptions, the agent loops, start-up repair and resumes (P1.4 M1 to M5; P1.5 M1 to M3, S1 to S5, P1 to P6, R1 to R5, T1 to T3).

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Map, Value, json};
use svapna_agent::gate::ReviewServices;
use svapna_agent::memory::{self, FinishedMemory, OpenedMemory, RunMemory, StartMemory};
use svapna_agent::pictures::PictureBook;
use svapna_agent::task::{self, CloseError, CloseKind};
use svapna_agent::tools::outside_line::result_of;
use svapna_agent::workspace::review::{self, Clicked, Closed, NewCard, ReviewBook};
use svapna_agent::workspace::{
    BringError, BringOutcome, BringTrigger, WorkspaceError, bring_back_unasked, bring_back_with,
    check_choices,
};
use svapna_agent::{
    AnswerRequest, CancelToken, ChatHistory, EventSink, MarkDone, MarkDoneFault, OpenAsk,
    RepairSettings, RulesError, RunMode, RunOutcome, RunSettings, Tail, TaskMark, TaskRun,
    continued_record, gate, new_message_id, new_task_id, onboarding_prompt, records,
    repair_history, repair_onboarding, repair_tail, run_task, state_of, system_prompt, task_record,
};
use svapna_dream::{Records, Remembered};
use svapna_memory::NodeId;
use svapna_protocol::{
    AutoDegraded, BranchAt, BringBackChoice, BringBackHeldReason, ChatCancelResult,
    ChatDeleteParams, ChatDeleteResult, ChatDeletedParams, ChatEvent, ChatGetResult, ChatInfo,
    ChatKind, ChatListResult, ChatMode, ChatPicture, ChatQueueChangedParams, ChatQueueResult,
    ChatRenameParams, ChatRenameResult, ChatResumeResult, ChatSendResult, ChatSetModeParams,
    ChatSetModeResult, ChatSetModelParams, ChatSetModelResult, ChatSetThinkingLevelParams,
    ChatSetThinkingLevelResult, ChatStateChangedParams, ChatSubscribeResult, ChatToolResultResult,
    ChatUnqueueResult, ChatUnsubscribeResult, ChatWaitsFor, GateAnswerParams, GateAnswerResult,
    GateCardAnswer, GateResult, InvalidParamsData, InvalidParamsReason, JsonRpcVersion,
    Notification, PermissionAnswerParams, PlanAcceptParams, PlanAcceptResult, ProviderId,
    QueueNotice, QueuedMessage, ResumeCause, ReviewAnswer, ReviewAnswerParams, ReviewDiffParams,
    ReviewDiffResult, RulesAcknowledgeParams, RulesAcknowledgeResult, RulesRemoveParams,
    RulesRemoveResult, RulesStatusParams, ShellName, StopReason, StoredChatEvent,
    SubscriptionEndedParams, SubscriptionEndedReason, TaskActionResult, TaskBringBackParams,
    TaskBringBackResult, TaskClosedAs, TaskClosedBy, TaskRunState, UserMessageSpan, method,
};
use svapna_provider::levels::{has_level, level_of, thinking_of};
use svapna_provider::{OFFERED_MODELS, Provider as _, provider_of};
use svapna_store::{
    Appended, ChatId, ChatMeta, ChatQueue, ChatState, ProjectId, Purge, QUEUE_ID_FIELD, QueueEntry,
    StartModel, Store, StoreError, USER_MESSAGE_TYPE, WorkspaceRecord, rfc3339_utc,
    user_message_from_wire,
};
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::task::JoinHandle;

mod take_in;

pub use take_in::move_branch;
use take_in::{seen_by_bring_back, take_in};

use crate::auto::{self, DefaultNotTaken, FirstMode, NewChatKind};
use crate::conn::Shared;
use crate::dreams;
use crate::models::ModelBook;
use crate::outbox::{MAX_BYTES, MAX_EVENTS, Outbox, PushError};
use crate::pictures::{self, Claimed, Pictures};
use crate::workspaces;

/// The copy and reason of a Stop (S4), also used for Quit (T3).
const USER_STOPPED: &str = svapna_agent::copy::USER_STOPPED;

/// How a subscription delivers.
#[derive(Debug)]
enum Mode {
    /// Live events with a seq above `upto` go straight to the outbox.
    Live { upto: u64 },
    /// A replay runs: events up to `upto` come from the file, later ones wait here in seq order.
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
    /// A user's close or discard holds the lock: no run goes, so `chat.cancel` leaves it be and `chat.queue` waits for it (P2.5 Q10, Q11).
    close: bool,
    /// The user's delete of the chat holds the lock, so it takes no name any more (pol6 RN6).
    deletes: bool,
    /// A Stop has claimed the run, perhaps before its record is stored; Mark done is then refused (O3 M2).
    stopping: bool,
    /// The gate run going, which Mark done may cancel (O3 M2).
    gate: Option<GateSlot>,
}

/// A gate run as Mark done finds it (O3 M2).
#[derive(Debug)]
struct GateSlot {
    cancel: Arc<CancelToken>,
    mark: Option<MarkDone>,
}

/// A prompt the running loop waits on (P2.4 A1, A2).
#[derive(Debug)]
struct PendingAsk {
    ask_id: String,
    always_allow: bool,
    /// The answers offered (A3 P1); empty takes every answer but Always allow and allow for this task.
    offers: Vec<svapna_protocol::PermissionAnswer>,
    /// The chat's mode when it was raised (A3 P10).
    mode: ChatMode,
    /// Plan leaves it allow once and deny (b7 MD4).
    narrows_in_plan: bool,
    /// Taken by the first valid answer (A3).
    tx: Option<oneshot::Sender<AnswerRequest>>,
}

impl PendingAsk {
    /// Keeps allow once and deny only, for good, if the chat is in Plan (b7 MD4).
    fn narrow(&mut self, mode: ChatMode) {
        use svapna_protocol::PermissionAnswer::{AllowOnce, Deny};
        if self.narrows_in_plan && mode == ChatMode::Plan {
            self.always_allow = false;
            self.offers = vec![AllowOnce, Deny];
        }
    }
}

#[derive(Debug, Default)]
struct ChatRt {
    /// The pending prompt or init offer, if any (P2.4 A2).
    ask: Option<PendingAsk>,
    /// The chat's mode from its records; `None` for a chat with no `modeChanged`, which is `ask` (P2.4 M1, M2).
    mode: Option<ChatMode>,
    /// The model of its last `modelChanged` record (Claude C3 M3).
    model: Option<String>,
    /// `model` as it changes, for a run between two requests (Claude C4 S2, S3).
    model_tx: Option<watch::Sender<Option<String>>>,
    /// The thinking level of its last `thinkingLevelChanged` record (TH4).
    thinking: Option<String>,
    /// `thinking` as it changes, for a run between two requests (TH6).
    thinking_tx: Option<watch::Sender<Option<String>>>,
    /// The first model it was given since the daemon started, for want of a key before (Claude C3 M1).
    first_model: Option<String>,
    /// The task and place from which on Claude takes its own reasoning, once it refused some (Claude C3 R4).
    reasoning_from: Option<(String, usize)>,
    /// The mode as it changes, for a judge call in flight (A3 M9).
    mode_tx: Option<watch::Sender<ChatMode>>,
    run: Option<RunRt>,
    /// A queued resume, with its task (R3, R5).
    queued: Option<String>,
    subs: Vec<Sub>,
    /// Held across each append and its publish, so subscribers get events in `seq` order (P2, W1).
    write: Arc<Mutex<()>>,
    /// Held across each review step, from its reads to its card or bring-back, so two never act on the same tasks (O6 U1).
    review: Arc<Mutex<()>>,
    /// The pending review card's id and the mode it was stored in (O6 R4, W1).
    review_card: Option<(String, ChatMode)>,
    /// The pending gate card's id (UI-2 GC1).
    gate_card: Option<String>,
    /// What the chat waits for besides a card (pol3 CE5).
    rest: Rest,
    /// The connection that made the chat, which has it open until it subscribes, unsubscribes or drops (UI-2 UC3).
    maker: Option<u64>,
    /// Whether the run lock is held by the delete of an unused chat, which a message or subscribe waits for (UI-2 UC3).
    leaving: bool,
    /// Whether a request for the chat came while it is leaving, so that it stays.
    wanted: bool,
    /// How many requests for the chat are put aside until its delete is over.
    waiting: usize,
    /// Messages queued mid-answer (P1.6 Q).
    queue: QueueState,
    /// The pending messages, by queue id, that become the next turn once an answer ends `waiting`; the run's claim already holds the chat (P1.6 Q5).
    next_turn: Option<Vec<String>>,
    /// Whether the chat has an open task, from its last `taskState`; `None` until read (P2.5 PR1).
    open_task: Option<bool>,
    /// An onboarding run waiting for its clone; a Stop or delete drops it (O7 G4).
    launch: Option<Arc<CancelToken>>,
    /// Where the chat and its folder are, as last read (catch-up A6).
    places: workspaces::Places,
}

impl ChatRt {
    /// Whether a delete of the chat is under way, after which it may be gone.
    fn is_going(&self) -> bool {
        self.leaving || self.run.as_ref().is_some_and(|run| run.deletes)
    }
}

/// A request for a chat that is put aside until the chat's delete is over.
pub struct Wanted {
    hub: Arc<ChatHub>,
    chat: ChatId,
}

impl Drop for Wanted {
    fn drop(&mut self) {
        if let Some(rt) = self.hub.lock().chats.get_mut(&self.chat) {
            rt.waiting = rt.waiting.saturating_sub(1);
        }
    }
}

/// What a chat's records say it waits for besides a card (pol3 CE5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says one thing about the records, and any of them can hold"
)]
struct Rest {
    /// The last brought-back or held event is a held one.
    is_held: bool,
    /// The last gate run of the last run failed.
    has_failed_gate: bool,
    /// The last run ended `waiting`.
    has_ended_waiting: bool,
    /// The newest plan has no answer (b7 PL4).
    has_open_plan: bool,
}

impl Rest {
    fn waits_for(self) -> Option<ChatWaitsFor> {
        if self.has_open_plan && self.has_ended_waiting {
            Some(ChatWaitsFor::Plan)
        } else if self.is_held {
            Some(ChatWaitsFor::BringBack)
        } else {
            (self.has_failed_gate && self.has_ended_waiting).then_some(ChatWaitsFor::FailedCheck)
        }
    }

    /// Follows a stored record, read whole only when it can change anything.
    fn follow_record(&mut self, record: &Map<String, Value>) {
        let kind = record.get("type").and_then(Value::as_str);
        if kind == Some("userMessage") {
            self.has_open_plan = false;
        }
        let is_one = matches!(
            kind,
            Some(
                "planProposed"
                    | "planAccepted"
                    | "modeChanged"
                    | "resumed"
                    | "taskFinished"
                    | "taskDiscarded"
                    | "taskBroughtBack"
                    | "taskBringBackHeld"
                    | "gateStarted"
                    | "gateFinished"
                    | "taskState"
            )
        );
        if is_one && let Some(event) = records::event_of_record(record) {
            self.follow(&event);
        }
    }

    fn follow(&mut self, event: &ChatEvent) {
        match event {
            ChatEvent::TaskBroughtBack { .. } => self.is_held = false,
            ChatEvent::TaskBringBackHeld { reason, .. } => {
                self.is_held |= *reason != BringBackHeldReason::EarlierNotBroughtBack;
            }
            ChatEvent::GateStarted { .. } => self.has_failed_gate = false,
            ChatEvent::GateFinished { result, .. } => {
                self.has_failed_gate = *result == GateResult::Failed;
            }
            ChatEvent::TaskState { state, .. } => {
                self.has_ended_waiting = *state == TaskRunState::Waiting;
                self.has_failed_gate &= self.has_ended_waiting;
            }
            ChatEvent::PlanProposed { .. } => self.has_open_plan = true,
            ChatEvent::ModeChanged { mode } => self.has_open_plan &= *mode == ChatMode::Plan,
            ChatEvent::PlanAccepted { .. }
            | ChatEvent::UserMessage { .. }
            | ChatEvent::Resumed { .. }
            | ChatEvent::TaskFinished { .. }
            | ChatEvent::TaskDiscarded { .. } => self.has_open_plan = false,
            _ => {}
        }
    }
}

#[derive(Debug, Default)]
struct QueueState {
    loaded: bool,
    pending: Vec<QueueEntry>,
    returned: Vec<QueueEntry>,
    unreadable: bool,
    /// Changed in memory by a run's end, not yet written.
    dirty: bool,
}

impl QueueState {
    fn pending_ids(&self) -> Vec<String> {
        self.pending.iter().map(|e| e.queue_id.clone()).collect()
    }

    fn return_pending(&mut self) {
        if !self.pending.is_empty() {
            self.returned.append(&mut self.pending);
            self.dirty = true;
        }
    }
}

/// How `chat.queue` found the chat (P1.6 Q1).
enum QueueOrClaim {
    /// A run is going: the entry waits for its next boundary.
    Queued,
    /// A user's close or discard holds the lock: the call waits for it, then tries again (P2.5 Q11).
    Closing,
    /// No run: claimed for an at-once delivery, with the ids of the entries typed before it.
    Claimed {
        claim: u64,
        cancel: Arc<CancelToken>,
        queued: Vec<String>,
    },
}

/// A `chat.send` claim: its id, its Stop, and the ids of the entries to deliver first.
type SendClaim = (u64, Arc<CancelToken>, Vec<String>);

#[derive(Debug, Default)]
struct HubState {
    chats: HashMap<ChatId, ChatRt>,
    next_id: u64,
    /// Set by an accepted `replace`, and by Quit (T2, T3).
    shutting_down: bool,
    /// How many ended runs are still in their review step (O6 S1).
    reviewing: usize,
    /// Whether a task was at work when this was last unlocked (V2.5 D6 S3).
    at_work: bool,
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

    /// Whether a task runs or is queued; one that waits for the user's answer doesn't count (V2.5 D6 S3).
    fn has_task_at_work(&self) -> bool {
        self.chats.values().any(|chat| {
            let asks = chat.ask.as_ref().is_some_and(|ask| ask.tx.is_some());
            chat.queued.is_some() || (chat.run.is_some() && !asks)
        })
    }
}

/// The locked state; once it is unlocked again, [`ChatHub::set_tasks_hook`]'s hook hears whether tasks began or stopped being at work.
struct Locked<'a> {
    state: std::sync::MutexGuard<'a, HubState>,
    turned: Turned<'a>,
}

/// Calls the hook when dropped, which the order of [`Locked`]'s fields puts after the unlocking.
struct Turned<'a> {
    hub: &'a ChatHub,
    changed: bool,
    flipped: bool,
}

impl std::ops::Deref for Locked<'_> {
    type Target = HubState;

    fn deref(&self) -> &HubState {
        &self.state
    }
}

impl std::ops::DerefMut for Locked<'_> {
    fn deref_mut(&mut self) -> &mut HubState {
        self.turned.changed = true;
        &mut self.state
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        if self.turned.changed {
            let at_work = self.state.has_task_at_work();
            self.turned.flipped = std::mem::replace(&mut self.state.at_work, at_work) != at_work;
        }
    }
}

impl Drop for Turned<'_> {
    fn drop(&mut self) {
        if self.flipped
            && let Some(hook) = self.hub.tasks_hook.get()
        {
            hook();
        }
    }
}

/// The chats' runs and subscriptions.
#[derive(Default)]
pub struct ChatHub {
    state: Mutex<HubState>,
    runs_done: Notify,
    /// Every handshaken connection's outbox, for broadcasts (P1.6 I4, I7, Q4).
    listeners: Mutex<HashMap<u64, Weak<Outbox>>>,
    /// Run when a chat's workspace record is sent (A3 D3).
    workspace_hook: std::sync::OnceLock<WorkspaceHook>,
    /// Chats whose first mode isn't set yet; no connection sees them (O8 F1).
    creating: Mutex<HashSet<ChatId>>,
    /// Test-only: run once a new chat's folder exists, before its first mode is decided.
    creating_hook: std::sync::OnceLock<WorkspaceHook>,
    /// Test-only: run at each step of a chat's delete.
    delete_hook: std::sync::OnceLock<DeleteHook>,
    /// Test-only: run once a chat's state is noted for a new subscriber and nothing of it is sent yet.
    opening_hook: std::sync::OnceLock<WorkspaceHook>,
    /// Run when a chat's loop ends (M4 HK2).
    loop_hook: std::sync::OnceLock<LoopHook>,
    /// Run when tasks begin or stop being at work, with nothing locked (V2.5 D6 S6).
    tasks_hook: std::sync::OnceLock<LoopHook>,
    /// The pictures in chats (b8 PC).
    pub pictures: Pictures,
}

/// The steps of a chat's delete, in order (P2.2 Y9, UI-2 UC4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteStep {
    /// The claim is held and nothing is checked yet.
    Claimed,
    /// The copy is judged.
    Checked,
    /// The copy is in `pending-delete.json`.
    Recorded,
    /// The chat's record is gone.
    RecordGone,
    /// The copy's folder is gone.
    FolderGone,
}

/// What runs at each step of a delete.
pub type DeleteHook = Arc<dyn Fn(&ChatId, DeleteStep) + Send + Sync>;

/// Hides a chat from every connection until dropped (O8 F1).
struct Creating<'a> {
    hub: &'a ChatHub,
    chat: &'a ChatId,
}

impl<'a> Creating<'a> {
    fn new(hub: &'a ChatHub, chat: &'a ChatId) -> Self {
        hub.creating_set().insert(chat.clone());
        Self { hub, chat }
    }
}

impl Drop for Creating<'_> {
    fn drop(&mut self) {
        self.hub.creating_set().remove(self.chat);
    }
}

/// An ended run's review step, counted until dropped (O6 S1).
struct Reviewing(Arc<ChatHub>);

impl Reviewing {
    fn new(hub: &Arc<ChatHub>) -> Self {
        hub.lock().reviewing += 1;
        Self(Arc::clone(hub))
    }
}

impl Drop for Reviewing {
    fn drop(&mut self) {
        self.0.lock().reviewing -= 1;
        self.0.runs_done.notify_waiters();
    }
}

/// What runs when a chat's workspace record is sent.
pub type WorkspaceHook = Arc<dyn Fn(&ChatId) + Send + Sync>;

/// What runs when a chat's loop ends.
pub type LoopHook = Arc<dyn Fn() + Send + Sync>;

impl std::fmt::Debug for ChatHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatHub")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

fn queued_messages(entries: &[QueueEntry]) -> Vec<QueuedMessage> {
    entries
        .iter()
        .map(|e| QueuedMessage {
            queue_id: e.queue_id.clone(),
            spans: e.spans.clone(),
            pictures: e.pictures.clone(),
        })
        .collect()
}

fn queue_key(chat: &ChatId) -> String {
    format!("{}:{}", method::CHAT_QUEUE_CHANGED, chat.as_str())
}

fn state_key(chat: &ChatId) -> String {
    format!("{}:{}", method::CHAT_STATE_CHANGED, chat.as_str())
}

/// The `usage.totals` latest-only key.
pub const USAGE_KEY: &str = method::USAGE_TOTALS;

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

pub(crate) fn notification_line(name: &str, params: Option<Value>) -> String {
    let notification = Notification {
        jsonrpc: JsonRpcVersion::V2,
        method: name.to_owned(),
        params,
    };
    serde_json::to_string(&notification).unwrap_or_default()
}

/// A `chat.event` notification that borrows its event, with `Notification`'s fields in their order.
#[derive(Serialize)]
struct EventLine<'a, E: ?Sized> {
    jsonrpc: JsonRpcVersion,
    method: &'static str,
    params: EventLineParams<'a, E>,
}

/// `ChatEventParams` by reference, its fields in their order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventLineParams<'a, E: ?Sized> {
    chat_id: &'a str,
    seq: u64,
    event: &'a E,
    #[serde(skip_serializing_if = "Option::is_none")]
    stored_at: Option<&'a str>,
}

/// The `chat.event` line for one stored event, serialized straight from it (perf Z5.5); `None` when it can't be.
fn event_line<E: Serialize + ?Sized>(
    chat: &ChatId,
    stored: &Appended,
    event: &E,
) -> Option<String> {
    serde_json::to_string(&EventLine {
        jsonrpc: JsonRpcVersion::V2,
        method: method::CHAT_EVENT,
        params: EventLineParams {
            chat_id: chat.as_str(),
            seq: stored.seq,
            event,
            stored_at: stored.stored_at.as_deref(),
        },
    })
    .ok()
}

/// The event's variant name, for a warning that must not carry its content.
fn event_kind(event: &ChatEvent) -> String {
    format!("{event:?}")
        .split([' ', '{', '('])
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Logs a chat event whose line could not be serialized, by kind only.
fn warn_unsent(chat: &ChatId, seq: u64, event: &ChatEvent) {
    tracing::warn!(chat = %chat, seq, kind = %event_kind(event), "a chat event could not be serialized and was not sent");
}

/// Ends a slow client's subscription (P5): the notice goes past the queue's bound.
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
    /// A loop runs; `cancelRequested` is stored before its Stop signal is set (W1).
    Running {
        claim: u64,
        cancel: Arc<CancelToken>,
    },
    /// A cancelled queued resume; the claim holds the chat while the Stop's records are stored.
    Queued { claim: u64, task_id: String },
    /// An onboarding run that was waiting for its clone, now dropped (O7 H7).
    Launch,
    /// Nothing to stop.
    NotRunning,
}

/// Follows a stored event: a new gate card is the pending one until its answer, a new gate run or the task's end (UI-2 GC1).
fn follow_gate(state: &mut HubState, chat: &ChatId, event: &ChatEvent) {
    let card = match event {
        ChatEvent::GateCard { card_id, .. } => Some(card_id.clone()),
        ChatEvent::GateCardAnswered { .. }
        | ChatEvent::GateStarted { .. }
        | ChatEvent::TaskFinished { .. }
        | ChatEvent::TaskDiscarded { .. } => None,
        _ => return,
    };
    state.chats.entry(chat.clone()).or_default().gate_card = card;
}

impl ChatHub {
    fn lock(&self) -> Locked<'_> {
        Locked {
            state: self.state.lock().unwrap_or_else(PoisonError::into_inner),
            turned: Turned {
                hub: self,
                changed: false,
                flipped: false,
            },
        }
    }

    /// Calls `hook` each time tasks begin or stop being at work; only the first hook set counts (V2.5 D6 S6).
    pub fn set_tasks_hook(&self, hook: LoopHook) {
        let _ = self.tasks_hook.set(hook);
    }

    /// Whether a task runs or is queued and doesn't wait for the user's answer (V2.5 D6 S3).
    #[must_use]
    pub fn has_task_at_work(&self) -> bool {
        self.lock().has_task_at_work()
    }

    fn creating_set(&self) -> std::sync::MutexGuard<'_, HashSet<ChatId>> {
        self.creating.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the chat is still being created (O8 F1).
    pub fn is_creating(&self, chat: &ChatId) -> bool {
        self.creating_set().contains(chat)
    }

    /// Fails with `unknownChat` for a chat still being created (O8 F1).
    pub fn check_created(&self, chat: &ChatId) -> Result<(), ChatError> {
        if self.is_creating(chat) {
            return Err(ChatError::Reason(InvalidParamsReason::UnknownChat));
        }
        Ok(())
    }

    /// Sets what runs at each step of a delete; only the first call counts.
    #[cfg(feature = "test-support")]
    pub fn set_delete_hook(&self, hook: DeleteHook) {
        let _ = self.delete_hook.set(hook);
    }

    fn delete_step(&self, chat: &ChatId, step: DeleteStep) {
        if let Some(hook) = self.delete_hook.get() {
            hook(chat, step);
        }
    }

    /// Sets what runs in the middle of each `chat.subscribe`; only the first call counts.
    #[cfg(feature = "test-support")]
    pub fn set_opening_hook(&self, hook: WorkspaceHook) {
        let _ = self.opening_hook.set(hook);
    }

    fn opening_step(&self, chat: &ChatId) {
        if let Some(hook) = self.opening_hook.get() {
            hook(chat);
        }
    }

    /// Sets what runs while a new chat is still hidden; only the first call counts.
    #[cfg(feature = "test-support")]
    pub fn set_creating_hook(&self, hook: WorkspaceHook) {
        let _ = self.creating_hook.set(hook);
    }

    /// How many tasks are running or queued to resume (T1, R5).
    #[must_use]
    pub fn running_tasks(&self) -> u32 {
        u32::try_from(self.lock().running_tasks()).unwrap_or(u32::MAX)
    }

    /// Whether Quit or an accepted `replace` has begun (T2, T3).
    #[must_use]
    pub fn is_shutting_down(&self) -> bool {
        self.lock().shutting_down
    }

    /// Calls `hook` each time a chat's loop ends; only the first hook set counts (M4 HK2).
    pub fn set_loop_hook(&self, hook: LoopHook) {
        let _ = self.loop_hook.set(hook);
    }

    fn loop_ended(&self) {
        if let Some(hook) = self.loop_hook.get() {
            hook();
        }
    }

    /// `replace` (T2): accepted only with nothing running or queued, and then nothing more starts.
    pub fn try_begin_replace(&self) -> bool {
        let mut state = self.lock();
        if state.running_tasks() == 0 {
            state.shutting_down = true;
            true
        } else {
            false
        }
    }

    /// Claims a chat for a `chat.send` run (M2, R5, T2), cancelling a queued resume; gives the ids of the entries to deliver first (P1.6 Q8), which stay pending until stored (M3 PN4). `None` while the chat may be going (UI-2 UC3).
    fn claim_send(&self, chat: &ChatId) -> Result<Option<SendClaim>, InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.is_going() {
            rt.wanted = true;
            return Ok(None);
        }
        if rt.run.is_some() {
            return Err(InvalidParamsReason::ChatBusy);
        }
        rt.queued = None;
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            close: false,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::clone(&cancel),
            task_id: None,
        });
        Ok(Some((claim, cancel, rt.queue.pending_ids())))
    }

    /// `chat.queue`, decided under the run lock (P1.6 Q1).
    fn queue_or_claim(
        &self,
        chat: &ChatId,
        entry: QueueEntry,
    ) -> Result<QueueOrClaim, InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.is_going() || rt.run.as_ref().is_some_and(|r| r.close) {
            rt.wanted = true;
            return Ok(QueueOrClaim::Closing);
        }
        if rt.run.is_some() {
            rt.queue.pending.push(entry);
            return Ok(QueueOrClaim::Queued);
        }
        rt.queued = None;
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            close: false,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::clone(&cancel),
            task_id: None,
        });
        Ok(QueueOrClaim::Claimed {
            claim,
            cancel,
            queued: rt.queue.pending_ids(),
        })
    }

    /// Whether the chat's queue file was read (P1.6 Q2).
    fn queue_loaded(&self, chat: &ChatId) -> bool {
        self.lock()
            .chats
            .get(chat)
            .is_some_and(|rt| rt.queue.loaded)
    }

    /// Installs a chat's queue as read and reconciled; a queue already loaded is kept.
    fn install_queue(&self, chat: &ChatId, queue: ChatQueue, unreadable: bool) {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.queue.loaded {
            return;
        }
        rt.queue.loaded = true;
        rt.queue.pending = queue.pending;
        rt.queue.returned = queue.returned;
        rt.queue.unreadable = unreadable;
    }

    /// Takes every pending entry at a boundary (P1.6 Q5).
    fn take_pending(&self, chat: &ChatId) -> Vec<QueueEntry> {
        self.lock()
            .chats
            .get_mut(chat)
            .map_or_else(Vec::new, |rt| std::mem::take(&mut rt.queue.pending))
    }

    /// Puts taken entries back at the front of the pending list, undelivered (P1.6 C13).
    fn restore_pending(&self, chat: &ChatId, mut entries: Vec<QueueEntry>) {
        if entries.is_empty() {
            return;
        }
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        entries.append(&mut rt.queue.pending);
        rt.queue.pending = entries;
    }

    /// Removes a pending or returned entry (P1.6 Q1).
    fn unqueue(&self, chat: &ChatId, queue_id: &str) -> Option<QueueEntry> {
        let mut state = self.lock();
        let queue = &mut state.chats.get_mut(chat)?.queue;
        for list in [&mut queue.pending, &mut queue.returned] {
            if let Some(pos) = list.iter().position(|e| e.queue_id == queue_id) {
                return Some(list.remove(pos));
            }
        }
        None
    }

    /// The pictures of the chat's pending and of its returned messages (b8 MG6).
    pub fn queued_pictures(&self, chat: &ChatId) -> (Vec<ChatPicture>, Vec<ChatPicture>) {
        let state = self.lock();
        let queue = state.chats.get(chat).map(|rt| &rt.queue);
        let of = |entries: Option<&Vec<QueueEntry>>| {
            let entries = entries.into_iter().flatten();
            entries.flat_map(|entry| entry.pictures.clone()).collect()
        };
        (
            of(queue.map(|queue| &queue.pending)),
            of(queue.map(|queue| &queue.returned)),
        )
    }

    /// Returns the first pending message with pictures and every one behind it; false when there is none (b8 MG8).
    fn return_pictures(&self, chat: &ChatId) -> bool {
        let mut state = self.lock();
        let Some(rt) = state.chats.get_mut(chat) else {
            return false;
        };
        let queue = &mut rt.queue;
        let has_pictures = |entry: &QueueEntry| !entry.pictures.is_empty();
        let Some(first) = queue.pending.iter().position(has_pictures) else {
            return false;
        };
        let mut back = queue.pending.split_off(first);
        queue.returned.append(&mut back);
        true
    }

    /// Whether the chat has an open task (b8 MG6). Blocking.
    pub fn has_open_task(&self, store: &Store, chat: &ChatId) -> bool {
        open_task_flag(store, self, chat)
    }

    /// Whether the connection is still there.
    pub fn is_open(&self, conn: u64) -> bool {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&conn)
    }

    /// The entries a claimed turn stores, still pending: those of `queued`, or the newer ones when it has nothing else. A Stop or Quit returns every entry instead (P1.6 Q7), and a turn with nothing to store is released (M3 PN4).
    fn turn_entries(
        &self,
        chat: &ChatId,
        claim: u64,
        stopped: bool,
        own_message: bool,
        queued: &[String],
    ) -> Option<Vec<QueueEntry>> {
        let mut state = self.lock();
        let stopped = stopped || state.shutting_down;
        let rt = state.chats.entry(chat.clone()).or_default();
        if stopped {
            rt.queue.return_pending();
        }
        let pending = &rt.queue.pending;
        let first: Vec<QueueEntry> = pending
            .iter()
            .filter(|e| queued.contains(&e.queue_id))
            .cloned()
            .collect();
        if own_message || !first.is_empty() {
            return Some(first);
        }
        if !pending.is_empty() {
            return Some(pending.clone());
        }
        self.release_held(rt, claim);
        drop(state);
        self.runs_done.notify_waiters();
        None
    }

    /// The chat's queue as sent in `chat.queueChanged` (its unread notice taken, P1.6 C15), and as written; `None` while unread.
    fn queue_snapshot(&self, chat: &ChatId) -> Option<(ChatQueueChangedParams, ChatQueue)> {
        let mut state = self.lock();
        let queue = &mut state.chats.get_mut(chat)?.queue;
        if !queue.loaded {
            return None;
        }
        let notice = std::mem::take(&mut queue.unreadable).then_some(QueueNotice::QueueUnreadable);
        Some((
            ChatQueueChangedParams {
                chat_id: chat.as_str().to_owned(),
                pending: queued_messages(&queue.pending),
                returned: queued_messages(&queue.returned),
                notice,
            },
            ChatQueue {
                pending: queue.pending.clone(),
                returned: queue.returned.clone(),
            },
        ))
    }

    /// Clears and reports the chat's dirty mark.
    fn take_queue_dirty(&self, chat: &ChatId) -> bool {
        self.lock()
            .chats
            .get_mut(chat)
            .is_some_and(|rt| std::mem::take(&mut rt.queue.dirty))
    }

    /// A run's final record is stored (P1.6 Q5, Q7): ending `waiting` with pending entries passes the claim to their next turn; any other end returns them.
    fn end_run(&self, chat: &ChatId, claim: u64, ended: ChatState) {
        let mut state = self.lock();
        let next = state.next();
        let shutting_down = state.shutting_down;
        if let Some(rt) = state.chats.get_mut(chat)
            && rt.run.as_ref().is_some_and(|r| r.claim == claim)
        {
            // P2.4 A2: a run that ends holds no prompt.
            rt.ask = None;
            if ended == ChatState::Idle && !shutting_down && !rt.queue.pending.is_empty() {
                rt.next_turn = Some(rt.queue.pending_ids());
                rt.run = Some(RunRt {
                    close: false,
                    deletes: false,
                    stopping: false,
                    gate: None,
                    claim: next,
                    cancel: Arc::new(CancelToken::new()),
                    task_id: None,
                });
            } else {
                self.loop_ended();
                rt.run = None;
                rt.queue.return_pending();
            }
        }
        drop(state);
        self.runs_done.notify_waiters();
    }

    /// The next turn [`ChatHub::end_run`] set up: its claim, Stop signal and entries' ids.
    fn take_next_turn(&self, chat: &ChatId) -> Option<(u64, Arc<CancelToken>, Vec<String>)> {
        let mut state = self.lock();
        let rt = state.chats.get_mut(chat)?;
        let queued = rt.next_turn.take()?;
        let run = rt.run.as_ref()?;
        Some((run.claim, Arc::clone(&run.cancel), queued))
    }

    /// Registers a handshaken connection for broadcasts.
    pub fn add_listener(&self, conn: u64, outbox: &Arc<Outbox>) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(conn, Arc::downgrade(outbox));
    }

    /// Sends a latest-only notification to every handshaken connection.
    pub fn broadcast(&self, key: &str, name: &'static str, line: &str) {
        let outboxes: Vec<Arc<Outbox>> = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter_map(Weak::upgrade)
            .collect();
        for outbox in outboxes {
            let _ = outbox.push_latest(key.to_owned(), name, line.to_owned());
        }
    }

    /// `chat.stateChanged` to every connection (P1.6 I7), with whether a prompt is pending (P2.4 A2).
    fn broadcast_state(
        &self,
        chat: &ChatId,
        state: ChatState,
        last_seq: u64,
        (last_activity_at, title): (Option<String>, Option<String>),
    ) {
        let pending = self.pending_ask_info(chat);
        let (pending_review_id, pending_review_mode) = self.pending_review_info(chat).unzip();
        let model = self.told_model(chat);
        let params = ChatStateChangedParams {
            chat_id: chat.as_str().to_owned(),
            state: wire_state(state),
            last_seq,
            pending_ask: pending.is_some(),
            last_activity_at,
            title,
            pending_ask_id: pending.as_ref().map(|(id, _)| id.clone()),
            pending_ask_mode: pending.map(|(_, mode)| mode),
            pending_review_id,
            pending_review_mode,
            pending_gate_card_id: self.pending_gate(chat),
            provider: model.as_deref().map(provider_of),
            model,
            waits_for: self
                .waits_for(chat)
                .filter(|w| *w != ChatWaitsFor::FailedCheck || state != ChatState::Running),
        };
        let line = notification_line(
            method::CHAT_STATE_CHANGED,
            serde_json::to_value(params).ok(),
        );
        self.broadcast(&state_key(chat), method::CHAT_STATE_CHANGED, &line);
    }

    /// Whether a prompt is pending in the chat (P2.4 A2).
    fn pending_ask(&self, chat: &ChatId) -> bool {
        self.lock()
            .chats
            .get(chat)
            .is_some_and(|rt| rt.ask.is_some())
    }

    /// The pending prompt's id and the mode it was raised in (A3 P10).
    fn pending_ask_info(&self, chat: &ChatId) -> Option<(String, ChatMode)> {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.ask.as_ref())
            .map(|a| (a.ask_id.clone(), a.mode))
    }

    /// The pending review card's id and the mode it was stored in (O6 W1).
    fn pending_review_info(&self, chat: &ChatId) -> Option<(String, ChatMode)> {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.review_card.clone())
    }

    fn set_pending_review(&self, chat: &ChatId, card: Option<(String, ChatMode)>) {
        self.lock()
            .chats
            .entry(chat.clone())
            .or_default()
            .review_card = card;
    }

    /// The pending gate card's id (UI-2 GC1).
    fn pending_gate(&self, chat: &ChatId) -> Option<String> {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.gate_card.clone())
    }

    fn waits_for(&self, chat: &ChatId) -> Option<ChatWaitsFor> {
        self.lock().chats.get(chat).and_then(|rt| {
            rt.rest
                .waits_for()
                .filter(|w| *w != ChatWaitsFor::FailedCheck || rt.gate_card.is_none())
        })
    }

    /// Whether the user's delete of the chat is under way (pol6 RN6).
    fn is_deleting(&self, chat: &ChatId) -> bool {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.run.as_ref())
            .is_some_and(|run| run.deletes)
    }

    fn set_rest(&self, chat: &ChatId, rest: Rest) {
        self.lock().chats.entry(chat.clone()).or_default().rest = rest;
    }

    fn set_pending_gate(&self, chat: &ChatId, card: Option<String>) {
        self.lock().chats.entry(chat.clone()).or_default().gate_card = card;
    }

    /// Follows a stored event: a new review card is the pending one, its answer clears it (O6 U1, R4); whether anything changed.
    fn follow_review(&self, chat: &ChatId, event: &ChatEvent) -> bool {
        let card = match event {
            ChatEvent::ReviewCard { card_id, mode, .. } => Some((card_id.clone(), *mode)),
            ChatEvent::ReviewCardAnswered { card_id, .. }
                if self
                    .pending_review_info(chat)
                    .is_some_and(|(id, _)| id == *card_id) =>
            {
                None
            }
            _ => return false,
        };
        self.set_pending_review(chat, card);
        true
    }

    /// The chat's mode (P2.4 M1, M2).
    pub(crate) fn mode(&self, chat: &ChatId) -> ChatMode {
        self.lock()
            .chats
            .get(chat)
            .and_then(|rt| rt.mode)
            .unwrap_or_default()
    }

    fn set_mode(&self, chat: &ChatId, mode: ChatMode) {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        rt.mode = Some(mode);
        if let Some(ask) = &mut rt.ask {
            ask.narrow(mode);
        }
        if let Some(tx) = &rt.mode_tx {
            tx.send_replace(mode);
        }
    }

    /// The model of the chat's last `modelChanged` record (Claude C3 M3).
    pub fn changed_model(&self, chat: &ChatId) -> Option<String> {
        self.lock().chats.get(chat).and_then(|rt| rt.model.clone())
    }

    /// The model a window may not know from its list of chats.
    fn told_model(&self, chat: &ChatId) -> Option<String> {
        let state = self.lock();
        let rt = state.chats.get(chat)?;
        rt.model.clone().or_else(|| rt.first_model.clone())
    }

    fn set_model(&self, chat: &ChatId, model: Option<String>) {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        rt.model = model;
        if let Some(tx) = &rt.model_tx {
            tx.send_replace(rt.model.clone());
        }
    }

    /// The model the user changed the chat to, as it changes (Claude C4 S2).
    fn model_watch(&self, chat: &ChatId) -> watch::Receiver<Option<String>> {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        let model = &rt.model;
        rt.model_tx
            .get_or_insert_with(|| watch::Sender::new(model.clone()))
            .subscribe()
    }

    /// The thinking level the user picked for the chat (TH4).
    pub fn thinking(&self, chat: &ChatId) -> Option<String> {
        let state = self.lock();
        state.chats.get(chat).and_then(|rt| rt.thinking.clone())
    }

    fn set_thinking(&self, chat: &ChatId, level: Option<String>) {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        rt.thinking = level;
        if let Some(tx) = &rt.thinking_tx {
            tx.send_replace(rt.thinking.clone());
        }
    }

    /// As [`Self::model_watch`], for the thinking level (TH6).
    fn thinking_watch(&self, chat: &ChatId) -> watch::Receiver<Option<String>> {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        let level = &rt.thinking;
        rt.thinking_tx
            .get_or_insert_with(|| watch::Sender::new(level.clone()))
            .subscribe()
    }

    /// The chat's mode as it changes (A3 M9).
    fn mode_watch(&self, chat: &ChatId) -> watch::Receiver<ChatMode> {
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        let mode = rt.mode.unwrap_or_default();
        rt.mode_tx
            .get_or_insert_with(|| watch::Sender::new(mode))
            .subscribe()
    }

    /// Called whenever a chat's workspace record is sent, so Auto's causes follow it (A3 D3).
    pub fn set_workspace_hook(&self, hook: WorkspaceHook) {
        let _ = self.workspace_hook.set(hook);
    }

    /// Where the chat and its folder are, as last read (catch-up A6).
    fn places(&self, chat: &ChatId) -> workspaces::Places {
        let state = self.lock();
        let rt = state.chats.get(chat);
        rt.map_or_else(workspaces::Places::default, |rt| rt.places.clone())
    }

    /// Whether `change` changed what is known of the chat's and its folder's places.
    fn change_places(&self, chat: &ChatId, change: impl FnOnce(&mut workspaces::Places)) -> bool {
        let mut state = self.lock();
        let places = &mut state.chats.entry(chat.clone()).or_default().places;
        let before = places.clone();
        change(places);
        *places != before
    }

    /// Runs the workspace hook for the chat.
    pub fn workspace_moved(&self, chat: &ChatId) {
        if let Some(hook) = self.workspace_hook.get() {
            hook(chat);
        }
    }

    /// Holds a prompt for `permission.answer` (P2.4 A1, A2).
    fn open_ask(&self, chat: &ChatId, ask: OpenAsk) -> oneshot::Receiver<AnswerRequest> {
        let (tx, rx) = oneshot::channel();
        let mut state = self.lock();
        let rt = state.chats.entry(chat.clone()).or_default();
        let mut pending = PendingAsk {
            ask_id: ask.ask_id,
            always_allow: ask.always_allow,
            offers: ask.offers,
            mode: ask.mode,
            narrows_in_plan: ask.narrows_in_plan,
            tx: Some(tx),
        };
        pending.narrow(rt.mode.unwrap_or_default());
        rt.ask = Some(pending);
        rx
    }

    fn close_ask(&self, chat: &ChatId, ask_id: &str) {
        if let Some(rt) = self.lock().chats.get_mut(chat)
            && rt.ask.as_ref().is_some_and(|a| a.ask_id == ask_id)
        {
            rt.ask = None;
        }
    }

    /// The first valid answer takes the prompt's channel; later ones and unknown asks get `notPending`, an unoffered Always allow `notOffered` (P2.4 A3, N2).
    fn take_answer(
        &self,
        chat: &ChatId,
        ask_id: &str,
        answer: svapna_protocol::PermissionAnswer,
    ) -> Result<oneshot::Sender<AnswerRequest>, InvalidParamsReason> {
        let mut state = self.lock();
        let pending = state
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.ask.as_mut())
            .filter(|a| a.ask_id == ask_id && a.tx.is_some())
            .ok_or(InvalidParamsReason::NotPending)?;
        let offered = if pending.offers.is_empty() {
            match answer {
                svapna_protocol::PermissionAnswer::AlwaysAllow => pending.always_allow,
                svapna_protocol::PermissionAnswer::AllowForTask => false,
                _ => true,
            }
        } else {
            pending.offers.contains(&answer)
        };
        if !offered {
            return Err(InvalidParamsReason::NotOffered);
        }
        pending.tx.take().ok_or(InvalidParamsReason::NotPending)
    }

    /// Lets Mark done cancel the run's gate from now on (O3 M2).
    fn open_gate(&self, chat: &ChatId, claim: u64, cancel: Arc<CancelToken>) {
        if let Some(run) = self
            .lock()
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.run.as_mut())
            .filter(|r| r.claim == claim)
        {
            run.gate = Some(GateSlot { cancel, mark: None });
        }
    }

    /// Takes no more Mark done for the gate, and answers the one that came (O3 M2, M4).
    fn close_gate(&self, chat: &ChatId, claim: u64) -> Option<MarkDone> {
        self.lock()
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.run.as_mut())
            .filter(|r| r.claim == claim)
            .and_then(|run| run.gate.take())
            .and_then(|slot| slot.mark)
    }

    /// `task.markDone` during a gate run (O3 M2): cancels it, and the run is the user's close from here on; `None` when no gate can be cancelled.
    fn cancel_gate(
        &self,
        chat: &ChatId,
    ) -> Result<
        Option<oneshot::Receiver<Result<TaskActionResult, MarkDoneFault>>>,
        InvalidParamsReason,
    > {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let Some(run) = state.chats.get_mut(chat).and_then(|rt| rt.run.as_mut()) else {
            return Ok(None);
        };
        if run.stopping || run.cancel.is_cancelled() {
            return Ok(None);
        }
        let Some(slot) = run.gate.as_mut().filter(|s| s.mark.is_none()) else {
            return Ok(None);
        };
        let (reply, answer) = oneshot::channel();
        slot.mark = Some(MarkDone { reply });
        slot.cancel.cancel();
        run.close = true;
        Ok(Some(answer))
    }

    /// Claims the run for a Stop; false when it is the user's close, which only Quit stops (P2.5 Q10, O3 M2).
    fn claim_stop(&self, chat: &ChatId, claim: u64) -> bool {
        let mut state = self.lock();
        let quitting = state.shutting_down;
        if let Some(run) = state
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.run.as_mut())
            .filter(|r| r.claim == claim)
        {
            if run.close && !quitting {
                return false;
            }
            run.stopping = true;
        }
        true
    }

    /// The run stored its task's close, so only Quit stops it from here on (P2.5 AO1).
    fn closing(&self, chat: &ChatId, claim: u64) {
        let mut state = self.lock();
        if let Some(run) = state
            .chats
            .get_mut(chat)
            .and_then(|rt| rt.run.as_mut())
            .filter(|r| r.claim == claim)
        {
            run.close = true;
        }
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

    /// A claimed run's task, once known; `None` once its final record is stored (W1).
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
    pub(crate) fn write_lock(&self, chat: &ChatId) -> Arc<Mutex<()>> {
        Arc::clone(&self.lock().chats.entry(chat.clone()).or_default().write)
    }

    /// The chat's review lock, always taken before its write lock (O6 U1).
    fn review_lock(&self, chat: &ChatId) -> Arc<Mutex<()>> {
        Arc::clone(&self.lock().chats.entry(chat.clone()).or_default().review)
    }

    /// Claims a chat for a resume (R3); `from_queue` needs a queued resume, otherwise none may be queued.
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
            close: false,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::clone(&cancel),
            task_id,
        });
        Ok((claim, cancel))
    }

    /// Claims a chat for `task.*` (P2.5 X5): refused while anything holds the run lock; a queued resume is cancelled first, as `chat.send` does (P1.5 R5). The flag says whether one was.
    fn claim_task(
        &self,
        chat: &ChatId,
    ) -> Result<(u64, Arc<CancelToken>, bool), InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.run.is_some() {
            return Err(InvalidParamsReason::ChatBusy);
        }
        let resume_cancelled = rt.queued.take().is_some();
        if resume_cancelled {
            // Q22: the cancelled resume's pending messages are returned, as a Stop returns them.
            rt.queue.return_pending();
        }
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            close: true,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::clone(&cancel),
            task_id: None,
        });
        Ok((claim, cancel, resume_cancelled))
    }

    /// Claims a chat for `task.bringBack` (P2.8 H3): refused while a run, a task action or a queued resume holds it.
    fn claim_bring(&self, chat: &ChatId) -> Result<u64, InvalidParamsReason> {
        let mut state = self.lock();
        if state.shutting_down {
            return Err(InvalidParamsReason::ShuttingDown);
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.run.is_some() || rt.queued.is_some() {
            return Err(InvalidParamsReason::ChatBusy);
        }
        // O7 H8: an onboarding run waiting for its clone is dropped.
        if let Some(launch) = rt.launch.take() {
            launch.cancel();
        }
        rt.run = Some(RunRt {
            close: true,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::new(CancelToken::new()),
            task_id: None,
        });
        Ok(claim)
    }

    /// Whether a queued message is pending (P2.5 R1).
    fn has_pending(&self, chat: &ChatId) -> bool {
        self.lock()
            .chats
            .get(chat)
            .is_some_and(|rt| !rt.queue.pending.is_empty())
    }

    /// The chat's open-task flag, if known (P2.5 PR1).
    fn open_task_known(&self, chat: &ChatId) -> Option<bool> {
        self.lock().chats.get(chat).and_then(|rt| rt.open_task)
    }

    fn set_open_task(&self, chat: &ChatId, open: bool) {
        self.lock().chats.entry(chat.clone()).or_default().open_task = Some(open);
    }

    /// Claims a chat for `chat.delete`: refused while a run goes or a resume is queued (P2.2 X1).
    fn claim_delete(&self, chat: &ChatId) -> Result<u64, InvalidParamsReason> {
        let mut state = self.lock();
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.run.is_some() || rt.queued.is_some() {
            return Err(InvalidParamsReason::ChatBusy);
        }
        rt.run = Some(RunRt {
            close: false,
            deletes: true,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::new(CancelToken::new()),
            task_id: None,
        });
        Ok(claim)
    }

    /// Claims an unused chat for its delete by `conn`; `None` when anything goes on in it, a request for it waits or another connection has it open (UI-2 UC3).
    fn claim_unused(&self, chat: &ChatId, conn: u64) -> Option<u64> {
        let mut state = self.lock();
        if state.shutting_down {
            return None;
        }
        let claim = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        let open =
            rt.subs.iter().any(|s| s.conn != conn) || rt.maker.is_some_and(|maker| maker != conn);
        let busy = rt.run.is_some() || rt.queued.is_some() || rt.launch.is_some() || rt.waiting > 0;
        let queue = &rt.queue;
        let held = queue.unreadable || !queue.pending.is_empty() || !queue.returned.is_empty();
        if open || busy || held {
            return None;
        }
        rt.leaving = true;
        rt.wanted = false;
        rt.run = Some(RunRt {
            close: true,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::new(CancelToken::new()),
            task_id: None,
        });
        Some(claim)
    }

    /// Drops a deleted chat's runs, subscriptions and queue.
    fn forget(&self, chat: &ChatId) {
        self.pictures.forget(chat);
        if let Some(rt) = self.lock().chats.remove(chat) {
            for sub in &rt.subs {
                sub.outbox.purge(sub.id);
            }
        }
        self.runs_done.notify_waiters();
    }

    /// Queues a resume (R3).
    fn queue_resume(&self, chat: &ChatId, task_id: String) {
        self.lock().chats.entry(chat.clone()).or_default().queued = Some(task_id);
    }

    /// Releases a claim and returns its pending entries (P1.6 Q7); a claim already replaced by a newer run's is left alone.
    fn release(&self, chat: &ChatId, claim: u64) {
        let mut state = self.lock();
        if let Some(rt) = state.chats.get_mut(chat) {
            self.release_held(rt, claim);
        }
        drop(state);
        self.runs_done.notify_waiters();
    }

    fn release_held(&self, rt: &mut ChatRt, claim: u64) {
        if let Some(run) = rt.run.take_if(|r| r.claim == claim) {
            if !run.close {
                self.loop_ended();
            }
            rt.leaving = false;
            rt.ask = None;
            rt.queue.return_pending();
        }
    }

    /// `chat.cancel` (S1).
    fn cancel(&self, chat: &ChatId) -> Cancelled {
        let mut state = self.lock();
        let claim = state.next();
        let Some(rt) = state.chats.get_mut(chat) else {
            return Cancelled::NotRunning;
        };
        if let Some(run) = &rt.run {
            if run.close {
                return Cancelled::NotRunning;
            }
            return Cancelled::Running {
                claim: run.claim,
                cancel: Arc::clone(&run.cancel),
            };
        }
        if let Some(task_id) = rt.queued.take() {
            rt.run = Some(RunRt {
                close: false,
                deletes: false,
                stopping: false,
                gate: None,
                claim,
                cancel: Arc::new(CancelToken::new()),
                task_id: Some(task_id.clone()),
            });
            return Cancelled::Queued { claim, task_id };
        }
        if let Some(launch) = rt.launch.take() {
            launch.cancel();
            return Cancelled::Launch;
        }
        Cancelled::NotRunning
    }

    /// Holds an onboarding chat's run until its clone is ready (O7 G4); the token ends the wait.
    pub(crate) fn set_launch(&self, chat: &ChatId) -> Arc<CancelToken> {
        let token = Arc::new(CancelToken::new());
        self.lock().chats.entry(chat.clone()).or_default().launch = Some(Arc::clone(&token));
        token
    }

    /// Drops an onboarding chat's waiting run.
    fn take_launch(&self, chat: &ChatId) {
        if let Some(rt) = self.lock().chats.get_mut(chat) {
            rt.launch = None;
        }
    }

    /// Claims an onboarding chat for its run once its clone is ready (O7 G4); `None` when a Stop or delete dropped it, or Quit began.
    fn claim_launch(&self, chat: &ChatId) -> Option<(u64, Arc<CancelToken>)> {
        let mut state = self.lock();
        let claim = state.next();
        let shutting_down = state.shutting_down;
        let rt = state.chats.get_mut(chat)?;
        rt.launch.take()?;
        if shutting_down || rt.run.is_some() {
            return None;
        }
        let cancel = Arc::new(CancelToken::new());
        rt.run = Some(RunRt {
            close: false,
            deletes: false,
            stopping: false,
            gate: None,
            claim,
            cancel: Arc::clone(&cancel),
            task_id: None,
        });
        Some((claim, cancel))
    }

    /// Quit (T3): stops every running loop and returns every queued resume, with a claim, for its Stop records.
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
                    close: false,
                    deletes: false,
                    stopping: false,
                    gate: None,
                    claim,
                    cancel: Arc::new(CancelToken::new()),
                    task_id: Some(task_id.clone()),
                });
            }
            out.push((chat, claim, task_id));
        }
        (running, out)
    }

    /// Waits until the chat's lock is no longer held by a user's close or discard (P2.5 Q11), or by a delete (UI-2 UC3).
    async fn wait_close(&self, chat: &ChatId) {
        let is_held = |rt: &ChatRt| rt.is_going() || rt.run.as_ref().is_some_and(|r| r.close);
        self.wait_until(|| !self.lock().chats.get(chat).is_some_and(is_held))
            .await;
    }

    /// Waits until `is_over`, looked at again each time a chat's lock is released.
    pub async fn wait_until(&self, is_over: impl Fn() -> bool) {
        loop {
            let notified = self.runs_done.notified();
            let mut notified = std::pin::pin!(notified);
            notified.as_mut().enable();
            if is_over() {
                return;
            }
            notified.await;
        }
    }

    /// Whether a delete of the chat is under way, after which it may be gone.
    pub fn is_going(&self, chat: &ChatId) -> bool {
        self.lock().chats.get(chat).is_some_and(ChatRt::is_going)
    }

    /// Keeps a chat that is leaving as unused, if its record is still there by then, and from another such delete until the request is taken up.
    pub fn want(self: &Arc<Self>, chat: &ChatId) -> Wanted {
        if let Some(rt) = self.lock().chats.get_mut(chat) {
            rt.wanted = true;
            rt.waiting += 1;
        }
        Wanted {
            hub: Arc::clone(self),
            chat: chat.clone(),
        }
    }

    fn is_wanted(&self, chat: &ChatId) -> bool {
        self.lock().chats.get(chat).is_some_and(|rt| rt.wanted)
    }

    /// Waits until no ended run is in its review step, so the next daemon's start-up repair never runs beside one (O6 S1, R).
    pub async fn wait_reviews_done(&self) {
        loop {
            let notified = self.runs_done.notified();
            let mut notified = std::pin::pin!(notified);
            notified.as_mut().enable();
            if self.lock().reviewing == 0 {
                return;
            }
            notified.await;
        }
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

    /// Replaces the connection's subscription to the chat (P4); it replays until [`ChatHub::set_upto`]. `None` while the chat may be going (UI-2 UC3).
    fn subscribe(&self, chat: &ChatId, conn: u64, outbox: &Arc<Outbox>) -> Option<u64> {
        let mut state = self.lock();
        let id = state.next();
        let rt = state.chats.entry(chat.clone()).or_default();
        if rt.is_going() {
            rt.wanted = true;
            return None;
        }
        rt.maker.take_if(|maker| *maker == conn);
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
        Some(id)
    }

    /// Sets a replaying subscription's high-water mark, dropping buffered events up to it.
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

    /// Ends a replay: buffered live events follow, then the subscription is live; false when it is gone.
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
            rt.maker.take_if(|maker| *maker == conn);
            rt.subs.retain(|s| {
                let keep = s.conn != conn;
                if !keep {
                    s.outbox.purge(s.id);
                }
                keep
            });
        }
    }

    /// Subscribes the `chat.send` sender to the chat's events unless it already is (P4, P1.4 M4).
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
            rt.maker.take_if(|maker| *maker == conn);
            rt.subs.retain(|s| s.conn != conn);
        }
        drop(state);
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&conn);
    }

    /// Sends one stored event to the chat's subscriptions (P1, P2).
    pub fn publish_event(&self, chat_id: &ChatId, stored: &Appended, event: &ChatEvent) {
        self.publish_as(chat_id, stored, event, event);
    }

    /// Sends `payload` as event `seq`'s line while `event` keeps the run state; a line that can't be serialized is not sent (perf Z5.5).
    pub(crate) fn publish_as<E: Serialize + ?Sized>(
        &self,
        chat_id: &ChatId,
        stored: &Appended,
        event: &ChatEvent,
        payload: &E,
    ) {
        let seq = stored.seq;
        let line = event_line(chat_id, stored, payload);
        self.pictures.follow(chat_id, event);
        let mut state = self.lock();
        follow_gate(&mut state, chat_id, event);
        state
            .chats
            .entry(chat_id.clone())
            .or_default()
            .rest
            .follow(event);
        if let ChatEvent::TaskState { state: task, .. } = event {
            state.chats.entry(chat_id.clone()).or_default().open_task = Some(matches!(
                task,
                TaskRunState::Running | TaskRunState::Waiting | TaskRunState::Stopped
            ));
        }
        let Some(line) = line else {
            drop(state);
            warn_unsent(chat_id, seq, event);
            return;
        };
        if let Some(rt) = state.chats.get_mut(chat_id) {
            rt.subs.retain_mut(|sub| deliver(chat_id, sub, seq, &line));
        }
    }

    /// Sends an event that no record holds to the chat's subscriptions, with 0 in the place of its `seq` (b8 ST8).
    pub fn publish_unstored(&self, chat: &ChatId, event: &ChatEvent) {
        let unstored = Appended {
            seq: 0,
            stored_at: None,
        };
        let Some(line) = event_line(chat, &unstored, event) else {
            return;
        };
        if let Some(rt) = self.lock().chats.get_mut(chat) {
            rt.subs
                .retain_mut(|sub| deliver(chat, sub, u64::MAX, &line));
        }
    }
}

/// One run's sink: the chat is released once the final event is stored, before it is sent, so a client can send again at once.
struct RunSink {
    hub: Arc<ChatHub>,
    store: Arc<Store>,
    claim: u64,
    shared: Arc<Shared>,
    /// The task an onboarding run opens once it is `running`, for `cancelRequested` (O7 H5, H7).
    opens: Option<String>,
}

impl EventSink for RunSink {
    fn publish(&self, chat_id: &ChatId, stored: &Appended, event: &ChatEvent) {
        self.hub.publish_event(chat_id, stored, event);
    }

    fn finish(&self, chat_id: &ChatId) {
        self.hub.release(chat_id, self.claim);
    }

    fn run_ended(&self, chat_id: &ChatId, state: ChatState) {
        self.hub.end_run(chat_id, self.claim, state);
    }

    fn closing(&self, chat_id: &ChatId) {
        self.hub.closing(chat_id, self.claim);
    }

    fn write_lock(&self, chat_id: &ChatId) -> Option<Arc<Mutex<()>>> {
        Some(self.hub.write_lock(chat_id))
    }

    fn take_queued(&self, chat_id: &ChatId) -> Vec<QueueEntry> {
        self.hub.take_pending(chat_id)
    }

    fn has_queued(&self, chat_id: &ChatId) -> bool {
        self.hub.has_pending(chat_id)
    }

    fn workspace_changed(&self, chat_id: &ChatId, record: &WorkspaceRecord) {
        broadcast_workspace(&self.hub, chat_id, record);
    }

    fn restore_queued(&self, chat_id: &ChatId, entries: Vec<QueueEntry>) {
        let has_pictures = entries.iter().any(|entry| !entry.pictures.is_empty());
        self.hub.restore_pending(chat_id, entries);
        if has_pictures
            && !pictures::can_read_pictures(&self.shared, chat_id).unwrap_or(true)
            && self.hub.return_pictures(chat_id)
        {
            let (store, hub, chat) = (self.store.clone(), self.hub.clone(), chat_id.clone());
            tokio::task::spawn_blocking(move || persist_queue(&store, &hub, &chat));
        }
    }

    fn deleted_pictures(&self, chat_id: &ChatId) -> Vec<String> {
        self.hub.pictures.deleted(chat_id)
    }

    fn queue_delivered(&self, chat_id: &ChatId) {
        persist_queue(&self.store, &self.hub, chat_id);
    }

    fn state_changed(&self, chat_id: &ChatId, state: ChatState, last_seq: u64) {
        if state == ChatState::Running
            && let Some(task_id) = &self.opens
        {
            self.hub.set_run_task(chat_id, self.claim, task_id);
        }
        self.hub
            .broadcast_state(chat_id, state, last_seq, self.store.sidebar_fields(chat_id));
    }

    fn mode(&self, chat_id: &ChatId) -> ChatMode {
        self.hub.mode(chat_id)
    }

    fn open_ask(&self, chat_id: &ChatId, ask: OpenAsk) -> Option<oneshot::Receiver<AnswerRequest>> {
        Some(self.hub.open_ask(chat_id, ask))
    }

    fn close_ask(&self, chat_id: &ChatId, ask_id: &str) {
        self.hub.close_ask(chat_id, ask_id);
    }

    fn pending_ask_changed(&self, chat_id: &ChatId, pending: bool, last_seq: u64) {
        let _ = pending;
        self.hub.broadcast_state(
            chat_id,
            ChatState::Running,
            last_seq,
            self.store.sidebar_fields(chat_id),
        );
    }

    fn auto_degraded(&self, chat_id: &ChatId) -> Vec<AutoDegraded> {
        match self.store.chat_meta(chat_id) {
            Ok(meta) => crate::auto::causes_of(&self.shared, chat_id, &meta.project_id),
            Err(e) => {
                tracing::warn!(chat = %chat_id, error = %e, "the chat's meta could not be read; Auto acts like Ask");
                vec![AutoDegraded::NoClone]
            }
        }
    }

    fn open_gate(&self, chat_id: &ChatId, cancel: Arc<CancelToken>) {
        self.hub.open_gate(chat_id, self.claim, cancel);
    }

    fn close_gate(&self, chat_id: &ChatId) -> Option<MarkDone> {
        self.hub.close_gate(chat_id, self.claim)
    }

    fn mode_watch(&self, chat_id: &ChatId) -> Option<watch::Receiver<ChatMode>> {
        Some(self.hub.mode_watch(chat_id))
    }

    fn model_watch(&self, chat_id: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        Some(self.hub.model_watch(chat_id))
    }

    fn thinking_watch(&self, chat_id: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        Some(self.hub.thinking_watch(chat_id))
    }

    fn reasoning_from(&self, chat_id: &ChatId, task_id: &str) -> Option<usize> {
        let state = self.hub.lock();
        let (task, from) = state.chats.get(chat_id)?.reasoning_from.as_ref()?;
        (task == task_id).then_some(*from)
    }

    fn reasoning_refused(&self, chat_id: &ChatId, task_id: &str, before: usize) {
        let mut state = self.hub.lock();
        let rt = state.chats.entry(chat_id.clone()).or_default();
        rt.reasoning_from = Some((task_id.to_owned(), before));
    }

    fn are_notes_refused(&self, model: &str) -> bool {
        self.shared.models.are_notes_refused(model)
    }

    fn notes_refused(&self, model: &str) {
        self.shared.models.notes_refused(model);
    }

    fn has_key(&self, provider: ProviderId) -> bool {
        matches!(self.shared.services.provider.key(provider), Ok(Some(_)))
    }
}

/// Writes the chat's queue file from memory and tells every connection (P1.6 Q2, Q4); the caller holds the chat's write lock. Blocking.
fn persist_queue_held(store: &Store, hub: &ChatHub, chat: &ChatId) {
    let Some((params, queue)) = hub.queue_snapshot(chat) else {
        return;
    };
    if let Err(e) = store.write_queue(chat, &queue) {
        tracing::warn!(chat = %chat, error = %e, "the chat's queue could not be written");
    }
    let (key, line) = queue_line(chat, params);
    hub.broadcast(&key, method::CHAT_QUEUE_CHANGED, &line);
}

/// As [`persist_queue_held`], taking the chat's write lock. Blocking.
fn persist_queue(store: &Store, hub: &ChatHub, chat: &ChatId) {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    persist_queue_held(store, hub, chat);
}

/// The chat's queue file, damaged or newer ones set aside (P1.6 Q2); `None` when unreadable, so it stays unloaded and is never overwritten.
fn read_queue_or_set_aside(store: &Store, chat: &ChatId) -> Option<(ChatQueue, bool)> {
    match store.read_queue(chat) {
        Ok(queue) => Some((queue.unwrap_or_default(), false)),
        Err(e @ (StoreError::Damaged { .. } | StoreError::NewerFormat { .. })) => {
            tracing::warn!(chat = %chat, error = %e, "the chat's queue could not be read; it is set aside");
            if let Err(e) = store.set_queue_aside(chat) {
                tracing::warn!(chat = %chat, error = %e, "the damaged queue could not be set aside");
                return None;
            }
            Some((ChatQueue::default(), true))
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the chat's queue could not be read");
            None
        }
    }
}

/// Every queue id of the queue.
fn queue_ids(queue: &ChatQueue) -> HashSet<String> {
    queue
        .pending
        .iter()
        .chain(&queue.returned)
        .map(|e| e.queue_id.clone())
        .collect()
}

/// The queue id of a user message record whose id is in `ids`.
fn recorded_queue_id(record: &Map<String, Value>, ids: &HashSet<String>) -> Option<String> {
    if record.get("type").and_then(Value::as_str) != Some(USER_MESSAGE_TYPE) {
        return None;
    }
    record
        .get(QUEUE_ID_FIELD)
        .and_then(Value::as_str)
        .filter(|q| ids.contains(*q))
        .map(str::to_owned)
}

/// Drops entries already recorded (P1.6 Q3); true when any was.
fn drop_recorded(queue: &mut ChatQueue, recorded: &HashSet<String>) -> bool {
    let before = queue.pending.len() + queue.returned.len();
    queue.pending.retain(|e| !recorded.contains(&e.queue_id));
    queue.returned.retain(|e| !recorded.contains(&e.queue_id));
    before != queue.pending.len() + queue.returned.len()
}

/// Reads, reconciles and installs a chat's queue if it is not loaded yet (P1.6 Q2, Q3).
pub async fn ensure_queue(shared: &Shared, chat: &ChatId) -> Result<(), ChatError> {
    if shared.chats.queue_loaded(chat) {
        return Ok(());
    }
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = chat.clone();
    blocking(move || -> Result<(), StoreError> {
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if hub.queue_loaded(&target) {
            return Ok(());
        }
        let Some((mut queue, unreadable)) = read_queue_or_set_aside(&store, &target) else {
            return Err(StoreError::Locked {
                file: svapna_store::layout::queue_path(store.root(), &target),
            });
        };
        let ids = queue_ids(&queue);
        if !ids.is_empty() {
            let mut recorded = HashSet::new();
            store.scan_messages(&target, |record| {
                if let Some(id) = recorded_queue_id(&record, &ids) {
                    recorded.insert(id);
                }
                ControlFlow::Continue(())
            })?;
            if drop_recorded(&mut queue, &recorded) {
                store.write_queue(&target, &queue)?;
            }
        }
        hub.install_queue(&target, queue, unreadable);
        Ok(())
    })
    .await?
    .map_err(ChatError::from)
}

/// The queue's line and its outbox key; a line with a notice has its own key, so a later one never replaces it.
fn queue_line(chat: &ChatId, params: ChatQueueChangedParams) -> (String, String) {
    let mut key = queue_key(chat);
    if params.notice.is_some() {
        key.push_str(":notice");
    }
    let params = serde_json::to_value(params).ok();
    (key, notification_line(method::CHAT_QUEUE_CHANGED, params))
}

/// Sends a new subscriber the chat's queue, if it is loaded (P1.6 Q4); the write lock keeps it in order with the changes. Blocking.
fn send_queue(hub: &ChatHub, chat: &ChatId, sub: u64, outbox: &Outbox) {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if !hub.sub_alive(chat, sub) {
        return;
    }
    if let Some((params, _)) = hub.queue_snapshot(chat) {
        let (key, line) = queue_line(chat, params);
        let _ = outbox.push_latest(key, method::CHAT_QUEUE_CHANGED, line);
    }
}

/// Appends and sends events under the chat's write lock (P2, W1). Blocking.
fn append_and_publish(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    events: Vec<ChatEvent>,
) -> Result<(), StoreError> {
    append_events(store, hub, chat, events, true)
}

/// Appends and publishes `events`; a start-up repair passes `activity: false` so the chat keeps its place (sidebar T2).
fn append_events(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    events: Vec<ChatEvent>,
    activity: bool,
) -> Result<(), StoreError> {
    let events = events.into_iter().map(|event| (event, Map::new()));
    append_records(store, hub, chat, events, activity)
}

/// As [`append_events`], each event with its stored-only fields.
fn append_records(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    events: impl IntoIterator<Item = (ChatEvent, Map<String, Value>)>,
    activity: bool,
) -> Result<(), StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let mut moved = None;
    let waited_for = hub.waits_for(chat);
    for (event, stored_only) in events {
        let body = records::record_body(&event, stored_only);
        let stored = if activity {
            store.append_message_quiet(chat, &body)?
        } else {
            store.append_repair_quiet(chat, &body)?
        };
        let is_card = hub.follow_review(chat, &event);
        hub.publish_event(chat, &stored, &event);
        if is_card || hub.waits_for(chat) != waited_for {
            moved = Some(stored.seq);
        }
    }
    if let Some(seq) = moved {
        match store.chat_meta(chat) {
            Ok(meta) => {
                hub.broadcast_state(chat, meta.state, seq, store.sidebar_fields(chat));
            }
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "the chat's state could not be sent for what it waits for");
            }
        }
    }
    Ok(())
}

/// Stores a `/remember` in its chat, on the disk itself before it returns, sends it out, and gives the chat's latest task (V2.5 D9 M1). Blocking.
/// # Errors
/// As for [`Store::append_message`]; then the chat hasn't got it.
pub fn store_remembered(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    item: &NodeId,
    spans: &[UserMessageSpan],
) -> Result<(Appended, Option<String>), StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let task = store.last_task_mark(chat)?.map(|(task, _)| task);
    let event = ChatEvent::Remembered {
        item_id: item.to_string(),
        spans: spans.to_vec(),
    };
    let task_field = task
        .iter()
        .map(|task| (records::REMEMBERED_TASK_FIELD.to_owned(), json!(task)));
    let body = records::record_body(&event, task_field.collect());
    let stored = store.append_message_flushed(chat, &body)?;
    hub.publish_event(chat, &stored, &event);
    Ok((stored, task))
}

/// The `/remember` a record holds; `None` for one svapna didn't write.
fn remembered_in(
    chat: &ChatId,
    project: &ProjectId,
    record: &Map<String, Value>,
) -> Option<Remembered> {
    let Some(ChatEvent::Remembered { item_id, spans }) = records::event_of_record(record) else {
        return None;
    };
    let task = record.get(records::REMEMBERED_TASK_FIELD);
    Some(Remembered {
        chat: chat.clone(),
        project: project.clone(),
        seq: records::seq_of_record(record)?,
        at: records::stored_at_of_record(record)?,
        task: task.and_then(Value::as_str).map(str::to_owned),
        item: NodeId::parse(&item_id)?,
        spans,
    })
}

/// Every `/remember` of a chat, in order. Blocking.
/// # Errors
/// The chat can't be read.
pub fn all_remembered(store: &Store, chat: &ChatId) -> Result<Vec<Remembered>, StoreError> {
    let project = store.chat_meta(chat)?.project_id;
    let mut said = Vec::new();
    store.scan_messages(chat, |record| {
        said.extend(remembered_in(chat, &project, &record));
        ControlFlow::Continue(())
    })?;
    Ok(said)
}

/// Releases a chat's claim when dropped, a panic included.
struct Release {
    hub: Arc<ChatHub>,
    chat: ChatId,
    claim: u64,
}

impl Release {
    fn of(shared: &Shared, chat: &ChatId, claim: u64) -> Self {
        Self {
            hub: Arc::clone(&shared.chats),
            chat: chat.clone(),
            claim,
        }
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        self.hub.release(&self.chat, self.claim);
    }
}

/// Why a chat method failed, for the connection to answer.
#[derive(Debug)]
pub enum ChatError {
    /// -32602 with no reason: malformed params, or a `chatId` that is not a lowercase UUID (H33, H40).
    InvalidParams,
    /// -32602 with a reason.
    Reason(InvalidParamsReason),
    /// -32602 `seqAhead` with the chat's last seq (P3).
    SeqAhead(u64),
    /// A store failure: -32010 or -32603.
    Store(StoreError),
    /// -32602 with a reason and more of its data (V2.5 D9 M5).
    Data(Box<InvalidParamsData>),
    /// -32602 with a reason and `data.message` (P2.5 C5, X5).
    Failed(InvalidParamsReason, String),
    /// -32602 `branchChanged`, with where the folder is now (catch-up M2).
    BranchChanged(BranchAt),
    /// -32602 `invalidConfig`, with `data.field` when one field is at fault (O1 W5).
    InvalidConfig(Option<String>),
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

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ChatError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| ChatError::Internal)
}

/// The `chatId` of a request (H33, H40).
pub fn chat_id_param(params: Option<&Value>) -> Result<ChatId, ChatError> {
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

/// A chat's meta on the wire (M3), with its mode and whether a prompt is pending (P2.4 M2, A2).
#[must_use]
pub fn chat_info(meta: &ChatMeta, hub: &ChatHub, models: &ModelBook) -> ChatInfo {
    let model = models.of_chat(meta, hub);
    let pending = hub.pending_ask_info(&meta.chat_id);
    let (pending_review_id, pending_review_mode) = hub.pending_review_info(&meta.chat_id).unzip();
    ChatInfo {
        chat_id: meta.chat_id.as_str().to_owned(),
        project_id: meta.project_id.as_str().to_owned(),
        folder: meta.folder.clone(),
        kind: meta.kind,
        state: wire_state(meta.state),
        created_at: meta.created_at.clone(),
        last_seq: meta.last_seq,
        workspace_state: None,
        mode: hub.mode(&meta.chat_id),
        pending_ask: hub.pending_ask(&meta.chat_id),
        open_task: hub.open_task_known(&meta.chat_id).unwrap_or(false),
        title: meta.shown_title().map(str::to_owned),
        last_activity_at: meta.last_activity_at.clone(),
        project_path: None,
        auto_notice_version: None,
        auto_degraded: Vec::new(),
        pending_ask_id: pending.as_ref().map(|(id, _)| id.clone()),
        pending_ask_mode: pending.map(|(_, mode)| mode),
        pending_review_id,
        pending_review_mode,
        pending_gate_card_id: hub.pending_gate(&meta.chat_id),
        provider: model.as_deref().map(provider_of),
        model,
        start_model: models.unlisted_start(meta),
        thinking_pick: hub.thinking(&meta.chat_id),
        waits_for: hub.waits_for(&meta.chat_id),
    }
}

/// The Auto fields of a chat's info: its project's acknowledged notice and its degraded causes, remembered as shown (A3 M8, D3). Blocking.
fn fill_auto(shared: &Shared, info: &mut ChatInfo, meta: &ChatMeta) {
    info.auto_notice_version = shared.auto.acknowledged(&meta.project_id);
    info.auto_degraded = crate::auto::shown_causes(shared, &meta.chat_id, &meta.project_id);
}

/// Where the chat's project was last seen (sidebar T3), looked up once per project for a whole `chat.list`. Blocking.
fn project_path(
    store: &Store,
    seen: &mut std::collections::HashMap<ProjectId, Option<String>>,
    project: &ProjectId,
) -> Option<String> {
    seen.entry(project.clone())
        .or_insert_with(|| store.load_project(project).ok().map(|p| p.last_known_path))
        .clone()
}

/// Whether the chat has an open task by its stored records (P2.5 O1, O3), as a new message's turn finds it. Blocking.
fn has_open_task(store: &Store, chat: &ChatId) -> Result<bool, StoreError> {
    let mark = store.last_task_mark(chat)?;
    let mark = mark.map(|(task_id, state)| TaskMark { task_id, state });
    let tasks = store.read_tasks(chat)?;
    let ready = task::ready_clone(store.read_workspace(chat)?.as_ref()).is_some();
    Ok(task::open_task(mark.as_ref(), &tasks, ready).is_some())
}

/// Whether the chat has an open task (P2.5 PR1), from the store's last task mark once, with no transcript read, then kept from its `taskState` events. Blocking.
fn open_task_flag(store: &Store, hub: &ChatHub, chat: &ChatId) -> bool {
    if let Some(open) = hub.open_task_known(chat) {
        return open;
    }
    match has_open_task(store, chat) {
        Ok(open) => {
            hub.set_open_task(chat, open);
            open
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the chat's open task could not be read");
            false
        }
    }
}

/// `chat.list` (M3); a chat whose files cannot be read is left out with a diagnostics warning.
pub async fn list(shared: &Arc<Shared>) -> Result<Value, ChatError> {
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.workspaces);
    let chat_hub = Arc::clone(&shared.chats);
    let task_shared = Arc::clone(shared);
    let (chats, shell, models) = blocking(move || -> Result<_, StoreError> {
        // First, so that no chat is listed with causes from before the shell was found (A3 D3).
        let shell = shell_name(&crate::conn::shell_of(&task_shared));
        let mut out = Vec::new();
        let mut seen = std::collections::HashMap::new();
        for id in store.list_chats()? {
            if chat_hub.is_creating(&id) {
                continue;
            }
            match store.chat_meta(&id) {
                Ok(meta) => {
                    let mut info = chat_info(&meta, &chat_hub, &task_shared.models);
                    info.project_path = project_path(&store, &mut seen, &meta.project_id);
                    info.workspace_state = workspaces::state_of(&hub, &store, &id);
                    info.open_task = open_task_flag(&store, &chat_hub, &id);
                    fill_auto(&task_shared, &mut info, &meta);
                    out.push(info);
                }
                Err(e) => {
                    tracing::warn!(chat = %id, error = %e, "a chat was left out of chat.list");
                }
            }
        }
        Ok((out, shell, task_shared.dreams.job_models()))
    })
    .await?
    .map_err(ChatError::Store)?;
    let used = chats
        .iter()
        .flat_map(|chat| [chat.model.as_deref(), chat.start_model.as_deref()]);
    let used: Vec<&str> = used.flatten().collect();
    let thinking = thinking_of(used.iter().copied());
    let reads_pictures = |model: &&str| shared.services.provider.capabilities(model).images;
    let all: BTreeSet<&str> = OFFERED_MODELS.into_iter().chain(used).collect();
    let picture_models = all.into_iter().filter(reads_pictures);
    let picture_models = picture_models.map(str::to_owned).collect();
    serde_json::to_value(ChatListResult {
        chats,
        thinking: Some(thinking),
        auto_availability: Some(shared.auto.availability()),
        shell,
        models: Some(models),
        picture_models,
    })
    .map_err(|_| ChatError::Internal)
}

/// The shell as `chat.list` names it (O7 P2); `None` when neither Git Bash nor PowerShell was found.
fn shell_name(shell: &svapna_agent::shell::Shell) -> Option<ShellName> {
    if shell.git_bash.is_some() {
        Some(ShellName::GitBash)
    } else {
        (!shell.path.as_os_str().is_empty()).then_some(ShellName::Powershell)
    }
}

/// `chat.get` (M3): the meta plus every stored event, stored-only fields removed (M6, G1, H13).
pub async fn get(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    shared.chats.check_created(&id)?;
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.workspaces);
    let chat_hub = Arc::clone(&shared.chats);
    let task_shared = Arc::clone(shared);
    let (loaded, workspace_state, open_task, project_path, auto) = blocking(move || {
        store.load_chat(&id).map(|loaded| {
            let path = project_path(
                &store,
                &mut std::collections::HashMap::new(),
                &loaded.meta.project_id,
            );
            let mut auto = chat_info(&loaded.meta, &chat_hub, &task_shared.models);
            fill_auto(&task_shared, &mut auto, &loaded.meta);
            (
                loaded,
                workspaces::state_of(&hub, &store, &id),
                open_task_flag(&store, &chat_hub, &id),
                path,
                auto,
            )
        })
    })
    .await??;
    let events = loaded
        .messages
        .iter()
        .filter_map(|record| {
            Some(StoredChatEvent {
                seq: records::seq_of_record(record)?,
                event: records::event_of_record(record)?,
                stored_at: records::stored_at_of_record(record),
            })
        })
        .collect();
    let mut chat = chat_info(&loaded.meta, &shared.chats, &shared.models);
    chat.workspace_state = workspace_state;
    chat.open_task = open_task;
    chat.project_path = project_path;
    chat.auto_notice_version = auto.auto_notice_version;
    chat.auto_degraded = auto.auto_degraded;
    let pictures_held = shared.chats.pictures.held(&loaded.meta.chat_id);
    let result = ChatGetResult {
        chat,
        events,
        pictures_held,
    };
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// What a run needs that `chat.send` and a resume each find.
struct RunPlan {
    claim: u64,
    cancel: Arc<CancelToken>,
    task_id: String,
    history: ChatHistory,
    folder: PathBuf,
    project_id: ProjectId,
    resume: Option<ResumeCause>,
    /// The Memory section of a task that opened just now (M3 PN8).
    memory: Option<String>,
}

/// A run's settings from the config, on the chat's model.
fn run_settings(config: &svapna_store::Config, model: Option<String>) -> RunSettings {
    RunSettings {
        model,
        layer1_retries: config.layer1_retries(),
        budgets: config.context_budgets(),
        history_tokens: config.history_tokens().clone(),
    }
}

/// O7 G4, G5: starts an onboarding chat's clone, then its one run once the clone is ready; the project's slot is freed when that ends or is dropped.
pub(crate) fn launch_onboarding(shared: &Arc<Shared>, meta: &ChatMeta, wait: Arc<CancelToken>) {
    workspaces::start(shared, &meta.chat_id, &meta.folder, 0);
    let shared = Arc::clone(shared);
    let chat = meta.chat_id.clone();
    let project = meta.project_id.clone();
    let folder = PathBuf::from(&meta.folder);
    tokio::spawn(async move {
        run_onboarding(&shared, &chat, &project, folder, &wait).await;
        shared.onboarding.free(&chat);
    });
}

/// O7 G4: a clone that isn't ready, or a Stop or delete while it is made, starts no run; a launch that fails after it stores H10's record.
async fn run_onboarding(
    shared: &Arc<Shared>,
    chat: &ChatId,
    project: &ProjectId,
    folder: PathBuf,
    wait: &CancelToken,
) {
    workspaces::wait_prepared(shared, chat, wait).await;
    if wait.is_cancelled() {
        return;
    }
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    let ready = blocking(move || {
        task::ready_clone(store.read_workspace(&target).ok().flatten().as_ref()).is_some()
    })
    .await
    .unwrap_or(false);
    if !ready {
        shared.chats.take_launch(chat);
        return;
    }
    let Some((claim, cancel)) = shared.chats.claim_launch(chat) else {
        return;
    };
    let release = Release {
        hub: Arc::clone(&shared.chats),
        chat: chat.clone(),
        claim,
    };
    let inputs = {
        let shared = Arc::clone(shared);
        let chat = chat.clone();
        let project = project.clone();
        let folder = folder.clone();
        blocking(move || {
            Ok::<_, StoreError>((
                workspaces::run_workspace(&shared.store, &chat, &project, &folder),
                workspaces::run_services(&shared, &chat),
                read_history(&shared.store, &chat)?,
                give_model(&shared, &chat)?,
            ))
        })
        .await
    };
    let (Ok(prompt), Ok(Ok((workspace, services, history, model)))) = (onboarding_prompt(), inputs)
    else {
        let store = Arc::clone(&shared.store);
        let hub = Arc::clone(&shared.chats);
        let target = chat.clone();
        let stored = blocking(move || {
            store_unstarted(
                &store,
                &hub,
                &target,
                StopReason::OnboardingLimit,
                svapna_agent::copy::ONBOARDING_NOT_STARTED,
            )
        })
        .await;
        if let Ok(Err(e)) = stored {
            tracing::warn!(chat = %chat, error = %e, "the onboarding run's not-started record could not be stored");
        }
        return;
    };
    let task_id = new_task_id();
    let sink = Arc::new(RunSink {
        hub: Arc::clone(&shared.chats),
        store: Arc::clone(&shared.store),
        claim,
        shared: Arc::clone(shared),
        opens: Some(task_id.clone()),
    });
    let run = TaskRun {
        store: Arc::clone(&shared.store),
        provider: Arc::new(shared.services.provider.clone()),
        sink,
        clock: Arc::clone(&shared.services.clock),
        chat_id: chat.clone(),
        task_id,
        mode: RunMode::Onboarding {
            prompt_version: prompt.version,
        },
        folder,
        home: shared.home.clone(),
        global_excludes: shared.services.global_excludes.clone(),
        system_prompt: prompt.text.to_owned(),
        settings: run_settings(&shared.config, model),
        history,
        cancel,
        resume: None,
        tool_hook: shared.services.tool_hook.clone(),
        workspace,
        services,
        memory: RunMemory::default(),
    };
    let end = run_task(run).await;
    tracing::info!(chat = %chat, outcome = ?end.outcome, "onboarding run ended");
    drop(release);
}

/// O7 H7, H10: an onboarding run that never started gets one `error` with no task, and the chat is `stopped`. Blocking.
fn store_unstarted(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    kind: StopReason,
    message: &str,
) -> Result<(), StoreError> {
    let event = ChatEvent::Error {
        kind,
        message: message.to_owned(),
        auth: None,
        declined: None,
    };
    append_and_publish(store, hub, chat, vec![event])?;
    store.set_chat_state(chat, ChatState::Stopped)?;
    hub.broadcast_state(
        chat,
        ChatState::Stopped,
        store.last_seq(chat)?,
        store.sidebar_fields(chat),
    );
    Ok(())
}

/// Starts the run in the background; the chat is released at its final event or when it ends without one, then [`after_run`] follows (P1.6 Q5).
fn launch(shared: &Arc<Shared>, chat: ChatId, plan: RunPlan) {
    let hub = Arc::clone(&shared.chats);
    let Ok(prompt) = system_prompt() else {
        hub.release(&chat, plan.claim);
        return;
    };
    let wait_cancel = Arc::clone(&plan.cancel);
    let wait_folder = plan.folder.to_string_lossy().into_owned();
    let sink = Arc::new(RunSink {
        hub: Arc::clone(&hub),
        store: Arc::clone(&shared.store),
        claim: plan.claim,
        shared: Arc::clone(shared),
        opens: None,
    });
    let release = Release {
        hub,
        chat,
        claim: plan.claim,
    };
    let shared = Arc::clone(shared);
    let run_task_id = plan.task_id.clone();
    tokio::spawn(async move {
        // P2.2 W1, N2: a run waits for the chat's clone; a Stop ends the wait and the run stops at once.
        workspaces::ensure_for_run(&shared, &release.chat, &wait_folder, &wait_cancel).await;
        // P2.4 T5, N1: the run works in the workspace as it stands once the clone is made.
        let inputs = {
            let shared = Arc::clone(&shared);
            let chat = release.chat.clone();
            let project = plan.project_id.clone();
            let folder = plan.folder.clone();
            let task_id = plan.task_id.clone();
            blocking(move || {
                // P2.5 O2: once the clone is ready, the task's start commit is recorded before its first tool call.
                if let Err(e) = task::ensure_start_commit(&shared.store, &chat, &task_id) {
                    tracing::warn!(chat = %chat, error = %e, "the task's start commit could not be recorded");
                }
                (
                    workspaces::run_workspace(&shared.store, &chat, &project, &folder),
                    workspaces::run_services(&shared, &chat),
                    give_model(&shared, &chat),
                )
            })
            .await
        };
        let Ok((workspace, services, Ok(model))) = inputs else {
            tracing::error!(chat = %release.chat, "the run's workspace or model could not be read");
            return;
        };
        let lender = Arc::clone(&shared);
        let run = TaskRun {
            store: Arc::clone(&shared.store),
            provider: Arc::new(shared.services.provider.clone()),
            sink,
            clock: Arc::clone(&shared.services.clock),
            chat_id: release.chat.clone(),
            task_id: plan.task_id,
            mode: RunMode::Chat,
            folder: plan.folder,
            home: shared.home.clone(),
            global_excludes: shared.services.global_excludes.clone(),
            system_prompt: prompt.text.to_owned(),
            settings: run_settings(&shared.config, model),
            history: plan.history,
            cancel: plan.cancel,
            resume: plan.resume,
            tool_hook: shared.services.tool_hook.clone(),
            workspace,
            services,
            memory: RunMemory {
                source: Some(Arc::new(move || lender.lend_memory())),
                opened: plan.memory,
            },
        };
        let end = run_task(run).await;
        tracing::info!(chat = %release.chat, outcome = ?end.outcome, "agent run ended");
        let chat = release.chat.clone();
        let reviewing =
            (end.outcome == RunOutcome::Finished).then(|| Reviewing::new(&shared.chats));
        drop(release);
        if let Some(reviewing) = reviewing {
            // P2.8 B1, O6 S1: a task `finish_task` closed is reviewed, then brought back or held, right after its commit point.
            let shared = Arc::clone(&shared);
            let target = chat.clone();
            let _ = blocking(move || {
                let _reviewing = reviewing;
                let services = workspaces::review_services(&shared);
                review_closed(
                    &services,
                    &shared.store,
                    &shared.chats,
                    &target,
                    &run_task_id,
                );
            })
            .await;
        }
        after_run(&shared, &chat).await;
    });
}

/// P2.8: brings back as `trigger` says, then stores and sends its event. Blocking.
fn bring_back_stored(
    env: &svapna_agent::workspace::WorkspaceEnv,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    trigger: BringTrigger<'_>,
    choices: &[BringBackChoice],
) -> Result<BringOutcome, BringError> {
    let outcome = bring_back_with(env, store, chat, trigger, choices)?;
    let events = outcome.events();
    if !events.is_empty() {
        append_and_publish(store, hub, chat, events)?;
    }
    seen_by_bring_back(store, hub, chat, &outcome)?;
    if matches!(&outcome, BringOutcome::Held(held) if held.reason == BringBackHeldReason::ApplyFailed)
        && let Some(record) = store.read_workspace(chat)?
        && record.state == svapna_protocol::WorkspaceState::Damaged
    {
        broadcast_workspace(hub, chat, &record);
    }
    Ok(outcome)
}

/// Stores and sends a review card (O6 S4). Blocking.
fn store_card(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    card: NewCard,
    activity: bool,
) -> Result<(), StoreError> {
    let stored_only = card.stored_only();
    append_records(store, hub, chat, [(card.event, stored_only)], activity)
}

/// The review step right after a task closed as done (O6 S1 to S4), its failure logged: the task's work stays in the clone. Blocking.
fn review_closed(
    services: &ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    task_id: &str,
) {
    let lock = hub.review_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let step = review::closed(services, store, chat, task_id, hub.mode(chat)).and_then(|next| {
        match next {
            Closed::Nothing => {}
            Closed::Bring => {
                let trigger = BringTrigger::Closed(task_id);
                bring_back_stored(&services.env, store, hub, chat, trigger, &[])?;
            }
            Closed::Card(card) => store_card(store, hub, chat, *card, true)?,
        }
        Ok(())
    });
    match step {
        Ok(()) | Err(BringError::ReadOnly) => {}
        Err(BringError::Workspace(e)) => {
            if let WorkspaceError::Damaged { record, .. } = &e {
                broadcast_workspace(hub, chat, record);
            }
            tracing::warn!(chat = %chat, error = %e, "the finished task could not be brought back");
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the finished task could not be brought back");
        }
    }
}

/// One chat's review records completed after a crash (O6 R2, R1, R3): the missing answer events, the bring-backs answered but never begun, then a card that was never stored. Blocking.
fn repair_reviews(
    env: &svapna_agent::workspace::WorkspaceEnv,
    services: &impl Fn() -> ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
) -> Result<(), BringError> {
    append_events(
        store,
        hub,
        chat,
        review::missing_answers(store, chat)?,
        false,
    )?;
    for answer in review::unfinished_answers(store, chat)? {
        let trigger = BringTrigger::Answered {
            task_ids: &answer.task_ids,
            consented_risky_paths: &answer.risky_paths,
        };
        let events = bring_back_unasked(env, store, chat, trigger)?.events();
        append_events(store, hub, chat, events, false)?;
    }
    if let Some(card) = review::missing_card(services, store, chat, hub.mode(chat))? {
        store_card(store, hub, chat, *card, false)?;
    }
    Ok(())
}

/// At daemon start (P2.8 W5): each chat's interrupted write finished or put back, its reviews repaired (O6 R), the events of records stored without one, then the backups' 30 days. Blocking.
pub fn repair_bring_backs(
    env: &svapna_agent::workspace::WorkspaceEnv,
    services: impl Fn() -> ReviewServices,
    store: &Store,
    hub: &ChatHub,
) {
    let Ok(chats) = store.list_chats() else {
        return;
    };
    for chat in chats {
        if let Err(e) = svapna_agent::workspace::repair_bring_back(env, store, &chat) {
            tracing::warn!(chat = %chat, error = %e, "an interrupted bring-back could not be repaired");
        }
        if let Err(e) = take_in::repair(env, store, hub, &chat, false) {
            tracing::warn!(chat = %chat, error = %e, "changes from the folder could not be finished being taken in");
        }
        if let Err(e) = repair_reviews(env, &services, store, hub, &chat) {
            tracing::warn!(chat = %chat, error = %e, "the chat's reviews could not be repaired");
        }
        let stored = svapna_agent::workspace::missing_events(store, &chat)
            .and_then(|events| append_events(store, hub, &chat, events, false));
        if let Err(e) = stored {
            tracing::warn!(chat = %chat, error = %e, "a bring-back event could not be stored");
        }
    }
    svapna_agent::workspace::sweep_backups(store);
}

/// After a run (P1.6 Q5, Q7): returned entries are written, and pending ones left at a `waiting` end become the next turn.
async fn after_run(shared: &Arc<Shared>, chat: &ChatId) {
    let hub = Arc::clone(&shared.chats);
    if hub.take_queue_dirty(chat) {
        let store = Arc::clone(&shared.store);
        let persist_hub = Arc::clone(&hub);
        let target = chat.clone();
        let _ = blocking(move || persist_queue(&store, &persist_hub, &target)).await;
    }
    if let Some((claim, cancel, queued)) = hub.take_next_turn(chat)
        && let Err(e) = start_send(shared, chat.clone(), claim, cancel, queued).await
    {
        tracing::warn!(chat = %chat, error = ?e, "the queued next turn did not start");
    }
}

/// An accepted `chat.send` or `chat.queue`: its answer, and the run to start once the answer is sent (G3).
pub struct Accepted {
    /// The answer.
    pub result: Value,
    run: Option<(ChatId, RunPlan)>,
}

impl Accepted {
    /// Starts the loop in the background, if there is one; the `userMessage` events were queued before the answer was written (G3).
    pub fn launch(self, shared: &Arc<Shared>) {
        if let Some((chat, plan)) = self.run {
            launch(shared, chat, plan);
        }
    }
}

/// The message a send-like turn came with; `queue_id` for a `chat.queue` (P1.6 Q3).
struct Outgoing {
    queue_id: Option<String>,
    spans: Vec<UserMessageSpan>,
    pictures: Option<Claimed>,
}

impl Outgoing {
    fn pictures(&self) -> &[ChatPicture] {
        self.pictures.as_ref().map_or(&[], Claimed::pictures)
    }
}

/// What a send-like turn stored before answering.
struct Stored {
    seq: u64,
    task_id: String,
    history: ChatHistory,
    folder: PathBuf,
    project_id: ProjectId,
    /// The Memory section of the task it opened, `None` when it continued one (M3 PN8).
    memory: Option<String>,
}

/// The chat's model; one that has none gets its first here, as soon as there is a key (Claude C3 M1). Blocking.
fn give_model(shared: &Shared, chat: &ChatId) -> Result<Option<String>, StoreError> {
    let (store, hub, models) = (&shared.store, &shared.chats, &shared.models);
    let meta = store.chat_meta(chat)?;
    if let Some(model) = models.of_chat(&meta, hub) {
        return Ok(Some(model));
    }
    let Some(model) = models.for_new_chat(store, hub) else {
        return Ok(None);
    };
    store.set_start_model(chat, &model)?;
    let mut state = hub.lock();
    state.chats.entry(chat.clone()).or_default().first_model = Some(model.clone());
    drop(state);
    Ok(Some(model))
}

/// What repairs `chat`, by its own model (Claude C3 M5). Blocking.
fn repair_settings(
    shared: &Shared,
    chat: &ChatId,
    prompt_version: u32,
) -> Result<RepairSettings, StoreError> {
    let model = shared
        .models
        .of_chat(&shared.store.chat_meta(chat)?, &shared.chats);
    Ok(RepairSettings {
        model,
        prompt_version,
    })
}

/// Streams a chat's records into a history (one read, never the whole file at once).
fn read_history(store: &Store, chat: &ChatId) -> Result<ChatHistory, StoreError> {
    let mut history = ChatHistory::new();
    store.scan_messages(chat, |record| {
        history.apply(&record);
        ControlFlow::Continue(())
    })?;
    Ok(history)
}

/// The chat id and the validated spans of a send-like request: unknown chat first, then the message (M2, H38).
async fn checked_message(
    shared: &Shared,
    params: Option<&Value>,
    field: &str,
) -> Result<(ChatId, Vec<UserMessageSpan>), ChatError> {
    let id = chat_id_param(params)?;
    shared.chats.check_created(&id)?;
    let store = Arc::clone(&shared.store);
    let check_id = id.clone();
    not_onboarding(&blocking(move || store.chat_meta(&check_id)).await??)?;
    let message = params
        .and_then(|p| p.get(field))
        .cloned()
        .unwrap_or(Value::Null);
    let spans = user_message_from_wire(&message)
        .map_err(|_| ChatError::Reason(InvalidParamsReason::InvalidMessage))?;
    Ok((id, spans))
}

/// Stores a send-like turn under a claim; `None` when it had nothing to store. On failure the claim is released and the entries still pending are returned.
async fn store_turn(
    shared: &Arc<Shared>,
    chat: &ChatId,
    claim: u64,
    cancel: Arc<CancelToken>,
    queued: Vec<String>,
    own: Option<Outgoing>,
    opening: Opening,
) -> Result<Option<(Stored, RunPlan)>, ChatError> {
    let hub = Arc::clone(&shared.chats);
    let fail = |e: ChatError| {
        give_up(shared, chat, claim);
        e
    };
    let prompt = system_prompt().map_err(|e| {
        tracing::error!(error = %e, "the system prompt could not be parsed");
        fail(ChatError::Internal)
    })?;
    let store = Arc::clone(&shared.store);
    let model_shared = Arc::clone(shared);
    let version = prompt.version;
    let target = chat.clone();
    let send_hub = Arc::clone(&hub);
    let configs = Arc::clone(&shared.project_configs);
    let stop = Arc::clone(&cancel);
    let stored = blocking(move || {
        give_model(&model_shared, &target)?;
        let settings = repair_settings(&model_shared, &target, version)?;
        // O3 W3: read before the chat's write lock, since a change it finds is stored on open tasks.
        let config = configs.view(&store.chat_meta(&target)?.project_id);
        let sending = Sending {
            queued,
            own,
            stop,
            config_fields: gate::start_fields(config.hash.as_deref(), config.state),
            opening,
        };
        store_send(&store, &send_hub, &target, claim, &sending, &settings)
    })
    .await;
    let stored = match stored {
        Ok(Ok(Some(stored))) => stored,
        Ok(Ok(None)) => return Ok(None),
        Ok(Err(e)) => return Err(fail(e.into())),
        Err(e) => return Err(fail(e)),
    };
    let plan = RunPlan {
        claim,
        cancel,
        task_id: stored.task_id.clone(),
        history: stored.history.clone(),
        folder: stored.folder.clone(),
        project_id: stored.project_id.clone(),
        resume: None,
        memory: stored.memory.clone(),
    };
    Ok(Some((stored, plan)))
}

/// Ends a turn that stored nothing: its claim released, and the entries still pending returned.
fn give_up(shared: &Shared, chat: &ChatId, claim: u64) {
    let hub = Arc::clone(&shared.chats);
    hub.release(chat, claim);
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    tokio::task::spawn_blocking(move || persist_queue(&store, &hub, &target));
}

/// What `chat.send` and `chat.queue` came to.
pub enum Sent {
    /// Its answer.
    Accepted(Box<Accepted>),
    /// It opens a task, which waits for memory before anything is stored (M3 PN4).
    Opens(Box<Turn>),
}

/// A claimed send-like turn with nothing stored yet.
pub struct Turn {
    chat: ChatId,
    claim: u64,
    cancel: Arc<CancelToken>,
    /// The ids of the entries pending when it was claimed.
    queued: Vec<String>,
    /// The message it came with; `None` for a turn of queued entries alone.
    own: Option<Outgoing>,
    /// The project of the task it opens.
    opens_in: Option<ProjectId>,
    /// The id of the task it opens.
    task_id: String,
    memory: Option<OpenedMemory>,
    /// Why it stores nothing: a Stop, or a private copy or record that failed (catch-up R2).
    refused: Option<ChatError>,
}

impl Turn {
    fn new(
        chat: ChatId,
        claim: u64,
        cancel: Arc<CancelToken>,
        queued: Vec<String>,
        own: Option<Outgoing>,
    ) -> Self {
        Self {
            chat,
            claim,
            cancel,
            queued,
            own,
            opens_in: None,
            task_id: new_task_id(),
            memory: None,
            refused: None,
        }
    }

    /// Stores the turn at once when it continues a task (M3 PN1).
    async fn begin(mut self, shared: &Arc<Shared>) -> Result<Sent, ChatError> {
        let store = Arc::clone(&shared.store);
        let chat = self.chat.clone();
        let opens_in = blocking(move || {
            let opens = !has_open_task(&store, &chat).unwrap_or(false);
            opens.then(|| store.chat_meta(&chat).ok()).flatten()
        });
        self.opens_in = opens_in.await.ok().flatten().map(|meta| meta.project_id);
        if self.opens_in.is_some() {
            Ok(Sent::Opens(Box::new(self)))
        } else {
            let accepted = self.store(shared).await?;
            Ok(Sent::Accepted(Box::new(accepted)))
        }
    }

    /// Reads what the task it opens starts with, and takes in what changed in the folder meanwhile (catch-up W1); a Stop or a time limit ends both waits (M3 PN4, catch-up W2).
    pub async fn prepare(mut self: Box<Self>, shared: &Arc<Shared>) -> Box<Self> {
        if let Some(project) = self.opens_in.take() {
            tokio::select! {
                () = shared.pending.compared() => {}
                () = self.cancel.cancelled() => {}
            }
            let budget = shared.config.context_budgets().root_profile;
            let lent = shared.lend_memory();
            let (memory, taken) = tokio::join!(
                memory::open_task(lent, project, budget, &self.cancel),
                take_in(shared, &self.chat, &self.task_id, &self.cancel),
            );
            self.memory = Some(memory);
            self.refused = taken.err();
        }
        self
    }

    /// Stores the turn; its run starts with [`Accepted::launch`], and one with nothing to store has no run and no answer.
    pub async fn store(self, shared: &Arc<Shared>) -> Result<Accepted, ChatError> {
        let Self {
            chat,
            claim,
            cancel,
            queued,
            own,
            memory,
            task_id,
            refused,
            ..
        } = self;
        if let Some(e) = refused {
            give_up(shared, &chat, claim);
            return Err(e);
        }
        let queue_id = own.as_ref().and_then(|m| m.queue_id.clone());
        let opening = Opening { task_id, memory };
        let stored = store_turn(shared, &chat, claim, cancel, queued, own, opening).await?;
        let Some((stored, plan)) = stored else {
            return Ok(Accepted {
                result: Value::Null,
                run: None,
            });
        };
        let result = match queue_id {
            Some(queue_id) => serde_json::to_value(ChatQueueResult {
                queue_id,
                delivered: true,
            }),
            None => serde_json::to_value(ChatSendResult {
                seq: stored.seq,
                task_id: stored.task_id,
            }),
        };
        let Ok(result) = result else {
            shared.chats.release(&chat, claim);
            return Err(ChatError::Internal);
        };
        Ok(Accepted {
            result,
            run: Some((chat, plan)),
        })
    }
}

/// Stores the turn of the pending entries and starts its run (a queued next turn, P1.6 Q5).
async fn start_send(
    shared: &Arc<Shared>,
    chat: ChatId,
    claim: u64,
    cancel: Arc<CancelToken>,
    queued: Vec<String>,
) -> Result<(), ChatError> {
    let turn = Turn::new(chat, claim, cancel, queued, None);
    let accepted = match turn.begin(shared).await? {
        Sent::Accepted(accepted) => *accepted,
        Sent::Opens(turn) => turn.prepare(shared).await.store(shared).await?,
    };
    accepted.launch(shared);
    Ok(())
}

/// `chat.send` (M2, R7, S23, T1, F4, H7, H33; P1.5 M2, R2, R5, T2; P1.6 Q8): validates, stores the message after any pending ones, and subscribes the connection.
pub async fn send(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<Sent, ChatError> {
    let (id, spans) = checked_message(shared, params, "message").await?;
    ensure_queue(shared, &id).await?;
    let pictures = pictures::claim(shared, conn, &id, pictures::ids_of(params)?).await?;
    let hub = Arc::clone(&shared.chats);
    let mut wanted = None;
    let (claim, cancel, queued) = loop {
        if let Some(claimed) = hub.claim_send(&id).map_err(ChatError::Reason)? {
            break claimed;
        }
        wanted.get_or_insert_with(|| hub.want(&id));
        hub.wait_close(&id).await;
        known(shared, &id).await?;
    };
    drop(wanted);
    hub.ensure_live(&id, conn, outbox);
    let own = Outgoing {
        queue_id: None,
        spans,
        pictures,
    };
    Turn::new(id, claim, cancel, queued, Some(own))
        .begin(shared)
        .await
}

/// `chat.queue` (P1.6 Q1): queued while a run is going, otherwise delivered at once as `chat.send` would.
pub async fn queue(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<Sent, ChatError> {
    let (id, spans) = checked_message(shared, params, "spans").await?;
    ensure_queue(shared, &id).await?;
    let pictures = pictures::claim(shared, conn, &id, pictures::ids_of(params)?).await?;
    let queue_id = new_message_id();
    let hub = Arc::clone(&shared.chats);
    let entry = QueueEntry {
        queue_id: queue_id.clone(),
        spans,
        pictures: pictures
            .as_ref()
            .map_or_else(Vec::new, |pictures| pictures.pictures().to_vec()),
    };
    let mut outcome = hub
        .queue_or_claim(&id, entry.clone())
        .map_err(ChatError::Reason)?;
    let mut wanted = None;
    while matches!(outcome, QueueOrClaim::Closing) {
        wanted.get_or_insert_with(|| hub.want(&id));
        hub.wait_close(&id).await;
        known(shared, &id).await?;
        outcome = hub
            .queue_or_claim(&id, entry.clone())
            .map_err(ChatError::Reason)?;
    }
    drop(wanted);
    match outcome {
        QueueOrClaim::Closing => Err(ChatError::Internal),
        QueueOrClaim::Queued => {
            let (own, target) = (Arc::clone(shared), id.clone());
            blocking(move || {
                if let Some(pictures) = &pictures {
                    pictures.queued();
                }
                let lock = own.chats.write_lock(&target);
                let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
                // b8 MG8: the model may have been switched since the pictures were checked.
                if pictures.is_some() && !pictures::can_read_pictures(&own, &target).unwrap_or(true)
                {
                    own.chats.return_pictures(&target);
                }
                persist_queue_held(&own.store, &own.chats, &target);
            })
            .await?;
            let result = serde_json::to_value(ChatQueueResult {
                queue_id,
                delivered: false,
            })
            .map_err(|_| ChatError::Internal)?;
            Ok(Sent::Accepted(Box::new(Accepted { result, run: None })))
        }
        QueueOrClaim::Claimed {
            claim,
            cancel,
            queued,
        } => {
            hub.ensure_live(&id, conn, outbox);
            let own = Outgoing {
                queue_id: Some(queue_id),
                spans: entry.spans,
                pictures,
            };
            Turn::new(id, claim, cancel, queued, Some(own))
                .begin(shared)
                .await
        }
    }
}

/// `chat.unqueue` (P1.6 Q1, Q7): removes a pending or returned entry and answers its spans and pictures, which the window holds from now on (b8 ST5).
pub async fn unqueue(
    shared: &Arc<Shared>,
    conn: u64,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    let queue_id = params
        .and_then(|p| p.get("queueId"))
        .and_then(Value::as_str)
        .ok_or(ChatError::InvalidParams)?
        .to_owned();
    known(shared, &id).await?;
    ensure_queue(shared, &id).await?;
    let own = Arc::clone(shared);
    let target = id.clone();
    let entry = blocking(move || {
        let hub = &own.chats;
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = hub.unqueue(&target, &queue_id)?;
        persist_queue_held(&own.store, hub, &target);
        pictures::taken_back(&own, conn, &target, &entry.pictures);
        Some(entry)
    })
    .await?
    .ok_or(ChatError::Reason(InvalidParamsReason::NotQueued))?;
    serde_json::to_value(ChatUnqueueResult {
        spans: entry.spans,
        pictures: entry.pictures,
    })
    .map_err(|_| ChatError::Internal)
}

/// `chat.toolResult` (P1.6 I5): the stored model copy of the `toolResult` at `seq`, by a streamed scan.
pub async fn tool_result(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    let seq = params
        .and_then(|p| p.get("seq"))
        .and_then(Value::as_u64)
        .filter(|s| *s > 0)
        .ok_or(ChatError::InvalidParams)?;
    let with_kept = params.and_then(|p| p.get("withKept")) == Some(&Value::Bool(true));
    known(shared, &id).await?;
    let store = Arc::clone(&shared.store);
    let found = blocking(
        move || -> Result<Option<ChatToolResultResult>, StoreError> {
            let mut found = None;
            store.scan_messages(&id, |record| match records::seq_of_record(&record) {
                Some(s) if s == seq => {
                    if record.get("type").and_then(Value::as_str) == Some("toolResult") {
                        found = Some(record);
                    }
                    ControlFlow::Break(())
                }
                Some(s) if s > seq => ControlFlow::Break(()),
                _ => ControlFlow::Continue(()),
            })?;
            let Some(mut record) = found else {
                return Ok(None);
            };
            let is_outside = record.contains_key(records::OUTSIDE_FIELD);
            let call = record.get("callId").and_then(Value::as_str);
            let outside = match call.filter(|_| is_outside) {
                Some(call) => Some(result_of(&store.read_log(&id)?, call, with_kept)),
                None => None,
            };
            let model_copy = record.remove(records::MODEL_COPY_FIELD);
            Ok(Some(ChatToolResultResult {
                model_copy: model_copy.unwrap_or(Value::Null),
                outside,
            }))
        },
    )
    .await??;
    let found = found.ok_or(ChatError::Reason(InvalidParamsReason::NotToolResult))?;
    serde_json::to_value(found).map_err(|_| ChatError::Internal)
}

/// What a send-like turn stores.
struct Sending {
    /// The ids of the entries pending when the turn was claimed.
    queued: Vec<String>,
    /// The message it came with, stored after those entries (P1.6 Q8).
    own: Option<Outgoing>,
    /// The turn's Stop signal.
    stop: Arc<CancelToken>,
    /// The config as a task it opens starts with it (O3 W3).
    config_fields: Map<String, Value>,
    /// The task it opens, if it opens one.
    opening: Opening,
}

/// The task a turn may open.
struct Opening {
    task_id: String,
    /// What it starts with of memory; `None` when no answer was asked for (M3 PN1).
    memory: Option<OpenedMemory>,
}

/// The blocking part of a send-like turn, under the chat's write lock; `None` when it had nothing to store, and a failure puts the chat's state back.
fn store_send(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    claim: u64,
    sending: &Sending,
    settings: &RepairSettings,
) -> Result<Option<Stored>, StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let stopped = sending.stop.is_cancelled();
    let pending = hub.turn_entries(chat, claim, stopped, sending.own.is_some(), &sending.queued);
    if hub.take_queue_dirty(chat) {
        persist_queue_held(store, hub, chat);
    }
    let Some(pending) = pending else {
        return Ok(None);
    };
    let before = store.chat_meta(chat)?.state;
    let stored = store_send_held(store, hub, chat, claim, sending, &pending, settings);
    if stored.is_err()
        && let Err(e) = store.hold_chat_state(chat, before)
    {
        tracing::warn!(chat = %chat, error = %e, "the chat's state could not be put back");
    }
    stored.map(Some)
}

/// Repair, the user messages, the task record (R2, T1, F4, H7, G3, W14, P1.5 M2, P1.6 Q3, Q6); the caller holds the write lock.
fn store_send_held(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    claim: u64,
    sending: &Sending,
    pending: &[QueueEntry],
    settings: &RepairSettings,
) -> Result<Stored, StoreError> {
    let meta = store.chat_meta(chat)?;
    let mut history = read_history(store, chat)?;
    for (stored, event) in repair_history(store, chat, &mut history, settings)? {
        hub.publish_event(chat, &stored, &event);
    }
    // P1.5 M2: running before the user message; meta.json follows the run's `taskState running` (W14).
    store.hold_chat_state(chat, ChatState::Running)?;
    let now = rfc3339_utc(store.clock().now());
    let tasks = store.read_tasks(chat)?;
    let workspace = store.read_workspace(chat)?;
    let ready = task::ready_clone(workspace.as_ref()).cloned();
    if ready.is_none() {
        end_legacy_tasks(store, chat, &tasks, &now)?;
    }
    // P2.5 O1: while a task is open, every new message continues it.
    let continued = task::open_task(history.last_task(), &tasks, ready.is_some());
    if let Some(open) = &continued
        && ready.is_some()
    {
        // Q16: an open task with no start commit in a ready clone gets one first and stays open.
        task::ensure_start_commit(store, chat, open)?;
    }
    let task_id = continued
        .clone()
        .unwrap_or_else(|| sending.opening.task_id.clone());
    hub.set_run_task(chat, claim, &task_id);
    if let Some(card) = pending_card(&history) {
        // O3 E9: a message answers the card.
        let answer = GateCardAnswer::KeepWorking;
        answer_card(store, hub, chat, &mut history, &card, answer)?;
    }
    let queued = pending.iter();
    let queued = queued.map(|e| (Some(&e.queue_id), &e.spans, &e.pictures[..]));
    let own = sending.own.iter();
    let own = own.map(|m| (m.queue_id.as_ref(), &m.spans, m.pictures()));
    let mut seqs = Vec::with_capacity(pending.len() + 1);
    for (queue_id, spans, pictures) in queued.chain(own) {
        let message_id = new_message_id();
        let stored = store.record_queued_user_message(
            chat,
            &message_id,
            queue_id.map(String::as_str),
            spans,
            pictures,
        )?;
        let user_event = ChatEvent::UserMessage {
            message_id,
            spans: spans.clone(),
            pictures: pictures.to_vec(),
        };
        let mut stored_only = Map::new();
        if let Some(q) = queue_id {
            // P1.6 Q3: recorded, so a failure from here on never returns it.
            let _ = hub.unqueue(chat, q);
            stored_only.insert(QUEUE_ID_FIELD.to_owned(), Value::String(q.clone()));
        }
        let mut body = records::record_body(&user_event, stored_only);
        body.insert("seq".to_owned(), Value::from(stored.seq));
        history.apply(&body);
        hub.publish_event(chat, &stored, &user_event);
        seqs.push(stored.seq);
    }
    // P1.6 C14: the first message is the run start; C7: the chat is running from it.
    let request_seq = seqs.first().copied().unwrap_or(0);
    hub.broadcast_state(
        chat,
        ChatState::Running,
        request_seq,
        store.sidebar_fields(chat),
    );
    // P1.6 C12: only delivering pending entries changes the queue file.
    if !pending.is_empty() {
        persist_queue_held(store, hub, chat);
    }
    let memory = if continued.is_some() {
        store.append_task(chat, &continued_record(&task_id, request_seq, &now))?;
        None
    } else {
        let mut record = task_record(
            &task_id,
            &now,
            request_seq,
            settings.prompt_version,
            settings.model.as_deref(),
        );
        let model = settings.model.as_deref();
        let level = model.and_then(|model| level_of(model, hub.thinking(chat).as_deref()));
        record.insert(records::THINKING_FIELD.to_owned(), json!(level));
        record.extend(sending.config_fields.clone());
        // O2: the open record holds the start commit when the clone is ready now.
        if let Some(ready) = &ready {
            let start = task::next_start_commit(&tasks, ready.start_base());
            record.insert(
                svapna_agent::workspace::TASK_START_COMMIT_FIELD.to_owned(),
                start.map_or(Value::Null, Value::String),
            );
        }
        let section = append_opened(store, chat, &task_id, record, sending, &history, &tasks)?;
        Some(section)
    };
    Ok(Stored {
        seq: seqs.last().copied().unwrap_or(0),
        task_id,
        history,
        folder: PathBuf::from(&meta.folder),
        project_id: meta.project_id.clone(),
        memory,
    })
}

/// O3: in a chat with no clone, Phase 1's open tasks end and the message opens a new task.
fn end_legacy_tasks(
    store: &Store,
    chat: &ChatId,
    tasks: &[Map<String, Value>],
    now: &str,
) -> Result<(), StoreError> {
    let legacy = task::legacy_open_tasks(tasks);
    if legacy.is_empty() {
        return Ok(());
    }
    let last = store.last_seq(chat)?;
    for (ended, last_seq) in task::legacy_last_seqs(tasks, &legacy, last) {
        store.append_task(
            chat,
            &task::ended_record(&ended, now, task::ENDED_LEGACY, last_seq),
        )?;
    }
    Ok(())
}

/// Stores a new task's open record with its memory, and gives its Memory section (M3 PN1, PN6).
fn append_opened(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    mut record: Map<String, Value>,
    sending: &Sending,
    history: &ChatHistory,
    earlier: &[Map<String, Value>],
) -> Result<String, StoreError> {
    let opened = sending.opening.memory.clone();
    let mut opened = opened.unwrap_or_else(|| StartMemory::not_ready().into());
    // M3 TD1: a chat whose earlier task was offered the memory tools and called one keeps them.
    opened.start.offered |= history.memory().called_when_offered(earlier);
    opened.start.record_in(&mut record);
    store.append_task(chat, &record)?;
    opened.start.log(chat, task_id);
    Ok(opened.section)
}

/// Stores and sends one event with its stored-only fields, and applies it to the history; the caller holds the write lock.
fn append_applied(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    history: &mut ChatHistory,
    event: &ChatEvent,
    stored_only: Map<String, Value>,
) -> Result<u64, StoreError> {
    let mut body = records::record_body(event, stored_only);
    let stored = store.append_message_quiet(chat, &body)?;
    hub.publish_event(chat, &stored, event);
    body.insert("seq".to_owned(), Value::from(stored.seq));
    history.apply(&body);
    Ok(stored.seq)
}

/// `gateCardAnswered` (O3 P4), stored with its time; the caller holds the write lock.
fn answer_card(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    history: &mut ChatHistory,
    card: &str,
    answer: GateCardAnswer,
) -> Result<u64, StoreError> {
    let at = rfc3339_utc(store.clock().now());
    let event = ChatEvent::GateCardAnswered {
        card_id: card.to_owned(),
        answer,
    };
    append_applied(
        store,
        hub,
        chat,
        history,
        &event,
        gate::answered_fields(&at),
    )
}

/// A Stop with no loop running (S1, T3, W3): `error userStopped`, then `taskState stopped userStopped`.
fn queued_stop_events(task_id: &str) -> Vec<ChatEvent> {
    vec![
        ChatEvent::Error {
            kind: StopReason::UserStopped,
            message: USER_STOPPED.to_owned(),
            auth: None,
            declined: None,
        },
        ChatEvent::TaskState {
            task_id: task_id.to_owned(),
            state: TaskRunState::Stopped,
            reason: Some(StopReason::UserStopped),
        },
    ]
}

/// Stops a cancelled queued resume: its records sent, the chat `stopped` (W14), then its claim released.
async fn stop_queued(shared: &Shared, chat: &ChatId, claim: u64, task_id: String) {
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = chat.clone();
    let stored = blocking(move || {
        append_and_publish(&store, &hub, &target, queued_stop_events(&task_id))?;
        store.set_chat_state(&target, ChatState::Stopped)?;
        hub.broadcast_state(
            &target,
            ChatState::Stopped,
            store.last_seq(&target)?,
            store.sidebar_fields(&target),
        );
        Ok::<(), StoreError>(())
    })
    .await;
    if let Ok(Err(e)) = stored {
        tracing::warn!(chat = %chat, error = %e, "a queued resume's Stop could not be stored");
    }
    shared.chats.release(chat, claim);
    if shared.chats.take_queue_dirty(chat) {
        let store = Arc::clone(&shared.store);
        let hub = Arc::clone(&shared.chats);
        let target = chat.clone();
        let _ = blocking(move || persist_queue(&store, &hub, &target)).await;
    }
}

/// Stores `cancelRequested`, then signals Stop (S1, W1); false when the run already stored its final record.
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
    // Decided under the write lock where the run stores its final record, so a Stop is accepted only before it (B2).
    let accepted = blocking(move || -> Result<bool, StoreError> {
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(task_id) = hub.run_task(&target, claim) else {
            return Ok(false);
        };
        if !hub.claim_stop(&target, claim) {
            return Ok(false);
        }
        if signal.is_cancelled() {
            // A second cancel while the Stop finishes (W10).
            return Ok(true);
        }
        if let Some(task_id) = task_id {
            let event = ChatEvent::CancelRequested { task_id };
            let stored =
                store.append_message_quiet(&target, &records::record_body(&event, Map::new()))?;
            hub.publish_event(&target, &stored, &event);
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
pub async fn known(shared: &Shared, chat: &ChatId) -> Result<(), ChatError> {
    shared.chats.check_created(chat)?;
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    blocking(move || store.chat_meta(&target)).await??;
    Ok(())
}

/// O7 H3 to H5: an onboarding chat takes no message, mode change, task action or bring-back.
fn not_onboarding(meta: &ChatMeta) -> Result<(), ChatError> {
    if meta.kind == ChatKind::Onboarding {
        return Err(ChatError::Reason(InvalidParamsReason::OnboardingChat));
    }
    Ok(())
}

/// As [`known`], giving the chat's kind.
async fn chat_kind(shared: &Shared, chat: &ChatId) -> Result<ChatKind, ChatError> {
    shared.chats.check_created(chat)?;
    let store = Arc::clone(&shared.store);
    let target = chat.clone();
    Ok(blocking(move || store.chat_meta(&target)).await??.kind)
}

/// As [`known`], refusing an onboarding chat (O7 H3 to H5).
pub async fn known_plain(shared: &Shared, chat: &ChatId) -> Result<(), ChatError> {
    if chat_kind(shared, chat).await? == ChatKind::Onboarding {
        return Err(ChatError::Reason(InvalidParamsReason::OnboardingChat));
    }
    Ok(())
}

/// `chat.cancel` (S1, W1, W10): the Stop is made durable, then answered; the loop stops by itself (S2), and a running install is stopped, with or without a run (O2 R1).
pub async fn cancel(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    known(shared, &id).await?;
    let run_stopped = match shared.chats.cancel(&id) {
        Cancelled::Running { claim, cancel } => stop_running(shared, &id, claim, &cancel).await,
        Cancelled::Queued { claim, task_id } => {
            stop_queued(shared, &id, claim, task_id).await;
            true
        }
        Cancelled::Launch => {
            let store = Arc::clone(&shared.store);
            let hub = Arc::clone(&shared.chats);
            let target = id.clone();
            let stored = blocking(move || {
                store_unstarted(&store, &hub, &target, StopReason::UserStopped, USER_STOPPED)
            })
            .await;
            shared.onboarding.free(&id);
            stored??;
            true
        }
        Cancelled::NotRunning => false,
    };
    let install_stopped = shared.workspaces.stop_install(&id);
    if !run_stopped && !install_stopped {
        return Err(ChatError::Reason(InvalidParamsReason::NotRunning));
    }
    serde_json::to_value(ChatCancelResult {}).map_err(|_| ChatError::Internal)
}

/// Quit (T3, W1, W17): stops everything as `chat.cancel` does and waits for the loops' final events.
pub async fn stop_all_for_quit(shared: &Shared) {
    let (running, queued) = shared.chats.stop_everything();
    // At most QUIT_STOP_WAIT (P1.1 L3, W17); a loop not done by then is repaired as a user Stop at the next start.
    let work = async {
        // One quick append per Stop; the loops then finish in parallel.
        for (chat, claim, cancel) in &running {
            let _ = stop_running(shared, chat, *claim, cancel).await;
        }
        for (chat, claim, task) in queued {
            stop_queued(shared, &chat, claim, task).await;
        }
        shared.chats.wait_runs_done(QUIT_STOP_WAIT).await;
        // A loop is released under the write lock just before its final send, so taking the lock waits for that send.
        let hub = Arc::clone(&shared.chats);
        let store = Arc::clone(&shared.store);
        let chats: Vec<ChatId> = running.iter().map(|(chat, _, _)| chat.clone()).collect();
        let _ = blocking(move || {
            for chat in chats {
                let lock = hub.write_lock(&chat);
                drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
                // P1.6 Q7, P1.5 W17: Quit writes and sends the returned queue itself, whether or not the run's own after-run task claimed the dirty mark first, so it is stored and sent before the pipes close.
                let _ = hub.take_queue_dirty(&chat);
                persist_queue(&store, &hub, &chat);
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

/// The longest Quit waits for the loops' Stop records (P1.1 L3, W17).
pub const QUIT_STOP_WAIT: Duration = Duration::from_secs(2);

/// A replay to start once the `chat.subscribe` answer is sent (P1).
pub struct Replay {
    chat: ChatId,
    sub: u64,
    after: u64,
    upto: u64,
    outbox: Arc<Outbox>,
    /// The chat's workspace, sent once right after the answer (P2.2 S2).
    workspace_line: Option<String>,
}

/// `chat.subscribe` (P1 to P4): registers the subscription and answers the last seq; the replay starts after.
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
    ensure_queue(shared, &id).await?;
    let hub = &shared.chats;
    let mut wanted = None;
    let sub = loop {
        if let Some(sub) = hub.subscribe(&id, conn, outbox) {
            break sub;
        }
        wanted.get_or_insert_with(|| hub.want(&id));
        hub.wait_close(&id).await;
        known(shared, &id).await?;
    };
    drop(wanted);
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
    let result = ChatSubscribeResult {
        last_seq: last,
        pictures_held: hub.pictures.held(&id),
    };
    let result = serde_json::to_value(result).map_err(|_| ChatError::Internal)?;
    let line_hub = Arc::clone(&shared.workspaces);
    let line_store = Arc::clone(&shared.store);
    let line_chat = id.clone();
    let places = hub.places(&id);
    let step_hub = Arc::clone(hub);
    let workspace_line = blocking(move || {
        let line = workspaces::current_line(&line_hub, &line_store, &line_chat, places);
        step_hub.opening_step(&line_chat);
        line
    })
    .await
    .ok()
    .flatten();
    Ok((
        result,
        Replay {
            chat: id,
            sub,
            after,
            upto: last,
            outbox: Arc::clone(outbox),
            workspace_line,
        },
    ))
}

impl Replay {
    /// Streams stored events `after < seq <= upto` as the outbox drains, then goes live (P1, P5); runs as its own task.
    pub fn start(self, shared: &Shared) {
        let store = Arc::clone(&shared.store);
        let hub = Arc::clone(&shared.chats);
        if let Some(line) = &self.workspace_line
            && hub.sub_alive(&self.chat, self.sub)
        {
            let _ = self.outbox.push_unless_queued(
                workspaces::workspace_key(&self.chat),
                method::CHAT_WORKSPACE,
                line.clone(),
            );
        }
        tokio::spawn(async move {
            let Self {
                chat,
                sub,
                after,
                upto,
                outbox,
                workspace_line: _,
            } = self;
            let (queue_hub, queue_chat) = (Arc::clone(&hub), chat.clone());
            let queue_outbox = Arc::clone(&outbox);
            let _ = blocking(move || {
                send_queue(&queue_hub, &queue_chat, sub, &queue_outbox);
            })
            .await;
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
                        let stored = Appended {
                            seq,
                            stored_at: records::stored_at_of_record(&record),
                        };
                        let Some(event) = records::event_of_record_owned(record) else {
                            return ControlFlow::Continue(());
                        };
                        let Some(line) = event_line(&scan_chat, &stored, &event) else {
                            warn_unsent(&scan_chat, seq, &event);
                            return ControlFlow::Continue(());
                        };
                        if tx.blocking_send(line).is_err() {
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

/// Starts a resume (R3, W4, W21, P1.6 I8): claims the chat, checks the records and launches the loop, which stores `resumed`, `taskState running` and the harness note, then calls the model.
async fn start_resume(
    shared: &Arc<Shared>,
    chat: &ChatId,
    from_queue: bool,
) -> Result<String, ChatError> {
    let hub = Arc::clone(&shared.chats);
    let (claim, cancel) = hub
        .claim_resume(chat, from_queue)
        .map_err(ChatError::Reason)?;
    let store = Arc::clone(&shared.store);
    let model_shared = Arc::clone(shared);
    let target = chat.clone();
    let loaded = blocking(
        move || -> Result<Option<(ChatHistory, PathBuf, ProjectId, ResumeCause)>, ChatError> {
            let meta = store.chat_meta(&target)?;
            // O7 H6: an onboarding run is never resumed.
            if meta.kind == ChatKind::Onboarding {
                return Ok(None);
            }
            let history = read_history(&store, &target)?;
            let first = model_shared.models.first_of(&meta);
            let Some(cause) = history.tail().resume_cause(first.as_deref()) else {
                return Ok(None);
            };
            if from_queue && cause != ResumeCause::Restart {
                return Ok(None);
            }
            let model = model_shared.models.of_chat(&meta, &model_shared.chats);
            if model.is_some_and(|model| !history.declines().may_go_on(&model)) {
                return Err(ChatError::Reason(InvalidParamsReason::Declined));
            }
            // P1.5 M2: running before `resumed`; meta.json follows the run's `taskState running` (W14).
            store.hold_chat_state(&target, ChatState::Running)?;
            Ok(Some((
                history,
                PathBuf::from(&meta.folder),
                meta.project_id.clone(),
                cause,
            )))
        },
    )
    .await;
    let (history, folder, project_id, cause) = match loaded {
        Ok(Ok(Some(found))) => found,
        Ok(Ok(None)) => {
            hub.release(chat, claim);
            return Err(ChatError::Reason(InvalidParamsReason::NotResumable));
        }
        Ok(Err(e)) | Err(e) => {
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
            project_id,
            resume: Some(cause),
            memory: None,
        },
    );
    Ok(task_id)
}

/// `chat.resume` (R3, W9, P1.6 I8, Claude C4 S5): after a restart stop (a second cut-off included), a provider-error stop, or on another model a stop of the user's or for length, when not running or queued.
pub async fn resume(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    // O7 H6: refused before any claim, so a waiting onboarding run is never displaced.
    if chat_kind(shared, &id).await? == ChatKind::Onboarding {
        return Err(ChatError::Reason(InvalidParamsReason::NotResumable));
    }
    let task_id = start_resume(shared, &id, false).await?;
    serde_json::to_value(ChatResumeResult { task_id }).map_err(|_| ChatError::Internal)
}

/// One chat after its start-up repair: the task to resume by itself, its queue when read, its mode (P2.4 M2), its pending review card (O6 R4) and gate card (UI-2 GC1).
struct Repaired {
    resume: Option<String>,
    queue: Option<(ChatQueue, bool)>,
    mode: ChatMode,
    model: Option<String>,
    thinking: Option<String>,
    review_card: Option<(String, ChatMode)>,
    gate_card: Option<String>,
    rest: Rest,
    pictures: PictureBook,
}

/// Repairs one chat at start (R2, M3, W14; P1.6 Q2, Q3, Q8), and gives `found` its `/remember`s: records streamed once, the repair stored, `meta.json` written when needed, the queue reconciled, and pending entries returned unless the task resumes by itself.
fn repair_at_start(
    store: &Store,
    chat: &ChatId,
    models: &ModelBook,
    prompt_version: u32,
    queue_resume: bool,
    found: &mut Records,
) -> Result<Repaired, StoreError> {
    let meta = store.chat_meta(chat)?;
    // O7 H6, H10: an onboarding chat is repaired by its own rule and never resumed.
    let onboarding = meta.kind == ChatKind::Onboarding;
    let mut said = Vec::new();
    let mut queue = read_queue_or_set_aside(store, chat);
    let ids = queue
        .as_ref()
        .map_or_else(HashSet::new, |(q, _)| queue_ids(q));
    let mut recorded = HashSet::new();
    let mut tail = Tail::new();
    let mut reviews = ReviewBook::default();
    let mut rest = Rest::default();
    let mut pictures = PictureBook::default();
    store.scan_messages(chat, |record| {
        reviews.apply(&record);
        rest.follow_record(&record);
        pictures.apply(&record, 0);
        if !onboarding
            && record.get("type").and_then(Value::as_str) == Some(records::REMEMBERED_TYPE)
        {
            if let Some(one) = remembered_in(chat, &meta.project_id, &record) {
                said.push(one);
            } else {
                tracing::warn!(chat = %chat, "a remembered record can't be read");
            }
        }
        if !ids.is_empty()
            && let Some(id) = recorded_queue_id(&record, &ids)
        {
            recorded.insert(id);
        }
        tail.apply(&record);
        ControlFlow::Continue(())
    })?;
    found.said.append(&mut said);
    found.read.insert(chat.clone());
    let settings = &RepairSettings {
        model: tail.model.clone().or_else(|| models.first_of(&meta)),
        prompt_version,
    };
    let (repaired, state) = if onboarding {
        repair_onboarding(store, chat, &mut tail, settings)?
    } else {
        let repaired = repair_tail(store, chat, &mut tail, settings)?;
        (repaired, state_of(&tail, queue_resume))
    };
    for (_, event) in &repaired {
        pictures.apply(&records::record_body(event, Map::new()), 0);
    }
    if meta.state != state || !repaired.is_empty() {
        store.set_chat_state(chat, state)?;
    }
    let resume = (tail.is_auto_resumable() && !onboarding)
        .then(|| tail.task_id.clone())
        .flatten();
    if let Some((q, _)) = queue.as_mut() {
        let mut changed = drop_recorded(q, &recorded);
        if !(q.pending.is_empty() || queue_resume && resume.is_some()) {
            let mut pending = std::mem::take(&mut q.pending);
            q.returned.append(&mut pending);
            changed = true;
        }
        if changed && let Err(e) = store.write_queue(chat, q) {
            tracing::warn!(chat = %chat, error = %e, "the chat's queue could not be written");
        }
    }
    if reviews.pending().is_some() {
        for record in store.read_tasks(chat)? {
            reviews.apply(&record);
        }
    }
    Ok(Repaired {
        resume,
        queue,
        mode: tail.mode,
        review_card: reviews.pending().map(|c| (c.card_id.clone(), c.mode)),
        gate_card: tail.gate().pending_card().map(|(_, card)| card.to_owned()),
        rest: Rest {
            has_ended_waiting: matches!(tail.terminal, Some((TaskRunState::Waiting, _))),
            ..rest
        },
        model: tail.model,
        thinking: tail.thinking,
        pictures,
    })
}

/// At daemon start, before the pipe accepts connections (R2, R3, M3, W7): repairs every chat, loads its queue, and queues the automatic resumes, so the first `daemon.hello`'s `runningTasks` already counts them. Gives the resumes and every `/remember` it met (V2.5 D9 C1). Blocking.
pub fn repair_all(
    store: &Store,
    hub: &ChatHub,
    config: &svapna_store::Config,
    models: &ModelBook,
) -> (Vec<ChatId>, Records) {
    let unread = Records {
        unread: true,
        ..Records::default()
    };
    let queue = config.resume_after_restart();
    let Ok(prompt) = system_prompt() else {
        return (Vec::new(), unread);
    };
    let ids = match store.list_chats() {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!(error = %e, "the chats could not be listed for repair");
            return (Vec::new(), unread);
        }
    };
    let with_pictures = store.chats_with_pictures().unwrap_or_else(|error| {
        tracing::warn!(%error, "the chats with pictures could not be listed");
        Vec::new()
    });
    let mut resumes = Vec::new();
    let mut found = Records::default();
    for chat in ids {
        // V2.5 D10a CD2: a delete that was cut off after the user's choice goes on.
        if store.purge_of(&chat).is_some() {
            match store.delete_chat(&chat) {
                Ok(()) => continue,
                Err(e) => {
                    tracing::warn!(chat = %chat, error = %e, "a cut-off delete could not be finished");
                }
            }
        }
        let mut records = Records::default();
        let repaired = repair_at_start(store, &chat, models, prompt.version, queue, &mut records);
        if !store.is_being_deleted(&chat) {
            found.unread |= records.read.is_empty();
            found.said.append(&mut records.said);
            found.read.append(&mut records.read);
        }
        match repaired {
            Ok(repaired) => {
                hub.set_mode(&chat, repaired.mode);
                hub.set_model(&chat, repaired.model);
                hub.set_thinking(&chat, repaired.thinking);
                hub.set_pending_review(&chat, repaired.review_card);
                hub.set_pending_gate(&chat, repaired.gate_card);
                hub.set_rest(&chat, repaired.rest);
                if with_pictures.contains(&chat) || !repaired.pictures.is_empty() {
                    // A queue that was set aside may still name pictures.
                    let queue = repaired.queue.as_ref().map(|(queue, _)| queue);
                    let queue = queue.filter(|_| !store.has_queue_aside(&chat));
                    hub.pictures.install(store, &chat, repaired.pictures, queue);
                }
                if let Some((q, unreadable)) = repaired.queue {
                    hub.install_queue(&chat, q, unreadable);
                }
                if let (Some(task), true) = (repaired.resume, queue) {
                    hub.queue_resume(&chat, task);
                    resumes.push(chat);
                }
            }
            Err(e) => tracing::warn!(chat = %chat, error = %e, "a chat could not be repaired"),
        }
    }
    tracing::info!(resumes = resumes.len(), "start-up repair done");
    (resumes, found)
}

/// Starts the queued resumes once the pipe listens (R3); a test may gate them (W6).
pub async fn start_resumes(shared: Arc<Shared>, resumes: Vec<ChatId>) {
    if let Some(gate) = &shared.services.resume_gate {
        gate.wait().await;
    }
    // V2.5 D9 C1: a resume may open the next task.
    shared.pending.compared().await;
    for chat in resumes {
        if let Err(e) = start_resume(&shared, &chat, true).await {
            tracing::info!(chat = %chat, error = ?e, "a queued resume did not start");
        }
    }
}

/// What a chat's delete does with its private copy, and what it answers once the chat is gone (P2.2 X1, X2).
struct CopyPlan {
    result: ChatDeleteResult,
    /// The copy to delete.
    doomed: Option<PathBuf>,
    /// The copy's folder could not be looked at.
    unsure: bool,
}

/// The unbrought-work check and the path check of a chat's delete (P2.2 X2, Y10); nothing is touched. Blocking.
fn plan_copy(
    env: &svapna_agent::workspace::WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
) -> Result<CopyPlan, StoreError> {
    use svapna_agent::workspace::{Unbrought, check_unbrought, validate_clone_folder};
    use svapna_protocol::{KeptReason, WorkspaceKind, WorkspaceState};
    let record = store.read_workspace(chat)?;
    let mut result = ChatDeleteResult {
        deleted: true,
        clone_deleted: false,
        kept_path: None,
        unbrought_commits: None,
        uncommitted_changes: None,
        kept_reason: None,
    };
    let mut doomed: Option<PathBuf> = None;
    let mut cancelled = false;
    let mut unsure = false;
    if let Some(record) = record.filter(|r| r.kind == WorkspaceKind::Clone)
        && let Some(path) = record.path.clone()
    {
        let folder = PathBuf::from(&path);
        let found = std::fs::symlink_metadata(&folder);
        let present = found.is_ok();
        unsure = found.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
        // Y10: the recorded path is checked before anything reads or writes there.
        let unexpected = present && validate_clone_folder(env, &folder).is_err();
        match record.state {
            _ if !present => {
                cancelled = record.state == WorkspaceState::Preparing;
                tracing::info!(chat = %chat, "the recorded clone folder is gone; nothing to delete");
            }
            _ if unexpected => {
                tracing::warn!(chat = %chat, "the recorded clone path is not a real folder directly under svwt; nothing there is touched");
                result.kept_path = Some(path);
                result.kept_reason = Some(KeptReason::UnexpectedPath);
            }
            WorkspaceState::Ready => match check_unbrought(env, store, chat) {
                Unbrought::Clear => doomed = Some(PathBuf::from(&path)),
                Unbrought::Kept {
                    commits,
                    uncommitted,
                } => {
                    result.kept_path = Some(path);
                    result.kept_reason = Some(KeptReason::UnbroughtWork);
                    result.unbrought_commits = Some(commits);
                    result.uncommitted_changes = Some(uncommitted);
                }
                Unbrought::Unknown(why) => {
                    tracing::info!(chat = %chat, reason = %why, "the clone is kept: the unbrought-work check could not finish");
                    result.kept_path = Some(path);
                    result.kept_reason = Some(KeptReason::CheckUnfinished);
                }
            },
            WorkspaceState::Preparing => {
                cancelled = true;
                doomed = Some(PathBuf::from(&path));
            }
            WorkspaceState::Damaged | WorkspaceState::Failed | WorkspaceState::ReadOnly => {
                tracing::info!(chat = %chat, "the clone is kept: its git state can't be trusted for the check");
                result.kept_path = Some(path);
                result.kept_reason = Some(KeptReason::Untrusted);
            }
        }
    }
    if let Some(path) = doomed.take() {
        if std::fs::symlink_metadata(&path).is_err() {
            result.clone_deleted = true;
        } else if let Err(why) = validate_clone_folder(env, &path) {
            tracing::warn!(chat = %chat, reason = %why, "the clone folder is not where svapna made it; it is kept");
            result.kept_path = Some(path.to_string_lossy().into_owned());
            result.kept_reason = Some(KeptReason::UnexpectedPath);
        } else {
            doomed = Some(path);
        }
    }
    result.clone_deleted |= cancelled;
    Ok(CopyPlan {
        result,
        doomed,
        unsure,
    })
}

/// P2.5 X6: an open task ends with its chat. Blocking.
fn end_open_task(store: &Store, chat: &ChatId) -> Result<(), StoreError> {
    let history = read_history(store, chat)?;
    let tasks = store.read_tasks(chat)?;
    let ready = task::ready_clone(store.read_workspace(chat)?.as_ref()).is_some();
    if let Some(open) = task::open_task(history.last_task(), &tasks, ready) {
        let at = rfc3339_utc(store.clock().now());
        let last = store.last_seq(chat)?;
        store.append_task(
            chat,
            &task::ended_record(&open, &at, task::ENDED_CHAT_DELETED, last),
        )?;
    }
    Ok(())
}

/// The copy recorded for deletion, then the chat's record gone (P2.2 Y9, UI-2 UC4), or false when somebody asked for an unused chat meanwhile; a chat that stays, or a copy that is kept, leaves no entry for the copy. Blocking.
fn remove_record(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    plan: &CopyPlan,
    purge: Option<Purge>,
) -> Result<bool, StoreError> {
    use svapna_agent::workspace::drop_pending_delete;
    if let Some(kept) = &plan.result.kept_path {
        drop_pending_delete(store, Path::new(kept))?;
    }
    let remove = || -> Result<bool, StoreError> {
        store.check_deletable(chat)?;
        if let Some(path) = &plan.doomed {
            store.add_pending_delete(&path.to_string_lossy())?;
        }
        hub.delete_step(chat, DeleteStep::Recorded);
        if purge.is_none() && hub.is_wanted(chat) {
            return Ok(false);
        }
        end_open_task(store, chat)?;
        match purge {
            Some(purge) => store.delete_chat_with(chat, Some(purge)),
            None => store.delete_unused_chat(chat),
        }
        .map(|()| true)
    };
    let removed = remove();
    if !matches!(removed, Ok(true))
        && let Some(path) = &plan.doomed
        && store.load_chat(chat).is_ok()
    {
        copy_stays(store, chat, path);
    }
    if matches!(removed, Ok(true)) {
        hub.delete_step(chat, DeleteStep::RecordGone);
    }
    removed
}

/// Hides what goes with the chat before anything of the chat goes, and has it cleaned once the chat is gone (V2.5 D10a CD2). Blocking.
fn with_marks(
    shared: &Shared,
    chat: &ChatId,
    purge: &Purge,
    remove: impl FnOnce() -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let dreams = shared.pending.dreams();
    if let Some(dreams) = &dreams {
        dreams.mark_deleted(chat, purge);
    }
    let removed = remove();
    // What is written down counts: also the choice of an earlier delete that was cut.
    let written = shared.store.purge_of(chat);
    let chosen = written.or_else(|| removed.is_ok().then(|| purge.clone()));
    // Of a chat that never held anything not even its folder is left, so nothing has to go with it.
    let is_gone = removed.is_ok() && !shared.store.is_being_deleted(chat);
    if let Some(dreams) = &dreams {
        match chosen.filter(|_| !is_gone) {
            Some(chosen) => dreams.mark_deleted(chat, &chosen),
            None => dreams.unmark(chat),
        }
    }
    // After a delete that never began it finds that nothing waits.
    shared.dreams.chat_deleted();
    removed
}

/// Drops an entry an earlier delete left for a copy that stays (UI-2 UC4). Blocking.
fn copy_stays(store: &Store, chat: &ChatId, path: &Path) {
    if let Err(e) = svapna_agent::workspace::drop_pending_delete(store, path) {
        tracing::warn!(chat = %chat, error = %e, "a clone that stays could not be dropped from pending-delete.json");
    }
}

/// The planned copy's folder, once its chat's record is gone (P2.2 X3). Blocking.
fn remove_copy(
    env: &svapna_agent::workspace::WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    plan: CopyPlan,
) -> ChatDeleteResult {
    use svapna_agent::workspace::{DeleteOutcome, delete_clone_folder};
    let mut result = plan.result;
    if let Some(path) = plan.doomed {
        match delete_clone_folder(env, store, &path) {
            DeleteOutcome::Deleted | DeleteOutcome::Pending => result.clone_deleted = true,
            DeleteOutcome::Refused(why) => {
                tracing::warn!(chat = %chat, reason = %why, "the clone folder was not deleted; it is kept");
                let _ = store.remove_pending_delete(&path.to_string_lossy());
                result.clone_deleted = false;
                result.kept_path = Some(path.to_string_lossy().into_owned());
                result.kept_reason = Some(svapna_protocol::KeptReason::UnexpectedPath);
            }
        }
    }
    result
}

/// How far a `chat.delete` came while its connection waited.
pub enum Deleting {
    /// It has its answer.
    Over(Value),
    /// It holds the chat and goes on by itself, also when the connection drops.
    GoesOn(JoinHandle<Result<Value, ChatError>>),
}

/// `chat.delete` (P2.2 X1, PR1): refused while the chat runs; a clone being made is cancelled first; every connection gets `chat.deleted`. It returns once the chat is claimed.
pub async fn delete(
    shared: &Arc<Shared>,
    conn: u64,
    params: Option<&Value>,
) -> Result<Deleting, ChatError> {
    let id = chat_id_param(params)?;
    let p: ChatDeleteParams = params_as(params)?;
    let has_choice = p.memories.is_some() || p.items.is_some();
    if p.if_unused.is_some() && has_choice {
        return Err(ChatError::InvalidParams);
    }
    if p.if_unused == Some(true) {
        let is_known = known(shared, &id).await.is_ok();
        let claim = is_known.then(|| shared.chats.claim_unused(&id, conn));
        let Some(claim) = claim.flatten() else {
            return answer(STAYS).map(Deleting::Over);
        };
        let release = Release::of(shared, &id, claim);
        let shared = Arc::clone(shared);
        let rest = async move { answer(delete_unused(&shared, &id, release).await?) };
        return Ok(Deleting::GoesOn(tokio::spawn(rest)));
    }
    known(shared, &id).await?;
    let claim = shared.chats.claim_delete(&id).map_err(ChatError::Reason)?;
    let release = Release::of(shared, &id, claim);
    let shared = Arc::clone(shared);
    let ticked = (p.memories.unwrap_or_default(), p.items.unwrap_or_default());
    let rest = async move { answer(delete_claimed(&shared, &id, release, ticked).await?) };
    Ok(Deleting::GoesOn(tokio::spawn(rest)))
}

fn answer(result: ChatDeleteResult) -> Result<Value, ChatError> {
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// The delete of a claimed chat, with what the user ticked.
async fn delete_claimed(
    shared: &Arc<Shared>,
    id: &ChatId,
    release: Release,
    (memories, items): (Vec<String>, Vec<String>),
) -> Result<ChatDeleteResult, ChatError> {
    let (own, target) = (Arc::clone(shared), id.clone());
    let purge = blocking(move || dreams::ticked(&own, &target, memories, items)).await??;
    let hub = Arc::clone(&shared.chats);
    shared.onboarding.free(id);
    shared.workspaces.cancel_and_wait(id).await;
    shared.tool_connections.end_chat(id.as_str()).await;
    let env = workspaces::env(shared);
    let store = Arc::clone(&shared.store);
    let (steps, target, own) = (Arc::clone(&hub), id.clone(), Arc::clone(shared));
    let result = blocking(move || -> Result<ChatDeleteResult, StoreError> {
        steps.delete_step(&target, DeleteStep::Claimed);
        if let Err(e) = take_in::repair(&env, &store, &steps, &target, true) {
            tracing::warn!(chat = %target, error = %e, "the chat is deleted with a catch-up unfinished");
        }
        let plan = plan_copy(&env, &store, &target)?;
        steps.delete_step(&target, DeleteStep::Checked);
        with_marks(&own, &target, &purge, || {
            remove_record(&store, &steps, &target, &plan, Some(purge.clone())).map(|_| ())
        })?;
        chat_gone(&steps, &target);
        let result = remove_copy(&env, &store, &target, plan);
        steps.delete_step(&target, DeleteStep::FolderGone);
        Ok(result)
    })
    .await??;
    drop(release);
    Ok(result)
}

/// Forgets a chat whose record is gone, which ends every wait for it, and sends `chat.deleted` to every connection; its copy may still be there.
fn chat_gone(hub: &ChatHub, chat: &ChatId) {
    hub.forget(chat);
    let line = notification_line(
        method::CHAT_DELETED,
        serde_json::to_value(ChatDeletedParams {
            chat_id: chat.as_str().to_owned(),
        })
        .ok(),
    );
    hub.broadcast(
        &format!("{}:{}", method::CHAT_DELETED, chat.as_str()),
        method::CHAT_DELETED,
        &line,
    );
}

/// Whether the project has an onboarding chat and no settings yet, so its unused chats stay (UI-2 UC5). Blocking.
fn being_set_up(shared: &Shared, project: &ProjectId) -> bool {
    if shared.project_configs.view(project).exists {
        return false;
    }
    let store = &shared.store;
    store.list_chats().map_or(true, |chats| {
        chats.iter().any(|chat| {
            store
                .chat_meta(chat)
                .is_ok_and(|m| m.kind == ChatKind::Onboarding && m.project_id == *project)
        })
    })
}

/// The meta of a chat of kind `chat` with no message or `/remember` stored and none queued, all read from disk; an error is a file that can't be read (UI-2 UC3). Blocking.
fn unused_meta(store: &Store, chat: &ChatId) -> Result<Option<ChatMeta>, StoreError> {
    let mut used = false;
    store.scan_messages(chat, |record| {
        used = matches!(
            record.get("type").and_then(Value::as_str),
            Some(USER_MESSAGE_TYPE | records::REMEMBERED_TYPE)
        );
        if used {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })?;
    if used {
        return Ok(None);
    }
    let queue = store.read_queue(chat)?.unwrap_or_default();
    let meta = store.load_chat(chat)?.meta;
    let empty = queue.pending.is_empty() && queue.returned.is_empty() && meta.name.is_none();
    Ok((empty && meta.kind == ChatKind::Chat).then_some(meta))
}

/// The plan for an unused chat's copy; `None` when the copy would be kept, or can't be judged (UI-2 UC4). Blocking.
fn plan_unused(shared: &Shared, chat: &ChatId) -> Option<CopyPlan> {
    match plan_copy(&workspaces::env(shared), &shared.store, chat) {
        Ok(plan) => {
            if let Some(kept) = &plan.result.kept_path {
                copy_stays(&shared.store, chat, Path::new(kept));
            }
            if plan.doomed.is_some() && !checkout_there(shared, chat) {
                tracing::info!(chat = %chat, "an unused chat stays: its project's folder is gone or can't be opened");
                return None;
            }
            (plan.result.kept_path.is_none() && !plan.unsure).then_some(plan)
        }
        Err(e) => {
            tracing::info!(chat = %chat, error = %e, "an unused chat stays: its copy could not be judged");
            None
        }
    }
}

/// Whether the project folder a chat's copy was made from is still there; without it the copy may be the last one (UI-2 UC4). Blocking.
fn checkout_there(shared: &Shared, chat: &ChatId) -> bool {
    use svapna_agent::workspace::checkout_opens;
    use svapna_protocol::WorkspaceState;
    let Ok(Some(record)) = shared.store.read_workspace(chat) else {
        return false;
    };
    let listed = record.checkout.is_some_and(|checkout| {
        std::fs::read_dir(&checkout).is_ok() && Path::new(&checkout).join(".git").exists()
    });
    listed
        && (record.state != WorkspaceState::Ready
            || checkout_opens(&workspaces::env(shared), &shared.store, chat))
}

/// The answer for an unused chat that isn't deleted.
const STAYS: ChatDeleteResult = ChatDeleteResult {
    deleted: false,
    clone_deleted: false,
    kept_path: None,
    unbrought_commits: None,
    uncommitted_changes: None,
    kept_reason: None,
};

/// `chat.delete` with `ifUnused` (UI-2 UC3 to UC5), once it has the chat: it goes only when nobody could miss it, else nothing is touched.
async fn delete_unused(
    shared: &Arc<Shared>,
    id: &ChatId,
    release: Release,
) -> Result<ChatDeleteResult, ChatError> {
    let preparing = shared.workspaces.is_preparing(id);
    let (task_shared, target) = (Arc::clone(shared), id.clone());
    let judged = blocking(move || {
        task_shared.chats.delete_step(&target, DeleteStep::Claimed);
        let meta = unused_meta(&task_shared.store, &target)
            .inspect_err(|e| tracing::info!(chat = %target, error = %e, "an unused chat stays: its files could not be read"))
            .ok()
            .flatten()
            .filter(|meta| !being_set_up(&task_shared, &meta.project_id))?;
        Some((plan_unused(&task_shared, &target)?, meta))
    })
    .await?;
    let Some((plan, meta)) = judged else {
        return Ok(STAYS);
    };
    if shared.chats.is_wanted(id) {
        return Ok(STAYS);
    }
    if preparing {
        shared.workspaces.cancel_and_wait(id).await;
    }
    let (task_shared, target, project) = (Arc::clone(shared), id.clone(), meta.project_id);
    let removed = blocking(move || -> Result<Option<ChatDeleteResult>, StoreError> {
        let store = &task_shared.store;
        let plan = if preparing {
            plan_unused(&task_shared, &target)
        } else {
            Some(plan)
        };
        let Some(plan) = plan else {
            return Ok(None);
        };
        let hub = &task_shared.chats;
        hub.delete_step(&target, DeleteStep::Checked);
        let gone = task_shared.onboarding.held(|| {
            if being_set_up(&task_shared, &project) || hub.is_wanted(&target) {
                return Ok(false);
            }
            match remove_record(store, hub, &target, &plan, None) {
                Ok(gone) => Ok(gone),
                Err(e) if store.load_chat(&target).is_ok() => {
                    tracing::info!(chat = %target, error = %e, "an unused chat stays: its files could not be removed");
                    Ok(false)
                }
                Err(e) => Err(e),
            }
        })?;
        Ok(gone.then(|| {
            chat_gone(hub, &target);
            let result = remove_copy(&workspaces::env(&task_shared), store, &target, plan);
            hub.delete_step(&target, DeleteStep::FolderGone);
            result
        }))
    })
    .await??;
    let Some(result) = removed else {
        if preparing {
            let (store, target) = (Arc::clone(&shared.store), id.clone());
            let copy = blocking(move || store.read_workspace(&target)).await?;
            // One that was ready before the delete could stop it is the chat's copy.
            if task::ready_clone(copy.ok().flatten().as_ref()).is_none() {
                workspaces::start(shared, id, &meta.folder, 0);
            }
        }
        drop(release);
        return Ok(STAYS);
    };
    drop(release);
    Ok(result)
}

/// `chat.workspace` to every connection for a record changed by a close or discard (P2.2 S2).
fn broadcast_workspace(hub: &ChatHub, chat: &ChatId, record: &WorkspaceRecord) {
    let line = workspaces::line(&workspaces::params_of(chat, record, hub.places(chat)));
    hub.broadcast(
        &workspaces::workspace_key(chat),
        method::CHAT_WORKSPACE,
        &line,
    );
    hub.workspace_moved(chat);
}

/// Which `task.*` method (P2.5 X2 to X4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskAction {
    /// `task.markDone`: closes the open task as done.
    MarkDone,
    /// `task.close`: closes it as abandoned, committing its changes.
    Close,
    /// `task.discard`: puts its changes back.
    Discard,
}

impl TaskAction {
    fn kind(self) -> CloseKind {
        CloseKind {
            by: TaskClosedBy::User,
            closed_as: if self == Self::Close {
                TaskClosedAs::Abandoned
            } else {
                TaskClosedAs::Done
            },
        }
    }
}

/// The chat's history, its cut-off run repaired first, for a caller with the write lock (P2.5 O1, C7, X5); a cancelled queued resume leaves the chat as its records say. Blocking.
fn repaired_history(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    settings: &RepairSettings,
    resume_cancelled: bool,
) -> Result<ChatHistory, StoreError> {
    let mut history = read_history(store, chat)?;
    let repaired = repair_history(store, chat, &mut history, settings)?;
    for (stored, event) in &repaired {
        hub.publish_event(chat, stored, event);
    }
    if !repaired.is_empty() || resume_cancelled {
        let state = state_of(history.tail(), false);
        store.set_chat_state(chat, state)?;
        hub.broadcast_state(
            chat,
            state,
            store.last_seq(chat)?,
            store.sidebar_fields(chat),
        );
    }
    Ok(history)
}

/// What a close starts from.
struct OpenTask {
    /// The chat's open task.
    task_id: Option<String>,
    /// Its pending gate card (O3 E9).
    card: Option<String>,
}

/// The chat's open task and pending card, under the write lock. Blocking.
fn open_task_held(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    settings: &RepairSettings,
    resume_cancelled: bool,
) -> Result<OpenTask, StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let history = repaired_history(store, hub, chat, settings, resume_cancelled)?;
    let tasks = store.read_tasks(chat)?;
    let ready = task::ready_clone(store.read_workspace(chat)?.as_ref()).is_some();
    Ok(OpenTask {
        task_id: task::open_task(history.last_task(), &tasks, ready),
        card: pending_card(&history),
    })
}

fn pending_card(history: &ChatHistory) -> Option<String> {
    history
        .gate()
        .pending_card()
        .map(|(_, card)| card.to_owned())
}

/// C1 steps 2, 3 and 5 for the user's close, or X4's records for a discard: the commit point with its mirror stored-only, the card's answer the mirror holds (O3 E7), the mirror in `tasks.jsonl`, the terminal `taskState`, then the Q7 note, and the chat idle. Blocking.
fn store_close(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    task_id: &str,
    point: &ChatEvent,
    mirror: Map<String, Value>,
    state: TaskRunState,
) -> Result<(), StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let mut stored = Map::new();
    stored.insert(task::MIRROR_FIELD.to_owned(), Value::Object(mirror.clone()));
    let closed = store.append_message_quiet(chat, &records::record_body(point, stored))?;
    hub.publish_event(chat, &closed, point);
    if let Some((card_id, at)) = gate::mark_done_answer(&mirror) {
        let answered = ChatEvent::GateCardAnswered {
            card_id,
            answer: GateCardAnswer::MarkDone,
        };
        let body = records::record_body(&answered, gate::answered_fields(&at));
        let stored = store.append_message_quiet(chat, &body)?;
        hub.publish_event(chat, &stored, &answered);
    }
    store.append_task(chat, &task::mirror_with_seq(mirror, closed.seq))?;
    let terminal = ChatEvent::TaskState {
        task_id: task_id.to_owned(),
        state,
        reason: None,
    };
    let ended = store.append_message_quiet(chat, &records::record_body(&terminal, Map::new()))?;
    hub.publish_event(chat, &ended, &terminal);
    // Q7: the model is told at its next request, from a note stored now, so history stays append-only.
    let note = task::user_action_note(task_id, state);
    let last = store.append_message_quiet(chat, &records::record_body(&note, Map::new()))?;
    hub.publish_event(chat, &last, &note);
    store.set_chat_state(chat, ChatState::Idle)?;
    hub.broadcast_state(chat, ChatState::Idle, last.seq, store.sidebar_fields(chat));
    Ok(())
}

/// A failed workspace operation as the method answers it; a damaged clone is announced first (C5, X5, P2.2 S2).
fn workspace_failure(
    hub: &ChatHub,
    chat: &ChatId,
    reason: InvalidParamsReason,
    e: &WorkspaceError,
) -> ChatError {
    if let WorkspaceError::Damaged { record, .. } = e {
        broadcast_workspace(hub, chat, record);
    }
    // Q10: only Quit cancels a user's close, and only before the branch moves.
    if matches!(e, WorkspaceError::Cancelled) {
        return ChatError::Reason(InvalidParamsReason::ShuttingDown);
    }
    ChatError::Failed(reason, e.to_string())
}

/// One `task.*` method's work.
struct Close<'a> {
    action: TaskAction,
    /// The gate card Mark done anyway answers (O3 E7).
    card: Option<&'a str>,
    cancel: &'a CancelToken,
}

/// Discards the open task (P2.5 X4). Blocking.
fn discard_task(
    env: &svapna_agent::workspace::WorkspaceEnv,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    task_id: &str,
) -> Result<TaskActionResult, ChatError> {
    let done = match task::discard(env, store, chat, task_id) {
        Ok(Some(done)) => done,
        Ok(None) => return Err(ChatError::Reason(InvalidParamsReason::ReadOnly)),
        Err(CloseError::Store(e)) => return Err(e.into()),
        Err(CloseError::Workspace(e)) => {
            return Err(workspace_failure(
                hub,
                chat,
                InvalidParamsReason::DiscardFailed,
                &e,
            ));
        }
    };
    let at = rfc3339_utc(store.clock().now());
    store_close(
        store,
        hub,
        chat,
        task_id,
        &task::discarded_event(task_id, &done, task::task_usage(store, chat, task_id)),
        task::discarded_mirror(task_id, &at, &done),
        TaskRunState::Discarded,
    )?;
    Ok(TaskActionResult {
        task_id: task_id.to_owned(),
        commit: None,
    })
}

/// The work of one `task.*` method on the open task, under the run lock. Blocking.
fn run_task_action(
    services: &ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    task_id: &str,
    close: &Close<'_>,
) -> Result<TaskActionResult, ChatError> {
    let Close {
        action,
        card,
        cancel,
    } = *close;
    let env = &services.env;
    if action == TaskAction::Discard {
        return discard_task(env, store, hub, chat, task_id);
    }
    let kind = action.kind();
    let message = task::commit_message(kind, None);
    // Read before the commit, so nothing between it and its record can fail.
    let history = read_history(store, chat)?;
    let mut book = history.gate().clone();
    let project = store.chat_meta(chat)?.project_id;
    let agent = gate::last_asked_review(store, chat, task_id)?;
    let facts = gate::CloseFacts::of(&book, history.auto(), task_id, None);
    let start = task::start_memory_of(&store.read_tasks(chat)?, task_id);
    let memory = FinishedMemory::of(start.as_ref(), history.memory(), task_id);
    let done = match task::commit_close(env, store, chat, task_id, &message, None, Some(cancel)) {
        Ok(done) => done,
        Err(CloseError::Store(e)) => return Err(e.into()),
        Err(CloseError::Workspace(e)) => {
            return Err(workspace_failure(
                hub,
                chat,
                InvalidParamsReason::CommitFailed,
                &e,
            ));
        }
    };
    let at = rfc3339_utc(store.clock().now());
    if let Some(card) = card {
        book.answer(card, GateCardAnswer::MarkDone, &at);
    }
    let review = gate::close_review(
        services,
        store,
        chat,
        &gate::CloseInput {
            project: &project,
            task_id,
            done: &done,
            pass: None,
            facts: &facts,
            agent: agent.as_ref(),
        },
    );
    let mut gate_mirror = gate::mirror(&book, task_id, None);
    if let Some(review) = &review {
        review.record_in(&mut gate_mirror);
    }
    store_close(
        store,
        hub,
        chat,
        task_id,
        &task::finished_event(
            task_id,
            kind,
            &done,
            gate::task_gate(&book, task_id, None),
            task::task_usage(store, chat, task_id),
            review.map(|r| r.review),
            memory.as_ref(),
        ),
        task::finished_mirror(
            task_id,
            &at,
            kind,
            None,
            &done,
            &gate_mirror,
            memory.as_ref(),
        ),
        TaskRunState::Finished,
    )?;
    // P2.8 B1, O6 S1: Mark done is reviewed, then brought back or held, right after its commit point; Close task waits for a click.
    if action == TaskAction::MarkDone && done.commit.is_some() {
        review_closed(services, store, hub, chat, task_id);
    }
    Ok(TaskActionResult {
        task_id: task_id.to_owned(),
        commit: done.commit,
    })
}

/// `task.markDone`, `task.close` and `task.discard` (P2.5 X2 to X5): the open task closed or discarded under the run lock, answered once its records are stored.
pub async fn task_action(
    shared: &Arc<Shared>,
    params: Option<&Value>,
    action: TaskAction,
) -> Result<Value, ChatError> {
    let id = chat_id_param(params)?;
    known_plain(shared, &id).await?;
    ensure_queue(shared, &id).await?;
    let cancelled = if action == TaskAction::MarkDone {
        shared.chats.cancel_gate(&id).map_err(ChatError::Reason)?
    } else {
        None
    };
    let outcome = match cancelled {
        Some(answer) => marked_done(answer).await,
        None => task_action_held(shared, &id, action, None).await,
    };
    send_returned(shared, &id).await;
    outcome
}

/// O3 M2: the answer of a Mark done that cancelled a gate run, once the run closed the task.
async fn marked_done(
    answer: oneshot::Receiver<Result<TaskActionResult, MarkDoneFault>>,
) -> Result<Value, ChatError> {
    match answer.await {
        Ok(Ok(result)) => serde_json::to_value(result).map_err(|_| ChatError::Internal),
        Ok(Err(MarkDoneFault::Commit(reason))) => {
            Err(ChatError::Failed(InvalidParamsReason::CommitFailed, reason))
        }
        Ok(Err(MarkDoneFault::Quit)) => Err(ChatError::Reason(InvalidParamsReason::ShuttingDown)),
        Err(_) => Err(ChatError::Internal),
    }
}

/// Q22: messages a cancelled resume or the released lock returned are written and sent.
async fn send_returned(shared: &Shared, chat: &ChatId) {
    if shared.chats.take_queue_dirty(chat) {
        let store = Arc::clone(&shared.store);
        let hub = Arc::clone(&shared.chats);
        let target = chat.clone();
        let _ = blocking(move || persist_queue(&store, &hub, &target)).await;
    }
}

/// `gate.answer` (O3 P4, Z32): the pending card answered as Let it try again, Mark done anyway or Keep working.
pub async fn gate_answer(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<Accepted, ChatError> {
    let p: GateAnswerParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    ensure_queue(shared, &id).await?;
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = id.clone();
    let pending = blocking(move || {
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        read_history(&store, &target).map(|h| pending_card(&h))
    })
    .await??;
    if pending.as_ref() != Some(&p.card_id) {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownCard));
    }
    let outcome = match p.answer {
        GateCardAnswer::TryAgain => try_again(shared, conn, outbox, &id, p.card_id).await,
        GateCardAnswer::MarkDone => {
            task_action_held(shared, &id, TaskAction::MarkDone, Some(p.card_id))
                .await
                .map(|result| Accepted { result, run: None })
        }
        GateCardAnswer::KeepWorking => keep_working(shared, &id, p.card_id).await,
    };
    send_returned(shared, &id).await;
    outcome
}

fn empty_answer() -> Result<Value, ChatError> {
    serde_json::to_value(GateAnswerResult::default()).map_err(|_| ChatError::Internal)
}

/// E6: the answer, the note that starts a run, and the task record of a continued task.
async fn try_again(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    id: &ChatId,
    card: String,
) -> Result<Accepted, ChatError> {
    let hub = Arc::clone(&shared.chats);
    // The run takes any pending entries at its first boundary.
    let (claim, cancel, _) = hub
        .claim_send(id)
        .map_err(ChatError::Reason)?
        .ok_or(ChatError::Reason(InvalidParamsReason::ChatBusy))?;
    hub.ensure_live(id, conn, outbox);
    let prompt = system_prompt().map_err(|_| {
        hub.release(id, claim);
        ChatError::Internal
    })?;
    let retry_shared = Arc::clone(shared);
    let target = id.clone();
    let stored = blocking(move || {
        let settings = repair_settings(&retry_shared, &target, prompt.version)?;
        let (store, hub) = (&retry_shared.store, &retry_shared.chats);
        store_retry(store, hub, &target, claim, &card, &settings)
    })
    .await;
    let stored = match stored {
        Ok(Ok(Some(stored))) => stored,
        other => {
            hub.release(id, claim);
            return Err(match other {
                Ok(Ok(_)) => ChatError::Reason(InvalidParamsReason::UnknownCard),
                Ok(Err(e)) => e.into(),
                Err(e) => e,
            });
        }
    };
    let plan = RunPlan {
        claim,
        cancel,
        task_id: stored.task_id,
        history: stored.history,
        folder: stored.folder,
        project_id: stored.project_id,
        resume: None,
        memory: None,
    };
    Ok(Accepted {
        result: empty_answer()?,
        run: Some((id.clone(), plan)),
    })
}

/// E6's records under the write lock; `None` when the card is no longer pending, and a failure puts the chat's state back. Blocking.
fn store_retry(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    claim: u64,
    card: &str,
    settings: &RepairSettings,
) -> Result<Option<Stored>, StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let mut history = repaired_history(store, hub, chat, settings, false)?;
    let Some(task_id) = history
        .gate()
        .pending_card()
        .filter(|(_, pending)| *pending == card)
        .map(|(task, _)| task.to_owned())
    else {
        return Ok(None);
    };
    let meta = store.chat_meta(chat)?;
    let mut write = || -> Result<u64, StoreError> {
        store.hold_chat_state(chat, ChatState::Running)?;
        hub.set_run_task(chat, claim, &task_id);
        answer_card(
            store,
            hub,
            chat,
            &mut history,
            card,
            GateCardAnswer::TryAgain,
        )?;
        let note = gate::retry_note(&task_id);
        let seq = append_applied(store, hub, chat, &mut history, &note, Map::new())?;
        hub.broadcast_state(chat, ChatState::Running, seq, store.sidebar_fields(chat));
        let now = rfc3339_utc(store.clock().now());
        store.append_task(chat, &continued_record(&task_id, seq, &now))?;
        Ok(seq)
    };
    let seq = match write() {
        Ok(seq) => seq,
        Err(e) => {
            if let Err(e) = store.hold_chat_state(chat, meta.state) {
                tracing::warn!(chat = %chat, error = %e, "the chat's state could not be put back");
            }
            return Err(e);
        }
    };
    Ok(Some(Stored {
        seq,
        task_id,
        history,
        folder: PathBuf::from(&meta.folder),
        project_id: meta.project_id.clone(),
        memory: None,
    }))
}

/// `plan.accept` (b7 PL5): the waiting plan accepted and the chat's mode set by one record, then the run goes on.
pub async fn plan_accept(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    params: Option<&Value>,
) -> Result<Accepted, ChatError> {
    let p: PlanAcceptParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known_plain(shared, &id).await?;
    if p.mode == ChatMode::Plan {
        return Err(ChatError::InvalidParams);
    }
    ensure_queue(shared, &id).await?;
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let target = id.clone();
    let waiting = blocking(move || {
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        read_history(&store, &target).map(|h| h.tail().waiting_plan().map(str::to_owned))
    })
    .await??;
    if waiting.as_deref() != Some(p.plan_id.as_str()) {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownCard));
    }
    let outcome = accept_plan(shared, conn, outbox, &id, p).await;
    send_returned(shared, &id).await;
    outcome
}

async fn accept_plan(
    shared: &Arc<Shared>,
    conn: u64,
    outbox: &Arc<Outbox>,
    id: &ChatId,
    p: PlanAcceptParams,
) -> Result<Accepted, ChatError> {
    let hub = Arc::clone(&shared.chats);
    let (claim, cancel, _) = hub
        .claim_send(id)
        .map_err(ChatError::Reason)?
        .ok_or(ChatError::Reason(InvalidParamsReason::UnknownCard))?;
    hub.ensure_live(id, conn, outbox);
    let prompt = system_prompt().map_err(|_| {
        hub.release(id, claim);
        ChatError::Internal
    })?;
    let accept_shared = Arc::clone(shared);
    let target = id.clone();
    let stored = blocking(move || {
        if p.mode == ChatMode::Auto {
            auto::check_auto(&accept_shared, &target)?;
        }
        let settings = repair_settings(&accept_shared, &target, prompt.version)?;
        let (store, hub) = (&accept_shared.store, &accept_shared.chats);
        let stored = store_accepted(store, hub, &target, claim, &p, &settings)?
            .ok_or(ChatError::Reason(InvalidParamsReason::UnknownCard))?;
        auto::refresh(&accept_shared, &target);
        Ok::<Stored, ChatError>(stored)
    })
    .await;
    let stored = match stored {
        Ok(Ok(stored)) => stored,
        Ok(Err(e)) | Err(e) => {
            hub.release(id, claim);
            return Err(e);
        }
    };
    let plan = RunPlan {
        claim,
        cancel,
        task_id: stored.task_id,
        history: stored.history,
        folder: stored.folder,
        project_id: stored.project_id,
        resume: None,
        memory: None,
    };
    Ok(Accepted {
        result: serde_json::to_value(PlanAcceptResult {}).map_err(|_| ChatError::Internal)?,
        run: Some((id.clone(), plan)),
    })
}

/// The look whether the plan still waits and its record, in one step under the write lock (b7 PL4, PL5); `None` when it doesn't. Blocking.
fn store_accepted(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    claim: u64,
    p: &PlanAcceptParams,
    settings: &RepairSettings,
) -> Result<Option<Stored>, StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let mut history = repaired_history(store, hub, chat, settings, false)?;
    let tail = history.tail();
    let task_id = tail.task_id.clone();
    let task_id = task_id.filter(|_| tail.waiting_plan() == Some(p.plan_id.as_str()));
    let Some(task_id) = task_id else {
        return Ok(None);
    };
    let meta = store.chat_meta(chat)?;
    let mut write = || -> Result<u64, StoreError> {
        store.hold_chat_state(chat, ChatState::Running)?;
        hub.set_run_task(chat, claim, &task_id);
        let accepted = ChatEvent::PlanAccepted {
            plan_id: p.plan_id.clone(),
            mode: p.mode,
        };
        let seq = append_applied(store, hub, chat, &mut history, &accepted, Map::new())?;
        hub.set_mode(chat, p.mode);
        hub.broadcast_state(chat, ChatState::Running, seq, store.sidebar_fields(chat));
        let now = rfc3339_utc(store.clock().now());
        store.append_task(chat, &continued_record(&task_id, seq, &now))?;
        Ok(seq)
    };
    let seq = match write() {
        Ok(seq) => seq,
        Err(e) => {
            if let Err(e) = store.hold_chat_state(chat, meta.state) {
                tracing::warn!(chat = %chat, error = %e, "the chat's state could not be put back");
            }
            return Err(e);
        }
    };
    Ok(Some(Stored {
        seq,
        task_id,
        history,
        folder: PathBuf::from(&meta.folder),
        project_id: meta.project_id.clone(),
        memory: None,
    }))
}

/// E8: the answer and nothing else.
async fn keep_working(
    shared: &Arc<Shared>,
    id: &ChatId,
    card: String,
) -> Result<Accepted, ChatError> {
    let hub = Arc::clone(&shared.chats);
    let (claim, _, resume_cancelled) = hub.claim_task(id).map_err(ChatError::Reason)?;
    let release = Release {
        hub: Arc::clone(&hub),
        chat: id.clone(),
        claim,
    };
    let prompt = system_prompt().map_err(|_| ChatError::Internal)?;
    let model_shared = Arc::clone(shared);
    let store = Arc::clone(&shared.store);
    let target = id.clone();
    let answered = blocking(move || -> Result<bool, StoreError> {
        let settings = repair_settings(&model_shared, &target, prompt.version)?;
        let lock = hub.write_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut history = repaired_history(&store, &hub, &target, &settings, resume_cancelled)?;
        if pending_card(&history).as_ref() != Some(&card) {
            return Ok(false);
        }
        let seq = answer_card(
            &store,
            &hub,
            &target,
            &mut history,
            &card,
            GateCardAnswer::KeepWorking,
        )?;
        let state = store.chat_meta(&target)?.state;
        hub.broadcast_state(&target, state, seq, store.sidebar_fields(&target));
        Ok(true)
    })
    .await??;
    drop(release);
    if !answered {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownCard));
    }
    Ok(Accepted {
        result: empty_answer()?,
        run: None,
    })
}

/// `task_action` from the claim on, or `gate.answer`'s Mark done anyway of `card`: the lock held until the records are stored.
async fn task_action_held(
    shared: &Arc<Shared>,
    id: &ChatId,
    action: TaskAction,
    card: Option<String>,
) -> Result<Value, ChatError> {
    let id = id.clone();
    let hub = Arc::clone(&shared.chats);
    let (claim, cancel, resume_cancelled) = hub.claim_task(&id).map_err(ChatError::Reason)?;
    let release = Release {
        hub: Arc::clone(&hub),
        chat: id.clone(),
        claim,
    };
    let prompt = system_prompt().map_err(|_| ChatError::Internal)?;
    let find_shared = Arc::clone(shared);
    let target = id.clone();
    let open = blocking(move || {
        let settings = repair_settings(&find_shared, &target, prompt.version)?;
        let (store, hub) = (&find_shared.store, &find_shared.chats);
        open_task_held(store, hub, &target, &settings, resume_cancelled)
    })
    .await??;
    if card.is_some() && open.card != card {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownCard));
    }
    let task_id = open
        .task_id
        .ok_or(ChatError::Reason(InvalidParamsReason::NoOpenTask))?;
    if shared.workspaces.is_preparing(&id) {
        return Err(ChatError::Reason(InvalidParamsReason::WorkspaceBusy));
    }
    if action == TaskAction::Discard {
        // A program that still runs would hold or change the files that are put back.
        shared.tool_connections.end_chat(id.as_str()).await;
    }
    let shared = Arc::clone(shared);
    let target = id.clone();
    let result = blocking(move || {
        run_task_action(
            &workspaces::review_services(&shared),
            &shared.store,
            &shared.chats,
            &target,
            &task_id,
            &Close {
                action,
                card: card.as_deref(),
                cancel: &cancel,
            },
        )
    })
    .await??;
    drop(release);
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// What a bring-back the user asked for came to.
enum Asked {
    /// P2.8's own outcome.
    Brought(BringOutcome),
    /// Nothing was written: this review card is answered first (O6 U5, A3a).
    Review {
        task_ids: Vec<String>,
        card_id: String,
    },
    /// The user kept the tasks in the private copy.
    Kept,
}

/// A card stored in place of a bring-back.
fn held_on(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    card: NewCard,
) -> Result<Asked, StoreError> {
    let (task_ids, card_id) = (card.task_ids.clone(), card.card_id.clone());
    store_card(store, hub, chat, card, true)?;
    Ok(Asked::Review { task_ids, card_id })
}

/// "Bring back now" through the review step (O6 U5). Blocking.
fn bring_back_now(
    services: &ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    choices: &[BringBackChoice],
) -> Result<Asked, BringError> {
    let lock = hub.review_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let bring = |trigger| {
        bring_back_stored(&services.env, store, hub, chat, trigger, choices).map(Asked::Brought)
    };
    let next = review::clicked(services, store, chat, hub.mode(chat))?;
    if next != Clicked::Nothing && !choices.is_empty() {
        let task_open = has_open_task(store, chat)?;
        check_choices(&services.env, store, chat, choices, task_open)?;
    }
    match next {
        Clicked::Nothing => Ok(Asked::Brought(BringOutcome::Nothing)),
        Clicked::Bring => bring(BringTrigger::Click),
        Clicked::Answered {
            task_ids,
            consented_risky_paths,
        } => bring(BringTrigger::Answered {
            task_ids: &task_ids,
            consented_risky_paths: &consented_risky_paths,
        }),
        Clicked::Pending { task_ids, card_id } => Ok(Asked::Review { task_ids, card_id }),
        Clicked::Card(card) => Ok(held_on(store, hub, chat, *card)?),
    }
}

/// Fails with `unknownCard` unless `card_id` is the chat's pending review card (O6 A2). Blocking.
fn pending_review(
    store: &Store,
    chat: &ChatId,
    card_id: &str,
) -> Result<review::StoredCard, ChatError> {
    ReviewBook::read(store, chat)?
        .pending()
        .filter(|card| card.card_id == card_id)
        .cloned()
        .ok_or(ChatError::Reason(InvalidParamsReason::UnknownCard))
}

/// The user's answer to the pending review card, stored before anything it starts (O6 A2 to A6). Blocking.
fn answer_review(
    services: &ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    params: &ReviewAnswerParams,
) -> Result<Result<Asked, BringError>, ChatError> {
    let lock = hub.review_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let card = pending_review(store, chat, &params.card_id)?;
    let bring = params.answer == ReviewAnswer::BringBack;
    if bring && !card.opened_enough(params.opened.as_deref().unwrap_or_default()) {
        return Err(ChatError::Reason(InvalidParamsReason::SectionsNotOpened));
    }
    if bring {
        match review::checked_answer(services, store, chat, &card, hub.mode(chat)) {
            Ok(None) => {}
            Ok(Some(newer)) => return Ok(Ok(held_on(store, hub, chat, *newer)?)),
            Err(e) => return Ok(Err(e)),
        }
    }
    let record = review::answered(store, &card, params.answer);
    store.append_task(chat, &record)?;
    let event = review::answered_event(&record);
    append_and_publish(store, hub, chat, event.into_iter().collect())?;
    if !bring {
        return Ok(Ok(Asked::Kept));
    }
    let trigger = BringTrigger::Answered {
        task_ids: &card.task_ids,
        consented_risky_paths: &card.risky_paths,
    };
    Ok(bring_back_stored(&services.env, store, hub, chat, trigger, &[]).map(Asked::Brought))
}

/// What became of the waiting tasks; `None` when there were none.
fn brought_result(asked: Asked) -> Option<TaskBringBackResult> {
    let (task_ids, brought_back, reason, review_card_id) = match asked {
        Asked::Kept | Asked::Brought(BringOutcome::Nothing) => return None,
        Asked::Review { task_ids, card_id } => (task_ids, false, None, Some(card_id)),
        Asked::Brought(BringOutcome::Brought { task_ids, .. }) => (task_ids, true, None, None),
        Asked::Brought(BringOutcome::Held(held)) => (held.task_ids, false, Some(held.reason), None),
    };
    Some(TaskBringBackResult {
        task_ids,
        brought_back,
        reason,
        review_card_id,
    })
}

/// The answer of `task.bringBack` and `review.answer` (P2.8 H3, O6 P3, P5).
fn asked_result(
    hub: &ChatHub,
    chat: &ChatId,
    asked: Result<Asked, BringError>,
) -> Result<Value, ChatError> {
    let result = match asked {
        Ok(Asked::Kept) => return Ok(Value::Object(Map::new())),
        Ok(asked) => brought_result(asked)
            .ok_or(ChatError::Reason(InvalidParamsReason::NoTaskToBringBack))?,
        Err(BringError::ReadOnly) => return Err(ChatError::Reason(InvalidParamsReason::ReadOnly)),
        Err(BringError::BadChoice) => {
            return Err(ChatError::Reason(InvalidParamsReason::BadChoice));
        }
        Err(BringError::KeepNeedsAll) => {
            return Err(ChatError::Reason(InvalidParamsReason::KeepNeedsAll));
        }
        Err(BringError::Store(e)) => return Err(e.into()),
        Err(BringError::Workspace(e)) => {
            if let WorkspaceError::Damaged { record, .. } = &e {
                broadcast_workspace(hub, chat, record);
            }
            tracing::warn!(chat = %chat, error = %e, "the chat's tasks could not be brought back");
            return Err(ChatError::Internal);
        }
    };
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// `review.answer` (O6 A, P3): the pending review card answered as Bring back or Keep in the private copy, under the run lock.
pub async fn review_answer(
    shared: &Arc<Shared>,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let p: ReviewAnswerParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let store = Arc::clone(&shared.store);
    let (target, card_id) = (id.clone(), p.card_id.clone());
    blocking(move || pending_review(&store, &target, &card_id)).await??;
    let hub = Arc::clone(&shared.chats);
    let claim = hub.claim_bring(&id).map_err(ChatError::Reason)?;
    let release = Release {
        hub: Arc::clone(&hub),
        chat: id.clone(),
        claim,
    };
    let shared = Arc::clone(shared);
    let target = id.clone();
    let asked = blocking(move || {
        let services = workspaces::review_services(&shared);
        answer_review(&services, &shared.store, &shared.chats, &target, &p)
    })
    .await??;
    drop(release);
    asked_result(&hub, &id, asked)
}

/// One path's diff over the pending card's change, in K4's order of checks, or `None` when a failed check needs the chat's claim (O6 K4). Blocking.
fn read_diff(
    env: &svapna_agent::workspace::WorkspaceEnv,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    params: &ReviewDiffParams,
    claimed: bool,
    rules: &crate::changes::Rules,
) -> Result<Option<ReviewDiffResult>, ChatError> {
    use svapna_protocol::WorkspaceState;
    let read_only = store.read_workspace(chat)?.is_some_and(|r| {
        matches!(
            r.state,
            WorkspaceState::ReadOnly | WorkspaceState::Failed | WorkspaceState::Damaged
        )
    });
    if read_only {
        return Err(ChatError::Reason(InvalidParamsReason::ReadOnly));
    }
    let card = pending_review(store, chat, &params.card_id)?;
    match svapna_agent::workspace::review_diff(
        env,
        store,
        chat,
        (card.base_commit.as_deref(), &card.head_commit),
        &params.path,
        params.reveal.unwrap_or(false),
        claimed,
        &|path| rules.hidden(path),
    ) {
        Ok(Some(diff)) => Ok(Some(diff)),
        Ok(None) => Err(ChatError::Reason(InvalidParamsReason::UnknownPath)),
        Err(WorkspaceError::Damaged { record, .. }) => {
            broadcast_workspace(hub, chat, &record);
            Err(ChatError::Reason(InvalidParamsReason::ReadOnly))
        }
        Err(WorkspaceError::Unclaimed(_)) => Ok(None),
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "a review card's diff could not be read");
            Err(ChatError::Internal)
        }
    }
}

/// `review.diff` (O6 K4, P4): read from the card's commits, so it runs beside the next task and claims the chat only to restore or mark a clone that fails its checks.
pub async fn review_diff(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ReviewDiffParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let p = Arc::new(p);
    let read = |claimed| {
        let (shared, id, p) = (Arc::clone(shared), id.clone(), Arc::clone(&p));
        blocking(move || {
            let env = workspaces::env(&shared);
            let rules = crate::changes::Rules::of(&shared, &id)?;
            read_diff(&env, &shared.store, &shared.chats, &id, &p, claimed, &rules)
        })
    };
    let mut diff = read(false).await??;
    if diff.is_none() {
        let hub = Arc::clone(&shared.chats);
        let Ok(claim) = hub.claim_bring(&id) else {
            tracing::warn!(chat = %id, "a review card's diff was not read: a check of the clone couldn't be repeated while the chat was busy");
            return Err(ChatError::Internal);
        };
        let _release = Release {
            hub,
            chat: id.clone(),
            claim,
        };
        diff = read(true).await??;
    }
    let diff = diff.ok_or(ChatError::Internal)?;
    serde_json::to_value(diff).map_err(|_| ChatError::Internal)
}

/// `task.bringBack` (P2.8 H3, O6 U5): every finished task of the chat not yet brought back, in one change, under the run lock, unless a review card comes first; its event goes out before the answer, and a refusal that repeats the last one sends none (R1.2).
pub async fn task_bring_back(
    shared: &Arc<Shared>,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let p: TaskBringBackParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    let choices = p.choices.unwrap_or_default();
    known_plain(shared, &id).await?;
    let hub = Arc::clone(&shared.chats);
    let claim = hub.claim_bring(&id).map_err(ChatError::Reason)?;
    let release = Release {
        hub: Arc::clone(&hub),
        chat: id.clone(),
        claim,
    };
    let shared = Arc::clone(shared);
    let target = id.clone();
    let asked = blocking(move || {
        let services = workspaces::review_services(&shared);
        bring_back_now(&services, &shared.store, &shared.chats, &target, &choices)
    })
    .await?;
    drop(release);
    asked_result(&hub, &id, asked)
}

/// `rules.status` to every connection, latest-only per project (P2.4 R7).
pub fn broadcast_rules_status(hub: &ChatHub, status: &RulesStatusParams) {
    let line = notification_line(method::RULES_STATUS, serde_json::to_value(status).ok());
    hub.broadcast(
        &format!("{}:{}", method::RULES_STATUS, status.project_id),
        method::RULES_STATUS,
        &line,
    );
}

/// A method's params as `T`, or a plain -32602.
pub fn params_as<T: serde::de::DeserializeOwned>(params: Option<&Value>) -> Result<T, ChatError> {
    params
        .filter(|p| p.is_object())
        .cloned()
        .and_then(|p| serde_json::from_value(p).ok())
        .ok_or(ChatError::InvalidParams)
}

/// `permission.answer` (P2.4 A3, N2): the first valid answer goes to the waiting call, and the answer follows its new verdict and rule write.
pub async fn permission_answer(
    shared: &Shared,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let p: PermissionAnswerParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let tx = shared
        .chats
        .take_answer(&id, &p.ask_id, p.answer)
        .map_err(ChatError::Reason)?;
    let (reply, result) = oneshot::channel();
    tx.send(AnswerRequest {
        answer: p.answer,
        reply,
    })
    .map_err(|_| ChatError::Reason(InvalidParamsReason::NotPending))?;
    let result = result
        .await
        .map_err(|_| ChatError::Reason(InvalidParamsReason::NotPending))?;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// Stores a chat's mode as a `modeChanged` record, sets it and publishes it, under the chat's write lock (P2.4 M2). Blocking.
fn store_mode(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    mode: ChatMode,
) -> Result<(), StoreError> {
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let event = ChatEvent::ModeChanged { mode };
    let stored = store.append_message_quiet(chat, &records::record_body(&event, Map::new()))?;
    let waited_for = hub.waits_for(chat);
    hub.set_mode(chat, mode);
    hub.publish_event(chat, &stored, &event);
    if hub.waits_for(chat) != waited_for {
        // b7 PL4: another mode than Plan answers the plan.
        let state = store.chat_meta(chat)?.state;
        hub.broadcast_state(chat, state, stored.seq, store.sidebar_fields(chat));
    }
    Ok(())
}

/// `chat.setModel` (Claude C4 S1, S8): a `modelChanged` record, which the chat's next request follows, then the model new chats start on.
pub async fn set_model(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ChatSetModelParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let task_shared = Arc::clone(shared);
    let result = blocking(move || store_model(&task_shared, &id, &p.model)).await??;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// Blocking.
fn store_model(
    shared: &Shared,
    chat: &ChatId,
    model: &str,
) -> Result<ChatSetModelResult, ChatError> {
    let (store, hub, models) = (&shared.store, &shared.chats, &shared.models);
    let _picking = models.picking();
    let meta = store.chat_meta(chat)?;
    if !OFFERED_MODELS.contains(&model) && models.first_of(&meta).as_deref() != Some(model) {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownModel));
    }
    let before = models.of_chat(&meta, hub);
    if before.as_deref() == Some(model) {
        return Ok(ChatSetModelResult::default());
    }
    let lock = hub.write_lock(chat);
    let guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let event = ChatEvent::ModelChanged {
        model: model.to_owned(),
        before,
    };
    let stored = store.append_message_quiet(chat, &records::record_body(&event, Map::new()))?;
    hub.set_model(chat, Some(model.to_owned()));
    hub.publish_event(chat, &stored, &event);
    if !shared.services.provider.capabilities(model).images && hub.return_pictures(chat) {
        persist_queue_held(store, hub, chat);
    }
    drop(guard);
    let kept = models.start_chats_on(store, model).err();
    if let Some(error) = &kept {
        tracing::warn!(%chat, %error, "the model of new chats couldn't be stored");
    }
    Ok(ChatSetModelResult {
        new_chats_keep_theirs: kept.map(|_| true),
    })
}

/// `chat.setThinkingLevel` (TH5, b5 TL2): a `thinkingLevelChanged` record, which the chat's next request follows.
pub async fn set_thinking_level(
    shared: &Arc<Shared>,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let p: ChatSetThinkingLevelParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &id).await?;
    let task_shared = Arc::clone(shared);
    blocking(move || store_level(&task_shared, &id, &p.level)).await??;
    serde_json::to_value(ChatSetThinkingLevelResult {}).map_err(|_| ChatError::Internal)
}

/// Blocking.
fn store_level(shared: &Shared, chat: &ChatId, level: &str) -> Result<(), ChatError> {
    let (store, hub) = (&shared.store, &shared.chats);
    let meta = store.chat_meta(chat)?;
    let model = shared.models.of_chat(&meta, hub);
    let model = model.filter(|_| meta.kind != ChatKind::Onboarding);
    let model = model.filter(|model| has_level(model, level));
    let model = model.ok_or(ChatError::Reason(InvalidParamsReason::UnsupportedLevel))?;
    let pick = (level_of(&model, None) != Some(level)).then(|| level.to_owned());
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if hub.thinking(chat) == pick {
        return Ok(());
    }
    let event = ChatEvent::ThinkingLevelChanged {
        level: pick.clone(),
    };
    let stored = store.append_message_quiet(chat, &records::record_body(&event, Map::new()))?;
    hub.set_thinking(chat, pick);
    hub.publish_event(chat, &stored, &event);
    Ok(())
}

/// The mode's wire name, for the diagnostics log.
const fn mode_name(mode: ChatMode) -> &'static str {
    match mode {
        ChatMode::Ask => "ask",
        ChatMode::AcceptEdits => "acceptEdits",
        ChatMode::Auto => "auto",
        ChatMode::Plan => "plan",
    }
}

/// `chat.create`'s blocking part (O8 F): the chat, then its first mode, with no connection seeing it in between.
pub fn create(
    shared: &Shared,
    project: &ProjectId,
    folder: &str,
    kind: NewChatKind,
    maker: Option<u64>,
) -> Result<ChatMeta, StoreError> {
    let (store, hub) = (&shared.store, &shared.chats);
    let chat = store.new_chat_id()?;
    // Before the chat's folder exists, so a listing that finds the folder finds it hidden.
    let _creating = Creating::new(hub, &chat);
    let start_model = shared.models.for_new_chat(store, hub);
    let start_model = start_model.map_or(StartModel::Open, StartModel::Named);
    let meta = store.create_chat_on(&chat, project, folder, kind.into(), start_model)?;
    hub.lock().chats.entry(chat.clone()).or_default().maker = maker;
    if let Some(hook) = hub.creating_hook.get() {
        hook(&chat);
    }
    let config = shared.project_configs.view(project);
    let FirstMode {
        mut mode,
        mut not_taken,
    } = auto::first_mode(kind, &config, shared.auto.check(project));
    let mut error = None;
    if mode != ChatMode::Ask
        && let Err(e) = store_mode(store, hub, &chat, mode)
    {
        mode = ChatMode::Ask;
        not_taken = Some(DefaultNotTaken::WriteFailed);
        error = Some(e);
    }
    if let Some(reason) = not_taken {
        tracing::info!(
            chat = %chat,
            project = %project,
            default = config.acknowledged.map_or("unknown", |c| mode_name(c.default_mode)),
            mode = mode_name(mode),
            reason = reason.as_str(),
            error = error.map(tracing::field::display),
            "a new chat didn't take its project's default mode"
        );
    }
    Ok(meta)
}

/// `chat.setMode` (P2.4 M2): a `modeChanged` record, then the next verdict uses it.
pub async fn set_mode(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ChatSetModeParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known_plain(shared, &id).await?;
    let task_shared = Arc::clone(shared);
    let mode = p.mode;
    blocking(move || -> Result<(), ChatError> {
        // A3 M7: Auto only where it is offered and the notice is acknowledged; leaving it always works.
        if mode == ChatMode::Auto {
            crate::auto::check_auto(&task_shared, &id)?;
        }
        store_mode(&task_shared.store, &task_shared.chats, &id, mode)?;
        crate::auto::refresh(&task_shared, &id);
        Ok(())
    })
    .await??;
    serde_json::to_value(ChatSetModeResult {}).map_err(|_| ChatError::Internal)
}

/// `chat.rename` (pol6 RN6): the user's own name for a chat, in any state of it, with no record in its transcript.
pub async fn rename(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ChatRenameParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known_plain(shared, &id).await?;
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let title = blocking(move || -> Result<Option<String>, ChatError> {
        if store.is_being_deleted(&id) || hub.is_deleting(&id) {
            return Err(ChatError::Reason(InvalidParamsReason::UnknownChat));
        }
        let title = store.rename_chat(&id, &p.name)?;
        // A run may begin or end meanwhile, and only the last state sent is kept for a slow client.
        let mut meta = store.chat_meta(&id)?;
        loop {
            // An absent title says nothing, so one that is gone is sent empty.
            let (active, title_now) = store.sidebar_fields(&id);
            let fields = (active, title_now.or_else(|| Some(String::new())));
            hub.broadcast_state(&id, meta.state, meta.last_seq, fields);
            let now = store.chat_meta(&id)?;
            if now.state == meta.state && now.shown_title() == meta.shown_title() {
                return Ok(title);
            }
            meta = now;
        }
    })
    .await??;
    serde_json::to_value(ChatRenameResult { title }).map_err(|_| ChatError::Internal)
}

/// A refusal outside the rules list, where an unreadable file has no such rule (P2.4 AU3).
fn rules_error(e: RulesError) -> ChatError {
    match e {
        RulesError::Unreadable => ChatError::Reason(InvalidParamsReason::UnknownRule),
        e => crate::rules::refused(e),
    }
}

/// `rules.remove`: from a prompt's Undo, exactly one allow rule out and `permissionRuleUndone` in its chat (P2.4 AU3); else from the rules list (O9 RW3).
pub async fn rules_remove(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: RulesRemoveParams = params_as(params)?;
    let project = ProjectId::parse(&p.project_id).map_err(|_| ChatError::InvalidParams)?;
    let (chat, ask_id) = match (p.chat_id, p.ask_id) {
        (Some(chat), Some(ask)) => (chat, ask),
        (None, None) => return crate::rules::remove(shared, project, p.rule_id).await,
        _ => return Err(ChatError::InvalidParams),
    };
    let chat = ChatId::parse(&chat).map_err(|_| ChatError::InvalidParams)?;
    known(shared, &chat).await?;
    let rules = Arc::clone(&shared.rules);
    let rule_id = p.rule_id.clone();
    blocking(move || rules.remove_allow(&project, &rule_id))
        .await?
        .map_err(rules_error)?;
    let store = Arc::clone(&shared.store);
    let hub = Arc::clone(&shared.chats);
    let event = ChatEvent::PermissionRuleUndone {
        ask_id,
        rule_id: p.rule_id,
    };
    blocking(move || append_and_publish(&store, &hub, &chat, vec![event])).await??;
    serde_json::to_value(RulesRemoveResult::default()).map_err(|_| ChatError::Internal)
}

/// `rules.acknowledge` (P2.4 R7): records the hash the user saw, only if it is still the file's.
pub async fn rules_acknowledge(
    shared: &Shared,
    params: Option<&Value>,
) -> Result<Value, ChatError> {
    let p: RulesAcknowledgeParams = params_as(params)?;
    let project = ProjectId::parse(&p.project_id).map_err(|_| ChatError::InvalidParams)?;
    let rules = Arc::clone(&shared.rules);
    blocking(move || rules.acknowledge(&project, p.hash.as_deref()))
        .await?
        .map_err(rules_error)?;
    serde_json::to_value(RulesAcknowledgeResult {}).map_err(|_| ChatError::Internal)
}
