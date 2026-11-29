//! `read_file { path, offset?, limit? }` (P1.4 R1, R3, R4, G8, H14, H25,
//! H26, H35).
//!
//! The file is opened once, checked on that handle, and streamed once: the
//! requested lines are kept (each cut to 2,000 characters, holding no more
//! bytes of a long line than that needs), the rest only counted, so memory
//! stays bounded whatever the file's size.

use std::fmt::Write as _;
use std::ops::ControlFlow;

use serde::Deserialize;

use super::decode::{TextFile, open_text};
use super::lines::scan_lines;
use super::paths::Sandbox;
use super::text::{
    Body, Cut, FULL_CAPPED_NOTE, MAX_RESULT_TOKENS, cut_chars, one_line, plural, thousands,
};
use super::{ToolRun, read_error};

/// The default and largest `limit` (R1).
pub const MAX_LIMIT: u32 = 2_000;
/// Lines longer than this many characters are cut (R1, H25).
pub const MAX_LINE_CHARS: usize = 2_000;
/// The most bytes of one line kept: enough for `MAX_LINE_CHARS` characters
/// of up to 4 bytes, plus one more character to know the line was longer.
const MAX_LINE_BYTES: usize = MAX_LINE_CHARS * 4 + 4;

/// The text `read_file` gives for an online-only placeholder (G8).
pub const ONLINE_ONLY: &str = "this file is online-only; open it once in Explorer to download it";

/// The arguments of `read_file`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Reads a text file in the chat folder, as numbered lines (`<line number>\\t<text>`). Read large files in pages with offset and limit."
)]
pub struct ReadFileArgs {
    /// The file's path, relative to the chat folder.
    pub path: String,
    /// The first line to read, counting from 1. Default 1.
    #[schemars(range(min = 1))]
    pub offset: Option<u32>,
    /// How many lines to read, 1 to 2000. Default 2000.
    #[schemars(range(min = 1, max = 2000))]
    pub limit: Option<u32>,
}

/// Runs `read_file`.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the checks, the scan and the notes share their counters"
)]
pub fn run(sandbox: &Sandbox, args: &ReadFileArgs, stop: super::Stop<'_>) -> ToolRun {
    let shown_path = one_line(&args.path, 120);
    let fail = |text: String| ToolRun::error(text, format!("read {shown_path}: failed"));
    let resolved = match sandbox.resolve(&args.path, true) {
        Ok(r) => r,
        Err(e) if e.is_refusal() => {
            return ToolRun::error(e.to_string(), format!("read {shown_path}: refused"));
        }
        Err(e) => return fail(e.to_string()),
    };
    let info = resolved.opened.info;
    if info.is_directory() {
        return fail("this is a folder; use list to see what it holds".to_owned());
    }
    if info.is_online_only() {
        return fail(ONLINE_ONLY.to_owned());
    }
    if info.is_hard_linked() {
        return ToolRun::error(
            super::paths::PathError::HardLinked.to_string(),
            format!("read {shown_path}: refused"),
        );
    }
    let display_path = if resolved.rel.is_empty() {
        ".".to_owned()
    } else {
        resolved.rel.clone()
    };
    let mut reader = match open_text(resolved.opened.file) {
        Ok(TextFile::Text(reader)) => reader,
        Ok(TextFile::Binary) => {
            return fail(
                "refused: this looks like a binary file (it has a NUL byte in its first 8 KB)"
                    .to_owned(),
            );
        }
        Err(e) => return fail(read_error(&e)),
    };
    let offset = u64::from(args.offset.unwrap_or(1).max(1));
    let limit = u64::from(args.limit.unwrap_or(MAX_LIMIT).clamp(1, MAX_LIMIT));
    let end = offset.saturating_add(limit);
    let mut body = Body::new();
    let mut lossy = false;
    let mut cut_lines: u64 = 0;
    let full_open = std::cell::Cell::new(true);
    let scanned = scan_lines(
        reader.as_mut(),
        MAX_LINE_BYTES,
        stop,
        |n| full_open.get() && n >= offset && n < end,
        |line| {
            // A long line cut inside a character is not invalid UTF-8.
            if let Err(e) = std::str::from_utf8(line.bytes)
                && !(line.overflow && e.error_len().is_none())
            {
                lossy = true;
            }
            let decoded = String::from_utf8_lossy(line.bytes);
            let (head, cut) = cut_chars(&decoded, MAX_LINE_CHARS);
            let cut = cut || line.overflow;
            let unit = if cut {
                cut_lines += 1;
                format!(
                    "{}\t{head} … [line cut at {} characters]\n",
                    line.number,
                    thousands(MAX_LINE_CHARS as u64)
                )
            } else {
                format!("{}\t{head}\n", line.number)
            };
            if !body.push(&unit, line.number) {
                full_open.set(false);
            }
            ControlFlow::Continue(())
        },
    );
    let total = match scanned {
        Ok(total) => total,
        Err(_) if stop() => {
            return ToolRun::error(
                super::INTERRUPTED.to_owned(),
                format!("read {shown_path}: interrupted"),
            );
        }
        Err(e) => return fail(read_error(&e)),
    };
    if total == 0 && offset == 1 {
        let text = "(the file is empty: 0 lines)\n".to_owned();
        return ToolRun::ok(text.clone(), text, format!("read {display_path} (0 lines)"));
    }
    if offset > total {
        return fail(format!(
            "offset {offset} is past the end of the file: it has {}",
            plural(total, "line", "lines")
        ));
    }
    let notes = |cut: Cut<'_>, full: bool| -> String {
        let mut out = cut.text.to_owned();
        let last = cut.last_key.unwrap_or(offset.saturating_sub(1));
        let total_s = thousands(total);
        out.push('\n');
        if cut.capped && !full {
            let _ = writeln!(
                out,
                "(output capped at {} tokens: lines {offset}-{last} of {total_s} shown. Continue with offset {}.)",
                thousands(MAX_RESULT_TOKENS as u64),
                last + 1
            );
        } else if last < total {
            let _ = writeln!(
                out,
                "(lines {offset}-{last} of {total_s}; more remains: call read_file with offset {}.)",
                last + 1
            );
        } else {
            let _ = writeln!(out, "(lines {offset}-{last} of {total_s}; end of file.)");
        }
        if full && cut.capped {
            out.push_str(FULL_CAPPED_NOTE);
        }
        if cut_lines > 0 {
            let _ = writeln!(
                out,
                "({} cut at {} characters.)",
                plural(cut_lines, "line was", "lines were"),
                thousands(MAX_LINE_CHARS as u64)
            );
        }
        if lossy {
            out.push_str(
                "(The file is not valid UTF-8; bytes that are not valid UTF-8 are shown as U+FFFD.)\n",
            );
        }
        out
    };
    let model = body.model();
    let shown = model
        .last_key
        .map_or(0, |last| last.saturating_sub(offset) + 1);
    let model_text = notes(model, false);
    let full_text = notes(body.full(), true);
    ToolRun::ok(
        model_text,
        full_text,
        format!("read {display_path} ({})", plural(shown, "line", "lines")),
    )
}
