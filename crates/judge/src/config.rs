//! The judge's two model roles (A2 R1 to R4), read once when the judge is built.

use std::fmt;

use serde::{Deserialize, Serialize};
use svapna_provider::gemini::model::{DECISION_MODEL, is_valid_model_name};

/// `models.judgeLight`'s default (R1), measured by A5.
pub const DEFAULT_JUDGE_LIGHT: &str = DECISION_MODEL;
/// `models.judgeStrong`'s default (R1, Z5), fixed rather than following `models.wake`.
pub const DEFAULT_JUDGE_STRONG: &str = "gemini-helium";
/// The `models.judgeLight` key.
pub const JUDGE_LIGHT_KEY: &str = "models.judgeLight";
/// The `models.judgeStrong` key.
pub const JUDGE_STRONG_KEY: &str = "models.judgeStrong";

/// The value of `models.judgeLight` that runs no light stage (Claude C3 J4).
pub const LIGHT_OFF: &str = "off";

/// The strong models that passed the bar with this class table and prompt; CI fails a build in which `evals/judge/results.json` no longer says so (A5 K, Claude C3 J6).
const MEASURED: [&str; 1] = [DEFAULT_JUDGE_STRONG];

/// Whether `model` was measured as the strong stage (Claude C3 J6).
#[must_use]
pub fn is_measured(model: &str) -> bool {
    MEASURED.contains(&model)
}

/// The two roles as set in config; `None` when unset, and never `models.wake`'s fallback (R1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JudgeConfig {
    /// `models.judgeLight`.
    pub judge_light: Option<String>,
    /// `models.judgeStrong`.
    pub judge_strong: Option<String>,
}

/// A config warning the judge raises; the role's default applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConfigWarning {
    /// The value isn't a valid model name (P1.2 C3, P1.3 V29).
    InvalidValue {
        /// The dotted key.
        key: String,
    },
    /// The role names a model that can't chat (R3, O5 R3).
    NotAChatModel {
        /// The dotted key.
        key: String,
    },
}

impl ConfigWarning {
    /// The key the warning names.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::InvalidValue { key } | Self::NotAChatModel { key } => key,
        }
    }
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { key } => write!(f, "{key} is not a valid model name"),
            Self::NotAChatModel { key } => write!(f, "{key} names a model that can't chat"),
        }
    }
}

/// The role's set value when it is a valid name, else its default and maybe a warning.
pub(crate) fn role(
    value: Option<&str>,
    default: &str,
    key: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> String {
    match value {
        None => default.to_owned(),
        Some(name) if is_valid_model_name(name) => name.to_owned(),
        Some(_) => {
            warnings.push(ConfigWarning::InvalidValue {
                key: key.to_owned(),
            });
            default.to_owned()
        }
    }
}
