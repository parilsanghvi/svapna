//! What each role is asked; the texts are the spec's, byte for byte (V2.5 D5 DB2, "The prompts").

use std::fmt::Write as _;

use super::answer::{Advocated, Speaker, Written};
use super::case::{block, put_texts, word};
use crate::reading::put;

/// The version of these texts, of the case's form and of the rules on an answer.
pub const LOGIC: &str = "1";

/// How long a role thinks, and the most tokens of its answer (DB4).
pub(super) const THINKING: &str = "medium";
pub(super) const ANSWER_TOKENS: u32 = 8_000;

const SHARED: &str = include_str!("../../prompts/debate.md");

impl Speaker {
    /// The three, in the order they speak.
    pub const ALL: [Self; 3] = [Self::Advocate, Self::Skeptic, Self::Validator];

    /// Its name in a key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Advocate => "advocate",
            Self::Skeptic => "skeptic",
            Self::Validator => "validator",
        }
    }

    const fn text(self) -> &'static str {
        match self {
            Self::Advocate => include_str!("../../prompts/advocate.md"),
            Self::Skeptic => include_str!("../../prompts/skeptic.md"),
            Self::Validator => include_str!("../../prompts/validator.md"),
        }
    }
}

/// The beginning that all three share, before the case.
#[must_use]
pub const fn instructions() -> &'static str {
    SHARED
}

/// The form of a role's answer.
#[must_use]
pub const fn form(speaker: Speaker) -> &'static str {
    match speaker {
        Speaker::Advocate => include_str!("../../prompts/advocate-schema.json"),
        Speaker::Skeptic => include_str!("../../prompts/skeptic-schema.json"),
        Speaker::Validator => include_str!("../../prompts/validator-schema.json"),
    }
}

/// What follows the case: the role's own text, then what the roles before it wrote.
#[must_use]
pub fn request(speaker: Speaker, advocated: Option<&Advocated>, doubted: Option<&str>) -> String {
    let mut out = speaker.text().to_owned();
    if let Some(Advocated { memory, argument }) = advocated {
        put_memory(&mut out, memory);
        block(&mut out, "advocate", argument);
    }
    if let Some(argument) = doubted {
        block(&mut out, "skeptic", argument);
    }
    out
}

fn put_memory(out: &mut String, memory: &Written) {
    let _ = writeln!(out, "[proposed memory]");
    put(out, &format!("kind: {}", word(memory.kind)));
    put(out, &format!("scope: {}", memory.scope.as_str()));
    put_texts(out, &memory.texts());
}
