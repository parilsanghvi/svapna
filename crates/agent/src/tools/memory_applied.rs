//! `memory_applied { ids, note? }` (M3 MA): the agent's word on which memories shaped its work; only the task's records keep it.

use serde::Deserialize;
use svapna_memory::{TextKind, check_text, escape_line};

/// The most ids one call takes (MA1).
pub const MAX_IDS: usize = 50;
/// How much of an id is compared, answered and stored, in characters (MA4).
pub const MAX_ID_CHARS: usize = 64;
/// How much of a note is kept, in characters (MA5).
pub const MAX_NOTE_CHARS: usize = 200;

/// The arguments of `memory_applied`; `ids` stays undocumented, so the model is sent the approved texts alone.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "Record which svapna memories shaped your work on this task. Call it before finish_task, and only for memories that changed what you did. Only memories listed in the Memory section or opened in this task can be recorded."
)]
pub struct MemoryAppliedArgs {
    #[schemars(length(min = 1, max = MAX_IDS))]
    pub ids: Vec<String>,
    /// How they were used, in one line of at most 200 characters.
    pub note: Option<String>,
}

/// The line after the ids when one was not recorded, the same whatever the reason (MA4).
pub const NOT_RECORDED: &str =
    "Only memories listed in the Memory section or opened in this task can be recorded.";

/// The last line when the note was dropped (MA5).
pub const NOTE_DROPPED: &str = "The note was not kept: it has characters svapna doesn't store.";

/// The display while memory can't be read (UH3).
pub const UNAVAILABLE_DISPLAY: &str = "memory_applied: not available";

fn cut(text: &str, chars: usize) -> String {
    text.chars().take(chars).collect()
}

/// The call's ids as they are compared, each once, in call order (MA3, MA4).
#[must_use]
pub fn distinct(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let id = cut(id, MAX_ID_CHARS);
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The note a call keeps, `None` for a missing or blank one (MA5).
/// # Errors
/// [`NOTE_DROPPED`] for a note with a character memory refuses.
pub fn kept_note(note: Option<&str>) -> Result<Option<String>, &'static str> {
    let note = cut(note.unwrap_or_default().trim(), MAX_NOTE_CHARS);
    if note.is_empty() {
        return Ok(None);
    }
    match check_text(&note, TextKind::Line) {
        Ok(()) => Ok(Some(note)),
        Err(_) => Err(NOTE_DROPPED),
    }
}

/// The answer: a line for each id and whether it was recorded, then the lines that apply (MA4, MA5).
#[must_use]
pub fn answer(ids: &[(String, bool)], note_dropped: Option<&'static str>) -> String {
    let mut lines: Vec<String> = ids
        .iter()
        .map(|(id, recorded)| {
            let what = if *recorded {
                "recorded"
            } else {
                "not recorded"
            };
            format!("{}: {what}", escape_line(id))
        })
        .collect();
    if ids.iter().any(|(_, recorded)| !recorded) {
        lines.push(NOT_RECORDED.to_owned());
    }
    lines.extend(note_dropped.map(str::to_owned));
    lines.join("\n")
}

/// The display of an answered call (MA7).
#[must_use]
pub fn display(ids: &[(String, bool)]) -> String {
    let recorded = ids.iter().filter(|(_, recorded)| *recorded).count();
    match ids.len() - recorded {
        0 => format!("memory_applied: {recorded} recorded"),
        not => format!("memory_applied: {recorded} recorded, {not} not recorded"),
    }
}
