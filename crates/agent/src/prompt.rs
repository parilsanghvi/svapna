//! The system prompt (P1.4 C2, D22): `prompts/system.md`, compiled in. Its
//! first line is `version: <n>`; that line is never sent, and the version
//! goes into each task record (T1).

use std::fmt;

/// The prompt file as written, version line included.
pub const SYSTEM_PROMPT_SOURCE: &str = include_str!("../prompts/system.md");

/// A parsed system prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemPrompt<'a> {
    /// The number on the `version:` line.
    pub version: u32,
    /// Everything after the version line: the text that is sent.
    pub text: &'a str,
}

/// Why a prompt file could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptError {
    /// The first line is not `version: <n>` with a whole number.
    NoVersionLine,
}

impl fmt::Display for PromptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVersionLine => {
                f.write_str("the system prompt's first line is not `version: <n>`")
            }
        }
    }
}

impl std::error::Error for PromptError {}

/// Parses a prompt file: the first line must be `version: <n>`; the text is
/// everything after that line.
///
/// # Errors
///
/// [`PromptError::NoVersionLine`] when the first line is anything else.
pub fn parse_system_prompt(source: &str) -> Result<SystemPrompt<'_>, PromptError> {
    let (first, text) = source.split_once('\n').unwrap_or((source, ""));
    let first = first.strip_suffix('\r').unwrap_or(first);
    let version = first
        .strip_prefix("version:")
        .map(str::trim)
        .and_then(|n| n.parse::<u32>().ok())
        .ok_or(PromptError::NoVersionLine)?;
    Ok(SystemPrompt { version, text })
}

/// The compiled-in system prompt.
///
/// # Errors
///
/// As for [`parse_system_prompt`]; only a broken build fails here.
pub fn system_prompt() -> Result<SystemPrompt<'static>, PromptError> {
    parse_system_prompt(SYSTEM_PROMPT_SOURCE)
}
