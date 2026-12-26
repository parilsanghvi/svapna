//! Whether the code that memories name is still there (V2.5 D7 ST).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{AtTip, CodeRef, Date, Hash, Kind, NodeFile, NodeId, RefState, Scope};
use svapna_store::ProjectId;

use crate::change::{BenchState, Event, Ids};
use crate::labels::day_number;
use crate::state::LedgerState;
use crate::writer::Shelf;

/// What one project is asked, before anyone holds a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) project: ProjectId,
    day: Date,
    memories: Vec<(NodeId, Hash, Vec<CodeRef>)>,
}

/// What came of it: the memories with an answer, each with its file as it was then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answers {
    project: ProjectId,
    day: Date,
    gone: BTreeMap<NodeId, (Hash, bool)>,
}

/// Whether a memory's code is all gone, or some of it is there; none when its references don't say (ST2).
#[must_use]
pub fn is_gone(states: &[RefState]) -> Option<bool> {
    if states.is_empty() {
        return None;
    }
    if states.iter().all(RefState::is_stale) {
        return Some(true);
    }
    let is_there = |state: &RefState| state.at_tip == AtTip::Present && !state.is_stale();
    states.iter().any(is_there).then_some(false)
}

/// The projects with a memory that names code and with a day of work since their last look (ST1).
pub(crate) fn to_look_at(
    shelf: &Shelf,
    ledger: &LedgerState,
    worked: &BTreeMap<ProjectId, BTreeSet<Date>>,
    today: &Date,
) -> Vec<Asked> {
    let is_stale = |id: &NodeId| {
        let bench = ledger.nodes.get(id).and_then(|node| node.bench.as_ref());
        bench.is_some_and(|bench| bench.state == BenchState::Stale)
    };
    let hidden = shelf.benched().filter(|(_, node)| is_stale(&node.id));
    let live = shelf
        .all_live()
        .filter(|(_, node)| node.kind != Kind::Index);
    let mut projects: BTreeMap<&ProjectId, [Vec<&NodeFile>; 2]> = BTreeMap::new();
    for (first, (scope, node)) in hidden.map(|one| (0, one)).chain(live.map(|one| (1, one))) {
        if let Scope::Project(project) = scope
            && !node.code_refs.is_empty()
        {
            projects.entry(project).or_default()[first].push(node);
        }
    }
    let asked = projects
        .into_iter()
        .filter_map(|(project, [hidden, mut live])| {
            let mut days = worked.get(project)?.iter().rev();
            let day = days.find(|day| *day < today)?;
            let last = ledger.looked.get(project).map(|last| &last.0);
            if last.is_some_and(|last| last >= day) {
                return None;
            }
            // When the time isn't enough for all of them, another day begins at another place.
            if !live.is_empty() {
                let start = day_number(day) % live.len();
                live.rotate_left(start);
            }
            let scope = Scope::Project(project.clone());
            let memories = hidden.into_iter().chain(live).filter_map(|node| {
                let file = shelf.seen(&scope, &node.id)?.file;
                Some((node.id.clone(), file, node.code_refs.clone()))
            });
            Some(Asked {
                project: project.clone(),
                day: day.clone(),
                memories: memories.collect(),
            })
        });
    asked.collect()
}

impl Asked {
    /// Every reference, in the order of [`Asked::answers`].
    pub(crate) fn refs(&self) -> Vec<CodeRef> {
        let all = self.memories.iter().flat_map(|(_, _, refs)| refs);
        all.cloned().collect()
    }

    /// `states` has one state for each of [`Asked::refs`], or it answers nothing.
    pub(crate) fn answers(self, states: &[RefState]) -> Answers {
        let mut left = states;
        let mut gone = BTreeMap::new();
        for (id, file, refs) in self.memories {
            let Some((own, rest)) = left.split_at_checked(refs.len()) else {
                break;
            };
            left = rest;
            gone.extend(is_gone(own).map(|is_gone| (id, (file, is_gone))));
        }
        Answers {
            project: self.project,
            day: self.day,
            gone,
        }
    }
}

impl Answers {
    /// The ledger's event, without the memories whose file isn't the one that was looked at.
    pub(crate) fn event(&self, tonight: &Shelf) -> Option<Event> {
        let scope = Scope::Project(self.project.clone());
        let (mut stale, mut found) = (Ids::default(), Ids::default());
        for (id, (file, is_gone)) in &self.gone {
            if tonight
                .seen(&scope, id)
                .is_some_and(|now| now.file == *file)
            {
                let to = if *is_gone { &mut stale } else { &mut found };
                to.0.insert(id.clone());
            }
        }
        (!stale.0.is_empty() || !found.0.is_empty()).then(|| Event::Look {
            project: self.project.clone(),
            day: self.day.clone(),
            stale,
            found,
        })
    }
}
