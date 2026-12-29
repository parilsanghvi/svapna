//! `dream.undoPreview` and `dream.undo`: which night can be taken back, and what that does (V2.5 D10a UD).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use svapna_memory::{
    Actor, Change, CommitId, Evidence, Hash, LineCommit, MemoryError, MemoryReader, NodeFile,
    NodeId, PathKind, Record, Rel, Scope, TreeView,
};
use svapna_protocol::{
    DreamRefusal, DreamUndoLists, DreamUndoParams, DreamUndoStays, DreamUndoWhy, DreamUndone,
};
use svapna_store::{ProjectId, RunId, Store, parse_rfc3339};

use super::source::is_from;
use super::{Refused, View};
use crate::DreamError;
use crate::change::{Event, Touched};
use crate::ledger::Ledger;
use crate::night::days_between;
use crate::pending::items_of;
use crate::writer::{Past, TakenBack, take_back};

/// Until how many days after its commit a night can be undone (UD1).
const DAYS: i32 = 7;
/// How many indexes an undo makes at most for what comes back; what is left over goes into the root.
const MOST_INDEXES: usize = 10;
/// How many places of a message are tried for the evidence of a chat of which nothing is kept.
const SPANS: usize = 1000;

/// The undo of a night, ready to be written.
pub struct Undoing {
    /// The night.
    pub run: RunId,
    /// The commit it was worked out on.
    pub base: CommitId,
    /// What it does to memory's files.
    pub changes: Vec<Change>,
    /// The waiting items that go with it, each with its project.
    pub items: Vec<(ProjectId, NodeId)>,
    lists: DreamUndoLists,
}

impl Undoing {
    /// Whether it would change nothing.
    #[must_use]
    pub const fn is_nothing(&self) -> bool {
        self.lists.goes.is_empty() && self.lists.back.is_empty()
    }
}

/// A night and what it touched in each scope.
type Dreamt = (RunId, BTreeMap<Scope, Touched>);

/// The night that can be undone.
struct Newest {
    run: RunId,
    touched: BTreeMap<Scope, Touched>,
    commit: LineCommit,
    /// svapna's commits since then.
    since: Vec<LineCommit>,
}

impl View<'_> {
    /// Checks that `params` name the night that can be undone.
    /// # Errors
    /// [`Refused`].
    pub fn may_undo(&self, params: &DreamUndoParams) -> Result<(), Refused> {
        let run = RunId::parse(&params.run).map_err(|_| Refused::InvalidParams)?;
        CommitId::parse(&params.base).ok_or(Refused::InvalidParams)?;
        if !self.dreams.ended()?.iter().any(|known| known.run == run) {
            return Err(Refused::UnknownRun);
        }
        match self.last_touched()? {
            None => Err(DreamRefusal::NothingToUndo.into()),
            Some((newest, _)) if newest != run => Err(DreamRefusal::NotNewest.into()),
            Some(_) => Ok(()),
        }
    }

    /// Works out the undo of the newest night that changed memory; `no_code` are the memories whose code can't be found.
    /// # Errors
    /// [`Refused`], also when there is nothing to undo.
    pub fn undoing(&self, store: &Store, no_code: &BTreeSet<NodeId>) -> Result<Undoing, Refused> {
        let (reader, head) = self.lens.memory.ok_or(Refused::NoMemory)?;
        let values = self.lens.values.ok_or(Refused::NoSecrets)?;
        let newest = self.night_to_undo(reader, head)?;
        let deadline = self.lens.deadline;
        let failed = |error: MemoryError| Refused::from(DreamError::from(error));
        let before = newest.commit.before.ok_or(DreamRefusal::NothingToUndo)?;
        let before = reader.tree_view(before, deadline).map_err(failed)?;
        let tree = reader.tree_view(head, deadline).map_err(failed)?;
        let by_user = self.by_user(reader, &newest.since).map_err(failed)?;
        let lost = self.lost(store, &newest, &before)?;
        let deleted = newest.touched.values().map(|all| all.deleted.0.len());
        let most = deleted.sum::<usize>().min(MOST_INDEXES);
        let spare = (0..most).map(|_| reader.new_id(head, deadline));
        let spare: Vec<NodeId> = spare.collect::<Result<_, _>>().map_err(failed)?;
        let past = Past {
            spare: &spare,
            touched: &newest.touched,
            before: &before,
            by_user: &by_user,
            lost: &lost,
            no_code,
            values,
        };
        let now = self.dreams.shared.clock.now();
        let undone = take_back(&tree, &past, now).map_err(failed)?;
        let gone = undone.goes.iter();
        let items = gone.flat_map(|(id, _)| items_of(&self.state, id)).collect();
        let lists = self.lists(&newest.run, head, &undone);
        if lists.goes.is_empty() && lists.back.is_empty() && lists.stays.is_empty() {
            return Err(DreamRefusal::NothingToUndo.into());
        }
        Ok(Undoing {
            run: newest.run,
            base: head,
            changes: undone.changes,
            items,
            lists,
        })
    }

    /// The lists for the app, which the undo then has to find again.
    #[must_use]
    pub fn show_undo(&self, undoing: &Undoing) -> DreamUndoLists {
        self.dreams.set_previewed(undoing.lists.clone());
        undoing.lists.clone()
    }

    /// Checks that an undo does what the user was shown (UD4).
    /// # Errors
    /// `StaleBase`, and `NothingToUndo` when the user touched all of it.
    pub fn is_as_shown(&self, undoing: &Undoing, params: &DreamUndoParams) -> Result<(), Refused> {
        let is_same = undoing.lists.base == params.base
            && self.dreams.previewed().as_ref() == Some(&undoing.lists);
        if !is_same {
            Err(Refused::StaleBase(undoing.base))
        } else if undoing.is_nothing() {
            Err(DreamRefusal::NothingToUndo.into())
        } else {
            Ok(())
        }
    }

    /// The last run, in the ledger's order, that promoted, benched or deleted something.
    fn last_touched(&self) -> Result<Option<Dreamt>, DreamError> {
        let mut last = None;
        self.dreams.look(|now| {
            Ledger::each(now.folders, |key, _, event| {
                let Event::Dreamed { scopes, .. } = event else {
                    return;
                };
                let run = key.split_once(':').map(|(_, run)| RunId::parse(run));
                let has_any = scopes.values().any(|touched| {
                    let all = [&touched.promoted, &touched.benched, &touched.deleted];
                    all.into_iter().any(|ids| !ids.0.is_empty())
                });
                if let Some(Ok(run)) = run.filter(|_| has_any) {
                    last = Some((run, scopes));
                }
            })
        })??;
        Ok(last)
    }

    fn night_to_undo(&self, reader: &MemoryReader, head: CommitId) -> Result<Newest, Refused> {
        let failed = |error: MemoryError| Refused::from(DreamError::from(error));
        let deadline = self.lens.deadline;
        let last = self.last_touched()?;
        let (run, touched) = last.ok_or(DreamRefusal::NothingToUndo)?;
        let commit = reader.commit_of(&run, head, deadline).map_err(failed)?;
        let commit = commit.ok_or(DreamRefusal::NothingToUndo)?;
        let clock = &*self.dreams.shared.clock;
        let written = self.ledger().committed.get(&run);
        let made = commit.time.or_else(|| parse_rfc3339(written?));
        if made.is_none_or(|made| days_between(clock, made, clock.now()) > DAYS) {
            return Err(DreamRefusal::TooOld.into());
        }
        let line = reader.commits_since(commit.id, head, deadline);
        let since = line.map_err(failed)?.commits;
        let is_undo = |commit: &LineCommit| commit.trailers.undo_run.as_ref() == Some(&run);
        if self.ledger().undone.0.contains(&run) || since.iter().any(is_undo) {
            return Err(DreamRefusal::AlreadyUndone.into());
        }
        Ok(Newest {
            run,
            touched,
            commit,
            since,
        })
    }

    /// The memories that a commit of the user's changed, or gave another place (UD3).
    fn by_user(
        &self,
        reader: &MemoryReader,
        since: &[LineCommit],
    ) -> Result<HashSet<NodeId>, MemoryError> {
        let mut touched = HashSet::new();
        let theirs = since.iter().filter(|commit| {
            commit.trailers.actor == Actor::User && commit.trailers.chat_deleted.is_none()
        });
        for commit in theirs {
            let Some(before) = commit.before else {
                continue;
            };
            let before = reader.tree_view(before, self.lens.deadline)?;
            let after = reader.tree_view(commit.id, self.lens.deadline)?;
            changed(&before, &after, &mut touched)?;
        }
        Ok(touched)
    }

    /// The evidence of what the night deleted whose chat is deleted by now (UD4).
    fn lost(
        &self,
        store: &Store,
        newest: &Newest,
        before: &dyn TreeView,
    ) -> Result<HashSet<Hash>, Refused> {
        let deleted = newest.touched.values().flat_map(|all| &all.deleted.0);
        let deleted: HashSet<&NodeId> = deleted.collect();
        let mut evidence: Vec<(NodeId, Hash)> = Vec::new();
        for path in before
            .files()
            .keys()
            .filter(|path| deleted.contains(path.id()))
        {
            if let Some(Record::Node(node)) = before.record(path).map_err(DreamError::from)? {
                let items = node.evidence.iter();
                evidence.extend(items.map(|item| (node.id.clone(), item.hash)));
            }
        }
        let mut lost = HashSet::new();
        if evidence.is_empty() {
            return Ok(lost);
        }
        let wanted: HashSet<Hash> = evidence.iter().map(|(_, hash)| *hash).collect();
        for gone in store.deleted_chats().map_err(DreamError::from)? {
            let Some(shape) = gone.shape else {
                continue;
            };
            lost.extend(hashes_of(&gone.chat, &shape).filter(|hash| wanted.contains(hash)));
        }
        for (id, hash) in evidence {
            let sources = self.known(&id).map(|known| &known.sources);
            for source in sources.into_iter().flatten() {
                if lost.contains(&hash) || !is_from(source, hash, SPANS) {
                    continue;
                }
                let origin = store.chat_origin(&source.chat).map_err(DreamError::from)?;
                if origin.is_none_or(|origin| origin.deleted) {
                    lost.insert(hash);
                }
            }
        }
        Ok(lost)
    }

    fn lists(&self, run: &RunId, base: CommitId, undone: &TakenBack) -> DreamUndoLists {
        let title = |file: &Option<NodeFile>| self.text(&file.as_ref()?.title);
        let named = |all: &[(NodeId, Option<NodeFile>)]| {
            let all = all.iter().map(|(id, file)| DreamUndone {
                id: id.to_string(),
                title: title(file),
            });
            all.collect()
        };
        let stays = undone.stays.iter().map(|((id, file), why)| DreamUndoStays {
            id: id.to_string(),
            title: title(file).filter(|_| *why != DreamUndoWhy::Secret),
            why: *why,
        });
        DreamUndoLists {
            run: run.to_string(),
            base: base.to_string(),
            goes: named(&undone.goes),
            back: named(&undone.back),
            stays: stays.collect(),
        }
    }
}

/// Every hash that evidence of a chat with this shape can have.
pub(crate) fn hashes_of<'a>(
    chat: &'a svapna_store::ChatId,
    shape: &'a svapna_store::ChatShape,
) -> impl Iterator<Item = Hash> + 'a {
    let spans = usize::try_from(shape.spans).unwrap_or(SPANS);
    let words = (1..=shape.messages)
        .flat_map(move |seq| (0..spans).map(move |span| Evidence::hash_of_words(chat, seq, span)));
    let tasks = shape.tasks.iter();
    words.chain(tasks.map(|task| Evidence::hash_of_fact(chat, task)))
}

/// Adds the memories whose file isn't the same, and those that a file leads to in only one of the two.
fn changed(
    before: &dyn TreeView,
    after: &dyn TreeView,
    into: &mut HashSet<NodeId>,
) -> Result<(), MemoryError> {
    let (old, new) = (before.files(), after.files());
    let paths: BTreeSet<_> = old.keys().chain(new.keys()).collect();
    for path in paths {
        let (then, now) = (old.get(path), new.get(path));
        if then.map(|file| file.id) == now.map(|file| file.id) {
            continue;
        }
        let read = |tree: &dyn TreeView, is_there: bool| {
            let record = is_there.then(|| tree.record(path)).transpose()?.flatten();
            Ok::<_, MemoryError>(match record {
                Some(Record::Node(node)) => Some(NodeFile {
                    updated: node.created.clone(),
                    ..node
                }),
                _ => None,
            })
        };
        let (then, now) = (read(before, then.is_some())?, read(after, now.is_some())?);
        if then != now || path.kind() == PathKind::Tombstone {
            into.insert(path.id().clone());
        }
        let opens = |node: &Option<NodeFile>| -> BTreeSet<NodeId> {
            let node = node.iter();
            node.flat_map(|node| node.targets(Rel::Open).cloned())
                .collect()
        };
        into.extend(opens(&then).symmetric_difference(&opens(&now)).cloned());
    }
    Ok(())
}
