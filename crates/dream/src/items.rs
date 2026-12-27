//! The candidate and pending files, and what a list of changes makes of them and of the ledger (D1 N, C4 step 3).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use svapna_memory::Scope;

use crate::change::{Change, Event, Item, ItemStore, Items, is_item};
use crate::error::DreamError;
use crate::files::{Dir, Folders, Stamp, object, versioned};
use crate::ledger::Ledger;
use crate::state::State;
use crate::text::{self, Text as _};

/// The most an items file and a `result.json` may hold (F4).
pub(crate) const ITEMS_CAP: u64 = 8 * 1024 * 1024;

/// One store's file for one scope.
pub(crate) type Place = (ItemStore, Scope);

pub(crate) fn file_name(scope: &Scope) -> String {
    format!("{}.json", scope.text())
}

/// The scope whose file has this name.
pub(crate) fn scope_of(name: &str) -> Option<Scope> {
    Scope::read(name.strip_suffix(".json")?)
}

#[derive(Serialize)]
struct Body<'a> {
    #[serde(with = "text::keys")]
    items: &'a Items,
}

fn read_items(path: &Path, bytes: &[u8]) -> Result<Items, DreamError> {
    let damaged = || DreamError::damaged(path);
    let Some(Value::Object(items)) = object(path, bytes)?.remove("items") else {
        return Err(damaged());
    };
    items
        .into_iter()
        .map(|(id, item)| {
            let id = text::Text::read(&id).ok_or_else(damaged)?;
            match item {
                Value::Object(item) if is_item(&id, &item) => Ok((id, item)),
                _ => Err(damaged()),
            }
        })
        .collect()
}

/// Reads one file; a missing one is empty and has no stamp (F6).
pub(crate) fn load_items(
    folders: &Folders<'_>,
    (store, scope): &Place,
) -> Result<Option<(Items, Stamp)>, DreamError> {
    let (dir, name) = (Dir::Items(*store), file_name(scope));
    let Some((bytes, stamp)) = folders.read(&dir, &name, ITEMS_CAP)? else {
        return Ok(None);
    };
    Ok(Some((
        read_items(&folders.path(&dir, &name), &bytes)?,
        stamp,
    )))
}

/// What a list of changes will write, checked whole before anything is written.
#[derive(Debug)]
pub(crate) struct Plan {
    /// The events whose keys are new, in list order.
    pub(crate) events: Vec<(String, Event)>,
    /// Each file that will differ, in the order the list names them; `None` deletes it (N4).
    pub(crate) files: Vec<(Place, Option<Vec<u8>>)>,
    /// The state afterwards.
    pub(crate) state: State,
}

/// Works out what `changes` make of `state`, whose ledger's keys are known; events are `by` someone and count from `at`.
pub(crate) fn plan(
    folders: &Folders<'_>,
    ledger: &Ledger,
    state: &State,
    changes: Vec<Change>,
    (by, at): (&str, &str),
) -> Result<Plan, DreamError> {
    let mut state = state.clone();
    let mut events = Vec::new();
    let mut new_keys = HashSet::new();
    let mut before: Vec<(Place, Items)> = Vec::new();
    for (index, change) in changes.into_iter().enumerate() {
        let (place, id, item): (Place, _, Option<Item>) = match change {
            Change::Event { key, event } => {
                if let Some(fault) = event.fault(&key, by) {
                    return Err(DreamError::invalid(index, fault));
                }
                if ledger.has(&key) || !new_keys.insert(key.clone()) {
                    continue;
                }
                if !state.ledger.takes(&event) {
                    return Err(DreamError::invalid(index, "its node has no score yet"));
                }
                state.ledger.written(by, at);
                state.ledger.add(&key, event.clone(), at);
                events.push((key, event));
                continue;
            }
            Change::Put {
                store,
                scope,
                id,
                item,
            } => {
                if id.is_root() {
                    return Err(DreamError::invalid(index, "`root` is no item's id"));
                }
                if !is_item(&id, &item) {
                    let fault = "its item needs its own id and its chats";
                    return Err(DreamError::invalid(index, fault));
                }
                ((store, scope), id, Some(item))
            }
            Change::Remove { store, scope, id } => ((store, scope), id, None),
        };
        let items = state.items_mut(place.0).entry(place.1.clone()).or_default();
        if !before.iter().any(|(known, _)| *known == place) {
            before.push((place, items.clone()));
        }
        match item {
            Some(item) => {
                items.insert(id, item);
            }
            None => {
                items.remove(&id);
            }
        }
    }
    let mut files = Vec::new();
    for (place, old) in before {
        let all = state.items_mut(place.0);
        let empty = BTreeMap::new();
        let new = all.get(&place.1).unwrap_or(&empty);
        if *new != old {
            files.push((place.clone(), bytes_of(folders, &place, new)?));
        }
        if new.is_empty() {
            all.remove(&place.1);
        }
    }
    Ok(Plan {
        events,
        files,
        state,
    })
}

/// The file's new bytes, which D1 can read again; `None` when it holds nothing any more.
fn bytes_of(
    folders: &Folders<'_>,
    (store, scope): &Place,
    items: &Items,
) -> Result<Option<Vec<u8>>, DreamError> {
    if items.is_empty() {
        return Ok(None);
    }
    let path = folders.path(&Dir::Items(*store), &file_name(scope));
    let bytes = versioned(&path, &Body { items })?;
    if bytes.len() as u64 > ITEMS_CAP {
        return Err(DreamError::TooLarge { path });
    }
    if read_items(&path, &bytes).is_err() {
        return Err(unreadable());
    }
    Ok(Some(bytes))
}

/// The refusal of what could be written, but not read again.
pub(crate) fn unreadable() -> DreamError {
    DreamError::InvalidChange {
        detail: "it is nested too deep to be read again".to_owned(),
    }
}
