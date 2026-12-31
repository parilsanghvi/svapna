//! What one night becomes: a pure function of the state, the tree and the decisions (V2.5 D3 WR2).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use svapna_memory::{
    Action, Author, Change as FileChange, DeleteReason, Hash, Kind, MemoryError, NodeFile, NodeId,
    PathKind, RedactionValues, RefResult, RefResults, Rel, Scope, Tombstone, TreeView, new_refs,
};

use svapna_store::ProjectId;

use super::after::After;
use super::draft::{Draft, Place, holds, path_of};
use super::evidence::with_evidence;
use super::lists::lists;
use super::op::{Decision, Decisions, Op, OpKey, OpKind, Seen, Ties, approved_hash, hash_parts};
use super::place::Placer;
use super::scored::worked;
use super::told::{Told, WaitsFor};
use super::waiting;
use crate::change::{BenchState, Change, Event, ItemStore, Items, Pair, Touched};
use crate::grouping::{Candidate, Place as Source, Rejected};
use crate::pending::on_the_list_now;
use crate::scores::{FIRST_SCORE, Step};
use crate::state::{FIRST, LedgerState, State, what};

/// How many memories may change in one night (WR5).
const MOST_MEMORIES: usize = 50;
/// How many files one commit may change (M1 W1).
const MOST_FILES: usize = 1_000;
/// On how many nights the checker may refuse the same operation (WR7).
const MOST_REFUSALS: u8 = 3;

/// Whether this run has a commit in memory already (WR13).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Earlier {
    /// It has none: what is already there is the user's doing.
    #[default]
    None,
    /// It has one, and it applied these; memory is never written again.
    Made(BTreeSet<OpKey>),
    /// Nobody can tell.
    Unclear,
}

/// What the caller found out before this build.
pub struct Given<'a> {
    /// The values no memory may hold.
    pub values: &'a RedactionValues,
    /// The results of the code references; none in the build that finds out which are needed (WR3).
    pub refs: Option<&'a RefResults>,
    /// What the checker refused in an earlier round, each with its code (WR7).
    pub refused: &'a BTreeMap<OpKey, String>,
    /// Whether the night goes without any change of memory (WR7).
    pub without_memory: bool,
    /// Whether the run has written memory already.
    pub earlier: Earlier,
    /// The files on the bench that a fresh start knows nothing of, and whether each was ever live (D1 SF5).
    pub before_fresh: &'a BTreeMap<(Scope, NodeId), bool>,
    /// Whether the ledger has a line with this key.
    pub knows: &'a dyn Fn(&str) -> bool,
    /// Memory right before and right after the run's own commit, once it has one.
    pub around: Option<(&'a dyn TreeView, &'a dyn TreeView)>,
}

/// What a night becomes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    /// The changed files, by path.
    pub files: Vec<FileChange>,
    /// The changes of dream state, in order.
    pub changes: Vec<Change>,
    /// The files each applied operation has to answer for (WR7).
    pub touched: BTreeMap<OpKey, BTreeSet<Place>>,
    /// What waits, with its reason.
    pub waiting: Vec<(OpKey, WaitsFor)>,
    /// The caller's own errors, for the diagnostics.
    pub faults: Vec<(OpKey, &'static str)>,
    /// What the note is told.
    pub told: Vec<Told>,
    /// Every operation that was asked for.
    pub asked: Vec<OpKey>,
    /// What the run's commit does to memory; none without a change of it, and none without D7's facts (D8 RE2).
    pub lists: Option<BTreeMap<Scope, Touched>>,
    /// How things stand once all of this is done, for the note; none without D7's facts.
    pub after: Option<After>,
}

/// What happens to a decision.
enum Fate {
    /// It is applied; only its events count when `true`.
    Apply,
    /// Its result is there, so only its own events count.
    Events,
    /// It waits for another night.
    Wait(WaitsFor),
    /// It goes back without its verdict.
    Back,
    /// Its memory is gone, so tonight's words become a claim again.
    Again,
    /// It is left out for good.
    Gone,
    /// It is left out for good, and the note says so.
    Over(Told),
    /// The caller asked for something no dream does.
    Fault(&'static str),
    /// The bench file is dropped instead.
    Drop(Told),
}

struct Night<'a> {
    decisions: &'a Decisions,
    given: &'a Given<'a>,
    tree: &'a dyn TreeView,
    base: Draft,
    draft: Draft,
    ledger: LedgerState,
    pending: &'a BTreeMap<Scope, Items>,
    earlier: Earlier,
    around: Option<(Draft, Draft)>,
    list: Vec<Decision>,
    ids: BTreeMap<Scope, Vec<NodeId>>,
    built: Built,
    kept: Vec<(Decision, WaitsFor)>,
    own: Vec<Change>,
    /// What was deleted tonight, and why.
    went: BTreeMap<(Scope, NodeId), DeleteReason>,
    /// The candidates that the user rejected, also while the night worked (D10a RJ1).
    rejected: BTreeSet<NodeId>,
    /// The candidates that one of those went into tonight, with the places of the sources they lose again.
    mixed: BTreeMap<NodeId, Vec<Source>>,
    changed: usize,
}

/// Works out the night; it reads no clock, no file and no git (WR2).
/// # Errors
/// Any [`MemoryError`] of `tree`.
pub fn build(
    state: &State,
    tree: &dyn TreeView,
    decisions: &Decisions,
    given: &Given<'_>,
) -> Result<Built, MemoryError> {
    let base = Draft::read(tree)?;
    let around = match given.around {
        Some((before, after)) => Some((Draft::read(before)?, Draft::read(after)?)),
        None => None,
    };
    let mut night = Night {
        decisions,
        given,
        tree,
        draft: base.clone(),
        base,
        ledger: state.ledger.clone(),
        pending: &state.pending,
        earlier: given.earlier.clone(),
        around,
        list: Vec::new(),
        ids: decisions.index_ids.clone(),
        built: Built::default(),
        kept: Vec::new(),
        own: Vec::new(),
        went: BTreeMap::new(),
        rejected: rejected_in(state),
        mixed: BTreeMap::new(),
        changed: 0,
    };
    night.leave_rejected();
    let (events, plain) = night.events();
    let (first, events) = night.score(state, &plain, events);
    let mut ready = night.sort_out();
    night.clear_old(&mut ready);
    order(&mut ready);
    for decision in ready {
        night.apply(decision);
    }
    night.empty_indexes();
    night.probations();
    night.finish(state, first, events)
}

impl Night<'_> {
    /// Leaves out what the user has rejected; what a rejected one went into waits for another night without its sources.
    fn leave_rejected(&mut self) {
        for (id, taken) in &self.decisions.taken {
            if self.rejected.contains(id) && !self.base.has_file(&taken.into) {
                let places = self.mixed.entry(taken.into.clone()).or_default();
                places.extend(taken.places.iter().cloned());
            }
        }
        for decision in &self.decisions.list {
            let keep = decision.keep.as_ref();
            if self.is_rejected(decision) {
                continue;
            }
            if keep.is_some_and(|keep| self.mixed.contains_key(&keep.id)) {
                self.own.extend(decision.back.iter().cloned());
            } else {
                self.list.push(decision.clone());
            }
        }
    }

    /// The change without the sources of rejected ones that went into its candidate.
    fn unmixed(mixed: &BTreeMap<NodeId, Vec<Source>>, change: Change) -> Option<Change> {
        let of = match &change {
            Change::Put {
                store: ItemStore::Candidates,
                id,
                item,
                ..
            } => mixed.get(id).zip(Candidate::read(id, item)),
            _ => None,
        };
        let Some((places, mut candidate)) = of else {
            return Some(change);
        };
        candidate
            .proofs
            .retain(|proof| !places.contains(&proof.place));
        // The text may be the one that was accepted for the rejected one.
        candidate.without_verdict().put()
    }

    fn is_rejected(&self, decision: &Decision) -> bool {
        let (_, id) = decision.op.subject();
        let keep = decision.keep.as_ref().map(|keep| &keep.id);
        self.rejected.contains(id) || keep.is_some_and(|id| self.rejected.contains(id))
    }

    /// Whether it would bring back what the user rejected.
    fn is_of_rejected(&self, change: &Change) -> bool {
        match change {
            Change::Event { event, .. } => {
                event.node().is_some_and(|id| self.rejected.contains(id))
            }
            Change::Put { store, id, .. } | Change::Remove { store, id, .. } => {
                *store == ItemStore::Candidates && self.rejected.contains(id)
            }
        }
    }

    /// The night's other events that say something about a memory that is there (WR13), added to the ledger; and the ledger with nothing but those, for the scores.
    fn events(&mut self) -> (Vec<Change>, LedgerState) {
        let mut plain = self.ledger.clone();
        let made: HashSet<_> = match &self.earlier {
            Earlier::Made(keys) => keys.iter().map(|(_, id, _)| id.clone()).collect(),
            Earlier::None | Earlier::Unclear => HashSet::new(),
        };
        if let Earlier::Made(keys) = &self.earlier {
            let own = self.list.iter().filter(|d| keys.contains(&d.op.key()));
            for change in own.flat_map(|decision| &decision.own) {
                add(&mut self.ledger, change, self.decisions);
            }
        }
        let mut events = Vec::new();
        for change in &self.decisions.events {
            if self.is_of_rejected(change) {
                continue;
            }
            if let Change::Event { event, .. } = change {
                let there = |id: &NodeId| self.base.has_file(id) || made.contains(id);
                // The line about a task goes with its label (D8 RE1).
                let is_loose = matches!(event, Event::TaskMemory { task, .. } if !self.ledger.labels.contains_key(task));
                let is_gone = event.node().is_some_and(|id| !there(id));
                if is_gone || is_loose || !self.ledger.takes(event) {
                    continue;
                }
                add(&mut self.ledger, change, self.decisions);
                add(&mut plain, change, self.decisions);
            }
            events.push(change.clone());
        }
        for (change, items) in &self.decisions.tied {
            let node = match change {
                Change::Event { event, .. } => event.node(),
                Change::Put { .. } | Change::Remove { .. } => None,
            };
            let is_there = node.is_none_or(|id| self.base.has_file(id));
            if is_there && self.has_all(items) && !self.is_of_rejected(change) {
                add(&mut self.ledger, change, self.decisions);
                add(&mut plain, change, self.decisions);
                events.push(change.clone());
            }
        }
        (events, plain)
    }

    /// Works through the days since the last dream: the lines that come before every other one, the night's events with the rest of them, and the operations among those of the list (D7 OD, E2).
    fn score(
        &mut self,
        state: &State,
        plain: &LedgerState,
        mut events: Vec<Change>,
    ) -> (Vec<Change>, Vec<Change>) {
        let Some(facts) = &self.decisions.facts else {
            return (Vec::new(), events);
        };
        // The scores are worked out from the files that the run's own commit changed, so that its operations are found again.
        let files = self
            .around
            .as_ref()
            .map_or(&self.base, |(before, _)| before);
        let known = (state, plain);
        let worked = worked(known, files, (self.decisions, facts), self.given.knows);
        let mut first = Vec::new();
        for (key, event) in worked.lines {
            let is_first = matches!(event, Event::ScoreSet { .. }) && what(&key) == FIRST;
            let change = Change::Event { key, event };
            add(&mut self.ledger, &change, self.decisions);
            if is_first {
                first.push(change);
            } else {
                events.push(change);
            }
        }
        if let (Some((before, after)), Earlier::Made(keys)) = (&self.around, &mut self.earlier) {
            let ops = worked.steps.iter().map(|step| &step.op);
            keys.extend(made(ops, before, after));
        }
        for Step { op, line } in worked.steps {
            let line = line.map(|(key, event)| Change::Event { key, event });
            let key = op.key();
            if let Some(known) = self.list.iter_mut().find(|known| known.op.key() == key) {
                known.own.extend(line);
                known.ties.after = None;
            } else {
                let own = line.into_iter().collect();
                self.list.push(Decision { own, ..alone(op) });
            }
        }
        self.built.told.extend(worked.told);
        (first, events)
    }

    /// Decides for each operation whether it is tried at all.
    fn sort_out(&mut self) -> Vec<Decision> {
        let mut seen = BTreeSet::new();
        let mut ready: Vec<Decision> = Vec::new();
        let list = std::mem::take(&mut self.list);
        for decision in &list {
            let key = decision.op.key();
            self.built.asked.push(key.clone());
            let fate = match self.given.refused.get(&key) {
                Some(code) => self.refuse(decision, code),
                None => self.fate(decision),
            };
            if matches!(fate, Fate::Apply) && !seen.insert(key.clone()) {
                let other = ready.iter_mut().find(|other| other.op.key() == key);
                if !other.is_some_and(|other| waiting::join(other, decision)) {
                    self.built.faults.push((key, "twice"));
                }
                continue;
            }
            self.settle(decision, fate, &mut ready);
        }
        self.list = list;
        ready
    }

    /// Brings back or drops what a fresh start left on the bench (WR11, D1 SF5).
    fn clear_old(&mut self, ready: &mut Vec<Decision>) {
        if matches!(self.earlier, Earlier::Made(_)) {
            return;
        }
        for ((scope, id), was_live) in self.given.before_fresh {
            let known = self.ledger.nodes.get(id);
            let is_known = known.is_some_and(|n| n.approved.is_some() || n.bench.is_some());
            let Some(node) = self.base.benched(scope, id) else {
                continue;
            };
            if is_known || (!was_live && is_users(node)) {
                continue;
            }
            let (scope, id) = (scope.clone(), id.clone());
            let op = if *was_live {
                Op::Unbench { scope, id }
            } else {
                let reason = DeleteReason::Dropped;
                Op::Delete { scope, id, reason }
            };
            let decision = alone(op);
            let fate = match self.given.refused.get(&decision.op.key()) {
                Some(code) => Fate::Wait(WaitsFor::Refused(code.clone())),
                None => self.checked(&decision),
            };
            self.settle(&decision, fate, ready);
        }
    }

    fn settle(&mut self, decision: &Decision, fate: Fate, ready: &mut Vec<Decision>) {
        let key = decision.op.key();
        match fate {
            Fate::Apply => ready.push(decision.clone()),
            Fate::Events => self.own.extend(decision.own.iter().cloned()),
            Fate::Wait(why) => self.wait(decision.clone(), why),
            Fate::Back => self.own.extend(decision.back.iter().cloned()),
            Fate::Again => self.say_again(decision),
            Fate::Gone => {}
            Fate::Over(told) => {
                self.own.extend(decision.own.iter().filter_map(not_again));
                self.built.told.push(told);
            }
            Fate::Fault(what) => self.built.faults.push((key, what)),
            Fate::Drop(told) => {
                let drop = dropping(decision, self.decisions);
                self.built.told.push(told);
                let refused = self.given.refused.get(&drop.op.key());
                match refused.map(|code| WaitsFor::Refused(code.clone())) {
                    Some(why) => self.wait(drop, why),
                    None => match self.checked(&drop) {
                        Fate::Wait(why) => self.wait(drop, why),
                        _ => ready.push(drop),
                    },
                }
            }
        }
    }

    /// Whether the memory is to leave the bench on another night, since that couldn't be written tonight.
    fn waits_to_drop(&self, scope: &Scope, id: &NodeId) -> bool {
        self.kept.iter().any(|(one, _)| {
            let is_drop =
                matches!(&one.op, Op::Delete { reason, .. } if *reason == DeleteReason::Dropped);
            is_drop && one.op.subject() == (scope, id)
        })
    }

    /// Makes a claim of what the user said tonight of a memory that is gone (WR12).
    fn say_again(&mut self, decision: &Decision) {
        if let Some(ties) = &decision.ties.again {
            let changes = decision.back.iter().chain(ties);
            self.own.extend(changes.cloned());
        }
    }

    fn wait(&mut self, decision: Decision, why: WaitsFor) {
        let key = decision.op.key();
        if why.is_told() {
            let (_, id, scope) = key.clone();
            self.built.told.push(Told::Waits(scope, id, why.clone()));
        }
        self.built.waiting.push((key, why.clone()));
        self.kept.push((decision, why));
    }

    /// An operation the checker refused in this night (WR7).
    fn refuse(&self, decision: &Decision, code: &str) -> Fate {
        if decision.refusals + 1 < MOST_REFUSALS {
            return Fate::Wait(WaitsFor::Refused(code.to_owned()));
        }
        let (scope, id) = decision.op.subject();
        let told = Told::RefusedThrice(scope.clone(), id.clone());
        match (&decision.op, self.base.benched(scope, id)) {
            (Op::Promote { .. }, Some(node)) if !is_kept(node) => Fate::Drop(told),
            _ => Fate::Over(told),
        }
    }

    fn fate(&self, decision: &Decision) -> Fate {
        if let Some(what) = fault(&decision.op) {
            return Fate::Fault(what);
        }
        match &self.earlier {
            Earlier::Made(keys) if keys.contains(&decision.op.key()) => return Fate::Events,
            Earlier::Made(keys) if self.has_dropped(decision, keys) => return Fate::Again,
            Earlier::Made(keys) if !self.still_matches(decision, keys) => return Fate::Back,
            Earlier::Made(_) => return Fate::Wait(WaitsFor::NoMemory),
            Earlier::Unclear if self.is_done(&decision.op) => return self.done_unclear(decision),
            Earlier::Unclear | Earlier::None => {}
        }
        let (scope, id) = decision.op.subject();
        if self.base.buried(scope, id).is_some() {
            return match decision.op {
                Op::Bench { .. } => Fate::Fault("buried"),
                _ => Fate::Gone,
            };
        }
        if decision.is_stopped_by_yes(&self.ledger) {
            return Fate::Gone;
        }
        if !self.is_matched(decision) || !self.has_items(decision) {
            return Fate::Back;
        }
        if self.is_rejected_since(decision) {
            return Fate::Wait(WaitsFor::Rejection);
        }
        let there = self
            .base
            .live(scope, id)
            .or_else(|| self.base.benched(scope, id));
        let Some(node) = there else {
            return match decision.op {
                _ if self.base.has_file(id) => Fate::Fault("scope"),
                Op::Bench { .. } => self.checked(decision),
                // The user's own delete leaves a tombstone, and this doesn't.
                Op::AddEvidence { .. } => Fate::Again,
                _ => Fate::Gone,
            };
        };
        if let Some(old) = &decision.made_on
            && seen(&self.base, scope, id).is_none_or(|now| now.file != old.file)
        {
            let same_text = approved_hash(node) == old.text;
            return match decision.op {
                Op::AddEvidence { .. } if !same_text => Fate::Back,
                _ => Fate::Wait(WaitsFor::Changed),
            };
        }
        if self.is_done(&decision.op) {
            return Fate::Gone;
        }
        self.allowed(decision, node)
    }

    /// Whether this run's own commit has dropped the memory that tonight's words are for (WR13).
    fn has_dropped(&self, decision: &Decision, made: &BTreeSet<OpKey>) -> bool {
        let (kind, id, scope) = decision.op.key();
        let is_dropped = |stone: &Tombstone| stone.reason.contains(&DeleteReason::Dropped);
        kind == OpKind::AddEvidence
            && self.base.buried(&scope, &id).is_some_and(is_dropped)
            && made.contains(&(OpKind::Delete, id, scope))
    }

    /// A result that is there when nobody can tell who made it (WR13).
    fn done_unclear(&self, decision: &Decision) -> Fate {
        let (_, id) = decision.op.subject();
        let score = self.ledger.nodes.get(id).and_then(|node| node.score);
        match decision.op {
            Op::Promote { .. } if score.is_some() => Fate::Gone,
            _ => Fate::Events,
        }
    }

    /// OPS1, OPS4, OPS5 and WR11.
    fn allowed(&self, decision: &Decision, node: &NodeFile) -> Fate {
        let (scope, id) = decision.op.subject();
        let known = self.ledger.nodes.get(id);
        let live = self.base.live(scope, id).is_some();
        let placed = live && known.is_some_and(|node| node.placed.is_some());
        let bench = known
            .and_then(|node| node.bench.as_ref())
            .map(|bench| bench.state);
        match &decision.op {
            Op::Delete { reason, .. } if live && *reason == DeleteReason::Dropped => {
                Fate::Fault("reason")
            }
            Op::Delete { .. } | Op::BenchStale { .. } | Op::Demote { .. }
                if is_kept(node) || placed =>
            {
                Fate::Over(Told::Kept(scope.clone(), id.clone()))
            }
            Op::AddEvidence { .. } | Op::Demote { .. } if node.kind == Kind::Index => {
                Fate::Fault("index")
            }
            Op::BenchStale { .. } | Op::Demote { .. } if !live => Fate::Fault("notLive"),
            Op::Unbench { .. } if bench != Some(BenchState::Stale) => Fate::Fault("notStale"),
            Op::Promote { .. } => match known.and_then(|node| node.approved) {
                None => Fate::Gone,
                Some(_) if bench.is_none() => Fate::Wait(WaitsFor::NoProbation),
                Some(approved) if approved == approved_hash(node) || node.protected => {
                    self.checked(decision)
                }
                Some(_) if is_kept(node) => Fate::Over(Told::Kept(scope.clone(), id.clone())),
                Some(_) => Fate::Drop(Told::NotApproved(scope.clone(), id.clone())),
            },
            _ => self.checked(decision),
        }
    }

    /// What the checker would refuse for sure, without a round of its own.
    fn checked(&self, decision: &Decision) -> Fate {
        let (scope, id) = decision.op.subject();
        let title = match &decision.op {
            Op::Bench { node, .. } => Some(&node.title),
            Op::Promote { .. } | Op::Delete { .. } => {
                let node = self
                    .base
                    .benched(scope, id)
                    .or_else(|| self.base.live(scope, id));
                node.map(|node| &node.title)
            }
            _ => None,
        };
        if title.is_some_and(|title| !self.given.values.allow_title(title)) {
            return Fate::Wait(WaitsFor::SecretTitle);
        }
        Fate::Apply
    }

    fn is_matched(&self, decision: &Decision) -> bool {
        let (scope, _) = decision.op.subject();
        let mut matched = decision.matched.iter();
        matched.all(|(id, hash)| seen_near(&self.base, scope, id) == *hash)
    }

    /// Whether every instruction it rests on is still on the list.
    fn has_items(&self, decision: &Decision) -> bool {
        self.has_all(&decision.ties.items)
    }

    fn has_all(&self, items: &BTreeMap<NodeId, ProjectId>) -> bool {
        items.iter().all(|(id, project)| {
            let list = self.pending.get(&Scope::Project(project.clone()));
            list.is_some_and(|list| list.contains_key(id))
        })
    }

    /// Whether the user has rejected something that the decision's calls showed (D5 BE1).
    fn is_rejected_since(&self, decision: &Decision) -> bool {
        let is_rejection =
            |why: &DeleteReason| matches!(why, DeleteReason::UserRejected | DeleteReason::Undone);
        decision.ties.shown.iter().any(|id| {
            let mut stones = self.base.scopes().filter_map(|of| self.base.buried(of, id));
            stones.any(|stone| stone.reason.iter().any(is_rejection))
        })
    }

    /// As [`Self::is_matched`], in a tree that has this run's own commit: what that commit changed is no change of the user's (WR13).
    fn still_matches(&self, decision: &Decision, made: &BTreeSet<OpKey>) -> bool {
        let (scope, _) = decision.op.subject();
        decision.matched.iter().all(|(id, hash)| {
            let now = seen_near(&self.base, scope, id);
            let mut ours = made.iter().filter(|(_, of, _)| of == id);
            now == *hash || ours.any(|(kind, ..)| now.is_some() || *kind == OpKind::Delete)
        })
    }

    /// Whether the operation's result is in memory (WR13).
    fn is_done(&self, op: &Op) -> bool {
        is_done(op, &self.base)
    }

    /// Tries one operation on a copy, and keeps the copy only when all of it fits.
    fn apply(&mut self, decision: Decision) {
        let key = decision.op.key();
        let (kind, id, scope) = key.clone();
        if let Some(why) = self.went.get(&(scope.clone(), id.clone())) {
            if *why == DeleteReason::Dropped {
                self.say_again(&decision);
            }
            return;
        }
        if decision.ties.again.is_some() && self.waits_to_drop(&scope, &id) {
            // The night that carries the drop out won't look at these words again.
            self.say_again(&decision);
            return;
        }
        if self.given.without_memory {
            self.wait(decision, WaitsFor::NoMemory);
            return;
        }
        let first = decision.ties.after.as_ref();
        if first.is_some_and(|first| !self.built.touched.contains_key(first)) {
            return;
        }
        let counts = kind != OpKind::AddEvidence;
        if counts && self.changed == MOST_MEMORIES {
            self.wait(decision, WaitsFor::TooMany);
            return;
        }
        let mut tried = self.draft.clone();
        tried.wrote.clear();
        let left = self.ids.get(&scope).cloned().unwrap_or_default();
        let mut placer = Placer {
            ids: left,
            dream_logic: &self.decisions.dream_logic,
            at: &self.decisions.at,
        };
        let answers = self.run(&decision, &mut tried, &mut placer);
        let ids = placer.ids;
        let mut touched = match answers {
            Ok(touched) if tried.is_whole(&scope) => touched,
            Ok(_) => return self.wait(decision, WaitsFor::NoPlace),
            Err(why) => return self.wait(decision, why),
        };
        touched.append(&mut tried.wrote);
        tried.wrote = self.draft.wrote.union(&touched).cloned().collect();
        if tried.changed(&self.base) > MOST_FILES {
            self.wait(decision, WaitsFor::TooManyFiles);
            return;
        }
        touched.insert((scope.clone(), PathKind::Node, id.clone()));
        touched.insert((scope.clone(), PathKind::Bench, id.clone()));
        self.draft = tried;
        self.ids.insert(scope.clone(), ids);
        self.changed += usize::from(counts);
        if self.decisions.facts.is_some() {
            self.built.told.extend(self.gone(&decision.op));
        }
        if let Op::Delete { reason, .. } = &decision.op {
            self.went.insert((scope, id), *reason);
        }
        self.own.extend(decision.own);
        self.built.touched.insert(key, touched);
    }

    /// One operation on `draft`; gives the files it answers for besides those it wrote.
    fn run(
        &self,
        decision: &Decision,
        draft: &mut Draft,
        placer: &mut Placer<'_>,
    ) -> Result<BTreeSet<Place>, WaitsFor> {
        let (scope, id) = decision.op.subject();
        let mut touched = BTreeSet::new();
        let mut answers = |ids: Vec<NodeId>| {
            touched.extend(
                ids.into_iter()
                    .map(|id| (scope.clone(), PathKind::Node, id)),
            );
        };
        match &decision.op {
            Op::Bench { node, .. } => {
                self.has_title(scope, &node.title)?;
                draft.put_bench(scope, NodeFile::clone(node));
            }
            Op::AddEvidence { items, .. } => {
                if let Some(node) = draft.live(scope, id) {
                    let node = with_evidence(node, items);
                    draft.put_live(scope, node.clone());
                    touched.extend(near_conflicts(draft, scope, &node)?);
                } else if let Some(node) = draft.benched(scope, id) {
                    let node = with_evidence(node, items);
                    draft.put_bench(scope, node);
                }
            }
            Op::Delete { reason, .. } => {
                let node = if draft.benched(scope, id).is_some() {
                    draft.take_bench(scope, id).ok_or(WaitsFor::NoPlace)?
                } else {
                    let (node, children) = placer.leave(draft, scope, id)?;
                    answers(children);
                    node
                };
                let at = self.decisions.at.clone();
                draft.bury(scope, Tombstone::because(&node, at, vec![*reason]));
            }
            Op::BenchStale { .. } => {
                let (mut node, children) = placer.leave(draft, scope, id)?;
                answers(children);
                node.links.retain(|link| link.rel == Rel::Conflicts);
                draft.put_bench(scope, node);
            }
            Op::Demote { .. } => {
                let kind = draft.live(scope, id).map_or(Kind::Index, |node| node.kind);
                let to_id = |link: &svapna_memory::Link| link.to == *id;
                draft.relink(scope, &NodeId::root(), |links| {
                    links.retain(|link| !to_id(link));
                });
                placer.under_index(draft, scope, id, kind)?;
            }
            Op::Unbench { .. } => {
                let node = self.go_live(draft, scope, id, &[])?;
                touched.extend(near_conflicts(draft, scope, &node)?);
                placer.under_index(draft, scope, id, node.kind)?;
            }
            Op::Promote { conflicts, .. } => {
                let node = self.go_live(draft, scope, id, conflicts)?;
                touched.extend(near_conflicts(draft, scope, &node)?);
                let may_root = !decision.ties.under_index
                    && (node.stated || node.kind == Kind::UserPreference);
                if may_root && placer.hang_in_root(draft, scope, id) {
                    return Ok(touched);
                }
                let entry = self.lowest(draft, scope, first_score(decision));
                if may_root && let Some(entry) = placer.swap(draft, scope, id, entry) {
                    touched.insert((scope.clone(), PathKind::Node, entry));
                    return Ok(touched);
                }
                placer.under_index(draft, scope, id, node.kind)?;
            }
        }
        Ok(touched)
    }

    /// Moves a benched memory to `nodes/`, with links only to live memories it conflicts with (OPS4, OPS6).
    fn go_live(
        &self,
        draft: &mut Draft,
        scope: &Scope,
        id: &NodeId,
        conflicts: &[NodeId],
    ) -> Result<NodeFile, WaitsFor> {
        let (count, most) = draft.count(scope);
        if count >= most {
            return Err(WaitsFor::ScopeFull);
        }
        let mut node = draft.take_bench(scope, id).ok_or(WaitsFor::NoPlace)?;
        self.has_title(scope, &node.title)?;
        node.links.retain(|link| link.rel == Rel::Conflicts);
        for to in conflicts {
            if !node.links.iter().any(|link| link.to == *to) {
                let (to, rel) = (to.clone(), Rel::Conflicts);
                node.links.push(svapna_memory::Link { to, rel });
            }
        }
        let is_live =
            |to: &NodeId| draft.live(scope, to).is_some() || draft.live(&Scope::User, to).is_some();
        node.links.retain(|link| is_live(&link.to));
        draft.put_live(scope, node.clone());
        if !draft.fits(scope, id, None) {
            return Err(WaitsFor::TooLong);
        }
        self.has_code(scope, &node)?;
        Ok(node)
    }

    /// Whether a file that was live before the night has this title, also when it leaves tonight.
    fn has_title(&self, scope: &Scope, title: &str) -> Result<(), WaitsFor> {
        let mut same = self.base.titled(scope, title);
        same.next().map_or(Ok(()), |_| Err(WaitsFor::TitleTaken))
    }

    /// WR3: every reference that is new in `nodes/` was found.
    fn has_code(&self, scope: &Scope, node: &NodeFile) -> Result<(), WaitsFor> {
        let Some(results) = self.given.refs else {
            return Ok(());
        };
        let path = path_of(scope, PathKind::Node, &node.id);
        let Ok(bytes) = node.to_bytes(&path) else {
            return Ok(());
        };
        let change = [FileChange::Put { path, bytes }];
        let new = new_refs(&change, self.tree, self.given.values, Some(Action::Dream));
        let found =
            |(project, code): &(_, _)| results.get(project, code) == Some(RefResult::Present);
        if new.iter().all(found) {
            Ok(())
        } else {
            Err(WaitsFor::CodeNotFound)
        }
    }

    /// The root's entry a memory with this score may take the place of (PL7).
    fn lowest(&self, draft: &Draft, scope: &Scope, below: u32) -> Option<NodeId> {
        let entries = draft.opens(scope, &NodeId::root()).into_iter();
        let scored = entries.filter_map(|id| {
            let node = draft.live(scope, &id)?;
            let known = self.ledger.nodes.get(&id)?;
            let free = !is_kept(node) && known.placed.is_none();
            let scored = known.score.filter(|old| *old < below);
            let old = scored.filter(|_| free && node.kind != Kind::Index)?;
            Some((old, id))
        });
        scored.min().map(|(_, id)| id)
    }

    /// What the note says of an operation of the scores.
    fn gone(&self, op: &Op) -> Option<Told> {
        let (scope, id) = op.subject();
        let is_index = |node: &NodeFile| node.kind == Kind::Index;
        if self.base.live(scope, id).is_some_and(is_index) {
            return None;
        }
        let told = match op {
            Op::Delete { reason, .. } if *reason == DeleteReason::Faded => Told::Faded,
            Op::Delete { reason, .. } if *reason == DeleteReason::Stale => Told::Stale,
            Op::BenchStale { .. } => Told::Hidden,
            _ => return None,
        };
        Some(told(scope.clone(), id.clone()))
    }

    /// NU3: a dream's index that held nothing before the night, and still doesn't after everything else, goes last.
    fn empty_indexes(&mut self) {
        if self.decisions.facts.is_none() || self.earlier != Earlier::None {
            return;
        }
        let mut empty = Vec::new();
        for scope in self.base.scopes() {
            for node in self.base.all_live(scope) {
                let known = self.ledger.nodes.get(&node.id);
                let is_placed = known.is_some_and(|known| known.placed.is_some());
                let is_empty = [&self.base, &self.draft].into_iter().all(|draft| {
                    let index = draft.live(scope, &node.id);
                    index.is_some_and(|index| index.targets(Rel::Open).next().is_none())
                });
                if is_empty && holds(node).is_some() && !is_kept(node) && !is_placed {
                    empty.push(alone(Op::Delete {
                        scope: scope.clone(),
                        id: node.id.clone(),
                        reason: DeleteReason::Faded,
                    }));
                }
            }
        }
        for decision in empty {
            let key = decision.op.key();
            let is_refused = self.given.refused.contains_key(&key);
            if !is_refused && matches!(self.checked(&decision), Fate::Apply) {
                self.built.asked.push(key);
                self.apply(decision);
            }
        }
    }

    /// WR11: what is on the bench without its ledger line.
    fn probations(&mut self) {
        if self.earlier != Earlier::None {
            return;
        }
        let scopes: Vec<_> = self.base.scopes().cloned().collect();
        for scope in scopes {
            for node in self.base.bench(&scope) {
                if self.draft.benched(&scope, &node.id).is_none() {
                    continue;
                }
                let known = self.ledger.nodes.get(&node.id);
                let place = (scope.clone(), node.id.clone());
                let was_live = self.given.before_fresh.get(&place);
                let is_cleared = was_live.is_some_and(|was_live| *was_live || !is_users(node));
                if is_cleared || known.is_some_and(|node| node.bench.is_some()) {
                    continue;
                }
                if known.is_some_and(|node| node.approved.is_some()) {
                    let day = self.decisions.day.clone();
                    self.own.push(probation(&node.id, day));
                } else {
                    let outside = Told::Outside(scope.clone(), node.id.clone());
                    self.built.told.push(outside);
                }
            }
        }
    }

    fn finish(
        mut self,
        state: &State,
        first: Vec<Change>,
        events: Vec<Change>,
    ) -> Result<Built, MemoryError> {
        if self.given.without_memory {
            self.built.told.push(Told::WithoutMemory);
        }
        self.built.files = self.draft.finish(&self.base, &self.decisions.at)?;
        if self.decisions.facts.is_some() {
            let both = match &self.around {
                Some((before, after)) => Some((before, after)),
                None => (!self.built.files.is_empty()).then_some((&self.base, &self.draft)),
            };
            let returned = |scope: &Scope, id: &NodeId| {
                let known = state.ledger.nodes.get(id);
                let bench = known.and_then(|node| node.bench.as_ref());
                let place = (scope.clone(), id.clone());
                bench.is_some_and(|bench| bench.state == BenchState::Stale)
                    || self.given.before_fresh.get(&place) == Some(&true)
            };
            self.built.lists = both.map(|(before, after)| lists(before, after, returned));
        }
        let mut kept = std::mem::take(&mut self.kept);
        for (decision, why) in &mut kept {
            if matches!(why, WaitsFor::Refused(_)) {
                decision.refusals += 1;
            }
            let (scope, id) = decision.op.subject();
            let near = scope.clone();
            let now = seen(&self.draft, scope, id);
            decision.made_on = decision.made_on.take().and(now);
            for (id, hash) in &mut decision.matched {
                *hash = seen_near(&self.draft, &near, id);
            }
        }
        let made = matches!(self.earlier, Earlier::Made(_));
        let is_line = |change: &Change| matches!(change, Change::Event { .. });
        let (own, second): (Vec<Change>, Vec<Change>) = if made {
            self.own.into_iter().partition(is_line)
        } else {
            (Vec::new(), self.own)
        };
        let all = first.into_iter().chain(own).chain(events).chain(second);
        let all = all.filter_map(|change| Self::unmixed(&self.mixed, change));
        let all = all.filter_map(|change| on_the_list_now(state, change));
        let mut all: Vec<Change> = all.collect();
        let items = waiting::settle(state, &self.list, &all, kept)?;
        all.extend(items);
        let all = all.into_iter();
        let all = all.map(|change| waiting::with_unread(state, change));
        self.built.changes = all.collect();
        if self.decisions.facts.is_some() {
            let before = self
                .around
                .as_ref()
                .map_or(&self.base, |(before, _)| before);
            let trees = (before, &self.draft);
            let after = After::new(state, trees, &self.built, (self.decisions, self.given));
            self.built.after = Some(after);
        }
        Ok(self.built)
    }
}

fn rejected_in(state: &State) -> BTreeSet<NodeId> {
    let items = state.candidates.values().flatten();
    let rejected = items.filter(|(id, item)| Rejected::read(id, item).is_some());
    rejected.map(|(id, _)| id.clone()).collect()
}

/// The operations whose result `after` has and `before` hadn't (WR13).
/// # Errors
/// Any [`MemoryError`] of the two trees.
pub fn applied(
    decisions: &Decisions,
    before: &dyn TreeView,
    after: &dyn TreeView,
) -> Result<BTreeSet<OpKey>, MemoryError> {
    let (before, after) = (Draft::read(before)?, Draft::read(after)?);
    let ops = decisions.list.iter().map(|decision| &decision.op);
    Ok(made(ops, &before, &after))
}

fn made<'a>(ops: impl Iterator<Item = &'a Op>, before: &Draft, after: &Draft) -> BTreeSet<OpKey> {
    let made = ops.filter(|op| match op {
        Op::AddEvidence { scope, id, items } => {
            let node = |draft: &Draft| draft.live(scope, id).or(draft.benched(scope, id)).cloned();
            let then = node(before).map(|node| with_evidence(&node, items).evidence);
            let had = node(before).map(|node| node.evidence);
            then != had && then == node(after).map(|node| node.evidence)
        }
        op => is_done(op, after) && !is_done(op, before),
    });
    made.map(Op::key).collect()
}

/// An operation with nothing that belongs to it.
fn alone(op: Op) -> Decision {
    Decision {
        op,
        made_on: None,
        matched: BTreeMap::new(),
        own: Vec::new(),
        back: Vec::new(),
        keep: None,
        refusals: 0,
        ties: Ties::default(),
    }
}

/// Two that say the same aren't asked about again when their one memory was refused for good (WR7, D5 US2).
fn not_again(change: &Change) -> Option<Change> {
    let Change::Event {
        event: Event::Paired {
            one, other, texts, ..
        },
        ..
    } = change
    else {
        return None;
    };
    Some(Change::of(Event::Paired {
        one: one.clone(),
        other: other.clone(),
        texts: texts.clone(),
        came: Pair::No,
    }))
}

fn is_done(op: &Op, draft: &Draft) -> bool {
    let (scope, id) = op.subject();
    let live = draft.live(scope, id);
    match op {
        Op::Bench { .. } => draft.has_file(id),
        Op::Promote { .. } | Op::Unbench { .. } => live.is_some(),
        Op::BenchStale { .. } => draft.benched(scope, id).is_some(),
        Op::Demote { .. } => !draft.opens(scope, &NodeId::root()).contains(id) && live.is_some(),
        Op::Delete { reason, .. } => draft
            .buried(scope, id)
            .is_some_and(|tombstone| tombstone.reason == [*reason]),
        Op::AddEvidence { items, .. } => {
            let node = live.or_else(|| draft.benched(scope, id));
            node.is_some_and(|node| {
                let has = |hash| node.evidence.iter().any(|item| item.hash == hash);
                items.iter().all(|item| has(item.hash))
            })
        }
    }
}

/// WR4: what hangs on another goes last, then by kind, promotions with the highest score first, then by id.
fn order(ready: &mut [Decision]) {
    ready.sort_by_cached_key(|decision| {
        let (kind, id, scope) = decision.op.key();
        let rank = match kind {
            OpKind::Promote => u32::MAX - first_score(decision),
            _ => 0,
        };
        (decision.ties.after.is_some(), kind, rank, id, scope)
    });
}

/// The score a promotion gives its memory.
fn first_score(decision: &Decision) -> u32 {
    let (_, id) = decision.op.subject();
    let mut values = decision.own.iter().rev().filter_map(|change| match change {
        Change::Event {
            event: Event::ScoreSet { node, value, .. },
            ..
        } if node == id => Some(*value),
        _ => None,
    });
    values.next().unwrap_or(FIRST_SCORE)
}

/// What no dream does, whoever asks (OPS1, OPS7).
fn fault(op: &Op) -> Option<&'static str> {
    let (_, id) = op.subject();
    if id.is_root() {
        return Some("id");
    }
    match op {
        Op::Delete { reason, .. } => match reason {
            DeleteReason::Faded | DeleteReason::Stale | DeleteReason::Dropped => None,
            DeleteReason::UserDeleted | DeleteReason::UserRejected | DeleteReason::Undone => {
                Some("reason")
            }
        },
        Op::Bench { node, .. } if node.links.iter().any(|link| link.rel == Rel::Open) => {
            Some("links")
        }
        _ => None,
    }
}

/// Whether the user wrote or edited it.
pub(crate) fn is_users(node: &NodeFile) -> bool {
    node.protected || node.author == Author::User
}

/// Whether the file itself says that no dream may remove it (OPS1).
pub(super) fn is_kept(node: &NodeFile) -> bool {
    node.pinned || is_users(node)
}

/// The memories that a changed live one is in conflict with, whichever of the two holds the link; each shows the other, so each must still fit (M2 SZ5, WK5).
fn near_conflicts(draft: &Draft, scope: &Scope, node: &NodeFile) -> Result<Vec<Place>, WaitsFor> {
    let mut near = draft.linkers(scope, &node.id);
    near.retain(|(scope, id)| {
        let from = draft.live(scope, id);
        from.is_some_and(|from| from.targets(Rel::Conflicts).any(|to| *to == node.id))
    });
    near.extend(node.targets(Rel::Conflicts).map(|id| {
        let own = draft.live(scope, id).is_some();
        let near = if own { scope } else { &Scope::User };
        (near.clone(), id.clone())
    }));
    let places = near.into_iter().map(|(scope, id)| {
        let fits = draft.fits(&scope, &id, None);
        fits.then_some((scope, PathKind::Node, id))
    });
    places.collect::<Option<_>>().ok_or(WaitsFor::TooLong)
}

/// The file with its folder, but without its links and `updated` (WR6).
pub(super) fn seen(draft: &Draft, scope: &Scope, id: &NodeId) -> Option<Seen> {
    let live = draft.live(scope, id).map(|node| (node, PathKind::Node));
    let there = live.or_else(|| draft.benched(scope, id).map(|node| (node, PathKind::Bench)));
    let (node, kind) = there?;
    let path = path_of(scope, kind, id);
    let bare = NodeFile {
        links: Vec::new(),
        updated: node.created.clone(),
        ..node.clone()
    };
    let bytes = bare.to_bytes(&path).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(Seen {
        file: hash_parts(&[path.to_string(), text]),
        text: approved_hash(node),
    })
}

/// The hash of a memory of the scope, or else of the user's; what is the user's may rest on any project's.
pub(super) fn seen_near(draft: &Draft, scope: &Scope, id: &NodeId) -> Option<Hash> {
    let own = seen(draft, scope, id);
    let near = own.or_else(|| match scope {
        Scope::Project(_) => seen(draft, &Scope::User, id),
        Scope::User => draft.scopes().find_map(|scope| seen(draft, scope, id)),
    });
    near.map(|seen| seen.file)
}

/// What a caller stores with a decision about a file of `tree` (WR6).
/// # Errors
/// Any [`MemoryError`] of `tree`.
pub fn seen_in(
    tree: &dyn TreeView,
    scope: &Scope,
    id: &NodeId,
) -> Result<Option<Seen>, MemoryError> {
    Ok(seen(&Draft::read(tree)?, scope, id))
}

/// The bench file of a promotion that can't happen goes, with its candidate (OPS4, WR7).
fn dropping(decision: &Decision, decisions: &Decisions) -> Decision {
    let (scope, id) = decision.op.subject();
    let day = decisions.day.clone();
    let mut own = vec![bench_event(id, BenchState::None, day)];
    own.extend(decision.back.iter().cloned());
    if let Some(keep) = &decision.keep {
        own.push(Change::Remove {
            store: ItemStore::Candidates,
            scope: keep.scope.clone(),
            id: keep.id.clone(),
        });
    }
    Decision {
        op: Op::Delete {
            scope: scope.clone(),
            id: id.clone(),
            reason: DeleteReason::Dropped,
        },
        matched: BTreeMap::new(),
        own,
        back: Vec::new(),
        refusals: 0,
        ..decision.clone()
    }
}

pub(crate) fn bench_event(node: &NodeId, state: BenchState, day: svapna_memory::Date) -> Change {
    let key = format!("bench:{node}:{}:{}", state.as_str(), day.as_str());
    let event = Event::Bench {
        node: node.clone(),
        state,
        since: day.clone(),
        from: day,
        until: None,
    };
    Change::Event { key, event }
}

pub(crate) fn probation(node: &NodeId, day: svapna_memory::Date) -> Change {
    bench_event(node, BenchState::Probation, day)
}

fn add(ledger: &mut LedgerState, change: &Change, decisions: &Decisions) {
    if let Change::Event { key, event } = change {
        ledger.add(key, event.clone(), decisions.at.as_str());
    }
}
