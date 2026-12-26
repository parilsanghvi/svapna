//! What the user asked svapna to remember, on the wire: the waiting list and a project's preferences box (V2.5 D9).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{InvalidParamsReason, UserMessageSpan};

/// Params of `pending.add` (D9 M1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingAddParams {
    /// The chat it was said in.
    pub chat_id: String,
    /// The words as sent, `/remember` included.
    pub spans: Vec<UserMessageSpan>,
}

/// The item a `/remember` is on the list as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingAdded {
    /// The item.
    pub id: String,
    /// Its text as first said.
    pub text: String,
}

/// Result of `pending.add`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingAddResult {
    /// The item.
    pub item: PendingAdded,
    /// Whether it wasn't on the list before.
    pub added: bool,
    /// Present, and true, while dreams aren't switched on (D9 M6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dreams_off: Option<bool>,
}

/// Params of `pending.list` (D9 M3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingListParams {
    /// The project.
    pub project_id: String,
}

/// How far a dream is with an item (D9 M3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PendingState {
    /// No dream has looked at it yet.
    Waiting,
}

/// Why the agent isn't shown an item (D9 M3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PendingHiddenWhy {
    /// Newer items take the room there is.
    NoRoom,
    /// No dream has looked at it for too long.
    NotLookedAt,
    /// It makes the agent merge, push or publish, and the user hasn't said yes.
    NeedsYou,
}

/// One item of `pending.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingItem {
    /// The item.
    pub id: String,
    /// Its text.
    pub text: String,
    /// When it was last said, RFC 3339 in UTC to the second.
    pub at: String,
    /// How far a dream is with it.
    pub state: PendingState,
    /// Whether the agent sees it in the next task.
    pub shown: bool,
    /// Why it doesn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_why: Option<PendingHiddenWhy>,
}

/// Result of `pending.list`: the project's items, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingListResult {
    /// The items.
    pub items: Vec<PendingItem>,
}

/// Params of `pending.drop` (D9 M4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingDropParams {
    /// The item; one that has left already is fine.
    pub item_id: String,
}

/// Result of `pending.drop`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PendingDropResult {}

/// Params of the `pending.changed` notification: this project's list isn't what it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PendingChangedParams {
    /// The project.
    pub project_id: String,
}

/// Params of `project.setPreferences` (D9 M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectSetPreferencesParams {
    /// The project.
    pub project_id: String,
    /// The box's whole text; empty to clear it.
    pub spans: Vec<UserMessageSpan>,
}

/// A line of the box that made no item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PreferencesSkipped {
    /// Its place in the box, from 1.
    pub line: u32,
    /// Why, as a refusal would say it.
    pub why: InvalidParamsReason,
}

/// Result of `project.setPreferences`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectSetPreferencesResult {
    /// The new items, in the box's order.
    pub added: Vec<String>,
    /// The items that left with their lines.
    pub dropped: Vec<String>,
    /// The lines that are kept in the box but made no item.
    pub skipped: Vec<PreferencesSkipped>,
    /// Present, and true, while dreams aren't switched on (D9 M6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dreams_off: Option<bool>,
}

/// Params of `project.preferences` (D9 M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectPreferencesParams {
    /// The project.
    pub project_id: String,
}

/// Result of `project.preferences`: the box as it was last saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectPreferencesResult {
    /// Its text; empty for a box that was never saved.
    pub spans: Vec<UserMessageSpan>,
}
