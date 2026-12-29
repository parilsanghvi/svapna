//! What a dream's write may not do to what is there, whatever its writer got wrong (V2.5 D3 CK5, CK7).

use std::collections::HashSet;

use crate::check::Record;
use crate::check::checker::{Base, CantRead, Run};
use crate::check::found::{Finding, Rule};
use crate::error::MemoryError;
use crate::header::Format;
use crate::ids::NodeId;
use crate::index::is_own_index;
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::node::{Author, NodeFile, Rel};
use crate::tombstone::DeleteReason;

impl<'a> Run<'a> {
    /// CK5 and CK7 for what a scope had, and D3-PR1 G4 for what is new to it.
    pub(super) fn check_dream(
        &mut self,
        scope: &Scope,
        base: &Base<'a>,
    ) -> Result<(), CantRead<'a>> {
        let unlinked = self.left_root(scope, base)?;
        for &path in &base.names.folder(scope).files {
            if matches!(path.kind(), PathKind::Node | PathKind::Bench) {
                self.check_had(scope, base, path, &unlinked)?;
            }
        }
        let files = self.names.folder(scope).files.clone();
        for path in files {
            if !base.names.folder(scope).has(path.kind(), path.id()) && !self.may_add(base, path)? {
                self.found
                    .add(Finding::new(Rule::DreamOwn, "dreamWroteOther", path));
            }
        }
        Ok(())
    }

    /// The nodes the scope's root had as entries and has no more.
    fn left_root(&self, scope: &Scope, base: &Base<'a>) -> Result<HashSet<NodeId>, CantRead<'a>> {
        let (Some(old), Some(now)) = (
            base.names.folder(scope).root(),
            self.names.folder(scope).root(),
        ) else {
            return Ok(HashSet::new());
        };
        let Some(now) = self.headers.get(now) else {
            return Ok(HashSet::new());
        };
        let mut left: HashSet<_> = match read(base.tree.record(old), old)? {
            Some(root) => root.targets(Rel::Open).cloned().collect(),
            None => HashSet::new(),
        };
        for id in now.node.targets(Rel::Open) {
            left.remove(id);
        }
        Ok(left)
    }

    fn check_had(
        &mut self,
        scope: &Scope,
        base: &Base<'a>,
        path: &'a MemoryPath,
        unlinked: &HashSet<NodeId>,
    ) -> Result<(), CantRead<'a>> {
        let id = path.id();
        if !self.is_changed(path) && !unlinked.contains(id) {
            return Ok(());
        }
        let Some(before) = read(base.tree.record(path), path)? else {
            return Ok(());
        };
        let folder = self.names.folder(scope);
        let in_nodes = folder.find(PathKind::Node, id);
        let now = in_nodes.or_else(|| folder.find(PathKind::Bench, id));
        let was_in_nodes = path.kind() == PathKind::Node;
        let stays = was_in_nodes && in_nodes.is_some();
        let of_user = before.author == Author::User || before.protected;
        let mut entry_lost = false;
        if let Some(now) = now
            && let Some(after) = read(self.tree.record(now), now)?
        {
            let lowered = before.format == Format::Two && after.format == Format::One;
            let conflicts_differ = stays
                && (after
                    .targets(Rel::Conflicts)
                    .any(|id| !links(&before, Rel::Conflicts, id))
                    || self.lost_link(scope, &before, &after, Rel::Conflicts));
            entry_lost = stays && of_user && self.lost_link(scope, &before, &after, Rel::Open);
            if approved(&before) != approved(&after) || lowered || conflicts_differ {
                self.found
                    .add(Finding::new(Rule::DreamText, "dreamChangedText", now));
            }
        }
        let left_nodes = was_in_nodes && in_nodes.is_none();
        let left_place = left_nodes || was_in_nodes && unlinked.contains(id);
        let left_bench = path.kind() == PathKind::Bench && in_nodes.is_some();
        let taken = before.author == Author::User && left_bench;
        let place_lost = (before.pinned || of_user) && left_place;
        if place_lost || entry_lost || taken || of_user && now.is_none() {
            self.found
                .add(Finding::new(Rule::DreamKept, "dreamTouchedKept", path));
        }
        Ok(())
    }

    /// Whether a file has lost a link to a node that is still there.
    fn lost_link(&self, scope: &Scope, before: &NodeFile, after: &NodeFile, rel: Rel) -> bool {
        let is_there = |id: &NodeId| {
            [scope, &Scope::User]
                .into_iter()
                .any(|scope| self.names.folder(scope).has(PathKind::Node, id))
        };
        let mut had = before.targets(rel);
        had.any(|id| is_there(id) && !links(after, rel, id))
    }

    /// Whether a dream may add this file: a root, an index of its own, a benched memory it says is its own, or the tombstone of one it may delete.
    fn may_add(&self, base: &Base<'a>, path: &'a MemoryPath) -> Result<bool, CantRead<'a>> {
        Ok(match path.kind() {
            PathKind::Root => true,
            PathKind::Tombstone => self.tombstones.get(path).is_none_or(|tombstone| {
                let own = [
                    DeleteReason::Faded,
                    DeleteReason::Stale,
                    DeleteReason::Dropped,
                ];
                tombstone.reason.iter().all(|reason| own.contains(reason))
            }),
            PathKind::Node | PathKind::Bench if base.names.ids.contains_key(path.id()) => true,
            PathKind::Node | PathKind::Bench => {
                read(self.tree.record(path), path)?.is_none_or(|node| {
                    let by_dream = matches!(node.author, Author::Dream { .. });
                    let placed = path.kind() == PathKind::Bench || is_own_index(&node);
                    let marked = node.pinned || node.protected;
                    by_dream && node.format == Format::Two && placed && !marked
                })
            }
        })
    }
}

fn links(node: &NodeFile, rel: Rel, id: &NodeId) -> bool {
    node.targets(rel).any(|to| to == id)
}

fn read(
    record: Result<Option<Record>, MemoryError>,
    path: &MemoryPath,
) -> Result<Option<NodeFile>, CantRead<'_>> {
    Ok(match record.map_err(|_| CantRead(path))? {
        Some(Record::Node(node)) => Some(node),
        _ => None,
    })
}

/// A node without what a dream may change: its links, its evidence, `updated` and `v`.
fn approved(node: &NodeFile) -> NodeFile {
    NodeFile {
        format: Format::Two,
        links: Vec::new(),
        evidence: Vec::new(),
        updated: node.created.clone(),
        ..node.clone()
    }
}
