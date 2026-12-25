//! One rule for where a line, a word and a match ends, so that no two checks can disagree (D4 IN2, OUT3).

use std::ops::Range;

/// The lines of `text` without their ends; a CR LF is one end, and a text that ends with one has a last empty line (IN2).
pub(crate) fn lines(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !is_line_end(c) {
            continue;
        }
        found.push(start..at);
        start = at + c.len_utf8();
        if c == '\r'
            && let Some((next, _)) = chars.next_if(|(_, next)| *next == '\n')
        {
            start = next + 1;
        }
    }
    found.push(start..text.len());
    found
}

fn is_line_end(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The lines the user quoted with `>`; the words in them needn't be the user's (OUT3).
pub(crate) fn quoted(text: &str) -> Vec<Range<usize>> {
    let mut found = lines(text);
    found.retain(|line| text[line.clone()].trim_start().starts_with('>'));
    found
}

/// The words of `text` outside its quoted lines.
pub(crate) fn own_words(text: &str) -> Vec<&str> {
    let not_quoted = |line: &Range<usize>| !text[line.clone()].trim_start().starts_with('>');
    lines(text)
        .into_iter()
        .filter(not_quoted)
        .flat_map(|line| text[line].split_whitespace())
        .collect()
}

/// Whether `c` belongs to a word, the signs that join a letter in Indic and combined scripts included.
pub(crate) fn in_word(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            c,
            '_' | '\u{0300}'..='\u{036F}' | '\u{0900}'..='\u{0DFF}' | '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}'
        )
}

/// Every place where `needle` stands in `text`, white space compared as one space and all else exactly (OUT3).
pub(crate) fn places(text: &str, needle: &str) -> Vec<Range<usize>> {
    let wanted: Vec<&str> = needle.split_whitespace().collect();
    let Some((first, rest)) = wanted.split_first() else {
        return Vec::new();
    };
    let words = words(text);
    let word = |at: usize| words.get(at).map(|range| &text[range.clone()]);
    let mut found = Vec::new();
    let Some((last, middle)) = rest.split_last() else {
        for range in &words {
            let own = &text[range.clone()];
            let mut from = 0;
            while let Some(at) = own[from..].find(first) {
                let start = range.start + from + at;
                found.push(start..start + first.len());
                let step = own[from + at..].chars().next().map_or(1, char::len_utf8);
                from += at + step;
            }
        }
        return found;
    };
    for (index, range) in words.iter().enumerate() {
        let end = index + rest.len();
        let fits = text[range.clone()].ends_with(first)
            && word(end).is_some_and(|word| word.starts_with(last))
            && (0..middle.len()).all(|at| word(index + 1 + at) == Some(middle[at]));
        if fits {
            found.push(range.end - first.len()..words[end].start + last.len());
        }
    }
    found
}

/// The ranges between white space.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut open = None;
    for (at, c) in text.char_indices() {
        match (c.is_whitespace(), open) {
            (false, None) => open = Some(at),
            (true, Some(start)) => {
                found.push(start..at);
                open = None;
            }
            _ => {}
        }
    }
    if let Some(start) = open {
        found.push(start..text.len());
    }
    found
}

/// Whether `range` touches one of `others`.
pub(crate) fn touches(range: &Range<usize>, others: &[Range<usize>]) -> bool {
    others
        .iter()
        .any(|other| range.start < other.end && other.start < range.end)
}

/// The two characters before `at`, the nearest first.
pub(crate) fn before(text: &str, at: usize) -> [Option<char>; 2] {
    let mut chars = text[..at].chars().rev();
    [chars.next(), chars.next()]
}

/// The two characters from `at` on.
pub(crate) fn after(text: &str, at: usize) -> [Option<char>; 2] {
    let mut chars = text[at..].chars();
    [chars.next(), chars.next()]
}
