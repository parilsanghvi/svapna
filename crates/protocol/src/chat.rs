//! Chats on the wire (P1.4 M1 to M8); record-only fields are not in these types, so never sent (M6, G1).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::UserMessageSpan;
use crate::auto::{
    AutoAvailability, AutoClass, AutoDegraded, AutoOutcome, AutoStage, JudgeCause, PromptStop,
    ScriptPin, ScriptView, TaskUsage,
};
use crate::catch_up::{BranchAt, CatchUpSkipReason, CatchUpTotals, ChatMove, LeftOut};
use crate::gate::{
    GateCardAnswer, GateChange, GateFailed, GateLayer, GateLayerKind, GateOutput, GatePlan,
    GateResult, PromptGateCheck, TaskGate,
};
use crate::models::{JobModels, ModelThinking};
use crate::permission::{ChatMode, PermissionAnswer, PermissionReason};
use crate::pictures::ChatPicture;
use crate::project_config::{ProjectConfigProposal, ReviewLevel};
use crate::provider::{AuthStop, DeclineStop, ProviderId};
use crate::review::{ReviewAnswer, ReviewCardTask, ReviewReason, ReviewSection, TaskReview};
use crate::tool_servers::{OutsideAsk, OutsideLine, OutsideResult, OutsideStage};
use crate::workspace::{TaskFlag, WorkspaceState};

/// Params of `chat.create` (M1): the folder the chat works in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatCreateParams {
    /// The picked folder, as an absolute path.
    pub folder: String,
}

/// Result of `chat.create` (M1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatCreateResult {
    /// The new chat.
    pub chat_id: String,
    /// The project the folder resolved to.
    pub project_id: String,
}

/// Params of `chat.send` (M2); an invalid message gets `invalidMessage`, not a plain -32602 (P1.2 S23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSendParams {
    /// The chat to send to.
    pub chat_id: String,
    /// The user's message, as spans. A client cannot set `author` (S23).
    pub message: Vec<UserMessageSpan>,
    /// The ids of its pictures, in order (b8 WA1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub pictures: Vec<String>,
}

/// Result of `chat.send` (M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSendResult {
    /// The `seq` of the stored user message.
    #[ts(type = "number")]
    pub seq: u64,
    /// The task the message opened or continued (T1, F4).
    pub task_id: String,
}

/// Params of `chat.list` (M3): the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatListParams {}

/// A chat's state on the wire (P1.2 D5, P1.4 T2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatState {
    /// Nothing running.
    Idle,
    /// The loop is running.
    Running,
    /// Stopped by the user (P1.5).
    Stopped,
    /// Cut off by a daemon exit (P1.5).
    Interrupted,
}

/// What a chat is for, set when it is created (O7 H1, P2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatKind {
    /// A chat with the user.
    #[default]
    Chat,
    /// The one run that drafts a project's checks (O7).
    Onboarding,
}

/// One chat's meta (M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatInfo {
    /// The chat's id.
    pub chat_id: String,
    /// Its project.
    pub project_id: String,
    /// The folder it works in, as picked.
    pub folder: String,
    /// What it is for (O7 P2); an older daemon's chats are all `chat`.
    #[serde(default)]
    pub kind: ChatKind,
    /// Its state.
    pub state: ChatState,
    /// When it was created, RFC 3339 in UTC.
    pub created_at: String,
    /// The highest stored `seq`.
    #[ts(type = "number")]
    pub last_seq: u64,
    /// Its workspace state (P2.2 PR1); absent for a chat that has none yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_state: Option<WorkspaceState>,
    /// Its permission mode, from its records (P2.4 M2).
    #[serde(default)]
    pub mode: ChatMode,
    /// Whether a permission prompt or init offer waits for an answer (P2.4 A2).
    #[serde(default)]
    pub pending_ask: bool,
    /// Whether the chat has an open task, which Mark done, Close task and Discard act on (P2.5 PR1).
    #[serde(default)]
    pub open_task: bool,
    /// Its title, from its first user message (sidebar T1); absent before one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// When it was last active, RFC 3339 in UTC (sidebar T2); absent from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_activity_at: Option<String>,
    /// Where its project was last seen, for the sidebar's group header (sidebar T3); absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    /// The notice version its project acknowledged, or null (A3 M8).
    #[serde(default)]
    pub auto_notice_version: Option<u32>,
    /// Every lasting cause that makes Auto act like Ask, in D1's order, whatever the chat's mode (A3 D3).
    #[serde(default)]
    pub auto_degraded: Vec<AutoDegraded>,
    /// The pending prompt's id, while one waits (A3 P10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_ask_id: Option<String>,
    /// The chat's mode when the pending prompt was raised (A3 P10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_ask_mode: Option<ChatMode>,
    /// The pending review card's id, while one waits (O6 W1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_review_id: Option<String>,
    /// The chat's mode when that card was stored (O6 W1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_review_mode: Option<ChatMode>,
    /// The pending gate card's id, while one waits (UI-2 GC1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_gate_card_id: Option<String>,
    /// The model its next request goes to; null while there is none, for want of a key (Claude C3 M1).
    #[serde(default)]
    pub model: Option<String>,
    /// That model's provider.
    #[serde(default)]
    pub provider: Option<ProviderId>,
    /// The model the chat started on, when the menu doesn't have it (Claude C5 W2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_model: Option<String>,
    /// The thinking level the user picked; absent while each model thinks at its own default (b5 TL7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_pick: Option<String>,
    /// What it waits for besides a card (pol3 CE5); absent for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<ChatWaitsFor>,
}

/// The shell commands and checks run in (O7 P2, P2.3 B2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ShellName {
    /// Git Bash.
    GitBash,
    /// Windows PowerShell.
    Powershell,
}

/// Result of `chat.list` (M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatListResult {
    /// Every chat, in id order.
    pub chats: Vec<ChatInfo>,
    /// Whether this build offers Auto; absent means `off` (A3 M6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_availability: Option<AutoAvailability>,
    /// The shell found for this daemon, live at each call; absent when none was (O7 P2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<ShellName>,
    /// The model each job uses now (Claude C4 J5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<JobModels>,
    /// The thinking levels of every model a chat here uses or may use (b5 TL7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<Vec<ModelThinking>>,
    /// Those of the same models that read pictures (b8 MG8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub picture_models: Vec<String>,
}

/// Params of `chat.get` (M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatGetParams {
    /// The chat to read.
    pub chat_id: String,
}

/// One stored event with its `seq` (M3, M5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredChatEvent {
    /// The event's sequence number.
    #[ts(type = "number")]
    pub seq: u64,
    /// The event, without its stored-only fields (M6, G1).
    pub event: ChatEvent,
    /// When it was stored, RFC 3339 in UTC to the second (UI-2 TM1); absent for `textDelta` and older events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stored_at: Option<String>,
}

/// Result of `chat.get` (M3): the chat's meta plus every stored event, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatGetResult {
    /// The chat's meta.
    #[serde(flatten)]
    pub chat: ChatInfo,
    /// Every stored event, in `seq` order.
    pub events: Vec<StoredChatEvent>,
    /// The ids of deleted pictures whose file another program still holds (b8 ST8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub pictures_held: Vec<String>,
}

/// Who a started message is from (M5); user messages are `userMessage` events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MessageRole {
    /// The model.
    Model,
}

/// How a tool call ended (M5, L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolResultOutcome {
    /// The tool ran and succeeded.
    Ok,
    /// The tool failed, or the call failed layer 1 (V2, V4).
    Error,
    /// The call never ran (L3, V2).
    NotRun,
}

/// Why a back-off started (M5, passed through from P1.3 I4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RetryingReason {
    /// A per-minute rate limit.
    RateLimited,
    /// A 429 that could not be classified.
    QuotaUnclear,
    /// A temporary failure.
    Transient,
}

/// A task's state (T2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskRunState {
    /// The loop is running.
    Running,
    /// The model ended its turn with no tool call, or the checks wait for the project's settings (O3 P7).
    Waiting,
    /// The run stopped; `reason` says why.
    Stopped,
    /// The task was closed with `finish_task`, Mark done or Close task (P2.5 C1); terminal.
    Finished,
    /// The task's changes were discarded (P2.5 X4); terminal.
    Discarded,
}

/// What a chat waits for besides a card (pol3 CE5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatWaitsFor {
    /// Its last finished work couldn't be brought into the user's folder.
    BringBack,
    /// Its last run ended with a failed check and an open task.
    FailedCheck,
    /// A plan waits for the user (b7 CD4).
    Plan,
}

/// Who closed a task (P2.5 C3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskClosedBy {
    /// The agent, with `finish_task`.
    Agent,
    /// The user, with Mark done, Close task or Discard.
    User,
    /// svapna, after a turn that only answered (P2.5 AO1).
    Harness,
}

/// How a task was closed (P2.5 C3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskClosedAs {
    /// `finish_task` or Mark done.
    Done,
    /// Close task: its changes kept and committed.
    Abandoned,
}

/// Whose memory a finished task names: the user's, or its chat's project's (M3 DV1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskMemoryScope {
    /// The user's.
    User,
    /// The project's.
    Project,
}

/// A memory the agent said shaped its work on a finished task (M3 DV1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskMemory {
    /// The memory.
    pub id: String,
    /// Whose it is.
    pub scope: TaskMemoryScope,
    /// Its title when the agent said so; absent when svapna couldn't read it or can't show it (M3 DV2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Whether the task's checks ran (P2.5 C1, O3 P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskChecks {
    /// No checks ran.
    NoneRan,
    /// A gate run of the task passed or failed; `gate` has the results.
    Ran,
}

/// What a harness note is for (P2.5 R1, Q7); absent for P1.5's resume notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HarnessNoteKind {
    /// The one reminder to call `finish_task` (P2.5 R1).
    Reminder,
    /// The user closed the task with Mark done or Close task (P2.5 Q7).
    Closed,
    /// The user discarded the task's changes (P2.5 Q7).
    Discarded,
    /// `finish_task` closed the task: its changed files, for the next task (CH1).
    Handoff,
    /// The user let the agent try again after the last failed checks (O3 E6); it starts a run.
    GateRetry,
    /// The agent is asked for a plan before the gate card (O3 E5).
    PlanRequest,
    /// The listing an onboarding run starts from (O7 X3).
    OnboardingListing,
    /// An onboarding run's next call is its last (O7 R7).
    OnboardingLastCall,
    /// The user kept their own version of files at a bring-back (#304 K7).
    Kept,
    /// The copy took in what changed in the folder, or the chat moved (catch-up N1, M4).
    CaughtUp,
    /// The folder is on another branch than the chat's (catch-up B4).
    FolderBranch,
    /// The chat is in Plan mode from here on (b7 PL1).
    PlanBegan,
    /// The chat has left Plan mode (b7 PL1).
    PlanEnded,
}

/// Why a run stopped (L7, V3, C5, K2): `taskState stopped`'s `reason` and the `error` event's `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StopReason {
    /// The provider's quota for the key, or the account's credit, is used up.
    QuotaExhausted,
    /// The provider is rate-limiting the key.
    RateLimited,
    /// The request is over the account's per-minute token limit.
    RequestTooLarge,
    /// The key is missing or was rejected.
    AuthFailed,
    /// The configured model does not exist.
    ModelNotFound,
    /// Gemini blocked the response.
    Blocked,
    /// Claude declined to answer (Claude C3 D1).
    Declined,
    /// The provider rejected the request.
    InvalidRequest,
    /// A temporary provider failure.
    Transient,
    /// Layer 1 re-asks ran out (V3).
    Layer1RetriesExhausted,
    /// The history is over its budget (C5).
    ContextLimit,
    /// The same tool call failed three times in a row (K2).
    RepeatedToolFailure,
    /// The user stopped the answer, or quit the daemon (P1.5 S4, T3).
    UserStopped,
    /// The daemon was cut off mid-run and the run was repaired (P1.5 R2).
    InterruptedByRestart,
    /// `finish_task`'s commit failed; the task stays open (P2.5 C5).
    CommitFailed,
    /// An onboarding run reached a limit with no proposal, or could not start (O7 R9, H10).
    OnboardingLimit,
}

/// Params of `chat.cancel` (P1.5 S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatCancelParams {
    /// The chat to stop.
    pub chat_id: String,
}

/// Result of `chat.cancel`: the empty object `{}`, answered at once (S1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatCancelResult {}

/// Params of `chat.subscribe` (P1.5 P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSubscribeParams {
    /// The chat.
    pub chat_id: String,
    /// The last seq the client has; every later event is sent, 0 for all.
    #[ts(type = "number")]
    pub after_seq: u64,
}

/// Result of `chat.subscribe` (P1.5 P1): sent before any replayed event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSubscribeResult {
    /// The highest stored seq at subscribe time; events up to it are replayed, later ones are live.
    #[ts(type = "number")]
    pub last_seq: u64,
    /// Deleted pictures whose file is still on the disk (b8 ST8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub pictures_held: Vec<String>,
}

/// Params of `chat.unsubscribe` (P1.5 P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatUnsubscribeParams {
    /// The chat.
    pub chat_id: String,
}

/// Result of `chat.unsubscribe`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatUnsubscribeResult {}

/// Params of `chat.resume` (P1.5 R3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatResumeParams {
    /// The chat whose cut-off task to resume.
    pub chat_id: String,
}

/// Result of `chat.resume` (P1.5 R3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatResumeResult {
    /// The task being resumed.
    pub task_id: String,
}

/// Why a subscription was dropped (P1.5 P5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SubscriptionEndedReason {
    /// The connection's outbound queue overflowed; subscribe again from the last seq received.
    SlowClient,
    /// Synthetic, from the client library: its own notification queue overflowed (P1.6 I2).
    SlowConsumer,
}

/// Why a task resumed (P1.6 I8); absent on a resume after a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResumeCause {
    /// A resume after a daemon restart (P1.5 R3).
    Restart,
    /// A `chat.resume` after a provider-error stop (P1.6 I8).
    ProviderError,
    /// A `chat.resume` on another model, after the user's stop or in a chat too long for the model before (Claude C4 S5).
    Stopped,
}

/// A message held in a chat's queue (P1.6 Q2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QueuedMessage {
    /// The entry's id.
    pub queue_id: String,
    /// The spans exactly as composed.
    pub spans: Vec<UserMessageSpan>,
    /// Its pictures, in order (b8 ST5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ChatPicture>>")]
    pub pictures: Vec<ChatPicture>,
}

/// Params of `chat.queue` (P1.6 Q1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatQueueParams {
    /// The chat.
    pub chat_id: String,
    /// The message, validated like `chat.send`'s.
    pub spans: Vec<UserMessageSpan>,
    /// The ids of its pictures, in order (b8 WA1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub pictures: Vec<String>,
}

/// Result of `chat.queue` (P1.6 Q1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatQueueResult {
    /// The entry's id, also stamped on its user message record.
    pub queue_id: String,
    /// True when it was delivered at once, as `chat.send` would.
    pub delivered: bool,
}

/// Params of `chat.unqueue` (P1.6 Q1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatUnqueueParams {
    /// The chat.
    pub chat_id: String,
    /// The pending or returned entry to remove.
    pub queue_id: String,
}

/// Result of `chat.unqueue` (P1.6 Q1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatUnqueueResult {
    /// The removed entry's spans.
    pub spans: Vec<UserMessageSpan>,
    /// Its pictures, which belong to the window that took it from now on (b8 ST5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ChatPicture>>")]
    pub pictures: Vec<ChatPicture>,
}

/// Params of the `chat.queueChanged` notification (P1.6 Q4, Q2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatQueueChangedParams {
    /// The chat.
    pub chat_id: String,
    /// Waiting for the next tool-call boundary, in order.
    pub pending: Vec<QueuedMessage>,
    /// Returned by a stop, for a client to take back with `chat.unqueue`.
    pub returned: Vec<QueuedMessage>,
    /// A one-time notice, in the first change after the queue file was set aside (P1.6 C15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<QueueNotice>,
}

/// A notice carried once by `chat.queueChanged` (P1.6 C15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum QueueNotice {
    /// The chat's queue file was damaged or newer and was set aside.
    QueueUnreadable,
}

/// Params of the `chat.stateChanged` notification (P1.6 I7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatStateChangedParams {
    /// The chat.
    pub chat_id: String,
    /// Its new state.
    pub state: ChatState,
    /// The chat's highest stored seq when the change was stored.
    #[ts(type = "number")]
    pub last_seq: u64,
    /// Whether a permission prompt or init offer waits for an answer (P2.4 A2).
    #[serde(default)]
    pub pending_ask: bool,
    /// When the chat was last active (sidebar T2); absent from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_activity_at: Option<String>,
    /// The chat's title (sidebar T1), so a first message titles the row without a list reload; absent before one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The pending prompt's id, while one waits (A3 P10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_ask_id: Option<String>,
    /// The chat's mode when the pending prompt was raised (A3 P10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_ask_mode: Option<ChatMode>,
    /// The pending review card's id, while one waits (O6 W1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_review_id: Option<String>,
    /// The chat's mode when that card was stored (O6 W1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_review_mode: Option<ChatMode>,
    /// The pending gate card's id, while one waits (UI-2 GC1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_gate_card_id: Option<String>,
    /// The model its next request goes to, when it was given or changed since the daemon started (Claude C3 M1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// That model's provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ProviderId>,
    /// What it waits for besides a card (pol3 CE5); absent for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<ChatWaitsFor>,
}

/// Params of `chat.rename` (pol6 RN6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatRenameParams {
    /// The chat.
    pub chat_id: String,
    /// The user's name for it; an empty one brings the automatic title back.
    pub name: String,
}

/// Result of `chat.rename`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatRenameResult {
    /// The chat's title now; absent when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Params of `chat.toolResult` (P1.6 I5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatToolResultParams {
    /// The chat.
    pub chat_id: String,
    /// The seq of a `toolResult` event.
    #[ts(type = "number")]
    pub seq: u64,
    /// Whether the whole kept text of an outside tool's result is wanted too (V2.6 MCP5 D5).
    #[serde(default)]
    pub with_kept: bool,
}

/// Result of `chat.toolResult` (P1.6 I5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatToolResultResult {
    /// The result exactly as given to the model.
    pub model_copy: Value,
    /// For a use of an outside tool: what was sent and what came back, apart (V2.6 MCP5 D5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub outside: Option<OutsideResult>,
}

/// Params of the `chat.subscriptionEnded` notification (P1.5 P5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SubscriptionEndedParams {
    /// The chat.
    pub chat_id: String,
    /// Why.
    pub reason: SubscriptionEndedReason,
}

/// A chat event, tagged with `type` (P1.1 K26, P1.4 M5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum ChatEvent {
    /// The stored user message.
    UserMessage {
        /// svapna's id for the message (a `UUIDv7`).
        message_id: String,
        /// The spans exactly as stored.
        spans: Vec<UserMessageSpan>,
        /// Its pictures, in order (b8 ST2).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<ChatPicture>>")]
        pictures: Vec<ChatPicture>,
    },
    /// A model message started.
    MessageStarted {
        /// svapna's id for the message (a `UUIDv7`).
        message_id: String,
        /// Always `model`.
        role: MessageRole,
    },
    /// Streamed text of one part, coalesced into ~100 ms batches (M8).
    TextDelta {
        /// The message.
        message_id: String,
        /// The part the text belongs to.
        part_index: u32,
        /// The text.
        text: String,
    },
    /// A text part is complete; its record also stores the full text, never sent (F6, H13).
    PartEnd {
        /// The message.
        message_id: String,
        /// The part.
        part_index: u32,
    },
    /// The model called a tool.
    ToolCall {
        /// The message.
        message_id: String,
        /// The part.
        part_index: u32,
        /// svapna's call id.
        call_id: String,
        /// The tool's name.
        name: String,
        /// The arguments, always a JSON object.
        args: Map<String, Value>,
        /// The running line's words, for the window only (UI-2 TL1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// A tool call's result.
    ToolResult {
        /// The call this answers.
        call_id: String,
        /// The tool's name.
        name: String,
        /// How it ended.
        outcome: ToolResultOutcome,
        /// A one-line summary for the collapsed tool line.
        display: String,
        /// How a use of an outside tool went (V2.6 MCP5 D4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        outside: Option<OutsideLine>,
    },
    /// Where a use of an outside tool is: its program starts, or the call goes out (V2.6 MCP5 D4a).
    ToolProgress {
        /// The call.
        call_id: String,
        /// The step.
        stage: OutsideStage,
        /// The server's name.
        server: String,
        /// The tool that is called now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        tool: Option<String>,
    },
    /// A model message ended; `finishReason` is Gemini's raw reason, or `error` (G3).
    MessageEnded {
        /// The message.
        message_id: String,
        /// Why it ended.
        finish_reason: String,
    },
    /// The provider is backing off before another attempt (P1.3 I4).
    Retrying {
        /// The attempt about to be sent.
        attempt: u32,
        /// How long the wait is, in seconds.
        wait_seconds: f64,
        /// Why.
        reason: RetryingReason,
        /// The provider called; absent for Gemini (Claude C3 W1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<ProviderId>,
    },
    /// The model's turn failed layer 1 and is asked again (V2).
    Layer1Reask {
        /// The re-ask number in a row, from 1.
        attempt: u32,
        /// The exact validation error.
        error: String,
    },
    /// A task's state changed (T2).
    TaskState {
        /// The task.
        task_id: String,
        /// Its state.
        state: TaskRunState,
        /// Why it stopped, for `stopped`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<StopReason>,
    },
    /// The run failed; `message` is plain copy for the user (L7).
    Error {
        /// What failed.
        kind: StopReason,
        /// What to tell the user.
        message: String,
        /// The key it needs, for `authFailed` (Claude C3 K6).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auth: Option<AuthStop>,
        /// What was declined, for `declined` (Claude C3 D1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declined: Option<DeclineStop>,
    },
    /// The user asked to stop (`chat.cancel` or Quit); stored first so a restart sees a user stop (W1).
    CancelRequested {
        /// The task.
        task_id: String,
    },
    /// A resume after a restart starts: a resume's run-start record (P1.5 R3, W21).
    Resumed {
        /// The task resumed.
        task_id: String,
        /// Why it resumed; absent for a restart (P1.6 I8).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<ResumeCause>,
    },
    /// A note from svapna to the model, not from the user (P1.5 W4: the resume note; P2.5 R1: the reminder).
    HarnessNote {
        /// The task.
        task_id: String,
        /// The note as the model gets it.
        text: String,
        /// What the note is for; absent for a resume note.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<HarnessNoteKind>,
    },
    /// A tool call waits for the user's permission (P2.4 A1).
    PermissionAsked {
        /// The prompt, answered with `permission.answer`.
        ask_id: String,
        /// The call it holds.
        call_id: String,
        /// The tool's name.
        tool: String,
        /// The whole command, or for file tools the final normalised path judged.
        summary: String,
        /// Why it asks (P2.1 V1).
        reasons: Vec<PermissionReason>,
        /// The agent's own note of what the call does, carried verbatim, for every tool (A3 T1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        /// The rule Allow and remember would write, in P2.1 R6's display form; `null` when not offered.
        always_allow: Option<String>,
        /// The answers offered, in the order allow once, allow for this task, Allow and remember, deny (A3 P1, P3).
        #[serde(default)]
        offers: Vec<PermissionAnswer>,
        /// Why it stopped, on every prompt raised in Auto and on a task check's prompt in any mode (A3 P2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stop: Option<PromptStop>,
        /// The scripts it would run that aren't known (A3 S6).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scripts: Option<Vec<ScriptView>>,
        /// True when a git fetch or push allowed here can't log in (A3 G3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        git_login_off: Option<bool>,
        /// The project check it holds, whose command `summary` shows redacted (O3 P5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gate_check: Option<PromptGateCheck>,
        /// The outside tool it holds, or the program that wants to start (V2.6 MCP3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outside: Option<OutsideAsk>,
    },
    /// A prompt or init offer was answered (P2.4 A3, N2).
    PermissionAnswered {
        /// The prompt.
        ask_id: String,
        /// The answer.
        answer: PermissionAnswer,
        /// The rule Always allow wrote, when it was written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule_id: Option<String>,
        /// The answered action's key (A3 J4, P8).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action_key: Option<String>,
        /// The scripts an allow pinned (A3 S5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pins: Option<Vec<ScriptPin>>,
    },
    /// The judge allowed or blocked a call in Auto (A3 C2).
    AutoVerdict {
        /// The call.
        call_id: String,
        /// What became of it.
        outcome: AutoOutcome,
        /// The class.
        class: AutoClass,
        /// The stage that answered.
        stage: AutoStage,
        /// True when a sticky block was given again with no judge call (C3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repeat: Option<bool>,
    },
    /// A prompt or init offer ended unanswered: a Stop, Quit or restart (P2.4 A4, A5).
    PermissionCancelled {
        /// The prompt.
        ask_id: String,
    },
    /// The rule a prompt's Always allow wrote was removed by its Undo (P2.4 AU3).
    PermissionRuleUndone {
        /// The prompt.
        ask_id: String,
        /// The removed rule.
        rule_id: String,
    },
    /// A write call in a chat on a folder that is not a git repo offers to initialise git (P2.4 N2).
    InitGitOffered {
        /// The offer, answered with `permission.answer`.
        ask_id: String,
        /// The call it holds.
        call_id: String,
        /// The folder git would be initialised in.
        folder: String,
    },
    /// The user asked svapna to remember something; no message, and nothing the agent is shown (V2.5 D9 M1).
    Remembered {
        /// The item it is on the project's waiting list as.
        item_id: String,
        /// The words exactly as sent, `/remember` included.
        spans: Vec<UserMessageSpan>,
    },
    /// The chat's permission mode changed (P2.4 M2).
    ModeChanged {
        /// The new mode.
        mode: ChatMode,
    },
    /// The chat's model changed; no request tells of it (Claude C3 M3).
    ModelChanged {
        /// The new model.
        model: String,
        /// The one before; absent when the chat had none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<String>,
    },
    /// The user deleted a picture; its file goes after this is stored (b8 ST8).
    PictureDeleted {
        /// The picture.
        id: String,
        /// Its number in the chat.
        number: u32,
    },
    /// A deleted picture's file is gone now; never stored (b8 ST8).
    PictureFileGone {
        /// The picture.
        id: String,
    },
    /// The user picked how hard the chat's model thinks; no request tells of it (TH5, b5 TL2).
    ThinkingLevelChanged {
        /// The level, by the provider's name for it; null when the chat follows each model's default again.
        level: Option<String>,
    },
    /// Auto asks the user about each command that svapna's rules don't settle, for as long as the check's model stays; once per chat and model of the chat (Claude C3 J5, J6).
    AutoCheckOff {
        /// Why: `notReady` or `notMeasured`.
        cause: JudgeCause,
        /// The check's model.
        model: String,
    },
    /// What the model said it does between its tool calls; no part of its answer (Claude C3 T1).
    AgentNote {
        /// The message.
        message_id: String,
        /// Its place among the message's parts.
        part_index: u32,
        /// The note.
        text: String,
    },
    /// The project's checks start on the task; stored before anything of the run (O3 D2).
    GateStarted {
        /// The task.
        task_id: String,
        /// The task's gate run, from 1.
        run: u32,
        /// The `finish_task` call it belongs to.
        call_id: String,
    },
    /// A check, or the completion judge, is about to start (O3 P3).
    GateProgress {
        /// The task.
        task_id: String,
        /// The gate run.
        run: u32,
        /// The check's layer.
        layer: GateLayerKind,
        /// The check's name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its place among the layer's checks, from 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<u32>,
        /// How many checks the layer has.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<u32>,
    },
    /// A gate run ended; exactly one per `gateStarted` (O3 D3).
    GateFinished {
        /// The task.
        task_id: String,
        /// The gate run.
        run: u32,
        /// How it ended.
        result: GateResult,
        /// The layers that started; empty for `cutOff`.
        layers: Vec<GateLayer>,
        /// What failed, for `failed`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed: Option<GateFailed>,
        /// The end of the failing check's output, for the window only (UI-2 GC4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed_output: Option<GateOutput>,
    },
    /// The task's failed runs passed its allowance, so the user decides (O3 E4, P4).
    GateCard {
        /// The task.
        task_id: String,
        /// The card, answered with `gate.answer`.
        card_id: String,
        /// The task's failed runs.
        failed_runs: u32,
        /// How many of them could go back to the agent.
        allowance: u32,
        /// Whether a plan is above the card; absent unless the project asks for one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<GatePlan>,
        /// How many files the tree its checks ran on changes; absent on a card from before that tree was stored (b4 DM4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files_changed: Option<u32>,
    },
    /// The user answered a gate card, or wrote a message instead (O3 E6 to E9).
    GateCardAnswered {
        /// The card.
        card_id: String,
        /// The answer.
        answer: GateCardAnswer,
    },
    /// The agent proposed a plan, and the run ends (b7 PL2).
    PlanProposed {
        /// The task.
        task_id: String,
        /// The plan.
        plan_id: String,
        /// Its text, in Markdown.
        text: String,
    },
    /// The user accepted a plan, which also sets the chat's mode (b7 PL5).
    PlanAccepted {
        /// The plan.
        plan_id: String,
        /// The chat's new mode.
        mode: ChatMode,
    },
    /// A task was closed and its changes committed: the close's commit point (P2.5 C1).
    TaskFinished {
        /// The task.
        task_id: String,
        /// Who closed it.
        by: TaskClosedBy,
        /// How.
        closed_as: TaskClosedAs,
        /// The task commit; absent when nothing changed or the chat is read-only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
        /// How many paths the commit changed.
        files_changed: u32,
        /// The commit's files with their statuses, at most 100 (UI-2 FL1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files: Option<Vec<GateChange>>,
        /// How many files `files` leaves out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files_more: Option<u32>,
        /// Whether checks ran.
        checks: TaskChecks,
        /// The checks' results, exactly when `checks` is `ran` (O3 P1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gate: Option<TaskGate>,
        /// The commit's flags (P2.2 K6).
        flags: Vec<TaskFlag>,
        /// The nested repositories the commit left out, at most 5; absent for none (pol3 CE3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nested_left_out: Option<Vec<String>>,
        /// How many more there were; absent for none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nested_left_out_more: Option<u32>,
        /// The task's model usage, agent and judge apart (A3 U2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<TaskUsage>,
        /// The task's review level and why; present exactly when it has a commit (O6 D1, P1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        review: Option<TaskReview>,
        /// The memories the agent said shaped its work, in the order it did; absent for none (M3 DV1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memories: Option<Vec<TaskMemory>>,
        /// How many more there were; absent for none (M3 DV1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memories_more: Option<u32>,
    },
    /// A task's changes were discarded: the discard's commit point (P2.5 X4).
    TaskDiscarded {
        /// The task.
        task_id: String,
        /// How many paths the discard put back or removed.
        files_discarded: u32,
        /// The discard's flags (P2.2 D2).
        flags: Vec<TaskFlag>,
        /// The task's model usage, agent and judge apart (A3 U2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<TaskUsage>,
    },
    /// Finished tasks' changes were written into the user's checkout as uncommitted edits (P2.8 W3).
    TaskBroughtBack {
        /// The tasks brought back, in order.
        task_ids: Vec<String>,
        /// The repo-relative paths written or removed, forward slashes.
        paths: Vec<String>,
        /// The checkout's branch the changes went onto; absent when its HEAD is detached (G6).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        /// The paths the user kept their own version of; they aren't in `paths` (#304 K1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<Vec<String>>,
        /// The paths where the user's own version was replaced and backed up (#304 V5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaced: Option<Vec<String>>,
        /// The folder holding the replaced versions; absent when none was replaced.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        backup_dir: Option<String>,
        /// Until when that folder is kept, RFC 3339.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        backup_until: Option<String>,
        /// Nothing was written to the folder, because the user kept every file that wasn't already the same (#304 K9).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nothing_written: Option<bool>,
    },
    /// Finished tasks' changes could not go into the user's checkout and stay in the clone (P2.8 H1).
    TaskBringBackHeld {
        /// The tasks held, in order.
        task_ids: Vec<String>,
        /// Why.
        reason: BringBackHeldReason,
        /// The paths the reason names; empty when it names none.
        paths: Vec<String>,
        /// For `checkoutNotReady`: what is wrong with the checkout, as plain copy.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        /// The folder holding files svapna found changed while putting the checkout back, saved before the restore (Q2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        saved_to: Option<String>,
        /// For `clash`: the files to choose a version of, in path order (#304 C2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clashes: Option<Vec<BringBackClash>>,
        /// For `clash`: how many files the change has.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total: Option<u32>,
        /// For `clash`: how many files would be written apart from the clashes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        others: Option<u32>,
        /// For `otherBranch`: where the folder is (catch-up B5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder_branch: Option<BranchAt>,
        /// For `otherBranch`: the branch the chat belongs to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat_branch: Option<BranchAt>,
        /// For `otherBranch`: the folder's repo has no such branch any more.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        chat_branch_gone: bool,
    },
    /// The copy took in what changed in the folder (catch-up K1).
    CaughtUp {
        /// The folder's branch; null on none.
        branch: Option<String>,
        /// The folder's commit; null before the first one.
        head_commit: Option<String>,
        /// When the folder was read, RFC 3339.
        at: String,
        /// New files, the first 500 in path order.
        added: Vec<String>,
        /// Files with new content, likewise.
        changed: Vec<String>,
        /// Files that are gone, likewise.
        deleted: Vec<String>,
        /// How many there are of each.
        totals: CatchUpTotals,
        /// Files that changed and never enter the copy, the first 50.
        left_out: Vec<LeftOut>,
        /// The chat's move since the last catch-up, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved: Option<ChatMove>,
    },
    /// The copy could not take in what changed in the folder (catch-up F1).
    CatchUpSkipped {
        /// Why.
        reason: CatchUpSkipReason,
        /// For `checkoutNotReady` and `unsupportedChange`: what is wrong, as plain copy.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        /// The paths the reason names.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paths: Option<Vec<String>>,
        /// When the folder was last read into the copy, RFC 3339.
        since: String,
        /// When svapna tried, RFC 3339.
        at: String,
    },
    /// The folder is on another branch than the chat's, so nothing goes either way (catch-up B3).
    FolderBranch {
        /// The folder's branch; null on none.
        branch: Option<String>,
        /// The folder's commit; null before the first one.
        head_commit: Option<String>,
        /// When the folder was read, RFC 3339.
        at: String,
        /// The branch the chat belongs to.
        chat_branch: BranchAt,
        /// The folder's repo has no such branch any more.
        chat_branch_gone: bool,
    },
    /// The user moved the chat to the folder's branch (catch-up M3).
    ChatMoved {
        /// The branch it belongs to now; null for a commit on none.
        branch: Option<String>,
        /// The folder's commit; null before the first one.
        head_commit: Option<String>,
        /// When, RFC 3339.
        at: String,
    },
    /// Finished tasks wait for the user's review before they reach the user's folder; the chat's newest unanswered card is the pending one (O6 K1, U1).
    ReviewCard {
        /// The card, answered with `review.answer`.
        card_id: String,
        /// The tasks it covers, in order.
        task_ids: Vec<String>,
        /// Where its whole change starts; absent when the clone began empty.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base_commit: Option<String>,
        /// Where its whole change ends: its newest task's commit.
        head_commit: String,
        /// The chat's mode when the card was stored.
        mode: ChatMode,
        /// The review level of the tasks together.
        level: ReviewLevel,
        /// Every reason for it, in the table's order.
        reasons: Vec<ReviewReason>,
        /// The tasks, in order.
        tasks: Vec<ReviewCardTask>,
        /// The whole change's paths by section.
        sections: Vec<ReviewSection>,
    },
    /// The user answered a review card (O6 D4).
    ReviewCardAnswered {
        /// The card.
        card_id: String,
        /// The answer.
        answer: ReviewAnswer,
    },
    /// An onboarding run drafted a project config; nothing is written from it (O7 P4, W1).
    OnboardingProposal {
        /// The onboarding task.
        task_id: String,
        /// The `propose_project_config` call that passed.
        call_id: String,
        /// The proposal, exactly as given.
        proposal: ProjectConfigProposal,
    },
}

/// Why a finished task's changes were held in the clone (P2.8 H1, B2, Q1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BringBackHeldReason {
    /// A file the change modifies or deletes no longer holds what svapna last saw (G2).
    ChangedSince,
    /// A file or folder exists where the change adds one, in some letter case (G3).
    AddedExists,
    /// A component of a touched path is a link, junction or other reparse point (G4).
    Link,
    /// The change holds a symlink, a submodule, a case-only rename or a filter attribute (G5, Q4).
    UnsupportedChange,
    /// The change touches a path tools may run; it waits for "Bring back now" (G7).
    RiskyPath,
    /// The checkout failed P2.2 N1's checks (G1).
    CheckoutNotReady,
    /// `git apply` failed or its result did not verify; every touched path was put back (W2).
    ApplyFailed,
    /// svapna stopped mid-write; every touched path was put back (W5).
    Interrupted,
    /// An earlier task of the chat is not brought back yet, so this one waits for it (B2, Q1).
    EarlierNotBroughtBack,
    /// Files in the folder differ from what the change expects; the user chooses a version of each (#304 C1).
    Clash,
    /// Something in the folder is in the way that no choice can settle: a name in another letter case, a folder for a file or the other way round, or a file `detail` says isn't an ordinary one (#304 C3).
    PathConflict,
    /// The folder is on another branch than the chat's (catch-up B5).
    OtherBranch,
}

/// How a file in the folder clashes with the change (#304 C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BringBackClashKind {
    /// The user edited it since svapna last saw it.
    Changed,
    /// svapna added it, and one was already there.
    Exists,
    /// The user deleted it.
    Deleted,
}

/// One file to choose a version of (#304 C2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BringBackClash {
    /// The repo-relative path, forward slashes.
    pub path: String,
    /// How it clashes.
    pub kind: BringBackClashKind,
    /// The blob hash of the user's version; null when they have none.
    pub mine: Option<String>,
    /// The blob hash of svapna's version; null when svapna deleted it.
    pub theirs: Option<String>,
}

/// Whose version of a clashing file goes on (#304 P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BringBackKeep {
    /// The user's.
    Mine,
    /// svapna's.
    Svapna,
}

/// The user's choice for one clashing file, with the versions they were shown (#304 P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BringBackChoice {
    /// The repo-relative path, as in the clash.
    pub path: String,
    /// Whose version.
    pub keep: BringBackKeep,
    /// The clash's `mine`.
    pub mine: Option<String>,
    /// The clash's `theirs`.
    pub theirs: Option<String>,
}

/// Params of `task.bringBack` (P2.8 H3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskBringBackParams {
    /// The chat whose finished tasks to bring back.
    pub chat_id: String,
    /// A version for each clashing file (#304 P1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<BringBackChoice>>,
}

/// Result of `task.bringBack` (P2.8 H3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskBringBackResult {
    /// The tasks the click covered, in order.
    pub task_ids: Vec<String>,
    /// Whether their changes are now in the checkout.
    pub brought_back: bool,
    /// Why they were held, when they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<BringBackHeldReason>,
    /// The review card to answer first, when nothing was written because of one (O6 P5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_card_id: Option<String>,
}

/// Params of `task.markDone`, `task.close` and `task.discard` (P2.5 X2 to X4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskActionParams {
    /// The chat whose open task to close or discard.
    pub chat_id: String,
}

/// Result of `task.markDone`, `task.close` and `task.discard` (P2.5 X5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskActionResult {
    /// The task closed or discarded.
    pub task_id: String,
    /// The task commit; absent when none was made, and always for `task.discard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}
