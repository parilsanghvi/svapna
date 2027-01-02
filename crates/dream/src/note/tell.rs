//! The note of a night: what is new in it, and nothing twice (V2.5 D10a NO2, NO3).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use svapna_memory::{Date, NodeId};

use super::{Checking, Cost, Gone, GoneWhy, Need, NotDone, NotDoneWhy, Note, What};
use crate::evening::Dropped;
use crate::settle::Noted;
use crate::writer::{After, Built, Told};

/// An older note, with the day its night began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    /// The day.
    pub day: Date,
    /// The note.
    pub note: Note,
}

/// What a night's note goes by besides what the night became.
#[derive(Debug, Clone, Copy)]
pub struct Telling<'a> {
    /// What was decided about memories.
    pub noted: &'a BTreeMap<NodeId, Noted>,
    /// The older notes, the newest first.
    pub before: &'a [Before],
    /// What the night couldn't do, as far as its calls and its start show.
    pub not_done: &'a BTreeSet<NotDoneWhy>,
    /// What it cost.
    pub cost: &'a [Cost],
}

impl Telling<'_> {
    /// The note's fields; none when it would say nothing new.
    #[must_use]
    pub fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        let after = built.after.as_ref()?;
        let note = Note {
            learned: sorted(after.learned.iter().cloned()),
            checking: self.checking(after),
            needs_you: self.needs(after),
            gone: self.gone(built, after),
            not_done: self.not_done(built, after),
            cost: self.cost.to_vec(),
            open_needs: sorted(after.needs.iter().cloned()),
        };
        let last = self.before.first().map(|before| &before.note.not_done);
        let is_said = |one: &NotDone| {
            last.is_some_and(|last| {
                let mut last = last.iter();
                last.any(|said| said.why.unmeasured() == one.why.unmeasured())
            })
        };
        let is_nothing = note.learned.is_empty()
            && note.checking.is_empty()
            && note.needs_you.is_empty()
            && note.gone.is_empty()
            && note.not_done.iter().all(is_said);
        if is_nothing {
            return None;
        }
        match serde_json::to_value(note) {
            Ok(Value::Object(fields)) => Some(fields),
            _ => None,
        }
    }

    fn is_last_week(&self, id: &NodeId) -> bool {
        self.noted.get(id) == Some(&Noted::LastWeek)
    }

    /// What no older note has named since it went on the bench, and what has only a week left.
    fn checking(&self, after: &After) -> Vec<Checking> {
        let is_named = |one: &Checking, since: &Date| {
            let mut notes = self.before.iter().filter(|before| before.day >= *since);
            notes.any(|before| before.note.checking.iter().any(|old| old.id == one.id))
        };
        let is_asked = |id: &NodeId| {
            let mut needs = after.needs.iter();
            needs.any(|need| need.what == What::Accept && need.ids.contains(id))
        };
        let new = after.checking.iter().filter(|(one, since)| {
            !is_named(one, since) || (self.is_last_week(&one.id) && !is_asked(&one.id))
        });
        sorted(new.map(|(one, _)| one.clone()))
    }

    /// What wasn't so at the last note or stopped being so since, and what the user has only a week left for.
    fn needs(&self, after: &After) -> Vec<Need> {
        let last = self.before.first().map(|before| &before.note.open_needs);
        let is_named = |need: &Need| {
            after.known.contains(need) && last.is_some_and(|last| last.contains(need))
        };
        let new = after.needs.iter().filter(|need| {
            let is_ending = need.ids.first().is_some_and(|id| self.is_last_week(id));
            !is_named(need) || (need.what == What::Accept && is_ending)
        });
        sorted(new.chain(&after.merges).cloned())
    }

    fn gone(&self, built: &Built, after: &After) -> Vec<Gone> {
        let mut all: BTreeMap<NodeId, GoneWhy> = BTreeMap::new();
        for id in &after.again {
            all.insert(id.clone(), GoneWhy::RejectedBefore);
        }
        for (id, left) in &after.left {
            all.extend(GoneWhy::of(*left).map(|why| (id.clone(), why)));
        }
        for (id, noted) in self.noted {
            let why = match noted {
                Noted::Dropped(Dropped::Contradicted | Dropped::Rejected) => GoneWhy::Contradicted,
                Noted::Expired => GoneWhy::Expired,
                _ => continue,
            };
            if after.buried.contains(id) {
                all.insert(id.clone(), why);
            }
        }
        for told in &built.told {
            let (id, why) = match told {
                Told::Faded(_, id) => (id, GoneWhy::Faded),
                Told::Stale(_, id) => (id, GoneWhy::Stale),
                Told::Hidden(_, id) => (id, GoneWhy::Hidden),
                Told::NotApproved(_, id) if after.buried.contains(id) => (id, GoneWhy::Reworded),
                Told::RefusedThrice(_, id) if after.buried.contains(id) => (id, GoneWhy::Refused),
                _ => continue,
            };
            all.insert(id.clone(), why);
        }
        let mut gone: Vec<_> = all.into_iter().map(|(id, why)| Gone { id, why }).collect();
        gone.sort_by_key(|one| one.why);
        gone
    }

    fn not_done(&self, built: &Built, after: &After) -> Vec<NotDone> {
        let mut all = self.not_done.clone();
        if after.is_part_skipped {
            all.insert(NotDoneWhy::PartSkipped);
        }
        if after.is_check_failed {
            all.insert(NotDoneWhy::FailedCheck);
        }
        if built.told.contains(&Told::WithoutMemory) {
            all.insert(NotDoneWhy::MemoryRefused);
        }
        all.into_iter().map(|why| NotDone { why }).collect()
    }
}

fn sorted<T: Ord>(all: impl Iterator<Item = T>) -> Vec<T> {
    let mut all: Vec<T> = all.collect();
    all.sort();
    all.dedup();
    all
}
