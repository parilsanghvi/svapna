//! What a night's results become: decisions about memory, and the lines that count whatever happens to those (V2.5 D5 BE, US4, CF2, CF3, D3 WR).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Map, Value};
use svapna_memory::{Author, CodeRef, Date, DeleteReason, NodeFile, NodeId, Scope, ScopeKind};
use svapna_store::ProjectId;

use crate::across::{Made, made_of_two};
use crate::bench::{
    Benched, Making, Saying, Stands, days_on_bench, evidence, file, is_last_week, is_over, kind_of,
};
use crate::change::{BenchState, Change, Event, Item, ItemStore, Left, Origin, Pair};
use crate::debate::{Came, Outcome, Reach, Ready};
use crate::evening::{Dropped, Evening, Found};
use crate::follow::left_by;
use crate::grouping::{Accepted, Candidate, Night, OnBench, Proof, Standing, source};
use crate::pending::off_the_list;
use crate::purge::reopened;
use crate::reading::{Kind, item_id};
use crate::scores::{FIRST_SCORE, Facts, Said};
use crate::state::Source;
use crate::writer::{
    Decision, Decisions, Keep, Op, OpKey, OpKind, Ties, approved_hash, bench_event, kept,
    probation, unread, with_evidence,
};

/// What the note can say of a memory (BE6, BE7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Noted {
    /// It goes on the bench for this many active days.
    Benched(usize),
    /// It has all it needs to go live.
    Promoted,
    /// It goes, since the user said otherwise.
    Dropped(Dropped),
    /// It waited too long.
    Expired,
    /// It is dropped within a week unless what it waits for comes.
    LastWeek,
    /// It waits for the user's yes.
    Held,
    /// It waits until everything the user said is read, in this project if one can say.
    Unheard(Option<ProjectId>),
    /// It waits for an answer about what the user said against it.
    Doubted,
    /// Its place in the code couldn't be looked up.
    NoCode,
}

/// The night, ready to be written.
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    /// What memory and dream state become.
    pub decisions: Decisions,
    /// What the note can say, by memory.
    pub noted: BTreeMap<NodeId, Noted>,
}

/// What it is worked out from.
#[derive(Clone, Copy)]
pub struct Settling<'a> {
    /// The evening's surroundings.
    pub evening: &'a Evening<'a>,
    /// What the grouping made, with what the calls after it said.
    pub night: &'a Night,
    /// What those calls found out.
    pub found: &'a Found,
    /// Who writes, and when.
    pub making: Making<'a>,
    /// Where a path stands on the default branch now; none when that can't be told.
    pub code: &'a (dyn Fn(&ProjectId, &str) -> Option<CodeRef> + Send + Sync),
    /// What the scores are worked out from; none leaves them alone (D7 I).
    pub facts: Option<&'a Facts>,
}

/// The night while it is worked out.
struct Work<'a> {
    settling: &'a Settling<'a>,
    list: Vec<Decision>,
    events: Vec<Change>,
    tied: Vec<(Change, BTreeMap<NodeId, ProjectId>)>,
    facts: Option<Facts>,
    noted: BTreeMap<NodeId, Noted>,
    /// How often the checker refused what is found again tonight.
    refusals: BTreeMap<OpKey, u8>,
}

impl Settling<'_> {
    /// The night's decisions; `first` is what reading and the labels change.
    #[must_use]
    pub fn settle(&self, first: Vec<Change>) -> Settled {
        let state = self.evening.state;
        let mut events = first;
        let mut facts = self.facts.cloned();
        let grouped = self.night.changes(state);
        if let Some(facts) = &mut facts {
            // The scores decide which marks still speak of the memory's text (D7 US3).
            for change in grouped {
                match change {
                    Change::Event { event, .. } if matches!(event, Event::NotWorking { .. }) => {
                        facts.marks.push(event);
                    }
                    change => events.push(change),
                }
            }
        } else {
            events.extend(grouped);
        }
        events.extend(self.found.events.iter().cloned());
        let mut work = Work {
            settling: self,
            list: Vec::new(),
            events,
            tied: Vec::new(),
            facts,
            noted: BTreeMap::new(),
            refusals: BTreeMap::new(),
        };
        work.free_stuck();
        work.keep_on();
        work.contradictions();
        for (id, outcome) in &self.found.debated.outcomes {
            if let Came::Ready(ready) = &outcome.came {
                work.bench(id, ready, outcome);
            }
        }
        for made in &self.found.made {
            work.bench_made(made);
        }
        work.add_evidence();
        for one in self.evening.benched(self.night) {
            work.go_on(&one);
        }
        work.demote();
        Settled {
            decisions: Decisions {
                base: self.evening.shelf.commit(),
                at: self.making.at.clone(),
                day: self.making.day.clone(),
                dream_logic: self.making.dream_logic.to_owned(),
                index_ids: BTreeMap::new(),
                events: work.events,
                tied: work.tied,
                taken: self.night.taken(state),
                list: work.list,
                facts: work.facts,
            },
            noted: work.noted,
        }
    }
}

impl<'a> Work<'a> {
    fn evening(&self) -> &'a Evening<'a> {
        self.settling.evening
    }

    fn now(&self, id: &NodeId) -> Option<Candidate> {
        self.settling.night.one(self.evening().state, id)
    }

    fn items_of(&self, id: &NodeId) -> BTreeMap<NodeId, ProjectId> {
        self.settling.night.items_of(self.evening().state, id)
    }

    /// Lets go of records that say `benched` while no file is on the bench, as after memory was started fresh; one that is nowhere becomes a claim again, and its instruction is free.
    fn free_stuck(&mut self) {
        let evening = self.evening();
        let (state, memory) = (evening.state, evening.shelf);
        let records = state.candidates.values().flatten();
        let records = records.filter_map(|(id, item)| Candidate::read(id, item));
        let mut nowhere = HashSet::new();
        for record in records.filter(|record| record.state == Standing::Benched) {
            let id = &record.id;
            let why = match (memory.find(id), memory.buried(id)) {
                (Some((_, true, _)), _) => continue,
                (Some(_), _) => Left::Promoted,
                (None, Some((_, stone))) => left_by(stone).unwrap_or(Left::NotPromoted),
                (None, None) => {
                    nowhere.insert(id.clone());
                    continue;
                }
            };
            self.events.push(removed(&record));
            self.events.extend(off(&self.items_of(id), why));
        }
        self.events.extend(reopened(state, &nowhere));
    }

    /// Takes the verdict from a claim whose text was accepted and waits in a form that can't be read, so that it is debated again (WR12).
    fn debate_again(&mut self, waiting: &[Decision]) {
        let state = self.evening().state;
        let mut again = Vec::new();
        for (scope, items) in &state.candidates {
            for id in items.keys() {
                let is_known = waiting.iter().any(|one| {
                    let keep = one.keep.as_ref();
                    keep.is_some_and(|keep| keep.id == *id) && one.op.key().0 == OpKind::Bench
                });
                if is_known || unread(state, ItemStore::Candidates, scope, id).is_empty() {
                    continue;
                }
                let claim = self.now(id).filter(|claim| {
                    let is_new = self.settling.found.debated.outcomes.contains_key(id);
                    claim.state == Standing::Open && claim.text.is_some() && !is_new
                });
                again.extend(claim.and_then(|claim| claim.without_verdict().put()));
            }
        }
        self.events.extend(again);
    }

    /// The decisions of earlier nights that waited, looked at again (WR12, N15).
    fn keep_on(&mut self) {
        let (waiting, bad) = kept(self.evening().state);
        if bad > 0 {
            tracing::warn!(bad, "some decisions of earlier nights can't be read");
            self.debate_again(&waiting);
        }
        for mut decision in waiting {
            let (kind, id, _) = decision.op.key();
            match kind {
                // The evening has looked at these again.
                OpKind::Bench if made_of_two(&decision).is_some() => {
                    self.refusals.insert(decision.op.key(), decision.refusals);
                }
                OpKind::Bench => {
                    if let Some(again) = self.bench_again(decision) {
                        self.noted_bench(&again);
                        self.list.push(again);
                    }
                }
                OpKind::Promote => {
                    self.refusals.insert(decision.op.key(), decision.refusals);
                }
                OpKind::AddEvidence
                | OpKind::Delete
                | OpKind::Demote
                | OpKind::BenchStale
                | OpKind::Unbench => {
                    let record = self.now(&id).and_then(Candidate::item_of);
                    if let (Some(keep), Some(record)) = (&mut decision.keep, record) {
                        keep.item = record;
                    }
                    self.list.push(decision);
                }
            }
        }
    }

    /// A text that was accepted and couldn't be written, as long as nothing about its candidate changed.
    fn bench_again(&self, decision: Decision) -> Option<Decision> {
        let keep = decision.keep.as_ref()?;
        let then = Candidate::read(&keep.id, &keep.item)?;
        let now = self.now(&keep.id)?;
        let is_same = now.state == Standing::Open
            && !now.unseen
            && now.debated == then.debated
            && now.text == then.text
            && now.rejected_before == then.rejected_before;
        let bench = decision.own.iter().find_map(|change| match change {
            Change::Put { id, item, .. } if *id == keep.id => Candidate::read(id, item)?.bench,
            _ => None,
        })?;
        let Op::Bench { node, .. } = decision.op else {
            return None;
        };
        let making = &self.settling.making;
        let node = NodeFile {
            created: making.at.clone(),
            updated: making.at.clone(),
            ..*node
        };
        is_same.then(|| Decision {
            matched: decision.matched,
            refusals: decision.refusals,
            ..self.on_the_bench(&now, node, bench)
        })
    }

    /// CF2: which live memories the user's typed words contradict; a line that rests only on an instruction goes with it (N14).
    fn contradictions(&mut self) {
        for (id, outcome) in &self.settling.found.debated.outcomes {
            let Some(candidate) = self.now(id) else {
                continue;
            };
            let items = self.items_of(id);
            for (node, places) in &outcome.contradicts {
                let mut lines: BTreeMap<String, bool> = BTreeMap::new();
                let proofs = candidate.proofs.iter();
                for proof in proofs.filter(|proof| places.contains(&proof.place)) {
                    *lines.entry(proof.by()).or_insert(true) &= proof.remembered;
                    if proof.origin == Origin::Typed
                        && let Some(facts) = &mut self.facts
                    {
                        facts.said.push(Said {
                            node: node.clone(),
                            by: proof.by(),
                            at: proof.sent.clone(),
                            day: proof.day.clone(),
                        });
                    }
                }
                for (by, is_remembered) in lines {
                    let node = node.clone();
                    let change = Change::of(Event::Contradicted { node, by });
                    if is_remembered && !items.is_empty() {
                        self.tied.push((change, items.clone()));
                    } else {
                        self.events.push(change);
                    }
                }
            }
        }
    }

    /// BE1 for a candidate the debate said yes to.
    fn bench(&mut self, id: &NodeId, ready: &Ready, outcome: &Outcome) {
        let Some(candidate) = self.now(id) else {
            return;
        };
        let settling = self.settling;
        let project = &candidate.project;
        let place = candidate.path.as_deref();
        let place = place.filter(|_| ready.kind == Kind::Pointer);
        let code = place.map(|path| (settling.code)(project, path));
        if code == Some(None) {
            // Without the commit it was seen at there is no file to write, so it is debated again.
            self.noted.insert(id.clone(), Noted::NoCode);
            self.events.extend(candidate.without_verdict().put());
            return;
        }
        let says = Saying {
            texts: &ready.texts,
            kind: ready.kind,
            reach: ready.reach,
            stated: ready.stated,
        };
        let code = code.flatten().map(|code| (project, code));
        let sources = [(project, &*candidate.proofs)];
        let node = file(id, &says, &sources, code, &settling.making);
        let bench = OnBench {
            reach: ready.reach,
            held: ready.held,
            waits: None,
            warned: None,
            against: Vec::new(),
            seen: candidate.against.iter().map(Proof::mark).collect(),
            unclear: None,
            conflicts: outcome
                .contradicts
                .keys()
                .map(ToString::to_string)
                .collect(),
            sides: Vec::new(),
        };
        let decision = self.on_the_bench(&candidate, node, bench);
        self.noted_bench(&decision);
        self.list.push(decision);
    }

    fn noted_bench(&mut self, decision: &Decision) {
        if let Op::Bench { node, .. } = &decision.op {
            let days = days_on_bench(kind_of(node.kind).unwrap_or(Kind::Behavior));
            self.noted.insert(node.id.clone(), Noted::Benched(days));
        }
    }

    /// The decision that puts a candidate's file on the bench.
    fn on_the_bench(&self, candidate: &Candidate, node: NodeFile, bench: OnBench) -> Decision {
        let evening = self.evening();
        let id = candidate.id.clone();
        let own_scope = Scope::Project(candidate.project.clone());
        let scope = match node.scope {
            ScopeKind::Project => own_scope.clone(),
            ScopeKind::User => Scope::User,
        };
        let against = candidate.contradicts.iter();
        let against = against.filter_map(|id| NodeId::parse(id));
        let matched = against.map(|id| {
            let hash = evening.shelf.hash(&own_scope, &id);
            (id, hash)
        });
        let matched = matched.collect();
        let mut own = went_on(&node, self.settling.making.day);
        own.extend(candidate.proofs.iter().filter_map(|one| source(&id, one)));
        let record = candidate.clone().benched(bench);
        own.extend(record.put());
        let keep = candidate.clone().item_of().map(|item| Keep {
            store: ItemStore::Candidates,
            scope: own_scope,
            id: id.clone(),
            item,
        });
        Decision {
            op: Op::Bench {
                scope,
                node: Box::new(node),
            },
            made_on: None,
            matched,
            own,
            back: candidate
                .clone()
                .without_verdict()
                .put()
                .into_iter()
                .collect(),
            keep,
            refusals: 0,
            ties: Ties {
                shown: evening
                    .library
                    .shown_for(&candidate.project, candidate.kind),
                items: self.items_of(&id),
                ..Ties::default()
            },
        }
    }

    /// BE1 for a memory that stands for two projects' own.
    fn bench_made(&mut self, made: &Made) {
        let settling = self.settling;
        let says = Saying {
            texts: &made.shared.texts,
            kind: made.kind,
            reach: Reach::User,
            stated: false,
        };
        let mut node = file(&made.id, &says, &[], None, &settling.making);
        node = with_evidence(&node, &made.evidence);
        let accepted = Accepted {
            texts: made.shared.texts.clone(),
            kind: made.kind,
            held: made.shared.held,
        };
        let bench = OnBench {
            reach: Reach::User,
            held: made.shared.held,
            waits: None,
            warned: None,
            against: Vec::new(),
            seen: BTreeSet::new(),
            unclear: None,
            conflicts: BTreeSet::new(),
            sides: made.sides.to_vec(),
        };
        let when = (settling.making.at.as_str(), settling.making.day);
        let record = Candidate::of_two(made.id.clone(), (made.kind, accepted), bench, when);
        let mut own = went_on(&node, settling.making.day);
        let mut items = BTreeMap::new();
        for side in &made.sides {
            own.extend(self.sources_of(&side.id, &made.id));
            if !made.matched.contains(&side.id) {
                items.extend(self.items_of(&side.id));
            }
        }
        own.extend(record.and_then(Candidate::put));
        let [one, other] = made.sides.each_ref().map(|side| side.id.clone());
        own.push(Change::of(Event::Paired {
            one,
            other,
            texts: made.texts.clone(),
            came: Pair::Made(made.id.clone()),
        }));
        let memory = self.evening().shelf;
        let matched = made.matched.iter();
        let matched = matched.map(|id| (id.clone(), memory.hash(&Scope::User, id)));
        let chats: BTreeSet<String> = own.iter().filter_map(chat_of).collect();
        let op = Op::Bench {
            scope: Scope::User,
            node: Box::new(node),
        };
        let decision = Decision {
            made_on: None,
            matched: matched.collect(),
            own,
            back: Vec::new(),
            keep: Some(Keep {
                store: ItemStore::Candidates,
                scope: Scope::Project(made.sides[0].project.clone()),
                id: made.id.clone(),
                item: only_chats(&made.id, chats),
            }),
            refusals: self.refusals.get(&op.key()).copied().unwrap_or_default(),
            op,
            ties: Ties {
                items,
                ..Ties::default()
            },
        };
        self.noted_bench(&decision);
        self.list.push(decision);
    }

    /// The typed sources of one side, as those of the memory that stands for it.
    fn sources_of(&self, side: &NodeId, id: &NodeId) -> Vec<Change> {
        let known = self.evening().state.ledger.nodes.get(side);
        let known = known.into_iter().flat_map(|node| &node.sources);
        let known = known.filter(|one| one.origin == Origin::Typed);
        let mut all: Vec<Change> = known.map(|one| copied(id, one)).collect();
        if let Some(candidate) = self.now(side) {
            let typed = candidate.proofs.iter();
            let typed = typed.filter(|one| one.origin == Origin::Typed);
            all.extend(typed.filter_map(|one| source(id, one)));
        }
        all
    }

    /// Puts what tonight's instructions of a project say of a memory behind the claim that takes its place.
    fn behind(
        &self,
        claim: &Change,
        (id, project): (&NodeId, &ProjectId),
        proofs: &[Proof],
    ) -> Vec<Change> {
        let Change::Put { id: claim, .. } = claim else {
            return Vec::new();
        };
        let night = self.settling.night;
        let state = self.evening().state;
        let items = night.said_tonight(state, (id, project), proofs);
        items
            .iter()
            .filter_map(|item| night.put_behind(state, (project, item), claim))
            .collect()
    }

    /// The instructions behind a memory but for tonight's, whose words become a claim again when it is dropped.
    fn older_items(&self, id: &NodeId) -> BTreeMap<NodeId, ProjectId> {
        let again = self.list.iter().filter(|one| one.op.key().1 == *id);
        let again = again.filter_map(|one| one.ties.again.as_ref()).flatten();
        let again: BTreeSet<&NodeId> = again.filter_map(item_in).collect();
        let mut items = self.items_of(id);
        items.retain(|item, _| !again.contains(item));
        items
    }

    /// What was said again of memories that are there (BE5, D3 OPS2).
    fn add_evidence(&mut self) {
        let settling = self.settling;
        let evening = self.evening();
        for ((scope, id, project), proofs) in &settling.night.grouped.evidence {
            let live = evening.shelf.live(scope, id);
            let there = live.or_else(|| evening.shelf.benched_in(scope, id));
            let Some((node, kind)) = there.and_then(|node| Some((node, kind_of(node.kind)?)))
            else {
                continue;
            };
            let lines = proofs.iter().filter_map(|proof| source(id, proof));
            let items = evidence(project, proofs, kind, settling.making.values);
            if items.is_empty() {
                self.events.extend(lines);
                continue;
            }
            let claim = format!("{}: {}", node.title, node.summary);
            let seed = format!("e:{id}:{}", items[0].hash);
            let when = (settling.making.at.as_str(), settling.making.day);
            let nodes = &evening.state.ledger.nodes;
            let is_in_use = |id: &NodeId| {
                self.now(id).is_some() || evening.shelf.has(id) || nodes.contains_key(id)
            };
            let again = item_id(&seed, is_in_use);
            let again = again.and_then(|id| {
                let place = (id, project.clone());
                Candidate::again(place, (kind, claim), proofs.clone(), when).put()
            });
            let ties = Ties {
                again: again
                    .as_ref()
                    .map(|claim| self.behind(claim, (id, project), proofs)),
                ..Ties::default()
            };
            let decision = Decision {
                op: Op::AddEvidence {
                    scope: scope.clone(),
                    id: id.clone(),
                    items,
                },
                made_on: evening.shelf.seen(scope, id),
                matched: BTreeMap::new(),
                own: lines.collect(),
                back: again.into_iter().collect(),
                keep: Some(self.keep_for(scope, id, proofs)),
                refusals: 0,
                ties,
            };
            self.list.push(decision);
        }
    }

    /// Where a decision about a memory waits: its record on the bench, or else an item of its own.
    fn keep_for(&self, scope: &Scope, id: &NodeId, proofs: &[Proof]) -> Keep {
        let record = self.now(id).filter(|record| record.bench.is_some());
        let of = record
            .as_ref()
            .map(|one| Scope::Project(one.project.clone()));
        let item = record.and_then(Candidate::item_of).unwrap_or_else(|| {
            let chats = proofs.iter().filter_map(Proof::chat);
            only_chats(id, chats.map(ToString::to_string).collect())
        });
        Keep {
            store: ItemStore::Candidates,
            scope: of.unwrap_or_else(|| scope.clone()),
            id: id.clone(),
            item,
        }
    }

    /// What happens tonight to a memory on the bench (BE3, BE4, BE7).
    fn go_on(&mut self, one: &Benched<'_>) {
        let id = &one.node.id;
        let day = self.settling.making.day;
        let is_going = |decision: &Decision| {
            let (kind, of, _) = decision.op.key();
            let is_drop = kind == OpKind::Delete && of == *id;
            is_drop && !decision.is_stopped_by_yes(&self.evening().state.ledger)
        };
        if let Some(at) = self.list.iter().position(is_going) {
            // Whose words stand behind it may have changed since the night that decided this.
            let items = self.older_items(id);
            let own = &mut self.list[at].own;
            let why = own.iter().find_map(|change| match change {
                Change::Event {
                    event: Event::PendingLeft { why, .. },
                    ..
                } => Some(*why),
                _ => None,
            });
            own.retain(|change| item_in(change).is_none());
            own.extend(off(&items, why.unwrap_or(Left::NotPromoted)));
            return;
        }
        if let Some(why) = self.settling.found.dropped.get(id) {
            self.noted.insert(id.clone(), Noted::Dropped(*why));
            self.drop(one, Left::NotPromoted, false);
            return;
        }
        let stands = self.evening().stands(self.settling.night, one);
        let bench = one.record.as_ref().and_then(|record| record.bench.as_ref());
        let waits = if stands == Stands::Held {
            Some(&one.since)
        } else {
            bench.and_then(|bench| bench.waits.as_ref())
        };
        // A warning from before it began to wait for this speaks of another wait.
        let warned = bench.and_then(|bench| bench.warned.as_ref());
        let warned = waits.and_then(|from| warned.filter(|warned| *warned > from));
        // One without a record can't keep the day of its warning.
        let told = warned.or_else(|| waits.filter(|_| bench.is_none()));
        if waits.is_some_and(|from| is_over(from, told, day)) {
            self.noted.insert(id.clone(), Noted::Expired);
            self.drop(one, Left::Expired, stands == Stands::Held);
            return;
        }
        let is_last = waits.is_some_and(|from| is_last_week(from, day));
        let mut record = one.record.clone();
        let own = record.as_mut().and_then(|record| record.bench.as_mut());
        if is_last
            && warned.is_none()
            && let Some(bench) = own
        {
            // The night whose note names it so.
            bench.warned = Some(day.clone());
            self.events.extend(record.clone().and_then(Candidate::put));
        }
        let noted = match stands {
            Stands::Early => None,
            Stands::Held => Some(Noted::Held),
            Stands::Unheard(project) => Some(Noted::Unheard(project)),
            Stands::Doubted => Some(Noted::Doubted),
            Stands::Ready => {
                self.promote(one, record);
                Some(Noted::Promoted)
            }
        };
        let noted = noted.map(|noted| if is_last { Noted::LastWeek } else { noted });
        self.noted.extend(noted.map(|noted| (id.clone(), noted)));
    }

    /// Its days are over and nothing speaks against it, so it goes live (BE3, CF3).
    fn promote(&mut self, one: &Benched<'_>, record: Option<Candidate>) {
        let evening = self.evening();
        let Some(record) = record else {
            return;
        };
        let Some(bench) = &record.bench else {
            return;
        };
        let (scope, id) = (one.scope.clone(), one.node.id.clone());
        let day = self.settling.making.day;
        let conflicts = bench.conflicts.iter().filter_map(|id| NodeId::parse(id));
        let op = Op::Promote {
            scope: scope.clone(),
            id: id.clone(),
            conflicts: conflicts.collect(),
        };
        let mut own = vec![
            Change::Event {
                key: format!("scoreSet:{id}:first"),
                event: Event::ScoreSet {
                    node: id.clone(),
                    value: FIRST_SCORE,
                    day: day.clone(),
                },
            },
            bench_event(&id, BenchState::None, day.clone()),
            removed(&record),
        ];
        // What was looked at while it waited isn't asked about again now that it is live.
        let seen = bench.against.iter().map(|one| &one.proof);
        let seen: BTreeSet<String> = seen.chain(&record.against).map(Proof::by).collect();
        own.extend(seen.into_iter().map(|by| {
            let node = id.clone();
            Change::of(Event::Checked { node, by })
        }));
        let items = self.items_of(&id);
        own.extend(off(&items, Left::Promoted));
        let mut waiting = record.clone();
        if let Some(bench) = &mut waiting.bench {
            bench.waits.get_or_insert_with(|| day.clone());
        }
        let decision = Decision {
            made_on: evening.shelf.seen(&scope, &id),
            matched: BTreeMap::new(),
            own,
            back: off(&items, Left::NotPromoted),
            keep: Some(Self::keep_record(waiting)),
            refusals: self.refusals.get(&op.key()).copied().unwrap_or_default(),
            ties: Ties {
                under_index: self.has_users_own(&id),
                ..Ties::default()
            },
            op,
        };
        self.list.push(decision);
    }

    fn keep_record(record: Candidate) -> Keep {
        Keep {
            store: ItemStore::Candidates,
            scope: Scope::Project(record.project.clone()),
            id: record.id.clone(),
            item: record.item_of().unwrap_or_default(),
        }
    }

    /// Takes a memory off the bench that never was live; that isn't a rejection (BE4, BE7).
    fn drop(&mut self, one: &Benched<'_>, why: Left, for_want_of_yes: bool) {
        let id = &one.node.id;
        let day = self.settling.making.day.clone();
        let mut own = vec![bench_event(id, BenchState::None, day)];
        own.extend(one.record.as_ref().map(removed));
        own.extend(off(&self.older_items(id), why));
        let decision = Decision {
            op: Op::Delete {
                scope: one.scope.clone(),
                id: id.clone(),
                reason: DeleteReason::Dropped,
            },
            made_on: self.evening().shelf.seen(one.scope, id),
            matched: BTreeMap::new(),
            own,
            back: Vec::new(),
            keep: one.record.clone().map(Self::keep_record),
            refusals: 0,
            ties: Ties {
                for_want_of_yes,
                ..Ties::default()
            },
        };
        self.list.push(decision);
    }

    /// The pairs that a memory of the user's stands for.
    fn made(&self) -> impl Iterator<Item = (&'a NodeId, [&'a NodeId; 2])> {
        let pairs = self.evening().state.ledger.pairs.values();
        pairs.filter_map(|pair| match &pair.came {
            Pair::Made(made) => Some((made, [&pair.one, &pair.other])),
            Pair::Waits | Pair::No => None,
        })
    }

    /// Whether a live memory of the user's says the same in every project (US4).
    fn has_users_own(&self, id: &NodeId) -> bool {
        let memory = self.evening().shelf;
        let mut made = self.made();
        made.any(|(made, sides)| sides.contains(&id) && memory.live(&Scope::User, made).is_some())
    }

    /// US4: a project's own copy leaves the root once the user's memory is live; without that it stays.
    fn demote(&mut self) {
        let evening = self.evening();
        let nodes = &evening.state.ledger.nodes;
        let mut found = Vec::new();
        for (made, sides) in self.made() {
            let key = (OpKind::Promote, made.clone(), Scope::User);
            let after = if evening.shelf.live(&Scope::User, made).is_some() {
                None
            } else if self.list.iter().any(|decision| decision.op.key() == key) {
                Some(key)
            } else {
                continue;
            };
            for (scope, node) in evening.shelf.all_live() {
                let is_users = node.pinned
                    || node.protected
                    || node.author == Author::User
                    || nodes
                        .get(&node.id)
                        .is_some_and(|known| known.placed.is_some());
                let is_copy = sides.contains(&&node.id) && matches!(scope, Scope::Project(_));
                if !is_copy || is_users || !evening.shelf.is_in_root(scope, &node.id) {
                    continue;
                }
                found.push(Decision {
                    op: Op::Demote {
                        scope: scope.clone(),
                        id: node.id.clone(),
                    },
                    made_on: evening.shelf.seen(scope, &node.id),
                    matched: BTreeMap::new(),
                    own: Vec::new(),
                    back: Vec::new(),
                    keep: None,
                    refusals: 0,
                    ties: Ties {
                        after: after.clone(),
                        ..Ties::default()
                    },
                });
            }
        }
        let is_known = |key: &OpKey| self.list.iter().any(|one| one.op.key() == *key);
        found.retain(|one| !is_known(&one.op.key()));
        self.list.append(&mut found);
    }
}

/// An item for nothing but a decision that waits.
fn only_chats(id: &NodeId, chats: BTreeSet<String>) -> Item {
    let chats = chats.into_iter().map(Value::String).collect();
    Map::from_iter([
        ("id".to_owned(), Value::String(id.to_string())),
        ("chats".to_owned(), Value::Array(chats)),
    ])
}

/// The item of the waiting list that a change is about.
fn item_in(change: &Change) -> Option<&NodeId> {
    match change {
        Change::Put {
            store: ItemStore::Pending,
            id,
            ..
        }
        | Change::Remove {
            store: ItemStore::Pending,
            id,
            ..
        } => Some(id),
        Change::Event {
            event: Event::PendingLeft { item, .. },
            ..
        } => Some(item),
        _ => None,
    }
}

fn chat_of(change: &Change) -> Option<String> {
    match change {
        Change::Event {
            event: Event::Source { chat, .. },
            ..
        } => Some(chat.to_string()),
        _ => None,
    }
}

/// The lines of a memory that goes on the bench.
fn went_on(node: &NodeFile, day: &Date) -> Vec<Change> {
    let approved = Event::Approved {
        node: node.id.clone(),
        hash: approved_hash(node),
    };
    vec![Change::of(approved), probation(&node.id, day.clone())]
}

fn copied(id: &NodeId, one: &Source) -> Change {
    Change::Event {
        key: format!("source:{id}:{}:{}", one.chat, one.message),
        event: Event::Source {
            node: id.clone(),
            chat: one.chat.clone(),
            task: one.task.clone(),
            message: one.message,
            day: one.day.clone(),
            origin: one.origin,
        },
    }
}

fn removed(record: &Candidate) -> Change {
    Change::Remove {
        store: ItemStore::Candidates,
        scope: Scope::Project(record.project.clone()),
        id: record.id.clone(),
    }
}

fn off(items: &BTreeMap<NodeId, ProjectId>, why: Left) -> Vec<Change> {
    let items = items.iter();
    items
        .flat_map(|(item, project)| off_the_list(item, project, why))
        .collect()
}
