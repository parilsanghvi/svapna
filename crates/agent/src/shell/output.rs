//! Output as it streams (O1 to O5): UTF-8 decoding, redaction, the log's bounded copy and the model's cleaned head and tail, never the whole output in memory.

use std::ops::Range;

use aho_corasick::AhoCorasick;
use svapna_protocol::GateOutput;

use super::env::Redaction;
use crate::tools::text::thousands;

/// Above this many characters the model gets a head and a tail (O2).
pub const MODEL_MAX_CHARS: usize = 30_000;
/// Above this many bytes the model gets a head and a tail (O2).
pub const MODEL_MAX_BYTES: usize = 56_000;
/// The most characters in each of the model's head and tail (O2).
pub const MODEL_PART_CHARS: usize = 15_000;
/// The most bytes in each of the model's head and tail (O2).
pub const MODEL_PART_BYTES: usize = 28_000;
/// Above this many characters the agent gets a head and a tail of a check's output (O3 gate F2).
pub const CHECK_MAX_CHARS: usize = 8_000;
/// The most characters in each of that head and tail (O3 gate F2).
pub const CHECK_PART_CHARS: usize = 4_000;
/// The log copy's bound (O3, P1.4 H32).
pub const LOG_MAX_BYTES: usize = 1024 * 1024;
/// The log copy's head and tail when the output is over its bound (O3).
pub const LOG_PART_BYTES: usize = 512 * 1024;

/// What the model reads for empty output (O2).
pub const NO_OUTPUT: &str = "(no output)";
/// The most lines of a failing check's output its card shows (UI-2 GC4).
const END_LINES: usize = 20;
/// The most characters of those lines.
const END_CHARS: usize = 2_000;

/// How much of the stream the model copy's tail buffer keeps, so a carriage return can take back a line and still leave a full tail.
const TAIL_KEEP_BYTES: usize = 2 * MODEL_PART_BYTES;

/// Decodes UTF-8 across reads; invalid bytes become U+FFFD (O1).
#[derive(Debug, Default)]
struct Utf8Stream {
    pending: Vec<u8>,
    lossy: bool,
}

impl Utf8Stream {
    fn push(&mut self, bytes: &[u8], out: &mut String) {
        self.pending.extend_from_slice(bytes);
        let mut rest: &[u8] = &self.pending;
        let mut consumed = 0;
        loop {
            match std::str::from_utf8(rest) {
                Ok(s) => {
                    out.push_str(s);
                    consumed += rest.len();
                    break;
                }
                Err(e) => {
                    let good = e.valid_up_to();
                    out.push_str(std::str::from_utf8(&rest[..good]).unwrap_or_default());
                    let Some(bad) = e.error_len() else {
                        consumed += good;
                        break;
                    };
                    out.push(char::REPLACEMENT_CHARACTER);
                    self.lossy = true;
                    consumed += good + bad;
                    rest = &rest[good + bad..];
                }
            }
        }
        self.pending.drain(..consumed);
    }

    fn finish(&mut self, out: &mut String) {
        if !self.pending.is_empty() {
            out.push(char::REPLACEMENT_CHARACTER);
            self.lossy = true;
            self.pending.clear();
        }
    }
}

/// Above this much held-back text, a covered run that is still growing is marked and released in parts, so memory stays bounded (O5).
const CARRY_LIMIT: usize = 64 * 1024;

/// One maximal stretch of text covered by matches, and the value its marker names.
#[derive(Debug, Clone, Copy)]
struct Run {
    start: usize,
    end: usize,
    pattern: usize,
}

/// The redaction list applied as a stream in one pass (O4): every occurrence of every value, overlaps included, is found; each run of overlapping matches becomes one marker, named after the longest value matched in it (the first in list order on a tie).
#[derive(Debug)]
pub(crate) struct Redactor {
    finder: Option<AhoCorasick>,
    placeholders: Vec<String>,
    lens: Vec<usize>,
    longest: usize,
    carry: String,
    continued: Option<(usize, usize)>,
}

impl Redactor {
    pub(crate) fn new(list: &[Redaction]) -> Self {
        let values: Vec<&str> = list.iter().map(|r| r.value.as_str()).collect();
        let finder = if values.is_empty() {
            None
        } else {
            AhoCorasick::new(&values).ok()
        };
        Self {
            finder,
            placeholders: list.iter().map(|r| r.placeholder.clone()).collect(),
            lens: values.iter().map(|v| v.len()).collect(),
            longest: values.iter().map(|v| v.len()).max().unwrap_or(0),
            carry: String::new(),
            continued: None,
        }
    }

    fn push(&mut self, text: &str) -> String {
        self.carry.push_str(text);
        self.flush(false)
    }

    fn finish(&mut self) -> String {
        self.flush(true)
    }

    /// Whether pattern `a` names a run better than pattern `b`: longer, or as long and earlier in the list.
    fn better(&self, a: usize, b: usize) -> bool {
        self.lens[a] > self.lens[b] || (self.lens[a] == self.lens[b] && a < b)
    }

    /// The runs of overlapping matches in the held-back text, in order; touching matches stay separate runs.
    fn runs(&self, finder: &AhoCorasick) -> Vec<Run> {
        let mut found: Vec<Run> = finder
            .find_overlapping_iter(self.carry.as_str())
            .map(|m| Run {
                start: m.start(),
                end: m.end(),
                pattern: m.pattern().as_usize(),
            })
            .collect();
        if let Some((end, pattern)) = self.continued {
            found.push(Run {
                start: 0,
                end,
                pattern,
            });
        }
        joined(found, |a, b| self.better(a, b))
    }

    /// Releases the held-back text that no later read can change; all of it when `all`.
    fn flush(&mut self, all: bool) -> String {
        let Some(finder) = self.finder.clone() else {
            return std::mem::take(&mut self.carry);
        };
        let runs = self.runs(&finder);
        let len = self.carry.len();
        let mut cut = if all {
            len
        } else {
            let mut b = len.saturating_sub(self.longest.saturating_sub(1));
            while !self.carry.is_char_boundary(b) {
                b -= 1;
            }
            b
        };
        let mut split: Option<Run> = None;
        if !all && let Some(r) = runs.iter().find(|r| r.start < cut && r.end >= cut) {
            if r.start > 0 || len <= CARRY_LIMIT {
                cut = r.start;
            } else {
                split = Some(*r);
            }
        }
        if cut == 0 {
            return String::new();
        }
        let mut out = String::with_capacity(cut);
        let mut pos = 0;
        for r in runs.iter().take_while(|r| r.start < cut) {
            out.push_str(&self.carry[pos..r.start]);
            if !(r.start == 0 && self.continued.is_some()) {
                out.push_str(&self.placeholders[r.pattern]);
            }
            pos = r.end.min(cut);
        }
        out.push_str(&self.carry[pos..cut]);
        self.carry.drain(..cut);
        self.continued = split.map(|r| (r.end - cut, r.pattern));
        out
    }
}

/// Finds what the redaction list would hide in whole texts (V2.5 D4 IN8).
#[derive(Debug, Clone)]
pub struct Hides {
    finder: AhoCorasick,
    /// Each value's length and marker.
    values: Vec<(usize, String)>,
}

impl Hides {
    /// For these names and values; none when they can't be searched for, and then no text may be sent.
    #[must_use]
    pub fn new(values: &[(String, String)]) -> Option<Self> {
        let finder = AhoCorasick::new(values.iter().map(|(_, value)| value)).ok()?;
        let marked = |(name, value): &(String, String)| (value.len(), format!("[redacted:{name}]"));
        let values = values.iter().map(marked).collect();
        Some(Self { finder, values })
    }

    /// Where a value stands in `text`, and the marker for it, in order and apart.
    #[must_use]
    pub fn find(&self, text: &str) -> Vec<(Range<usize>, String)> {
        let found = self.finder.find_overlapping_iter(text).map(|one| Run {
            start: one.start(),
            end: one.end(),
            pattern: one.pattern().as_usize(),
        });
        let len = |pattern: usize| self.values[pattern].0;
        let better = |a, b| len(a) > len(b) || (len(a) == len(b) && a < b);
        let runs = joined(found.collect(), better).into_iter();
        let marked = runs.map(|run| (run.start..run.end, self.values[run.pattern].1.clone()));
        marked.collect()
    }
}

/// The runs of overlapping matches, in order; touching ones stay apart, and the `better` pattern names a run.
fn joined(mut found: Vec<Run>, better: impl Fn(usize, usize) -> bool) -> Vec<Run> {
    found.sort_unstable_by_key(|r| r.start);
    let mut runs: Vec<Run> = Vec::new();
    for m in found {
        match runs.last_mut() {
            Some(last) if m.start < last.end => {
                last.end = last.end.max(m.end);
                if better(m.pattern, last.pattern) {
                    last.pattern = m.pattern;
                }
            }
            _ => runs.push(m),
        }
    }
    runs
}

/// Redacts a whole text at once, by the same one-pass rule (O4's second pass).
pub(crate) fn redact_all(list: &[Redaction], text: &str) -> String {
    let mut r = Redactor::new(list);
    let mut out = r.push(text);
    out.push_str(&r.finish());
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Escape {
    None,
    Esc,
    Csi,
    Osc,
    OscEsc,
}

/// Removes CSI, OSC and two-character `ESC` sequences as text streams through (O2).
#[derive(Debug)]
struct AnsiStrip {
    state: Escape,
}

impl AnsiStrip {
    fn push(&mut self, text: &str, out: &mut String) {
        for c in text.chars() {
            self.step(c, out);
        }
    }

    fn step(&mut self, c: char, out: &mut String) {
        match self.state {
            Escape::None => {
                if c == '\u{1b}' {
                    self.state = Escape::Esc;
                } else {
                    out.push(c);
                }
            }
            Escape::Esc => match c {
                '[' => self.state = Escape::Csi,
                ']' => self.state = Escape::Osc,
                '\u{1b}' => {}
                ' '..='~' => self.state = Escape::None,
                _ => {
                    self.state = Escape::None;
                    out.push(c);
                }
            },
            Escape::Csi => match c {
                '0'..='?' | ' '..='/' => {}
                '@'..='~' => self.state = Escape::None,
                _ => {
                    self.state = Escape::None;
                    self.step(c, out);
                }
            },
            Escape::Osc => match c {
                '\u{7}' => self.state = Escape::None,
                '\u{1b}' => self.state = Escape::OscEsc,
                _ => {}
            },
            Escape::OscEsc => {
                if c == '\\' {
                    self.state = Escape::None;
                } else {
                    self.state = Escape::Esc;
                    self.step(c, out);
                }
            }
        }
    }
}

/// The model's copy: CR LF as a line end, a bare carriage return taking back its line, then the head and tail of the cleaned text (O2, O5).
#[derive(Debug, Default)]
struct ModelCopy {
    prefix: String,
    prefix_chars: usize,
    tail: String,
    total_bytes: usize,
    total_chars: usize,
    line_bytes: usize,
    line_chars: usize,
    pending_cr: bool,
    /// The kept text's end and where it stood, once only white space was left of the tail (UI-2 GC4).
    before_blank: Option<(String, usize)>,
}

impl ModelCopy {
    fn push(&mut self, text: &str) {
        let mut rest = text;
        while !rest.is_empty() {
            if self.pending_cr {
                if let Some(after) = rest.strip_prefix('\n') {
                    self.pending_cr = false;
                    self.append("\n");
                    self.line_bytes = 0;
                    self.line_chars = 0;
                    rest = after;
                    continue;
                }
                if let Some(after) = rest.strip_prefix('\r') {
                    rest = after;
                    continue;
                }
                self.pending_cr = false;
                self.take_back_line();
            }
            let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
            if end > 0 {
                self.append(&rest[..end]);
            }
            rest = &rest[end..];
            if let Some(after) = rest.strip_prefix('\n') {
                self.append("\n");
                self.line_bytes = 0;
                self.line_chars = 0;
                rest = after;
            } else if let Some(after) = rest.strip_prefix('\r') {
                self.pending_cr = true;
                rest = after;
            }
        }
    }

    fn append(&mut self, s: &str) {
        let chars = s.chars().count();
        if self.prefix.len() == self.total_bytes {
            let (end, end_chars) = if self.prefix.len() + s.len() <= MODEL_MAX_BYTES
                && self.prefix_chars + chars <= MODEL_MAX_CHARS
            {
                (s.len(), chars)
            } else {
                cut_front(
                    s,
                    MODEL_MAX_CHARS.saturating_sub(self.prefix_chars),
                    MODEL_MAX_BYTES.saturating_sub(self.prefix.len()),
                )
            };
            self.prefix.push_str(&s[..end]);
            self.prefix_chars += end_chars;
        }
        self.tail.push_str(s);
        if self.tail.len() > 2 * TAIL_KEEP_BYTES {
            let mut from = self.tail.len() - TAIL_KEEP_BYTES;
            while !self.tail.is_char_boundary(from) {
                from += 1;
            }
            if self.tail[from..].trim_end().is_empty() {
                let text = self.tail.trim_end();
                if !text.is_empty() {
                    let stood = self.total_bytes + s.len() - (self.tail.len() - text.len());
                    self.before_blank = Some((text.to_owned(), stood));
                }
            } else {
                self.before_blank = None;
            }
            self.tail.drain(..from);
        }
        self.total_bytes += s.len();
        self.total_chars += chars;
        self.line_bytes += s.len();
        self.line_chars += chars;
    }

    fn take_back_line(&mut self) {
        let start = self.total_bytes - self.line_bytes;
        if self.prefix.len() > start {
            self.prefix_chars -= self.prefix[start..].chars().count();
            self.prefix.truncate(start);
        }
        let cut = self.line_bytes.min(self.tail.len());
        let keep = self.tail.len() - cut;
        self.tail.truncate(keep);
        if let Some((text, stood)) = &mut self.before_blank
            && *stood > start
        {
            text.truncate(text.len().saturating_sub(*stood - start));
            *stood = start;
        }
        self.total_bytes = start;
        self.total_chars -= self.line_chars;
        self.line_bytes = 0;
        self.line_chars = 0;
    }

    /// A check's copy: redacted once more before its own cut (O3 gate F2).
    fn finish_check(self, list: &[Redaction]) -> (String, Option<GateOutput>) {
        if self.total_bytes == 0 {
            return (NO_OUTPUT.to_owned(), None);
        }
        let whole = self.prefix.len() == self.total_bytes;
        let prefix = redact_all(list, &self.prefix);
        let tail = if whole {
            prefix.clone()
        } else {
            redact_all(list, &self.tail)
        };
        let end = end_of(&tail, whole || self.tail.len() == self.total_bytes).or_else(|| {
            let (text, stood) = self.before_blank.as_ref()?;
            end_of(&redact_all(list, text), text.len() == *stood)
        });
        let total = if whole {
            prefix.chars().count()
        } else {
            self.total_chars
        };
        if whole && total <= CHECK_MAX_CHARS {
            return (prefix, end);
        }
        let (head_end, head_chars) = cut_front(&prefix, CHECK_PART_CHARS, usize::MAX);
        let (tail_start, tail_chars) = cut_back(&tail, CHECK_PART_CHARS, usize::MAX);
        let model = join_cut(
            &prefix[..head_end],
            total.saturating_sub(head_chars).saturating_sub(tail_chars),
            &tail[tail_start..],
        );
        (model, end)
    }

    fn finish(self) -> String {
        if self.total_bytes == 0 {
            return NO_OUTPUT.to_owned();
        }
        if self.total_chars <= MODEL_MAX_CHARS && self.total_bytes <= MODEL_MAX_BYTES {
            return self.prefix;
        }
        let (head_end, head_chars) = cut_front(&self.prefix, MODEL_PART_CHARS, MODEL_PART_BYTES);
        let (tail_start, tail_chars) = cut_back(&self.tail, MODEL_PART_CHARS, MODEL_PART_BYTES);
        let left_out = self
            .total_chars
            .saturating_sub(head_chars)
            .saturating_sub(tail_chars);
        join_cut(&self.prefix[..head_end], left_out, &self.tail[tail_start..])
    }
}

/// The last lines of a check's redacted output; `whole` is false when `tail` is itself only its end (UI-2 GC4).
fn end_of(tail: &str, whole: bool) -> Option<GateOutput> {
    let text = tail.trim_end();
    if text.is_empty() {
        return None;
    }
    let lines_from = text
        .rmatch_indices('\n')
        .nth(END_LINES - 1)
        .map_or(0, |(i, _)| i + 1);
    let (chars_from, _) = cut_back(&text[lines_from..], END_CHARS, usize::MAX);
    let from = lines_from + chars_from;
    Some(GateOutput {
        text: text[from..].to_owned(),
        cut: (from > 0 || !whole).then_some(true),
    })
}

fn join_cut(head: &str, left_out: usize, tail: &str) -> String {
    let mut out = String::with_capacity(head.len() + tail.len() + 200);
    out.push_str(head);
    if !head.is_empty() && !head.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&cut_marker(left_out));
    out.push('\n');
    out.push_str(tail);
    out
}

/// The line between the model copy's head and tail (O2).
#[must_use]
pub fn cut_marker(left_out: usize) -> String {
    format!(
        "[… {} characters left out. To see them, run the command again with a filter (grep, head, tail) or write its output to a file in the workspace and read that …]",
        thousands(crate::tools::text::to_u64(left_out))
    )
}

/// The byte end and character count of the longest start of `s` within both limits.
fn cut_front(s: &str, max_chars: usize, max_bytes: usize) -> (usize, usize) {
    let mut end = 0;
    let mut chars = 0;
    for (i, c) in s.char_indices() {
        if chars == max_chars || i + c.len_utf8() > max_bytes {
            break;
        }
        end = i + c.len_utf8();
        chars += 1;
    }
    (end, chars)
}

/// The byte start and character count of the longest end of `s` within both limits.
fn cut_back(s: &str, max_chars: usize, max_bytes: usize) -> (usize, usize) {
    let mut start = s.len();
    let mut chars = 0;
    for (i, _) in s.char_indices().rev() {
        if chars == max_chars || s.len() - i > max_bytes {
            break;
        }
        start = i;
        chars += 1;
    }
    (start, chars)
}

/// The log's copy: the output redacted and otherwise raw, its first and last 512 KB once it passes 1 MB (O3).
#[derive(Debug, Default)]
struct LogCopy {
    prefix: String,
    tail: String,
    total_bytes: usize,
}

impl LogCopy {
    fn push(&mut self, s: &str) {
        if self.prefix.len() < LOG_MAX_BYTES {
            let room = LOG_MAX_BYTES - self.prefix.len();
            let mut take = room.min(s.len());
            while !s.is_char_boundary(take) {
                take -= 1;
            }
            self.prefix.push_str(&s[..take]);
        }
        self.tail.push_str(s);
        if self.tail.len() > 2 * LOG_PART_BYTES {
            let mut from = self.tail.len() - LOG_PART_BYTES;
            while !self.tail.is_char_boundary(from) {
                from += 1;
            }
            self.tail.drain(..from);
        }
        self.total_bytes += s.len();
    }

    fn finish(self) -> String {
        if self.total_bytes <= LOG_MAX_BYTES && self.prefix.len() == self.total_bytes {
            return self.prefix;
        }
        let mut head_end = LOG_PART_BYTES.min(self.prefix.len());
        while !self.prefix.is_char_boundary(head_end) {
            head_end -= 1;
        }
        let mut tail_start = self.tail.len().saturating_sub(LOG_PART_BYTES);
        while !self.tail.is_char_boundary(tail_start) {
            tail_start += 1;
        }
        let head = &self.prefix[..head_end];
        let tail = &self.tail[tail_start..];
        let left_out = self.total_bytes - head.len() - tail.len();
        format!(
            "{head}\n[… {} bytes left out; the log keeps the first and last 512 KB of the output …]\n{tail}",
            thousands(crate::tools::text::to_u64(left_out))
        )
    }
}

/// The whole output pipeline for one command.
#[derive(Debug)]
pub(crate) struct OutputSink {
    decoder: Utf8Stream,
    raw_redactor: Redactor,
    log: LogCopy,
    ansi: AnsiStrip,
    clean_redactor: Redactor,
    model: ModelCopy,
    list: Vec<Redaction>,
}

/// The two copies of a command's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Copies {
    /// The cleaned, cut copy for the model, `(no output)` when empty.
    pub(crate) model: String,
    /// The redacted, bounded copy for the log.
    pub(crate) log: String,
    /// Whether invalid UTF-8 was replaced.
    pub(crate) lossy: bool,
    /// A check's last lines for its card, `None` when it printed nothing visible or for any other command (UI-2 GC4).
    pub(crate) end: Option<GateOutput>,
}

impl OutputSink {
    pub(crate) fn new(list: &[Redaction]) -> Self {
        Self {
            decoder: Utf8Stream::default(),
            raw_redactor: Redactor::new(list),
            log: LogCopy::default(),
            ansi: AnsiStrip {
                state: Escape::None,
            },
            clean_redactor: Redactor::new(list),
            model: ModelCopy::default(),
            list: list.to_vec(),
        }
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) {
        let mut text = String::with_capacity(bytes.len());
        self.decoder.push(bytes, &mut text);
        let redacted = self.raw_redactor.push(&text);
        self.flow(&redacted);
    }

    fn flow(&mut self, redacted: &str) {
        self.log.push(redacted);
        let mut clean = String::with_capacity(redacted.len());
        self.ansi.push(redacted, &mut clean);
        let clean = self.clean_redactor.push(&clean);
        self.model.push(&clean);
    }

    pub(crate) fn finish(mut self) -> Copies {
        self.drain();
        let model = redact_all(&self.list, &self.model.finish());
        Copies {
            model,
            log: self.log.finish(),
            lossy: self.decoder.lossy,
            end: None,
        }
    }

    /// As [`OutputSink::finish`], with a check's shorter model copy (O3 gate F2).
    pub(crate) fn finish_check(mut self) -> Copies {
        self.drain();
        let (model, end) = self.model.finish_check(&self.list);
        Copies {
            model,
            log: self.log.finish(),
            lossy: self.decoder.lossy,
            end,
        }
    }

    fn drain(&mut self) {
        let mut text = String::new();
        self.decoder.finish(&mut text);
        let mut redacted = self.raw_redactor.push(&text);
        redacted.push_str(&self.raw_redactor.finish());
        self.flow(&redacted);
        let tail = self.clean_redactor.finish();
        self.model.push(&tail);
    }
}
