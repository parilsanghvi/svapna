//! What the user did to memory in one commit, read from the trees around it (V2.5 D7 US1).

use std::collections::BTreeSet;

use svapna_memory::{
    Action, Actor, Date, LineCommit, MemoryError, MemoryPath, NodeId, PathKind, Record, Rel,
    TreeView,
};

use crate::change::{Change, Event};

/// Whether the commit is the user's own; children that lose a parent by a delete weren't placed.
pub(super) fn is_users(commit: &LineCommit) -> bool {
    commit.trailers.actor == Actor::User && commit.trailers.action != Action::Delete
}

/// The ledger's events for what the user did in `commit`, made on `day`.
/// # Errors
/// Any [`MemoryError`] of the two trees.
pub(super) fn user_changes(
    commit: &LineCommit,
    day: &Date,
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<Vec<Change>, MemoryError> {
    let placed = moved(before, after)?.into_iter().map(|node| Change::Event {
        key: format!("placedByUser:{node}:{}", commit.id),
        event: Event::PlacedByUser {
            node,
            day: day.clone(),
        },
    });
    Ok(placed.collect())
}

/// The memories in both trees that are linked from other places than before.
fn moved(before: &dyn TreeView, after: &dyn TreeView) -> Result<BTreeSet<NodeId>, MemoryError> {
    let (old, new) = (before.files(), after.files());
    let is_linker = |path: &&MemoryPath| matches!(path.kind(), PathKind::Root | PathKind::Node);
    let linkers: BTreeSet<_> = old.keys().chain(new.keys()).filter(is_linker).collect();
    let mut moved = BTreeSet::new();
    for path in linkers {
        let (then, now) = (old.get(path), new.get(path));
        if then.map(|file| file.id) == now.map(|file| file.id) {
            continue;
        }
        let then = opens(before, path)?;
        moved.extend(then.symmetric_difference(&opens(after, path)?).cloned());
    }
    let live = |tree: &dyn TreeView| -> BTreeSet<NodeId> {
        let nodes = tree.files().keys();
        let nodes = nodes.filter(|path| path.kind() == PathKind::Node);
        nodes.map(|path| path.id().clone()).collect()
    };
    let (old, new) = (live(before), live(after));
    moved.retain(|id| old.contains(id) && new.contains(id));
    Ok(moved)
}

fn opens(tree: &dyn TreeView, path: &MemoryPath) -> Result<BTreeSet<NodeId>, MemoryError> {
    if !tree.files().contains_key(path) {
        return Ok(BTreeSet::new());
    }
    Ok(match tree.record(path)? {
        Some(Record::Node(node)) => node.targets(Rel::Open).cloned().collect(),
        _ => BTreeSet::new(),
    })
}
