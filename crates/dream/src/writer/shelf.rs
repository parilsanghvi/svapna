//! Memory as it was when a night looked at it, which is what its decisions are made on (V2.5 D3 WR6).

use svapna_memory::{CommitId, Hash, MemoryError, NodeFile, NodeId, Scope, Tombstone, TreeView};

use super::build::{seen, seen_near};
use super::draft::Draft;
use super::op::Seen;

/// All of it at one commit.
#[derive(Debug, Clone)]
pub struct Shelf {
    commit: CommitId,
    pub(super) draft: Draft,
}

impl Shelf {
    /// Reads `tree`, which is that of `commit`.
    /// # Errors
    /// Any [`MemoryError`] of `tree`.
    pub fn read(commit: CommitId, tree: &dyn TreeView) -> Result<Self, MemoryError> {
        let draft = Draft::read(tree)?;
        Ok(Self { commit, draft })
    }

    /// The commit.
    #[must_use]
    pub const fn commit(&self) -> CommitId {
        self.commit
    }

    /// A live memory.
    #[must_use]
    pub fn live(&self, scope: &Scope, id: &NodeId) -> Option<&NodeFile> {
        self.draft.live(scope, id)
    }

    /// A memory on the bench.
    #[must_use]
    pub fn benched_in(&self, scope: &Scope, id: &NodeId) -> Option<&NodeFile> {
        self.draft.benched(scope, id)
    }

    /// Every live file, with its scope.
    pub fn all_live(&self) -> impl Iterator<Item = (&Scope, &NodeFile)> {
        let scopes = self.draft.scopes();
        scopes.flat_map(|scope| self.draft.all_live(scope).map(move |node| (scope, node)))
    }

    /// Whether any scope has a file of this memory that isn't a tombstone.
    #[must_use]
    pub fn has(&self, id: &NodeId) -> bool {
        self.draft.has_file(id)
    }

    /// The tombstone of every deleted memory.
    pub(crate) fn stones(&self) -> impl Iterator<Item = &Tombstone> {
        self.draft.stones()
    }

    /// Every memory on the bench, with its scope.
    pub fn benched(&self) -> impl Iterator<Item = (&Scope, &NodeFile)> {
        let scopes = self.draft.scopes();
        scopes.flat_map(|scope| self.draft.bench(scope).map(move |node| (scope, node)))
    }

    /// The memory with this id wherever it is, with its scope and whether it is on the bench.
    pub(crate) fn find(&self, id: &NodeId) -> Option<(&Scope, bool, &NodeFile)> {
        if id.is_root() {
            return None;
        }
        let mut scopes = self.draft.scopes();
        scopes.find_map(|scope| {
            let live = self.draft.live(scope, id).map(|node| (scope, false, node));
            live.or_else(|| Some((scope, true, self.draft.benched(scope, id)?)))
        })
    }

    /// What is left of a deleted memory, with its scope.
    pub(crate) fn buried(&self, id: &NodeId) -> Option<(&Scope, &Tombstone)> {
        let mut scopes = self.draft.scopes();
        scopes.find_map(|scope| Some((scope, self.draft.buried(scope, id)?)))
    }

    /// Whether the root of its scope opens it.
    #[must_use]
    pub fn is_in_root(&self, scope: &Scope, id: &NodeId) -> bool {
        self.draft.opens(scope, &NodeId::root()).contains(id)
    }

    /// The file as a decision about it saw it.
    #[must_use]
    pub fn seen(&self, scope: &Scope, id: &NodeId) -> Option<Seen> {
        seen(&self.draft, scope, id)
    }

    /// The hash of a memory that a decision in `scope` was matched against.
    #[must_use]
    pub fn hash(&self, scope: &Scope, id: &NodeId) -> Option<Hash> {
        seen_near(&self.draft, scope, id)
    }
}
