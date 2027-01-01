//! Model names (G1, V14) and the capability table (I6, A2 C4, TH2).

use crate::types::ModelCapabilities;

/// The default wake model (G6); unpinned, so each response's `modelVersion` is recorded.
pub const DEFAULT_WAKE_MODEL: &str = "gemini-helium";

/// The default wake model before Helium; listed so a config naming it keeps its capabilities.
pub const HYDROGEN_MODEL: &str = "gemini-4-hydrogen";

/// The Gemini Decisions API's default model (A2 G2), sent bare.
pub const DECISION_MODEL: &str = "gemini-decision-2";

/// The first decision model; unlisted it would count as a chat model (A2 C4).
pub const DECISION_1_MODEL: &str = "gemini-decision-1";

/// An unlisted model (I6, A2 C4, TH2): unknown context and TPM (no checks), tools on, images off, chat only, no levels.
pub const UNKNOWN_MODEL: ModelCapabilities = ModelCapabilities {
    context_tokens: None,
    tools: true,
    images: false,
    input_tpm: None,
    decide: false,
    chat: true,
    flex: true,
    max_output_tokens: None,
    thinking_levels: &[],
    default_thinking_level: None,
};

/// A Decisions API model (A2 C4): answers questions, never chats.
const DECIDE_ONLY: ModelCapabilities = ModelCapabilities {
    context_tokens: None,
    tools: false,
    images: false,
    input_tpm: None,
    decide: true,
    chat: false,
    flex: true,
    max_output_tokens: None,
    thinking_levels: &[],
    default_thinking_level: None,
};

/// The capability table (I6); Helium's documented context is left out until O5 K9's ceiling is settled (`docs/versions.md`).
const TABLE: &[(&str, ModelCapabilities)] = &[
    (
        DEFAULT_WAKE_MODEL,
        ModelCapabilities {
            context_tokens: None,
            tools: true,
            images: false,
            input_tpm: None,
            decide: false,
            chat: true,
            flex: true,
            max_output_tokens: None,
            thinking_levels: &["minimal", "low", "medium", "high", "xhigh"],
            default_thinking_level: Some("high"),
        },
    ),
    (
        HYDROGEN_MODEL,
        ModelCapabilities {
            context_tokens: None,
            tools: true,
            images: false,
            input_tpm: None,
            decide: false,
            chat: true,
            flex: true,
            max_output_tokens: None,
            thinking_levels: &["low", "medium", "high", "xhigh"],
            default_thinking_level: Some("high"),
        },
    ),
    (DECISION_MODEL, DECIDE_ONLY),
    (DECISION_1_MODEL, DECIDE_ONLY),
];

/// The table entry for `model`, or [`UNKNOWN_MODEL`].
#[must_use]
pub fn capabilities(model: &str) -> ModelCapabilities {
    TABLE
        .iter()
        .find(|(name, _)| *name == model)
        .map_or(UNKNOWN_MODEL, |(_, caps)| *caps)
}

/// Whether a model name may go into the URL path (G1, V14).
#[must_use]
pub fn is_valid_model_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
