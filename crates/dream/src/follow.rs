//! What follows from the user's own commits in memory, worked out from the commits until it is done (V2.5 D10a SM5).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_memory::{
    CommitId, Date, DeleteReason, Kind, MemoryError, MemoryPath, MemoryReader, NodeId, PathKind,
    Record, Scope, Tombstone, TreeView,
};
use svapna_store::Clock;

use crate::DreamState;
use crate::change::{BenchState, By, Change, Event, ItemStore, Left};
use crate::desk::Desk;
use crate::error::DreamError;
use crate::grouping::{Candidate, Rejected};
use crate::labels::day_of;
use crate::pending::left_with;
use crate::recover::SHORT_WALK;
use crate::scores::FIRST_SCORE;
use crate::state::{State, UNDO};
use crate::view::rest_of_yes;

impl DreamState {
    /// Lets `write` make a commit of the user's in memory with nothing between it and what follows from it; from the commit on, no task is shown these waiting items.
    /// # Errors
    /// What `write` gives, or a [`DreamError`] with nothing written.
    pub fn with_commit<E: From<DreamError>>(
        &self,
        items: &[NodeId],
        write: impl FnOnce() -> Result<CommitId, E>,
    ) -> Result<CommitId, E> {
        self.shared.call("commit of the user's", |desk| {
            desk.settled()?;
            let hidden = self.shared.hide(items);
            let commit = match write() {
                Ok(commit) => commit,
                Err(error) => {
                    // A commit that memory still finishes hides them for good.
                    if !self.shared.memory.has_pending() {
                        self.shared.show(&hidden);
                    }
                    return Ok(Err(error));
                }
            };
            if let Err(error) = desk.follow(commit, SHORT_WALK) {
                tracing::warn!(%commit, %error, "what follows from a commit of the user's is left for later");
            }
            Ok(Ok(commit))
        })?
    }

    /// Does what the user's commits still ask for, unless somebody works on dream state right now; says whether they were all looked at.
    pub(crate) fn follow_if_free(&self) -> bool {
        self.shared.call_if_free(|desk| {
            desk.settled()?;
            desk.catch_up(SHORT_WALK)
        });
        self.shared.has_followed()
    }
}

impl Desk<'_> {
    /// Does what the user's commits up to memory's trusted one still ask for.
    pub(crate) fn catch_up(&mut self, walk: Duration) -> Result<(), DreamError> {
        match self.shared.memory.status().last {
            Some(head) => self.follow(head, walk),
            None => Ok(()),
        }
    }

    fn follow(&mut self, head: CommitId, walk: Duration) -> Result<(), DreamError> {
        if self.held()?.followed == Some(head) {
            return Ok(());
        }
        let state = Arc::clone(&self.held()?.state);
        let (memory, clock) = (&self.shared.memory, &*self.shared.clock);
        let (reader, deadline) = (memory.reader(), Instant::now() + walk);
        let mut changes = undone(&state, (&reader, head), clock, deadline)?;
        changes.extend(rejected(&state, &reader.tree_view(head, deadline)?)?);
        let nodes = state.ledger.nodes.iter();
        let accepted = nodes.filter(|(_, known)| known.accepted);
        changes.extend(accepted.flat_map(|(id, _)| rest_of_yes(&state, id)));
        self.make(changes, By::User)?;
        let state = Arc::clone(&self.held()?.state);
        let records = without_record(&state, &reader.tree_view(head, deadline)?)?;
        self.make(records, By::User)?;
        self.held()?.followed = Some(head);
        self.shared.set_followed();
        Ok(())
    }
}

/// What still stands of a memory or claim the user rejected or undid: its record, evidence that waits for it, and the waiting item it came from (RJ5).
fn rejected(state: &State, tree: &dyn TreeView) -> Result<Vec<Change>, MemoryError> {
    let files = tree.files().keys();
    let stones = files.filter(|path| path.kind() == PathKind::Tombstone);
    let stones: BTreeMap<&NodeId, &MemoryPath> = stones.map(|path| (path.id(), path)).collect();
    let mut known = BTreeMap::new();
    let mut why = |id: &NodeId| -> Result<Option<Left>, MemoryError> {
        if let Some(why) = known.get(id) {
            return Ok(*why);
        }
        let stone = stones.get(id).map(|path| tree.record(path)).transpose()?;
        let left = match stone.flatten() {
            Some(Record::Tombstone(stone)) => left_by(&stone),
            _ => None,
        };
        known.insert(id.clone(), left);
        Ok(left)
    };
    let mut changes = Vec::new();
    for (scope, items) in &state.candidates {
        for (id, item) in items {
            if Rejected::read(id, item).is_some() {
                changes.extend(left_with(state, id, Left::UserRejected));
                continue;
            }
            let Some(why) = why(id)? else {
                continue;
            };
            changes.extend(left_with(state, id, why));
            changes.push(Change::Remove {
                store: ItemStore::Candidates,
                scope: scope.clone(),
                id: id.clone(),
            });
        }
    }
    let known: BTreeSet<NodeId> = crate::pending::owners(state);
    for id in &known {
        if let Some(why) = why(id)? {
            changes.extend(left_with(state, id, why));
        }
    }
    let mut seen: Vec<Change> = Vec::new();
    for change in changes {
        if !seen.contains(&change) {
            seen.push(change);
        }
    }
    Ok(seen)
}

/// A record for each memory whose days on the bench count and that has none, such as one an undo brought back; without it, it could never go live.
fn without_record(state: &State, tree: &dyn TreeView) -> Result<Vec<Change>, MemoryError> {
    let kept: BTreeSet<&NodeId> = state.candidates.values().flat_map(BTreeMap::keys).collect();
    let mut changes = Vec::new();
    for path in tree
        .files()
        .keys()
        .filter(|path| path.kind() == PathKind::Bench)
    {
        let known = state.ledger.nodes.get(path.id());
        let bench = known.and_then(|known| Some((known.bench.as_ref()?, known.accepted)));
        let Some((bench, is_accepted)) = bench else {
            continue;
        };
        if bench.state != BenchState::Probation || kept.contains(path.id()) {
            continue;
        }
        let Some(Record::Node(node)) = tree.record(path)? else {
            continue;
        };
        // Nobody can tell from the file whether it needed the user's yes.
        let record = Candidate::of_file(path.scope(), &node, &bench.since, !is_accepted);
        changes.extend(record.and_then(Candidate::put));
    }
    Ok(changes)
}

/// The word with which its waiting item leaves; none for a memory that is gone for another reason.
pub(crate) fn left_by(stone: &Tombstone) -> Option<Left> {
    stone.reason.iter().find_map(|reason| match reason {
        DeleteReason::UserRejected => Some(Left::UserRejected),
        DeleteReason::Undone => Some(Left::Undone),
        _ => None,
    })
}

/// The lines of each undo since the newest dream that aren't written yet; nothing from before a fresh start is (UD5, D1 SF3).
fn undone(
    state: &State,
    (reader, head): (&MemoryReader, CommitId),
    clock: &dyn Clock,
    deadline: Instant,
) -> Result<Vec<Change>, MemoryError> {
    let ledger = &state.ledger;
    if ledger.committed.is_empty() {
        return Ok(Vec::new());
    }
    let fresh = ledger.fresh.as_ref().map(|fresh| fresh.base);
    let line = reader.commits_since_dream(head, None, deadline)?;
    let since = line.commits.iter();
    let mut changes = Vec::new();
    for commit in since.take_while(|commit| Some(commit.id) != fresh) {
        let Some(run) = &commit.trailers.undo_run else {
            continue;
        };
        if ledger.undone.0.contains(run) {
            continue;
        }
        let at = commit.time.unwrap_or_else(|| clock.now());
        if let (Some(before), Some(day)) = (commit.before, day_of(clock, at)) {
            let before = reader.tree_view(before, deadline)?;
            let after = reader.tree_view(commit.id, deadline)?;
            changes.extend(brought_back(run.as_str(), &day, &before, &after)?);
        }
        // The last line, so that a cut before it does all of them again.
        changes.push(Change::of(Event::Undone { run: run.clone() }));
    }
    Ok(changes)
}

/// What came back begins anew: a live one with a score of 50, one on the bench with its days (UD2).
fn brought_back(
    run: &str,
    day: &Date,
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<Vec<Change>, MemoryError> {
    let mut changes = Vec::new();
    let new = after.files().keys();
    let new = new.filter(|path| !before.files().contains_key(*path));
    for path in new.filter(|path| matches!(path.kind(), PathKind::Node | PathKind::Bench)) {
        let Some(Record::Node(node)) = after.record(path)? else {
            continue;
        };
        if node.kind == Kind::Index {
            continue;
        }
        let id = path.id();
        let state = if path.kind() == PathKind::Node {
            changes.push(Change::Event {
                key: format!("scoreSet:{id}:{UNDO}:{run}"),
                event: Event::ScoreSet {
                    node: id.clone(),
                    value: FIRST_SCORE,
                    day: day.clone(),
                },
            });
            BenchState::None
        } else if was_stale(before, path.scope(), id)? {
            BenchState::Stale
        } else {
            BenchState::Probation
        };
        changes.push(Change::Event {
            key: format!("bench:{id}:{UNDO}:{run}"),
            event: Event::Bench {
                node: id.clone(),
                state,
                since: day.clone(),
                from: day.clone(),
                until: None,
            },
        });
    }
    Ok(changes)
}

/// Whether its tombstone says that its code was gone.
fn was_stale(tree: &dyn TreeView, scope: &Scope, id: &NodeId) -> Result<bool, MemoryError> {
    let path = MemoryPath::tombstone(scope.clone(), id.clone());
    let path = path.filter(|path| tree.files().contains_key(path));
    let stone = path.map(|path| tree.record(&path)).transpose()?;
    Ok(matches!(
        stone.flatten(),
        Some(Record::Tombstone(stone)) if stone.reason.contains(&DeleteReason::Stale)
    ))
}
