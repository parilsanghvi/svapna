//! How far a chat is read tonight, and where it is cut (D4 RD2 to RD4).

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::SystemTime;

use svapna_memory::{Date, estimate_tokens};
use svapna_store::Clock;

use super::chat::{Chat, Message, Said};
use super::render::{Form, Reading};
use crate::labels::{after, day_of, is_over};

/// The most tokens of a part, instructions included (RD4).
pub const PART_TOKENS: u64 = 20_000;

/// How many active days without a word from the user make an open task's messages due (RD3).
const QUIET_DAYS: usize = 5;

/// After how many calendar days a message is read whatever its task does (RD3).
const OLD_DAYS: u32 = 14;

/// The `seq` up to which the messages after `watermark` are read tonight; none when there is nothing to read (RD2, RD3).
#[must_use]
pub fn reach(
    chat: &Chat,
    watermark: u64,
    active: &BTreeSet<Date>,
    clock: &dyn Clock,
) -> Option<u64> {
    let closed = chat.tasks.iter().filter(|task| task.outline.is_some());
    let closed = closed.filter_map(|task| task.last).max();
    // A message without a time is from before svapna wrote times down, so it is old.
    let day = |message: &Message| day_of(clock, message.at.unwrap_or(SystemTime::UNIX_EPOCH));
    let now = clock.now();
    let mut said = chat.messages.iter().rev();
    let last_word = said.find(|message| matches!(message.said, Said::User(_)));
    let is_quiet = last_word.and_then(day).is_some_and(|last| {
        let since = active.iter().filter(|day| **day > last);
        since.filter(|day| is_over(clock, day, now)).count() >= QUIET_DAYS
    });
    let is_old = |message: &&Message| {
        is_quiet || day(message).is_some_and(|day| is_over(clock, &after(&day, OLD_DAYS), now))
    };
    let due = chat.messages.iter().rfind(is_old);
    let end = closed.max(due.map(|message| message.seq))?;
    (end > watermark).then_some(end)
}

impl Reading<'_> {
    /// Cuts `from` to `to` into parts of at most [`PART_TOKENS`], between two tasks where that is possible; `instructions` is their length in bytes (RD4).
    #[must_use]
    pub fn parts(&self, from: u64, to: u64, instructions: usize) -> Vec<RangeInclusive<u64>> {
        let mut parts = Vec::new();
        let mut start = from;
        while start <= to {
            let end = self.cut(start, to, instructions);
            parts.push(start..=end);
            start = end + 1;
        }
        parts
    }

    fn cut(&self, start: u64, to: u64, instructions: usize) -> u64 {
        let fits = |end: &u64| {
            let text = self.render(&(start..=*end), Form::Whole).text().len();
            estimate_tokens(instructions + text) <= PART_TOKENS
        };
        let chat = self.chat();
        let closed = chat.tasks.iter().filter(|task| task.outline.is_some());
        let closed = closed.filter_map(|task| task.last);
        let mut ends: Vec<u64> = closed.filter(|last| (start..to).contains(last)).collect();
        ends.push(to);
        ends.sort_unstable();
        if let Some(best) = ends.partition_point(fits).checked_sub(1) {
            return ends[best];
        }
        let is_users = |message: &&Message| matches!(message.said, Said::User(_));
        let inside = |message: &&Message| (start..=ends[0]).contains(&message.seq);
        let users = chat.messages.iter().filter(is_users).filter(inside);
        // A single message that needs more is a part of its own.
        let cuts: Vec<u64> = users.skip(1).map(|message| message.seq - 1).collect();
        let best = cuts.partition_point(fits).saturating_sub(1);
        cuts.get(best).copied().unwrap_or(ends[0])
    }
}
