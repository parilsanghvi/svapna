//! The words of a running tool line, for the window only (UI-2 TL).

use std::path::Path;

use serde_json::{Map, Value};

use super::text::cut_chars;
use super::{EDIT_FILE, FINISH_TASK, LIST, READ_FILE, RUN_SHELL, SEARCH, WRITE_FILE};
use crate::shell::flat_line;

/// The most characters of the argument a label shows (TL2).
const ARGUMENT_CHARS: usize = 60;

/// Which argument a tool's label names, and how it is cleaned and cut.
#[derive(Clone, Copy)]
enum Named {
    Path,
    Pattern,
    Command,
}

/// The label of a call as it is stored: the tool's verb and its argument, or the plain words when there is nothing to name (TL1, TL2).
#[must_use]
pub fn label(tool: &str, args: &Map<String, Value>, root: &Path) -> String {
    let (verb, field, named, plain) = match tool {
        EDIT_FILE => ("Editing", "path", Named::Path, "Editing a file…"),
        WRITE_FILE => ("Writing", "path", Named::Path, "Writing a file…"),
        READ_FILE => ("Reading", "path", Named::Path, "Reading a file…"),
        LIST => ("Listing", "path", Named::Path, "Listing a folder…"),
        SEARCH => ("Searching for", "pattern", Named::Pattern, "Searching…"),
        RUN_SHELL => ("Running", "command", Named::Command, "Running a command…"),
        FINISH_TASK => return "Finishing the task…".to_owned(),
        _ => return "Using a tool…".to_owned(),
    };
    args.get(field)
        .and_then(Value::as_str)
        .and_then(|raw| argument(raw, named, root))
        .map_or_else(|| plain.to_owned(), |shown| format!("{verb} {shown}"))
}

/// The argument with its ellipses; `None` when it is only white space.
fn argument(raw: &str, named: Named, root: &Path) -> Option<String> {
    let flat = match named {
        Named::Path => no_controls(&inside(raw, root)),
        Named::Pattern => no_controls(raw),
        Named::Command => flat_line(raw),
    };
    if flat.trim().is_empty() {
        return None;
    }
    if matches!(named, Named::Path) {
        let extra = flat.chars().count().saturating_sub(ARGUMENT_CHARS);
        let shown: String = flat.chars().skip(extra).collect();
        let front = if extra > 0 { "…" } else { "" };
        return Some(ended(format!("{front}{shown}")));
    }
    Some(ended(cut_chars(&flat, ARGUMENT_CHARS).0.to_owned()))
}

fn ended(mut shown: String) -> String {
    if !shown.ends_with('…') {
        shown.push('…');
    }
    shown
}

fn no_controls(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// A path in the workspace as the finished line shows it, relative with forward slashes; any other as given.
fn inside(raw: &str, root: &Path) -> String {
    if raw.split(['/', '\\']).any(|part| part == "..") {
        return raw.to_owned();
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        let key = |p: &Path| -> Vec<String> {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
                .collect()
        };
        let base = key(root);
        if !key(path).starts_with(&base) {
            return raw.to_owned();
        }
        let rest: Vec<String> = path
            .components()
            .skip(base.len())
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        return if rest.is_empty() {
            ".".to_owned()
        } else {
            rest.join("/")
        };
    }
    let shown = raw.replace('\\', "/");
    let shown = shown.trim_start_matches("./");
    if shown.is_empty() && !raw.is_empty() {
        return ".".to_owned();
    }
    shown.to_owned()
}
