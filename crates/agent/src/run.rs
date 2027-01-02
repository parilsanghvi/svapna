//! The agent loop (P1.4 L1 to L7, H1 to H8; P2.4 L1 to L10, A1 to A7, N1 to N4); every event is stored before it is sent (N3).

mod call;
mod completion;
mod escalate;
mod gate;
mod memory_tools;
pub(crate) mod onboarding;
pub(crate) mod outside;
mod stops;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_policy::Engine;
use svapna_protocol::{
    AuthCause, AuthStop, AutoDegraded, ChatEvent, ChatMode, DeclineStop, HarnessNoteKind,
    LimitStop, MessageRole, OutsideLine, PermissionAnswer, PermissionAnswerResult, ProviderId,
    ReadOnlyReason, ResumeCause, RetryingReason, Secret, StopReason, TaskActionResult,
    TaskClosedAs, TaskClosedBy, TaskRunState, ToolResultOutcome,
};
use svapna_provider::levels::level_of;
use svapna_provider::{
    AttemptErrorKind, AttemptFailure, CacheUse, CallOptions, CallRequest, Clock, Event, FinishKind,
    Provider, ProviderError, RetryReason, ToolOutcome, Usage, provider_of,
};
use svapna_store::{
    Appended, ChatId, ChatState, ContextBudgets, Looked, ModelCall, NoRoom, Pass, Place, ProjectId,
    QUEUE_ID_FIELD, QueueEntry, Store, StoreError, WorkspaceRecord, rfc3339_utc,
};
use tokio::sync::{oneshot, watch};

use crate::cancel::CancelToken;
use crate::context::{ANSWER_RESERVE_TOKENS, Slots, check_budgets, system_instruction};
use crate::copy;
use crate::gate as gates;
use crate::history::ChatHistory;
use crate::limit;
use crate::memory::{self, FinishedMemory, RunMemory, RunView, StartMemory};
use crate::project_config::{ProjectConfigBook, project_config_summary};
use crate::records::{
    DECLINED, FINISH_KIND_FIELD, MODEL_COPY_FIELD, MODEL_FIELD, MODEL_LEFT, PROVIDER_FIELD,
    TEXT_FIELD, record_body,
};
use crate::rules::RulesBook;
use crate::shell::{AgentJob, Shell};
use crate::tail::mark_stop;
use crate::task::{self, CloseError, CloseKind};
use crate::tools::propose_plan::plan_text;
use crate::tools::{self, FINISH_TASK, PROPOSE_PLAN, finish_task};
use crate::workspace::{TakenTree, WorkspaceEnv, WorkspaceError};

use escalate::Escalated;
use gate::{Begun, Gated};
pub use outside::OutsideTools;

/// Text deltas of one part are coalesced into one record per window (M8, H30).
pub const DELTA_WINDOW: Duration = Duration::from_millis(100);

pub use crate::tail::INTERRUPTED_BY_USER;

/// While a run is going, `meta.json` is written at most this often, on the run's clock (P1.5 M3, W14).
pub const META_WRITE_INTERVAL: Duration = Duration::from_secs(1);

/// A request is counted once its estimate is over this share of the model's context size (Claude C1 N11).
const COUNT_FROM_PERCENT: u128 = 85;

/// A test-only hook the tools call at each file entry and each 64 KB read (P1.5 W15).
pub type ToolHook = Arc<dyn Fn() + Send + Sync>;

/// K2: this many identical failing calls in a row stop the run.
pub const REPEAT_LIMIT: u32 = 3;

/// The meter role of the agent's own calls.
const WAKE_ROLE: &str = "wake";

/// Where stored events go: the daemon sends them to the chat's subscribers (M4, M5).
pub trait EventSink: Send + Sync {
    /// Sends one stored event.
    fn publish(&self, chat_id: &ChatId, stored: &Appended, event: &ChatEvent);

    /// Called just before the final `taskState` is published, so a reacting client can send at once.
    fn finish(&self, chat_id: &ChatId) {
        let _ = chat_id;
    }

    /// As [`EventSink::finish`], with the chat state the final record leaves (P1.6 Q5, Q7).
    fn run_ended(&self, chat_id: &ChatId, state: ChatState) {
        let _ = state;
        self.finish(chat_id);
    }

    /// svapna's own close is stored, so no Stop is accepted any more (P2.5 AO1).
    fn closing(&self, chat_id: &ChatId) {
        let _ = chat_id;
    }

    /// Whether a queued message is pending, so the reminder stays unused (P2.5 R1).
    fn has_queued(&self, chat_id: &ChatId) -> bool {
        let _ = chat_id;
        false
    }

    /// The model the user changed the chat to, as it changes; `None` in it while the chat has the model it was created on (Claude C4 S2).
    fn model_watch(&self, chat_id: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        let _ = chat_id;
        None
    }

    /// The thinking level the user picked for the chat, as it changes; `None` in it while there is no pick (TH6).
    fn thinking_watch(&self, chat_id: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        let _ = chat_id;
        None
    }

    /// The place in the history from which on Claude takes its own reasoning in this task, once it refused some (Claude C3 R4).
    fn reasoning_from(&self, chat_id: &ChatId, task_id: &str) -> Option<usize> {
        let _ = (chat_id, task_id);
        None
    }

    /// Claude refused the reasoning before this place of the task's history (Claude C3 R3).
    fn reasoning_refused(&self, chat_id: &ChatId, task_id: &str, before: usize) {
        let _ = (chat_id, task_id, before);
    }

    /// Whether this model refused the setting that asks for notes (Claude C3 T2).
    fn are_notes_refused(&self, model: &str) -> bool {
        let _ = model;
        false
    }

    /// This model refused that setting.
    fn notes_refused(&self, model: &str) {
        let _ = model;
    }

    /// Whether the user has stored a key for this provider.
    fn has_key(&self, provider: ProviderId) -> bool {
        let _ = provider;
        true
    }

    /// The chat's workspace record changed, as when a close found it damaged (P2.2 S2).
    fn workspace_changed(&self, chat_id: &ChatId, record: &WorkspaceRecord) {
        let _ = (chat_id, record);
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

    /// Held across each append and its publish, so subscribers get every writer's events in `seq` order.
    fn write_lock(&self, chat_id: &ChatId) -> Option<Arc<Mutex<()>>> {
        let _ = chat_id;
        None
    }

    /// The chat's permission mode now, read before each verdict (P2.4 M2).
    fn mode(&self, chat_id: &ChatId) -> ChatMode {
        let _ = chat_id;
        ChatMode::Ask
    }

    /// Holds a prompt so `permission.answer` can reach it (P2.4 A1, A2); `None` when nothing can answer.
    fn open_ask(&self, chat_id: &ChatId, ask: OpenAsk) -> Option<oneshot::Receiver<AnswerRequest>> {
        let _ = (chat_id, ask);
        None
    }

    /// The prompt ended: answered, or cancelled by a Stop (P2.4 A3, A4).
    fn close_ask(&self, chat_id: &ChatId, ask_id: &str) {
        let _ = (chat_id, ask_id);
    }

    /// Whether a prompt is pending changed with the record at `last_seq` (P2.4 A2).
    fn pending_ask_changed(&self, chat_id: &ChatId, pending: bool, last_seq: u64) {
        let _ = (chat_id, pending, last_seq);
    }

    /// Every lasting cause that makes Auto act like Ask for the chat, in A3 D1's order, whatever its mode. Blocking.
    fn auto_degraded(&self, chat_id: &ChatId) -> Vec<AutoDegraded> {
        let _ = chat_id;
        Vec::new()
    }

    /// A gate run is about to start: Mark done may cancel it through `cancel` (O3 M2).
    fn open_gate(&self, chat_id: &ChatId, cancel: Arc<CancelToken>) {
        let _ = (chat_id, cancel);
    }

    /// The gate run's checks are over: the Mark done that came first, if any; none is taken after this (O3 M2, M4).
    fn close_gate(&self, chat_id: &ChatId) -> Option<MarkDone> {
        let _ = chat_id;
        None
    }

    /// The chat's mode as it changes, so a judge call in flight can be dropped (A3 M9); `None` when nothing reports changes.
    fn mode_watch(&self, chat_id: &ChatId) -> Option<tokio::sync::watch::Receiver<ChatMode>> {
        let _ = chat_id;
        None
    }
}

/// A prompt the daemon holds while the loop waits on it (P2.4 A1, A2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAsk {
    /// The prompt's id.
    pub ask_id: String,
    /// Whether Always allow is offered; `permission.answer` with it otherwise gets `notOffered`.
    pub always_allow: bool,
    /// The answers offered (A3 P1); any other gets `notOffered`. Empty offers every answer but an unoffered Always allow.
    pub offers: Vec<PermissionAnswer>,
    /// The chat's mode when the prompt was raised (A3 P10).
    pub mode: ChatMode,
    /// Whether only allow once and deny are taken from the moment the chat is in Plan (b7 MD4).
    pub narrows_in_plan: bool,
}

/// The first valid answer to a prompt, with where its method result goes once the call is judged again (P2.4 A3).
#[derive(Debug)]
pub struct AnswerRequest {
    /// The answer.
    pub answer: PermissionAnswer,
    /// The `permission.answer` result.
    pub reply: oneshot::Sender<PermissionAnswerResult>,
}

/// A `task.markDone` that cancelled a gate run (O3 M2).
#[derive(Debug)]
pub struct MarkDone {
    /// Where the method's answer goes, once the close is stored or failed.
    pub reply: oneshot::Sender<Result<TaskActionResult, MarkDoneFault>>,
}

/// Why a Mark done during a gate closed nothing (O3 M2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkDoneFault {
    /// The commit failed, with its reason.
    Commit(String),
    /// Quit came before the commit.
    Quit,
}

/// Whether the chat's workspace takes edits, writes and shell commands (P2.4 N1 to N3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writable {
    /// A ready clone.
    Yes,
    /// Read-only, with the reason and its copy (P2.2 N1, W7, G4).
    No {
        /// The read-only reason; `None` for a failed or damaged clone.
        reason: Option<ReadOnlyReason>,
        /// The copy the call's error result gives.
        message: String,
    },
}

/// The chat's workspace for a run (P2.2 T2, T3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunWorkspace {
    /// The chat's project, whose rules apply (P2.4 R1).
    pub project_id: ProjectId,
    /// The folder the user picked.
    pub folder: PathBuf,
    /// The clone's root, or the picked folder for a read-only chat.
    pub root: PathBuf,
    /// The start folder relative to `root`, `/`-separated, empty for the root.
    pub start: String,
    /// Whether edits, writes and shell commands may run.
    pub writable: Writable,
}

/// The future [`InitGit::init_git`] returns.
pub type InitFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<RunWorkspace, String>> + Send>>;

/// `git init` and a clone for a chat on a folder that is not a git repo, after the user said yes (P2.4 N2, P2.2 N3).
pub trait InitGit: Send + Sync {
    /// Initialises git in the chat's folder, makes its clone, waits until it is ready and records the task's start commit (P2.5 O2); the error is the copy the call gets.
    fn init_git(&self, chat: ChatId, folder: PathBuf, task_id: String) -> InitFuture;
}

/// Reads the keys svapna holds, for the shell's environment (P2.3 E2); `None` when the keychain can't be read.
pub type HeldKeysSource = Arc<dyn Fn() -> Option<Vec<Secret>> + Send + Sync>;

/// What the tools of a run use besides the store (P2.4 L1, T4).
pub struct RunServices {
    /// Every project's rules (R).
    pub rules: Arc<RulesBook>,
    /// Every project's config: the gate's checks (O1 I1) and the summary in the context (O1 X).
    pub project_configs: Arc<ProjectConfigBook>,
    /// The permission engine.
    pub engine: Engine,
    /// The shell found at daemon start or when the workspace became ready (P2.3 B3).
    pub shell: Arc<Shell>,
    /// The daemon's agent job (P2.3 J2).
    pub agent_job: Arc<AgentJob>,
    /// The keys svapna holds (P2.3 E2).
    pub held_keys: HeldKeysSource,
    /// `shell.timeout_seconds` as read when the daemon started.
    pub shell_timeout: u32,
    /// `shell.max_timeout_seconds` as read when the daemon started (T4, Q3).
    pub shell_max_timeout: u32,
    /// The user profile folder (P2.1 R2).
    pub profile: PathBuf,
    /// The init offer's yes (N2).
    pub init_git: Arc<dyn InitGit>,
    /// The workspace operations' inputs, for the close and the reminder (P2.5 C1, R1).
    pub workspace_env: WorkspaceEnv,
    /// The judge and Auto's test inputs (A3).
    pub auto: crate::auto::AutoServices,
    /// The gate's completion judge (O5 L5).
    pub completion: Arc<dyn gates::EndCheck>,
    /// The gate's test hooks (O3).
    pub gate: crate::gate::GateSeams,
    /// The outside tool servers; `None` for a run that never gets their tools (V2.6 MCP3).
    pub outside: Option<OutsideTools>,
}

impl RunServices {
    /// What the output of a command must not show besides svapna's own keys (V2.6 MCP3 S3). Blocking.
    pub(crate) fn values_to_hide(&self, project: &ProjectId) -> Vec<Secret> {
        self.outside
            .as_ref()
            .map_or_else(Vec::new, |tools| tools.book.values_to_hide(project))
    }
}

impl std::fmt::Debug for RunServices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunServices")
            .field("shell", &self.shell)
            .field("shell_timeout", &self.shell_timeout)
            .field("shell_max_timeout", &self.shell_max_timeout)
            .finish_non_exhaustive()
    }
}

/// The settings a run takes from config (L4, V3, C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSettings {
    /// The chat's model; `None` while there is no key to give it one (Claude C3 M1, K6).
    pub model: Option<String>,
    /// `agent.layer1_retries`.
    pub layer1_retries: u32,
    /// `context.budget_tokens.*`.
    pub budgets: ContextBudgets,
    /// The history's budget for a model that has its own (b5 BM2).
    pub history_tokens: BTreeMap<String, u64>,
}

impl RunSettings {
    /// The budgets of a request to `model` (b5 BM5).
    fn budgets_of(&self, model: &str) -> ContextBudgets {
        let own = self.history_tokens.get(model).copied();
        ContextBudgets {
            history: own.unwrap_or(self.budgets.history),
            ..self.budgets
        }
    }
}

/// Which loop a run takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RunMode {
    /// A chat's task.
    #[default]
    Chat,
    /// An onboarding chat's one run (O7 R), which stores its own first record and task.
    Onboarding {
        /// `onboarding.md`'s version, for the task record.
        prompt_version: u32,
    },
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
    /// Which loop it takes.
    pub mode: RunMode,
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
    /// The chat's workspace (P2.2, P2.4 T5, N).
    pub workspace: RunWorkspace,
    /// Rules, engine, shell and the init offer (P2.4).
    pub services: Arc<RunServices>,
    /// Where the task's memory is read from (M3 IF4).
    pub memory: RunMemory,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    /// A turn had no tool call (T2).
    Waiting,
    /// `finish_task` closed the task (P2.5 C1).
    Finished,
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

/// Canonical JSON for comparing arguments (K2): object keys sorted at every level.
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

/// The K2 breaker: identical failing calls in a row, counted only over calls that ran (G4, H8).
#[derive(Debug, Default)]
struct RepeatGuard {
    last: Option<(String, String)>,
    count: u32,
}

impl RepeatGuard {
    /// True when this call is the third identical failure in a row.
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
    Finished(String, FinishKind),
    Error(ProviderError),
    /// The user stopped the answer mid-call (P1.5 S2, S3).
    Cancelled,
    /// The chat's model changed while nothing of an answer had come, so the next request goes to the new one (Claude C4 S3).
    Moved,
    /// The user's own daily limit left no room to send the request again (b6 W2, L5).
    NoRoom(NoRoom),
}

/// One model call's outcome.
struct Turn {
    message_id: Option<String>,
    calls: Vec<TurnCall>,
    /// What it said it does between its calls, each with its part's place (Claude C3 T1).
    notes: Vec<(usize, String)>,
    /// Whether it wrote any visible text.
    said: bool,
    ending: Ending,
    usage: Usage,
}

impl Turn {
    /// A call that was never sent, because the chat's model had changed.
    fn moved(message_id: Option<String>) -> Self {
        Self {
            message_id,
            calls: Vec::new(),
            notes: Vec::new(),
            said: false,
            ending: Ending::Moved,
            usage: Usage::default(),
        }
    }

    /// Whether it failed before anything of an answer came, so that another model may be asked instead (Claude C4 S3).
    fn failed_early(&self) -> bool {
        let has_failed = matches!(&self.ending, Ending::Error(error) if !matches!(
            error,
            ProviderError::Declined { .. }
                | ProviderError::Blocked { .. }
                | ProviderError::MalformedToolCall
        ));
        let last = self.usage.failures.last();
        let status = last.and_then(|failure| failure.http_status);
        // An answer that broke off may have been paid for (Claude C2 CN4).
        let has_begun = status.is_some_and(|status| (200..300).contains(&status));
        let is_empty = self.calls.is_empty() && self.notes.is_empty() && !self.said;
        has_failed && is_empty && !has_begun
    }
}

/// Resolves when the chat's model is no longer `from`; never when nothing reports changes.
async fn model_left(watch: &mut Option<watch::Receiver<Option<String>>>, from: &str) {
    let Some(rx) = watch else {
        return std::future::pending().await;
    };
    loop {
        let is_left = rx.borrow_and_update().as_deref().is_some_and(|m| m != from);
        if is_left {
            return;
        }
        if rx.changed().await.is_err() {
            return std::future::pending().await;
        }
    }
}

/// What became of a plan the model proposed (b7 PL2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proposed {
    Stored,
    LeftPlan,
    Stopped,
}

/// The text so far of each part of a model message.
type TextParts = BTreeMap<usize, String>;

/// A text delta waiting for its window to close (M8).
struct PendingDelta {
    part_index: usize,
    text: String,
    deadline: Duration,
}

/// What a stopped run needs to go on, for the window (Claude C3 K6, D1).
#[derive(Default)]
struct WayOn {
    auth: Option<AuthStop>,
    declined: Option<DeclineStop>,
    limit: Option<LimitStop>,
}

impl WayOn {
    fn with_key(cause: AuthCause, provider: Option<ProviderId>) -> Self {
        Self {
            auth: Some(AuthStop { cause, provider }),
            ..Self::default()
        }
    }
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
    /// The run's Stop signal, checked under the write lock before a terminal record (B2).
    cancel: Arc<CancelToken>,
    /// When meta.json was last written, on that clock.
    meta_written: Option<Duration>,
    /// Calls that got a verdict, by call id: the `action` their result record keeps for A3 J1.
    verdicted: HashMap<String, Value>,
    /// A3 R2's check: where the live task state goes after each append.
    live_book: Option<Arc<std::sync::Mutex<Option<crate::auto::AutoBook>>>>,
    /// O3 R5's check, as `live_book`.
    live_gate: Option<Arc<std::sync::Mutex<Option<crate::gate::GateBook>>>>,
    /// The connections to outside tools, which end with a Stop and with the task (V2.6 MCP2 part 8).
    connections: Option<Arc<svapna_mcp::ToolConnections>>,
}

impl Recorder {
    /// Stores `event` (with its stored-only fields), then publishes it (N3).
    async fn put(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
    ) -> Result<u64, Fault> {
        self.put_inner(event, stored_only, None, false)
            .await
            .map(|seq| seq.unwrap_or(0))
    }

    /// With `guard`, `None` means an accepted Stop won under the write lock and nothing was stored (B2).
    async fn put_inner(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
        last: Option<ChatState>,
        guard: bool,
    ) -> Result<Option<u64>, Fault> {
        self.put_with(event, stored_only, None, last, guard).await
    }

    /// As [`Recorder::put_inner`], with `then` stored right after `event` under the same write lock, before the run ends (CH1); a failure to store `then` is left to repair (CH3).
    async fn put_with(
        &mut self,
        event: ChatEvent,
        stored_only: Map<String, Value>,
        then: Option<ChatEvent>,
        last: Option<ChatState>,
        guard: bool,
    ) -> Result<Option<u64>, Fault> {
        let body = record_body(&event, stored_only);
        let then = then.map(|e| (record_body(&e, Map::new()), e));
        let store = Arc::clone(&self.store);
        let sink = Arc::clone(&self.sink);
        let chat = self.chat_id.clone();
        // P1.5 M3, W14: meta.json at the run's start and end, and at most once a second between.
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
        let answered = matches!(
            event,
            ChatEvent::TaskFinished {
                by: TaskClosedBy::Harness,
                ..
            }
        );
        let cancel = Arc::clone(&self.cancel);
        let (seq, mut body, then_body) = blocking(move || {
            let lock = sink.write_lock(&chat);
            let _guard = lock
                .as_ref()
                .map(|l| l.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            if guard && cancel.is_cancelled() {
                return (Ok(None), body, None);
            }
            let stored = match store.append_message_quiet(&chat, &body) {
                Ok(stored) => stored,
                Err(e) => return (Err(e), body, None),
            };
            if answered {
                sink.closing(&chat);
            }
            let then = then.and_then(|(b, then_event)| append_after(&store, &chat, b, then_event));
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
            sink.publish(&chat, &stored, &event);
            let mut last_seq = stored.seq;
            let then_body = then.map(|(then_stored, then_event, b)| {
                sink.publish(&chat, &then_stored, &then_event);
                last_seq = then_stored.seq;
                b
            });
            if let Some(state) = written {
                sink.state_changed(&chat, state, last_seq);
            }
            (Ok(Some(stored.seq)), body, then_body)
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
        if let Some(then_body) = then_body {
            self.history.apply(&then_body);
        }
        self.sync_book();
        Ok(Some(seq))
    }

    /// Stores a plan, if the chat is still in Plan and no Stop was accepted, in one step with that look (b7 PL2).
    async fn propose(&mut self, call: &TurnCall, text: &str) -> Result<Proposed, Fault> {
        let event = ChatEvent::PlanProposed {
            task_id: self.task_id.clone(),
            plan_id: new_message_id(),
            text: text.to_owned(),
        };
        let mut stored_only = Map::new();
        let call_id = Value::from(call.call_id.clone());
        stored_only.insert(crate::plan::CALL_FIELD.to_owned(), call_id);
        let (store, sink) = (Arc::clone(&self.store), Arc::clone(&self.sink));
        let (chat, cancel) = (self.chat_id.clone(), Arc::clone(&self.cancel));
        let stored = blocking(move || {
            let lock = sink.write_lock(&chat);
            let _guard = lock
                .as_ref()
                .map(|l| l.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
            if cancel.is_cancelled() {
                return Ok(Err(Proposed::Stopped));
            }
            if sink.mode(&chat) != ChatMode::Plan {
                return Ok(Err(Proposed::LeftPlan));
            }
            let mut body = record_body(&event, stored_only);
            let stored = store.append_message_quiet(&chat, &body)?;
            sink.publish(&chat, &stored, &event);
            body.insert("seq".to_owned(), Value::from(stored.seq));
            Ok(Ok(body))
        })
        .await
        .ok_or(Fault)?;
        let stored = stored.map_err(|e: StoreError| {
            tracing::error!(chat = %self.chat_id, error = %e, "a plan could not be stored; the run stops");
            Fault
        })?;
        Ok(match stored {
            Ok(body) => {
                self.history.apply(&body);
                self.sync_book();
                Proposed::Stored
            }
            Err(end) => end,
        })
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
            let appended = store.record_queued_user_message(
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
            body.insert("seq".to_owned(), Value::from(appended.seq));
            sink.publish(&chat, &appended, &event);
            Ok((appended.seq, body))
        })
        .await
        .ok_or(Fault)?;
        let (_, body) = stored.map_err(|e| {
            tracing::error!(chat = %self.chat_id, error = %e, "a queued message could not be stored; the run stops");
            Fault
        })?;
        self.history.apply(&body);
        self.sync_book();
        Ok(())
    }

    fn sync_book(&self) {
        if let Some(live) = &self.live_book {
            *live
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(self.history.auto().clone());
        }
        if let Some(live) = &self.live_gate {
            *live
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(self.history.gate().clone());
        }
    }

    /// A failure is a diagnostics warning, not a stop: the log is not the transcript.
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

    /// False when an accepted Stop guarded a terminal state and nothing was stored (B2).
    async fn task_state(
        &mut self,
        state: TaskRunState,
        reason: Option<StopReason>,
    ) -> Result<bool, Fault> {
        if state == TaskRunState::Finished {
            self.end_outside_task().await;
        }
        // P1.5 M1: `waiting`, `finished` and `discarded` leave the chat idle, `stopped` stopped.
        let last = match state {
            TaskRunState::Running => None,
            TaskRunState::Waiting | TaskRunState::Finished | TaskRunState::Discarded => {
                Some(ChatState::Idle)
            }
            TaskRunState::Stopped => Some(ChatState::Stopped),
        };
        // P2.5 C6: a close past its commit completes whatever Stop came.
        let guard = matches!(state, TaskRunState::Waiting | TaskRunState::Stopped)
            && reason != Some(StopReason::UserStopped);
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

    async fn end_outside_task(&self) {
        if let Some(connections) = &self.connections {
            connections.end_task(self.chat_id.as_str()).await;
        }
    }

    /// The terminal `finished` of a `finish_task` close, with the handoff note right after it (CH1).
    async fn finished_with_note(&mut self, note: ChatEvent) -> Result<bool, Fault> {
        self.end_outside_task().await;
        self.put_with(
            ChatEvent::TaskState {
                task_id: self.task_id.clone(),
                state: TaskRunState::Finished,
                reason: None,
            },
            Map::new(),
            Some(note),
            Some(ChatState::Idle),
            false,
        )
        .await
        .map(|seq| seq.is_some())
    }

    /// The user's Stop as the run's end (S4), never guarded.
    async fn user_stopped(&mut self) -> Result<RunOutcome, Fault> {
        if let Some(connections) = self.connections.clone() {
            let chat = self.chat_id.to_string();
            // Not waited for: a new start of the same program waits for it, and so does Discard.
            tokio::spawn(async move { connections.end_chat(&chat).await });
        }
        let reason = StopReason::UserStopped;
        self.put(
            ChatEvent::Error {
                kind: reason,
                message: copy::USER_STOPPED.to_owned(),
                auth: None,
                declined: None,
                limit: None,
            },
            Map::new(),
        )
        .await?;
        self.task_state(TaskRunState::Stopped, Some(reason)).await?;
        Ok(RunOutcome::Stopped(reason))
    }

    /// A stop that meets an accepted Stop ends as the user's Stop instead (G3, H6, B2).
    async fn stop(&mut self, reason: StopReason, message: String) -> Result<RunOutcome, Fault> {
        self.stop_for(reason, message, WayOn::default()).await
    }

    /// As [`Recorder::stop`], with what the run needs to go on (Claude C3 K6, D1).
    async fn stop_for(
        &mut self,
        reason: StopReason,
        message: String,
        way_on: WayOn,
    ) -> Result<RunOutcome, Fault> {
        if reason == StopReason::UserStopped {
            return self.user_stopped().await;
        }
        let stored = self
            .put_inner(
                ChatEvent::Error {
                    kind: reason,
                    message,
                    auth: way_on.auth,
                    declined: way_on.declined,
                    limit: way_on.limit,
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
        let record = Self::result_event(call, outcome, model_copy, display);
        self.put_result(call, record).await
    }

    /// As [`Recorder::result`], with stored-only fields of its own and the line of an outside tool.
    async fn result_with(
        &mut self,
        call: &TurnCall,
        outcome: ToolResultOutcome,
        model_copy: &ToolOutcome,
        display: String,
        (mut stored, line): (Map<String, Value>, Option<OutsideLine>),
    ) -> Result<(), Fault> {
        let (mut event, model) = Self::result_event(call, outcome, model_copy, display);
        if let ChatEvent::ToolResult { outside, .. } = &mut event {
            *outside = line;
        }
        stored.extend(model);
        self.put_result(call, (event, stored)).await
    }

    async fn put_result(
        &mut self,
        call: &TurnCall,
        (event, mut stored): (ChatEvent, Map<String, Value>),
    ) -> Result<(), Fault> {
        if let Some(action) = self.verdicted.remove(&call.call_id) {
            stored.insert(crate::auto::book::ACTION_FIELD.to_owned(), action);
        }
        mark_stop(&mut stored, self.cancel.is_cancelled());
        self.put(event, stored).await.map(|_| ())
    }

    /// A result's event with its stored-only model copy (G1).
    fn result_event(
        call: &TurnCall,
        outcome: ToolResultOutcome,
        model_copy: &ToolOutcome,
        display: String,
    ) -> (ChatEvent, Map<String, Value>) {
        let mut stored = Map::new();
        stored.insert(
            MODEL_COPY_FIELD.to_owned(),
            serde_json::to_value(model_copy).unwrap_or(Value::Null),
        );
        let event = ChatEvent::ToolResult {
            call_id: call.call_id.clone(),
            name: call.name.clone(),
            outcome,
            display,
            outside: None,
        };
        (event, stored)
    }

    /// A `notRun` result (L3, V2, G1): Gemini gets an error with the text.
    fn not_run_event(call: &TurnCall, text: String) -> (ChatEvent, Map<String, Value>) {
        let display = format!("{}: not run", tools::text::one_line(&call.name, 40));
        Self::result_event(
            call,
            ToolResultOutcome::NotRun,
            &ToolOutcome::Error { message: text },
            display,
        )
    }

    /// Stores a `notRun` result.
    async fn not_run(&mut self, call: &TurnCall, text: String) -> Result<(), Fault> {
        self.put_result(call, Self::not_run_event(call, text)).await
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

/// The HTTP status field's value when no response arrived (P1.6 F1).
const NETWORK: &str = "network";

/// One failed attempt in a `modelCall` record (P1.6 F1); the provider has scrubbed its text.
fn failure_json(f: &AttemptFailure) -> Value {
    let mut out = json!({
        "attempt": f.attempt,
        "httpStatus": f.http_status.map_or_else(|| json!(NETWORK), |s| json!(s)),
    });
    if let Some(kind) = f.error_kind {
        out["errorKind"] = json!(kind.as_str());
    }
    if let Some(status) = &f.provider_status {
        out["providerStatus"] = json!(status);
    }
    if let Some(message) = &f.provider_message {
        out["providerMessage"] = json!(message);
    }
    out
}

fn error_kind(error: &ProviderError) -> String {
    serde_json::to_value(error)
        .ok()
        .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "error".to_owned())
}

struct Loop {
    rec: Recorder,
    /// The model the request under way goes to; empty while the chat has none.
    model: String,
    /// The model the user changed the chat to, as it changes (Claude C4 S2).
    picked: Option<watch::Receiver<Option<String>>>,
    /// As `picked`, for the thinking level (TH6).
    picked_level: Option<watch::Receiver<Option<String>>>,
    cancel: Arc<CancelToken>,
    resume: Option<ResumeCause>,
    tool_hook: Option<ToolHook>,
    provider: Arc<dyn Provider>,
    clock: Arc<dyn Clock>,
    settings: RunSettings,
    system_prompt: String,
    home: PathBuf,
    global_excludes: Option<PathBuf>,
    workspace: RunWorkspace,
    services: Arc<RunServices>,
    /// The seq of the task's opening user message; entries before it are earlier tasks' (CB1).
    task_start: Option<u64>,
    /// As `task_start`, for the task before (Claude C2 Q12).
    previous_start: Option<u64>,
    mode: RunMode,
    memory: RunMemory,
    /// The task's start record, `None` when it has no memory (M3 PN6, PN7).
    start_memory: Option<Box<StartMemory>>,
    /// What its memory tools read; `None` with no start record.
    memory_view: Option<Box<RunView>>,
    /// The outside tool servers the task began with, by id (V2.6 MCP3 T3).
    outside_ids: Vec<String>,
}

impl Loop {
    /// Whether stops use O7 R9's copy.
    const fn onboarding(&self) -> bool {
        matches!(self.mode, RunMode::Onboarding { .. })
    }

    fn picked_model(&self) -> Option<String> {
        self.picked.as_ref().and_then(|rx| rx.borrow().clone())
    }

    /// The thinking level of the next request (TH6, b5 TL1).
    fn level(&self) -> Option<String> {
        let pick = self.picked_level.as_ref().map_or_else(
            || self.rec.history.tail().thinking.clone(),
            |rx| rx.borrow().clone(),
        );
        level_of(&self.model, pick.as_deref()).map(str::to_owned)
    }

    /// Whether the user changed the chat's model since the last [`Self::take_model`].
    fn is_moved(&self) -> bool {
        self.picked_model().is_some_and(|model| model != self.model)
    }

    /// Takes the chat's model for the next request (Claude C4 S2); false while it has none.
    fn take_model(&mut self) -> bool {
        if self.is_moved()
            && let Some(model) = self.picked_model()
        {
            self.rec.history.model_changed(&model);
            self.model = model;
        }
        !self.model.is_empty()
    }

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

    /// Stores `messageStarted` for a new model message, with the model called (M5, M7, Claude C3 M4).
    async fn start_message(&mut self) -> Result<String, Fault> {
        let id = new_message_id();
        let mut stored = Map::new();
        stored.insert(MODEL_FIELD.to_owned(), json!(self.model));
        self.rec
            .put(
                ChatEvent::MessageStarted {
                    message_id: id.clone(),
                    role: MessageRole::Model,
                },
                stored,
            )
            .await?;
        Ok(id)
    }

    /// Asks the model, once more without what Claude refused of the request itself, and stores its answer (Claude C3 R3, T2).
    async fn ask_model(
        &mut self,
        mut request: CallRequest,
        (mut place, mut pass): (Place, Pass),
    ) -> Result<Turn, Fault> {
        let mut message_id = None;
        loop {
            if self.is_moved() {
                let turn = Turn::moved(message_id);
                self.end_message(&turn).await?;
                return Ok(turn);
            }
            let started_at = self.rec.now_rfc3339();
            let mut turn = self
                .model_call(request.clone(), pass, message_id.take())
                .await?;
            let level = request.thinking_level.as_deref();
            self.account(&turn, place, started_at, level).await;
            let is_refused = self.drops_refused(&turn, &mut request);
            if self.is_moved() && turn.failed_early() {
                turn.ending = Ending::Moved;
            } else if is_refused {
                match self.take_place().await? {
                    Ok(taken) => {
                        (place, pass) = taken;
                        message_id = turn.message_id;
                        continue;
                    }
                    Err(why) => turn.ending = Ending::NoRoom(why),
                }
            }
            self.end_message(&turn).await?;
            return Ok(turn);
        }
    }

    /// A place for the next call to the chat's model, or why the user's own daily limit leaves none (b6 L6).
    async fn take_place(&self) -> Result<Result<(Place, Pass), NoRoom>, Fault> {
        let store = Arc::clone(&self.rec.store);
        let provider = provider_of(&self.model);
        let taken = blocking(move || store.take_place(provider.into()))
            .await
            .ok_or(Fault)?;
        Ok(taken.inspect_err(|why| limit::log(why, provider, WAKE_ROLE)))
    }

    /// Takes out of `request` what `turn` says was refused, for good; false when there is nothing to take out.
    fn drops_refused(&self, turn: &Turn, request: &mut CallRequest) -> bool {
        let Ending::Error(error) = &turn.ending else {
            return false;
        };
        let (chat, task) = (&self.rec.chat_id, self.rec.task_id.as_str());
        match error {
            ProviderError::ReasoningRejected { message }
                if request.options.reasoning_from < request.messages.len() =>
            {
                tracing::warn!(chat = %chat, task, refused_message = message, "earlier reasoning was refused; the request is sent again without it");
                request.options.reasoning_from = request.messages.len();
                self.rec
                    .sink
                    .reasoning_refused(chat, task, request.messages.len());
                true
            }
            ProviderError::SettingRefused if request.options.notes => {
                tracing::warn!(chat = %chat, task, model = self.model.as_str(), "the setting for notes was refused; the request is sent again without it");
                request.options.notes = false;
                self.rec.sink.notes_refused(&self.model);
                true
            }
            _ => false,
        }
    }

    /// Runs one model call and stores its stream (M7, M8, H3, H4, H30), in the message already started for it if there is one.
    #[expect(
        clippy::too_many_lines,
        reason = "one match over the stream's event kinds reads best in one place"
    )]
    async fn model_call(
        &mut self,
        request: CallRequest,
        pass: Pass,
        mut message_id: Option<String>,
    ) -> Result<Turn, Fault> {
        let text_only = request.no_tool_calls;
        let call = self.provider.call(request, pass);
        let mut events = call.events;
        let handle = call.usage;
        let mut open_text = TextParts::new();
        let mut pending: Option<PendingDelta> = None;
        let mut calls = Vec::new();
        let mut notes = Vec::new();
        let mut said = false;
        let mut usage: Option<Usage> = None;
        let mut picked = self.picked.clone();
        // The attempt a wait under way comes before.
        let mut waits_for = None;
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
                () = model_left(&mut picked, &self.model), if waits_for.is_some() => {
                    if waits_for.take().is_some_and(|attempt| handle.get().attempts < attempt) {
                        break Ending::Moved;
                    }
                    continue;
                }
                // B1: the message starts when its request is sent, so an early Stop or kill finds it.
                () = handle.sent(), if message_id.is_none() && !text_only => {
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
                if !text_only {
                    message_id = Some(self.start_message().await?);
                }
            }
            if let Event::Retrying { attempt, .. } = &event {
                if self.is_moved() {
                    break Ending::Moved;
                }
                waits_for = Some(*attempt);
            }
            let event = if text_only {
                let kept = self
                    .plan_event(event, &mut message_id, &mut open_text)
                    .await?;
                let Some(kept) = kept else {
                    continue;
                };
                kept
            } else {
                event
            };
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
                    let text = open_text.remove(&part_index);
                    // An empty part with no provider value is not stored, so no empty turn is replayed (L3).
                    if text.is_some() || provider.is_some() {
                        let text = text.unwrap_or_default();
                        said |= !text.trim().is_empty();
                        self.part_end(&id, part_index, text, provider).await?;
                    }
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
                    let label = tools::label(&name, &args, &self.workspace.root);
                    self.rec
                        .put(
                            ChatEvent::ToolCall {
                                message_id: id.clone(),
                                part_index: u32_of(part_index),
                                call_id: call_id.clone(),
                                name: name.clone(),
                                args: args.clone(),
                                label: Some(label),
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
                                provider: Some(provider_of(&self.model))
                                    .filter(|p| *p != ProviderId::Gemini),
                            },
                            Map::new(),
                        )
                        .await?;
                }
                Event::Note { part_index, text } => notes.push((part_index, text)),
                Event::Usage(u) => usage = Some(u),
                Event::Finished { reason, kind } => break Ending::Finished(reason, kind),
                Event::Error(e) => break Ending::Error(e),
            }
        };
        drop(events);
        if let Some(id) = message_id.clone() {
            self.flush(&id, &mut pending).await?;
            // H4: a part cut off by the end of the stream still gets its `partEnd`.
            for (part_index, text) in std::mem::take(&mut open_text) {
                said |= !text.trim().is_empty();
                self.part_end(&id, part_index, text, None).await?;
            }
        }
        Ok(Turn {
            message_id,
            calls,
            notes,
            said,
            ending,
            usage: usage.unwrap_or_else(|| handle.get()),
        })
    }

    /// Stores `messageEnded` for a call that started a message (M5, M7), after its notes unless it was declined (Claude C3 T1, D2).
    async fn end_message(&mut self, turn: &Turn) -> Result<(), Fault> {
        let Some(id) = &turn.message_id else {
            return Ok(());
        };
        let is_declined = matches!(turn.ending, Ending::Error(ProviderError::Declined { .. }));
        for (part_index, text) in turn.notes.iter().filter(|_| !is_declined) {
            let note = ChatEvent::AgentNote {
                message_id: id.clone(),
                part_index: u32_of(*part_index),
                text: text.clone(),
            };
            self.rec.put(note, Map::new()).await?;
        }
        let mut stored = Map::new();
        let finish_reason = match &turn.ending {
            Ending::Finished(reason, kind) => {
                stored.insert(FINISH_KIND_FIELD.to_owned(), json!(kind.as_str()));
                reason.clone()
            }
            Ending::Error(_) if is_declined => DECLINED.to_owned(),
            Ending::Error(_) | Ending::NoRoom(_) => "error".to_owned(),
            Ending::Cancelled => INTERRUPTED_BY_USER.to_owned(),
            Ending::Moved => MODEL_LEFT.to_owned(),
        };
        self.rec
            .put(
                ChatEvent::MessageEnded {
                    message_id: id.clone(),
                    finish_reason,
                },
                stored,
            )
            .await
            .map(|_| ())
    }

    /// The meter row, the `modelCall` log record and the diagnostics line of one call (L5, L6, H3).
    async fn account(&self, turn: &Turn, place: Place, started_at: String, level: Option<&str>) {
        let usage = &turn.usage;
        let ended_with = match &turn.ending {
            Ending::Finished(reason, _) => reason.clone(),
            Ending::Error(e) => error_kind(e),
            Ending::NoRoom(_) => "error".to_owned(),
            Ending::Cancelled => INTERRUPTED_BY_USER.to_owned(),
            Ending::Moved => MODEL_LEFT.to_owned(),
        };
        if usage.attempts > 0 {
            let row = ModelCall {
                provider: provider_of(&self.model).into(),
                model: self.model.clone(),
                calls: 1,
                attempts: u64::from(usage.attempts),
                input_tokens: usage.input_tokens,
                cached_input_tokens: usage.cached_input_tokens,
                cache_write_tokens: usage.cache_write_tokens,
                output_tokens: usage.output_tokens,
                tokens_complete: usage.complete,
                role: WAKE_ROLE.to_owned(),
                owner: self.rec.task_id.clone(),
                chat_id: Some(self.rec.chat_id.clone()),
                tier: None,
            };
            let store = Arc::clone(&self.rec.store);
            if let Some(Err(e)) = blocking(move || store.record_placed_call(&row, place)).await {
                tracing::warn!(chat = %self.rec.chat_id, error = %e, "a meter row could not be written");
            }
        } else {
            place.give_back();
        }
        let mut record = json!({
                "type": "modelCall",
                "taskId": self.rec.task_id,
                "messageId": turn.message_id,
                "model": self.model,
                "modelVersion": usage.model_version,
                "thinkingLevel": level,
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
        });
        if let Some(written) = usage.cache_write_tokens {
            record["usage"]["cacheWriteTokens"] = json!(written);
        }
        if !usage.failures.is_empty() {
            record["failures"] = usage.failures.iter().map(failure_json).collect();
        }
        self.rec.log(record).await;
        for f in &usage.failures {
            tracing::info!(
                chat = %self.rec.chat_id,
                task = self.rec.task_id.as_str(),
                message_id = turn.message_id.as_deref(),
                model = self.model.as_str(),
                attempt = f.attempt,
                http_status = %f.http_status.map_or_else(|| NETWORK.to_owned(), |s| s.to_string()),
                error_kind = f.error_kind.map(AttemptErrorKind::as_str),
                provider = provider_of(&self.model).as_str(),
                provider_status = f.provider_status.as_deref(),
                provider_message = f.provider_message.as_deref(),
                "provider attempt failed"
            );
        }
        tracing::info!(
            chat = %self.rec.chat_id,
            task = self.rec.task_id.as_str(),
            message_id = turn.message_id.as_deref(),
            model = self.model.as_str(),
            model_version = usage.model_version.as_deref(),
            attempts = usage.attempts,
            ended_with = ended_with.as_str(),
            "model call"
        );
    }

    /// Ends the run on K2's breaker.
    async fn repeated(&mut self, name: &str, args: &str) -> Result<RunOutcome, Fault> {
        let shown = tools::text::one_line(args, 200);
        self.rec
            .stop(
                StopReason::RepeatedToolFailure,
                copy::repeated_failure(name, &shown),
            )
            .await
    }

    /// Ends the run as the user's Stop (P1.5 S3, S4), with `notRun` for each unanswered call.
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

    /// The request for the next model call, from the history so far.
    fn request(
        &self,
        system: &str,
        declarations: &[svapna_provider::ToolDeclaration],
    ) -> CallRequest {
        CallRequest {
            model: self.model.clone(),
            system: system.to_owned(),
            messages: self.messages_of(&self.rec.history),
            tools: declarations.to_vec(),
            retry: svapna_provider::RetryPolicy::Standard,
            deadline: None,
            thinking_level: self.level(),
            no_tool_calls: false,
            options: self.options(),
        }
    }

    /// A history as the model called gets it.
    fn messages_of(&self, history: &ChatHistory) -> Vec<svapna_provider::Message> {
        history.messages_for(provider_of(&self.model), self.task_start)
    }

    /// What Claude is told of its own reasoning, its notes and what comes again (Claude C3 R1, R3, T1), and Gemini of the calls it didn't make (Claude C4 H4).
    fn options(&self) -> CallOptions {
        let history = &self.rec.history;
        let current_task = history.place_of(self.task_start);
        let cache = CacheUse::Conversation {
            previous_task: history.place_of(self.previous_start),
            current_task,
        };
        if provider_of(&self.model) != ProviderId::Claude {
            return CallOptions {
                signed_from: Some(current_task),
                cache,
                ..CallOptions::default()
            };
        }
        let sink = &self.rec.sink;
        let refused = sink.reasoning_from(&self.rec.chat_id, &self.rec.task_id);
        CallOptions {
            reasoning_from: current_task.max(refused.unwrap_or(0)),
            notes: !sink.are_notes_refused(&self.model),
            cache,
            ..CallOptions::default()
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
        self.messages_of(&preview)
    }

    /// Records the taken queued messages, in order, then lets the queue file drop them (P1.6 Q3, Q5); one that can't be stored goes back with those after it (C13).
    async fn deliver_queued(&mut self, mut entries: Vec<QueueEntry>) -> Result<(), Fault> {
        for at in 0..entries.len() {
            if let Err(fault) = self.rec.queued_message(entries[at].clone()).await {
                let left = entries.split_off(at);
                self.rec.sink.restore_queued(&self.rec.chat_id, left);
                return Err(fault);
            }
        }
        let sink = Arc::clone(&self.rec.sink);
        let chat = self.rec.chat_id.clone();
        let _ = blocking(move || sink.queue_delivered(&chat)).await;
        Ok(())
    }

    /// R1: the gate did not just fail (O0-P 3b), the clone has changes against the task's start commit, by stat data alone, no queued message waits, and the task has had no reminder.
    async fn reminder_due(&self) -> bool {
        if self.workspace.writable != Writable::Yes
            || self.rec.history.tail().reminded(&self.rec.task_id)
            || self.rec.history.tail().gate_failed()
            || self.rec.sink.has_queued(&self.rec.chat_id)
        {
            return false;
        }
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let env = self.services.workspace_env.clone();
        let changed = blocking(move || -> Result<bool, WorkspaceError> {
            let tasks = store.read_tasks(&chat)?;
            let Some(start) = task::start_commit_of(&tasks, &task_id) else {
                return Ok(false);
            };
            crate::workspace::has_changes(&env, &store, &chat, start.as_deref())
        })
        .await;
        match changed {
            Some(Ok(changed)) => changed && !self.rec.sink.has_queued(&self.rec.chat_id),
            Some(Err(e)) => {
                if let WorkspaceError::Damaged { record, .. } = &e {
                    self.rec.sink.workspace_changed(&self.rec.chat_id, record);
                }
                tracing::warn!(chat = %self.rec.chat_id, error = %e, "the reminder's change check failed; no reminder");
                false
            }
            None => false,
        }
    }

    /// The `toolCall` log record of `finish_task` (F3, H32).
    async fn log_finish(
        &self,
        call: &TurnCall,
        outcome: ToolResultOutcome,
        text: &str,
        begun: &Begun,
    ) {
        let took = self.clock.now().saturating_sub(begun.clock);
        let duration_ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        self.rec
            .log(json!({
                "type": "toolCall",
                "taskId": self.rec.task_id,
                "callId": call.call_id,
                "name": call.name,
                "args": call.args,
                "outcome": outcome,
                "fullResult": text,
                "startedAt": begun.at,
                "durationMs": duration_ms,
            }))
            .await;
    }

    /// P2.5 C1 for `finish_task`, after the gate (O3 B1), whose failure answers `None` and the loop goes on: K1, `taskFinished` (the commit point), the mirror, the call's result and `notRun` for the calls after it, then `taskState finished`; C5 and C6 when K1 fails or a Stop cancels it first.
    async fn finish(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
    ) -> Result<Option<RunOutcome>, Fault> {
        let begun = Begun {
            at: self.rec.now_rfc3339(),
            clock: self.clock.now(),
        };
        let (taken, pass) = match self.gate(call, rest, &begun).await? {
            Gated::Close(closing) => (closing.taken, closing.pass),
            Gated::Failed => return Ok(None),
            Gated::Ended(outcome) => return Ok(Some(outcome)),
        };
        let summary = call
            .args
            .get("summary")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let kind = CloseKind {
            by: TaskClosedBy::Agent,
            closed_as: TaskClosedAs::Done,
        };
        let message = task::commit_message(kind, Some(&summary));
        let done = match self.commit(message, taken).await? {
            Ok(done) => done,
            Err(e) => return self.close_failed(call, rest, e, &begun).await.map(Some),
        };
        let files = self
            .store_finished(kind, Some(&summary), &done, pass.as_ref(), Some(call))
            .await?
            .unwrap_or(Value::Null);
        let handoff = task::handoff_note(&self.rec.task_id, &files);
        let text = finish_task::result_text(done.commit.as_deref());
        self.log_finish(call, ToolResultOutcome::Ok, &text, &begun)
            .await;
        self.rec
            .result(
                call,
                ToolResultOutcome::Ok,
                &ToolOutcome::Ok {
                    output: Value::String(text),
                },
                finish_task::display(done.files.len()),
            )
            .await?;
        self.not_run_finishing(rest).await?;
        self.rec.finished_with_note(handoff).await?;
        Ok(Some(RunOutcome::Finished))
    }

    /// P2.5 AO1, AO2: closes a task whose last turn only answered; false leaves it open.
    async fn close_answered(&mut self) -> Result<bool, Fault> {
        if self.cancel.is_cancelled()
            || self.rec.history.tail().finish_failed(&self.rec.task_id)
            || self.rec.history.tail().is_onboarding()
        {
            return Ok(false);
        }
        let taken = match self.workspace.writable {
            Writable::Yes => match self.take_tree().await? {
                Ok(Some(before)) if before.tree.is_start() && !before.tree.left_something_out() => {
                    Some(before.tree)
                }
                Ok(_) => return Ok(false),
                Err(e) => {
                    let e = self.workspace_error(e)?;
                    tracing::warn!(chat = %self.rec.chat_id, error = %e, "the answered task's tree could not be taken; it stays open");
                    return Ok(false);
                }
            },
            Writable::No {
                reason: Some(_), ..
            } => None,
            // A clone that failed, is damaged or is still being made says nothing about changes.
            Writable::No { reason: None, .. } => return Ok(false),
        };
        if self.cancel.is_cancelled() || self.rec.sink.has_queued(&self.rec.chat_id) {
            return Ok(false);
        }
        let kind = CloseKind {
            by: TaskClosedBy::Harness,
            closed_as: TaskClosedAs::Done,
        };
        let done = match self.commit(task::commit_message(kind, None), taken).await? {
            Ok(done) => done,
            Err(e) => {
                let e = self.workspace_error(e)?;
                tracing::warn!(chat = %self.rec.chat_id, error = %e, "the answered task could not be closed; it stays open");
                return Ok(false);
            }
        };
        // C6: a commit that put a moved branch back is always recorded.
        if done.flags.is_empty() && self.rec.sink.has_queued(&self.rec.chat_id) {
            return Ok(false);
        }
        if self
            .store_finished(kind, None, &done, None, None)
            .await?
            .is_none()
        {
            return Ok(false);
        }
        self.rec.task_state(TaskRunState::Finished, None).await?;
        Ok(true)
    }

    /// P2.2 K1 on the tree the gate took, or on the work tree as it is.
    async fn commit(
        &self,
        message: String,
        taken: Option<TakenTree>,
    ) -> Result<Result<task::Committed, CloseError>, Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let env = self.services.workspace_env.clone();
        let cancel = Arc::clone(&self.cancel);
        let writable = self.workspace.writable == Writable::Yes;
        blocking(move || {
            if !writable {
                return Ok(task::Committed::default());
            }
            task::commit_close(
                &env,
                &store,
                &chat,
                &task_id,
                &message,
                taken.as_ref(),
                Some(&cancel),
            )
        })
        .await
        .ok_or(Fault)
    }

    /// O6 I8: the review of the commit just made, `call` being the task's last `finish_task` call.
    async fn close_review(
        &self,
        done: &task::Committed,
        pass: Option<&gates::GatePass>,
        call: Option<&TurnCall>,
    ) -> Result<Option<gates::CloseReview>, Fault> {
        if done.commit.is_none() {
            return Ok(None);
        }
        let services = gates::ReviewServices {
            env: self.services.workspace_env.clone(),
            project_configs: Arc::clone(&self.services.project_configs),
            engine: self.services.engine.clone(),
            shell: Arc::clone(&self.services.shell),
            profile: self.services.profile.clone(),
        };
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let project = self.workspace.project_id.clone();
        let task_id = self.rec.task_id.clone();
        let history = &self.rec.history;
        let facts = gates::CloseFacts::of(history.gate(), history.auto(), &task_id, pass);
        let agent = call.and_then(|c| gates::asked_review(&c.args));
        let (done, pass) = (done.clone(), pass.cloned());
        blocking(move || {
            gates::close_review(
                &services,
                &store,
                &chat,
                &gates::CloseInput {
                    project: &project,
                    task_id: &task_id,
                    done: &done,
                    pass: pass.as_ref(),
                    facts: &facts,
                    agent: agent.as_ref(),
                },
            )
        })
        .await
        .ok_or(Fault)
    }

    /// P2.5 C1 steps 2 and 3: `taskFinished`, then its mirror, whose `files` it answers.
    async fn store_finished(
        &mut self,
        kind: CloseKind,
        summary: Option<&str>,
        done: &task::Committed,
        pass: Option<&gates::GatePass>,
        call: Option<&TurnCall>,
    ) -> Result<Option<Value>, Fault> {
        let review = self.close_review(done, pass, call).await?;
        let book = self.rec.history.gate();
        let task_gate = gates::task_gate(book, &self.rec.task_id, pass);
        let mut gate_mirror = gates::mirror(book, &self.rec.task_id, pass);
        if let Some(review) = &review {
            review.record_in(&mut gate_mirror);
        }
        let at = self.rec.now_rfc3339();
        let task_id = &self.rec.task_id;
        let used = self.rec.history.memory();
        let memory = FinishedMemory::of(self.start_memory.as_deref(), used, task_id);
        let mirror = task::finished_mirror(
            task_id,
            &at,
            kind,
            summary,
            done,
            &gate_mirror,
            memory.as_ref(),
        );
        let files = mirror.get("files").cloned().unwrap_or(Value::Null);
        let mut stored = Map::new();
        stored.insert(task::MIRROR_FIELD.to_owned(), Value::Object(mirror.clone()));
        let usage = {
            let store = Arc::clone(&self.rec.store);
            let chat = self.rec.chat_id.clone();
            let task_id = self.rec.task_id.clone();
            blocking(move || task::task_usage(&store, &chat, &task_id))
                .await
                .flatten()
        };
        let guard = kind.by == TaskClosedBy::Harness && done.flags.is_empty();
        let seq = self
            .rec
            .put_inner(
                task::finished_event(
                    &self.rec.task_id,
                    kind,
                    done,
                    task_gate,
                    usage,
                    review.map(|r| r.review),
                    memory.as_ref(),
                ),
                stored,
                None,
                guard,
            )
            .await?;
        let Some(seq) = seq else {
            return Ok(None);
        };
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let record = task::mirror_with_seq(mirror, seq);
        match blocking(move || store.append_task(&chat, &record)).await {
            Some(Ok(())) => {}
            other => {
                if let Some(Err(e)) = other {
                    tracing::error!(chat = %self.rec.chat_id, error = %e, "the finished task record could not be stored; repair completes the close");
                }
                return Err(Fault);
            }
        }
        Ok(Some(files))
    }

    /// The context's slots, read once as the run starts; only acknowledged settings enter (O1 X1, X5).
    async fn slots(&mut self) -> Slots {
        let configs = Arc::clone(&self.services.project_configs);
        let project = self.workspace.project_id.clone();
        let acknowledged = blocking(move || configs.view(&project).acknowledged)
            .await
            .flatten();
        Slots {
            root_profile: self.memory_section().await,
            project_config: acknowledged.map_or_default(|c| {
                project_config_summary(&c, self.settings.budgets.project_config)
            }),
            outside: self.outside_of_task().await,
            ..Slots::default()
        }
    }

    /// The Memory section, the same in every run of the task (M3 PN8).
    async fn memory_section(&self) -> String {
        if let Some(section) = &self.memory.opened {
            return section.clone();
        }
        let Some(start) = &self.start_memory else {
            return String::new();
        };
        let section = memory::section_again(
            self.memory.source.as_ref(),
            start,
            self.workspace.project_id.clone(),
            self.settings.budgets.root_profile,
            &self.cancel,
        );
        Box::pin(section).await
    }

    /// A provider error's stop (L7), with `notRun` for the turn's calls.
    async fn provider_stop(
        &mut self,
        calls: &[TurnCall],
        error: &ProviderError,
    ) -> Result<RunOutcome, Fault> {
        let reason = copy::provider_reason(error);
        let provider = provider_of(&self.model);
        for call in calls {
            self.rec
                .not_run(call, copy::not_run_stopped(reason, provider))
                .await?;
        }
        let copy_of = if self.onboarding() {
            copy::onboarding_provider_copy
        } else {
            copy::provider_copy
        };
        let is_picked = self.rec.history.tail().model.is_some();
        let message = match error {
            ProviderError::Declined { explanation, .. } => copy::declined(
                explanation.as_deref(),
                self.rec.history.declines().needs_gemini(),
                self.rec.sink.has_key(ProviderId::Gemini),
            ),
            ProviderError::ModelNotFound if is_picked => copy::picked_unknown(&self.model),
            _ => copy_of(error, &self.model),
        };
        let way_on = match error {
            ProviderError::AuthFailed { cause } => WayOn::with_key(*cause, Some(provider)),
            ProviderError::Declined { explanation, .. } => WayOn {
                declined: Some(DeclineStop {
                    explanation: explanation.clone(),
                    model: self.model.clone(),
                    needs_gemini: self.rec.history.declines().needs_gemini(),
                }),
                ..WayOn::default()
            },
            _ => WayOn::default(),
        };
        self.rec.stop_for(reason, message, way_on).await
    }

    /// Ends the run at the user's own daily limit, with nothing sent (b6 R1, R8).
    async fn limit_stop(
        &mut self,
        unanswered: &[TurnCall],
        why: NoRoom,
    ) -> Result<RunOutcome, Fault> {
        let provider = provider_of(&self.model);
        let reason = limit::reason_of(&why);
        for call in unanswered {
            self.rec
                .not_run(call, copy::not_run_stopped(reason, provider))
                .await?;
        }
        let way_on = WayOn {
            limit: Some(limit::stop_of(&why, provider)),
            ..WayOn::default()
        };
        let message = limit::copy_of(&why, provider, self.onboarding());
        self.rec.stop_for(reason, message, way_on).await
    }

    /// Ends the run of a chat that no key has given a model yet (Claude C3 K6).
    async fn no_model(&mut self) -> Result<RunOutcome, Fault> {
        let way_on = WayOn::with_key(AuthCause::KeyMissing, None);
        let message = copy::NO_KEY.to_owned();
        self.rec
            .stop_for(StopReason::AuthFailed, message, way_on)
            .await
    }

    /// The results of a turn that failed layer 1 (V2, G5): the error of each invalid call, `notRun` for the rest.
    async fn invalid_turn(
        &mut self,
        calls: &[TurnCall],
        results: &[Option<String>],
        malformation: Option<&str>,
    ) -> Result<(), Fault> {
        for (call, error) in calls.iter().zip(results) {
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
        Ok(())
    }

    /// The re-ask after a layer 1 failure (V2), or the stop once the re-asks ran out (V3, F5, H2).
    async fn reask(
        &mut self,
        reasks: &mut u32,
        errors: &[String],
    ) -> Result<Option<RunOutcome>, Fault> {
        let joined = errors.join("; ");
        if *reasks >= self.settings.layer1_retries {
            let message = if self.onboarding() {
                copy::onboarding_layer1_exhausted(&joined)
            } else {
                copy::layer1_exhausted(&joined)
            };
            return self
                .rec
                .stop(StopReason::Layer1RetriesExhausted, message)
                .await
                .map(Some);
        }
        *reasks += 1;
        self.rec
            .put(
                ChatEvent::Layer1Reask {
                    attempt: *reasks,
                    error: joined,
                },
                Map::new(),
            )
            .await?;
        self.rec
            .log(json!({
                "type": "layer1Reask",
                "taskId": self.rec.task_id,
                "attempt": *reasks,
                "errors": errors,
            }))
            .await;
        Ok(None)
    }

    /// Whether the chat is in Plan now (b7 MD4).
    fn is_in_plan(&self) -> bool {
        self.rec.sink.mode(&self.rec.chat_id) == ChatMode::Plan
    }

    /// Tells the model that Plan began or ended, if the last note says otherwise (b7 PL1).
    async fn tell_plan(&mut self) -> Result<(), Fault> {
        let is_plan = self.is_in_plan();
        if is_plan == self.rec.history.tail().is_plan_told {
            return Ok(());
        }
        let (text, kind) = if is_plan {
            (crate::plan::BEGAN_NOTE, HarnessNoteKind::PlanBegan)
        } else {
            (crate::plan::ENDED_NOTE, HarnessNoteKind::PlanEnded)
        };
        let note = ChatEvent::HarnessNote {
            task_id: self.rec.task_id.clone(),
            text: text.to_owned(),
            kind: Some(kind),
        };
        self.rec.put(note, Map::new()).await.map(|_| ())
    }

    /// The turn's last valid plan, stored, and a result for each of its calls (b7 PL2); `LeftPlan` when there is none to store.
    async fn propose(&mut self, calls: &[TurnCall]) -> Result<Proposed, Fault> {
        let plans = calls.iter().rev().filter(|c| c.name == PROPOSE_PLAN);
        let mut valid = plans.filter_map(|c| Some((c, plan_text(&c.args).ok()?)));
        let Some((chosen, text)) = valid.next().filter(|_| self.is_in_plan()) else {
            return Ok(Proposed::LeftPlan);
        };
        let proposed = self.rec.propose(chosen, text).await?;
        if proposed != Proposed::Stored {
            return Ok(proposed);
        }
        for call in calls {
            if call.call_id != chosen.call_id {
                self.rec
                    .not_run(call, crate::plan::NOT_RUN.to_owned())
                    .await?;
                continue;
            }
            let shown = ToolOutcome::Ok {
                output: Value::from(crate::plan::SHOWN),
            };
            let display = crate::plan::SHOWN.to_owned();
            self.rec
                .result(call, ToolResultOutcome::Ok, &shown, display)
                .await?;
        }
        Ok(proposed)
    }

    /// K2's stop after the third identical failure, with `notRun` for the turn's later calls.
    async fn repeated_stop(
        &mut self,
        call: &TurnCall,
        args: &str,
        rest: &[TurnCall],
    ) -> Result<RunOutcome, Fault> {
        let reason = StopReason::RepeatedToolFailure;
        for later in rest {
            self.rec
                .not_run(
                    later,
                    copy::not_run_stopped(reason, provider_of(&self.model)),
                )
                .await?;
        }
        let shown = tools::text::one_line(args, 200);
        let message = if self.onboarding() {
            copy::onboarding_repeated_failure(&call.name, &shown)
        } else {
            copy::repeated_failure(&call.name, &shown)
        };
        self.rec.stop(reason, message).await
    }

    /// Ends the run at the context limit, or as the user's Stop when that came first.
    async fn too_long(&mut self) -> Result<RunOutcome, Fault> {
        if self.cancel.is_cancelled() {
            return self.user_stop(&[]).await;
        }
        self.rec
            .stop(StopReason::ContextLimit, copy::CONTEXT_LIMIT.to_owned())
            .await
    }

    /// Whether the request fits the model's context size by its provider's measure (Claude C1 N11): the provider's estimate, and its count only when that is close; false also once the user stopped.
    async fn fits(
        &self,
        request: &CallRequest,
        context_tokens: Option<u64>,
        looked: &Looked,
    ) -> bool {
        let Some(size) = context_tokens else {
            return true;
        };
        let room = size.saturating_sub(ANSWER_RESERVE_TOKENS);
        let estimate = self.provider.estimate(request);
        if u128::from(estimate) * 100 <= u128::from(size) * COUNT_FROM_PERCENT {
            return true;
        }
        let counted = tokio::select! {
            counted = self.provider.count(request.clone(), looked) => counted,
            () = self.cancel.cancelled() => return false,
        };
        match counted {
            Ok(counted) => counted <= room,
            // The call itself gives the same error, with its own text.
            Err(ProviderError::AuthFailed { .. } | ProviderError::ModelNotFound) => true,
            Err(_) => estimate <= room,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the loop's turn order (G3) reads best as one sequence"
    )]
    async fn run(&mut self) -> Result<RunOutcome, Fault> {
        let was_limit = self.rec.history.tail().is_limit_stop();
        if let Some(cause) = self.resume {
            // P1.5 R3, W21, P1.6 I8, C11: the resume's run-start record, mirrored in tasks.jsonl, with its cause.
            let cause = (cause != ResumeCause::Restart).then_some(cause);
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
            // W4: the note, so the request never ends on a model turn; once while nothing new follows it (pol1 TN1).
            let text = match cause {
                ResumeCause::Restart => crate::history::RESUME_NOTE,
                ResumeCause::ProviderError => crate::history::PROVIDER_ERROR_NOTE,
                ResumeCause::Stopped => crate::history::STOPPED_NOTE,
            };
            let may_be_told = was_limit || cause == ResumeCause::ProviderError;
            let is_told = may_be_told && self.rec.history.ends_with_note(text);
            if !is_told {
                self.rec
                    .put(
                        ChatEvent::HarnessNote {
                            task_id: self.rec.task_id.clone(),
                            text: text.to_owned(),
                            kind: None,
                        },
                        Map::new(),
                    )
                    .await?;
            }
        }
        let mut declarations =
            tools::declarations_with(self.services.shell_timeout, self.services.shell_max_timeout);
        let slots = self.slots().await;
        let offered = tools::Offered {
            memory: self.start_memory.as_ref().is_some_and(|m| m.offered),
            outside: !slots.outside.is_empty(),
        };
        // M3 TD2, TD3: both memory tools or neither, for the whole task, after every other.
        if offered.memory {
            declarations.extend(tools::memory_declarations());
        }
        if offered.outside {
            declarations.extend(tools::outside_tools::declarations());
        }
        let system = system_instruction(&self.system_prompt, &slots);
        let mut reasks: u32 = 0;
        let mut repeat = RepeatGuard::default();
        // P1.6 Q5: the run's start and every finished tool turn are boundaries; a re-ask is not.
        let mut at_boundary = true;
        // b7 PL3: the messages that go in instead of the wait for a plan.
        let mut instead = None;
        let prompt = self.system_prompt.clone();
        let settings = self.settings.clone();
        let over = |request: &CallRequest| {
            let budgets = settings.budgets_of(&request.model);
            check_budgets(&prompt, &slots, request, &budgets, None).is_err()
        };
        loop {
            if self.cancel.is_cancelled() {
                return self.user_stop(&[]).await;
            }
            if !self.take_model() {
                return self.no_model().await;
            }
            // O3 E3 to E5, E9: past the allowance only the user's messages go on.
            let mut taken = instead.take();
            if taken.is_none() && self.rec.history.gate().card_due(&self.rec.task_id) {
                match self.escalate(&system, &declarations, &over).await? {
                    Escalated::Ended(outcome) => return Ok(outcome),
                    Escalated::Queued(entries) => taken = Some(entries),
                }
                repeat = RepeatGuard::default();
            }
            let (place, pass) = match self.take_place().await? {
                Ok(taken) => taken,
                Err(why) => {
                    if let Some(entries) = taken {
                        self.rec.sink.restore_queued(&self.rec.chat_id, entries);
                    }
                    return self.limit_stop(&[], why).await;
                }
            };
            if at_boundary || taken.is_some() {
                self.tell_plan().await?;
            }
            let context_tokens = self.provider.capabilities(&self.model).context_tokens;
            let mut request = self.request(&system, &declarations);
            // C5, H9, H10: over budget stops before any call.
            if over(&request) {
                if let Some(entries) = taken {
                    self.rec.sink.restore_queued(&self.rec.chat_id, entries);
                }
                return self
                    .rec
                    .stop(StopReason::ContextLimit, copy::CONTEXT_LIMIT.to_owned())
                    .await;
            }
            // P1.6 C13: queued messages go in only right before a call that is made.
            if at_boundary && taken.is_none() {
                taken = self.take_queued();
            }
            if taken.is_none() && !self.fits(&request, context_tokens, &pass.looked()).await {
                if self.is_moved() {
                    continue;
                }
                return self.too_long().await;
            }
            if let Some(entries) = taken {
                request.messages = self.messages_with(&entries);
                if over(&request) || !self.fits(&request, context_tokens, &pass.looked()).await {
                    self.rec.sink.restore_queued(&self.rec.chat_id, entries);
                    if self.is_moved() {
                        continue;
                    }
                    return self.too_long().await;
                }
                self.deliver_queued(entries).await?;
                request = self.request(&system, &declarations);
            }
            at_boundary = false;
            let turn = self.ask_model(request, (place, pass)).await?;
            // Layer 1 (V1, V2, G5): every call of the turn is checked first.
            let failure = match &turn.ending {
                // P1.5 S3, S4: what was produced stays; every unanswered call gets `notRun`.
                Ending::Cancelled => return self.user_stop(&turn.calls).await,
                Ending::Moved => continue,
                Ending::Error(ProviderError::MalformedToolCall) => {
                    let malformed = copy::malformed_tool_call(provider_of(&self.model));
                    let results: Vec<Option<String>> = turn.calls.iter().map(|_| None).collect();
                    Some((vec![malformed.clone()], results, Some(malformed)))
                }
                Ending::Error(e) => return self.provider_stop(&turn.calls, e).await,
                Ending::NoRoom(why) => return self.limit_stop(&turn.calls, *why).await,
                Ending::Finished(_, kind) if turn.calls.is_empty() => {
                    // P2.5 R1: one reminder per task, in the same run, before any `waiting`.
                    if !self.cancel.is_cancelled() && self.reminder_due().await {
                        self.rec
                            .put(
                                ChatEvent::HarnessNote {
                                    task_id: self.rec.task_id.clone(),
                                    text: crate::history::REMINDER_NOTE.to_owned(),
                                    kind: Some(HarnessNoteKind::Reminder),
                                },
                                Map::new(),
                            )
                            .await?;
                        at_boundary = true;
                        continue;
                    }
                    if turn.said && *kind == FinishKind::Answered && self.close_answered().await? {
                        return Ok(RunOutcome::Finished);
                    }
                    if !self.rec.task_state(TaskRunState::Waiting, None).await? {
                        // B2: a Stop was accepted as the turn ended.
                        return self.rec.user_stopped().await;
                    }
                    return Ok(RunOutcome::Waiting);
                }
                Ending::Finished(..) => {
                    let results: Vec<Option<String>> = turn
                        .calls
                        .iter()
                        .map(|c| tools::validate_offered(&c.name, &c.args, offered).err())
                        .collect();
                    let errors: Vec<String> = results.iter().flatten().cloned().collect();
                    (!errors.is_empty()).then_some((errors, results, None))
                }
            };
            if let Some((errors, results, malformation)) = failure {
                self.invalid_turn(&turn.calls, &results, malformation.as_deref())
                    .await?;
                if let Some(stopped) = self.reask(&mut reasks, &errors).await? {
                    return Ok(stopped);
                }
                continue;
            }
            reasks = 0;
            match self.propose(&turn.calls).await? {
                Proposed::LeftPlan => {}
                Proposed::Stopped => return self.user_stop(&turn.calls).await,
                Proposed::Stored => {
                    instead = self.take_queued();
                    if instead.is_some() {
                        at_boundary = true;
                        continue;
                    }
                    if !self.rec.task_state(TaskRunState::Waiting, None).await? {
                        return self.rec.user_stopped().await;
                    }
                    return Ok(RunOutcome::Waiting);
                }
            }
            // P2.5 F2: `finish_task` closes only if every earlier call of its turn ended `ok`.
            let mut turn_ok = true;
            // L2: the turn's calls, one after another, in the model's order.
            for (i, call) in turn.calls.iter().enumerate() {
                if self.cancel.is_cancelled() {
                    return self.user_stop(&turn.calls[i..]).await;
                }
                if call.name == FINISH_TASK {
                    if turn_ok {
                        if let Some(outcome) = self.finish(call, &turn.calls[i + 1..]).await? {
                            return Ok(outcome);
                        }
                        // O3 F3, F6: the task is still open, and the calls after it have their results.
                        let args = canonical_json(&Value::Object(call.args.clone()));
                        if !self.rec.history.gate().card_due(&self.rec.task_id)
                            && repeat.observe(&call.name, &args, true)
                        {
                            return self.repeated(&call.name, &args).await;
                        }
                        break;
                    }
                    self.rec
                        .not_run(call, finish_task::NOT_RUN_EARLIER_FAILED.to_owned())
                        .await?;
                    continue;
                }
                let Some(ok) = self.run_call(call).await? else {
                    // P2.4 A4: a Stop ended the call's prompt; the call gets `notRun`.
                    return self.user_stop(&turn.calls[i..]).await;
                };
                turn_ok &= ok;
                if self.cancel.is_cancelled() {
                    return self.user_stop(&turn.calls[i + 1..]).await;
                }
                let args = canonical_json(&Value::Object(call.args.clone()));
                if repeat.observe(&call.name, &args, !ok) {
                    return self.repeated_stop(call, &args, &turn.calls[i + 1..]).await;
                }
            }
            at_boundary = true;
        }
    }
}

/// The seq of a task's request and of the one before it, and the memory it started with. Any of them may be missing.
async fn starts_of(
    store: Arc<Store>,
    chat: ChatId,
    task: String,
) -> (Option<u64>, Option<u64>, Option<Box<StartMemory>>) {
    let starts = blocking(move || {
        let tasks = store.read_tasks(&chat).unwrap_or_default();
        (
            task::request_seq_of(&tasks, &task),
            task::previous_request_seq(&tasks, &task),
            task::start_memory_of(&tasks, &task).map(Box::new),
        )
    });
    starts.await.unwrap_or_default()
}

/// Runs one task's loop to its end (L1); the caller has already set the chat `running` (P1.5 M2).
pub async fn run_task(run: TaskRun) -> RunEnd {
    let TaskRun {
        store,
        provider,
        sink,
        clock,
        chat_id,
        task_id,
        mode,
        folder: _,
        home,
        global_excludes,
        system_prompt,
        settings,
        history,
        cancel,
        resume,
        tool_hook,
        workspace,
        services,
        memory,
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
    let (task_start, previous_start, start_memory) =
        starts_of(Arc::clone(&store), chat_id.clone(), task_id.clone()).await;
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
        verdicted: HashMap::new(),
        live_book: services.auto.seams.live_book.clone(),
        live_gate: services.gate.live_book.clone(),
        connections: services
            .outside
            .as_ref()
            .map(|tools| Arc::clone(&tools.connections)),
    };
    let mut agent = Loop {
        picked: rec.sink.model_watch(&chat_id),
        picked_level: rec.sink.thinking_watch(&chat_id),
        rec,
        model: settings.model.clone().unwrap_or_default(),
        cancel,
        resume,
        tool_hook,
        provider,
        clock,
        settings,
        system_prompt,
        home,
        global_excludes,
        memory_view: RunView::of(&memory, start_memory.as_deref(), &workspace.project_id),
        workspace,
        services,
        task_start,
        previous_start,
        mode,
        memory,
        start_memory,
        outside_ids: Vec::new(),
    };
    let outcome = match mode {
        RunMode::Chat => Box::pin(agent.run()).await,
        RunMode::Onboarding { prompt_version } => {
            Box::pin(agent.run_onboarding(prompt_version)).await
        }
    }
    .unwrap_or(RunOutcome::Failed);
    // A store failure leaves the run cut off for the next repair (P1.5 R2, H38); `stopped` until then.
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

/// Appends one record of a close stored as a unit and gives it back with its seq; a failure is left to repair.
fn append_record(
    store: &Store,
    chat: &ChatId,
    mut body: Map<String, Value>,
) -> Option<(Appended, Map<String, Value>)> {
    match store.append_message_quiet(chat, &body) {
        Ok(stored) => {
            body.insert("seq".to_owned(), Value::from(stored.seq));
            Some((stored, body))
        }
        Err(e) => {
            tracing::error!(chat = %chat, error = %e, "a chat record could not be stored; the run stops");
            None
        }
    }
}

/// Appends the record that follows a final one (CH1); a failure is left to repair (CH3).
fn append_after(
    store: &Store,
    chat: &ChatId,
    mut body: Map<String, Value>,
    event: ChatEvent,
) -> Option<(Appended, ChatEvent, Map<String, Value>)> {
    match store.append_message_quiet(chat, &body) {
        Ok(stored) => {
            body.insert("seq".to_owned(), Value::from(stored.seq));
            Some((stored, event, body))
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "a record after the final state could not be stored; repair adds it");
            None
        }
    }
}

fn log_state_error(e: &StoreError) {
    tracing::error!(error = %e, "the chat's state could not be written");
}
