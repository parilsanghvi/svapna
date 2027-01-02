//! `search { pattern, path?, ... }` (P1.4 R1 to R4, H26 to H28, H35): stops once more matches remain.

use std::fmt::Write as _;
use std::ops::ControlFlow;
use std::path::Path;

use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use svapna_winsys::fsinfo;

use super::ToolRun;
use super::decode::{TextFile, open_text};
use super::lines::scan_lines;
use super::list::{glob_matcher, glob_matches};
use super::paths::Sandbox;
use super::text::{Body, Cut, FULL_CAPPED_NOTE, cut_chars, one_line, plural, thousands, to_u64};
use super::walk::{EntryKind, WalkSettings, walk};

/// The default `maxMatches` (R1).
pub const DEFAULT_MAX_MATCHES: u32 = 200;
/// Each matching line is cut to this many characters (R1).
pub const MAX_MATCH_CHARS: usize = 500;
/// Files larger than this are skipped (R1, H27): 10 MiB.
pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// The arguments of `search`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Searches files under a folder of the chat folder for lines matching a regular expression (Rust regex syntax), as `path:line: text`. Case-insensitive unless caseSensitive is true. Honours .gitignore unless includeIgnored is true."
)]
pub struct SearchArgs {
    /// The regular expression.
    pub pattern: String,
    /// The folder (or file) to search, relative to the chat folder.
    /// Default: the chat folder.
    pub path: Option<String>,
    /// A case-insensitive gitignore-style glob; only matching files are
    /// searched.
    pub glob: Option<String>,
    /// Search files that ignore rules would hide. Default false.
    pub include_ignored: Option<bool>,
    /// Match case exactly. Default false.
    pub case_sensitive: Option<bool>,
    /// The most matching lines to show, 1 to 1000. Default 200.
    #[schemars(range(min = 1, max = 1000))]
    pub max_matches: Option<u32>,
    /// A short note of what the call does, at most 200 characters; the user sees it on a permission prompt.
    #[schemars(length(max = 200))]
    pub description: Option<String>,
}

#[derive(Debug, Default)]
struct Skipped {
    large: u64,
    binary: u64,
    online_only: u64,
    hard_linked: u64,
    unreadable: u64,
    /// Counted only under an entry rule (O7 D6).
    secret: u64,
    /// Kept back by the entry rule (O7 D6).
    refused: u64,
}

impl Skipped {
    fn note(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.binary > 0 {
            parts.push(plural(self.binary, "binary file", "binary files"));
        }
        if self.large > 0 {
            parts.push(plural(self.large, "file over 10 MB", "files over 10 MB"));
        }
        if self.online_only > 0 {
            parts.push(plural(
                self.online_only,
                "online-only file",
                "online-only files",
            ));
        }
        if self.hard_linked > 0 {
            parts.push(plural(
                self.hard_linked,
                "hard-linked file",
                "hard-linked files",
            ));
        }
        if self.unreadable > 0 {
            parts.push(plural(
                self.unreadable,
                "unreadable file",
                "unreadable files",
            ));
        }
        if self.secret > 0 {
            parts.push(plural(
                self.secret,
                "secret file or folder",
                "secret files or folders",
            ));
        }
        if self.refused > 0 {
            parts.push(plural(
                self.refused,
                "file the user's permission rules don't allow reading here",
                "files the user's permission rules don't allow reading here",
            ));
        }
        (!parts.is_empty()).then(|| format!("(Skipped: {}.)\n", parts.join(", ")))
    }
}

struct Search<'a> {
    sandbox: &'a Sandbox,
    stop: super::Stop<'a>,
    regex: Regex,
    max: u64,
    body: Body,
    matches: u64,
    files_with_matches: u64,
    more: bool,
    skipped: Skipped,
}

impl Search<'_> {
    /// Searches one file found inside the folder; `Break` once the search is done.
    fn file(&mut self, path: &Path) -> ControlFlow<()> {
        if (self.stop)() {
            return ControlFlow::Break(());
        }
        let Ok(opened) = fsinfo::open(path, true) else {
            self.skipped.unreadable += 1;
            return ControlFlow::Continue(());
        };
        // H35: the checks use the handle the read uses.
        if self.sandbox.check_opened(&opened).is_err() {
            return ControlFlow::Continue(());
        }
        let info = opened.info;
        if info.is_directory() {
            return ControlFlow::Continue(());
        }
        if info.is_online_only() {
            self.skipped.online_only += 1;
            return ControlFlow::Continue(());
        }
        if info.is_hard_linked() {
            self.skipped.hard_linked += 1;
            return ControlFlow::Continue(());
        }
        // H27 and H35: the size comes from the handle the checks above used.
        if info.size > MAX_FILE_BYTES {
            self.skipped.large += 1;
            return ControlFlow::Continue(());
        }
        let sandbox = self.sandbox;
        let final_path = opened.final_path;
        let mut rel: Option<String> = None;
        let mut reader = match open_text(opened.file) {
            Ok(TextFile::Text(reader)) => reader,
            Ok(TextFile::Binary) => {
                self.skipped.binary += 1;
                return ControlFlow::Continue(());
            }
            Err(_) => {
                self.skipped.unreadable += 1;
                return ControlFlow::Continue(());
            }
        };
        let mut found_here = false;
        let mut done = false;
        let stop = self.stop;
        let scanned = scan_lines(
            reader.as_mut(),
            usize::try_from(MAX_FILE_BYTES).unwrap_or(usize::MAX),
            stop,
            |_| true,
            |line| {
                let text = String::from_utf8_lossy(line.bytes);
                if !self.regex.is_match(&text) {
                    return ControlFlow::Continue(());
                }
                if self.matches >= self.max || self.body.model_full() {
                    self.more = true;
                    done = true;
                    return ControlFlow::Break(());
                }
                let (head, cut) = cut_chars(&text, MAX_MATCH_CHARS);
                let marker = if cut { " …" } else { "" };
                self.matches += 1;
                found_here = true;
                let rel = rel.get_or_insert_with(|| {
                    #[cfg(feature = "test-support")]
                    crate::seams::relative_path_built();
                    sandbox.relative(&final_path)
                });
                self.body.push(
                    &format!("{rel}:{}: {head}{marker}\n", line.number),
                    self.matches,
                );
                ControlFlow::Continue(())
            },
        );
        if scanned.is_err() {
            if stop() {
                return ControlFlow::Break(());
            }
            self.skipped.unreadable += 1;
        }
        if found_here {
            self.files_with_matches += 1;
        }
        if done {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

/// Runs `search`.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the checks, the walk and the notes share their counters"
)]
pub fn run(
    sandbox: &Sandbox,
    settings_in: &WalkSettings,
    args: &SearchArgs,
    stop: super::Stop<'_>,
) -> ToolRun {
    let shown_pattern = one_line(&args.pattern, 80);
    let display = |n: u64| {
        format!(
            "search \"{shown_pattern}\" ({})",
            plural(n, "match", "matches")
        )
    };
    let fail = |text: String| ToolRun::error(text, format!("search \"{shown_pattern}\": failed"));
    // H28: an invalid regex is a tool error.
    let regex = match RegexBuilder::new(&args.pattern)
        .case_insensitive(!args.case_sensitive.unwrap_or(false))
        .build()
    {
        Ok(r) => r,
        Err(e) => return fail(format!("invalid pattern: {e}")),
    };
    let input = args.path.as_deref().unwrap_or("");
    let resolved = match sandbox.resolve(input, false) {
        Ok(r) => r,
        Err(e) if e.is_refusal() => {
            return ToolRun::error(
                e.to_string(),
                format!("search \"{shown_pattern}\": refused"),
            );
        }
        Err(e) => return fail(e.to_string()),
    };
    let glob = match (&args.glob, sandbox.folder()) {
        (Some(g), Some(folder)) => match glob_matcher(folder, g) {
            Ok(m) => Some(m),
            Err(e) => return fail(e),
        },
        _ => None,
    };
    let root = resolved.path.clone();
    let root_is_folder = resolved.opened.info.is_directory();
    drop(resolved);
    let mut search = Search {
        sandbox,
        stop,
        regex,
        max: u64::from(
            args.max_matches
                .unwrap_or(DEFAULT_MAX_MATCHES)
                .clamp(1, 1_000),
        ),
        body: Body::new(sandbox.result_tokens()),
        matches: 0,
        files_with_matches: 0,
        more: false,
        skipped: Skipped::default(),
    };
    let mut unreadable = 0;
    if root_is_folder {
        let settings = WalkSettings {
            include_ignored: args.include_ignored.unwrap_or(false),
            global_excludes: settings_in.global_excludes.clone(),
        };
        unreadable = walk(sandbox, &root, &settings, stop, |entry| {
            let wanted = glob.as_ref().is_none_or(|g| glob_matches(g, &entry.path));
            if entry.secret && sandbox.counts_skips() && (wanted || entry.kind == EntryKind::Folder)
            {
                search.skipped.secret += 1;
            }
            if entry.kind != EntryKind::File || entry.secret || !wanted {
                return ControlFlow::Continue(());
            }
            if entry.refused {
                search.skipped.refused += 1;
                return ControlFlow::Continue(());
            }
            search.file(&entry.path)
        });
    } else {
        let _ = search.file(&root);
    }
    if stop() {
        return ToolRun::error(
            super::INTERRUPTED.to_owned(),
            format!("search \"{shown_pattern}\": interrupted"),
        );
    }
    search.skipped.unreadable += to_u64(unreadable);
    let max = search.max;
    let more = search.more;
    let files = search.files_with_matches;
    let skipped_note = search.skipped.note();
    let notes = |cut: Cut<'_>, full: bool| -> String {
        let mut out = cut.text.to_owned();
        let shown = cut.last_key.unwrap_or(0);
        if shown == 0 {
            out.push_str("(no matches)\n");
        } else {
            let _ = writeln!(
                out,
                "\n({} in {})",
                plural(shown, "match", "matches"),
                plural(files, "file", "files")
            );
        }
        if cut.capped && !full {
            let _ = writeln!(
                out,
                "(output capped at {} tokens after {shown} matches; more remain. Narrow pattern, path or glob.)",
                thousands(sandbox.result_tokens() as u64)
            );
        } else if more {
            let _ = writeln!(
                out,
                "(stopped at maxMatches = {max}; more matches remain. Narrow pattern, path or glob.)"
            );
        }
        if full && cut.capped {
            out.push_str(FULL_CAPPED_NOTE);
        }
        if let Some(note) = &skipped_note {
            out.push_str(note);
        }
        out
    };
    let model = search.body.model();
    let shown = model.last_key.unwrap_or(0);
    let model_text = notes(model, false);
    let full_text = notes(search.body.full(), true);
    ToolRun::ok(model_text, full_text, display(shown))
}
