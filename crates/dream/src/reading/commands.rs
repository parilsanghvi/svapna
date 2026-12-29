//! What in a claim could be run or followed blindly; D5 asks the same of the text it stores (D4 OUT6, OUT7, D5 AF3).

use std::ops::Range;

use super::lines::{after, before, in_word, places, quoted, touches};

/// Signs that make a text a command wherever they stand.
const SIGNS: [&str; 6] = ["|", "&&", ";", "$(", "<", ">"];

/// The words that turn a place into a rule (OUT6).
const RULE: [&str; 6] = ["always", "never", "must", "should", "don't", "run"];
/// Those that turn what went wrong into advice (D5 AF3).
const REMEDY: [&str; 7] = [
    "always",
    "never",
    "must",
    "should",
    "don't",
    "do not",
    "make sure",
];

/// Which text is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    /// When to look at a place.
    Hint,
    /// What went wrong, with nothing the user typed behind it.
    Failure,
}

/// The texts in backticks; none when one of them is empty or isn't closed.
#[must_use]
pub fn ticked(text: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = text.split('`').collect();
    if parts.len().is_multiple_of(2) {
        return None;
    }
    let inside: Vec<&str> = parts.into_iter().skip(1).step_by(2).collect();
    inside
        .iter()
        .all(|command| !command.trim().is_empty())
        .then_some(inside)
}

/// Whether there is a sign of a command outside backticks.
#[must_use]
pub fn signs_outside(text: &str) -> bool {
    let is_option = |part: &str, is_first: bool| {
        part.match_indices('-').any(|(at, _)| {
            let [before, _] = before(part, at);
            // Right after a backtick it joins two words, as in "`cargo`-based".
            before.map_or(is_first, |c| !in_word(c) && c != '-')
        })
    };
    text.split('`')
        .step_by(2)
        .enumerate()
        .any(|(at, part)| SIGNS.iter().any(|sign| part.contains(sign)) || is_option(part, at == 0))
}

/// Whether `command` stands word for word in `text`, outside the lines that start with `>`, and isn't only the start of a longer one.
#[must_use]
pub fn stands_in(command: &str, text: &str) -> bool {
    let quoted = quoted(text);
    let ends =
        |place: &Range<usize>| is_end(before(text, place.start)) && is_end(after(text, place.end));
    let mut places = places(text, command).into_iter();
    places.any(|place| ends(&place) && !touches(&place, &quoted))
}

/// Whether a command may end next to these characters; a `-` or a `/` doesn't end one, and neither does a sign between two words.
fn is_end([next, second]: [Option<char>; 2]) -> bool {
    match next {
        None => true,
        Some('-' | '/' | '\\') => false,
        Some('.' | '=' | ':' | '@') => !second.is_some_and(in_word),
        Some(c) => !in_word(c),
    }
}

/// Whether the text says what to do rather than where or what.
#[must_use]
pub fn reads_as_rule(text: &str, advice: Advice) -> bool {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    let words: Vec<&str> = text
        .split(|c| !in_word(c) && c != '\'')
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .collect();
    let list: &[&str] = match advice {
        Advice::Hint => &RULE,
        Advice::Failure => &REMEDY,
    };
    list.iter().any(|rule| {
        let rule: Vec<&str> = rule.split(' ').collect();
        words.windows(rule.len()).any(|words| words == rule)
    })
}
