//! A night taken back: what it made goes, what it deleted comes back as it was, and what the user touched since stays (V2.5 D10a UD2 to UD4).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::SystemTime;

use svapna_memory::{
    Change, DeleteReason, Evidence, Hash, Kind, MemoryError, MemoryPath, NodeFile, NodeId,
    PathKind, RedactionValues, Rel, Scope, Source, Timestamp, Tombstone, TreeView,
};
use svapna_protocol::DreamUndoWhy as Why;

use super::draft::Draft;
use super::place::{Placer, hang};
use crate::change::Touched;
use crate::debate::{LOGIC, holds_secret};

/// What an undo goes by.
pub(crate) struct Past<'a> {
    /// What the night touched in each scope.
    pub(crate) touched: &'a BTreeMap<Scope, Touched>,
    /// Memory before the night's commit.
    pub(crate) before: &'a dyn TreeView,
    /// The memories the user changed since.
    pub(crate) by_user: &'a HashSet<NodeId>,
    /// The evidence whose chat is deleted.
    pub(crate) lost: &'a HashSet<Hash>,
    /// The memories whose code can't be found.
    pub(crate) no_code: &'a BTreeSet<NodeId>,
    /// Ids for the indexes that may have to be made.
    pub(crate) spare: &'a [NodeId],
    pub(crate) values: &'a RedactionValues,
}

/// A memory of one of the lists, with the file its title is in.
type Listed = (NodeId, Option<NodeFile>);

/// What an undo does, and what it leaves.
#[derive(Default)]
pub(crate) struct TakenBack {
    pub(crate) goes: Vec<Listed>,
    pub(crate) back: Vec<Listed>,
    pub(crate) stays: Vec<(Listed, Why)>,
    pub(crate) changes: Vec<Change>,
}

/// Works out the undo of a night on memory as it is in `tree`.
/// # Errors
/// Any [`MemoryError`] of the two trees, or of a file that would be over its cap.
pub(crate) fn take_back(
    tree: &dyn TreeView,
    past: &Past<'_>,
    at: SystemTime,
) -> Result<TakenBack, MemoryError> {
    let (base, old) = (Draft::read(tree)?, Draft::read(past.before)?);
    let at = Timestamp::at(at);
    let mut undo = Undo {
        past,
        old: &old,
        placer: Placer {
            ids: past.spare.to_vec(),
            dream_logic: LOGIC,
            at: &at,
        },
        draft: base.clone(),
        returned: Vec::new(),
        done: TakenBack::default(),
    };
    undo.goes();
    undo.comes_back();
    undo.is_reached();
    undo.empty_indexes();
    undo.rest();
    let Undo {
        mut draft,
        returned,
        mut done,
        ..
    } = undo;
    done.changes = draft.finish(&base, &at)?;
    as_they_were(&draft, &returned, &mut done.changes)?;
    Ok(done)
}

struct Undo<'a> {
    past: &'a Past<'a>,
    old: &'a Draft,
    placer: Placer<'a>,
    draft: Draft,
    /// What comes back, with the time it has.
    returned: Vec<(Scope, NodeId, Timestamp)>,
    done: TakenBack,
}

impl Undo<'_> {
    fn is_listed(&self, id: &NodeId) -> bool {
        let stays = self.done.stays.iter().map(|((stays, _), _)| stays);
        let changed = self.done.goes.iter().chain(&self.done.back);
        stays.chain(changed.map(|(id, _)| id)).any(|one| one == id)
    }

    /// The file as it is now, or else as the night found it.
    fn file(&self, scope: &Scope, id: &NodeId) -> Option<NodeFile> {
        let of = |draft: &Draft| draft.live(scope, id).or(draft.benched(scope, id)).cloned();
        of(&self.draft).or_else(|| of(self.old))
    }

    fn stays(&mut self, scope: &Scope, id: &NodeId, why: Why) {
        if !self.is_listed(id) {
            let file = self.file(scope, id);
            self.done.stays.push(((id.clone(), file), why));
        }
    }

    /// What the night promoted or put on the bench, wherever it is now.
    fn goes(&mut self) {
        let past = self.past;
        for (scope, touched) in past.touched {
            for id in touched.promoted.0.iter().chain(&touched.benched.0) {
                if self.is_listed(id) {
                    continue;
                }
                if !self.draft.has_file(id) {
                    self.stays(scope, id, Why::Gone);
                } else if past.by_user.contains(id) {
                    self.stays(scope, id, Why::Touched);
                } else {
                    self.bury(scope, id, DeleteReason::Undone);
                }
            }
        }
    }

    fn bury(&mut self, scope: &Scope, id: &NodeId, reason: DeleteReason) {
        let Some(node) = self.file(scope, id) else {
            return;
        };
        if self.draft.live(scope, id).is_some() {
            // A child that finds no place now gets one once everything is where it belongs.
            let _ = self.placer.leave(&mut self.draft, scope, id);
        } else {
            self.draft.take_bench(scope, id);
        }
        let stone = Tombstone::because(&node, self.placer.at.clone(), vec![reason]);
        self.draft.bury(scope, stone);
        self.done.goes.push((id.clone(), Some(node)));
    }

    /// What the night deleted.
    fn comes_back(&mut self) {
        let past = self.past;
        let mut live = Vec::new();
        for (scope, touched) in past.touched {
            for id in &touched.deleted.0 {
                let was_live = self.old.live(scope, id).is_some();
                let node = self.old.live(scope, id).or(self.old.benched(scope, id));
                let Some(node) = node.cloned().filter(|_| !self.is_listed(id)) else {
                    continue;
                };
                let node = match self.as_it_was(scope, node, was_live) {
                    Ok(node) => node,
                    Err(why) => {
                        self.stays(scope, id, why);
                        continue;
                    }
                };
                self.done.back.push((id.clone(), Some(node.clone())));
                self.returned
                    .push((scope.clone(), id.clone(), node.updated.clone()));
                if was_live {
                    self.draft.put_live(scope, node);
                    live.push((scope, id));
                } else {
                    self.draft.put_bench(scope, node);
                }
            }
        }
        self.cut_links();
        for (scope, id) in live {
            for (from, parent) in self.old.linkers(scope, id) {
                if self.old.opens(&from, &parent).contains(id) {
                    hang(&mut self.draft, &from, &parent, id);
                }
            }
        }
    }

    /// The file it comes back with, or why it doesn't.
    fn as_it_was(&self, scope: &Scope, node: NodeFile, was_live: bool) -> Result<NodeFile, Why> {
        let past = self.past;
        if self.draft.has_file(&node.id) || past.by_user.contains(&node.id) {
            return Err(Why::Touched);
        }
        if holds_secret(texts(&node), past.values) {
            return Err(Why::Secret);
        }
        let mut node = node;
        let had = node.evidence.len();
        node.evidence.retain(|item| !past.lost.contains(&item.hash));
        if node.evidence.len() < had && !rests(&node, &node.evidence) {
            return Err(Why::EvidenceGone);
        }
        if past.no_code.contains(&node.id) {
            return Err(Why::CodeRefGone);
        }
        if was_live && self.draft.titled(scope, &node.title).next().is_some() {
            return Err(Why::TitleTaken);
        }
        Ok(node)
    }

    /// Leaves the links out that lead to something that isn't there any more.
    fn cut_links(&mut self) {
        for (scope, id, _) in &self.returned {
            let draft = &self.draft;
            let is_there = |to: &NodeId| {
                draft.live(scope, to).is_some() || draft.live(&Scope::User, to).is_some()
            };
            if let Some(node) = draft.live(scope, id) {
                let kept = node.links.iter().filter(|link| is_there(&link.to));
                let kept: Vec<_> = kept.cloned().collect();
                self.draft.relink(scope, id, |links| *links = kept);
            } else if let Some(node) = draft.benched(scope, id) {
                let mut node = node.clone();
                node.links.retain(|link| is_there(&link.to));
                self.draft.put_bench(scope, node);
            }
        }
    }

    /// Gives each live memory that no way leads to a place under its kind's index.
    fn is_reached(&mut self) {
        for scope in self.past.touched.keys() {
            self.placer.place_lost(&mut self.draft, scope, false);
        }
    }

    /// The indexes the night made, once nothing is under them.
    fn empty_indexes(&mut self) {
        let past = self.past;
        for (scope, touched) in past.touched {
            for id in &touched.indexed.0 {
                if past.by_user.contains(id) && self.draft.live(scope, id).is_some() {
                    self.stays(scope, id, Why::Touched);
                }
            }
            loop {
                let mut made = touched.indexed.0.iter();
                let empty = made.find(|id| {
                    let index = self.draft.live(scope, id);
                    let is_empty = |node: &NodeFile| node.targets(Rel::Open).next().is_none();
                    !past.by_user.contains(*id) && index.is_some_and(is_empty)
                });
                let Some(id) = empty else {
                    break;
                };
                self.bury(scope, id, DeleteReason::Faded);
            }
        }
    }

    /// What an undo never changes, but the user should know of.
    fn rest(&mut self) {
        let past = self.past;
        for (scope, touched) in past.touched {
            let all = [
                (&touched.hidden, Why::Hidden),
                (&touched.returned, Why::Returned),
                (&touched.moved, Why::Moved),
            ];
            for (ids, why) in all {
                for id in &ids.0 {
                    if self.draft.has_file(id) {
                        self.stays(scope, id, why);
                    }
                }
            }
        }
    }
}

/// Gives what comes back the time it had, and takes its tombstone away.
fn as_they_were(
    draft: &Draft,
    returned: &[(Scope, NodeId, Timestamp)],
    changes: &mut Vec<Change>,
) -> Result<(), MemoryError> {
    for (scope, id, updated) in returned {
        for change in &mut *changes {
            let Change::Put { path, bytes } = change else {
                continue;
            };
            let node = match path.kind() {
                PathKind::Node => draft.live(scope, id),
                PathKind::Bench => draft.benched(scope, id),
                _ => None,
            };
            if let Some(node) = node.filter(|_| path.id() == id && path.scope() == scope) {
                let node = NodeFile {
                    updated: updated.clone(),
                    ..node.clone()
                };
                *bytes = node.to_bytes(path)?;
            }
        }
        if draft.buried(scope, id).is_some() {
            let stone = MemoryPath::tombstone(scope.clone(), id.clone());
            changes.extend(stone.map(|path| Change::Remove { path }));
        }
    }
    changes.sort_by(|a, b| a.path().as_str().cmp(b.path().as_str()));
    Ok(())
}

/// Whether the memory may rest on `evidence` alone (D3 CK2).
pub(crate) fn rests(node: &NodeFile, evidence: &[Evidence]) -> bool {
    let has = |source| evidence.iter().any(|item| item.source == source);
    let is_said = has(Source::UserTyped);
    let kind = match node.kind {
        Kind::UserPreference | Kind::Behavior | Kind::ProjectConvention => is_said,
        Kind::AiFailure => is_said || has(Source::HarnessFact),
        Kind::ProjectPointer => has(Source::Repo),
        Kind::Index => true,
    };
    kind && (is_said || !node.stated)
}

/// Every text of a memory's file that may hold a secret.
pub(super) fn texts(node: &NodeFile) -> impl Iterator<Item = &str> {
    let own = [&node.title, &node.summary, &node.open_when, &node.body];
    let code = node.code_refs.iter().flat_map(|code| {
        let named = [code.symbol.as_ref(), code.branch.as_ref()];
        std::iter::once(&code.path).chain(named.into_iter().flatten())
    });
    let said = node.evidence.iter();
    let said = said.flat_map(|item| std::iter::once(&item.snippet).chain(&item.question));
    own.into_iter().chain(code).chain(said).map(String::as_str)
}
