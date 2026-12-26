//! What the groups of one bucket lead to; no model and no clock (V2.5 D5 GR2, GR7 to GR9).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Date, NodeId, Scope};
use svapna_store::{ChatId, ProjectId};

use super::answer::{Groups, Shown};
use super::candidate::{Candidate, Claim, Place, Proof, RejectedBefore, Standing, add};
use super::known::{Known, Learned, is_same};
use super::lines::Line;
use crate::change::{Left, Origin};
use crate::reading::{Kind, Observation, Related, Relation};

/// What a new line stands for.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum From {
    /// Something the night read, tonight or earlier.
    Observation(Box<Observation>),
    /// An instruction that waits.
    Item(NodeId),
    /// A candidate that no grouping has seen (GR6).
    Candidate(Box<Candidate>),
}

/// Something to be grouped.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct New {
    pub(super) from: From,
    /// The id of its candidate, should it become one.
    pub(super) id: NodeId,
    pub(super) kind: Kind,
    pub(super) claim: Option<String>,
    pub(super) path: Option<String>,
    pub(super) applies_when: String,
    pub(super) memory: Option<Related>,
    pub(super) proofs: Vec<Proof>,
}

impl New {
    pub(super) fn line(&self) -> Line {
        Line {
            mark: "new",
            kind: self.kind,
            text: self.claim.clone().unwrap_or_default(),
            when: self.applies_when.clone(),
        }
    }

    fn is_related(&self, relation: Relation, id: &NodeId) -> bool {
        let related = self.memory.as_ref();
        let known = self.candidate().map(|candidate| &candidate.contradicts);
        related.is_some_and(|memory| memory.relation == relation && memory.id == *id)
            || relation == Relation::Contradicts
                && known.is_some_and(|known| known.contains(id.as_str()))
    }

    fn typed(&self) -> impl Iterator<Item = &Proof> {
        let proofs = self.proofs.iter();
        proofs.filter(|proof| proof.origin == Origin::Typed)
    }

    fn last(&self) -> Option<(&str, Option<&str>)> {
        self.proofs.iter().map(Proof::when).max()
    }

    /// Those with typed words first, then the oldest.
    fn order(&self) -> (bool, Option<(&str, Option<&str>)>, &NodeId) {
        let oldest = self.typed().map(Proof::when).min();
        let any = self.proofs.iter().map(Proof::when).min();
        (oldest.is_none(), oldest.or(any), &self.id)
    }

    /// The mark of the last failure about a candidate that no grouping has seen.
    pub(super) fn failed(&self) -> Option<&String> {
        self.candidate()?.failed.as_ref()
    }

    pub(super) const fn candidate(&self) -> Option<&Candidate> {
        match &self.from {
            From::Candidate(candidate) => Some(candidate),
            From::Observation(_) | From::Item(_) => None,
        }
    }
}

/// Why a candidate is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    /// It says what this one says.
    Merged(NodeId),
    /// Nothing new came for too long.
    Expired,
    /// The user took the instruction it rested on off the list.
    Dropped,
}

/// Where an instruction of the waiting list stands after the night.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moved {
    /// It is this candidate now.
    To(NodeId),
    /// It leaves.
    Left(Left),
}

/// Words of the user against a live or benched memory (CF, BE4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// The memory's scope.
    pub scope: Scope,
    /// The memory.
    pub memory: NodeId,
    /// The project the words are from.
    pub project: ProjectId,
    /// The candidate that says otherwise, or the memory the words went to.
    pub candidate: NodeId,
    /// The words.
    pub proofs: Vec<Proof>,
    /// Whether the memory is still on the bench.
    pub benched: bool,
}

/// What a night's grouping leads to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grouped {
    /// The candidates that are new or changed.
    pub candidates: BTreeMap<NodeId, Candidate>,
    /// The sources that candidates hadn't got, and what is only context for a memory, for the ledger.
    pub sources: Vec<(NodeId, Proof)>,
    /// The candidates that are gone.
    pub gone: BTreeMap<NodeId, (ProjectId, Gone)>,
    /// The new sources of memories, by the project they are from (D3 OPS2).
    pub evidence: BTreeMap<(Scope, NodeId, ProjectId), Vec<Proof>>,
    /// The benched memories that say what the user has rejected since (BE4).
    pub rejected: BTreeMap<(Scope, NodeId), RejectedBefore>,
    /// The memories that were there and didn't help, each with a task (GR9).
    pub not_working: BTreeSet<(NodeId, String)>,
    /// The waiting instructions that moved.
    pub items: BTreeMap<NodeId, (ProjectId, Moved)>,
    /// What speaks against memories.
    pub conflicts: Vec<Conflict>,
}

/// What the rules ask about a task.
#[derive(Clone, Copy)]
pub(super) struct Asks<'a> {
    /// Whether the memory was in front of the task (GR9).
    pub(super) had: &'a (dyn Fn(&ChatId, &str, &NodeId) -> bool + Send + Sync),
    /// Whether a correction is recorded for it by tonight.
    pub(super) is_corrected: &'a (dyn Fn(&str) -> bool + Send + Sync),
}

/// One bucket of a project with its groups.
pub(super) struct Bucketed<'a> {
    pub(super) project: &'a ProjectId,
    pub(super) known: Vec<Known<'a>>,
    pub(super) new: Vec<New>,
    /// When the night's candidates are made, and its day.
    pub(super) made: (&'a str, &'a Date),
    /// The new ones that weren't compared with everything tonight (GR5, GR6).
    pub(super) unmet: BTreeSet<NodeId>,
    pub(super) asks: Asks<'a>,
}

/// Where the new ones of a group went; a memory with whether it is on the bench.
#[derive(Clone)]
enum Target {
    Candidate(NodeId),
    Memory(Scope, NodeId, bool),
}

impl Bucketed<'_> {
    /// The groups that need no call: a pointer's place, and what the reader matched to a memory (GR2).
    pub(super) fn direct(&self) -> Groups {
        let mut groups = Vec::new();
        for (at, new) in self.new.iter().enumerate() {
            let known = self.known.iter().enumerate();
            let known = known.filter(|(_, known)| match (&new.path, known) {
                (Some(path), known) => known.is_at(path),
                (None, Known::Learned(memory)) => new.is_related(Relation::Supports, &memory.id),
                (None, _) => false,
            });
            let known: Vec<Shown> = known.map(|(place, _)| Shown::Known(place)).collect();
            let same = self.new.iter().enumerate().skip(at + 1);
            let same = same.filter(|(_, other)| match (&new.path, &other.path) {
                (Some(path), Some(other)) => is_same(path, other),
                _ => false,
            });
            let same = same.map(|(place, _)| Shown::New(place));
            let group: Vec<Shown> = known.into_iter().chain(same).collect();
            if !group.is_empty() || new.path.is_some() {
                groups.push([vec![Shown::New(at)], group].concat());
            }
        }
        Groups {
            groups,
            pairs: Vec::new(),
        }
    }

    /// Carries the groups of all calls out as one; new ones in none of them are left alone.
    pub(super) fn apply(&self, mut groups: Groups, to: &mut Grouped) {
        self.add_contradictions(&mut groups);
        let joined = apart(join(&groups.groups), &groups.pairs);
        let mut targets = BTreeMap::new();
        for group in &joined {
            let (mut new, mut known) = (Vec::new(), Vec::new());
            for one in group {
                match one {
                    Shown::New(at) => new.push(&self.new[*at]),
                    Shown::Known(at) => known.push(self.known[*at]),
                }
            }
            if new.is_empty() {
                continue;
            }
            new.sort_by(|a, b| a.order().cmp(&b.order()));
            let target = self.carry_out(&new, &known, to);
            for one in group {
                targets.insert(*one, (joined_place(&joined, *one), target.clone()));
            }
        }
        for [one, other] in &groups.pairs {
            self.oppose((*one, *other), (&joined, &targets), to);
            self.oppose((*other, *one), (&joined, &targets), to);
        }
    }

    /// What the reader said contradicts a memory counts as a pair, whatever the answer lists.
    fn add_contradictions(&self, groups: &mut Groups) {
        for (at, new) in self.new.iter().enumerate() {
            let known = self.known.iter().enumerate();
            for (place, known) in known {
                if let Known::Learned(memory) = known
                    && new.is_related(Relation::Contradicts, &memory.id)
                {
                    groups.pairs.push([Shown::New(at), Shown::Known(place)]);
                }
            }
        }
        groups.pairs.sort_unstable();
        groups.pairs.dedup();
    }

    /// GR7 and GR8 for one group; `new` has the one that names the candidate first.
    fn carry_out(&self, new: &[&New], known: &[Known<'_>], to: &mut Grouped) -> Target {
        let unseen = new.iter().filter_map(|new| new.candidate());
        let own: Vec<Known<'_>> = known
            .iter()
            .copied()
            .chain(unseen.map(Known::Candidate))
            .collect();
        let since = known.iter().filter_map(|known| known.rejection());
        let since = since.max_by(|a, b| a.at.cmp(&b.at));
        let is_rejected = |known: &Known<'_>| match (known, &since) {
            (Known::Learned(memory), Some(since)) => memory.benched && since.at > memory.created,
            _ => false,
        };
        for known in own.iter().filter(|known| is_rejected(known)) {
            if let (Known::Learned(memory), Some(since)) = (known, &since) {
                let key = (memory.scope.clone(), memory.id.clone());
                to.rejected.insert(key, since.clone());
            }
        }
        let ranked = own.iter().filter(|known| !is_rejected(known));
        let ranked = ranked.filter_map(|known| Some((known.rank()?, *known)));
        let best = ranked.min_by(|a, b| a.0.cmp(&b.0)).map(|(_, best)| best);
        let candidates: Vec<&Candidate> = own
            .iter()
            .filter_map(|known| match known {
                Known::Candidate(one) if known.rank().is_some() => Some(*one),
                _ => None,
            })
            .collect();
        let target = match best {
            Some(Known::Learned(memory)) => self.add_to_memory(memory, new, &candidates, to),
            Some(Known::Candidate(best)) => {
                let mut best = best.clone();
                if best.unseen && !self.unmet.contains(&best.id) {
                    best.unseen = false;
                    best.failed = None;
                    self.made.0.clone_into(&mut best.compared);
                }
                let id = best.id.clone();
                for other in candidates.iter().filter(|other| other.id != id) {
                    best.take_in(other, to);
                    self.leave(other, Gone::Merged(id.clone()), to);
                }
                self.grow(best, new, known, to)
            }
            Some(Known::Rejected(_)) | None => {
                let first = new[0];
                let claim = Claim {
                    kind: first.kind,
                    text: first.claim.clone(),
                    path: first.path.clone(),
                    applies_when: first.applies_when.clone(),
                };
                let id = first.id.clone();
                let unseen = self.unmet.contains(&id);
                let mut made = Candidate::new(id, self.project.clone(), claim, self.made);
                made.unseen = unseen;
                self.grow(made, new, known, to)
            }
        };
        let items = new.iter().filter_map(|new| match &new.from {
            From::Item(item) => Some(item),
            From::Observation(_) | From::Candidate(_) => None,
        });
        let theirs = candidates.iter().filter_map(|one| one.item.as_ref());
        for item in items.chain(theirs) {
            let moved = match &target {
                Target::Candidate(id) | Target::Memory(_, id, true) => Moved::To(id.clone()),
                Target::Memory(..) => Moved::Left(Left::Merged),
            };
            to.items.insert(item.clone(), (self.project.clone(), moved));
        }
        target
    }

    fn add_to_memory(
        &self,
        memory: &Learned,
        new: &[&New],
        candidates: &[&Candidate],
        to: &mut Grouped,
    ) -> Target {
        let (scope, id) = (memory.scope.clone(), memory.id.clone());
        let key = (scope, id, self.project.clone());
        let mut proofs = to.evidence.remove(&key).unwrap_or_default();
        let new = new.iter().filter(|new| new.candidate().is_none());
        let new = new.flat_map(|new| &new.proofs);
        for proof in new.chain(candidates.iter().flat_map(|one| &one.proofs)) {
            if let Some(task) = self.didnt_help(memory, proof) {
                to.not_working.insert((memory.id.clone(), task));
            } else if proof.counts_for(memory.kind) {
                add(&mut proofs, proof.clone(), memory.kind);
            } else {
                to.sources.push((memory.id.clone(), proof.clone()));
            }
        }
        for candidate in candidates {
            self.leave(candidate, Gone::Merged(memory.id.clone()), to);
        }
        if !proofs.is_empty() {
            to.evidence.insert(key, proofs);
        }
        Target::Memory(memory.scope.clone(), memory.id.clone(), memory.benched)
    }

    /// GR9: the task that had the live memory in front of it and was corrected all the same.
    fn didnt_help(&self, memory: &Learned, proof: &Proof) -> Option<String> {
        let Place::Chat {
            chat,
            task: Some(task),
            ..
        } = &proof.place
        else {
            return None;
        };
        let asks = &self.asks;
        let is_so =
            !memory.benched && (asks.is_corrected)(task) && (asks.had)(chat, task, &memory.id);
        is_so.then(|| task.clone())
    }

    fn leave(&self, candidate: &Candidate, why: Gone, to: &mut Grouped) {
        to.candidates.remove(&candidate.id);
        to.gone
            .insert(candidate.id.clone(), (self.project.clone(), why));
    }

    /// Gives a candidate the new sources of its group, and the rejections in it.
    fn grow(
        &self,
        mut candidate: Candidate,
        new: &[&New],
        known: &[Known<'_>],
        to: &mut Grouped,
    ) -> Target {
        let id = candidate.id.clone();
        if candidate.kind == Kind::Pointer {
            let newest = new.iter().filter(|new| new.candidate().is_none());
            let newest = newest.max_by(|a, b| (a.last(), &a.id).cmp(&(b.last(), &b.id)));
            if let Some(newest) = newest.filter(|new| new.last() >= candidate.last()) {
                candidate.applies_when.clone_from(&newest.applies_when);
            }
        }
        for new in new.iter().filter(|new| new.candidate().is_none()) {
            let related = new.memory.iter();
            let against = related.filter(|memory| memory.relation == Relation::Contradicts);
            let against = against.map(|memory| memory.id.to_string());
            candidate.contradicts.extend(against);
            let taken = candidate.take(new.proofs.iter().cloned(), self.made.1);
            to.sources
                .extend(taken.into_iter().map(|proof| (id.clone(), proof)));
            if let From::Item(item) = &new.from {
                candidate.item.get_or_insert_with(|| item.clone());
            }
        }
        for before in known.iter().filter_map(|known| known.rejection()) {
            candidate.reject_before(before);
        }
        to.candidates.insert(id.clone(), candidate);
        Target::Candidate(id)
    }

    /// Notes the typed words of `one`'s group against what `other` stands for (CF, CA1).
    fn oppose(
        &self,
        (one, other): (Shown, Shown),
        (joined, targets): (&[BTreeSet<Shown>], &Targets),
        to: &mut Grouped,
    ) {
        let Some((group, by)) = targets.get(&one) else {
            return;
        };
        if joined[*group].contains(&other) {
            return;
        }
        let said = joined[*group].iter().filter_map(|one| match one {
            Shown::New(at) => Some(self.new[*at].typed().cloned()),
            Shown::Known(_) => None,
        });
        let said: Vec<Proof> = said.flatten().collect();
        if said.is_empty() {
            return;
        }
        let known = match (targets.get(&other), other) {
            (Some((_, Target::Candidate(id))), _) => {
                if let Some(candidate) = to.candidates.get_mut(id) {
                    candidate.oppose(said);
                }
                return;
            }
            (Some((_, Target::Memory(scope, id, benched))), _) => {
                (scope.clone(), id.clone(), *benched)
            }
            (None, Shown::Known(at)) => match self.known[at] {
                Known::Candidate(candidate) if candidate.state != Standing::RejectedByUser => {
                    if !to.gone.contains_key(&candidate.id) {
                        let kept = to.candidates.entry(candidate.id.clone());
                        kept.or_insert_with(|| candidate.clone()).oppose(said);
                    }
                    return;
                }
                Known::Learned(memory) => (memory.scope.clone(), memory.id.clone(), memory.benched),
                Known::Candidate(_) | Known::Rejected(_) => return,
            },
            (None, Shown::New(_)) => return,
        };
        let (scope, memory, benched) = known;
        let (Target::Candidate(candidate) | Target::Memory(_, candidate, _)) = by;
        to.conflicts.push(Conflict {
            scope,
            memory,
            project: self.project.clone(),
            candidate: candidate.clone(),
            proofs: said,
            benched,
        });
    }
}

type Targets = BTreeMap<Shown, (usize, Target)>;

const fn is_new(one: &Shown) -> bool {
    matches!(one, Shown::New(_))
}

fn joined_place(joined: &[BTreeSet<Shown>], one: Shown) -> usize {
    joined
        .iter()
        .position(|group| group.contains(&one))
        .unwrap_or_default()
}

/// Takes out of each group the new ones that contradict something in it; those that leave together stay together unless they contradict each other.
fn apart(joined: Vec<BTreeSet<Shown>>, pairs: &[[Shown; 2]]) -> Vec<BTreeSet<Shown>> {
    let is_pair = |one: &Shown, other: &Shown| {
        pairs.contains(&[*one, *other]) || pairs.contains(&[*other, *one])
    };
    let mut all = Vec::new();
    for group in joined {
        let is_against = |one: &Shown| is_new(one) && group.iter().any(|other| is_pair(one, other));
        let (against, rest): (Vec<Shown>, Vec<Shown>) = group.iter().copied().partition(is_against);
        let mut parts: Vec<BTreeSet<Shown>> = Vec::new();
        for one in against {
            let mut fitting = parts.iter_mut();
            match fitting.find(|part| !part.iter().any(|other| is_pair(&one, other))) {
                Some(part) => {
                    part.insert(one);
                }
                None => parts.push(BTreeSet::from([one])),
            }
        }
        all.push(rest.into_iter().collect());
        all.append(&mut parts);
    }
    all
}

/// Groups that share one are one group (GR7).
fn join(groups: &[Vec<Shown>]) -> Vec<BTreeSet<Shown>> {
    let mut joined: Vec<BTreeSet<Shown>> = Vec::new();
    for group in groups {
        let mut own: BTreeSet<Shown> = group.iter().copied().collect();
        let (shared, apart): (Vec<_>, Vec<_>) = joined
            .into_iter()
            .partition(|known| !known.is_disjoint(&own));
        own.extend(shared.into_iter().flatten());
        joined = apart;
        joined.push(own);
    }
    joined
}

impl Candidate {
    /// Takes over what another candidate had (GR7).
    fn take_in(&mut self, other: &Self, to: &mut Grouped) {
        if self.kind == Kind::Pointer && other.last() > self.last() {
            self.applies_when.clone_from(&other.applies_when);
        }
        self.contradicts.extend(other.contradicts.iter().cloned());
        let taken = self.take(other.proofs.iter().cloned(), &other.fresh);
        let id = self.id.clone();
        to.sources
            .extend(taken.into_iter().map(|proof| (id.clone(), proof)));
        self.oppose(other.against.iter().cloned());
        if let Some(before) = &other.rejected_before {
            self.reject_before(before.clone());
        }
        if self.item.is_none() {
            self.item.clone_from(&other.item);
        }
        let day = |one: &Self| one.debated.as_ref().map(|debated| debated.day.clone());
        if day(other) > day(self) {
            self.debated.clone_from(&other.debated);
            self.text.clone_from(&other.text);
        }
    }
}
