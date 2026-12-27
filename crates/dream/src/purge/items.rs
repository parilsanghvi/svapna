//! A deleted chat leaves the candidates, the waiting list and the decisions that wait (V2.5 D10a CD3).

use std::collections::{BTreeSet, HashSet};

use serde_json::Value;
use svapna_memory::{Hash, NodeId, Scope};
use svapna_store::ChatId;

use crate::change::{Change, Item, ItemStore};
use crate::grouping::{Candidate, Rejected, Standing, is_ungrouped};
use crate::reading::item_id;
use crate::state::State;
use crate::writer::{CHATS, WAITING, bare, thin, waiting_hashes};

const CANDIDATE: &str = "candidate";

/// What is left of an item.
enum Rest {
    Same,
    Gone,
    Now(Item),
}

/// Takes one chat out of items.
pub(crate) struct Cleaner<'a> {
    pub(crate) chat: &'a ChatId,
    /// The hashes of evidence that is from it.
    pub(crate) gone: &'a HashSet<Hash>,
}

/// The evidence of every decision that waits.
pub(crate) fn hashes(state: &State) -> HashSet<Hash> {
    let stores = [ItemStore::Candidates, ItemStore::Pending];
    let items = stores
        .into_iter()
        .flat_map(|store| state.items(store).values());
    items
        .flatten()
        .flat_map(|(_, item)| waiting_hashes(item))
        .collect()
}

/// Whether an item says that it rests on the chat.
fn names(item: &Item, chat: &ChatId) -> bool {
    let chats = item.get(CHATS).and_then(Value::as_array);
    chats.is_some_and(|chats| chats.iter().any(|one| one.as_str() == Some(chat.as_str())))
}

fn is_bare(item: &Item) -> bool {
    item.keys().all(|key| key == "id" || key == CHATS)
}

impl Cleaner<'_> {
    /// Every change it takes; the waiting items `ticked` are gone already.
    pub(super) fn changes(&self, state: &State, ticked: &BTreeSet<NodeId>) -> Vec<Change> {
        let (mut changes, mut gone) = (Vec::new(), BTreeSet::new());
        for (scope, items) in &state.candidates {
            for (id, item) in items {
                match self.item((ItemStore::Candidates, id), item) {
                    Rest::Same => {}
                    Rest::Gone => {
                        gone.insert(id);
                        changes.push(remove(ItemStore::Candidates, scope, id));
                    }
                    Rest::Now(item) => changes.push(put(ItemStore::Candidates, scope, id, item)),
                }
            }
        }
        for (scope, items) in &state.pending {
            for (id, item) in items.iter().filter(|(id, _)| !ticked.contains(id)) {
                let (mut now, mut is_changed) = match self.item((ItemStore::Pending, id), item) {
                    Rest::Now(item) => (item, true),
                    Rest::Same | Rest::Gone => (item.clone(), false),
                };
                let owner = now.get(CANDIDATE).and_then(Value::as_str);
                let owner = owner.and_then(NodeId::parse);
                let is_nowhere = |owner: &NodeId| {
                    let mut all = state.candidates.values();
                    !all.any(|items| items.contains_key(owner))
                        && !state.ledger.nodes.contains_key(owner)
                };
                // A cut may have come between the two files.
                if owner.is_some_and(|owner| gone.contains(&owner) || is_nowhere(&owner)) {
                    now.remove(CANDIDATE);
                    is_changed = true;
                }
                if is_changed {
                    changes.push(put(ItemStore::Pending, scope, id, now));
                }
            }
        }
        changes
    }

    /// How many claims go with it.
    pub(crate) fn count(&self, state: &State) -> usize {
        let items = state.candidates.values().flatten();
        let gone = items.filter(|(id, item)| {
            matches!(self.item((ItemStore::Candidates, id), item), Rest::Gone) && !is_waiting(item)
        });
        gone.count()
    }

    fn item(&self, (store, id): (ItemStore, &NodeId), item: &Item) -> Rest {
        let mut own = item.clone();
        let has_waiting = own.remove(WAITING).is_some();
        let mut is_changed = false;
        let mut record = Some(own.clone());
        if store == ItemStore::Candidates {
            match self.record(id, &own) {
                Rest::Same => {}
                Rest::Gone => (record, is_changed) = (None, true),
                Rest::Now(item) => (record, is_changed) = (Some(item), true),
            }
        }
        let mut waiting = item.get(WAITING).cloned();
        if has_waiting && let Some(thinned) = self.thinned(item) {
            is_changed = true;
            for change in thinned.1 {
                if let Change::Put {
                    id: other, item, ..
                } = change
                    && other == *id
                {
                    record = Some(item);
                }
            }
            waiting = Some(thinned.0)
                .filter(|left| !left.is_empty())
                .map(Value::Array);
        }
        if !is_changed {
            return Rest::Same;
        }
        if let Some(waiting) = waiting {
            let mut now = record.unwrap_or_else(|| bare(id));
            let chats = item.get(CHATS).and_then(Value::as_array);
            let chats = chats.into_iter().flatten();
            let others = chats.filter(|one| one.as_str() != Some(self.chat.as_str()));
            now.insert(CHATS.to_owned(), others.cloned().collect());
            now.insert(WAITING.to_owned(), waiting);
            return Rest::Now(now);
        }
        match record {
            Some(record) if !is_bare(&record) => Rest::Now(record),
            _ => Rest::Gone,
        }
    }

    /// The decisions that still wait, and what the others give back, without any verdict.
    fn thinned(&self, item: &Item) -> Option<(Vec<Value>, Vec<Change>)> {
        let clean = |change: Change| match change {
            Change::Put {
                store: ItemStore::Candidates,
                scope,
                id,
                item,
            } => match self.record(&id, &item) {
                Rest::Same => Some(put(ItemStore::Candidates, &scope, &id, item)),
                Rest::Gone => None,
                Rest::Now(item) => Some(put(ItemStore::Candidates, &scope, &id, item)),
            },
            change => Some(change),
        };
        let is_theirs = |hash: &Hash| self.gone.contains(hash);
        let is_named = names(item, self.chat);
        let (waiting, back) = thin(item, (self.chat, is_named), &is_theirs, &clean)?;
        let back = back.into_iter().map(|change| match change {
            Change::Put {
                store,
                scope,
                id,
                item,
            } => {
                let bare = Candidate::read(&id, &item).map(Candidate::without_verdict);
                let item = bare.and_then(Candidate::item_of).unwrap_or(item);
                put(store, &scope, &id, item)
            }
            change => change,
        });
        Some((waiting, back.collect()))
    }

    fn record(&self, id: &NodeId, item: &Item) -> Rest {
        if Rejected::read(id, item).is_some() {
            return Rest::Same;
        }
        if let Some(candidate) = Candidate::read(id, item) {
            if !candidate.rests_on(self.chat) {
                return Rest::Same;
            }
            let left = candidate.without_chat(self.chat);
            return left
                .and_then(Candidate::item_of)
                .map_or(Rest::Gone, Rest::Now);
        }
        if names(item, self.chat) {
            Rest::Gone
        } else {
            Rest::Same
        }
    }
}

/// Whether an item only keeps a place for what waits, or stands for one on the waiting list.
fn is_waiting(item: &Item) -> bool {
    let has_words = is_ungrouped(item) && item.contains_key("observation");
    let mut own = item.clone();
    own.remove(WAITING);
    is_bare(&own) || (is_ungrouped(item) && !has_words)
}

/// The records of memories that a chat took from the bench; a claim with other sources gets a new id, since the old one is a deleted memory's.
pub(super) fn reopened(state: &State, dropped: &HashSet<NodeId>) -> Vec<Change> {
    let mut changes = Vec::new();
    for (scope, items) in &state.candidates {
        for (id, item) in items.iter().filter(|(id, _)| dropped.contains(id)) {
            let Some(candidate) = Candidate::read(id, item) else {
                continue;
            };
            if candidate.state != Standing::Benched {
                continue;
            }
            let in_use = |id: &NodeId| {
                let mut all = state.candidates.values().chain(state.pending.values());
                all.any(|items| items.contains_key(id)) || state.ledger.nodes.contains_key(id)
            };
            let new = item_id(&format!("c:{id}"), in_use);
            changes.push(remove(ItemStore::Candidates, scope, id));
            changes.extend(new.and_then(|new| candidate.reopened(new)?.put()));
        }
    }
    for (scope, items) in &state.pending {
        for (id, item) in items {
            let owner = item.get(CANDIDATE).and_then(Value::as_str);
            if owner
                .and_then(NodeId::parse)
                .is_some_and(|owner| dropped.contains(&owner))
            {
                let mut item = item.clone();
                item.remove(CANDIDATE);
                changes.push(put(ItemStore::Pending, scope, id, item));
            }
        }
    }
    changes
}

fn put(store: ItemStore, scope: &Scope, id: &NodeId, item: Item) -> Change {
    Change::Put {
        store,
        scope: scope.clone(),
        id: id.clone(),
        item,
    }
}

fn remove(store: ItemStore, scope: &Scope, id: &NodeId) -> Change {
    Change::Remove {
        store,
        scope: scope.clone(),
        id: id.clone(),
    }
}
