//! Whether typed words are an answer to the agent, and to what (D4 OUT5, OUT8).

use std::ops::Range;

use super::excerpt::byte_at;
use super::lines::{in_word, lines, own_words};

/// The most words of an answer to a text with a question mark.
const SHORT: usize = 8;
/// The most words of one that starts with an assent, and of a message that keeps the agent's question.
const BRIEF: usize = 25;
/// The most characters kept of the question.
const QUESTION: usize = 1_000;

/// The words of assent that are one word.
const ASSENT: [&str; 8] = ["yes", "yeah", "yep", "ok", "okay", "sure", "fine", "agreed"];
/// Those that are two.
const ASSENTS: [[&str; 2]; 2] = [["go", "ahead"], ["do", "it"]];
/// The words that alone are no evidence (S37).
const BARE_NO: [&str; 5] = ["no", "nope", "nah", "stop", "wrong"];

/// Those that only say yes, thank or go on (neon's review; the list is closed).
const POLITE: [&str; 23] = [
    "yup", "alright", "sounds", "looks", "good", "great", "nice", "cool", "perfect", "lgtm",
    "please", "thanks", "thank", "you", "that", "s", "proceed", "continue", "to", "me", "for",
    "works", "now",
];

/// Whether what the user typed in one message answers the agent's text before it.
pub(super) fn is_reply(typed: &[&str], agent: Option<&str>) -> bool {
    let Some(agent) = agent else {
        return false;
    };
    let words = all_words(typed);
    (words.len() <= SHORT && !asking(agent).is_empty())
        || (words.len() <= BRIEF && starts_with_assent(&words))
        || is_bare_yes(typed)
}

/// Whether the text's last paragraph asks, for a message that is an answer only for its few words after a text that asks.
pub(super) fn is_only_short(typed: &[&str], agent: &str) -> Option<bool> {
    let words = all_words(typed);
    let is_other = starts_with_assent(&words) || is_bare_yes(typed);
    let last_asking = asking(agent).pop()?;
    let is_short = !words.is_empty() && words.len() <= SHORT && !is_other;
    let last = paragraphs(agent).pop();
    is_short.then(|| last.is_some_and(|last| last.contains(&last_asking)))
}

/// The agent's question that a short typed message keeps: the last paragraph that asks, else the last one; whole, for the secret check.
pub(super) fn question<'a>(typed: &[&str], agent: Option<&'a str>) -> Option<&'a str> {
    let agent = agent?;
    if all_words(typed).len() > BRIEF {
        return None;
    }
    let paragraphs = paragraphs(agent);
    let last_asking = asking(agent).pop();
    let asks = |paragraph: &&Range<usize>| last_asking.is_some_and(|at| paragraph.contains(&at));
    let place = paragraphs.iter().find(asks).or(paragraphs.last())?;
    Some(&agent[place.clone()])
}

/// The end of a question, as it is stored.
pub(super) fn cut_question(question: &str) -> String {
    let left = question.chars().count().saturating_sub(QUESTION);
    question[byte_at(question, left)..].to_owned()
}

/// Whether a message is nothing but a "no".
pub(super) fn is_bare_no(typed: &[&str]) -> bool {
    letters(typed).iter().all(|word| BARE_NO.contains(&&**word))
}

/// Whether a message is nothing but a yes, with thanks or with a no; a no among other words is a complaint.
pub(super) fn is_bare_yes(typed: &[&str]) -> bool {
    let words = letters(typed);
    let is_only = |others: &[&str]| {
        let known = |word: &str| {
            let mut assents = ASSENT.iter().chain(ASSENTS.iter().flatten()).chain(others);
            assents.any(|known| *known == word)
        };
        words.iter().all(|word| known(word))
    };
    is_only(&POLITE) || is_only(&BARE_NO)
}

/// Whether a span has at least three words that aren't only a yes, thanks or a no (R3).
pub(super) fn says_something(span: &str) -> bool {
    own_words(span).len() >= 3 && !is_bare_yes(&[span])
}

fn all_words<'a>(typed: &[&'a str]) -> Vec<&'a str> {
    typed.iter().flat_map(|span| own_words(span)).collect()
}

/// The words in lower case and without their punctuation.
fn letters(typed: &[&str]) -> Vec<String> {
    let words = all_words(typed);
    let parts = words.iter().flat_map(|word| word.split(|c| !in_word(c)));
    let parts = parts.filter(|part| !part.is_empty());
    parts.map(str::to_lowercase).collect()
}

const ASKING: [char; 3] = ['?', '\u{FF1F}', '\u{61F}'];

/// Where the lines start that have a question mark outside code and links.
fn asking(text: &str) -> Vec<usize> {
    let mut fence: Option<(char, usize)> = None;
    let asks = |place: &Range<usize>| {
        let line = text[place.clone()].trim();
        let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'));
        let rest = mark.map_or(line, |mark| line.trim_start_matches(mark));
        let count = line.len() - rest.len();
        if let Some((open, least)) = fence {
            if mark == Some(open) && count >= least && rest.is_empty() {
                fence = None;
            }
            return false;
        }
        if count >= 3 && !(mark == Some('`') && rest.contains('`')) {
            fence = mark.map(|mark| (mark, count));
            return false;
        }
        prose(line).iter().any(|part| asks_in_prose(part))
    };
    let asking = lines(text).into_iter().filter(asks);
    asking.map(|line| line.start).collect()
}

/// The parts of a line outside its code, which stands between two equally long runs of backticks.
fn prose(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(start) = line[at..].find('`').map(|found| at + found) {
        let count = ticks(&line[start..]);
        let mut end = start + count;
        at = end;
        while let Some(next) = line[end..].find('`').map(|found| end + found) {
            let other = ticks(&line[next..]);
            end = next + other;
            if other == count {
                found.push(&line[from..start]);
                (from, at) = (end, end);
                break;
            }
        }
    }
    found.push(&line[from..]);
    found
}

fn ticks(text: &str) -> usize {
    text.len() - text.trim_start_matches('`').len()
}

/// Whether a word asks; a link does only with the question mark at its end.
fn asks_in_prose(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let end = word.trim_end_matches(|c| !in_word(c) && !ASKING.contains(&c));
        if word.contains("://") {
            end.ends_with(ASKING)
        } else {
            word.contains(ASKING)
        }
    })
}

fn starts_with_assent(words: &[&str]) -> bool {
    let words = words.iter().filter(|word| word.contains(in_word));
    let words: Vec<&str> = words.copied().collect();
    let Some(first) = words.first() else {
        return false;
    };
    let plain = |word: &str| {
        let word = word.trim_start_matches(|c| !in_word(c));
        let end = word.find(|c| !in_word(c) && !matches!(c, '-' | '\'' | '\u{2019}'));
        word[..end.unwrap_or(word.len())]
            .trim_end_matches(['-', '\'', '\u{2019}'])
            .to_lowercase()
    };
    let second = words.get(1).map(|word| plain(word));
    let first_two = [plain(first), second.unwrap_or_default()];
    ASSENT.contains(&&*first_two[0])
        || ASSENTS.iter().any(|assent| first_two == *assent)
        || is_label(first, words.len() == 1)
}

/// Whether a message starts with the label of an option: a number or one letter, alone or before `.`, `)`, `:` or `,` at the word's end.
fn is_label(word: &str, is_alone: bool) -> bool {
    let word = word.trim_start_matches(|c| !in_word(c));
    let digits = word.trim_start_matches(char::is_numeric);
    let rest = if digits.len() < word.len() {
        digits
    } else {
        let mut chars = word.chars();
        if !chars.next().is_some_and(char::is_alphabetic) {
            return false;
        }
        chars.as_str()
    };
    let mut after = rest.chars();
    match after.next() {
        None => is_alone,
        Some('.' | ')' | ':' | ',') => !after.any(in_word),
        Some(c) => is_alone && !in_word(c) && !after.any(in_word),
    }
}

/// The stretches between lines without text.
fn paragraphs(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    for line in lines(text) {
        if text[line.clone()].trim().is_empty() {
            found.extend(open.take().map(|(start, end)| start..end));
        } else {
            let start = open.map_or(line.start, |(start, _)| start);
            open = Some((start, line.end));
        }
    }
    found.extend(open.map(|(start, end)| start..end));
    found
}
