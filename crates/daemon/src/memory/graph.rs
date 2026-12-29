//! Memory's files at one commit and how their links hold them together (M4 OP6 to OP8).

use std::collections::{HashMap, VecDeque};
use std::ops::Deref;
use std::sync::Arc;

use svapna_memory::{
    Hash, Header, MemoryError, MemoryPath, NodeFile, NodeId, PathKind, Record, Rel, Scope, TreeView,
};

/// A node without its body where a header was at hand, and whole where it had to be read (RD8).
pub(super) enum Known {
    Kept(Arc<Header>),
    Read(Box<NodeFile>),
}

impl Deref for Known {
    type Target = NodeFile;

    fn deref(&self) -> &NodeFile {
        match self {
            Self::Kept(header) => &header.node,
            Self::Read(node) => node,
        }
    }
}

/// One tree, with the headers of its blobs that are at hand.
pub struct Graph<'a> {
    tree: &'a dyn TreeView,
    kept: &'a dyn Fn(Hash) -> Option<Arc<Header>>,
}

impl<'a> Graph<'a> {
    /// `kept` gives a blob's header when it was read before; `None` always works too.
    #[must_use]
    pub fn new(tree: &'a dyn TreeView, kept: &'a dyn Fn(Hash) -> Option<Arc<Header>>) -> Self {
        Self { tree, kept }
    }

    /// The tree itself.
    pub(super) const fn tree(&self) -> &'a dyn TreeView {
        self.tree
    }

    /// The memory's file on the bench, when it has none among the live ones (V2.5 D10a SM6).
    pub(super) fn benched(&self, scope: &Scope, id: &NodeId) -> Option<MemoryPath> {
        let is_live = self.has(&MemoryPath::node(scope.clone(), id.clone()));
        let path = MemoryPath::bench(scope.clone(), id.clone());
        path.filter(|path| !is_live && self.has(path))
    }

    pub(super) fn has(&self, path: &MemoryPath) -> bool {
        self.tree.files().contains_key(path)
    }

    /// Whether the id has a tombstone in this scope.
    pub(super) fn is_deleted(&self, scope: &Scope, id: &NodeId) -> bool {
        MemoryPath::tombstone(scope.clone(), id.clone()).is_some_and(|path| self.has(&path))
    }

    /// The title a deleted memory of any scope had.
    pub(super) fn deleted_title(&self, id: &NodeId) -> Result<Option<String>, MemoryError> {
        let Some(path) = self.find(PathKind::Tombstone, id) else {
            return Ok(None);
        };
        Ok(match self.tree.record(path)? {
            Some(Record::Tombstone(tombstone)) => Some(tombstone.title),
            Some(Record::Node(_)) | None => None,
        })
    }

    /// Whether any scope has this memory.
    pub(super) fn has_memory(&self, id: &NodeId) -> bool {
        self.find(PathKind::Node, id).is_some()
    }

    fn find(&self, kind: PathKind, id: &NodeId) -> Option<&MemoryPath> {
        let mut paths = self.tree.files().keys();
        paths.find(|path| path.kind() == kind && path.id() == id)
    }

    /// Every root and memory, by path.
    pub(super) fn linkers(&self) -> impl Iterator<Item = &MemoryPath> {
        let paths = self.tree.files().keys();
        paths.filter(|path| matches!(path.kind(), PathKind::Root | PathKind::Node))
    }

    /// A scope's root and memories, by path.
    pub(super) fn linkers_of(&self, scope: &Scope) -> impl Iterator<Item = &MemoryPath> {
        self.linkers().filter(move |path| path.scope() == scope)
    }

    /// The whole file.
    pub(super) fn node(&self, path: &MemoryPath) -> Result<NodeFile, MemoryError> {
        match self.tree.record(path)? {
            Some(Record::Node(node)) => Ok(node),
            Some(Record::Tombstone(_)) | None => Err(MemoryError::NotCanonical {
                path: path.to_string(),
                offset: None,
            }),
        }
    }

    /// The file, perhaps without its body.
    pub(super) fn header(&self, path: &MemoryPath) -> Result<Known, MemoryError> {
        let file = self.tree.files().get(path);
        if let Some(header) = file.and_then(|file| (self.kept)(file.id)) {
            return Ok(Known::Kept(header));
        }
        self.node(path).map(|node| Known::Read(Box::new(node)))
    }

    /// How many `open` links each memory of the scope is from its root, never through `without`; what no path reaches is left out.
    pub(super) fn distances(
        &self,
        scope: &Scope,
        without: Option<&NodeId>,
    ) -> Result<HashMap<NodeId, usize>, MemoryError> {
        let root = MemoryPath::root(scope.clone());
        let mut found = HashMap::new();
        if !self.has(&root) {
            return Ok(found);
        }
        found.insert(NodeId::root(), 0);
        let mut waiting = VecDeque::from([(root, 0)]);
        while let Some((path, distance)) = waiting.pop_front() {
            for link in &self.header(&path)?.links {
                let next = MemoryPath::node(scope.clone(), link.to.clone());
                if link.rel == Rel::Open
                    && Some(&link.to) != without
                    && !found.contains_key(&link.to)
                    && self.has(&next)
                {
                    found.insert(link.to.clone(), distance + 1);
                    waiting.push_back((next, distance + 1));
                }
            }
        }
        Ok(found)
    }

    /// Every memory of the scope that only `id` leads to from the root, by id (OP6).
    pub(super) fn orphans(&self, scope: &Scope, id: &NodeId) -> Result<Vec<NodeId>, MemoryError> {
        let reached = self.distances(scope, Some(id))?;
        let memories = self
            .linkers_of(scope)
            .filter(|path| path.kind() == PathKind::Node)
            .map(MemoryPath::id);
        let mut orphans: Vec<_> = memories
            .filter(|other| *other != id && !reached.contains_key(other))
            .cloned()
            .collect();
        orphans.sort();
        Ok(orphans)
    }

    /// What in the scope links `id` with `open`, without the files that can't be read as memory.
    pub(super) fn open_parents(
        &self,
        scope: &Scope,
        id: &NodeId,
    ) -> Result<Vec<NodeId>, MemoryError> {
        let mut parents = Vec::new();
        for path in self.linkers_of(scope) {
            match self.header(path) {
                Ok(node) if opens(&node, id) => parents.push(path.id().clone()),
                Err(error) if is_failure(&error) => return Err(error),
                Ok(_) | Err(_) => {}
            }
        }
        Ok(parents)
    }

    /// Puts ids in order of how near the root they are, ties by id.
    pub(super) fn nearest_first(
        &self,
        scope: &Scope,
        mut ids: Vec<NodeId>,
    ) -> Result<Vec<NodeId>, MemoryError> {
        let distances = self.distances(scope, None)?;
        let far = |id: &NodeId| distances.get(id).copied().unwrap_or(usize::MAX);
        ids.sort_by(|a, b| (far(a), a).cmp(&(far(b), b)));
        Ok(ids)
    }
}

/// Whether a read failed for a reason other than what the file holds.
pub(super) fn is_failure(error: &MemoryError) -> bool {
    matches!(
        error,
        MemoryError::NotNow { .. }
            | MemoryError::Unavailable { .. }
            | MemoryError::Git(_)
            | MemoryError::Io { .. }
    )
}

pub(super) fn opens(node: &NodeFile, id: &NodeId) -> bool {
    let mut links = node.links.iter();
    links.any(|link| link.rel == Rel::Open && link.to == *id)
}
