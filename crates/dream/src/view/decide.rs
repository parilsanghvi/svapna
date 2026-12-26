//! `dream.accept` and `dream.noteSeen`: the user's yes to a memory, and the mark of what they have read (V2.5 D10a AC, NO5).

use serde_json::Value;
use svapna_memory::{CommitId, MemoryPath, NodeFile, NodeId, Record, Scope, TreeView as _};
use svapna_protocol::{DreamAcceptParams, DreamNoteSeenParams};
use svapna_store::RunId;

use super::{Refused, View, id_of};
use crate::DreamError;
use crate::change::{BenchState, By, Change, Event, ItemStore};
use crate::grouping::Candidate;
use crate::pending::freed;
use crate::state::State;
use crate::writer::approved_hash;

impl View<'_> {
    /// `dream.accept`: the memory goes live once its days are over and every check holds; says whether anything changed.
    /// # Errors
    /// [`Refused`], with nothing changed.
    pub fn accept(&self, params: &DreamAcceptParams) -> Result<bool, Refused> {
        let id = id_of(&params.id)?;
        let base = CommitId::parse(&params.base).ok_or(Refused::InvalidParams)?;
        let files = self.shelf().ok_or(Refused::NoMemory)?;
        let (scope, node) = match files.find(&id) {
            Some((scope, true, node)) => (scope, node),
            Some(_) => return Err(Refused::NotWaiting),
            None => {
                let mut items = self.state.candidates.values();
                let is_known =
                    files.buried(&id).is_some() || items.any(|items| items.contains_key(&id));
                return Err(if is_known {
                    Refused::NotWaiting
                } else {
                    Refused::UnknownLearning
                });
            }
        };
        match waits(&self.state, &id) {
            Waits::No => return Err(Refused::NotWaiting),
            Waits::Accepted => {}
            Waits::Yes => self.is_as_read(base, scope, node)?,
        }
        self.dreams
            .change_with(By::User, |now| match waits(now.state, &id) {
                Waits::No => Err(Refused::NotWaiting),
                Waits::Accepted => {
                    let rest = rest_of_yes(now.state, &id);
                    let is_changed = !rest.is_empty();
                    Ok((rest, is_changed))
                }
                Waits::Yes => Ok((yes(now.state, &id), true)),
            })
    }

    /// Refuses a text that isn't the one the user read at `base` (SM2).
    pub(super) fn is_as_read(
        &self,
        base: CommitId,
        scope: &Scope,
        node: &NodeFile,
    ) -> Result<(), Refused> {
        let (reader, head) = self.lens.memory.ok_or(Refused::NoMemory)?;
        if base == head {
            return Ok(());
        }
        let deadline = self.lens.deadline;
        let on_line = reader.is_on_line(base, head, deadline);
        if !on_line.map_err(DreamError::from)? {
            return Err(Refused::StaleBase(head));
        }
        let tree = reader.tree_view(base, deadline).map_err(DreamError::from)?;
        // The days it had to wait may be over since.
        let live = MemoryPath::node(scope.clone(), node.id.clone());
        let paths = [
            Some(live),
            MemoryPath::bench(scope.clone(), node.id.clone()),
        ];
        let mut paths = paths.into_iter().flatten();
        let path = paths.find(|path| tree.files().contains_key(path));
        let then = path.map(|path| tree.record(&path)).transpose();
        match then.map_err(DreamError::from)?.flatten() {
            Some(Record::Node(then)) if approved_hash(&then) == approved_hash(node) => Ok(()),
            _ => Err(Refused::StaleBase(head)),
        }
    }

    /// `dream.noteSeen`: marks this run's note and every older one; says whether anything changed.
    /// # Errors
    /// [`Refused`], with nothing changed.
    pub fn note_seen(&self, params: &DreamNoteSeenParams) -> Result<bool, Refused> {
        let run = RunId::parse(&params.run).map_err(|_| Refused::InvalidParams)?;
        let runs = self.dreams.ended()?;
        if !runs.iter().any(|known| known.run == run) {
            return Err(Refused::UnknownRun);
        }
        self.dreams.change_with(By::User, |now| {
            let seen = &now.state.ledger.seen.0;
            if seen.last().is_some_and(|seen| run <= *seen) {
                return Ok((Vec::new(), false));
            }
            let mark = Change::Event {
                key: format!("noteSeen:{run}"),
                event: Event::NoteSeen { run },
            };
            Ok((vec![mark], true))
        })
    }
}

enum Waits {
    /// It waits for the user's yes.
    Yes,
    /// It has it.
    Accepted,
    /// It never did.
    No,
}

fn waits(state: &State, id: &NodeId) -> Waits {
    let known = state.ledger.nodes.get(id);
    let bench = known.and_then(|known| known.bench.as_ref());
    if !bench.is_some_and(|bench| bench.state == BenchState::Probation) {
        return Waits::No;
    }
    let record = record(state, id).and_then(|(.., record)| record.bench);
    // After a yes that was cut the record still says so, and the next yes ends it.
    if record.is_some_and(|bench| bench.held) {
        Waits::Yes
    } else if known.is_some_and(|known| known.accepted) {
        Waits::Accepted
    } else {
        Waits::No
    }
}

fn record<'a>(state: &'a State, id: &NodeId) -> Option<(&'a Scope, &'a crate::Item, Candidate)> {
    let mut all = state.candidates.iter();
    all.find_map(|(scope, items)| {
        let item = items.get(id)?;
        Some((scope, item, Candidate::read(id, item)?))
    })
}

/// The line of the yes, and what follows from it.
fn yes(state: &State, id: &NodeId) -> Vec<Change> {
    let mut changes = vec![Change::Event {
        key: format!("accepted:{id}"),
        event: Event::Accepted { node: id.clone() },
    }];
    changes.extend(rest_of_yes(state, id));
    changes
}

/// The record that isn't held any more, and the waiting item that the agent may see again, as far as they aren't yet.
pub(crate) fn rest_of_yes(state: &State, id: &NodeId) -> Vec<Change> {
    let mut changes = Vec::new();
    let Some((scope, item, candidate)) = record(state, id) else {
        return changes;
    };
    if candidate.bench.as_ref().is_some_and(|bench| bench.held) {
        let mut item = item.clone();
        if let Some(Value::Object(bench)) = item.get_mut("bench") {
            bench.insert("held".to_owned(), Value::Bool(false));
        }
        changes.push(Change::Put {
            store: ItemStore::Candidates,
            scope: scope.clone(),
            id: id.clone(),
            item,
        });
    }
    let freed = candidate.item.as_ref();
    changes.extend(freed.and_then(|item| freed_of(state, &candidate, item)));
    changes
}

fn freed_of(state: &State, candidate: &Candidate, item: &NodeId) -> Option<Change> {
    freed(state, &candidate.project, item)
}
