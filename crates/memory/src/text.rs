//! The characters memory's text may hold, and how the rest is shown (M2 TX, M3 DS2).

use std::fmt::Write as _;

/// What a text is; only a body holds line breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    /// One line.
    Line,
    /// A node's body.
    Body,
}

/// The first character of a text that memory refuses (TX1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadCharacter {
    /// Its code point.
    pub code_point: u32,
    /// Where it starts in the text, in bytes.
    pub offset: usize,
}

/// Refuses a text that holds a control, hidden or misplaced character (TX6).
#[expect(clippy::missing_errors_doc, reason = "the error type says it")]
pub fn check_text(text: &str, kind: TextKind) -> Result<(), BadCharacter> {
    match judged(text, kind).find(|(.., refused)| *refused) {
        Some((offset, c, _)) => Err(BadCharacter {
            code_point: c.into(),
            offset,
        }),
        None => Ok(()),
    }
}

/// One line of memory's text as the model is shown it (M3 DS2).
#[must_use]
pub fn escape_line(text: &str) -> String {
    escape(text, TextKind::Line)
}

pub(crate) fn escape(text: &str, kind: TextKind) -> String {
    let mut out = String::with_capacity(text.len());
    for (_, c, refused) in judged(text, kind) {
        if refused || matches!(c, '<' | '>' | '&') {
            for unit in c.encode_utf16(&mut [0; 2]) {
                let _ = write!(out, "\\u{unit:04x}");
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Each character with its place, and whether it is refused there.
fn judged(text: &str, kind: TextKind) -> impl Iterator<Item = (usize, char, bool)> {
    let mut before = [None; 2];
    text.char_indices().map(move |(at, c)| {
        let refused = is_refused(c, before, kind);
        before = [before[1], Some(c)];
        (at, c, refused)
    })
}

/// TX1 to TX3 for a character and the two before it.
fn is_refused(c: char, [second, last]: [Option<char>; 2], kind: TextKind) -> bool {
    match c {
        ' '..='~' => false,
        '\n' => kind == TextKind::Line,
        '\u{200C}' | '\u{200D}' => {
            let after_text =
                last.is_some_and(|l| !l.is_ascii() && !is_joiner(l) && !is_selector(l));
            let after_emoji = c == '\u{200D}'
                && last == Some('\u{FE0F}')
                && second.is_some_and(|s| !s.is_ascii());
            !after_text && !after_emoji
        }
        '\u{FE00}'..='\u{FE0F}' => {
            last.is_none_or(|l| l.is_whitespace() || is_selector(l) || is_joiner(l))
        }
        '\u{180B}'..='\u{180D}' | '\u{180F}' => {
            last.is_none_or(|l| !matches!(l, '\u{1800}'..='\u{18AF}') || is_selector(l))
        }
        '\u{E0100}'..='\u{E01EF}' => !last.is_some_and(is_ideograph),
        _ => c.is_control() || is_noncharacter(c) || is_hidden(c),
    }
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}')
}

fn is_selector(c: char) -> bool {
    matches!(
        c,
        '\u{FE00}'..='\u{FE0F}'
            | '\u{E0100}'..='\u{E01EF}'
            | '\u{180B}'..='\u{180D}'
            | '\u{180F}'
    )
}

fn is_ideograph(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{2EE5F}'
            | '\u{2F800}'..='\u{2FA1F}'
            | '\u{30000}'..='\u{323AF}'
    )
}

fn is_noncharacter(c: char) -> bool {
    matches!(c, '\u{FDD0}'..='\u{FDEF}') || u32::from(c) & 0xFFFE == 0xFFFE
}

/// TX1's bidi, line-break, invisible, format and tag characters that are refused wherever they stand.
fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{200E}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFC}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E00FF}'
            | '\u{E01F0}'..='\u{E0FFF}'
    )
}
