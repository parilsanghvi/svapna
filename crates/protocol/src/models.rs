//! Which model a chat and each job of svapna uses (Claude C4 S1, J1, J5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ProviderId;

/// Params of `chat.setModel` (Claude C4 S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ChatSetModelParams {
    /// The chat.
    pub chat_id: String,
    /// The model of its next request: one the menu offers, or the one the chat was created on.
    pub model: String,
}

/// Result of `chat.setModel` (Claude C4 S1, S8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSetModelResult {
    /// True when config.toml couldn't be written, so new chats keep the model they had; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_chats_keep_theirs: Option<bool>,
}

/// Params of `chat.setThinkingLevel` (TH5, b5 TL2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ChatSetThinkingLevelParams {
    /// The chat.
    pub chat_id: String,
    /// A level the chat's model has now; its default takes the pick back.
    pub level: String,
}

/// Result of `chat.setThinkingLevel`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatSetThinkingLevelResult {}

/// How hard one model can think (b5 TL7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelThinking {
    /// The model.
    pub model: String,
    /// Its levels, lowest first.
    pub levels: Vec<String>,
    /// The one it uses without a pick.
    pub default_level: String,
}

/// A job of svapna that has a model of its own (Claude C4 J1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ModelJob {
    /// The checks of commands in Auto.
    AutoChecks,
    /// The check at a task's end.
    EndCheck,
    /// Dreams.
    Dreams,
}

/// Params of `models.set` (Claude C4 J1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsSetParams {
    /// The job.
    pub job: ModelJob,
    /// The default model of a provider for this job; null for the provider of the chat, which dreams don't have.
    pub model: Option<String>,
}

/// Result of `models.set`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModelsSetResult {}

/// The model of one job (Claude C4 J5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobModel {
    /// The model set for it; null while it follows the provider of the chat.
    pub picked: Option<String>,
    /// The model it uses for a chat on Gemini.
    pub on_gemini: String,
    /// The model it uses for a chat on Claude.
    pub on_claude: String,
    /// The default model of each provider that this svapna lets do the job.
    pub offered: Vec<String>,
}

/// The model of every job: in `chat.list`, and the params of `models.changed` (Claude C4 J5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobModels {
    /// The checks of commands in Auto, by the one that decides.
    pub auto_checks: JobModel,
    /// The check at a task's end.
    pub end_check: JobModel,
    /// Dreams.
    pub dreams: JobModel,
    /// The providers with a key.
    pub keys: Vec<ProviderId>,
}
