//! The text of a result (V2.6 MCP3 S1, S2, S4, S6): its first part for the agent, and reading or searching the rest, by the rules of the paid test.

use std::collections::HashMap;

use crate::link::{LeftOut, Part, ToolResult};

/// How much of a result the agent gets at once (S4).
pub const MAX_PIECE_CHARS: usize = 4_000;
/// How much of a result is kept (S5).
pub const MAX_KEPT_BYTES: usize = 1024 * 1024;

/// What stands for an answer without content (S1).
pub const NO_OUTPUT: &str = "(no output)";

const SPOTS: usize = 5;
const AROUND: usize = 300;

/// `12345` as `12,345`.
fn number(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Without control characters, but with line ends and tabs (S2).
pub(crate) fn without_controls(text: &str) -> String {
    let stays = |c: &char| !c.is_control() || matches!(c, '\n' | '\t');
    text.chars().filter(stays).collect()
}

/// The parts as one text; what svapna can't show is a line that says so.
#[must_use]
pub fn text_of(result: &ToolResult) -> String {
    let mut lines: Vec<String> = result
        .parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::LeftOut { what, media_type } => {
                let what = match what {
                    LeftOut::Picture => "a picture",
                    LeftOut::Sound => "a sound",
                    LeftOut::File => "a file",
                };
                let kind = media_type.as_deref().map(|kind| format!(" ({kind})"));
                format!(
                    "[{what} was left out{}: svapna passes on only text]",
                    kind.unwrap_or_default()
                )
            }
        })
        .collect();
    let is_said = |part: &Part| matches!(part, Part::Text(text) if !text.trim().is_empty());
    let has_text = result.parts.iter().any(is_said);
    if let (false, Some(data)) = (has_text, &result.data) {
        lines.push(serde_json::to_string_pretty(data).unwrap_or_default());
    }
    let text = without_controls(&lines.join("\n"));
    if text.trim().is_empty() {
        NO_OUTPUT.to_owned()
    } else {
        text
    }
}

/// Only what the server wrote, without svapna's lines about what was left out; `None` for nothing.
#[must_use]
pub fn said(result: &ToolResult) -> Option<String> {
    let texts = result.parts.iter().filter_map(|part| match part {
        Part::Text(text) if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    });
    let texts: Vec<&str> = texts.collect();
    let text = match (&result.data, texts.is_empty()) {
        (Some(data), true) => serde_json::to_string_pretty(data).unwrap_or_default(),
        _ => texts.join("\n"),
    };
    Some(without_controls(&text)).filter(|text| !text.trim().is_empty())
}

/// Whether an answer has nothing at all, not even something svapna leaves out.
#[must_use]
pub fn is_empty(result: &ToolResult) -> bool {
    let has_other = |part: &Part| matches!(part, Part::LeftOut { .. });
    said(result).is_none() && !result.parts.iter().any(has_other)
}

/// The part of a text that is kept, and whether something was lost.
#[must_use]
pub fn kept(text: &str) -> (&str, bool) {
    let end = text.floor_char_boundary(MAX_KEPT_BYTES);
    (&text[..end], end < text.len())
}

fn piece(text: &str, from: usize, most: usize) -> String {
    text.chars().skip(from).take(most).collect()
}

/// The start of a result, and svapna's own line about the rest, if there is one.
#[must_use]
pub fn first_piece(text: &str, id: &str) -> (String, Option<String>) {
    let all = text.chars().count();
    if all <= MAX_PIECE_CHARS {
        return (text.to_owned(), None);
    }
    let note = format!(
        "[svapna: these are the first {} of {} characters. {} are left. To search or read them, call find_tool with result \"{id}\" and a query or a position.]",
        number(MAX_PIECE_CHARS),
        number(all),
        number(all - MAX_PIECE_CHARS)
    );
    (piece(text, 0, MAX_PIECE_CHARS), Some(note))
}

/// A kept result from a position on, with svapna's line; the error says that the position is outside it.
/// # Errors
/// The sentence for the agent.
pub fn read_from(text: &str, position: usize) -> Result<(String, String), String> {
    let all = text.chars().count();
    if position >= all {
        return Err(format!(
            "Position {} is outside this result, which has {} characters.",
            number(position),
            number(all)
        ));
    }
    let piece = piece(text, position, MAX_PIECE_CHARS);
    let end = position + piece.chars().count();
    let note = if end < all {
        format!(
            "[svapna: characters {} to {} of {}; {} are left.]",
            number(position),
            number(end),
            number(all),
            number(all - end)
        )
    } else {
        "[svapna: this is the end of the result.]".to_owned()
    };
    Ok((piece, note))
}

/// Lower case, one character for one, so positions stay true.
fn low(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

fn find_from(text: &[char], what: &[char], from: usize) -> Option<usize> {
    (from..=text.len().checked_sub(what.len())?).find(|&at| text[at..].starts_with(what))
}

/// The places in a kept result that fit a query: the whole phrase first, else the lines with the rarest of its words.
/// # Errors
/// The sentence for the agent when nothing fits.
pub fn search(text: &str, query: &str) -> Result<String, String> {
    let chars: Vec<char> = text.chars().collect();
    let lower = low(text);
    let query = query.trim();
    let phrase = low(query);
    let mut spots: Vec<usize> = Vec::new();
    let mut from = 0;
    while !phrase.is_empty() && spots.len() < SPOTS {
        let Some(at) = find_from(&lower, &phrase, from) else {
            break;
        };
        spots.push(at);
        from = at + phrase.len().max(AROUND);
    }
    if spots.is_empty() {
        spots = lines_with(&lower, &phrase);
    }
    if spots.is_empty() {
        return Err(format!(
            "\"{}\" was not found in this result, which has {} characters.",
            query.chars().take(200).collect::<String>(),
            number(chars.len())
        ));
    }
    let found: Vec<String> = spots
        .into_iter()
        .map(|at| {
            let start = at.saturating_sub(AROUND);
            let end = (at + AROUND).min(chars.len());
            let text: String = chars[start..end].iter().collect();
            format!("[position {}]\n{text}", number(start))
        })
        .collect();
    Ok(piece(&found.join("\n---\n"), 0, MAX_PIECE_CHARS))
}

/// The starts of the lines that hold the rarest of the asked words, best first.
fn lines_with(text: &[char], query: &[char]) -> Vec<usize> {
    let is_word = |c: &char| c.is_ascii_alphanumeric() || *c == '_';
    let mut rarity: HashMap<&[char], f64> = query
        .split(|c| !is_word(c))
        .filter(|word| word.len() >= 3)
        .map(|word| (word, 0.0))
        .collect();
    for (word, rare) in &mut rarity {
        let mut times = 0.0;
        let mut from = 0;
        while let Some(at) = find_from(text, word, from) {
            times += 1.0;
            from = at + word.len();
        }
        *rare = if times > 0.0 { 1.0 / times } else { 0.0 };
    }
    let mut lines: Vec<(f64, usize)> = Vec::new();
    let mut start = 0;
    for line in text.split(|c| *c == '\n') {
        let score: f64 = rarity
            .iter()
            .filter(|(word, _)| find_from(line, word, 0).is_some())
            .map(|(_, rare)| rare)
            .sum();
        if score > 0.0 {
            lines.push((score, start));
        }
        start += line.len() + 1;
    }
    lines.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    lines.into_iter().take(SPOTS).map(|(_, at)| at).collect()
}
