//! Nothing real and nothing like a key in what is sent or stored (V2.5 D11 A6).

use std::fs;
use std::path::Path;

use svapna_dream::debate::holds_secret;
use svapna_memory::RedactionValues;

/// The endings an address may have.
const MADE_UP: [&str; 3] = ["example.com", "example.org", ".test"];

/// The first line of `text` that holds something real, and what kind of thing it is; never the thing itself.
pub fn find(text: &str) -> Option<(usize, &'static str)> {
    let none = RedactionValues::new(Vec::new());
    let what = |line: &str| {
        if holds_secret([line], &none) || has_provider_key(line) {
            Some("something like a key")
        } else if has_address(line) {
            Some("a real-looking address")
        } else {
            has_path(line).then_some("a real-looking path")
        }
    };
    let mut lines = text.lines().enumerate();
    lines.find_map(|(n, line)| Some((n + 1, what(line)?)))
}

/// The shape of the provider's keys, as `scripts/check-fixtures.ps1` knows it.
fn has_provider_key(line: &str) -> bool {
    line.split("AIza").skip(1).any(|rest| {
        let is_own = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
        rest.chars().take_while(is_own).take(35).count() == 35
    })
}

fn has_address(line: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
    line.match_indices('@').any(|(at, _)| {
        let before = line[..at].chars().next_back().is_some_and(is_part);
        let after = &line[at + 1..];
        let end = after.find(|c| !is_part(c)).unwrap_or(after.len());
        let host = after[..end].trim_end_matches('.');
        let is_host = host.split_once('.').is_some_and(|(name, rest)| {
            !name.is_empty() && rest.chars().any(|c| c.is_ascii_alphabetic())
        });
        before && is_host && !MADE_UP.iter().any(|end| host.ends_with(end))
    })
}

fn has_path(line: &str) -> bool {
    let line = line.replace(r"\\", r"\").replace('/', r"\").to_lowercase();
    [r"c:\users\", r"e:\"].iter().any(|start| {
        line.match_indices(start).any(|(at, _)| {
            let before = line[..at].chars().next_back();
            !before.is_some_and(char::is_alphanumeric)
        })
    })
}

/// Looks through every file below `folder`.
/// # Errors
/// Where something was found.
pub fn folder(folder: &Path) -> Result<(), String> {
    let entries = fs::read_dir(folder).map_err(|e| e.to_string())?;
    let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            self::folder(&path)?;
            continue;
        }
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if let Some((line, what)) = find(&text) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            return Err(format!("{name}, line {line}: {what}"));
        }
    }
    Ok(())
}
