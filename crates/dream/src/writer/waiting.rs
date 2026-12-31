//! The decisions that wait for another night, as they are kept in their items (V2.5 D3 WR12).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{
    Date, DeleteReason, Evidence, Hash, MemoryError, NodeFile, NodeId, PathKind, Scope, Source,
};
use svapna_store::{ChatId, ProjectId};

use super::draft::path_of;
use super::op::{Decision, Keep, Op, OpKind, Seen, Ties};
use super::told::WaitsFor;
use crate::change::{Change, Event, Item, ItemStore};
use crate::state::State;
use crate::text;

/// The item's field that holds them.
pub(crate) const WAITING: &str = "waiting";
pub(crate) const CHATS: &str = "chats";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    op: OpKind,
    #[serde(with = "text")]
    scope: Scope,
    #[serde(with = "text")]
    id: NodeId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conflicts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    items: Vec<StoredEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    made_on: Option<StoredSeen>,
    matched: BTreeMap<String, Option<String>>,
    own: Vec<Change>,
    back: Vec<Change>,
    refusals: u8,
    why: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    for_want_of_yes: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredSeen {
    file: String,
    text: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredEvidence {
    #[serde(with = "text")]
    date: Date,
    hash: String,
    source: String,
    #[serde(with = "text")]
    project: ProjectId,
    snippet: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    question: Option<String>,
}

impl StoredEvidence {
    fn of(item: &Evidence) -> Self {
        Self {
            date: item.date.clone(),
            hash: item.hash.to_string(),
            source: item.source.as_str().to_owned(),
            project: item.project.clone(),
            snippet: item.snippet.clone(),
            question: item.question.clone(),
        }
    }

    fn read(self) -> Option<Evidence> {
        Some(Evidence {
            hash: Hash::parse(&self.hash)?,
            source: Source::parse(&self.source)?,
            date: self.date,
            project: self.project,
            snippet: self.snippet,
            question: self.question,
        })
    }
}

impl Stored {
    fn of(decision: &Decision, why: &WaitsFor) -> Result<Self, MemoryError> {
        let (op, id, scope) = decision.op.key();
        let hex = |hash: &Hash| hash.to_string();
        let mut stored = Self {
            op,
            file: None,
            conflicts: Vec::new(),
            items: Vec::new(),
            reason: None,
            made_on: decision.made_on.as_ref().map(|seen| StoredSeen {
                file: hex(&seen.file),
                text: hex(&seen.text),
            }),
            matched: decision
                .matched
                .iter()
                .map(|(id, hash)| (id.to_string(), hash.as_ref().map(hex)))
                .collect(),
            own: decision.own.clone(),
            back: decision.back.clone(),
            refusals: decision.refusals,
            why: why.as_str().to_owned(),
            for_want_of_yes: decision.ties.for_want_of_yes,
            scope,
            id,
        };
        match &decision.op {
            Op::Bench { scope, node } => {
                let path = path_of(scope, PathKind::Bench, &node.id);
                let bytes = node.to_bytes(&path)?;
                stored.file = Some(String::from_utf8_lossy(&bytes).into_owned());
            }
            Op::Promote { conflicts, .. } => {
                stored.conflicts = conflicts.iter().map(ToString::to_string).collect();
            }
            Op::AddEvidence { items, .. } => {
                stored.items = items.iter().map(StoredEvidence::of).collect();
            }
            Op::Delete { reason, .. } => stored.reason = Some(reason.as_str().to_owned()),
            Op::BenchStale { .. } | Op::Unbench { .. } | Op::Demote { .. } => {}
        }
        Ok(stored)
    }

    fn read(self, keep: Keep) -> Option<Decision> {
        let (scope, id) = (self.scope, self.id);
        let op = match self.op {
            OpKind::Bench => {
                let path = path_of(&scope, PathKind::Bench, &id);
                let node = NodeFile::parse(&path, self.file?.as_bytes()).ok()?;
                let node = Box::new(node);
                Op::Bench { scope, node }
            }
            OpKind::Promote => {
                let ids = self.conflicts.iter().map(|id| NodeId::parse(id));
                let conflicts = ids.collect::<Option<_>>()?;
                Op::Promote {
                    scope,
                    id,
                    conflicts,
                }
            }
            OpKind::AddEvidence => {
                let items = self.items.into_iter().map(StoredEvidence::read);
                let items = items.collect::<Option<_>>()?;
                Op::AddEvidence { scope, id, items }
            }
            OpKind::Delete => {
                let reason = DeleteReason::parse(&self.reason?)?;
                Op::Delete { scope, id, reason }
            }
            OpKind::BenchStale => Op::BenchStale { scope, id },
            OpKind::Unbench => Op::Unbench { scope, id },
            OpKind::Demote => Op::Demote { scope, id },
        };
        let made_on = match self.made_on {
            Some(seen) => Some(Seen {
                file: Hash::parse(&seen.file)?,
                text: Hash::parse(&seen.text)?,
            }),
            None => None,
        };
        let matched = self.matched.into_iter().map(|(id, hash)| {
            let hash = match hash {
                Some(hash) => Some(Hash::parse(&hash)?),
                None => None,
            };
            Some((NodeId::parse(&id)?, hash))
        });
        Some(Decision {
            op,
            made_on,
            matched: matched.collect::<Option<_>>()?,
            own: self.own,
            back: self.back,
            keep: Some(keep),
            refusals: self.refusals,
            ties: Ties {
                for_want_of_yes: self.for_want_of_yes,
                ..Ties::default()
            },
        })
    }
}

/// The decisions of earlier nights that wait, and how many can't be read.
#[must_use]
pub fn kept(state: &State) -> (Vec<Decision>, usize) {
    let (all, bad) = read(state);
    (all.into_iter().map(|(decision, _)| decision).collect(), bad)
}

/// The decisions that wait, each with the word for why.
pub(super) fn reasons(state: &State) -> Vec<(Decision, String)> {
    read(state).0
}

fn read(state: &State) -> (Vec<(Decision, String)>, usize) {
    let mut all = Vec::new();
    let mut bad = 0;
    for store in [ItemStore::Candidates, ItemStore::Pending] {
        for (scope, items) in state.items(store) {
            for (id, item) in items {
                let mut item = item.clone();
                let waiting = match item.remove(WAITING) {
                    None => continue,
                    Some(Value::Array(waiting)) => waiting,
                    Some(_) => {
                        bad += 1;
                        continue;
                    }
                };
                let keep = Keep {
                    store,
                    scope: scope.clone(),
                    id: id.clone(),
                    item,
                };
                for stored in waiting {
                    match read_one(&keep, stored) {
                        Some(decision) => all.push(decision),
                        None => bad += 1,
                    }
                }
            }
        }
    }
    (all, bad)
}

fn read_one(keep: &Keep, stored: Value) -> Option<(Decision, String)> {
    let stored: Stored = serde_json::from_value(stored).ok()?;
    let why = stored.why.clone();
    Some((stored.read(keep.clone())?, why))
}

/// What waits in a stored item and can't be read, as another svapna may have written it.
pub(crate) fn unread(state: &State, store: ItemStore, scope: &Scope, id: &NodeId) -> Vec<Value> {
    let items = state.items(store).get(scope);
    let Some(item) = items.and_then(|items| items.get(id)) else {
        return Vec::new();
    };
    let keep = Keep {
        store,
        scope: scope.clone(),
        id: id.clone(),
        item: bare(id),
    };
    match item.get(WAITING) {
        None => Vec::new(),
        Some(Value::Array(all)) => {
            let odd = all
                .iter()
                .filter(|one| read_one(&keep, (*one).clone()).is_none());
            odd.cloned().collect()
        }
        Some(odd) => vec![odd.clone()],
    }
}

/// The change with what waits there and can't be read, so that a svapna that can still finds it (WR12).
pub(super) fn with_unread(state: &State, mut change: Change) -> Change {
    let Change::Put {
        store,
        scope,
        id,
        item,
    } = &mut change
    else {
        return change;
    };
    keep_unread(item, unread(state, *store, scope, id));
    change
}

fn keep_unread(item: &mut Item, odd: Vec<Value>) {
    if odd.is_empty() {
        return;
    }
    let mut all = match item.remove(WAITING) {
        Some(Value::Array(all)) => all,
        _ => Vec::new(),
    };
    let new: Vec<_> = odd.into_iter().filter(|one| !all.contains(one)).collect();
    all.extend(new);
    item.insert(WAITING.to_owned(), Value::Array(all));
}

impl Stored {
    /// The memory that a decision would put on the bench.
    fn node(&self) -> Option<NodeFile> {
        let path = path_of(&self.scope, PathKind::Bench, &self.id);
        NodeFile::parse(&path, self.file.as_ref()?.as_bytes()).ok()
    }
}

fn stored(item: &Item) -> impl Iterator<Item = &Value> {
    let all = item.get(WAITING).and_then(Value::as_array);
    all.into_iter().flatten()
}

/// The hashes of the evidence in an item's decisions.
pub(crate) fn hashes(item: &Item) -> HashSet<Hash> {
    let mut hashes = HashSet::new();
    for one in stored(item) {
        let Ok(one) = Stored::deserialize(one) else {
            continue;
        };
        hashes.extend(one.items.iter().filter_map(|item| Hash::parse(&item.hash)));
        let node = one.node().into_iter();
        hashes.extend(node.flat_map(|node| node.evidence).map(|item| item.hash));
    }
    hashes
}

/// An item's decisions without a deleted chat, and what the dropped ones give back; none when it is in none of them (V2.5 D10a CD3).
pub(crate) fn thin(
    item: &Item,
    (chat, is_named): (&ChatId, bool),
    is_theirs: &dyn Fn(&Hash) -> bool,
    clean: &dyn Fn(Change) -> Option<Change>,
) -> Option<(Vec<Value>, Vec<Change>)> {
    let is_others = |change: &Change| !matches!(change, Change::Event { event: Event::Source { chat: said, .. }, .. } if said == chat);
    let (mut left, mut given_back, mut is_changed) = (Vec::new(), Vec::new(), false);
    for raw in stored(item) {
        let Ok(mut one) = Stored::deserialize(raw) else {
            // Nobody can tell what is in it.
            is_changed |= is_named;
            left.extend((!is_named).then(|| raw.clone()));
            continue;
        };
        let before = serde_json::to_value(&one).unwrap_or_default();
        let had_any = !one.items.is_empty();
        let is_other =
            |item: &StoredEvidence| !Hash::parse(&item.hash).is_some_and(|hash| is_theirs(&hash));
        one.items.retain(is_other);
        let own = one.own.into_iter().filter(is_others);
        one.own = own.filter_map(clean).collect();
        one.back = one.back.into_iter().filter_map(clean).collect();
        let node = one.node();
        let rests = node.is_some_and(|node| node.evidence.iter().any(|item| is_theirs(&item.hash)));
        if rests || (had_any && one.items.is_empty()) {
            is_changed = true;
            given_back.append(&mut one.back);
            continue;
        }
        let after = serde_json::to_value(&one).unwrap_or_default();
        if after == before {
            left.push(raw.clone());
        } else {
            is_changed = true;
            left.push(after);
        }
    }
    is_changed.then_some((left, given_back))
}

/// Adds the evidence of a second decision about the same memory to the first; `false` for anything else.
pub(super) fn join(first: &mut Decision, second: &Decision) -> bool {
    let (Op::AddEvidence { items, .. }, Op::AddEvidence { items: more, .. }) =
        (&mut first.op, &second.op)
    else {
        return false;
    };
    for item in more {
        if !items.iter().any(|known| known.hash == item.hash) {
            items.push(item.clone());
        }
    }
    first.own.extend(second.own.iter().cloned());
    first.back.extend(second.back.iter().cloned());
    if let Some(more) = &second.ties.again {
        let own = first.ties.again.get_or_insert_default();
        own.extend(more.iter().cloned());
    }
    first.refusals = first.refusals.max(second.refusals);
    match (&mut first.keep, &second.keep) {
        (Some(keep), Some(more)) => add_chats(&mut keep.item, &more.item),
        (None, Some(more)) => first.keep = Some(more.clone()),
        _ => {}
    }
    true
}

fn add_chats(item: &mut Item, more: &Item) {
    let Some(Value::Array(more)) = more.get(CHATS) else {
        return;
    };
    if let Some(Value::Array(chats)) = item.get_mut(CHATS) {
        let new = more.iter().filter(|chat| !chats.contains(chat)).cloned();
        let new: Vec<_> = new.collect();
        chats.extend(new);
    }
}

type Place = (ItemStore, Scope, NodeId);

/// The items' changes after the night: what waits is in its item, and nothing else is.
pub(super) fn settle(
    state: &State,
    decisions: &[Decision],
    own: &[Change],
    waits: Vec<(Decision, WaitsFor)>,
) -> Result<Vec<Change>, MemoryError> {
    let last = |place: &Place| {
        own.iter().rev().find(|change| match change {
            Change::Put {
                store, scope, id, ..
            }
            | Change::Remove { store, scope, id } => {
                (store, scope, id) == (&place.0, &place.1, &place.2)
            }
            Change::Event { .. } => false,
        })
    };
    let mut items: BTreeMap<Place, (Item, Vec<(Decision, WaitsFor)>)> = BTreeMap::new();
    for (decision, why) in waits {
        let Some(keep) = &decision.keep else {
            continue;
        };
        let place = (keep.store, keep.scope.clone(), keep.id.clone());
        let (item, kept) = items.entry(place.clone()).or_insert_with(|| {
            let item = match last(&place) {
                Some(Change::Put { item, .. }) => item.clone(),
                Some(_) => bare(&keep.id),
                None => keep.item.clone(),
            };
            (item, Vec::new())
        });
        add_chats(item, &keep.item);
        let key = decision.op.key();
        let other = kept.iter_mut().find(|(other, _)| other.op.key() == key);
        if !other.is_some_and(|(other, _)| join(other, &decision)) {
            kept.push((decision, why));
        }
    }
    let mut changes = Vec::new();
    for keep in decisions
        .iter()
        .filter_map(|decision| decision.keep.as_ref())
    {
        let place = (keep.store, keep.scope.clone(), keep.id.clone());
        let stored = state.items(keep.store).get(&keep.scope);
        let stored = stored.and_then(|items| items.get(&keep.id));
        let Some(stored) = stored.filter(|item| item.contains_key(WAITING)) else {
            continue;
        };
        if !items.contains_key(&place) && last(&place).is_none() {
            let mut item = stored.clone();
            item.remove(WAITING);
            keep_unread(&mut item, unread(state, place.0, &place.1, &place.2));
            changes.push(change(place, item));
        }
    }
    changes.dedup();
    for (place, (mut item, kept)) in items {
        let stored = kept.iter().map(|(decision, why)| {
            let stored = Stored::of(decision, why)?;
            Ok(serde_json::to_value(stored).unwrap_or_default())
        });
        let stored = stored.collect::<Result<Vec<_>, MemoryError>>()?;
        item.insert(WAITING.to_owned(), Value::Array(stored));
        changes.push(change(place, item));
    }
    Ok(changes)
}

/// An item that only keeps a place for what waits.
pub(crate) fn bare(id: &NodeId) -> Item {
    let mut item = Map::new();
    item.insert("id".to_owned(), Value::String(id.to_string()));
    item.insert(CHATS.to_owned(), Value::Array(Vec::new()));
    item
}

/// An item with nothing but what the store itself needs goes.
fn change((store, scope, id): Place, item: Item) -> Change {
    if item.keys().all(|key| key == "id" || key == CHATS) {
        Change::Remove { store, scope, id }
    } else {
        Change::Put {
            store,
            scope,
            id,
            item,
        }
    }
}
