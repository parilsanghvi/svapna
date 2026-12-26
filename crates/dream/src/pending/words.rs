//! Which words may go on the list: typed by the user, one clean line, nothing else (D9 W3, W7).

use svapna_memory::{TextKind, check_text};
use svapna_protocol::{SpanOrigin, UserMessageSpan};

/// The most characters an item's text may have (W1).
pub const MAX_TEXT: usize = 300;

/// The command that puts words on the list.
const COMMAND: &str = "/remember";

/// Why words can't go on the list (M5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The user didn't type all of them.
    Pasted,
    /// There are none.
    Empty,
    /// There are too many, or the whole box is too large.
    TooLong,
    /// A character that can't stand in a line.
    BadText {
        /// Which.
        code_point: u32,
    },
    /// They hold a secret.
    Secret {
        /// Its name, never its value.
        name: String,
    },
    /// The secrets to look for can't be listed.
    SecretsUnavailable,
    /// The project has its 50 items.
    ListFull,
}

/// The text as two are compared: without case and extra spaces (W5).
pub(super) fn fold(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Whether one line without outer spaces may be an item; a quoted line counts as pasted (W3, W7).
pub(super) fn sayable(line: &str, typed: bool) -> Result<(), Refusal> {
    if !typed || line.starts_with('>') {
        return Err(Refusal::Pasted);
    }
    if line.is_empty() {
        return Err(Refusal::Empty);
    }
    if line.chars().count() > MAX_TEXT {
        return Err(Refusal::TooLong);
    }
    check_text(line, TextKind::Line).map_err(|bad| Refusal::BadText {
        code_point: bad.code_point,
    })
}

/// The words of a `/remember` and the span they are in; words of more than one span were never typed as one (W3).
pub(super) fn words_of(spans: &[UserMessageSpan]) -> Result<(String, usize), Refusal> {
    let [span] = spans else {
        return Err(Refusal::Pasted);
    };
    let whole = span.text.trim();
    let words = match whole.strip_prefix(COMMAND) {
        Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => rest.trim(),
        _ => whole,
    };
    sayable(words, span.origin == SpanOrigin::Typed)?;
    Ok((words.to_owned(), 0))
}
