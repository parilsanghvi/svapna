//! The compiled-in system prompt (P1.4 C2, D22); its `version: <n>` line is never sent (T1).

use std::fmt::{self, Write as _};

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

/// The judge's classes as the system prompt will name them once Auto is released, one line each in table order (A3 T2); the shipped prompt holds them back until then.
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
    fn one_line_per_class_in_table_order() {
        let table = svapna_judge::ClassTable::shipped();
        let lines = class_lines(table);
        let want: Vec<String> = table
            .classes()
            .iter()
            .map(|c| format!("  - {}: {}.", c.name, c.meaning))
            .collect();
        assert_eq!(lines.lines().collect::<Vec<_>>(), want);
    }

    #[test]
    fn held_back_until_auto_is_released() {
        if svapna_protocol::AUTO_RELEASED {
            return;
        }
        let lines = class_lines(svapna_judge::ClassTable::shipped());
        assert_eq!(system_prompt().expect("prompt").version, 4);
        for line in lines.lines() {
            assert!(!SYSTEM_PROMPT_SOURCE.contains(line), "{line}");
        }
        assert!(!SYSTEM_PROMPT_SOURCE.contains("stays blocked"));
    }
}
