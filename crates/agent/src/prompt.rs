//! The compiled-in system prompt (P1.4 C2, D22); its `version: <n>` line is never sent (T1).

use std::fmt::{self, Write as _};

/// The prompt file as written, version line included.
pub const SYSTEM_PROMPT_SOURCE: &str = include_str!("../prompts/system.md");

/// The onboarding run's prompt file as written, version line included (O7 L2).
pub const ONBOARDING_PROMPT_SOURCE: &str = include_str!("../prompts/onboarding.md");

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

/// Parses a prompt file whose first line must be `version: <n>`.
/// # Errors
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
/// # Errors
/// As for [`parse_system_prompt`]; only a broken build fails here.
pub fn system_prompt() -> Result<SystemPrompt<'static>, PromptError> {
    parse_system_prompt(SYSTEM_PROMPT_SOURCE)
}

/// The compiled-in prompt of an onboarding run (O7 R1).
/// # Errors
/// As for [`system_prompt`].
pub fn onboarding_prompt() -> Result<SystemPrompt<'static>, PromptError> {
    parse_system_prompt(ONBOARDING_PROMPT_SOURCE)
}

/// The judge's classes as the system prompt names them, one line each in table order (A3 T2).
#[must_use]
pub fn class_lines(table: &svapna_judge::ClassTable) -> String {
    table.classes().iter().fold(String::new(), |mut out, c| {
        let _ = writeln!(out, "  - {}: {}.", c.name, c.meaning);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_every_class_as_the_table_renders_them() {
        let lines = class_lines(svapna_judge::ClassTable::shipped());
        assert!(SYSTEM_PROMPT_SOURCE.contains(&lines), "{lines}");
    }
}
