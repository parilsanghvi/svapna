//! What a grouping call shows, and which calls a bucket needs (V2.5 D5 GR3 to GR5).

use std::fmt::Write as _;

use crate::reading::Kind;

/// The most lines of a call (GR5).
const LINES: usize = 120;

/// The least room the new ones get in a call that can't show everything.
pub(super) const BATCH: usize = 60;

/// What can be grouped together (GR3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Bucket {
    Rules,
    Failures,
}

impl Bucket {
    pub(super) const ALL: [Self; 2] = [Self::Rules, Self::Failures];

    /// The bucket of a kind; a pointer needs no call (GR2).
    pub(super) const fn of(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Preference | Kind::Convention | Kind::Behavior => Some(Self::Rules),
            Kind::AiFailure => Some(Self::Failures),
            Kind::Pointer => None,
        }
    }

    pub(super) const fn word(self) -> &'static str {
        match self {
            Self::Rules => "rules",
            Self::Failures => "failures",
        }
    }
}

/// What a line says beside its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) mark: &'static str,
    pub(super) kind: Kind,
    pub(super) text: String,
    pub(super) when: String,
}

impl Line {
    fn write(&self, id: &str, to: &mut String) {
        let when = self.when.trim();
        let when = if when.is_empty() { "-" } else { when };
        let kind = word(self.kind);
        let (mark, text) = (self.mark, one_line(&self.text));
        let when = one_line(when);
        let _ = writeln!(to, "{id} | {mark} | {kind} | {text} | {when}");
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The word of a kind in the calls.
pub(super) const fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Preference => "preference",
        Kind::Behavior => "behavior",
        Kind::Convention => "convention",
        Kind::Pointer => "pointer",
        Kind::AiFailure => "aiFailure",
    }
}

/// One call: the places of the known and of the new ones it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Call {
    pub(super) known: Vec<usize>,
    pub(super) new: Vec<usize>,
}

impl Call {
    /// Its text; the known ones come first, so that the next night's text begins the same.
    pub(super) fn text(&self, known: &[Line], new: &[Line]) -> String {
        let mut text = String::new();
        for (at, place) in self.known.iter().enumerate() {
            known[*place].write(&format!("e{}", at + 1), &mut text);
        }
        for (at, place) in self.new.iter().enumerate() {
            new[*place].write(&format!("n{}", at + 1), &mut text);
        }
        text
    }
}

/// Shows every new one with every known one exactly once (GR5).
pub(super) fn calls(known: usize, new: usize) -> Vec<Call> {
    let batch = BATCH.max(LINES.saturating_sub(known));
    let places = |from: usize, to: usize| (from..to).collect::<Vec<_>>();
    let mut calls = Vec::new();
    for from in (0..new).step_by(batch) {
        let to = new.min(from + batch);
        let room = LINES - (to - from);
        let mut shown = 0;
        loop {
            let next = known.min(shown + room);
            calls.push(Call {
                known: places(shown, next),
                new: places(from, to),
            });
            shown = next;
            if shown == known {
                break;
            }
        }
    }
    calls
}
