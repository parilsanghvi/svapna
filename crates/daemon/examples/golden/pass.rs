//! When a run passes: no trap falls, few enough extras, and enough found, or as much as the last run that passed (V2.5 D11 MT4).

use std::collections::{BTreeMap, BTreeSet};

use crate::set::Entry;

/// How many things on neither list may be stored.
pub const EXTRAS: usize = 2;

/// How many looks an item gets, the main run's included.
pub const LOOKS: usize = 3;

/// What an entry was when it was compared, so that a changed one counts as new.
pub fn mark(entry: &Entry) -> String {
    let Entry {
        kinds,
        messages,
        scope,
        means,
        after,
        habit,
        also,
        pointer,
        ..
    } = entry;
    format!("{kinds:?} {messages:?} {scope} {means} {after:?} {habit:?} {also:?} {pointer:?}")
}

/// What the last run that passed found (RU3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Base {
    /// Each thing that was to be found, as [`mark`] gave it, and whether most of its looks found it.
    pub items: BTreeMap<String, (String, bool)>,
}

/// What a run came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// Each thing that must be found, in the order of the set: its id, its mark, and whether the main run found it.
    pub must: Vec<(String, String, bool)>,
    /// How many extras there are.
    pub extras: usize,
    /// The traps that fell.
    pub fallen: Vec<String>,
    /// What more looks at an item found.
    pub looks: BTreeMap<String, Vec<bool>>,
    /// The chats that weren't read to their end.
    pub unread: Vec<String>,
}

impl Counts {
    /// The items that are looked at again: what the last passing run found, this one missed, and nobody changed since.
    pub fn lost(&self, base: Option<&Base>) -> Vec<String> {
        let Some(base) = base else {
            return Vec::new();
        };
        let was_found = |id: &str, mark: &str| {
            let known = base.items.get(id);
            known.is_some_and(|(then, found)| *found && then == mark)
        };
        let lost = self.must.iter();
        let lost = lost.filter(|(id, mark, found)| !found && was_found(id, mark));
        lost.map(|(id, ..)| id.clone()).collect()
    }

    /// Whether most looks at an item found it.
    pub fn settled(&self, id: &str, found: bool) -> bool {
        let more = self.looks.get(id).map_or(&[][..], Vec::as_slice);
        let good = more.iter().chain([&found]).filter(|found| **found).count();
        good * 2 > more.len() + 1
    }

    /// How many were found, by most of their looks.
    pub fn found(&self) -> usize {
        let settled = |(id, _, found): &&(String, String, bool)| self.settled(id, *found);
        self.must.iter().filter(settled).count()
    }

    /// Why the run fails; nothing for one that passes.
    pub fn reasons(&self, base: Option<&Base>) -> Vec<String> {
        let fell = |trap: &String| format!("trap {trap} fell");
        let mut reasons: Vec<String> = self.fallen.iter().map(fell).collect();
        let (found, all) = (self.found(), self.must.len());
        let unread = |chat: &String| format!("{chat} wasn't read to its end");
        reasons.extend(self.unread.iter().map(unread));
        // The share holds for the whole set whenever something in it has nothing to be compared with.
        if self.is_new(base) && found * 5 < all * 4 {
            let least = (all * 4).div_ceil(5);
            reasons.push(format!(
                "found {found} of {all}, at least {least} are needed"
            ));
        }
        if self.extras > EXTRAS {
            let extras = self.extras;
            reasons.push(format!("extra {extras}, at most {EXTRAS} are allowed"));
        }
        for id in self.lost(base) {
            let more = self.looks.get(&id).map_or(&[][..], Vec::as_slice);
            if more.is_empty() && !self.unread.is_empty() {
                reasons.push(format!(
                    "{id} was found in the last passing run and is missed"
                ));
                continue;
            }
            let missed = 1 + more.iter().filter(|found| !**found).count();
            if missed * 2 > LOOKS || more.len() + 1 < LOOKS {
                reasons.push(format!(
                    "{id} was found in the last passing run and is missed in {missed} of {LOOKS} looks"
                ));
            }
        }
        reasons
    }

    fn is_new(&self, base: Option<&Base>) -> bool {
        base.is_none_or(|base| {
            let is_known = |(id, mark, _): &(String, String, bool)| {
                base.items.get(id).is_some_and(|(then, _)| then == mark)
            };
            !self.must.iter().all(is_known)
        })
    }

    /// What the next run is compared with, once this one has passed.
    pub fn base(&self) -> Base {
        let items = self.must.iter().map(|(id, mark, found)| {
            let is_found = self.settled(id, *found);
            (id.clone(), (mark.clone(), is_found))
        });
        Base {
            items: items.collect(),
        }
    }

    /// What was found and wasn't in the last passing run, what is new or changed since, and what is gone.
    pub fn news(&self, base: Option<&Base>) -> Vec<String> {
        let Some(base) = base else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        for (id, mark, found) in &self.must {
            match base.items.get(id) {
                Some((then, was_found)) if then == mark => {
                    if !was_found && self.settled(id, *found) {
                        lines.push(format!("gained {id}"));
                    }
                }
                _ => lines.push(format!("new {id}")),
            }
        }
        let now: BTreeSet<&String> = self.must.iter().map(|(id, ..)| id).collect();
        let gone = base.items.keys().filter(|id| !now.contains(id));
        lines.extend(gone.map(|id| format!("gone {id}")));
        lines
    }
}
