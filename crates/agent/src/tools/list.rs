//! `list { path?, glob?, includeIgnored?, maxEntries? }` (P1.4 R1, R2, R4, H14, H17, H18, H23, H36).

use std::fmt::Write as _;
use std::ops::ControlFlow;
use std::path::Path;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Deserialize;
use svapna_winsys::fsinfo;

use super::ToolRun;
use super::paths::Sandbox;
use super::text::{Body, Cut, FULL_CAPPED_NOTE, one_line, plural, thousands};
use super::walk::{EntryKind, WalkEntry, WalkSettings, walk};

/// The default `maxEntries` (R1).
pub const DEFAULT_MAX_ENTRIES: u32 = 500;

/// The arguments of `list`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Lists files and folders under a folder of the chat folder, recursively, as folder-relative paths (folders end in /). Honours .gitignore unless includeIgnored is true."
)]
pub struct ListArgs {
    /// The folder to list, relative to the chat folder. Default: the chat
    /// folder.
    pub path: Option<String>,
    /// A case-insensitive gitignore-style glob; only matching files (and
    /// the folders holding them) are listed.
    pub glob: Option<String>,
    /// List files that ignore rules would hide. Default false.
    pub include_ignored: Option<bool>,
    /// The most entries to list, 1 to 2000. Default 500.
    #[schemars(range(min = 1, max = 2000))]
    pub max_entries: Option<u32>,
    /// A short note of what the call does, at most 200 characters; the user sees it on a permission prompt.
    #[schemars(length(max = 200))]
    pub description: Option<String>,
}

/// A case-insensitive gitignore-style glob matcher for files, rooted at the chat folder (R1).
/// # Errors
/// The glob's error text, for the model.
pub fn glob_matcher(folder: &Path, glob: &str) -> Result<Gitignore, String> {
    let mut builder = GitignoreBuilder::new(folder);
    builder
        .case_insensitive(true)
        .map_err(|e| format!("invalid glob: {e}"))?;
    builder
        .add_line(None, glob)
        .map_err(|e| format!("invalid glob: {e}"))?;
    builder.build().map_err(|e| format!("invalid glob: {e}"))
}

/// Whether a file matches the glob, directly or through one of its folders.
#[must_use]
pub fn glob_matches(glob: &Gitignore, path: &Path) -> bool {
    glob.matched_path_or_any_parents(path, false).is_ignore()
}

/// One listed line for an entry (H14, H17, H18).
fn entry_line(entry: &WalkEntry) -> String {
    let slash = if entry.kind == EntryKind::Folder {
        "/"
    } else {
        ""
    };
    let rel = &entry.rel;
    if entry.secret {
        return format!("{rel}{slash} (secret, not readable)\n");
    }
    match entry.kind {
        EntryKind::Link => format!("{rel} (link, not followed)\n"),
        EntryKind::Folder => format!("{rel}/\n"),
        EntryKind::File => {
            let hard_linked =
                fsinfo::entry_info(&entry.path).is_ok_and(fsinfo::EntryInfo::is_hard_linked);
            if hard_linked {
                format!("{rel} (hard-linked file, not readable)\n")
            } else {
                format!("{rel}\n")
            }
        }
    }
}

/// Runs `list`.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the walk, the glob's ancestor folders and the notes share their counters"
)]
pub fn run(
    sandbox: &Sandbox,
    settings_in: &WalkSettings,
    args: &ListArgs,
    stop: super::Stop<'_>,
) -> ToolRun {
    let input = args.path.as_deref().unwrap_or("");
    let shown_path = if input.is_empty() {
        ".".to_owned()
    } else {
        one_line(input, 120)
    };
    let fail = |text: String| ToolRun::error(text, format!("list {shown_path}: failed"));
    let resolved = match sandbox.resolve(input, false) {
        Ok(r) => r,
        Err(e) if e.is_refusal() => {
            return ToolRun::error(e.to_string(), format!("list {shown_path}: refused"));
        }
        Err(e) => return fail(e.to_string()),
    };
    if !resolved.opened.info.is_directory() {
        return fail("this is a file, not a folder; use read_file to read it".to_owned());
    }
    let root = resolved.path.clone();
    drop(resolved);
    let glob = match (&args.glob, sandbox.folder()) {
        (Some(g), Some(folder)) => match glob_matcher(folder, g) {
            Ok(m) => Some(m),
            Err(e) => return fail(e),
        },
        _ => None,
    };
    let max = u64::from(
        args.max_entries
            .unwrap_or(DEFAULT_MAX_ENTRIES)
            .clamp(1, 2_000),
    );
    let settings = WalkSettings {
        include_ignored: args.include_ignored.unwrap_or(false),
        global_excludes: settings_in.global_excludes.clone(),
    };
    let mut body = Body::new(sandbox.result_tokens());
    let mut count: u64 = 0;
    let mut more = false;
    let mut refused: u64 = 0;
    // With a glob, folders wait here until a matching file shows them (H23).
    let mut pending: Vec<(usize, String, bool)> = Vec::new();
    let emit = |line: &str, body: &mut Body, count: &mut u64, more: &mut bool| -> bool {
        if *count >= max || body.model_full() {
            *more = true;
            return false;
        }
        *count += 1;
        body.push(line, *count);
        true
    };
    let unreadable = walk(sandbox, &root, &settings, stop, |entry| {
        let Some(glob) = &glob else {
            if entry.refused {
                refused += 1;
                return ControlFlow::Continue(());
            }
            let line = entry_line(&entry);
            return if emit(&line, &mut body, &mut count, &mut more) {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            };
        };
        pending.truncate(entry.depth.saturating_sub(1));
        if entry.kind == EntryKind::Folder && !entry.secret {
            pending.push((entry.depth, format!("{}/\n", entry.rel), entry.refused));
            return ControlFlow::Continue(());
        }
        if !glob_matches(glob, &entry.path) {
            return ControlFlow::Continue(());
        }
        if entry.refused {
            refused += 1;
            return ControlFlow::Continue(());
        }
        for (_, line, shown) in &mut pending {
            if !*shown {
                if !emit(line, &mut body, &mut count, &mut more) {
                    return ControlFlow::Break(());
                }
                *shown = true;
            }
        }
        let line = entry_line(&entry);
        if emit(&line, &mut body, &mut count, &mut more) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    if stop() {
        return ToolRun::error(
            super::INTERRUPTED.to_owned(),
            format!("list {shown_path}: interrupted"),
        );
    }
    let notes = |cut: Cut<'_>, full: bool| -> String {
        let mut out = cut.text.to_owned();
        let shown = cut.last_key.unwrap_or(0);
        if shown == 0 {
            out.push_str("(no entries)\n");
        } else {
            let _ = writeln!(out, "\n({})", plural(shown, "entry", "entries"));
        }
        if cut.capped && !full {
            let _ = writeln!(
                out,
                "(output capped at {} tokens after {shown} entries; more remain. Narrow path or glob to see the rest.)",
                thousands(sandbox.result_tokens() as u64)
            );
        } else if more {
            let _ = writeln!(
                out,
                "(stopped at maxEntries = {max}; more entries remain. Narrow path or glob to see the rest.)"
            );
        }
        if full && cut.capped {
            out.push_str(FULL_CAPPED_NOTE);
        }
        if unreadable > 0 {
            let _ = writeln!(
                out,
                "({} could not be read.)",
                plural(super::text::to_u64(unreadable), "entry", "entries")
            );
        }
        if refused > 0 {
            let _ = writeln!(
                out,
                "({} skipped: the user's permission rules don't allow reading them here.)",
                plural(refused, "entry", "entries")
            );
        }
        out
    };
    let model = body.model();
    let shown = model.last_key.unwrap_or(0);
    let model_text = notes(model, false);
    let full_text = notes(body.full(), true);
    ToolRun::ok(
        model_text,
        full_text,
        format!("list {shown_path} ({})", plural(shown, "entry", "entries")),
    )
}
