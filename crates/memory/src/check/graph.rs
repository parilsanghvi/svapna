//! The rules on how files fit together: links, reachability, titles, and what may leave a tree (M2 LK).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use crate::Action;
use crate::check::checker::{Base, CantRead, Run};
use crate::check::found::{Finding, Rule};
use crate::check::names::Folder;
use crate::check::{Detail, Record};
use crate::ids::NodeId;
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::limits;
use crate::node::Rel;
use crate::tombstone::Tombstone;

impl<'a> Run<'a> {
    /// LK1, over the whole tree.
    pub(super) fn check_ids(&mut self) {
        for paths in self.names.ids.values() {
            if let [first, _, ..] = paths[..] {
                let all = paths.iter().map(ToString::to_string).collect();
                let twice = Finding::new(Rule::UniqueIds, "duplicateId", first);
                self.found.add(twice.detail(Detail::Paths(all)));
            }
        }
    }

    /// LK2 for a scope's root and nodes.
    pub(super) fn check_targets(&mut self, scope: &Scope) {
        let sources = &self.names.folder(scope).files;
        for &path in sources {
            if !matches!(path.kind(), PathKind::Root | PathKind::Node) {
                continue;
            }
            let Some(header) = self.headers.get(path) else {
                continue;
            };
            for (n, link) in header.node.links.iter().enumerate() {
                if let Some(code) = self.refused_target(scope, &link.to) {
                    let refused = Finding::new(Rule::LinkTargets, code, path).index(n);
                    let detail = Detail::Target(link.to.clone());
                    self.found.add(refused.detail(detail));
                }
            }
        }
    }

    fn refused_target(&self, from: &Scope, to: &NodeId) -> Option<&'static str> {
        if to.is_root() {
            return Some("linkToRoot");
        }
        let in_nodes = |scope| self.names.folder(scope).has(PathKind::Node, to);
        if in_nodes(from) || in_nodes(&Scope::User) {
            return None;
        }
        let Some(paths) = self.names.ids.get(to) else {
            return Some("linkTargetMissing");
        };
        let mut kinds = [false; 2];
        for path in paths {
            kinds[0] |= path.kind() == PathKind::Bench;
            kinds[1] |= path.kind() == PathKind::Tombstone;
        }
        Some(match (kinds, from) {
            ([true, _], _) => "linkToBench",
            ([_, true], _) => "linkToTombstone",
            (_, Scope::Project(_)) => "linkToOtherProject",
            (_, Scope::User) => "userLinksToProject",
        })
    }

    /// LK5: every node is reached from its own scope's root.
    pub(super) fn check_reach(&mut self, scope: &Scope) {
        if self.broken.contains(scope) {
            return;
        }
        let folder = self.names.folder(scope);
        let Some(root) = folder.root() else {
            if folder.nodes().next().is_some() {
                let missing = Cow::Owned(MemoryPath::root(scope.clone()).to_string());
                let missing = Finding::at(Rule::Orphans, "rootMissing", missing);
                self.found.add(missing);
            }
            return;
        };
        let mut reached = HashSet::new();
        let mut waiting = vec![root];
        while let Some(path) = waiting.pop() {
            let Some(header) = self.headers.get(path) else {
                continue;
            };
            for to in header.node.targets(Rel::Open) {
                if let Some(next) = folder.find(PathKind::Node, to)
                    && reached.insert(next)
                {
                    waiting.push(next);
                }
            }
        }
        for path in folder.nodes().filter(|path| !reached.contains(path)) {
            self.found.add(Finding::new(Rule::Orphans, "orphan", path));
        }
    }

    /// LK6.
    pub(super) fn check_titles(&mut self, scope: &Scope) {
        let mut titles: BTreeMap<String, Vec<&'a MemoryPath>> = BTreeMap::new();
        for path in self.names.folder(scope).nodes() {
            if let Some(header) = self.headers.get(path) {
                let title = title_key(&header.node.title);
                titles.entry(title).or_default().push(path);
            }
        }
        for paths in titles.values() {
            if let [first, _, ..] = paths[..] {
                let ids = paths.iter().map(|path| path.id().clone()).collect();
                let twice = Finding::new(Rule::UniqueTitles, "duplicateTitle", first);
                self.found.add(twice.detail(Detail::Ids(ids)));
            }
        }
    }

    /// SZ4.
    pub(super) fn check_scope_count(&mut self, scope: &Scope) {
        let limit = match scope {
            Scope::User => limits::USER_NODES,
            Scope::Project(_) => limits::PROJECT_NODES,
        };
        let actual = self.names.folder(scope).nodes().count();
        if actual > limit {
            let folder = Cow::Owned(scope.folder());
            let detail = Detail::TooMany {
                what: "nodes",
                limit,
                actual,
            };
            let too_many = Finding::at(Rule::ScopeCounts, "tooMany", folder);
            self.found.add(too_many.detail(detail));
        }
    }

    /// LK7 to LK9: what a scope had, against what it has now.
    pub(super) fn check_kept(
        &mut self,
        scope: &Scope,
        base: &Base<'a>,
    ) -> Result<(), CantRead<'a>> {
        let old = base.names.folder(scope);
        if let (Some(root), None) = (old.root(), self.names.folder(scope).root()) {
            self.found
                .add(Finding::new(Rule::RootKept, "rootRemoved", root));
        }
        let mut gone = HashSet::new();
        for &path in &old.files {
            if path.kind() == PathKind::Root || self.is_in(scope, path.id()) {
                continue;
            }
            if gone.insert(path.id()) {
                let code = if self.names.ids.contains_key(path.id()) {
                    "idMoved"
                } else {
                    "idVanished"
                };
                self.found.add(Finding::new(Rule::IdsKept, code, path));
            }
        }
        self.check_tombstones(scope, old, base)
    }

    fn is_in(&self, scope: &Scope, id: &NodeId) -> bool {
        let folder = self.names.folder(scope);
        [PathKind::Node, PathKind::Bench, PathKind::Tombstone]
            .into_iter()
            .any(|kind| folder.has(kind, id))
    }

    /// LK9, for ids that are still in the scope or are new to it.
    fn check_tombstones(
        &mut self,
        scope: &Scope,
        old: &Folder<'a>,
        base: &Base<'a>,
    ) -> Result<(), CantRead<'a>> {
        let live = |folder: &Folder<'a>, id| {
            let node = folder.find(PathKind::Node, id);
            node.or_else(|| folder.find(PathKind::Bench, id))
        };
        let is_tombstone = |path: &&&MemoryPath| path.kind() == PathKind::Tombstone;
        for &path in old.files.iter().filter(is_tombstone) {
            let now = self.names.folder(scope);
            let changed = if now.has(PathKind::Tombstone, path.id()) {
                self.is_changed(path)
            } else {
                let is_back = |kind| now.has(kind, path.id());
                let restored = !self.is_by(Action::Dream) && is_back(PathKind::Node)
                    || self.is_by(Action::Undo) && is_back(PathKind::Bench);
                self.is_in(scope, path.id()) && !restored
            };
            if changed {
                self.found
                    .add(Finding::new(Rule::Tombstones, "tombstoneChanged", path));
            }
        }
        let new: Vec<_> = self
            .names
            .folder(scope)
            .files
            .iter()
            .copied()
            .filter(|path| path.kind() == PathKind::Tombstone)
            .collect();
        for path in new {
            let id = path.id();
            let was_live = live(old, id);
            let is_live = live(self.names.folder(scope), id).is_some();
            let was_here = old.has(PathKind::Tombstone, id);
            let matches = match was_live {
                Some(node) if !is_live => self.is_of_node(path, base, node)?,
                Some(_) => true,
                None => was_here || self.was_moved(scope, id, base),
            };
            if !matches {
                self.found
                    .add(Finding::new(Rule::Tombstones, "tombstoneMismatch", path));
            }
        }
        Ok(())
    }

    /// Whether the base had the id elsewhere and it has left there, which `idMoved` already says.
    fn was_moved(&self, scope: &Scope, id: &NodeId, base: &Base<'a>) -> bool {
        let before = base.names.ids.get(id).into_iter().flatten();
        before
            .map(|path| path.scope())
            .any(|from| from != scope && !self.is_in(from, id))
    }

    /// Whether a tombstone is the one the base's node gives; one that doesn't parse has its own problem.
    fn is_of_node(
        &self,
        path: &MemoryPath,
        base: &Base<'a>,
        node: &'a MemoryPath,
    ) -> Result<bool, CantRead<'a>> {
        let Some(tombstone) = self.tombstones.get(path) else {
            return Ok(true);
        };
        let Some(Record::Node(node)) = base.tree.record(node).map_err(|_| CantRead(node))? else {
            return Ok(true);
        };
        let Tombstone {
            deleted, reason, ..
        } = tombstone;
        Ok(*tombstone == Tombstone::because(&node, deleted.clone(), reason.clone()))
    }
}

/// What two titles of one scope may not share (LK6).
#[must_use]
pub fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}
