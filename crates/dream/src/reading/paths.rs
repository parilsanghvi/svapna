//! A pointer's path: one place inside the project that the cited text really names (D4 OUT6).

use std::ops::Range;

use svapna_memory::limits;

use super::lines::{after, before, in_word};

/// The path with `/` between its parts; none for one that leaves the project, names a git folder, or could be read as anything but a path.
pub(super) fn clean(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    let path = path.strip_suffix('/').unwrap_or(path);
    let is_part =
        |part: &str| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git");
    let is_plain = !path.starts_with(['-', ' '])
        && !path.ends_with(' ')
        && !path.contains([':', '*', '?', '"', '<', '>', '|', '\0'])
        && path.chars().count() <= limits::REF_PATH
        && path.split('/').all(is_part);
    is_plain.then(|| path.to_owned())
}

/// Whether the clean `path` stands whole in a part of `text` that was sent.
pub(super) fn stands_in(path: &str, text: &str, sent: &[Range<usize>]) -> bool {
    // Both signs are one byte, so every place stays the same.
    let text = text.replace('\\', "/");
    text.match_indices(path).any(|(at, _)| {
        let place = at..at + path.len();
        let inside = |part: &Range<usize>| part.start <= place.start && place.end <= part.end;
        let start = text[..at].strip_suffix("./").map_or(at, str::len);
        let end = if text[place.end..].starts_with('/') {
            place.end + 1
        } else {
            place.end
        };
        let [first, second] = before(&text, start);
        // Before a path, a full stop is always part of a longer one, as in `../docs`.
        let starts = first != Some('.') && is_end([first, second]);
        sent.iter().any(inside) && starts && is_end(after(&text, end))
    })
}

/// Whether a path may end next to these characters; a full stop ends one only when nothing follows it.
fn is_end([next, second]: [Option<char>; 2]) -> bool {
    match next {
        None => true,
        Some('.') => !second.is_some_and(|c| in_word(c) || matches!(c, '.' | '/')),
        Some('-' | '/' | '~' | '$' | '%' | '+' | '@' | '#') => false,
        Some(c) => !in_word(c),
    }
}
