//! What only the user can decide, worked out from dream state and memory as they are, never from an old note (V2.5 D10a NO6).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::{Author, Date, Kind, NodeFile, NodeId, RedactionValues, Rel, Scope, Timestamp};

use super::build::{is_kept, is_users};
use super::draft::Draft;
use super::op::{Decision, Op};
use super::place::Placer;
use super::shelf::Shelf;
use super::told::WaitsFor;
use super::waiting::reasons;
use crate::bench::{days_on_bench, kind_of};
use crate::change::{BenchState, Origin};
use crate::debate::holds_secret;
use crate::grouping::Candidate;
use crate::note::{Checking, Need, What};
use crate::scores::{LAST_DAYS, LINE, LOOKS};
use crate::state::{Bench, LedgerState, NodeState, State};

/// Every how many tasks a mark is told.
const PAIR: usize = 2;
/// Ids for indexes that are only tried; no memory is ever written with them.
const TRIED: [&str; 4] = ["00000000", "00000001", "00000002", "00000003"];

/// What the answer goes by besides dream state and memory.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    /// The values no memory may hold.
    pub values: &'a RedactionValues,
    /// What the user reworded or restored since the last dream, so older marks say nothing of it (D7 US3).
    pub cleared: &'a BTreeSet<NodeId>,
    /// Whose places in the code the user changed since then.
    pub recoded: &'a BTreeSet<NodeId>,
    /// The files on the bench that a fresh start knows nothing of, and whether each was ever live (D1 SF5).
    pub before_fresh: &'a BTreeMap<(Scope, NodeId), bool>,
}

/// What needs the user, in the note's order.
#[must_use]
pub fn needs(state: &State, shelf: &Shelf, asking: &Asking<'_>) -> Vec<Need> {
    asks(state, &shelf.draft, asking)
}

pub(super) fn asks(state: &State, draft: &Draft, asking: &Asking<'_>) -> Vec<Need> {
    let asks = Asks {
        ledger: &state.ledger,
        draft,
        asking,
    };
    let mut all = BTreeSet::new();
    asks.held(state, &mut all);
    asks.waiting(state, &mut all);
    asks.live(&mut all);
    asks.bench(&mut all);
    all.into_iter().collect()
}

/// What is on its way to go live, with the active days it still has to wait and the day it went on the bench.
pub(super) fn checking(ledger: &LedgerState, draft: &Draft) -> Vec<(Checking, Date)> {
    let mut all = Vec::new();
    for scope in draft.scopes() {
        for node in draft.bench(scope) {
            let Some((left, since)) = days_left(ledger, scope, &node.id, node.kind) else {
                continue;
            };
            let one = Checking {
                id: node.id.clone(),
                scope: scope.clone(),
                kind: node.kind,
                left,
            };
            all.push((one, since.clone()));
        }
    }
    all
}

/// The active days a memory on its way to go live still has to wait, and the day it went on the bench.
pub(crate) fn days_left<'a>(
    ledger: &'a LedgerState,
    scope: &Scope,
    id: &NodeId,
    kind: Kind,
) -> Option<(usize, &'a Date)> {
    let bench = ledger.nodes.get(id)?.bench.as_ref();
    let bench = bench.filter(|bench| bench.state == BenchState::Probation)?;
    let days = kind_of(kind).map_or(0, days_on_bench);
    let left = days.saturating_sub(active(ledger, scope, &bench.since));
    Some((left, &bench.since))
}

/// The days of work of a scope after `from`.
fn active(ledger: &LedgerState, scope: &Scope, from: &Date) -> usize {
    let of = ledger.days.iter().filter(|(project, _)| match scope {
        Scope::User => true,
        Scope::Project(own) => own == *project,
    });
    let days: BTreeSet<&Date> = of.flat_map(|(_, days)| &days.0).collect();
    days.into_iter().filter(|day| *day > from).count()
}

struct Asks<'a> {
    ledger: &'a LedgerState,
    draft: &'a Draft,
    asking: &'a Asking<'a>,
}

impl Asks<'_> {
    fn known(&self, id: &NodeId) -> Option<&NodeState> {
        self.ledger.nodes.get(id)
    }

    fn bench_of(&self, id: &NodeId) -> Option<&Bench> {
        self.known(id)?.bench.as_ref()
    }

    /// Those that go live only with the user's yes.
    fn held(&self, state: &State, all: &mut BTreeSet<Need>) {
        let mut held = BTreeSet::new();
        for (id, item) in state.candidates.values().flatten() {
            let bench = Candidate::read(id, item).and_then(|record| record.bench);
            if bench.is_some_and(|bench| bench.held) {
                held.insert(id);
            }
        }
        for scope in self.draft.scopes() {
            for node in self.draft.bench(scope) {
                let known = self.known(&node.id);
                let is_new = known.is_some_and(|known| {
                    let bench = known.bench.as_ref();
                    !known.accepted
                        && bench.is_some_and(|bench| bench.state == BenchState::Probation)
                });
                if is_new && held.contains(&node.id) {
                    all.insert(need(What::Accept, [&node.id]));
                }
            }
        }
    }

    /// The decisions that wait for room or for a title, as long as it is so.
    fn waiting(&self, state: &State, all: &mut BTreeSet<Need>) {
        for (decision, why) in reasons(state) {
            let (scope, id) = decision.op.subject();
            if WaitsFor::is_room(&why) {
                if !self.has_room(&decision) {
                    all.insert(need(What::RootFull, [id]));
                }
            } else if why == WaitsFor::TitleTaken.as_str() {
                let title = match &decision.op {
                    Op::Bench { node, .. } => Some(&node.title),
                    _ => self.draft.benched(scope, id).map(|node| &node.title),
                };
                let mut same = title
                    .into_iter()
                    .flat_map(|title| self.draft.titled(scope, title));
                if let Some(other) = same.find(|other| *other != id) {
                    all.insert(need(What::TitleTaken, [id, other]));
                }
            }
        }
    }

    /// Whether the operation would find its place now, or has nothing to place any more.
    fn has_room(&self, decision: &Decision) -> bool {
        let mut tried = self.draft.clone();
        let ids = TRIED.into_iter().filter_map(NodeId::parse);
        let mut placer = Placer {
            ids: ids.filter(|id| !self.draft.has_file(id)).collect(),
            dream_logic: "1",
            at: &Timestamp::at(SystemTime::UNIX_EPOCH),
        };
        let (scope, id) = decision.op.subject();
        match &decision.op {
            Op::Promote { .. } | Op::Unbench { .. } => {
                let (count, most) = tried.count(scope);
                let Some(node) = tried.take_bench(scope, id) else {
                    return true;
                };
                let (kind, is_stated) = (node.kind, node.stated);
                tried.put_live(scope, node);
                let may_root = matches!(decision.op, Op::Promote { .. })
                    && !decision.ties.under_index
                    && (is_stated || kind == Kind::UserPreference);
                let hangs = may_root && placer.hang_in_root(&mut tried, scope, id);
                count < most && (hangs || placer.under_index(&mut tried, scope, id, kind).is_ok())
            }
            Op::Delete { .. } | Op::BenchStale { .. } => {
                tried.live(scope, id).is_none() || placer.leave(&mut tried, scope, id).is_ok()
            }
            Op::Demote { .. } => {
                let kind = tried.live(scope, id).map(|node| node.kind);
                kind.is_none_or(|kind| placer.under_index(&mut tried, scope, id, kind).is_ok())
            }
            Op::Bench { .. } | Op::AddEvidence { .. } => true,
        }
    }

    /// What is said of live memories.
    fn live(&self, all: &mut BTreeSet<Need>) {
        for scope in self.draft.scopes() {
            let nodes = self.draft.all_live(scope);
            for node in nodes.filter(|node| !node.id.is_root()) {
                self.secret(node, all);
                self.conflicts(scope, node, all);
                let Some(known) = self.known(&node.id) else {
                    continue;
                };
                if node.kind == Kind::Index {
                    continue;
                }
                let is_cleared = self.asking.cleared.contains(&node.id);
                if !is_cleared && known.not_working.len() >= PAIR {
                    all.insert(need(What::NotWorking, [&node.id]));
                }
                if !is_cleared && known.missed.len() >= PAIR {
                    all.insert(need(What::Missed, [&node.id]));
                }
                if !is_kept(node) && known.placed.is_none() {
                    continue;
                }
                if known.score.is_some_and(|score| score < LINE)
                    && (node.pinned || self.has_waited(scope, known))
                {
                    all.insert(need(What::BelowLine, [&node.id]));
                }
                let is_recoded = self.asking.recoded.contains(&node.id);
                if !is_cleared && !is_recoded && known.gone.0.len() >= LOOKS {
                    all.insert(need(What::CodeGone, [&node.id]));
                }
            }
        }
    }

    /// Whether it has been under the line for as long as another one would have stayed (D7 FA5).
    fn has_waited(&self, scope: &Scope, known: &NodeState) -> bool {
        let bench = known.bench.as_ref();
        let bench = bench.filter(|bench| bench.state == BenchState::Deletion);
        bench.is_some_and(|bench| active(self.ledger, scope, &bench.from) >= LAST_DAYS)
    }

    /// Two live memories that contradict each other, once, unless the user wrote both.
    fn conflicts(&self, scope: &Scope, node: &NodeFile, all: &mut BTreeSet<Need>) {
        for to in node.targets(Rel::Conflicts) {
            let own = self.draft.live(scope, to);
            let Some(other) = own.or_else(|| self.draft.live(&Scope::User, to)) else {
                continue;
            };
            let both = need(What::Conflict, [&node.id, to]);
            let turned = need(What::Conflict, [to, &node.id]);
            let is_ours = is_dreams(node) || is_dreams(other);
            if is_ours && !all.contains(&turned) {
                all.insert(both);
            }
        }
    }

    fn secret(&self, node: &NodeFile, all: &mut BTreeSet<Need>) {
        let own = [&node.title, &node.summary, &node.open_when, &node.body];
        let own = own.into_iter().map(String::as_str);
        let evidence = node.evidence.iter().flat_map(|item| {
            let question = item.question.as_deref();
            [Some(&*item.snippet), question].into_iter().flatten()
        });
        if is_dreams(node) && holds_secret(own.chain(evidence), self.asking.values) {
            all.insert(need(What::Secret, [&node.id]));
        }
    }

    /// What is said of files on the bench.
    fn bench(&self, all: &mut BTreeSet<Need>) {
        for scope in self.draft.scopes() {
            for node in self.draft.bench(scope) {
                self.secret(node, all);
                let known = self.known(&node.id);
                if known.is_none_or(|node| node.approved.is_none() && node.bench.is_none()) {
                    let place = (scope.clone(), node.id.clone());
                    let was_live = self.asking.before_fresh.get(&place);
                    // The next dream brings it back or drops it by itself.
                    let is_cleared = was_live.is_some_and(|live| *live || !is_users(node));
                    if !is_cleared {
                        all.insert(need(What::Unchecked, [&node.id]));
                    }
                }
                let stale = self.bench_of(&node.id);
                let stale = stale.filter(|bench| bench.state == BenchState::Stale);
                if let (Some(bench), Some(known)) = (stale, known) {
                    let mut said = known.sources.iter();
                    if said.any(|one| one.origin == Origin::Typed && one.day > bench.since) {
                        all.insert(need(What::CodeGone, [&node.id]));
                    }
                }
            }
        }
    }
}

fn is_dreams(node: &NodeFile) -> bool {
    node.author != Author::User
}

fn need<const N: usize>(what: What, ids: [&NodeId; N]) -> Need {
    Need {
        what,
        ids: ids.into_iter().cloned().collect(),
    }
}
