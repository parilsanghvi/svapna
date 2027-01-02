//! The gate's records on the wire (O3 P1 to P4, D3, D5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One of the gate's layers (O3 P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateLayerKind {
    /// Layer 3: the project's tests.
    Tests,
    /// Layer 4: the project's constraints.
    Constraints,
    /// Layer 5: the completion judge.
    Completion,
}

/// How a gate run ended (O3 D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateResult {
    /// No layer failed.
    Passed,
    /// A layer failed.
    Failed,
    /// The user stopped it.
    Stopped,
    /// A restart cut it off, or svapna couldn't take the tree.
    CutOff,
    /// Mark done cancelled it.
    Cancelled,
}

/// How a layer of a gate run ended (O3 P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateLayerState {
    /// Every check passed.
    Passed,
    /// A check failed.
    Failed,
    /// It didn't run; `reason` says why.
    NotRun,
    /// The run was stopped or cancelled during it.
    Stopped,
    /// `completion` only: a later "not done", or "unsure", which holds nothing back (O5 H3).
    Disputed,
    /// `completion` only: the judge gave no answer (O5 H4).
    CouldNotRun,
}

/// What the completion judge answered (O5 P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CompletionResult {
    /// The change does what the user asked.
    Done,
    /// It doesn't.
    NotDone,
    /// The judge couldn't tell.
    Unsure,
    /// There is no answer.
    CouldNotRun,
}

/// Whose words the reasons are (O5 V4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CompletionSource {
    /// The completion judge's, never the user's.
    CompletionJudge,
}

/// Why the completion judge gave no answer (O5 V6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CompletionCause {
    /// A rate limit the retry didn't clear.
    RateLimited,
    /// The provider's daily quota.
    QuotaExhausted,
    /// The user's own daily limit is reached (b6 R7).
    DailyLimit,
    /// The user's own daily limit can't be kept (b6 R7).
    LimitUnreadable,
    /// No response in time.
    Timeout,
    /// A temporary failure.
    Transient,
    /// The key is missing or rejected.
    AuthFailed,
    /// The model doesn't exist.
    ModelNotFound,
    /// The provider refused the request.
    InvalidRequest,
    /// The request is over the input limit.
    RequestTooLarge,
    /// A safety block.
    Blocked,
    /// No answer in the asked form.
    MalformedVerdict,
    /// This svapna hasn't tried the check with the model's provider (Claude C3 J5).
    NotReady,
}

/// The completion judge's verdict (O5 P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompletionVerdict {
    /// The answer.
    pub result: CompletionResult,
    /// Why it isn't done, for `notDone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasons: Option<String>,
    /// Whose words `reasons` are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CompletionSource>,
    /// The model asked, or the configured one when no call was made.
    pub model: String,
    /// The provider's version of it, when it gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    /// Why there is no answer, for `couldNotRun`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<CompletionCause>,
}

/// Why a layer is `notRun` (O3 U4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateNotRunReason {
    /// The user denied one of its checks.
    Denied,
}

/// How one check ended (O3 P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateCheckResult {
    /// Exit code 0.
    Passed,
    /// Any other exit code.
    Failed,
    /// It ran past its time limit.
    TimedOut,
    /// It never started.
    CouldNotStart,
    /// It was stopped.
    Stopped,
}

/// One attempted check (O3 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateCheck {
    /// Its name in the project's config.
    pub name: String,
    /// How it ended.
    pub result: GateCheckResult,
    /// Its exit code, when it exited by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// How long it ran, in milliseconds.
    #[ts(type = "number")]
    pub duration_ms: u64,
}

/// The project check a permission prompt is for (O3 P5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PromptGateCheck {
    /// Its layer.
    pub layer: GateLayerKind,
    /// Its name.
    pub name: String,
}

/// One layer that started (O3 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateLayer {
    /// The layer.
    pub layer: GateLayerKind,
    /// How it ended.
    pub state: GateLayerState,
    /// Why it is `notRun`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<GateNotRunReason>,
    /// The checks attempted, in order; none for `completion`.
    pub checks: Vec<GateCheck>,
    /// The judge's verdict, when `completion` finished (O5 P1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<CompletionVerdict>,
}

/// What failed a gate run (O3 D3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateFailed {
    /// The failing layer.
    pub layer: GateLayerKind,
    /// The failing check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// The test-change guard's flag (O4 L4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateFlag {
    /// The task may have weakened its tests or checks.
    Weakening,
    /// The task only added tests.
    Adding,
    /// The task left its tests and checks alone.
    None,
}

/// How a path changed (O3 T3, O4 I1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GatePathStatus {
    /// New.
    Added,
    /// Content or mode changed.
    Modified,
    /// Gone.
    Deleted,
    /// Became another kind of entry.
    TypeChanged,
}

/// A path the checks or the install changed (O3 T3, O2 P3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateChange {
    /// The path, repo-relative with forward slashes.
    pub path: String,
    /// How it changed.
    pub status: GatePathStatus,
}

/// What a path on the gate surface is (O4 C1, C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateSurfaceClass {
    /// A test file.
    TestFile,
    /// Check config, or a file a check runs.
    CheckConfig,
}

/// A kind of edit to the project's config while the task was open (O4 E1 to E3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateConfigEdit {
    /// The app wrote it.
    InApp,
    /// The user allowed an agent action that writes it.
    AgentWrite,
    /// It changed outside svapna.
    Outside,
}

/// One reason the flag is `weakening` (O4 G1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum GateCause {
    /// A changed path.
    Path {
        /// The path, repo-relative with forward slashes.
        path: String,
        /// How it changed.
        status: GatePathStatus,
        /// What it is.
        class: GateSurfaceClass,
    },
    /// An edit to the project's config.
    Edit {
        /// The kind of edit.
        edit: GateConfigEdit,
    },
}

/// The guard's answer on the wire (O3 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateSurface {
    /// The flag.
    pub flag: GateFlag,
    /// Why it is `weakening`.
    pub causes: Vec<GateCause>,
}

/// A task's checks on its `taskFinished` (O3 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskGate {
    /// The failed runs, and the passed run that closed the task.
    pub runs: u32,
    /// The failed runs.
    pub failed_runs: u32,
    /// The last of those runs' result: `passed` or `failed`.
    pub last: GateResult,
    /// That run's layers.
    pub layers: Vec<GateLayer>,
    /// The paths the checks themselves changed, empty unless `last` is `passed`.
    pub changed_by_checks: Vec<GateChange>,
    /// The test-change guard's answer; `null` when it wasn't asked.
    pub surface: Option<GateSurface>,
}

/// The end of a failing check's output, cleaned and redacted (UI-2 GC4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateOutput {
    /// At most its last 20 lines, and of those at most the last 2,000 characters.
    pub text: String,
    /// True when either limit dropped anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<bool>,
}

/// What the gate card shows of the plan under `showPlan` (O3 E5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GatePlan {
    /// The plan is the model message above the card.
    Shown,
    /// The plan call failed, was cut off or gave no text.
    Unavailable,
}

/// The user's answer to a gate card (O3 E6 to E8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GateCardAnswer {
    /// Let it try again: the allowance grows by one, and a run starts.
    TryAgain,
    /// Mark done anyway.
    MarkDone,
    /// Keep working: the user writes the next message.
    KeepWorking,
}

/// Params of `gate.answer` (O3 P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateAnswerParams {
    /// The chat.
    pub chat_id: String,
    /// The chat's pending card.
    pub card_id: String,
    /// The answer.
    pub answer: GateCardAnswer,
}

/// Result of `gate.answer` (O3 P4): empty but for `markDone`, which answers as `task.markDone`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GateAnswerResult {
    /// The task closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// The task commit; absent when none was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}
