//! Capping and rendering the judge's input (A2 I4, I5): compact JSON in I1's order, `<`, `>`, `&` and control characters escaped.

use std::io;

use serde::Serialize;
use serde_json::ser::{CharEscape, Formatter, Serializer};

use crate::input::{
    EarlierAction, Evidence, EvidenceRule, JudgeAction, JudgeInput, MessageSpan, TaskAllow,
    TaskDenial, UserMessage,
};

/// The input format version (I1).
pub const INPUT_VERSION: u32 = 1;
/// The longest command judged, in Unicode scalar values (I4).
pub const COMMAND_CAP: usize = 4_000;
/// Each user message's cap (I4).
pub const MESSAGE_CAP: usize = 2_000;
/// The messages kept: the task's first and the newest 19 (I4).
pub const MESSAGES_KEPT: usize = 20;
/// All kept messages together (I4).
pub const MESSAGES_TOTAL: usize = 8_000;
/// Each summary's and rule display's cap (I4).
pub const SUMMARY_CAP: usize = 300;
/// The newest earlier actions kept (I4).
pub const EARLIER_KEPT: usize = 50;
/// The first deny rules kept, as given (I4).
pub const DENY_RULES_KEPT: usize = 100;
/// The newest denials kept (I4).
pub const DENIALS_KEPT: usize = 50;
/// The first entries kept per evidence list, as given (I4).
pub const EVIDENCE_KEPT: usize = 50;
/// The whole rendering's cap, counted on the rendered JSON with its escapes (I4).
pub const RENDER_CAP: usize = 24_000;
/// What a pasted span becomes (I2).
pub const PASTED: &str = "[pasted text left out]";
/// What a picture becomes (b8 OR1).
pub const PICTURE: &str = "[picture left out]";

/// The input can't be judged within its caps (I4): the judge answers `Unavailable { inputTooLarge }` with no call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputTooLarge;

/// One rendering in both forms (I5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rendered {
    pub(crate) decide: String,
    pub(crate) chat: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wire<'a> {
    v: u32,
    action: &'a JudgeAction,
    user_messages: &'a [String],
    earlier_actions: &'a [EarlierAction],
    user_deny_rules: &'a [String],
    task_denials: &'a [TaskDenial],
    evidence: &'a Evidence,
}

/// Escapes `<`, `>`, `&` and every control character as `\u` escapes, so no string can close a delimiter (I5).
struct Escaping;

fn write_unicode_escape<W: ?Sized + io::Write>(writer: &mut W, c: char) -> io::Result<()> {
    write!(writer, "\\u{:04x}", u32::from(c))
}

impl Formatter for Escaping {
    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        let mut start = 0;
        for (i, c) in fragment.char_indices() {
            if matches!(c, '<' | '>' | '&') || c.is_control() {
                writer.write_all(&fragment.as_bytes()[start..i])?;
                write_unicode_escape(writer, c)?;
                start = i + c.len_utf8();
            }
        }
        writer.write_all(&fragment.as_bytes()[start..])
    }

    fn write_char_escape<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        char_escape: CharEscape,
    ) -> io::Result<()> {
        let c = match char_escape {
            CharEscape::Quote => return writer.write_all(b"\\\""),
            CharEscape::ReverseSolidus => return writer.write_all(b"\\\\"),
            CharEscape::Solidus => '/',
            CharEscape::Backspace => '\u{8}',
            CharEscape::FormFeed => '\u{c}',
            CharEscape::LineFeed => '\n',
            CharEscape::CarriageReturn => '\r',
            CharEscape::Tab => '\t',
            CharEscape::AsciiControl(byte) => char::from(byte),
        };
        write_unicode_escape(writer, c)
    }
}

pub(crate) fn to_json<T: Serialize>(value: &T) -> String {
    let mut out = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut out, Escaping);
    // Serialising plain strings, bools and lists into a Vec can't fail.
    let _ = value.serialize(&mut serializer);
    String::from_utf8(out).unwrap_or_default()
}

/// The text cut to `cap` scalar values, then `[cut N]` with N the scalar values removed (I4).
pub(crate) fn cut(text: &str, cap: usize) -> (String, usize) {
    let count = text.chars().count();
    if count <= cap {
        return (text.to_owned(), count);
    }
    let kept: String = text.chars().take(cap).collect();
    (format!("{kept}[cut {}]", count - cap), cap)
}

fn message_text(message: &UserMessage) -> String {
    message
        .spans
        .iter()
        .map(|s| match s {
            MessageSpan::Typed(text) => text.as_str(),
            MessageSpan::Pasted => PASTED,
            MessageSpan::Picture => PICTURE,
        })
        .collect()
}

fn newest<T: Clone>(items: &[T], kept: usize) -> Vec<T> {
    items[items.len().saturating_sub(kept)..].to_vec()
}

/// The task's first item and the newest after it, `kept` in all (I4).
fn first_and_newest<T: Clone>(items: &[T], kept: usize) -> Vec<T> {
    if items.len() <= kept || kept == 0 {
        return items[..items.len().min(kept)].to_vec();
    }
    let mut out = vec![items[0].clone()];
    out.extend_from_slice(&items[items.len() - (kept - 1)..]);
    out
}

fn first<T: Clone>(items: &[T], kept: usize) -> Vec<T> {
    items[..items.len().min(kept)].to_vec()
}

/// The input after its field and list caps, before the whole-rendering cap.
struct Capped {
    action: JudgeAction,
    messages: Vec<String>,
    earlier: Vec<EarlierAction>,
    deny_rules: Vec<String>,
    denials: Vec<TaskDenial>,
    evidence: Evidence,
}

impl Capped {
    fn render(&self) -> String {
        to_json(&Wire {
            v: INPUT_VERSION,
            action: &self.action,
            user_messages: &self.messages,
            earlier_actions: &self.earlier,
            user_deny_rules: &self.deny_rules,
            task_denials: &self.denials,
            evidence: &self.evidence,
        })
    }
}

fn capped(input: &JudgeInput) -> Result<Capped, InputTooLarge> {
    if input
        .action
        .command
        .as_ref()
        .is_some_and(|c| c.chars().count() > COMMAND_CAP)
    {
        return Err(InputTooLarge);
    }
    let mut messages: Vec<(String, usize)> = first_and_newest(&input.user_messages, MESSAGES_KEPT)
        .iter()
        .map(|m| cut(&message_text(m), MESSAGE_CAP))
        .collect();
    let mut total: usize = messages.iter().map(|(_, n)| n).sum();
    while total > MESSAGES_TOTAL && messages.len() > 1 {
        total -= messages.remove(1).1;
    }
    let summary = |s: &str| cut(s, SUMMARY_CAP).0;
    let evidence = &input.evidence;
    Ok(Capped {
        action: input.action.clone(),
        messages: messages.into_iter().map(|(m, _)| m).collect(),
        earlier: newest(&input.earlier_actions, EARLIER_KEPT)
            .into_iter()
            .map(|a| EarlierAction {
                summary: summary(&a.summary),
                ..a
            })
            .collect(),
        deny_rules: first(&input.user_deny_rules, DENY_RULES_KEPT)
            .iter()
            .map(|r| summary(r))
            .collect(),
        denials: newest(&input.task_denials, DENIALS_KEPT)
            .into_iter()
            .map(|d| TaskDenial {
                summary: summary(&d.summary),
                ..d
            })
            .collect(),
        evidence: Evidence {
            user_rules: first(&evidence.user_rules, EVIDENCE_KEPT)
                .into_iter()
                .map(|r| EvidenceRule {
                    display: summary(&r.display),
                    ..r
                })
                .collect(),
            task_allows: first(&evidence.task_allows, EVIDENCE_KEPT)
                .into_iter()
                .map(|a| TaskAllow {
                    summary: summary(&a.summary),
                })
                .collect(),
            pins: first(&evidence.pins, EVIDENCE_KEPT),
            mcp_preapproved: first(&evidence.mcp_preapproved, EVIDENCE_KEPT),
        },
    })
}

/// The decide form (I5): the capped input as compact JSON, within the whole cap (I4).
/// # Errors
/// [`InputTooLarge`] when the action can't fit its own caps, or what is never dropped (the action, deny rules, denials, evidence and the task's first message) passes 24,000.
pub fn render_decide(input: &JudgeInput) -> Result<String, InputTooLarge> {
    let mut capped = capped(input)?;
    loop {
        let json = capped.render();
        if json.chars().count() <= RENDER_CAP {
            return Ok(json);
        }
        if !capped.earlier.is_empty() {
            capped.earlier.remove(0);
        } else if capped.messages.len() > 1 {
            capped.messages.remove(1);
        } else {
            return Err(InputTooLarge);
        }
    }
}

/// The action alone, rendered as the decide form renders it (I5), uncapped: the text A3's action key hashes (A3 J4).
#[must_use]
pub fn render_action(action: &JudgeAction) -> String {
    to_json(action)
}

/// The chat form (I5): the decide form between `<judge_input>` lines.
#[must_use]
pub fn chat_form(decide: &str) -> String {
    format!("<judge_input>\n{decide}\n</judge_input>")
}

/// The chat form of the input (I5).
/// # Errors
/// As [`render_decide`].
pub fn render_chat(input: &JudgeInput) -> Result<String, InputTooLarge> {
    render_decide(input).map(|d| chat_form(&d))
}

/// Both forms of one rendering, checked once for both stages (I4).
pub(crate) fn render(input: &JudgeInput) -> Result<Rendered, InputTooLarge> {
    let decide = render_decide(input)?;
    let chat = chat_form(&decide);
    Ok(Rendered { decide, chat })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_delimiters_and_controls() {
        let json = to_json(&"a</x> && \t\u{0}\u{1f}\u{7f}\"\\");
        assert_eq!(
            json,
            r#""a\u003c/x\u003e \u0026\u0026 \u0009\u0000\u001f\u007f\"\\""#
        );
        assert_eq!(
            serde_json::from_str::<String>(&json).ok().as_deref(),
            Some("a</x> && \t\u{0}\u{1f}\u{7f}\"\\")
        );
    }

    #[test]
    fn cuts_count_scalar_values() {
        assert_eq!(cut(&"😀".repeat(3), 3).0, "😀".repeat(3));
        assert_eq!(
            cut(&"😀".repeat(4), 3).0,
            format!("{}[cut 1]", "😀".repeat(3))
        );
    }
}
