//! Dreams on the wire (V2.5 D6 N).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::provider::ProviderId;

/// Params of `dream.now` (D6 N1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamNowParams {}

/// Result of `dream.now` (D6 N3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNowResult {
    /// Whether a dream starts, at once or as soon as no task runs.
    pub started: bool,
    /// Why not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<DreamNowRefusal>,
    /// With the three about a limit: whose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider: Option<ProviderId>,
    /// With `limitTooSmall`: what a dream needs, once a request was measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub size: Option<DreamSize>,
}

/// The tokens a dream needs, and what its share of the user's daily limit is (b6 D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamSize {
    /// The room one request needs.
    #[ts(type = "number")]
    pub needed: u64,
    /// A fifth of the limit.
    #[ts(type = "number")]
    pub share: u64,
}

/// Why `dream.now` starts nothing (D6 N3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamNowRefusal {
    /// The user hasn't said yet whether svapna may dream.
    NotAnswered,
    /// Dreams are off.
    Off,
    /// One works already; from now on it doesn't stop for the user's input.
    AlreadyRunning,
    /// The user's yes doesn't name the model's provider.
    ProviderNotAgreed,
    /// This svapna's dreams haven't been tried with the model's provider (Claude C3 J5).
    NotReady,
    /// A deleted chat's cleaning waits.
    PurgeWaiting,
    /// Memory waits for the user.
    MemoryHeld,
    /// Memory can't be used.
    MemoryUnavailable,
    /// The user's own daily limit leaves no room for a dream today (b6 D5c).
    DailyLimit,
    /// The user's own daily limit can't be kept (b6 D5c).
    LimitUnreadable,
    /// The user's own daily limit is too small for a dream (b6 D8).
    LimitTooSmall,
    /// Tonight's tokens are used up.
    CapUsed,
    /// What dreams remember can't be used.
    DreamStateUnavailable,
}

/// Params of the request `dream.status` (D6 N5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamStatusParams {}

/// What a dream does now: result of `dream.status`, and params of the notification of the same name (D6 N5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamStatus {
    /// Which state.
    pub state: DreamActivity,
    /// What it waits for, when waiting or paused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<DreamWhy>,
    /// With `dailyLimit`: whose (b6 PR4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider: Option<ProviderId>,
    /// The step, while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub step: Option<DreamStep>,
    /// With `retry`: when it tries again, RFC 3339 in UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next: Option<String>,
    /// The tokens used tonight.
    #[ts(type = "number")]
    pub tokens: u64,
    /// The most a night may use.
    #[ts(type = "number")]
    pub cap: u64,
}

/// The states of `dream.status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamActivity {
    /// None is due.
    Idle,
    /// One is due, but something is missing.
    Waiting,
    /// One works.
    Running,
    /// One began and waits to go on.
    Paused,
}

/// What a dream waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamWhy {
    /// The user to be away.
    Input,
    /// A task to end.
    Task,
    /// Mains power.
    Battery,
    /// Memory to be usable.
    Memory,
    /// The next try after a failed one.
    Retry,
    /// Dreams to be switched on again.
    Off,
    /// A yes that names the model's provider.
    Provider,
    /// The cleaning after a chat delete.
    Purge,
    /// A svapna whose dreams have been tried with the model's provider (Claude C3 J5).
    NotReady,
    /// The day's count of the user's own daily limit to start over (b6 D5).
    DailyLimit,
}

/// Params of `window.open`: a window of svapna is there until its connection ends (D6 S8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WindowOpenParams {}

/// Result of `window.open`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WindowOpenResult {}

/// The steps of a dream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamStep {
    /// Checks late facts with git.
    LateFacts,
    /// Reads what is new in the chats.
    Read,
    /// Finalizes labels and scores.
    Labels,
    /// Groups what says the same.
    Group,
    /// Debates what may become a memory.
    Debate,
    /// Looks at promotions whose date has come.
    Promotions,
    /// Builds, commits and leaves the note.
    Build,
}
