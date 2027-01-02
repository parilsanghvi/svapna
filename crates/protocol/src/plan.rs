//! Plan mode's method (b7 PL5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ChatMode;

/// Params of `plan.accept` (b7 PL5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanAcceptParams {
    /// The chat.
    pub chat_id: String,
    /// The chat's waiting plan.
    pub plan_id: String,
    /// The mode the chat goes on in; `plan` is refused.
    pub mode: ChatMode,
}

/// Result of `plan.accept`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanAcceptResult {}
