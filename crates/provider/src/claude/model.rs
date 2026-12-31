//! What Claude's models support (Claude C2 M1).

use crate::types::ModelCapabilities;

/// The output limit of a model svapna doesn't list.
pub const UNLISTED_OUTPUT_TOKENS: u32 = 64_000;

/// The model a Claude user starts on, and the one that does svapna's other jobs on Claude (Claude C3 M1, J3).
pub const SONNET_MODEL: &str = "claude-sonnet-5-6";

/// The larger model offered for a chat.
pub const OPUS_MODEL: &str = "claude-opus-5-6";

const LEVELS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

const fn listed(default_level: &'static str) -> ModelCapabilities {
    ModelCapabilities {
        context_tokens: Some(1_000_000),
        max_output_tokens: Some(128_000),
        thinking_levels: LEVELS,
        default_thinking_level: Some(default_level),
        ..UNLISTED
    }
}

/// An unlisted model: a chat model with tools, of unknown size.
const UNLISTED: ModelCapabilities = ModelCapabilities {
    context_tokens: None,
    tools: true,
    images: false,
    input_tpm: None,
    decide: false,
    chat: true,
    flex: false,
    max_output_tokens: None,
    thinking_levels: &[],
    default_thinking_level: None,
};

/// The table: what each listed model supports, and whether it writes notes when asked.
const TABLE: &[(&str, ModelCapabilities, bool)] = &[
    (OPUS_MODEL, listed("medium"), true),
    (SONNET_MODEL, listed("medium"), true),
    ("claude-haiku-5-5", listed("medium"), false),
    ("claude-fable-5-2", listed("high"), true),
];

/// What `model` supports.
#[must_use]
pub fn capabilities(model: &str) -> ModelCapabilities {
    let row = TABLE.iter().find(|(name, ..)| *name == model);
    row.map_or(UNLISTED, |(_, supports, _)| *supports)
}

/// Whether `model` writes notes between its tool calls when asked.
#[must_use]
pub fn has_notes(model: &str) -> bool {
    TABLE
        .iter()
        .any(|(name, _, notes)| *name == model && *notes)
}
