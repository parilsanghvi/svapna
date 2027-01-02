//! `chat.deletePreview`, and whether what the user ticked there rests on the chat (V2.5 D10a CD1).

use svapna_memory::{MemoryPath, NodeId, Scope};
use svapna_protocol::{ChatDeletePreviewResult, ChatGoes, ChatMemory, ChatStays, ChatWaiting};
use svapna_store::{ChatId, ChatShape, Purge, Store, StoreError};

use super::{Refused, View, id_of, number, scope_word};
use crate::DreamError;
use crate::debate::LEFT_OUT;
use crate::grouping::Rejected;
use crate::pending::said_in;
use crate::purge::{Behind, Cleaner, Resting, behind, evidence_from, hashes, lines_of};
use crate::writer::{Shelf, before_fresh, held_back};

/// The most memories that are listed, and that go with one chat.
const MOST: usize = 200;

impl View<'_> {
    /// What rests on the chat; none when memory can't be read.
    fn rests_on(&self, store: &Store, chat: &ChatId) -> Result<Option<Behind>, DreamError> {
        let (Some(files), Some((reader, head))) = (self.shelf(), self.lens.memory) else {
            return Ok(None);
        };
        let shape = store.shape_of(chat);
        let paths = files
            .benched()
            .filter_map(|(scope, node)| MemoryPath::bench(scope.clone(), node.id.clone()));
        let paths: Vec<_> = paths.collect();
        let old = before_fresh(reader, head, paths.iter(), &self.state)?;
        let ledger = &self.state.ledger;
        Ok(Some(behind((files, ledger), (chat, shape.as_ref()), &old)))
    }

    /// `chat.deletePreview`.
    /// # Errors
    /// [`Refused`].
    pub fn chat_deletes(
        &self,
        store: &Store,
        chat: &ChatId,
    ) -> Result<ChatDeletePreviewResult, Refused> {
        let behind = self.rests_on(store, chat)?.ok_or(Refused::NoMemory)?;
        let shape = store.shape_of(chat);
        let wanted = hashes(&self.state);
        let gone = evidence_from(self.ledger(), (chat, shape.as_ref()), &wanted);
        let cleaner = Cleaner { chat, gone: &gone };
        let held_back = match (self.shelf(), self.lens.values) {
            (Some(files), Some(values)) => held_back(files, &behind, values),
            _ => 0,
        };
        let benched = behind.dropped.len() + held_back;
        let goes = ChatGoes {
            candidates: number(cleaner.count(&self.state)),
            benched: number(benched),
            lines: number(lines_of(self.dreams, chat)?),
        };
        let items = said_in(&self.state, chat).into_iter();
        let items = items.filter(|(_, id, _)| !self.dreams.shared.is_hidden(id));
        let items: Vec<_> = items
            .map(|(_, id, text)| ChatWaiting {
                id: id.to_string(),
                text: self.text(&text).unwrap_or_else(|| LEFT_OUT.to_owned()),
            })
            .collect();
        let hidden = self.dreams.hidden_memories();
        let listed = behind.listed.iter().filter(|one| !hidden.contains(&one.id));
        let listed: Vec<&Resting> = listed.collect();
        let left = number(listed.len().saturating_sub(MOST));
        let memories = listed.into_iter().take(MOST).map(|one| ChatMemory {
            id: one.id.to_string(),
            scope: scope_word(&one.scope),
            title: self.title(&one.id).0,
            stale: one.is_stale,
        });
        let memories: Vec<_> = memories.collect();
        let has_tasks = store.read_tasks(chat).is_ok_and(|tasks| !tasks.is_empty());
        let stays = [
            (
                ChatStays::NotTicked,
                !memories.is_empty() || !items.is_empty(),
            ),
            (
                ChatStays::History,
                !memories.is_empty() || !behind.dropped.is_empty() || !behind.thinned.is_empty(),
            ),
            (ChatStays::StartRecords, !items.is_empty()),
            (ChatStays::OtherChats, !memories.is_empty()),
            (ChatStays::Rejections, self.has_rejected(store, chat)),
            (
                ChatStays::Tombstones,
                !memories.is_empty() || benched > 0 || self.has_buried((chat, shape.as_ref())),
            ),
            (ChatStays::TaskRecords, has_tasks),
        ];
        let stays = stays.into_iter().filter(|(_, is_so)| *is_so);
        Ok(ChatDeletePreviewResult {
            memories,
            left,
            items,
            goes,
            stays: stays.map(|(what, _)| what).collect(),
        })
    }

    /// Whether the user rejected a claim that may be from this chat: a rejection doesn't say from which it is.
    fn has_rejected(&self, store: &Store, chat: &ChatId) -> bool {
        let project = store.chat_meta(chat).map(|meta| meta.project_id);
        let may_be = |scope: &Scope| match scope {
            Scope::User => true,
            Scope::Project(own) => project.as_ref().is_ok_and(|project| project == own),
        };
        let mut all = self.state.candidates.iter();
        all.any(|(scope, items)| {
            let mut items = items.iter();
            may_be(scope) && items.any(|(id, item)| Rejected::read(id, item).is_some())
        })
    }

    /// Whether a memory that rested on the chat is deleted already.
    fn has_buried(&self, chat: (&ChatId, Option<&ChatShape>)) -> bool {
        let stones = self.shelf().into_iter().flat_map(Shelf::stones);
        let wanted = stones.flat_map(|stone| stone.evidence.iter().copied());
        !evidence_from(self.ledger(), chat, &wanted.collect()).is_empty()
    }

    /// The memories and waiting items the user ticked, without those that are gone already. While memory can't be read they are taken as they are, and looked at again before anything of them goes.
    /// # Errors
    /// `InvalidParams` for an id that doesn't rest on the chat.
    pub fn ticked(
        &self,
        store: &Store,
        chat: &ChatId,
        (memories, items): (&[String], &[String]),
    ) -> Result<Purge, Refused> {
        let ids = |all: &[String]| {
            all.iter()
                .map(|id| id_of(id))
                .collect::<Result<Vec<_>, _>>()
        };
        let (memories, items) = (ids(memories)?, ids(items)?);
        if memories.len() > MOST {
            return Err(Refused::InvalidParams);
        }
        let said = said_in(&self.state, chat);
        let is_waiting = |id: &NodeId| {
            let mut lists = self.state.pending.values();
            lists.any(|items| items.contains_key(id))
        };
        let mut purge = Purge::default();
        for id in items {
            if said.iter().any(|(_, said, _)| *said == id) {
                purge.items.push(id.to_string());
            } else if is_waiting(&id) {
                return Err(Refused::InvalidParams);
            }
        }
        if memories.is_empty() {
            return Ok(purge);
        }
        let Some(behind) = self.rests_on(store, chat)? else {
            purge.memories = memories.iter().map(NodeId::to_string).collect();
            return Ok(purge);
        };
        for id in memories {
            if behind.listed.iter().any(|one| one.id == id) {
                purge.memories.push(id.to_string());
            } else if self.shelf().and_then(|files| files.buried(&id)).is_none() {
                return Err(Refused::InvalidParams);
            }
        }
        Ok(purge)
    }
}

/// Whether the store has the chat (CD1).
/// # Errors
/// Any other [`StoreError`].
pub fn has_chat(store: &Store, chat: &ChatId) -> Result<bool, StoreError> {
    match store.chat_meta(chat) {
        Ok(_) => Ok(!store.is_being_deleted(chat)),
        Err(StoreError::ChatNotFound(_)) => Ok(false),
        Err(error) => Err(error),
    }
}
