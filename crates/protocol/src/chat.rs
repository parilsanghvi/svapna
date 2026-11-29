//! Chats on the wire (P1.4 M1 to M8, T2, G1 to G3): `chat.create`,
//! `chat.send`, `chat.list`, `chat.get`, and the chat events sent as
//! `chat.event` notifications.
//!
//! One stored `messages.jsonl` record is one event (M5). A record also holds
//! fields that are never sent to clients (M6, G1, H13): `partEnd.provider`,
//! `partEnd.text`, `toolCall.provider`, `toolResult.modelCopy` and
//! `userMessage.author`.
//! They are not part of these types, so they never reach a client, and
//! `chat.get` strips them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::UserMessageSpan;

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

/// Params of `chat.send` (M2). The daemon validates `message` itself (P1.2
/// R7, S23), so an invalid message gets `data.reason: "invalidMessage"`
/// rather than a plain -32602.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSendParams {
    /// The chat to send to.
    pub chat_id: String,
    /// The user's message, as spans. A client cannot set `author` (S23).
    pub message: Vec<UserMessageSpan>,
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
    /// Its state.
    pub state: ChatState,
    /// When it was created, RFC 3339 in UTC.
    pub created_at: String,
    /// The highest stored `seq`.
    #[ts(type = "number")]
    pub last_seq: u64,
}

/// Result of `chat.list` (M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatListResult {
    /// Every chat, in id order.
    pub chats: Vec<ChatInfo>,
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
}

/// Result of `chat.get` (M3): the chat's meta plus every stored event, in
/// order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatGetResult {
    /// The chat's meta.
    #[serde(flatten)]
    pub chat: ChatInfo,
    /// Every stored event, in `seq` order.
    pub events: Vec<StoredChatEvent>,
}

/// Who a started message is from (M5). Only the model's messages start
/// this way; user messages are `userMessage` events.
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
    /// The model ended its turn with no tool call.
    Waiting,
    /// The run stopped; `reason` says why.
    Stopped,
}

/// Why a run stopped (L7, V3, C5, K2): the `reason` of `taskState stopped`
/// and the `kind` of the `error` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StopReason {
    /// Gemini's daily quota for the key is used up.
    QuotaExhausted,
    /// Gemini is rate-limiting the key.
    RateLimited,
    /// The request is over the account's per-minute token limit.
    RequestTooLarge,
    /// The key is missing or was rejected.
    AuthFailed,
    /// The configured model does not exist.
    ModelNotFound,
    /// Gemini blocked the response.
    Blocked,
    /// Gemini rejected the request.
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
    /// The highest stored seq when the subscription began; events up to it
    /// are replayed, later ones are live.
    #[ts(type = "number")]
    pub last_seq: u64,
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
    /// The connection's outbound queue overflowed; subscribe again with the
    /// last seq received.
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
}

/// Result of `chat.toolResult` (P1.6 I5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatToolResultResult {
    /// The result exactly as given to the model.
    pub model_copy: Value,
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
    /// A text part is complete. Its record also stores the part's full
    /// text (F6, H13), which is never sent: clients have the deltas.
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
    },
    /// A model message ended; `finishReason` is Gemini's raw reason, or
    /// `error` (G3).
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
    },
    /// The user asked to stop the task's answer (`chat.cancel` or Quit);
    /// stored before the request is answered, so a restart treats the run
    /// as stopped by the user (P1.5 W1).
    CancelRequested {
        /// The task.
        task_id: String,
    },
    /// A resume after a restart starts: the run-start record of a resume
    /// (P1.5 R3, W21).
    Resumed {
        /// The task resumed.
        task_id: String,
        /// Why it resumed; absent for a restart (P1.6 I8).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<ResumeCause>,
    },
    /// A note from svapna to the model, not from the user (P1.5 W4: the
    /// resume note).
    HarnessNote {
        /// The task.
        task_id: String,
        /// The note as the model gets it.
        text: String,
    },
}
