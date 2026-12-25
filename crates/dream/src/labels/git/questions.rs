//! What Stage A is asked about the words in a part of a chat (V2.5 D2 OV).

use std::time::SystemTime;

use svapna_store::ChatId;

use crate::labels::numbers::QUESTIONS;

/// Why it is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// A later task took out lines that the earlier one had put there (OV2).
    Overlap,
    /// The user kept the work in the private copy (OV3).
    Kept,
}

/// Whether the user's words in a part of a chat say that a task's work was wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The task whose work it is about.
    pub earlier: String,
    /// The task that changed the same lines.
    pub later: Option<String>,
    /// Why it is asked.
    pub why: Why,
}

/// A question, and where it belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Open {
    pub(super) question: Question,
    pub(super) chat: ChatId,
    /// The first and last `seq` it is asked for, one pair for each piece.
    pub(super) parts: Vec<(u64, u64)>,
    /// When the earlier task ended, or the Keep.
    pub(super) at: SystemTime,
}

/// Every question of a night.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Questions(pub(super) Vec<Open>);

impl Questions {
    /// Those for the messages `from` to `to` of a chat, newest first (OV4).
    #[must_use]
    pub fn of(&self, chat: &ChatId, from: u64, to: u64) -> Vec<Question> {
        let touches = |open: &&Open| {
            let mut parts = open.parts.iter();
            open.chat == *chat && parts.any(|(first, last)| *first <= to && *last >= from)
        };
        let mut found: Vec<&Open> = self.0.iter().filter(touches).collect();
        let order = |open: &Open| (open.at, open.question.earlier.clone(), open.question.why);
        found.sort_by_key(|open| std::cmp::Reverse(order(open)));
        if found.len() > QUESTIONS {
            tracing::info!(
                left_out = found.len() - QUESTIONS,
                "more questions than one part takes"
            );
        }
        let found = found.into_iter().take(QUESTIONS);
        found.map(|open| open.question.clone()).collect()
    }
}
