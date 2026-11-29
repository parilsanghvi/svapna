//! Model names (G1, V14) and the capability table (I6).

use crate::types::ModelCapabilities;

/// The default wake model (G6). No versioned pin is listed for it, so the
/// default stays this name and each response's `modelVersion` is recorded.
pub const DEFAULT_WAKE_MODEL: &str = "gemini-4-hydrogen";

/// The capabilities of a model that is not in the table (I6): unknown
/// context size (no context check), tools on, images off, unknown TPM (no
/// pre-send check).
pub const UNKNOWN_MODEL: ModelCapabilities = ModelCapabilities {
    context_tokens: None,
    tools: true,
    images: false,
    input_tpm: None,
};

/// The capability table (I6). Values are checked at build time and recorded
/// in `docs/versions.md`.
///
/// `gemini-4-hydrogen`'s context size and free-tier TPM are read by Paril in
/// AI Studio at build time; until then they are unknown here (see the TODO
/// in `docs/versions.md`), which means no pre-send check runs for it unless
/// `providers.gemini.input_tpm."gemini-4-hydrogen"` is set.
const TABLE: &[(&str, ModelCapabilities)] = &[(
    DEFAULT_WAKE_MODEL,
    ModelCapabilities {
        context_tokens: None,
        tools: true,
        images: false,
        input_tpm: None,
    },
)];

/// The table entry for `model`, or [`UNKNOWN_MODEL`].
#[must_use]
pub fn capabilities(model: &str) -> ModelCapabilities {
    TABLE
        .iter()
        .find(|(name, _)| *name == model)
        .map_or(UNKNOWN_MODEL, |(_, caps)| *caps)
}

/// Whether a model name may go into the URL path (G1, V14): non-empty,
/// ASCII letters, digits, `.`, `-` and `_` only, not starting with `.`, and
/// never containing `..`.
#[must_use]
pub fn is_valid_model_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
