//! How memory and dream state stand once a night is done, as far as the note says it (V2.5 D10a NO2, NO3).

use std::collections::BTreeSet;

use svapna_memory::{Date, NodeId, Scope};

use super::asks::{Asking, asks, checking};
use super::build::{Built, Given};
use super::draft::Draft;
use super::op::Decisions;
use super::told::Told;
use crate::change::{Change, Event, Left};
use crate::grouping::{Candidate, Standing};
use crate::note::{Checking, Learned, Need, What};
use crate::state::{LedgerState, State};

/// The verdict of a debate that got no good answer (D5 DB7).
const FAILED: &str = "failedCheck";

/// What the note is made of besides what the night was told.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct After {
    /// What went live.
    pub learned: Vec<Learned>,
    /// What is on its way to go live, each with the day it went on the bench.
    pub checking: Vec<(Checking, Date)>,
    /// What needs the user now.
    pub needs: Vec<Need>,
    /// Those of them that needed the user before the night too.
    pub known: BTreeSet<Need>,
    /// The memories of the user's that went live, each with the live ones of projects that say the same (D5 US4).
    pub merges: Vec<Need>,
    /// The memories that are in no file any more but a tombstone.
    pub buried: BTreeSet<NodeId>,
    /// The items that left the waiting list.
    pub left: Vec<(NodeId, Left)>,
    /// What the user rejected and was said again tonight.
    pub again: BTreeSet<NodeId>,
    /// Whether a part of a chat was given up on.
    pub is_part_skipped: bool,
    /// Whether a debate was given up on.
    pub is_check_failed: bool,
}

impl After {
    pub(super) fn new(
        state: &State,
        (before, draft): (&Draft, &Draft),
        built: &Built,
        (decisions, given): (&Decisions, &Given<'_>),
    ) -> Self {
        let now = state.with(&built.changes, given.knows, decisions.at.as_str());
        let cleared = cleared(&state.ledger, &now.ledger);
        let nothing = BTreeSet::new();
        let asking = Asking {
            values: given.values,
            cleared: &cleared,
            recoded: &nothing,
            before_fresh: given.before_fresh,
        };
        let known = asks(state, before, &asking).into_iter().collect();
        // The lines of those the user changed are in the new state already.
        let asking = Asking {
            cleared: &nothing,
            ..asking
        };
        let mut after = Self {
            checking: checking(&now.ledger, draft),
            needs: asks(&now, draft, &asking),
            known,
            buried: buried(built, draft),
            ..Self::default()
        };
        after.went_live(built, draft, &now.ledger);
        for change in &built.changes {
            after.take(change, given, &decisions.day);
        }
        after
    }

    fn went_live(&mut self, built: &Built, draft: &Draft, ledger: &LedgerState) {
        for (scope, lists) in built.lists.iter().flatten() {
            for id in &lists.promoted.0 {
                let Some(node) = draft.live(scope, id) else {
                    continue;
                };
                self.learned.push(Learned {
                    id: id.clone(),
                    scope: scope.clone(),
                    kind: node.kind,
                });
                let Some(pair) = ledger.made.get(id.as_str()) else {
                    continue;
                };
                let is_live = |id: &NodeId| {
                    let mut scopes = draft.scopes();
                    scopes.any(|scope| draft.live(scope, id).is_some())
                };
                let sides = [&pair.one, &pair.other];
                let sides: Vec<&NodeId> = sides.into_iter().filter(|id| is_live(id)).collect();
                if *scope == Scope::User && !sides.is_empty() {
                    self.merges.push(Need {
                        what: What::Merge,
                        ids: [id].into_iter().chain(sides).cloned().collect(),
                    });
                }
            }
        }
    }

    fn take(&mut self, change: &Change, given: &Given<'_>, day: &Date) {
        match change {
            Change::Event { key, event } if !(given.knows)(key) => match event {
                Event::PendingLeft { item, why, .. } => self.left.push((item.clone(), *why)),
                Event::PartSkipped { .. } => self.is_part_skipped = true,
                _ => {}
            },
            Change::Put { id, item, .. } => {
                let Some(candidate) = Candidate::read(id, item) else {
                    return;
                };
                let before = candidate.rejected_before.as_ref();
                if let Some(before) = before
                    .filter(|_| candidate.fresh == *day && candidate.state != Standing::Benched)
                {
                    self.again.insert(before.id.clone());
                }
                let last = candidate.debated.as_ref();
                self.is_check_failed |= candidate.state == Standing::Refused
                    && last.is_some_and(|last| last.day == *day && last.reason == FAILED);
            }
            Change::Event { .. } | Change::Remove { .. } => {}
        }
    }
}

/// What the user reworded or restored since the last dream, by the lines this night adds for it.
fn cleared(before: &LedgerState, now: &LedgerState) -> BTreeSet<NodeId> {
    let then = |id: &NodeId| before.nodes.get(id).and_then(|node| node.cleared.as_ref());
    let nodes = now.nodes.iter();
    let new = nodes.filter(|(id, node)| node.cleared.as_ref() != then(id));
    new.map(|(id, _)| id.clone()).collect()
}

fn buried(built: &Built, draft: &Draft) -> BTreeSet<NodeId> {
    let mut all = BTreeSet::new();
    let asked = built.asked.iter().map(|(_, id, scope)| (scope, id));
    let told = built.told.iter().filter_map(|told| match told {
        Told::NotApproved(scope, id) | Told::RefusedThrice(scope, id) => Some((scope, id)),
        _ => None,
    });
    for (scope, id) in asked.chain(told) {
        if draft.buried(scope, id).is_some() {
            all.insert(id.clone());
        }
    }
    all
}
