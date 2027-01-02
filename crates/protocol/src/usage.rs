//! What svapna used, and the daily limits the user sets (b6 PR).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ProviderId;

/// What a limit counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LimitUnit {
    /// Model calls.
    Calls,
    /// Input plus output tokens.
    Tokens,
}

/// The limit a run stopped at (b6 R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LimitStop {
    /// Whose.
    pub provider: ProviderId,
    /// What ran out; absent when the limit couldn't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unit: Option<LimitUnit>,
    /// The limit; absent when it couldn't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub amount: Option<u64>,
}

/// Whether a provider may be called now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UsageRoom {
    /// It may.
    Open,
    /// A limit is reached.
    Reached,
    /// The limit, or what was used, can't be read.
    Unreadable,
}

/// A provider's daily limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageLimits {
    /// Calls a day; absent without a limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub calls: Option<u64>,
    /// Tokens a day; absent without a limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub tokens: Option<u64>,
    /// The limits in config.toml that can't be read.
    pub damaged: Vec<LimitUnit>,
}

/// The day's use as the limits count it: calls under way included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsedToday {
    /// Model calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input plus output tokens.
    #[ts(type = "number")]
    pub tokens: u64,
}

/// Params of `usage.get` (b6 PR1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UsageGetParams {}

/// Result of `usage.get` (b6 PR1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageGetResult {
    /// Today on this PC, `YYYY-MM-DD`.
    pub day: String,
    /// The first day with a call; absent when there was none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub since: Option<String>,
    /// Whether the limits could be read.
    pub config: UsageConfig,
    /// Every provider whose calls are counted.
    pub providers: Vec<UsageProvider>,
}

/// Whether config.toml's limits could be read at the start (b6 L10, L11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UsageConfig {
    /// They could.
    Ok,
    /// The file can't be read.
    Unreadable,
    /// `daily_limits` in it isn't a table.
    LimitsNotATable,
}

/// One provider's use and limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageProvider {
    /// Whose.
    pub provider: ProviderId,
    /// Whether a key is stored.
    pub has_key: bool,
    /// Whether it may be called now.
    pub room: UsageRoom,
    /// Its limits; absent for one that can have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limits: Option<UsageLimits>,
    /// The day's use as the limits count it; absent when the meter can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used: Option<UsedToday>,
    /// How many of today's calls ended without a record; absent when the meter can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub not_recorded: Option<u64>,
    /// What the meter holds; absent when it can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub periods: Option<UsagePeriods>,
}

/// The meter's sums for each period the page offers (b6 G2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsagePeriods {
    /// Today.
    pub today: Vec<UsageRole>,
    /// The day before.
    pub yesterday: Vec<UsageRole>,
    /// Monday to today.
    pub week: Vec<UsageRole>,
    /// Everything.
    pub all_time: Vec<UsageRole>,
}

/// What one role's calls used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageRole {
    /// The role as the meter names it.
    pub role: String,
    /// Model calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input tokens.
    #[ts(type = "number")]
    pub input_tokens: u64,
    /// The part of the input tokens served from the provider's cache.
    #[ts(type = "number")]
    pub cached_input_tokens: u64,
    /// The part of them written to it; absent when no call said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub cache_write_tokens: Option<u64>,
    /// Output tokens.
    #[ts(type = "number")]
    pub output_tokens: u64,
    /// The calls of it without counts.
    #[ts(type = "number")]
    pub unknown_calls: u64,
}

/// Params of `usage.setLimits`: what isn't named stays (b6 PR2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UsageSetLimitsParams {
    /// What to set or clear, in one write.
    pub changes: Vec<UsageLimitChange>,
}

/// One limit to set or clear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UsageLimitChange {
    /// Whose.
    pub provider: ProviderId,
    /// Which.
    pub unit: LimitUnit,
    /// The new limit, or null for none.
    #[ts(type = "number | null")]
    pub value: Option<u64>,
}

/// Result of `usage.setLimits`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageSetLimitsResult {}
