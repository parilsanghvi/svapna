//! What counts as a find (b2 FC2, Q3), the same rule as the window's `model/finds.ts`: letter case folded character by character, finds never overlap, and the text is the one the window shows.

use std::borrow::Cow;
use std::fmt::Write as _;

use svapna_protocol::TextRange;

/// The most characters a line of a search has (SE4).
const LINE_CHARS: usize = 200;
/// How many of them stand before the first find.
const BEFORE_CHARS: usize = 60;

/// One character made small on its own; one that would become several stays as it is.
pub fn fold(c: char) -> char {
    let mut small = c.to_lowercase();
    match (small.next(), small.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

pub fn folded(text: &str) -> String {
    text.chars().map(fold).collect()
}

/// How often `text` holds `query`, which is already folded.
pub fn count(text: &str, query: &str) -> u64 {
    let found = folded(text).matches(query).count();
    u64::try_from(found).unwrap_or(u64::MAX)
}

/// Whether the window shows `c` as `<U+XXXX>`: the characters of `model/escape.ts`, for text of several lines.
pub const fn is_escaped(c: char) -> bool {
    matches!(
        c as u32,
        0x0..=0x8
            | 0xb..=0x1f
            | 0x7f..=0xa0
            | 0xad
            | 0x34f
            | 0x600..=0x605
            | 0x61c
            | 0x6dd
            | 0x70f
            | 0x890..=0x891
            | 0x8e2
            | 0x115f..=0x1160
            | 0x1680
            | 0x17b4..=0x17b5
            | 0x180b..=0x180f
            | 0x2000..=0x200f
            | 0x2028..=0x202f
            | 0x205f..=0x206f
            | 0x3000
            | 0x3164
            | 0xfe00..=0xfe0f
            | 0xfeff
            | 0xffa0
            | 0xfff0..=0xfffb
            | 0x110bd
            | 0x110cd
            | 0x13430..=0x1343f
            | 0x1bca0..=0x1bca3
            | 0x1d173..=0x1d17a
            | 0xe0000..=0xe0fff
    )
}

/// `text` as the window shows it.
pub fn shown(text: &str) -> Cow<'_, str> {
    if !text.chars().any(is_escaped) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_escaped(c) {
            let _ = write!(out, "<U+{:04X}>", c as u32);
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// Every place of `word` in `text`, both folded, as positions of characters.
fn places(text: &[char], word: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while !word.is_empty() && at + word.len() <= text.len() {
        if text[at..].starts_with(word) {
            found.push((at, at + word.len()));
            at += word.len();
        } else {
            at += 1;
        }
    }
    found
}

/// The words of a search, folded, each once; `None` for none or for more than `most`.
pub fn words(query: &str, most: usize) -> Option<Vec<String>> {
    let all: Vec<String> = query.split_whitespace().map(folded).collect();
    if all.is_empty() || all.len() > most {
        return None;
    }
    let mut once: Vec<String> = Vec::new();
    for word in all {
        if !once.contains(&word) {
            once.push(word);
        }
    }
    Some(once)
}

/// Whether `text` holds every one of the folded `words`.
pub fn holds_all(text: &str, words: &[String]) -> bool {
    let text = folded(text);
    words.iter().all(|word| text.contains(word.as_str()))
}

/// The part of `text` round its first find, on one line, with every find in it; `text` must hold one of the words.
pub fn line(text: &str, words: &[String]) -> (String, Vec<TextRange>) {
    let chars: Vec<char> = text.chars().collect();
    let small: Vec<char> = chars.iter().copied().map(fold).collect();
    let words: Vec<Vec<char>> = words.iter().map(|w| w.chars().collect()).collect();
    let first = words
        .iter()
        .filter_map(|word| {
            small
                .windows(word.len().max(1))
                .position(|at| at == word.as_slice())
                .map(|at| (at, word.len()))
        })
        .min_by_key(|&(at, len)| (at, usize::MAX - len));
    let (at, len) = first.unwrap_or((0, 0));
    let before = LINE_CHARS.saturating_sub(len).min(BEFORE_CHARS);
    let start = at
        .saturating_sub(before)
        .min(chars.len().saturating_sub(LINE_CHARS));
    let end = (start + LINE_CHARS).min(chars.len());
    let mut part: Vec<char> = chars[start..end]
        .iter()
        .map(|&c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    if start > 0 && start < at {
        part[0] = '…';
    }
    if end < chars.len() && at + len < end {
        let last = part.len() - 1;
        part[last] = '…';
    }
    let small: Vec<char> = part.iter().copied().map(fold).collect();
    let mut found: Vec<(usize, usize)> =
        words.iter().flat_map(|word| places(&small, word)).collect();
    found.sort_unstable();
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for (from, to) in found {
        match joined.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => joined.push((from, to)),
        }
    }
    let unit = |at: usize| {
        let units = part[..at].iter().map(|c| c.len_utf16()).sum::<usize>();
        u32::try_from(units).unwrap_or(u32::MAX)
    };
    let ranges = joined
        .into_iter()
        .map(|(from, to)| TextRange {
            start: unit(from),
            end: unit(to),
        })
        .collect();
    (part.iter().collect(), ranges)
}
