//! What goes with a deleted chat: the marks that hide it at once, and its words leaving dream state and memory (V2.5 D10a CD).

mod items;
mod rests;
mod traces;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Instant;

use svapna_memory::{CommitId, DeleteReason, MemoryPath, MemoryReader, NodeId, Record, TreeView};
use svapna_store::{ChatId, ChatShape, ProjectId, Purge, Store, StoreError};

use crate::DreamState;
use crate::change::{By, Left};
use crate::desk::{Desk, Permit, Shared};
use crate::error::DreamError;
use crate::pending::{off_the_list, said_in};
use crate::writer::{Shelf, before_fresh};

pub(crate) use items::{Cleaner, hashes, reopened};
pub use rests::{Behind, Resting};
pub(crate) use rests::{behind, evidence_from};
pub(crate) use traces::count as lines_of;

/// What the user chose to lose with one chat.
#[derive(Debug, Clone, Default)]
struct Mark {
    memories: BTreeSet<NodeId>,
    items: BTreeSet<NodeId>,
    /// Dream state holds nothing of it any more.
    is_clean: bool,
}

/// The deleted chats of which something still has to go.
#[derive(Default)]
pub(crate) struct Marks {
    /// Whether those of before the start were read.
    known: bool,
    chats: BTreeMap<ChatId, Mark>,
}

impl Shared {
    fn marks(&self) -> MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether anything still has to go with a chat.
    pub(crate) fn has_marks(&self) -> bool {
        !self.marks().chats.is_empty()
    }

    /// Whether one of these chats is deleted and its words still have to go.
    pub(crate) fn is_marked(&self, chats: &[ChatId]) -> bool {
        let marks = self.marks();
        chats.iter().any(|chat| marks.chats.contains_key(chat))
    }

    /// Whether the user dropped a waiting item with its chat.
    pub(crate) fn is_ticked(&self, item: &NodeId) -> bool {
        let marks = self.marks();
        marks.chats.values().any(|mark| mark.items.contains(item))
    }

    /// After a fresh start there are old files to delete.
    pub(crate) fn clean_again(&self) {
        for mark in self.marks().chats.values_mut() {
            mark.is_clean = false;
        }
    }

    fn mark_of(&self, chat: &ChatId) -> Option<Mark> {
        self.marks().chats.get(chat).cloned()
    }
}

impl DreamState {
    /// Hides what goes with a chat from now on, and lets no dream begin or end until it is gone (CD2, CD4).
    pub fn mark_deleted(&self, chat: &ChatId, purge: &Purge) {
        let ids = |all: &[String]| all.iter().filter_map(|id| NodeId::parse(id)).collect();
        let mark = Mark {
            memories: ids(&purge.memories),
            items: ids(&purge.items),
            is_clean: false,
        };
        self.shared.marks().chats.insert(chat.clone(), mark);
    }

    /// Nothing has to go with the chat any more.
    pub fn unmark(&self, chat: &ChatId) {
        self.shared.marks().chats.remove(chat);
    }

    /// Marks the chats whose cleaning a cut or a cause left, as their `deleted.json` says.
    /// # Errors
    /// [`StoreError`]; until this has worked once, a cleaning counts as waiting.
    pub fn know_deleted(&self, store: &Store) -> Result<(), StoreError> {
        for deleted in store.deleted_chats()? {
            let is_new = self.shared.mark_of(&deleted.chat).is_none();
            if let Some(purge) = deleted.purge.filter(|_| is_new) {
                self.mark_deleted(&deleted.chat, &purge);
            }
        }
        self.shared.marks().known = true;
        Ok(())
    }

    /// Whether the deleted chats of before the start are known.
    #[must_use]
    pub fn knows_deleted(&self) -> bool {
        self.shared.marks().known
    }

    /// Whether the cleaning of a chat waits, so that no dream may work.
    #[must_use]
    pub fn purge_waits(&self) -> bool {
        let marks = self.shared.marks();
        !marks.known || !marks.chats.is_empty()
    }

    /// The deleted chats of which something still has to go.
    #[must_use]
    pub fn purges(&self) -> Vec<ChatId> {
        self.shared.marks().chats.keys().cloned().collect()
    }

    /// The memories that no task may be shown any more.
    #[must_use]
    pub fn hidden_memories(&self) -> BTreeSet<NodeId> {
        let marks = self.shared.marks();
        let all = marks.chats.values().flat_map(|mark| &mark.memories);
        all.cloned().collect()
    }

    /// Takes a deleted chat out of dream state; no dream works until what this gives is dropped (CD3).
    /// # Errors
    /// `Busy` while a dream works, `Unapplied`, `Unavailable` or `Io`; asking again goes on.
    pub fn clean(
        &self,
        chat: &ChatId,
        shape: Option<ChatShape>,
    ) -> Result<Cleaning<'_>, DreamError> {
        let permit = Permit::take(&self.shared)?;
        let mark = self.shared.mark_of(chat).unwrap_or_default();
        let mut projects = Vec::new();
        if !mark.is_clean {
            projects = self.shared.call("clean", |desk| {
                desk.settled()?;
                desk.without_chat(chat, shape.as_ref(), &mark)
            })?;
            if let Some(mark) = self.shared.marks().chats.get_mut(chat) {
                mark.is_clean = true;
            }
            tracing::info!(%chat, "a deleted chat is out of dream state");
        }
        Ok(Cleaning {
            state: self,
            _permit: permit,
            chat: chat.clone(),
            shape,
            mark,
            projects,
        })
    }
}

/// A chat that is out of dream state, while its memories go.
pub struct Cleaning<'a> {
    state: &'a DreamState,
    _permit: Permit,
    chat: ChatId,
    shape: Option<ChatShape>,
    mark: Mark,
    /// The projects whose waiting lists have lost an item.
    pub projects: Vec<ProjectId>,
}

impl Cleaning<'_> {
    /// What has to go from memory at `head`: the memories the user ticked, and what is no memory yet and rests on the chat (CD1, CD2).
    /// # Errors
    /// `Unavailable`, `Io` or `Memory`.
    pub fn behind(
        &self,
        reader: &MemoryReader,
        head: CommitId,
        deadline: Instant,
    ) -> Result<Behind, DreamError> {
        let state = self.state.read()?;
        let files = Shelf::read(head, &reader.tree_view(head, deadline)?)?;
        let paths = files
            .benched()
            .filter_map(|(scope, node)| MemoryPath::bench(scope.clone(), node.id.clone()));
        let paths: Vec<_> = paths.collect();
        let old = before_fresh(reader, head, paths.iter(), &state)?;
        let mut behind = behind(
            (&files, &state.ledger),
            (&self.chat, self.shape.as_ref()),
            &old,
        );
        behind
            .listed
            .retain(|one| self.mark.memories.contains(&one.id));
        Ok(behind)
    }

    /// The chat.
    #[must_use]
    pub const fn chat(&self) -> &ChatId {
        &self.chat
    }

    /// What dream state still says of memories that went because of the chat: a claim with other sources is one again (CD3).
    /// # Errors
    /// `Unapplied`, `Unavailable`, `Io` or `Memory`.
    pub fn settle(&self, tree: &dyn TreeView) -> Result<(), DreamError> {
        self.state.shared.call("clean", |desk| {
            desk.settled()?;
            let mut dropped = HashSet::new();
            for path in tree.files().keys() {
                if let Some(Record::Tombstone(stone)) = tree.tombstone(path)?
                    && stone.reason.contains(&DeleteReason::Dropped)
                {
                    dropped.insert(stone.id);
                }
            }
            let state = Arc::clone(&desk.held()?.state);
            let changes = items::reopened(&state, &dropped);
            desk.make(changes, By::User)
        })
    }
}

/// Reads a tombstone, and nothing else.
trait Stones {
    fn tombstone(&self, path: &MemoryPath) -> Result<Option<Record>, DreamError>;
}

impl Stones for dyn TreeView + '_ {
    fn tombstone(&self, path: &MemoryPath) -> Result<Option<Record>, DreamError> {
        if path.kind() != svapna_memory::PathKind::Tombstone {
            return Ok(None);
        }
        Ok(self.record(path)?)
    }
}

impl Desk<'_> {
    fn without_chat(
        &mut self,
        chat: &ChatId,
        shape: Option<&ChatShape>,
        mark: &Mark,
    ) -> Result<Vec<ProjectId>, DreamError> {
        // A set-aside file can't be cleaned by parts (D1 SF6).
        for (_, _, path) in self.folders.set_aside()? {
            self.folders.remove_set_aside(&path)?;
        }
        let state = Arc::clone(&self.held()?.state);
        let wanted = items::hashes(&state);
        let gone = evidence_from(&state.ledger, (chat, shape), &wanted);
        let mut projects = Vec::new();
        let mut changes = Vec::new();
        for (project, id, _) in said_in(&state, chat) {
            if mark.items.contains(&id) {
                changes.extend(off_the_list(&id, &project, Left::ChatDeleted));
                projects.push(project);
            }
        }
        let cleaner = Cleaner { chat, gone: &gone };
        changes.extend(cleaner.changes(&state, &mark.items));
        self.make(changes, By::User)?;
        projects.dedup();
        self.clean_folders(chat)?;
        Ok(projects)
    }
}
