//! What the user did to memory in one commit, read from the trees around it (V2.5 D7 US1).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{
    Action, Actor, Date, LineCommit, MemoryError, MemoryPath, NodeFile, NodeId, PathKind, Record,
    Rel, Scope, TreeView,
};
use svapna_store::rfc3339_utc;

use super::facts::{Act, Did};

/// Whether the commit is the user's own, or an outside change they accepted.
pub(crate) fn is_users(commit: &LineCommit) -> bool {
    commit.trailers.actor == Actor::User
}

/// What the user did in `commit`, made on `day`; one of its files that isn't a memory's gives nothing.
/// # Errors
/// Any [`MemoryError`] of the two trees.
pub fn user_acts(
    commit: &LineCommit,
    day: &Date,
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<Vec<Act>, MemoryError> {
    // An undo writes its own lines, and what it brings back isn't the user's text (D10a UD4).
    if commit.trailers.action == Action::Undo {
        return Ok(Vec::new());
    }
    let at = commit.time.map_or_else(String::new, rfc3339_utc);
    let is_outside = commit.trailers.action == Action::Acknowledge;
    let mut found: BTreeSet<(NodeId, Did)> = BTreeSet::new();
    for (path, now) in changed(before, after)? {
        let id = path.id().clone();
        let then = if before.files().contains_key(&path) {
            before.record(&path)?
        } else {
            None
        };
        let is_pinned = if let Some(Record::Node(then)) = then {
            let is_restored =
                commit.trailers.action == Action::Restore && commit.trailers.restored.contains(&id);
            let did = edits(&then, &now, is_restored, is_outside);
            found.extend(did.into_iter().map(|did| (id.clone(), did)));
            then.pinned
        } else {
            found.insert((id.clone(), came(before, &id)));
            false
        };
        if is_pinned != now.pinned {
            let did = if now.pinned {
                Did::Pinned
            } else {
                Did::Unpinned
            };
            found.insert((id, did));
        }
    }
    // Children that lose their parent by a delete weren't placed.
    if commit.trailers.action != Action::Delete {
        found.extend(
            moved(before, after)?
                .into_iter()
                .map(|id| (id, Did::Placed)),
        );
    }
    let acts = found.into_iter().map(|(node, did)| Act {
        node,
        commit: commit.id,
        at: at.clone(),
        day: day.clone(),
        did,
    });
    let mut acts: Vec<Act> = acts.collect();
    acts.sort_by_key(|act| act.did);
    Ok(acts)
}

/// What was done to a live memory that stays live.
fn edits(then: &NodeFile, now: &NodeFile, is_restored: bool, is_outside: bool) -> Vec<Did> {
    let is_new_text = text(then) != text(now);
    let is_new_code = then.code_refs != now.code_refs;
    let edit = if is_restored {
        Some(Did::Restored { buried: false })
    } else {
        is_new_text.then_some(Did::Reworded)
    };
    // Nothing in a file changed from outside says that the user changed it.
    let placed = is_outside && (is_new_text || is_new_code);
    let rest = [
        is_new_code.then_some(Did::Recoded),
        placed.then_some(Did::Placed),
    ];
    edit.into_iter().chain(rest.into_iter().flatten()).collect()
}

/// How a memory that wasn't live became so.
fn came(before: &dyn TreeView, id: &NodeId) -> Did {
    let has = |kind| {
        let mut files = before.files().keys();
        files.any(|path| path.kind() == kind && path.id() == id)
    };
    if has(PathKind::Tombstone) {
        Did::Restored { buried: true }
    } else if has(PathKind::Bench) {
        Did::Restored { buried: false }
    } else {
        Did::Made
    }
}

/// The scopes in which the commit changed a live memory, an index or a root in more than its evidence (D8 RE4).
/// # Errors
/// Any [`MemoryError`] of the two trees.
pub(crate) fn scopes_changed(
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<BTreeSet<Scope>, MemoryError> {
    let (old, new) = (before.files(), after.files());
    let is_live = |path: &&MemoryPath| matches!(path.kind(), PathKind::Root | PathKind::Node);
    let mut scopes = BTreeSet::new();
    for path in old.keys().chain(new.keys()).filter(is_live) {
        let (then, now) = (old.get(path), new.get(path));
        if scopes.contains(path.scope()) || then.map(|file| file.id) == now.map(|file| file.id) {
            continue;
        }
        let is_same = then.is_some()
            && now.is_some()
            && without_evidence(before, path)? == without_evidence(after, path)?;
        if !is_same {
            scopes.insert(path.scope().clone());
        }
    }
    Ok(scopes)
}

/// The memory without what no task sees of it.
fn without_evidence(
    tree: &dyn TreeView,
    path: &MemoryPath,
) -> Result<Option<NodeFile>, MemoryError> {
    Ok(match tree.record(path)? {
        Some(Record::Node(node)) => Some(NodeFile {
            evidence: Vec::new(),
            updated: node.created.clone(),
            ..node
        }),
        _ => None,
    })
}

/// The live memories that are pinned in `tree`.
/// # Errors
/// Any [`MemoryError`] of the tree.
pub fn pinned_in(tree: &dyn TreeView) -> Result<BTreeSet<NodeId>, MemoryError> {
    let mut pinned = BTreeSet::new();
    for path in tree.files().keys().filter(|path| is_node(path)) {
        if let Some(Record::Node(node)) = tree.record(path)?
            && node.pinned
        {
            pinned.insert(node.id);
        }
    }
    Ok(pinned)
}

fn is_node(path: &MemoryPath) -> bool {
    path.kind() == PathKind::Node
}

/// The live files of `after` that are new or different.
fn changed(
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<BTreeMap<MemoryPath, NodeFile>, MemoryError> {
    let (old, new) = (before.files(), after.files());
    let mut found = BTreeMap::new();
    for (path, file) in new.iter().filter(|(path, _)| is_node(path)) {
        if old.get(path).is_some_and(|then| then.id == file.id) {
            continue;
        }
        if let Some(Record::Node(node)) = after.record(path)? {
            found.insert(path.clone(), node);
        }
    }
    Ok(found)
}

/// The fields whose change is a rewording (US2).
fn text(node: &NodeFile) -> [&str; 4] {
    [&node.title, &node.summary, &node.open_when, &node.body]
}

/// The live memories of `tree`.
pub(crate) fn live(tree: &dyn TreeView) -> BTreeSet<NodeId> {
    let nodes = tree.files().keys().filter(|path| is_node(path));
    nodes.map(|path| path.id().clone()).collect()
}

/// The memories in both trees that are linked from other places than before.
/// # Errors
/// Any [`MemoryError`] of the two trees.
pub(crate) fn moved(
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<BTreeSet<NodeId>, MemoryError> {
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
