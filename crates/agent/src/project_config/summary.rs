//! The project settings summary in the agent's context slot (O1 X, I5).

use svapna_protocol::{ProjectCheck, ProjectConfig};
use svapna_provider::gemini::estimate_tokens;

use super::file::lf;
use crate::context::{PROJECT_SETTINGS_LABEL, slot_heading};

/// The line that ends a summary cut to its budget (X3).
pub const CUT_MARKER: &str = "[cut: more settings than fit]";

enum Line {
    Label(&'static str),
    Entry(String),
}

impl Line {
    fn text(&self) -> &str {
        match self {
            Self::Label(text) => text,
            Self::Entry(text) => text,
        }
    }
}

fn section(label: &'static str, entries: Vec<String>) -> Vec<Line> {
    if entries.is_empty() {
        return Vec::new();
    }
    std::iter::once(Line::Label(label))
        .chain(entries.into_iter().map(Line::Entry))
        .collect()
}

fn checks(list: &[ProjectCheck]) -> Vec<String> {
    list.iter()
        .map(|c| format!("- {}: {}", c.name, c.command))
        .collect()
}

fn criteria(text: &str) -> Vec<String> {
    let text = lf(text);
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n').map(str::to_owned).collect()
}

/// The slot's body for `config`, cut at whole lines so that it fits `budget_tokens` with its heading (X2 to X4, X6).
#[must_use]
pub fn project_config_summary(config: &ProjectConfig, budget_tokens: u64) -> String {
    let globs = config.critical_paths.iter().map(|g| format!("- {g}"));
    let lines: Vec<Line> = [
        section("Tests:", checks(&config.test)),
        section("Constraints:", checks(&config.constraint)),
        section("Completion criteria:", criteria(&config.criteria)),
        section("Critical paths:", globs.collect()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let texts: Vec<&str> = lines.iter().map(Line::text).collect();
    let heading = slot_heading(PROJECT_SETTINGS_LABEL).len();
    let fits = |len: usize| estimate_tokens(heading + len) <= budget_tokens;
    let whole = texts.join("\n");
    if whole.is_empty() || fits(whole.len()) {
        return whole;
    }
    let mut kept = 0;
    let mut len = CUT_MARKER.len();
    for (i, line) in lines.iter().enumerate() {
        len += line.text().len() + 1;
        if !fits(len) {
            break;
        }
        if matches!(line, Line::Entry(_)) {
            kept = i + 1;
        }
    }
    if kept == 0 && !fits(CUT_MARKER.len()) {
        return String::new();
    }
    let mut out = texts[..kept].to_vec();
    out.push(CUT_MARKER);
    out.join("\n")
}
