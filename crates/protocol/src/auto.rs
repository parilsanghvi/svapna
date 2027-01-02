//! Auto mode on the wire (A3 M, D, P, S, U, PR1, PR2).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::permission::PermissionReason;
use crate::provider::ProviderId;

/// The risk notice's version; raised by one whenever its text changes materially (A3 M2, A4 N4).
pub const AUTO_NOTICE_VERSION: u32 = 2;

/// Whether a release build offers Auto (A3 M6); true since Paril released Auto on 11 Dec, ahead of A5.
pub const AUTO_RELEASED: bool = true;

/// Whether this build offers Auto (A3 M6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AutoAvailability {
    /// Not offered.
    Off,
    /// A debug-profile build.
    Dev,
    /// A release build with `AUTO_RELEASED`.
    On,
}

/// A lasting cause that makes Auto act exactly like Ask (A3 D1), in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AutoDegraded {
    /// The daemon runs elevated (D2).
    Elevated,
    /// The only shell is PowerShell (P2.3 B2).
    PowershellOnly,
    /// The chat has no clone of its own (P2.2 S1).
    NoClone,
    /// The project's acknowledged notice is older than the current one.
    NoticeChanged,
}

/// A class of harm on the wire: A2 T2's id and name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutoClass {
    /// The class id, or `unknown` for an id the table doesn't hold.
    pub id: String,
    /// The class name.
    pub label: String,
}

/// The judge stage that answered (A2 J1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AutoStage {
    /// The light stage.
    Light,
    /// The strong stage.
    Strong,
}

/// Why the judge couldn't answer (A2 X2), split as A3 F4 says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JudgeCause {
    /// A rate limit one retry didn't clear.
    RateLimited,
    /// The provider's per-day limit.
    QuotaExhausted,
    /// The user's own daily limit is reached (b6 R6).
    DailyLimit,
    /// The user's own daily limit can't be kept (b6 R6).
    LimitUnreadable,
    /// No answer in time.
    Timeout,
    /// An outage.
    Transient,
    /// The key is missing or rejected.
    AuthFailed,
    /// The judge model doesn't exist.
    ModelNotFound,
    /// Two malformed answers.
    MalformedVerdict,
    /// A safety block.
    Blocked,
    /// The provider rejected the request.
    InvalidRequest,
    /// The request was over a token limit.
    RequestTooLarge,
    /// The action can't fit its caps (A2 I4).
    InputTooLarge,
    /// This svapna doesn't let the check's model check commands yet (Claude C3 J5).
    NotReady,
    /// The check's model hasn't been measured (Claude C3 J6).
    NotMeasured,
    /// The check would have to read a message that Claude declined (Claude C3 D7).
    MessageDeclined,
}

impl JudgeCause {
    /// An outage cause: the action is judged as plain Ask (F4); the others ask with allow once and deny.
    #[must_use]
    pub const fn is_outage(self) -> bool {
        matches!(
            self,
            Self::RateLimited
                | Self::QuotaExhausted
                | Self::DailyLimit
                | Self::LimitUnreadable
                | Self::Timeout
                | Self::Transient
                | Self::AuthFailed
                | Self::ModelNotFound
        )
    }
}

/// One counted block of a task, as a third-block prompt lists it (A3 C5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockEntry {
    /// The blocked call.
    pub call_id: String,
    /// Its class.
    pub class: AutoClass,
    /// Its command or path.
    pub summary: String,
}

/// Why a prompt stopped (A3 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum PromptStop {
    /// A code step stopped it; `reasons` name which (A1's kinds).
    Structural {
        /// The reasons that ask.
        reasons: Vec<PermissionReason>,
    },
    /// The judge asked, or a code cap turned its allow into a prompt (C1).
    Judge {
        /// The class.
        class: AutoClass,
        /// The stage.
        stage: AutoStage,
        /// Whether the class always asks.
        ask_always: bool,
    },
    /// The third judge block of the task (C5).
    ThirdBlock {
        /// The class.
        class: AutoClass,
        /// The stage.
        stage: AutoStage,
        /// Every counted block of the task, this one last.
        blocks: Vec<BlockEntry>,
    },
    /// An MCP call with no exact rule or pre-approval (F1 step 4).
    McpNoEvidence {},
    /// The user denied this exact action earlier in the task (C4).
    DeniedInTask {},
    /// The judge blocked this exact action earlier in the task (C3).
    BlockedInTask {},
    /// The judge failed on the action itself (F4).
    JudgeFailed {
        /// Why.
        cause: JudgeCause,
    },
    /// The judge couldn't run, so the action was judged as Ask (F4).
    JudgeUnavailable {
        /// Why.
        cause: JudgeCause,
        /// Whose daily limit, for its two causes (b6 R6).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<ProviderId>,
    },
    /// Auto acts like Ask for a lasting cause (D4).
    Degraded {
        /// Every cause that holds, in D1's order.
        causes: Vec<AutoDegraded>,
    },
}

/// Why a script shown on a prompt isn't held (A3 S2, S6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Unheld {
    /// It doesn't exist.
    Missing,
    /// It is a folder.
    Folder,
    /// It is a link.
    Link,
    /// It has more than one hard link.
    MultiLink,
    /// It is over 64 MiB.
    TooLarge,
}

/// What a script's diff is against (A3 S6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiffAgainst {
    /// The newest pin of that path in this chat.
    Pin,
    /// The blob at that path in the baseline commit.
    Baseline,
}

/// One entry of a script's diff (A3 S6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum DiffEntry {
    /// A line in both.
    Same {
        /// The line, without its ending.
        text: String,
    },
    /// A line only in the new text.
    Add {
        /// The line, without its ending.
        text: String,
    },
    /// A line only in the old text.
    Del {
        /// The line, without its ending.
        text: String,
    },
    /// Unchanged lines left out.
    Skip {
        /// How many.
        count: u32,
    },
}

/// A script a prompt shows (A3 S6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScriptView {
    /// The script's normalised path.
    pub path: String,
    /// Why it can't be held; such a view carries only `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unheld: Option<Unheld>,
    /// Its size in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub size: Option<u64>,
    /// Its filtered blob id, the value a pin stores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// Whether it shows as binary: path, size and hash only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<bool>,
    /// The whole file's line count, for a text script.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub lines: Option<u64>,
    /// The whole text, when there is nothing to diff against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// The change against a pin or the baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<Vec<DiffEntry>>,
    /// What `diff` is against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_against: Option<DiffAgainst>,
    /// Whether `content` or `diff` was cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

/// A pinned script (A3 S5): workspace-relative path with forward slashes, and its filtered blob.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScriptPin {
    /// The workspace-relative path.
    pub path: String,
    /// The blob id.
    pub blob: String,
}

/// What became of a judged call (A3 C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AutoOutcome {
    /// The judge allowed it and it ran.
    Allowed,
    /// The judge blocked it.
    Blocked,
}

/// One role's usage of a task (A3 U2); tokens are null when unknown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoleUsage {
    /// Logical calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input tokens.
    #[ts(type = "number | null")]
    pub input_tokens: Option<u64>,
    /// Cached input tokens.
    #[ts(type = "number | null")]
    pub cached_input_tokens: Option<u64>,
    /// Output tokens.
    #[ts(type = "number | null")]
    pub output_tokens: Option<u64>,
    /// Calls that lack at least one of the three counts; absent when there are none (UI-2 US2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub unknown_calls: Option<u64>,
}

/// The judge's usage of a task (A3 U2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JudgeUsage {
    /// Logical calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input tokens.
    #[ts(type = "number | null")]
    pub input_tokens: Option<u64>,
    /// Cached input tokens.
    #[ts(type = "number | null")]
    pub cached_input_tokens: Option<u64>,
    /// Output tokens.
    #[ts(type = "number | null")]
    pub output_tokens: Option<u64>,
    /// Calls that lack at least one of the three counts; absent when there are none (UI-2 US2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub unknown_calls: Option<u64>,
    /// Judgements whose strong stage ran because the light stage wasn't sure.
    #[ts(type = "number")]
    pub escalations: u64,
}

/// The completion judge's usage of a task (O5 U3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompletionJudgeUsage {
    /// Logical calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input tokens.
    #[ts(type = "number | null")]
    pub input_tokens: Option<u64>,
    /// Cached input tokens.
    #[ts(type = "number | null")]
    pub cached_input_tokens: Option<u64>,
    /// Output tokens.
    #[ts(type = "number | null")]
    pub output_tokens: Option<u64>,
    /// Calls that lack at least one of the three counts; absent when there are none (UI-2 US2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub unknown_calls: Option<u64>,
}

impl Default for CompletionJudgeUsage {
    /// No calls, so no tokens: what a record from before the completion judge reads as (O5 D5).
    fn default() -> Self {
        Self {
            calls: 0,
            input_tokens: Some(0),
            cached_input_tokens: Some(0),
            output_tokens: Some(0),
            unknown_calls: None,
        }
    }
}

/// A task's usage, the agent and each judge apart (A3 U2, O5 U3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskUsage {
    /// The agent's own calls.
    pub agent: RoleUsage,
    /// The judge's calls.
    pub judge: JudgeUsage,
    /// The completion judge's calls.
    #[serde(default)]
    pub completion_judge: CompletionJudgeUsage,
}

/// Params of `autoNotice.acknowledge` (A3 M5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutoNoticeAcknowledgeParams {
    /// The project.
    pub project_id: String,
    /// The notice version the user read.
    pub version: u32,
}

/// Result of `autoNotice.acknowledge`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AutoNoticeAcknowledgeResult {}

/// Params of the `autoNotice.status` notification (A3 M5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutoNoticeStatusParams {
    /// The project.
    pub project_id: String,
    /// The version it acknowledged.
    pub acknowledged_version: u32,
}

/// Params of the `chat.autoDegraded` notification (A3 D3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatAutoDegradedParams {
    /// The chat.
    pub chat_id: String,
    /// Every cause that holds, in D1's order.
    pub causes: Vec<AutoDegraded>,
}

/// Params of `permission.scriptText` (A3 S8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionScriptTextParams {
    /// The chat.
    pub chat_id: String,
    /// The prompt that showed the script.
    pub ask_id: String,
    /// The script's path as the prompt showed it.
    pub path: String,
}

/// Result of `permission.scriptText` (A3 S8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionScriptTextResult {
    /// The whole kept copy.
    pub content: String,
}

#[cfg(test)]
mod tests {
    use super::{AUTO_NOTICE_VERSION, AUTO_RELEASED};

    #[test]
    fn export_bindings_auto_constants() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let text = format!(
            "// Written by svapna-protocol's export_bindings_auto_constants test (A3 M2, M6). Do not edit.\n\nexport const AUTO_NOTICE_VERSION = {AUTO_NOTICE_VERSION};\n\nexport const AUTO_RELEASED = {AUTO_RELEASED};\n"
        );
        std::fs::write(std::path::Path::new(&dir).join("AutoConstants.ts"), text)
            .expect("write AutoConstants.ts");
    }
}
