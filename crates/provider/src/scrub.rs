//! The recorder's scrubber and refusal check (F2, V23), as pure functions.
//!
//! Before a fixture is saved, every account identifier is replaced with one
//! fixed placeholder of the same shape:
//!
//! | What | Placeholder |
//! | --- | --- |
//! | the key, literal or with any mix of percent-encoded and JSON-escaped bytes | `REDACTED_API_KEY` |
//! | `projects/<number>` | `projects/000000000000` |
//! | a `project_number` or `projectNumber` value | `0` |
//! | an email address | `redacted@example.invalid` |
//! | a `consumer` value (error metadata) | `projects/000000000000` |
//!
//! Quota metric and quota id names are kept (Fable, 29 Nov). The recorder
//! refuses to save a file that still holds the key ([`contains_key`]).

/// The key's placeholder.
pub const KEY_PLACEHOLDER: &str = "REDACTED_API_KEY";
/// The placeholder for project paths and consumer ids.
pub const PROJECT_PLACEHOLDER: &str = "projects/000000000000";
/// The digits of the project placeholder.
pub const PROJECT_DIGITS_PLACEHOLDER: &str = "000000000000";
/// The placeholder for project numbers.
pub const PROJECT_NUMBER_PLACEHOLDER: &str = "0";
/// The placeholder for email addresses.
pub const EMAIL_PLACEHOLDER: &str = "redacted@example.invalid";

/// Whether the key, with each of its bytes in any form the matcher accepts,
/// starts at byte `start` of `text`; the end of the longest such match. A
/// key byte may appear literally, percent-encoded (`%2D`, either case), as a
/// JSON `\u` escape (`\u002d`, either case), or as its short JSON escape
/// (`\/`, `\"`, `\\`), in any mix (V23).
fn match_key_at(text: &[u8], start: usize, key: &[u8]) -> Option<usize> {
    let mut positions = vec![start];
    for &b in key {
        let mut next = Vec::new();
        for &i in &positions {
            for end in byte_forms_at(text, i, b) {
                if !next.contains(&end) {
                    next.push(end);
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        positions = next;
    }
    positions.into_iter().max()
}

/// The ends of every form of byte `b` that starts at `text[i]`.
fn byte_forms_at(text: &[u8], i: usize, b: u8) -> Vec<usize> {
    let mut ends = Vec::new();
    let Some(&c) = text.get(i) else { return ends };
    if c == b {
        ends.push(i + 1);
    }
    if c == b'%' && hex_value(text.get(i + 1..i + 3)) == Some(u32::from(b)) {
        ends.push(i + 3);
    }
    if c == b'\\' {
        if text.get(i + 1) == Some(&b'u') && hex_value(text.get(i + 2..i + 6)) == Some(u32::from(b))
        {
            ends.push(i + 6);
        }
        if matches!(b, b'/' | b'"' | b'\\') && text.get(i + 1) == Some(&b) {
            ends.push(i + 2);
        }
    }
    ends
}

/// The value of a run of hex digits, if every byte is one.
fn hex_value(digits: Option<&[u8]>) -> Option<u32> {
    let digits = digits?;
    let mut value = 0u32;
    for d in digits {
        value = value * 16 + char::from(*d).to_digit(16)?;
    }
    Some(value)
}

/// Every place the key appears in `text`, in any mix of the forms
/// [`match_key_at`] accepts, as non-overlapping byte ranges, leftmost first.
/// Empty for an empty key.
#[must_use]
pub fn key_ranges(text: &str, key: &str) -> Vec<(usize, usize)> {
    let (bytes, key) = (text.as_bytes(), key.as_bytes());
    let mut ranges = Vec::new();
    if key.is_empty() {
        return ranges;
    }
    let mut pos = 0;
    while pos < bytes.len() {
        if text.is_char_boundary(pos)
            && let Some(end) = match_key_at(bytes, pos, key)
            && text.is_char_boundary(end)
        {
            ranges.push((pos, end));
            pos = end;
        } else {
            pos += 1;
        }
    }
    ranges
}

/// Replaces every appearance of the key ([`key_ranges`]) with
/// `replacement`.
#[must_use]
pub fn replace_key(text: &str, key: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end) in key_ranges(text, key) {
        out.push_str(&text[last..start]);
        out.push_str(replacement);
        last = end;
    }
    out.push_str(&text[last..]);
    out
}

/// The refusal check (F2): whether `text` still holds the key, literally or
/// with any of its bytes encoded ([`key_ranges`]).
#[must_use]
pub fn contains_key(text: &str, key: &str) -> bool {
    !key_ranges(text, key).is_empty()
}
/// Scrubs one text (V23). See the module docs for what is replaced.
#[must_use]
pub fn scrub(text: &str, key: &str) -> String {
    scrub_chunks(&[text.to_owned()], key).concat()
}

/// Scrubs a body stored as chunks (V22, V23). The chunks are scrubbed as
/// one text, so an identifier split across two chunks is still caught; the
/// chunk boundaries are kept, except that a replacement spanning a boundary
/// goes wholly into the earlier chunk. Chunks left empty are dropped.
#[must_use]
pub fn scrub_chunks(chunks: &[String], key: &str) -> Vec<String> {
    let mut doc = Doc::new(chunks);
    let keys: Vec<Span> = key_ranges(&doc.text, key)
        .into_iter()
        .map(|(start, end)| (start, end, KEY_PLACEHOLDER))
        .collect();
    doc.apply(&keys);
    doc.apply(&field_spans(&doc.text, &["consumer"], PROJECT_PLACEHOLDER));
    doc.apply(&field_spans(
        &doc.text,
        &["project_number", "projectNumber"],
        PROJECT_NUMBER_PLACEHOLDER,
    ));
    doc.apply(&project_spans(&doc.text));
    doc.apply(&email_spans(&doc.text));
    doc.chunks()
}

/// A replacement: the byte range it replaces and the text it puts there.
type Span = (usize, usize, &'static str);

/// A text with chunk boundaries that follow its edits.
struct Doc {
    text: String,
    /// The end offset of each chunk.
    ends: Vec<usize>,
}

impl Doc {
    fn new(chunks: &[String]) -> Self {
        let mut text = String::new();
        let mut ends = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            text.push_str(chunk);
            ends.push(text.len());
        }
        Self { text, ends }
    }

    /// Applies sorted, non-overlapping spans.
    fn apply(&mut self, spans: &[Span]) {
        if spans.is_empty() {
            return;
        }
        let mut text = String::with_capacity(self.text.len());
        let mut last = 0;
        for (start, end, replacement) in spans {
            text.push_str(&self.text[last..*start]);
            text.push_str(replacement);
            last = *end;
        }
        text.push_str(&self.text[last..]);
        let map = |pos: usize| -> usize {
            // Shift by every span before `pos`; a boundary inside a span
            // moves to the end of its replacement.
            let mut shifted = pos;
            for (start, end, replacement) in spans {
                if *end <= pos {
                    shifted = shifted + replacement.len() - (end - start);
                } else if *start < pos {
                    shifted = shifted + replacement.len() + start - pos;
                    break;
                } else {
                    break;
                }
            }
            shifted
        };
        self.ends = self.ends.iter().map(|e| map(*e)).collect();
        self.text = text;
    }

    fn chunks(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut start = 0;
        for end in &self.ends {
            let end = (*end).max(start);
            if end > start {
                out.push(self.text[start..end].to_owned());
            }
            start = end;
        }
        if start < self.text.len() {
            out.push(self.text[start..].to_owned());
        }
        out
    }
}

const fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The values of the named fields, as they appear in JSON (`"name": "v"`,
/// `"name": 123`), in JSON-escaped JSON (`\"name\":\"v\"`) and in message
/// text (`name:v`, `name='v'`). The whole value is replaced.
fn field_spans(text: &str, names: &[&str], placeholder: &'static str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let next = names
            .iter()
            .filter_map(|name| text[pos..].find(name).map(|i| (pos + i, name.len())))
            .min_by_key(|(at, _)| *at);
        let Some((at, len)) = next else { break };
        pos = at + len;
        if at > 0 && is_word(bytes[at - 1]) {
            continue;
        }
        let mut i = at + len;
        if i < bytes.len() && is_word(bytes[i]) {
            continue;
        }
        // Closing quote of the name, possibly escaped.
        while i < bytes.len() && matches!(bytes[i], b'\\' | b'"' | b'\'') {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || !matches!(bytes[i], b':' | b'=') {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let (start, end) = if bytes.get(i) == Some(&b'\\') && bytes.get(i + 1) == Some(&b'"') {
            // A value inside JSON-escaped JSON: up to the next escape.
            let start = i + 2;
            (
                start,
                text[start..].find('\\').map_or(bytes.len(), |p| start + p),
            )
        } else if let Some(&quote @ (b'"' | b'\'')) = bytes.get(i) {
            let start = i + 1;
            let end = text[start..]
                .find(char::from(quote))
                .map_or(bytes.len(), |p| start + p);
            (start, end)
        } else {
            let start = i;
            let mut end = i;
            while end < bytes.len()
                && (is_word(bytes[end]) || matches!(bytes[end], b'-' | b'.' | b'/'))
            {
                end += 1;
            }
            (start, end)
        };
        if end > start && &text[start..end] != placeholder {
            spans.push((start, end, placeholder));
        }
        pos = pos.max(end);
    }
    spans
}

/// `projects/<digits>` with digits other than the placeholder's.
fn project_spans(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut pos = 0;
    while let Some(i) = text[pos..].find("projects/") {
        let start = pos + i + "projects/".len();
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end > start && &text[start..end] != PROJECT_DIGITS_PLACEHOLDER {
            spans.push((start, end, PROJECT_DIGITS_PLACEHOLDER));
        }
        pos = end.max(start);
    }
    spans
}

const fn is_local(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

const fn is_domain(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

/// Email addresses: a local part, `@`, and a domain with at least one dot
/// and a final label of two or more letters.
fn email_spans(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let mut spans: Vec<Span> = Vec::new();
    for (at, _) in text.match_indices('@') {
        if spans.last().is_some_and(|(_, end, _)| *end > at) {
            continue;
        }
        let mut start = at;
        while start > 0 && is_local(bytes[start - 1]) {
            start -= 1;
        }
        // An escape like `\n` before the address is not part of it.
        while start < at
            && start > 0
            && bytes[start - 1] == b'\\'
            && bytes[start].is_ascii_alphabetic()
        {
            start += 1;
        }
        let mut end = at + 1;
        while end < bytes.len() && is_domain(bytes[end]) {
            end += 1;
        }
        while end > at + 1 && matches!(bytes[end - 1], b'.' | b'-') {
            end -= 1;
        }
        if start == at || end == at + 1 {
            continue;
        }
        let domain = &text[at + 1..end];
        let Some((_, tld)) = domain.rsplit_once('.') else {
            continue;
        };
        if tld.len() < 2 || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
            continue;
        }
        if spans
            .last()
            .is_some_and(|(_, last_end, _)| *last_end > start)
        {
            continue;
        }
        if &text[start..end] != EMAIL_PLACEHOLDER {
            spans.push((start, end, EMAIL_PLACEHOLDER));
        }
    }
    spans
}
