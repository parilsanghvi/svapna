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
