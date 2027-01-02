//! What one task changed, for the changes page (b4 DM1, DM2); both methods only read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::GatePathStatus;

/// Why a changed file's text comes only with `reveal` (b4 CV9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HiddenWhy {
    /// It has a secret file's name.
    SecretName,
    /// A deny rule of the user forbids to read it.
    DenyRule,
    /// The rules file can't be read, so no deny rule is known.
    RulesUnreadable,
    /// The same change removes a hidden file, whose text it may hold.
    BesideHidden,
}

/// Params of `task.changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskChangesParams {
    /// The chat.
    pub chat_id: String,
    /// A finished task of it, or the one a gate card holds.
    pub task_id: String,
    /// How many files to leave out at the start.
    pub from: u32,
}

/// One file a task changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskChange {
    /// The path, repo-relative with forward slashes.
    pub path: String,
    /// How it changed.
    pub status: GatePathStatus,
    /// Its added lines; absent for a hidden, binary or too large file and for what is no file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    /// Its removed lines, absent when `added` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    /// Why its text is hidden; absent when it isn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<HiddenWhy>,
}

/// Result of `task.changes`: at most 100 files, in path order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskChangesResult {
    /// The files from `from` on.
    pub files: Vec<TaskChange>,
    /// How many files the task changed.
    pub total: u32,
}

/// Params of `task.diff`, which answers as `review.diff` does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskDiffParams {
    /// The chat.
    pub chat_id: String,
    /// The task.
    pub task_id: String,
    /// One of the paths the task changed, exactly.
    pub path: String,
    /// Whether the text of a hidden file is wanted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal: Option<bool>,
}
