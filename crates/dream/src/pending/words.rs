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
    let (words, origin, at) = match spans {
        [span] => (without_command(&span.text), span.origin, 0),
        [slash, filled] if is_picked(slash, filled) => return Err(Refusal::Empty),
        [slash, filled, words] if is_picked(slash, filled) => (words.text.trim(), words.origin, 2),
        _ => return Err(Refusal::Pasted),
    };
    sayable(words, origin == SpanOrigin::Typed)?;
    Ok((words.to_owned(), at))
}

fn without_command(text: &str) -> &str {
    let whole = text.trim();
    match whole.strip_prefix(COMMAND) {
        Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => rest.trim(),
        _ => whole,
    }
}

/// Whether the user picked the command from the app's list: they typed the slash, and the app wrote the rest and one space (W3).
fn is_picked(slash: &UserMessageSpan, filled: &UserMessageSpan) -> bool {
    let is_typed = slash.origin == SpanOrigin::Typed && filled.origin == SpanOrigin::Pasted;
    let rest = filled.text.strip_suffix(' ');
    is_typed && slash.text == "/" && rest == COMMAND.strip_prefix('/')
}
