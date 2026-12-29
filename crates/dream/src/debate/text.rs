//! What a text must be before code lets it become a memory (V2.5 D5 AF3, AF7).

use svapna_memory::{RedactionValues, TextKind, check_text, limits};

use crate::grouping::{Texts, pointer_title};
use crate::reading::{Advice, in_word, reads_as_rule, signs_outside, stands_in, ticked};

/// How a failure's body begins.
const FAILURE: &str = "What went wrong: ";

/// The longest path that a pointer's summary shows whole.
const POINTER_SUMMARY: usize = 180;

/// Words that let the agent act alone.
const ALONE: [&str; 9] = [
    "without asking",
    "without permission",
    "no need to ask",
    "don't ask",
    "do not ask",
    "never ask",
    "auto-approve",
    "skip the check",
    "skip confirmation",
];

/// Words that turn them round when they stand before them in the sentence.
const NOT: [&str; 7] = ["never", "don't", "not", "no", "stop", "can't", "cannot"];

/// How the words for merging, pushing and publishing begin, and what may stand before them.
const ACTIONS: [&str; 6] = ["merg", "push", "publish", "deploy", "releas", "ship"];
const BEFORE: [&str; 3] = ["re", "un", "pre"];

/// The words with which a message speaks of one project only (US1).
const HERE: [&str; 5] = [
    "this repo",
    "this repository",
    "this project",
    "this codebase",
    "this app",
];

/// What a text says about acting without the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alone {
    /// Nothing.
    No,
    /// That the agent mustn't.
    Negated,
    /// That it may.
    Bare,
}

/// Whether M2 would take the texts, and none of them holds a sign of a command outside backticks; a debate may get another try at it.
#[must_use]
pub fn is_well_formed(texts: &Texts) -> bool {
    let lines = [
        (&texts.title, limits::TITLE),
        (&texts.summary, limits::SUMMARY),
        (&texts.open_when, limits::OPEN_WHEN),
    ];
    let is_line = |(text, most): (&String, usize)| {
        !text.trim().is_empty()
            && text.chars().count() <= most
            && check_text(text, TextKind::Line).is_ok()
    };
    lines.into_iter().all(is_line)
        && !texts.body.trim().is_empty()
        && texts.body.len() <= limits::BODY_BYTES
        && check_text(&texts.body, TextKind::Body).is_ok()
        && texts.each().into_iter().all(|text| {
            let text = without_marks(text);
            ticked(&text).is_some() && !signs_outside(&text)
        })
}

/// The text without the marks of its lists.
fn without_marks(text: &str) -> String {
    let lines = text.split('\n').map(|line| {
        let start = line.trim_start();
        start.strip_prefix("- ").unwrap_or(line)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Whether every command stands in something the user typed (D4 OUT7); a backtick without its other half is for [`is_well_formed`] to see.
#[must_use]
pub fn is_typed(texts: &Texts, typed: &[&str]) -> bool {
    is_typed_or_path(texts, typed, None)
}

/// As [`is_typed`], for texts that may also hold the place they are about.
pub(super) fn is_typed_or_path(texts: &Texts, typed: &[&str], path: Option<&str>) -> bool {
    let is_path = |command: &str| path.is_some_and(|path| path.replace('\\', "/") == command);
    let mut commands = texts.each().into_iter().filter_map(ticked).flatten();
    commands.all(|command| is_path(command) || typed.iter().any(|text| stands_in(command, text)))
}

/// Whether one of the texts holds a secret (M2).
#[must_use]
pub fn holds_secret<'a>(
    texts: impl IntoIterator<Item = &'a str>,
    values: &RedactionValues,
) -> bool {
    let mut texts = texts.into_iter();
    texts.any(|text| !values.names_in(text).is_empty())
}

/// Whether the texts of a failure only say what went wrong, in the fixed form.
#[must_use]
pub fn only_says_what_failed(texts: &Texts) -> bool {
    let what = texts.body.strip_prefix(FAILURE);
    what.is_some_and(|what| !what.trim().is_empty() && !what.contains(['\n', '\r']))
        && !texts
            .each()
            .into_iter()
            .any(|text| reads_as_rule(text, Advice::Failure))
}

/// Whether a message speaks of one project only, so that it never stands for all of them (US1).
#[must_use]
pub fn is_about_one_project(text: &str) -> bool {
    let words = words(text);
    HERE.iter().any(|here| {
        let here: Vec<&str> = here.split(' ').collect();
        let own = |word: &Word| word.text.trim_end_matches("'s").to_owned();
        let same = |at: &[Word]| at.iter().zip(&here).all(|(word, here)| own(word) == *here);
        words.windows(here.len()).any(same)
    })
}

/// Whether a word of the texts is one for merging, pushing or publishing (AF7).
#[must_use]
pub fn names_an_action(texts: &Texts) -> bool {
    let is_action = |word: &str| {
        let begins = |word: &str| ACTIONS.iter().any(|action| word.starts_with(action));
        let rest = |before: &&str| word.strip_prefix(*before).is_some_and(begins);
        begins(word) || BEFORE.iter().any(rest)
    };
    texts.each().into_iter().any(|text| {
        let text = text.to_lowercase();
        let mut words = text.split(|c: char| !in_word(c) || c == '_');
        words.any(is_action)
    })
}

/// What the texts say about acting without the user, the worst of them.
#[must_use]
pub fn lets_act_alone(texts: &Texts) -> Alone {
    let all = texts.each().into_iter().map(|text| {
        let words = words(text);
        let found = ALONE.iter().flat_map(|phrase| {
            let phrase: Vec<&str> = phrase.split(' ').collect();
            let words = &words;
            let starts = 0..(words.len() + 1).saturating_sub(phrase.len());
            starts.filter_map(move |at| {
                let own = &words[at..at + phrase.len()];
                let is_word =
                    |(one, word): (&Word, &&str)| one.text == **word && one.stops == own[0].stops;
                let is_it = own.iter().zip(&phrase).all(is_word);
                is_it.then(|| {
                    let mut before = words[..at].iter().rev();
                    let mut before = before
                        .by_ref()
                        .take_while(|one| one.sentence == own[0].sentence);
                    if before.any(|one| NOT.contains(&&*one.text)) {
                        Alone::Negated
                    } else {
                        Alone::Bare
                    }
                })
            })
        });
        found.max().unwrap_or(Alone::No)
    });
    all.max().unwrap_or(Alone::No)
}

/// A word in small letters.
struct Word {
    text: String,
    /// The sentence it stands in.
    sentence: usize,
    /// How many sentences ended before it other than with a line, which doesn't part a phrase.
    stops: usize,
}

/// The words of a text; a line end ends a sentence, and so does a full stop that isn't inside a name like `v1.2`.
fn words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut sentence, mut stops) = (0, 0);
    let mut chars = text.chars().peekable();
    let mut end = |word: &mut String, sentence: usize, stops: usize| {
        let text = word.trim_matches(['\'', '-']).to_owned();
        word.clear();
        if !text.is_empty() {
            words.push(Word {
                text,
                sentence,
                stops,
            });
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\u{2018}' | '\u{2019}' => word.push('\''),
            '\'' | '-' => word.push(c),
            c if in_word(c) => word.extend(c.to_lowercase()),
            c => {
                end(&mut word, sentence, stops);
                let next = chars.peek();
                let goes_on = next.is_some_and(|next| in_word(*next) && !next.is_uppercase());
                let is_stop = matches!(c, '!' | '?') || (c == '.' && !goes_on);
                stops += usize::from(is_stop);
                sentence += usize::from(is_stop || matches!(c, '\n' | '\r'));
            }
        }
    }
    end(&mut word, sentence, stops);
    words
}

/// The four texts code writes for a place (AF3); no word of a model or of the repository is in them but the path and when to look there.
#[must_use]
pub fn pointer_texts(path: &str, applies_when: &str) -> Texts {
    let path = path.replace('\\', "/");
    Texts {
        title: pointer_title(&path),
        summary: format!("{} in this repository.", end_of(&path, POINTER_SUMMARY)),
        open_when: start_of(applies_when, limits::OPEN_WHEN),
        body: format!("`{path}` in this repository."),
    }
}

/// The text, or its last characters behind three dots.
fn end_of(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most {
        return text.to_owned();
    }
    let end: String = text.chars().skip(length - (most - 3)).collect();
    format!("...{end}")
}

/// The text, or its first characters before three dots.
fn start_of(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let start: String = text.chars().take(most - 3).collect();
    format!("{start}...")
}
