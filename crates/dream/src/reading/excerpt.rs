//! A text of which only a part is kept, with what is left out counted and never faked by the text itself (D4 IN4, OUT11).

use std::iter;
use std::ops::Range;

use serde::{Deserialize, Serialize};

/// A stretch of an excerpt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Piece {
    /// The text as it stands.
    Text(String),
    /// How many characters are left out here.
    LeftOut(u64),
}

/// What is kept of a text, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Excerpt(pub Vec<Piece>);

impl Excerpt {
    /// All of `text`.
    pub(crate) fn whole(text: &str) -> Self {
        Self(vec![Piece::Text(text.to_owned())])
    }

    /// The characters `keep` of `text`, given as ranges in order.
    pub(crate) fn of(text: &str, keep: &[Range<usize>]) -> Self {
        let chars = text.chars().count();
        let mut pieces = Vec::new();
        let mut at = 0;
        for range in keep {
            if range.start > at {
                pieces.push(Piece::LeftOut(count(range.start - at)));
            }
            let bytes = byte_at(text, range.start)..byte_at(text, range.end);
            pieces.push(Piece::Text(text[bytes].to_owned()));
            at = range.end;
        }
        if chars > at {
            pieces.push(Piece::LeftOut(count(chars - at)));
        }
        Self(pieces)
    }

    /// Its text, the pieces one after another.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|piece| match piece {
            Piece::Text(text) => Some(&**text),
            Piece::LeftOut(_) => None,
        })
    }
}

/// The mark that stands for `left` characters (IN4).
pub(crate) fn mark(left: u64) -> String {
    let digits = left.to_string();
    let mut number = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            number.push(',');
        }
        number.push(digit);
    }
    format!("[... {number} characters left out ...]")
}

/// The byte where character `at` starts; the end of a shorter text.
pub(crate) fn byte_at(text: &str, at: usize) -> usize {
    text.char_indices()
        .nth(at)
        .map_or(text.len(), |(byte, _)| byte)
}

fn count(chars: usize) -> u64 {
    u64::try_from(chars).unwrap_or(u64::MAX)
}

/// The characters kept of a text of `chars`: its first `head` and last `tail`, or all of them.
pub(crate) fn ends(chars: usize, head: usize, tail: usize) -> Vec<Range<usize>> {
    if chars <= head + tail {
        return iter::once(0..chars).collect();
    }
    let mut keep = Vec::new();
    if head > 0 {
        keep.push(0..head);
    }
    if tail > 0 {
        keep.push(chars - tail..chars);
    }
    keep
}
