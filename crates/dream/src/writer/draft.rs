//! Memory's files while a night is worked out: one operation is tried on a copy and kept or thrown away whole (V2.5 D3 WR2).

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::sync::Arc;

use svapna_memory::{
    Change, Conflicts, Kind, Lengths, Link, MemoryError, MemoryPath, NodeFile, NodeId, PathKind,
    Record, Rel, Scope, Timestamp, Tombstone, TreeView, limits, title_key,
};

/// A file and the sizes its text gives, which its links don't change.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Known {
    pub(super) node: NodeFile,
    len: Lengths,
}

impl Known {
    pub(super) fn of(node: NodeFile) -> Arc<Self> {
        let len = Lengths::of(&node);
        Arc::new(Self { node, len })
    }
}

/// One scope's files; its root is among the live ones.
#[derive(Debug, Clone, Default)]
struct Folder {
    live: BTreeMap<NodeId, Arc<Known>>,
    bench: BTreeMap<NodeId, Arc<Known>>,
    buried: BTreeMap<NodeId, Arc<Tombstone>>,
}

/// One file: its scope, folder and id.
pub(super) type Place = (Scope, PathKind, NodeId);

#[derive(Debug, Clone, Default)]
pub(super) struct Draft {
    folders: BTreeMap<Scope, Arc<Folder>>,
    /// Every file written or taken since the list was last emptied.
    pub(super) wrote: BTreeSet<Place>,
}

impl Draft {
    /// Every file of a tree the checker accepted.
    pub(super) fn read(tree: &dyn TreeView) -> Result<Self, MemoryError> {
        let mut folders: BTreeMap<Scope, Folder> = BTreeMap::new();
        for path in tree.files().keys() {
            let folder = folders.entry(path.scope().clone()).or_default();
            let id = path.id().clone();
            match tree.record(path)? {
                Some(Record::Node(node)) if path.kind() == PathKind::Bench => {
                    folder.bench.insert(id, Known::of(node));
                }
                Some(Record::Node(node)) => {
                    folder.live.insert(id, Known::of(node));
                }
                Some(Record::Tombstone(tombstone)) => {
                    folder.buried.insert(id, Arc::new(tombstone));
                }
                None => {
                    return Err(MemoryError::NotCanonical {
                        path: path.to_string(),
                        offset: None,
                    });
                }
            }
        }
        let folders = folders.into_iter().map(|(scope, f)| (scope, Arc::new(f)));
        Ok(Self {
            folders: folders.collect(),
            wrote: BTreeSet::new(),
        })
    }

    pub(super) fn scopes(&self) -> impl Iterator<Item = &Scope> {
        self.folders.keys()
    }

    /// A live memory, or a scope's root.
    pub(super) fn live(&self, scope: &Scope, id: &NodeId) -> Option<&NodeFile> {
        self.known(scope, id).map(|known| &known.node)
    }

    pub(super) fn benched(&self, scope: &Scope, id: &NodeId) -> Option<&NodeFile> {
        let known = self.folders.get(scope)?.bench.get(id)?;
        Some(&known.node)
    }

    pub(super) fn buried(&self, scope: &Scope, id: &NodeId) -> Option<&Tombstone> {
        let tombstone = self.folders.get(scope)?.buried.get(id)?;
        Some(tombstone)
    }

    pub(super) fn stones(&self) -> impl Iterator<Item = &Tombstone> {
        let folders = self.folders.values();
        folders.flat_map(|folder| folder.buried.values().map(|stone| &**stone))
    }

    pub(super) fn bench(&self, scope: &Scope) -> impl Iterator<Item = &NodeFile> {
        let folder = self.folders.get(scope);
        let bench = folder.into_iter().flat_map(|folder| folder.bench.values());
        bench.map(|known| &known.node)
    }

    /// The live memories of a scope, its root and its indexes too.
    pub(super) fn all_live(&self, scope: &Scope) -> impl Iterator<Item = &NodeFile> {
        let folder = self.folders.get(scope);
        let live = folder.into_iter().flat_map(|folder| folder.live.values());
        live.map(|known| &known.node)
    }

    /// Whether any scope has a file of this memory that isn't a tombstone.
    pub(super) fn has_file(&self, id: &NodeId) -> bool {
        let mut folders = self.folders.values();
        folders.any(|f| f.live.contains_key(id) || f.bench.contains_key(id))
    }

    fn known(&self, scope: &Scope, id: &NodeId) -> Option<&Arc<Known>> {
        self.folders.get(scope)?.live.get(id)
    }

    /// The memory a link in `scope` leads to, and the scope it is in (M2 LK2).
    fn target(&self, scope: &Scope, id: &NodeId) -> Option<&Arc<Known>> {
        let own = self.known(scope, id);
        own.or_else(|| self.known(&Scope::User, id))
    }

    fn folder(&mut self, scope: &Scope) -> &mut Folder {
        Arc::make_mut(self.folders.entry(scope.clone()).or_default())
    }

    /// The folder of a file that is about to change.
    fn write(&mut self, scope: &Scope, kind: PathKind, id: &NodeId) -> &mut Folder {
        self.wrote.insert((scope.clone(), kind, id.clone()));
        self.folder(scope)
    }

    pub(super) fn put_live(&mut self, scope: &Scope, node: NodeFile) {
        let folder = self.write(scope, PathKind::Node, &node.id);
        folder.live.insert(node.id.clone(), Known::of(node));
    }

    pub(super) fn put_bench(&mut self, scope: &Scope, node: NodeFile) {
        let folder = self.write(scope, PathKind::Bench, &node.id);
        folder.bench.insert(node.id.clone(), Known::of(node));
    }

    pub(super) fn bury(&mut self, scope: &Scope, tombstone: Tombstone) {
        let folder = self.write(scope, PathKind::Tombstone, &tombstone.id);
        folder
            .buried
            .insert(tombstone.id.clone(), Arc::new(tombstone));
    }

    pub(super) fn take_live(&mut self, scope: &Scope, id: &NodeId) -> Option<NodeFile> {
        let known = self.write(scope, PathKind::Node, id).live.remove(id)?;
        Some(known.node.clone())
    }

    pub(super) fn take_bench(&mut self, scope: &Scope, id: &NodeId) -> Option<NodeFile> {
        let known = self.write(scope, PathKind::Bench, id).bench.remove(id)?;
        Some(known.node.clone())
    }

    /// Changes a live file's links; a file whose links stay the same isn't touched.
    pub(super) fn relink(
        &mut self,
        scope: &Scope,
        id: &NodeId,
        change: impl FnOnce(&mut Vec<Link>),
    ) {
        let Some(known) = self.known(scope, id) else {
            return;
        };
        let mut links = known.node.links.clone();
        change(&mut links);
        if links != known.node.links {
            let node = NodeFile {
                links,
                ..known.node.clone()
            };
            self.put_live(scope, node);
        }
    }

    /// The ids a file opens, in order.
    pub(super) fn opens(&self, scope: &Scope, id: &NodeId) -> Vec<NodeId> {
        let node = self.live(scope, id);
        node.map_or_default(|node| node.targets(Rel::Open).cloned().collect())
    }

    /// The live files of every scope that link to `id`, `open` or not.
    pub(super) fn linkers(&self, to: &Scope, id: &NodeId) -> Vec<(Scope, NodeId)> {
        let sees = |scope: &Scope| scope == to || *to == Scope::User;
        let folders = self.folders.iter().filter(|(scope, _)| sees(scope));
        let mut all = Vec::new();
        for (scope, folder) in folders {
            for (from, known) in &folder.live {
                if known.node.links.iter().any(|link| link.to == *id) {
                    all.push((scope.clone(), from.clone()));
                }
            }
        }
        all
    }

    /// The memories of a scope its root reaches, level by level in file order, the root itself first (PL3).
    pub(super) fn reached(&self, scope: &Scope, without: Option<&NodeId>) -> Vec<NodeId> {
        let root = NodeId::root();
        if self.live(scope, &root).is_none() {
            return Vec::new();
        }
        let mut seen = HashSet::from([root.clone()]);
        let mut waiting = VecDeque::from([root]);
        let mut order = Vec::new();
        while let Some(id) = waiting.pop_front() {
            for to in self.opens(scope, &id) {
                let there = Some(&to) != without && self.live(scope, &to).is_some();
                if there && seen.insert(to.clone()) {
                    waiting.push_back(to);
                }
            }
            order.push(id);
        }
        order
    }

    /// How many memories the scope has in `nodes/`, and how many it may have (M2 SZ4).
    pub(super) fn count(&self, scope: &Scope) -> (usize, usize) {
        let live = self.folders.get(scope).map(|folder| &folder.live);
        let nodes = live.map_or(0, |live| live.keys().filter(|id| !id.is_root()).count());
        let most = match scope {
            Scope::User => limits::USER_NODES,
            Scope::Project(_) => limits::PROJECT_NODES,
        };
        (nodes, most)
    }

    /// The live memories of the scope with this title (M2 LK6).
    pub(super) fn titled(&self, scope: &Scope, title: &str) -> impl Iterator<Item = &NodeId> {
        let title = title_key(title);
        let live = self.folders.get(scope).map(|folder| &folder.live);
        let nodes = live.into_iter().flatten().filter(|(id, _)| !id.is_root());
        nodes.filter_map(move |(id, known)| (title_key(&known.node.title) == title).then_some(id))
    }

    /// Whether the file is within M2's limits on links and size, with `extra` more bytes and links kept free (SZ2, SZ5, SZ6).
    pub(super) fn fits(&self, scope: &Scope, id: &NodeId, extra: Option<usize>) -> bool {
        let Some(known) = self.known(scope, id) else {
            return false;
        };
        let opens = || known.node.targets(Rel::Open);
        let entries: usize = opens().filter_map(|to| self.entry(scope, to)).sum();
        let entries = entries + extra.unwrap_or(0);
        if opens().count() + usize::from(extra.is_some()) > limits::OPEN_LINKS {
            return false;
        }
        if id.is_root() {
            return entries
                <= match scope {
                    Scope::User => limits::USER_ROOT_BYTES,
                    Scope::Project(_) => limits::PROJECT_ROOT_BYTES,
                };
        }
        known.node.targets(Rel::Conflicts).count() <= limits::CONFLICT_LINKS
            && known.len.open(entries, self.conflicts(scope, known)) <= limits::OPEN_OUTPUT_BYTES
    }

    fn entry(&self, scope: &Scope, id: &NodeId) -> Option<usize> {
        self.target(scope, id).map(|known| known.len.entry)
    }

    /// The list of conflicts of a file where it is longest (M2 OUT4, SZ5).
    fn conflicts(&self, scope: &Scope, known: &Known) -> Conflicts {
        let id = &known.node.id;
        let entry = |other: &Known| Conflicts::between(&known.node, &other.node, other.len.entry);
        let all = |lines: BTreeMap<NodeId, Conflicts>| {
            lines
                .into_values()
                .fold(Conflicts::default(), Conflicts::and)
        };
        let namers = |from: &Scope| -> BTreeMap<NodeId, Conflicts> {
            let live = self.folders.get(from).map(|folder| &folder.live);
            let live = live.into_iter().flatten();
            let named = live.filter(|(_, k)| k.node.targets(Rel::Conflicts).any(|to| to == id));
            named.map(|(id, k)| (id.clone(), entry(k))).collect()
        };
        let mut shown = namers(scope);
        for to in known.node.targets(Rel::Conflicts) {
            if let Some(other) = self.target(scope, to) {
                shown.insert(to.clone(), entry(other));
            }
        }
        let alone = all(shown);
        if *scope != Scope::User {
            return alone;
        }
        let projects = self.folders.keys().filter(|scope| **scope != Scope::User);
        let views = projects.map(|project| alone.and(all(namers(project))));
        views.max_by_key(|list| list.len()).unwrap_or(alone)
    }

    fn same(&self, base: &Self, (scope, kind, id): &Place) -> bool {
        let (new, old) = (self.folders.get(scope), base.folders.get(scope));
        match kind {
            PathKind::Tombstone => {
                new.and_then(|f| f.buried.get(id)) == old.and_then(|f| f.buried.get(id))
            }
            PathKind::Bench => {
                new.and_then(|f| f.bench.get(id)) == old.and_then(|f| f.bench.get(id))
            }
            PathKind::Root | PathKind::Node => {
                new.and_then(|f| f.live.get(id)) == old.and_then(|f| f.live.get(id))
            }
        }
    }

    /// How many of the files written aren't as in `base`.
    pub(super) fn changed(&self, base: &Self) -> usize {
        let changed = self.wrote.iter().filter(|place| !self.same(base, place));
        changed.count()
    }

    /// Gives every file that isn't as in `base` the time `at`, and all of them as changes, by path.
    pub(super) fn finish(
        &mut self,
        base: &Self,
        at: &Timestamp,
    ) -> Result<Vec<Change>, MemoryError> {
        let wrote = self.wrote.clone();
        let mut changes = Vec::new();
        for place in &wrote {
            if self.same(base, place) {
                continue;
            }
            let (scope, kind, id) = place;
            let path = path_of(scope, *kind, id);
            let folder = self.folder(scope);
            let files = match kind {
                PathKind::Bench => &mut folder.bench,
                _ => &mut folder.live,
            };
            let bytes = if *kind == PathKind::Tombstone {
                let tombstone = folder.buried.get(id);
                tombstone.map(|t| t.to_bytes(&path)).transpose()?
            } else if let Some(known) = files.get_mut(id) {
                let node = NodeFile {
                    updated: at.clone(),
                    ..known.node.clone()
                };
                let bytes = node.to_bytes(&path)?;
                *known = Known::of(node);
                Some(bytes)
            } else {
                None
            };
            changes.push(match bytes {
                Some(bytes) => Change::Put { path, bytes },
                None => Change::Remove { path },
            });
        }
        changes.sort_by(|a, b| a.path().as_str().cmp(b.path().as_str()));
        Ok(changes)
    }

    /// Whether the scope's root reaches each of its live memories (M2 LK5).
    pub(super) fn is_whole(&self, scope: &Scope) -> bool {
        let live = self
            .folders
            .get(scope)
            .map_or(0, |folder| folder.live.len());
        self.reached(scope, None).len() == live
    }
}

/// The file's path; a root is among the live files.
pub(super) fn path_of(scope: &Scope, kind: PathKind, id: &NodeId) -> MemoryPath {
    let of = |make: fn(Scope, NodeId) -> Option<MemoryPath>| make(scope.clone(), id.clone());
    let path = match kind {
        PathKind::Bench => of(MemoryPath::bench),
        PathKind::Tombstone => of(MemoryPath::tombstone),
        PathKind::Root | PathKind::Node => None,
    };
    path.unwrap_or_else(|| MemoryPath::node(scope.clone(), id.clone()))
}

/// The kind a dream's index collects, if it is one.
pub(super) fn holds(node: &NodeFile) -> Option<Kind> {
    node.holds.filter(|_| node.kind == Kind::Index)
}
