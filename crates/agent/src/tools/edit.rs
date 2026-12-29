//! `edit_file { path, oldString, newString, replaceAll? }` (P2.4 T2): exact text replaced across line-ending differences, each line keeping its own ending.

use std::fmt::Write as _;
use std::io::Read as _;

use serde::Deserialize;

use super::files::{self, FileRun, MAX_FILE_BYTES, Target, WriteError};
use super::text::{cut_chars, plural, thousands};
use super::{ToolRun, read_file};

/// Lines of context shown on each side of an edit (T2).
pub const CONTEXT_LINES: usize = 3;

/// The arguments of `edit_file`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Replaces exact text in an existing UTF-8 text file. Without replaceAll, oldString must occur exactly once: include enough surrounding lines to make it unique. Line endings in oldString and newString don't need to match the file's; the file keeps its own. Returns the edited lines with context, numbered as read_file numbers them."
)]
pub struct EditFileArgs {
    /// The file's path, relative to the chat's folder.
    pub path: String,
    /// The exact text to replace; not empty.
    pub old_string: String,
    /// The text to put in its place; must differ from oldString.
    pub new_string: String,
    /// Replace every occurrence instead of exactly one. Default false.
    pub replace_all: Option<bool>,
    /// A short note of what the call does, at most 200 characters; the user sees it on a permission prompt.
    #[schemars(length(max = 200))]
    pub description: Option<String>,
}

/// Why an edit could not be made, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// `oldString` is empty.
    EmptyOld,
    /// `oldString` equals `newString`.
    Unchanged,
    /// No occurrence.
    NotFound,
    /// Several occurrences without `replaceAll`.
    Ambiguous(usize),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyOld => f.write_str("oldString is empty; give the exact text to replace"),
            Self::Unchanged => {
                f.write_str("oldString and newString are the same, so there is nothing to change")
            }
            Self::NotFound => f.write_str(
                "oldString was not found in the file (0 matches); read the file again and copy the text exactly",
            ),
            Self::Ambiguous(n) => write!(
                f,
                "oldString occurs {} times in the file; add more surrounding context to make it unique, or set replaceAll to replace every occurrence",
                thousands(super::text::to_u64(*n))
            ),
        }
    }
}

/// The arguments' own checks, before any verdict (T2).
/// # Errors
/// [`EditError::EmptyOld`] or [`EditError::Unchanged`].
pub fn check_args(args: &EditFileArgs) -> Result<(), EditError> {
    if args.old_string.is_empty() {
        return Err(EditError::EmptyOld);
    }
    if normalize(&args.old_string) == normalize(&args.new_string) {
        return Err(EditError::Unchanged);
    }
    Ok(())
}

/// CRLF and lone CR read as LF (T2).
#[must_use]
pub fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// The number of lines a text spans.
#[must_use]
pub fn line_count(s: &str) -> usize {
    if s.is_empty() {
        0
    } else {
        s.matches('\n').count() + usize::from(!s.ends_with('\n'))
    }
}

/// A file's text read as LF, with the map back to the original's offsets.
struct Normalized {
    text: String,
    /// The normalised offsets of the breaks that were CRLF, ascending.
    crlf_at: Vec<usize>,
    /// Whether most line breaks are CRLF.
    crlf_dominant: bool,
}

impl Normalized {
    fn new(original: &str) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut crlf_at = Vec::new();
        let (mut lf, mut cr) = (0usize, 0usize);
        let mut chars = original.char_indices().peekable();
        while let Some((_, c)) = chars.next() {
            if c == '\r' {
                if chars.peek().is_some_and(|(_, n)| *n == '\n') {
                    chars.next();
                    crlf_at.push(text.len());
                } else {
                    cr += 1;
                }
                text.push('\n');
            } else {
                if c == '\n' {
                    lf += 1;
                }
                text.push(c);
            }
        }
        let crlf_dominant = crlf_at.len() > lf + cr;
        Self {
            text,
            crlf_at,
            crlf_dominant,
        }
    }

    /// The original offset of a normalised offset.
    fn original(&self, at: usize) -> usize {
        at + self.crlf_at.partition_point(|&p| p < at)
    }
}

/// An edit made in memory (T2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    /// The new text.
    pub text: String,
    /// The byte ranges in the new text that were inserted, in order.
    pub inserted: Vec<(usize, usize)>,
    /// How many occurrences were replaced.
    pub count: usize,
    /// Lines added and removed, for the display line.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
}

/// Replaces `old` with `new` in `original` (T2): matching ignores line-ending differences, lines outside the replaced text keep their own endings, and the new text takes the file's dominant ending.
/// # Errors
/// [`EditError`] for no match or an ambiguous one.
pub fn apply_edit(
    original: &str,
    old: &str,
    new: &str,
    replace_all: bool,
) -> Result<Edited, EditError> {
    let old = normalize(old);
    if old.is_empty() {
        return Err(EditError::EmptyOld);
    }
    let new = normalize(new);
    let file = Normalized::new(original);
    let matches: Vec<usize> = file.text.match_indices(&old).map(|(i, _)| i).collect();
    match matches.len() {
        0 => return Err(EditError::NotFound),
        1 => {}
        n if !replace_all => return Err(EditError::Ambiguous(n)),
        _ => {}
    }
    let insert = if file.crlf_dominant {
        new.replace('\n', "\r\n")
    } else {
        new.clone()
    };
    let mut text = String::with_capacity(original.len() + insert.len() * matches.len());
    let mut inserted = Vec::with_capacity(matches.len());
    let mut prev = 0;
    for &start in &matches {
        let from = file.original(start);
        let to = file.original(start + old.len());
        text.push_str(&original[prev..from]);
        let at = text.len();
        text.push_str(&insert);
        inserted.push((at, text.len()));
        prev = to;
    }
    text.push_str(&original[prev..]);
    Ok(Edited {
        text,
        inserted,
        count: matches.len(),
        added: line_count(&new) * matches.len(),
        removed: line_count(&old) * matches.len(),
    })
}

/// The edited lines with up to [`CONTEXT_LINES`] of context on each side, numbered as `read_file` numbers them (T2, P1.4 H25).
#[must_use]
pub fn snippet(edited: &Edited) -> String {
    let text = &edited.text;
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .filter(|&s| s < text.len() || s == 0)
        .collect();
    let total = if text.is_empty() { 0 } else { starts.len() };
    if total == 0 {
        return "(the file is now empty)\n".to_owned();
    }
    let line_of = |at: usize| starts.partition_point(|&s| s <= at).max(1);
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for &(from, to) in &edited.inserted {
        let first = line_of(from.min(text.len().saturating_sub(1)));
        let last = if to > from { line_of(to - 1) } else { first };
        let lo = first.saturating_sub(CONTEXT_LINES).max(1);
        let hi = (last + CONTEXT_LINES).min(total);
        match ranges.last_mut() {
            Some(r) if lo <= r.1 + 1 => r.1 = r.1.max(hi),
            _ => ranges.push((lo, hi)),
        }
    }
    let mut out = String::new();
    for (i, (lo, hi)) in ranges.iter().enumerate() {
        if i > 0 {
            out.push_str("…\n");
        }
        for n in *lo..=*hi {
            let start = starts[n - 1];
            let end = starts.get(n).copied().unwrap_or(text.len());
            let raw = &text[start..end];
            let raw = raw.strip_suffix('\n').unwrap_or(raw);
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            let (head, cut) = cut_chars(line, read_file::MAX_LINE_CHARS);
            if cut {
                let _ = writeln!(
                    out,
                    "{n}\t{head} … [line cut at {} characters]",
                    thousands(read_file::MAX_LINE_CHARS as u64)
                );
            } else {
                let _ = writeln!(out, "{n}\t{head}");
            }
            if out.len() > super::text::BODY_BYTES {
                out.push_str("(snippet cut: read the file to see the rest)\n");
                return out;
            }
        }
    }
    out
}

/// Runs `edit_file` on the judged final path (T2, T6, T7). Blocking.
#[must_use]
pub fn run(target: &Target<'_>, args: &EditFileArgs) -> FileRun {
    let shown = target.display.clone();
    let fail = |text: String| FileRun::error(text, format!("edit {shown}: failed"));
    if let Err(e) = check_args(args) {
        return fail(e.to_string());
    }
    let opened = match files::open_existing(target) {
        Ok(o) => o,
        Err(e) => return fail(e),
    };
    let size = opened.file.metadata().map_or(0, |m| m.len());
    if size > MAX_FILE_BYTES {
        return fail(format!(
            "the file is {} bytes, over edit_file's limit of 10 MiB",
            thousands(size)
        ));
    }
    let mut bytes = Vec::new();
    let mut file = opened.file;
    if let Err(e) = (&mut file).take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes) {
        return fail(super::read_error(&e));
    }
    drop(file);
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return fail("the file is over edit_file's limit of 10 MiB".to_owned());
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return fail(
            "this file is UTF-16 text; edit_file only edits UTF-8 files (write_file can replace it whole)"
                .to_owned(),
        );
    }
    let sniff = &bytes[..bytes.len().min(super::decode::BINARY_SNIFF_BYTES)];
    if sniff.contains(&0) {
        return fail(
            "refused: this looks like a binary file (it has a NUL byte in its first 8 KB)"
                .to_owned(),
        );
    }
    let (bom, body) = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
        Some(rest) => (true, rest),
        None => (false, bytes.as_slice()),
    };
    let Ok(text) = std::str::from_utf8(body) else {
        return fail("the file is not valid UTF-8; edit_file only edits UTF-8 text".to_owned());
    };
    let edited = match apply_edit(
        text,
        &args.old_string,
        &args.new_string,
        args.replace_all.unwrap_or(false),
    ) {
        Ok(e) => e,
        Err(e) => return fail(e.to_string()),
    };
    let mut out = Vec::with_capacity(edited.text.len() + 3);
    if bom {
        out.extend_from_slice(b"\xEF\xBB\xBF");
    }
    out.extend_from_slice(edited.text.as_bytes());
    let before = files::sha256_hex(&bytes);
    match files::replace(target, &out) {
        Ok(()) => {}
        Err(WriteError::Message(m)) => return fail(m),
    }
    let mut model = format!(
        "Edited {shown}: replaced {}.\n",
        plural(
            super::text::to_u64(edited.count),
            "occurrence",
            "occurrences"
        )
    );
    model.push_str(&snippet(&edited));
    let display = format!(
        "edited {shown} (+{} \u{2212}{} lines)",
        edited.added, edited.removed
    );
    FileRun {
        run: ToolRun::ok(model.clone(), model, display),
        log: files::log_fields(target, out.len(), Some(&before), &out),
    }
}
