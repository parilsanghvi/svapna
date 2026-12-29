//! Which memories on the bench are due tonight, and what the user said against them and against live ones (V2.5 D5 BE3, BE4, CF5).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Date, Evidence, Kind as FileKind, NodeFile, NodeId, Scope};
use svapna_store::ProjectId;

use super::check::{Answer, Checked, Doubt};
use super::due::{due_on, is_asked_again};
use crate::DreamError;
use crate::caller::{Caller, Stop};
use crate::change::{BenchState, Change, Event};
use crate::evening::{Dropped, Evening, Found};
use crate::grouping::{Against, Candidate, Night, Proof, Standing, Texts, digest, is_debatable};
use crate::numbers::NIGHTS;
use crate::reading::Kind;
use crate::state::Days;

/// A memory that waits on the bench for its first days to pass.
#[derive(Debug, Clone)]
pub struct Benched<'a> {
    /// Its scope.
    pub scope: &'a Scope,
    /// Its file.
    pub node: &'a NodeFile,
    /// What is kept of it; none when that is lost, and then it never goes live.
    pub record: Option<Candidate>,
    /// The night it went on.
    pub since: Date,
}

/// What it still needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    /// More days.
    Early,
    /// The user's yes (AF7).
    Held,
    /// Words of the user that weren't read or grouped yet, in this project if one can say (BE3).
    Unheard(Option<ProjectId>),
    /// An answer about what the user said against it (BE4).
    Doubted,
    /// Nothing.
    Ready,
}

impl Evening<'_> {
    /// What waits on the bench to go live, with what the night made of it so far.
    pub(crate) fn benched(&self, night: &Night) -> Vec<Benched<'_>> {
        let nodes = &self.state.ledger.nodes;
        let all = self.shelf.benched().filter_map(|(scope, node)| {
            let bench = nodes.get(&node.id)?.bench.as_ref()?;
            let is_new = bench.state == BenchState::Probation;
            is_new.then(|| Benched {
                scope,
                node,
                record: night
                    .one(self.state, &node.id)
                    .filter(|record| record.bench.is_some()),
                since: bench.since.clone(),
            })
        });
        all.collect()
    }

    /// Where one stands tonight (BE2 to BE4).
    pub(crate) fn stands(&self, night: &Night, one: &Benched<'_>) -> Stands {
        let bench = one.record.as_ref().and_then(|record| record.bench.as_ref());
        let known = self.state.ledger.nodes.get(&one.node.id);
        let is_accepted = known.is_some_and(|known| known.accepted);
        let Some(bench) = bench.filter(|bench| !bench.held || is_accepted) else {
            return Stands::Held;
        };
        let project = match one.scope {
            Scope::User => None,
            Scope::Project(project) => Some(project),
        };
        let days = self.ended_in(one.scope);
        let kind = kind_of(one.node.kind).unwrap_or(Kind::Behavior);
        let Some(due) = due_on(&one.since, kind, &days.0) else {
            return Stands::Early;
        };
        let is_near = |of: &Option<ProjectId>| {
            of.is_none() || project.is_none_or(|project| of.as_ref() == Some(project))
        };
        let mut unheard = self.unheard.iter();
        let is_before = |day: &Option<Date>| day.as_ref().is_none_or(|day| *day <= due);
        if let Some((of, _)) = unheard.find(|(of, day)| is_near(of) && is_before(day)) {
            return Stands::Unheard(of.clone());
        }
        if night.waits_for(self.state, project, &due) {
            return Stands::Unheard(project.cloned());
        }
        if bench.unseen().next().is_some() {
            Stands::Doubted
        } else {
            Stands::Ready
        }
    }

    /// Notes what the night's grouping put against benched memories and live ones (BE4, CF).
    pub(crate) fn oppose(&self, night: &mut Night, found: &mut Found) {
        for (_, id) in night.grouped.rejected.keys() {
            found.dropped.insert(id.clone(), Dropped::Rejected);
        }
        for conflict in night.grouped.conflicts.clone() {
            if !conflict.benched {
                if let Some(mut by) = night.one(self.state, &conflict.candidate)
                    && by.state != Standing::Benched
                    && by.contradicts.insert(conflict.memory.to_string())
                {
                    night.grouped.candidates.insert(by.id.clone(), by);
                }
                continue;
            }
            let Some(mut record) = night.one(self.state, &conflict.memory) else {
                continue;
            };
            if let Some(bench) = &mut record.bench {
                bench.oppose(&conflict.project, &conflict.proofs);
                night.grouped.candidates.insert(record.id.clone(), record);
            }
        }
    }

    /// BE4's questions, then CF5's.
    pub(crate) async fn check(
        &self,
        caller: &mut Caller<'_>,
        night: &mut Night,
        paired: &BTreeSet<NodeId>,
        found: &mut Found,
    ) -> Result<Option<Stop>, DreamError> {
        for one in self.benched(night) {
            let is_over = found.dropped.contains_key(&one.node.id);
            if is_over || self.stands(night, &one) != Stands::Doubted {
                continue;
            }
            let Some(record) = one.record.clone() else {
                continue;
            };
            match self
                .check_benched(caller, (one.scope, one.node, record), night, found)
                .await?
            {
                Went::On => {}
                Went::NoRoom => return Ok(None),
                Went::Stop(stop) => return Ok(Some(stop)),
            }
        }
        self.check_live(caller, night, paired, found).await
    }

    /// One call for each project the words are from; any `drop` drops it, and any `unclear` makes it wait (N18).
    async fn check_benched(
        &self,
        caller: &mut Caller<'_>,
        (scope, node, mut record): (&Scope, &NodeFile, Candidate),
        night: &mut Night,
        found: &mut Found,
    ) -> Result<Went, DreamError> {
        let Some(bench) = &mut record.bench else {
            return Ok(Went::On);
        };
        let first = bench.unclear.as_ref();
        if first.is_some_and(|first| !is_asked_again(first, &self.ended_in(scope).0)) {
            return Ok(Went::On);
        }
        let mut projects: BTreeMap<&ProjectId, Vec<&Proof>> = BTreeMap::new();
        for Against { project, proof } in &bench.against {
            projects.entry(project).or_default().push(proof);
        }
        let is_new = |proof: &&Proof| !bench.seen.contains(&proof.mark());
        projects.retain(|_, against| against.iter().any(is_new));
        let marks = bench.against.iter().map(|one| one.proof.mark());
        let marks: Vec<String> = marks.collect();
        let round = if bench.unclear.is_some() { "2" } else { "1" };
        let texts = Texts::of(node);
        let what = ["k", node.id.as_str(), round].into_iter();
        let what = what.chain(texts.each());
        let what = digest(what.chain(marks.iter().map(String::as_str)));
        let mut said = Some(Answer::Keep);
        let mut went = Went::On;
        let mut judged = Vec::new();
        for (project, against) in projects {
            let evidence = evidence_of(node, project);
            let doubt = Doubt {
                memory: &node.id,
                texts: &texts,
                evidence: &evidence,
                against: &against,
            };
            match doubt.ask(caller, self.values).await? {
                Checked::Said(Answer::Drop) => {
                    said = Some(Answer::Drop);
                    break;
                }
                Checked::Said(Answer::Unclear) => said = Some(Answer::Unclear),
                Checked::Said(Answer::Keep) => {
                    judged.extend(against.iter().map(|proof| proof.mark()));
                }
                Checked::Failed | Checked::Secret => {
                    found.note_asked(&what, self.day);
                    let is_last = self.nights(&what) + 1 >= NIGHTS;
                    said = is_last.then_some(Answer::Unclear);
                    break;
                }
                Checked::NoRoom => {
                    (said, went) = (None, Went::NoRoom);
                    break;
                }
                Checked::Stop(stop) => {
                    (said, went) = (None, Went::Stop(stop));
                    break;
                }
            }
        }
        // A project whose words don't contradict it isn't asked again with another's.
        bench.seen.extend(judged);
        match said {
            None => {}
            Some(Answer::Keep) => bench.unclear = None,
            Some(Answer::Unclear) if bench.unclear.is_none() => {
                bench.unclear = Some(self.day.clone());
            }
            Some(Answer::Drop | Answer::Unclear) => {
                found.dropped.insert(node.id.clone(), Dropped::Contradicted);
            }
        }
        night.grouped.candidates.insert(record.id.clone(), record);
        Ok(went)
    }

    /// The days that count for a memory of this scope.
    fn ended_in(&self, scope: &Scope) -> Days {
        match scope {
            Scope::User => {
                let all = self.ended.values().flat_map(|days| &days.0);
                Days(all.cloned().collect())
            }
            Scope::Project(project) => self.ended.get(project).cloned().unwrap_or_default(),
        }
    }

    /// CF5: what the user typed against a live memory and no debate will look at, one source at a time (N7).
    async fn check_live(
        &self,
        caller: &mut Caller<'_>,
        night: &Night,
        paired: &BTreeSet<NodeId>,
        found: &mut Found,
    ) -> Result<Option<Stop>, DreamError> {
        for ((scope, id, by), (project, proof)) in self.doubts(night, paired, found) {
            let Some(node) = self.shelf.live(&scope, &id) else {
                continue;
            };
            let texts = Texts::of(node);
            let what = digest(["l", id.as_str(), &*by].into_iter().chain(texts.each()));
            if self.is_given_up(&what) {
                continue;
            }
            let doubt = Doubt {
                memory: &id,
                texts: &texts,
                evidence: &evidence_of(node, &project),
                against: &[&proof],
            };
            let answer = match doubt.ask(caller, self.values).await? {
                Checked::Said(answer) => answer,
                Checked::Failed | Checked::Secret => {
                    found.note_asked(&what, self.day);
                    continue;
                }
                Checked::NoRoom => return Ok(None),
                Checked::Stop(stop) => return Ok(Some(stop)),
            };
            let (node, by) = (id, by);
            if answer == Answer::Drop {
                let (node, by) = (node.clone(), by.clone());
                let event = Event::Contradicted { node, by };
                found.events.push(Change::of(event));
            }
            found.events.push(Change::of(Event::Checked { node, by }));
        }
        Ok(None)
    }

    /// The typed sources against live memories that nobody has looked at, by memory and source.
    fn doubts(&self, night: &Night, paired: &BTreeSet<NodeId>, found: &Found) -> Doubts {
        let none = Days::default();
        let is_debated = |one: &Candidate| {
            let days = self.days.get(&one.project).unwrap_or(&none);
            found.debated.outcomes.contains_key(&one.id)
                || is_debatable(one, &days.0, paired.contains(&one.id))
        };
        let nodes = &self.state.ledger.nodes;
        let mut all = Doubts::new();
        let mut add = |scope: &Scope, id: &NodeId, project: &ProjectId, proof: &Proof| {
            let by = proof.by();
            let is_known = nodes.get(id).is_some_and(|node| node.checked.contains(&by));
            if !is_known && proof.is_typed_word() {
                let key = (scope.clone(), id.clone(), by);
                all.entry(key)
                    .or_insert_with(|| (project.clone(), proof.clone()));
            }
        };
        for one in night.every(self.state) {
            let is_out = matches!(one.state, Standing::Benched | Standing::RejectedByUser);
            if is_out || is_debated(&one) {
                continue;
            }
            for (scope, id) in self.faced(&one) {
                for proof in &one.proofs {
                    add(&scope, &id, &one.project, proof);
                }
            }
        }
        // The words that went to another memory stand in no candidate (N20).
        for conflict in night.grouped.conflicts.iter().filter(|one| !one.benched) {
            let by = night.one(self.state, &conflict.candidate);
            if by.is_none_or(|by| by.state == Standing::Benched) {
                for proof in &conflict.proofs {
                    add(&conflict.scope, &conflict.memory, &conflict.project, proof);
                }
            }
        }
        all
    }
}

type Doubts = BTreeMap<(Scope, NodeId, String), (ProjectId, Proof)>;

/// How a question about the bench went.
enum Went {
    On,
    NoRoom,
    Stop(Stop),
}

/// A memory's evidence from one project; nothing of two projects goes into one call (T6).
fn evidence_of<'n>(node: &'n NodeFile, project: &ProjectId) -> Vec<&'n Evidence> {
    let evidence = node.evidence.iter();
    evidence.filter(|item| item.project == *project).collect()
}

/// What a memory of this kind is about; an index is about nothing.
pub(crate) const fn kind_of(kind: FileKind) -> Option<Kind> {
    Some(match kind {
        FileKind::UserPreference => Kind::Preference,
        FileKind::Behavior => Kind::Behavior,
        FileKind::ProjectConvention => Kind::Convention,
        FileKind::ProjectPointer => Kind::Pointer,
        FileKind::AiFailure => Kind::AiFailure,
        FileKind::Index => return None,
    })
}
