//! The decisions that wait for another night, as they are kept in their items (V2.5 D3 WR12).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{
    Date, DeleteReason, Evidence, Hash, MemoryError, NodeFile, NodeId, PathKind, Scope, Source,
};
use svapna_store::ProjectId;

use super::draft::path_of;
use super::op::{Decision, Keep, Op, OpKind, Seen, Ties};
use super::told::WaitsFor;
use crate::change::{Change, Item, ItemStore};
use crate::state::State;
use crate::text;

/// The item's field that holds them.
pub(crate) const WAITING: &str = "waiting";
const CHATS: &str = "chats";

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
            ties: Ties::default(),
        })
    }
}

/// The decisions of earlier nights that wait, and how many can't be read.
#[must_use]
pub fn kept(state: &State) -> (Vec<Decision>, usize) {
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
                    let stored = serde_json::from_value::<Stored>(stored).ok();
                    match stored.and_then(|stored| stored.read(keep.clone())) {
                        Some(decision) => all.push(decision),
                        None => bad += 1,
                    }
                }
            }
        }
    }
    (all, bad)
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

fn bare(id: &NodeId) -> Item {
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
