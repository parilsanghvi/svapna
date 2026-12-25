//! Whether a quote stands where the model says, and what is kept around it (D4 OUT2, OUT3, OUT11).

use std::ops::Range;
use std::slice;

use super::excerpt::Excerpt;
use super::lines::{after, before, in_word, places, quoted, touches};

/// The words of a quote (OUT2).
const WORDS: std::ops::RangeInclusive<usize> = 3..=40;
/// Its most characters.
const CHARS: usize = 600;
/// The most characters of a snippet (OUT11).
const SNIPPET: usize = 1_000;
/// Those at the start of its span that are always kept.
const START: usize = 200;

/// Whether a quote has a length that is looked at; a shorter one must be the whole span.
pub(super) fn has_length(quote: &str, span: &str) -> bool {
    let words: Vec<&str> = quote.split_whitespace().collect();
    if words.is_empty() || words.len() > *WORDS.end() || quote.chars().count() > CHARS {
        return false;
    }
    words.len() >= *WORDS.start() || span.split_whitespace().eq(words)
}

/// Where `quote` stands in `text`: inside one of the parts that were sent, from the edge of a word to the edge of a word, and in no line that starts with `>`.
pub(super) fn find(text: &str, sent: &[Range<usize>], quote: &str) -> Option<Range<usize>> {
    let quoted = quoted(text);
    places(text, quote).into_iter().find(|place| {
        let inside = |part: &Range<usize>| part.start <= place.start && place.end <= part.end;
        sent.iter().any(inside) && !touches(place, &quoted) && is_whole(text, place)
    })
}

/// Whether the quote would be found if curly and straight quotation marks were the same.
pub(super) fn differs_in_marks(text: &str, sent: &[Range<usize>], quote: &str) -> bool {
    let fold = |text: &str| {
        let text = text.replace(['\u{2018}', '\u{2019}'], "'");
        text.replace(['\u{201C}', '\u{201D}'], "\"")
    };
    let quote = fold(quote);
    sent.iter().any(|part| {
        let text = fold(&text[part.clone()]);
        find(&text, slice::from_ref(&(0..text.len())), &quote).is_some()
    })
}

/// Whether no word goes on over either end, so that no "un" is cut from an "unlock".
fn is_whole(text: &str, place: &Range<usize>) -> bool {
    let [first, _] = after(text, place.start);
    let [last, _] = before(text, place.end);
    !goes_on(first, before(text, place.start)) && !goes_on(last, after(text, place.end))
}

/// Whether the word that `own` is the end of goes on with `next`, over an apostrophe or a hyphen too.
fn goes_on(own: Option<char>, [next, second]: [Option<char>; 2]) -> bool {
    let joins = |c: char| matches!(c, '-' | '\'' | '\u{2019}');
    let is_word = |c: Option<char>| c.is_some_and(in_word);
    is_word(own) && (is_word(next) || (next.is_some_and(joins) && is_word(second)))
}

/// The span around a quote: whole when it is short, else its start and what stands around the quote (OUT11).
pub(super) fn snippet(text: &str, place: &Range<usize>) -> Excerpt {
    let chars = text.chars().count();
    if chars <= SNIPPET {
        return Excerpt::of(text, slice::from_ref(&(0..chars)));
    }
    let around = SNIPPET - START;
    let start = text[..place.start].chars().count();
    let middle = start + text[place.clone()].chars().count() / 2;
    let from = middle.saturating_sub(around / 2).min(chars - around);
    if from <= START {
        return Excerpt::of(text, slice::from_ref(&(0..SNIPPET)));
    }
    Excerpt::of(text, &[0..START, from..from + around])
}
