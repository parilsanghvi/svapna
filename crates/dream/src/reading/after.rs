//! From a night's reading to what its commit changes (D4 RD5, RD6, R2 to R6).

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};
use svapna_memory::{NodeId, Scope};

use super::answer::Relation;
use super::ask::UNCLEAR;
use super::check::Observation;
use super::night::{Night, Read};
use crate::change::{Change, Event, Item, ItemStore, Label};
use crate::labels::Facts;
use crate::text::Text as _;

/// The state of an observation that no grouping has looked at (R2, D5 CA2).
pub const UNGROUPED: &str = "ungrouped";

impl Read {
    /// Drops the chats that were deleted since they were read; `facts` must have looked again (R6).
    pub fn without_deleted(&mut self, facts: &Facts) {
        for gone in facts.chats.iter().filter(|chat| chat.deleted) {
            self.forget(&gone.chat);
        }
    }

    /// The memories that tasks should have opened, each with the task (R4, D7 RP2).
    #[must_use]
    pub fn missed(&self) -> Vec<Event> {
        let mut all = BTreeSet::new();
        for one in &self.observations {
            let memory = one.memory.as_ref();
            let Some(memory) = memory.filter(|memory| memory.relation == Relation::Missed) else {
                continue;
            };
            for task in one.citations.iter().filter_map(|cited| cited.task.as_ref()) {
                all.insert((memory.id.clone(), task.clone()));
            }
        }
        let all = all.into_iter();
        all.map(|(node, task)| Event::Missed { node, task })
            .collect()
    }

    /// The observations that no grouping has looked at, as candidates that come first the next night (R2).
    #[must_use]
    pub fn ungrouped(
        &self,
        looked_at: &BTreeSet<String>,
        in_use: impl Fn(&NodeId) -> bool,
    ) -> Vec<Change> {
        let mut taken = BTreeSet::new();
        let left = self.observations.iter();
        let left = left.filter(|one| !looked_at.contains(&one.id));
        let puts = left.filter_map(|one| {
            let id = item_id(&one.id, |id| in_use(id) || taken.contains(id))?;
            taken.insert(id.clone());
            Some(Change::Put {
                store: ItemStore::Candidates,
                scope: Scope::Project(one.project.clone()),
                item: item(one, &id)?,
                id,
            })
        });
        puts.collect()
    }
}

impl Night<'_> {
    /// The events of what was read, beside those of D2 (RD5, RD6, R4).
    #[must_use]
    pub fn events(&self, read: &Read) -> Vec<Change> {
        let mut events = Vec::new();
        for (chat, part) in &read.failed {
            events.push(Event::PartFailed {
                chat: chat.clone(),
                from: part.from,
                to: part.to,
                day: self.day.clone(),
            });
        }
        for (chat, part) in &read.skipped {
            events.push(Event::PartSkipped {
                chat: chat.clone(),
                from: part.from,
                to: part.to,
            });
        }
        let mut changes: Vec<Change> = events.into_iter().map(Change::of).collect();
        for (chat, seq) in &read.watermarks {
            let (chat, seq) = (chat.clone(), *seq);
            changes.push(Change::Event {
                key: format!("watermark:{chat}:{seq}"),
                event: Event::Watermark { chat, seq },
            });
        }
        changes.extend(self.causes(read).into_iter().map(Change::of));
        changes
    }

    /// One cause for each task with a bad label; a corrected one whose part was read tonight and got none is `unclear`, so that nobody asks about it again.
    fn causes(&self, read: &Read) -> Vec<Event> {
        let labels = self.went_wrong(read);
        let was_read = |task: &str| {
            let Some((chat, task)) = self.facts.find(task) else {
                return false;
            };
            let before = self.state.watermarks.get(&chat.chat).copied();
            let before = before.unwrap_or_default();
            let skipped = read.skipped.get(&chat.chat);
            let now = skipped.map(|part| part.from.saturating_sub(1));
            let now = now.or_else(|| read.watermarks.get(&chat.chat).copied());
            let last = task.last_seq.unwrap_or(task.first_seq);
            now.is_some_and(|now| before < last && last <= now)
        };
        let causes = labels.into_iter().filter_map(|(task, label)| {
            let known = read.causes.get(task).map(|(_, blame)| blame.clone());
            let blame = known.or_else(|| {
                let is_done = label == Label::Corrected && was_read(task);
                is_done.then_some(UNCLEAR)
            })?;
            Some(Event::Cause {
                task: task.to_owned(),
                cause: blame.cause,
                node: blame.node,
            })
        });
        causes.collect()
    }
}

/// The same id whenever the same answer is read again, so that a restart changes nothing.
pub(crate) fn item_id(observation: &str, in_use: impl Fn(&NodeId) -> bool) -> Option<NodeId> {
    const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    (0..100_u32).find_map(|turn| {
        let hash = Sha256::digest(format!("{observation}:{turn}"));
        let letters = hash.iter().take(8);
        let letters = letters.map(|byte| char::from(LETTERS[usize::from(byte % 32)]));
        NodeId::parse(&letters.collect::<String>()).filter(|id| !in_use(id))
    })
}

fn item(one: &Observation, id: &NodeId) -> Option<Item> {
    let chats: BTreeSet<String> = one
        .citations
        .iter()
        .map(|cited| cited.chat.text())
        .collect();
    let mut item = Map::new();
    item.insert("id".to_owned(), id.to_string().into());
    item.insert("chats".to_owned(), serde_json::to_value(chats).ok()?);
    item.insert("state".to_owned(), Value::from(UNGROUPED));
    item.insert("observation".to_owned(), serde_json::to_value(one).ok()?);
    Some(item)
}
