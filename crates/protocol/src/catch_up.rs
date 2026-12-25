//! The private copy taking in what changed in the user's folder, and the branch a chat belongs to (catch-up).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chat::TaskBringBackResult;
use crate::project::InvalidParamsReason;
use crate::workspace::CopySkipReason;

/// Where a folder or a chat is: on a branch, or at a commit on none (B1, B2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BranchAt {
    /// The branch without `refs/heads/`; null on no branch.
    pub branch: Option<String>,
    /// The commit; null before the first one.
    pub head_commit: Option<String>,
}

/// Why nothing was taken in (F3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CatchUpSkipReason {
    /// Finished work of the chat isn't in the folder yet (W4).
    Waiting,
    /// The folder failed P2.2 N1's checks; `detail` says which.
    CheckoutNotReady,
    /// The folder now uses something svapna can't copy; `detail` says what (L2).
    UnsupportedChange,
    /// The folder's line-ending settings aren't the copy's (L3).
    LineEndings,
    /// More changed than L11 allows.
    TooMuch,
    /// The folder kept changing while svapna read it (L10).
    Changing,
    /// A file stayed locked for 2 seconds (L10).
    Locked,
    /// Ignored files in the copy are where a file must go, or the chat's start folder is (T6).
    InTheWay,
    /// The time limit passed (W2).
    TooSlow,
    /// Something failed; the copy is as it was (R2).
    Failed,
    /// A crash cut it off and its commit is gone (R3).
    Interrupted,
}

/// A changed file of the folder that never enters the copy (L6, L8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LeftOut {
    /// The repo-relative path, forward slashes.
    pub path: String,
    /// Why.
    pub reason: CopySkipReason,
}

/// How many paths a catch-up holds, where its lists are cut (K1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatchUpTotals {
    /// New files.
    pub added: u32,
    /// Files with new content.
    pub changed: u32,
    /// Files that are gone.
    pub deleted: u32,
    /// Files left out.
    pub left_out: u32,
}

/// The chat's move since the last catch-up (K1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatMove {
    /// Where the chat was.
    pub from: BranchAt,
    /// Where it is.
    pub to: BranchAt,
}

/// Params of `chat.moveBranch`: the place the button named (M1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatMoveBranchParams {
    /// The chat.
    pub chat_id: String,
    /// The branch; null for a folder on no branch.
    #[serde(default)]
    pub branch: Option<String>,
    /// The commit, which counts only when `branch` is null.
    #[serde(default)]
    pub head_commit: Option<String>,
}

/// Result of `chat.moveBranch` (M2, M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatMoveBranchResult {
    /// Whether the chat moved; false when the folder is back on its branch.
    pub moved: bool,
    /// What became of finished work that waited; absent when nothing was brought in or held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bring_back: Option<TaskBringBackResult>,
}

/// The `data` of a -32602 `branchChanged` answer (M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BranchChangedData {
    /// Always `branchChanged`.
    pub reason: InvalidParamsReason,
    /// Where the folder is now.
    pub folder_branch: BranchAt,
}
