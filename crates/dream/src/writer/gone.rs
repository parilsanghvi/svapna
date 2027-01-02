//! What a deleted chat takes out of memory (V2.5 D10a CD2).

use std::collections::BTreeSet;
use std::time::SystemTime;

use svapna_memory::{
    Change, DeleteReason, Hash, MemoryError, NodeFile, NodeId, RedactionValues, Scope, Timestamp,
    Tombstone, TreeView,
};

use super::draft::Draft;
use super::place::Placer;
use super::shelf::Shelf;
use super::undo::texts;
use crate::debate::{LOGIC, holds_secret};
use crate::purge::Behind;

/// A memory on the bench without what it has from the chat.
fn thinned(node: &NodeFile, gone: &[Hash]) -> NodeFile {
    let mut node = node.clone();
    node.evidence.retain(|item| !gone.contains(&item.hash));
    node
}

/// How many of those that only lose a source [`without`] takes out for a secret in the rest of them.
pub fn held_back(shelf: &Shelf, behind: &Behind, values: &RedactionValues) -> usize {
    let nodes = behind.thinned.iter().filter_map(|(scope, id, gone)| {
        let node = shelf.benched_in(scope, id)?;
        Some(thinned(node, gone))
    });
    nodes
        .filter(|node| holds_secret(texts(node), values))
        .count()
}

/// Takes out what `behind` names, and what is on the bench with one of `values` in the rest of it; every memory that stays keeps or gets a place, for which `spare` are the ids of new indexes.
/// # Errors
/// Any [`MemoryError`] of the tree, or of a file that would be over its cap.
pub fn without(
    tree: &dyn TreeView,
    behind: &Behind,
    spare: Vec<NodeId>,
    values: &RedactionValues,
    at: SystemTime,
) -> Result<Vec<Change>, MemoryError> {
    let base = Draft::read(tree)?;
    let at = Timestamp::at(at);
    let mut draft = base.clone();
    let mut placer = Placer {
        ids: spare,
        dream_logic: LOGIC,
        at: &at,
    };
    let ticked = behind
        .listed
        .iter()
        .map(|one| (&one.scope, &one.id, DeleteReason::UserDeleted));
    let dropped = behind
        .dropped
        .iter()
        .map(|(scope, id)| (scope, id, DeleteReason::Dropped));
    let mut scopes = BTreeSet::<&Scope>::new();
    for (scope, id, reason) in ticked.chain(dropped) {
        let node = if let Some(node) = draft.live(scope, id).cloned() {
            // A child that finds no place now gets one below.
            let _ = placer.leave(&mut draft, scope, id);
            scopes.insert(scope);
            node
        } else if let Some(node) = draft.take_bench(scope, id) {
            node
        } else {
            continue;
        };
        draft.bury(scope, Tombstone::because(&node, at.clone(), vec![reason]));
    }
    for scope in scopes {
        placer.place_lost(&mut draft, scope, true);
    }
    for (scope, id, gone) in &behind.thinned {
        if let Some(node) = draft.benched(scope, id) {
            let node = thinned(node, gone);
            // No file with a secret in it may be written again.
            if holds_secret(texts(&node), values) {
                draft.take_bench(scope, id);
                let reason = vec![DeleteReason::Dropped];
                draft.bury(scope, Tombstone::because(&node, at.clone(), reason));
            } else {
                draft.put_bench(scope, node);
            }
        }
    }
    draft.finish(&base, &at)
}
