//! Which files a tree has, found by scope and by id from their names alone (M2 CK7).

use std::collections::{BTreeMap, HashMap};

use crate::check::TreeView;
use crate::ids::NodeId;
use crate::layout::{MemoryPath, PathKind, Scope};

/// One scope's files.
#[derive(Default)]
pub(super) struct Folder<'a> {
    pub(super) files: Vec<&'a MemoryPath>,
    by_id: HashMap<(PathKind, &'a NodeId), &'a MemoryPath>,
}

impl<'a> Folder<'a> {
    pub(super) fn find(&self, kind: PathKind, id: &NodeId) -> Option<&'a MemoryPath> {
        self.by_id.get(&(kind, id)).copied()
    }

    pub(super) fn has(&self, kind: PathKind, id: &NodeId) -> bool {
        self.find(kind, id).is_some()
    }

    pub(super) fn root(&self) -> Option<&'a MemoryPath> {
        self.find(PathKind::Root, &NodeId::root())
    }

    pub(super) fn nodes(&self) -> impl Iterator<Item = &'a MemoryPath> {
        self.files
            .iter()
            .copied()
            .filter(|path| path.kind() == PathKind::Node)
    }
}

/// A tree's files; the roots aren't in `ids`.
pub(super) struct Names<'a> {
    pub(super) scopes: BTreeMap<&'a Scope, Folder<'a>>,
    pub(super) ids: BTreeMap<&'a NodeId, Vec<&'a MemoryPath>>,
    none: Folder<'a>,
}

impl<'a> Names<'a> {
    pub(super) fn of(tree: &'a dyn TreeView) -> Self {
        let mut names = Self {
            scopes: BTreeMap::new(),
            ids: BTreeMap::new(),
            none: Folder::default(),
        };
        for path in tree.files().keys() {
            let folder = names.scopes.entry(path.scope()).or_default();
            folder.files.push(path);
            folder.by_id.insert((path.kind(), path.id()), path);
            if path.kind() != PathKind::Root {
                names.ids.entry(path.id()).or_default().push(path);
            }
        }
        names
    }

    /// The files an id has in any `nodes/` or `bench/`.
    pub(super) fn holding(&self, id: &NodeId) -> impl Iterator<Item = &'a MemoryPath> {
        let paths = self.ids.get(id).into_iter().flatten().copied();
        paths.filter(|path| path.kind() != PathKind::Tombstone)
    }

    /// The files whose code refs an id already had; for a dream's write, what `bench/` holds was never checked (V2.5 D3 CK8).
    pub(super) fn known_refs(
        &self,
        id: &NodeId,
        by_dream: bool,
    ) -> impl Iterator<Item = &'a MemoryPath> {
        let paths = self.holding(id);
        paths.filter(move |path| !by_dream || path.kind() == PathKind::Node)
    }

    /// A scope's files, none when the tree doesn't have it.
    pub(super) fn folder(&self, scope: &Scope) -> &Folder<'a> {
        self.scopes.get(scope).unwrap_or(&self.none)
    }
}
