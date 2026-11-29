//! The recorder's scrubber and refusal check (F2, V23), as pure functions.
//!
//! Before a fixture is saved, every account identifier is replaced with one
//! fixed placeholder of the same shape:
//!
//! | What | Placeholder |
//! | --- | --- |
//! | the key, literal, JSON-escaped or URL-encoded | `REDACTED_API_KEY` |
//! | `projects/<number>` | `projects/000000000000` |
//! | a `project_number` or `projectNumber` value | `0` |
//! | an email address | `redacted@example.invalid` |
//! | a `consumer` value (error metadata) | `projects/000000000000` |
//!
//! Quota metric and quota id names are kept (Fable, 29 Nov). The recorder
//! refuses to save a file that still holds the key ([`contains_key`]).

use std::fmt::Write as _;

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

/// Every form of the key the scrubber looks for: the literal key, its JSON
/// string escaping (with and without `\/`, and fully `\u`-escaped), and its
/// URL encoding (only reserved bytes encoded, and every byte encoded, each
/// in upper and lower case hex). Longest first; empty for an empty key.
#[must_use]
pub fn key_forms(key: &str) -> Vec<String> {
    if key.is_empty() {
        return Vec::new();
    }
    let mut forms = vec![key.to_owned()];
    if let Ok(json) = serde_json::to_string(key) {
        let inner = json[1..json.len() - 1].to_owned();
        forms.push(inner.replace('/', "\\/"));
        forms.push(inner);
    }
    for upper in [false, true] {
        let mut all_u = String::new();
        for unit in key.encode_utf16() {
            if upper {
                let _ = write!(all_u, "\\u{unit:04X}");
            } else {
                let _ = write!(all_u, "\\u{unit:04x}");
            }
        }
        forms.push(all_u);
        forms.push(percent_encode(key, upper, false));
        forms.push(percent_encode(key, upper, true));
    }
    forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
    forms.dedup();
    forms
}

fn percent_encode(text: &str, upper: bool, every_byte: bool) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if unreserved && !every_byte {
            out.push(char::from(byte));
        } else if upper {
            let _ = write!(out, "%{byte:02X}");
        } else {
            let _ = write!(out, "%{byte:02x}");
        }
    }
    out
}

/// The refusal check (F2): whether `text` still holds the key in any form
/// of [`key_forms`].
#[must_use]
pub fn contains_key(text: &str, key: &str) -> bool {
    key_forms(key)
        .iter()
        .any(|form| text.contains(form.as_str()))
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
    let forms = key_forms(key);
    doc.apply(&key_spans(&doc.text, &forms));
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

/// Every occurrence of any key form, leftmost first, longest form first at
/// the same position.
fn key_spans(text: &str, forms: &[String]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let found = forms
            .iter()
            .filter_map(|form| {
                text[pos..]
                    .find(form.as_str())
                    .map(|i| (pos + i, form.len()))
            })
            .min_by_key(|(at, len)| (*at, std::cmp::Reverse(*len)));
        let Some((at, len)) = found else { break };
        spans.push((at, at + len, KEY_PLACEHOLDER));
        pos = at + len;
    }
    spans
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
