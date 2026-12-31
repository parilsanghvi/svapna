//! The model providers svapna knows by name (Claude C1 N1).

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A model provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProviderId {
    /// Google Gemini.
    Gemini,
    /// Anthropic Claude.
    Claude,
}

/// Why no key could be used (P1.3 E1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AuthCause {
    /// No key is stored (P1.3 K4).
    KeyMissing,
    /// The provider rejected the key (P1.3 E5).
    KeyRejected,
    /// There may be one, but it can't be read (Claude C3 K6).
    KeyUnreadable,
}

/// The key a run that stopped with `authFailed` needs (Claude C3 K6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuthStop {
    /// What was wrong.
    pub cause: AuthCause,
    /// Whose key; null in a chat that has no model yet, which any provider's key gives it.
    pub provider: Option<ProviderId>,
}

/// What Claude declined, for the ways to go on (Claude C3 D1, D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeclineStop {
    /// Claude's own words, when it gave any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    /// The model that declined.
    pub model: String,
    /// Whether only a Gemini model may go on without a new message; else any but the one that declined.
    pub needs_gemini: bool,
}

impl ProviderId {
    /// Every provider, the first one svapna had first.
    pub const ALL: [Self; 2] = [Self::Gemini, Self::Claude];

    /// Its name in files and messages.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::Claude => "claude",
        }
    }

    /// Its name in sentences.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::Claude => "Claude",
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
