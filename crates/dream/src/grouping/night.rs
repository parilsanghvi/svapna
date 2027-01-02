//! One night's grouping, bucket by bucket (V2.5 D5 GR, SO7).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::iter;
use std::time::Duration;

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use svapna_memory::{Date, NodeId, Scope};
use svapna_provider::{Message, Part, Role as Speaker};
use svapna_store::{ChatId, Clock, ProjectId, parse_rfc3339, rfc3339_utc};

use super::answer::{self, Groups, Shown};
use super::apply::{Asks, Bucketed, From, Gone, Grouped, Moved, New};
use super::candidate::{Candidate, Place, Proof, Quoted, Rejected, Standing, Ungrouped, add};
use super::count::is_expired;
use super::known::{Known, Library, known};
use super::lines::{Bucket, Call, Line, calls};
use crate::DreamError;
use crate::budget::Phase;
use crate::caller::{Ask, Asked, Caller, Reply, Role, Stop};
use crate::change::{Change, Event, ItemStore, Left, Origin};
use crate::labels::{day_of, end_of};
use crate::numbers::{ANSWER_TOKENS, BATCH, BYTES_A_TOKEN, NIGHTS};
use crate::pending::{Waiting, off_the_list, to_candidate, waiting};
use crate::reading::{Citation, Excerpt, Hide, Kind, Observation, Read, item_id, redacted};
use crate::run::Trace;
use crate::state::{Days, State};
use crate::writer::{Taken, WAITING};

/// The version of the text, the lines and the rules here.
pub const LOGIC: &str = "2";

/// The instructions (D5 "The prompts").
pub const GROUPING: &str = include_str!("../../prompts/group.md");

/// The form of an answer.
pub const GROUPING_SCHEMA: &str = include_str!("../../prompts/group-schema.json");

/// How long the model thinks (DB4).
const THINKING: &str = "low";

/// When a `/remember` was sent, and its task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaidAt {
    /// The chat's latest task then.
    pub task: Option<String>,
    /// When, RFC 3339 in UTC.
    pub at: Option<String>,
}

/// What the grouping works with.
#[derive(Clone, Copy)]
pub struct Grouping<'a> {
    /// The calendar.
    pub clock: &'a (dyn Clock + 'a),
    /// When the run began, RFC 3339 in UTC.
    pub began: &'a str,
    /// The day on which the run's night began.
    pub day: &'a Date,
    /// What dreams remember.
    pub state: &'a State,
    /// The days each project was worked on, tonight's included.
    pub days: &'a BTreeMap<ProjectId, Days>,
    /// What the night read.
    pub read: &'a Read,
    /// Memory as it is now.
    pub library: &'a Library,
    /// What hides the values svapna knows before a line is sent (D4 IN8).
    pub redact: &'a Hide<'a>,
    /// The messages that tonight's labels take as corrections (SO8).
    pub corrections: &'a BTreeSet<(ChatId, u64)>,
    /// Whether a correction is recorded for a task by tonight (GR9).
    pub is_corrected: &'a (dyn Fn(&str) -> bool + Send + Sync),
    /// Whether a memory was in front of a task (GR9).
    pub had: &'a (dyn Fn(&ChatId, &str, &NodeId) -> bool + Send + Sync),
    /// Where and when a `/remember` was sent; none when its chat can't be read.
    pub said_at: &'a (dyn Fn(&ChatId, u64) -> Option<SaidAt> + Send + Sync),
}

/// What came of a night's grouping.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Night {
    /// What the groups lead to.
    pub grouped: Grouped,
    /// The items that wait for another night, as they are stored.
    waiting: Vec<Change>,
    /// The items that are no longer `ungrouped`.
    settled: Vec<(ProjectId, NodeId)>,
    /// The instructions that the agent may no longer see (D9 SL8).
    hidden: BTreeSet<NodeId>,
    /// The projects in which something still waits to be grouped (BE3).
    pub unfinished: BTreeSet<ProjectId>,
    /// From which days on.
    waits_since: BTreeMap<ProjectId, Days>,
}

/// One project's things to group.
struct Project {
    id: ProjectId,
    candidates: Vec<Candidate>,
    new: Vec<Fresh>,
}

/// A new one, with how it is stored should it have to wait.
struct Fresh {
    new: New,
    stored: Option<Ungrouped>,
    /// Whether an earlier night left it.
    is_kept: bool,
}

impl Grouping<'_> {
    /// Groups what is new; with why it ended early, if it did.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn group(
        &self,
        caller: &mut Caller<'_>,
    ) -> Result<(Night, Option<Stop>), DreamError> {
        let mut night = Night::default();
        let mut stop = None;
        for project in self.projects(&mut night) {
            for bucket in [None].into_iter().chain(Bucket::ALL.map(Some)) {
                self.bucket(caller, (&project, bucket), &mut night, &mut stop)
                    .await?;
            }
        }
        self.expire(&mut night);
        for (id, (_, why)) in &night.grouped.gone {
            let (word, into) = match why {
                Gone::Merged(into) => ("merged", Some(into.to_string())),
                Gone::Expired => ("expired", None),
                Gone::Dropped => ("dropped", None),
            };
            let Value::Object(fields) = json!({ "reason": word, "into": into }) else {
                continue;
            };
            let key = format!("e:{id}");
            if caller.run().stored(Trace::Debates, &key)?.is_none() {
                caller.run().append(Trace::Debates, &key, &[], fields)?;
            }
        }
        Ok((night, stop))
    }

    /// The last second of its day, so that what was said on the day itself is no news after it (D10a RJ4).
    fn rejected_at(&self, rejected: &Rejected) -> String {
        let end = end_of(self.clock, &rejected.day);
        let last = end.and_then(|end| end.checked_sub(Duration::from_secs(1)));
        last.map_or_else(|| rejected.day.as_str().to_owned(), rfc3339_utc)
    }

    /// Everything to group, by project; those that waited for an earlier night first (D4 R2).
    fn projects(&self, night: &mut Night) -> Vec<Project> {
        // An id the ledger knows brings its old lines with it, such as a yes for another text.
        let known = self.state.ledger.nodes.keys();
        let mut taken: BTreeSet<NodeId> = known.cloned().collect();
        let mut all: BTreeMap<ProjectId, Project> = BTreeMap::new();
        for (scope, items) in &self.state.candidates {
            let Scope::Project(project) = scope else {
                continue;
            };
            let project = entry(&mut all, project);
            for (id, item) in items {
                taken.insert(id.clone());
                if let Some(candidate) = Candidate::read(id, item) {
                    project.candidates.push(candidate);
                } else if let Some(rejected) = Rejected::read(id, item) {
                    let candidate = rejected.as_candidate(&project.id, self.rejected_at(&rejected));
                    project.candidates.push(candidate);
                } else if let Some(kept) = Ungrouped::read(id, item) {
                    let Some(observation) = kept.observation.clone() else {
                        // Its words are on the waiting list, unless the user dropped them.
                        let mut own = waiting(self.state, &project.id).into_iter();
                        if !own.any(|item| item.candidate.as_ref() == Some(id)) {
                            night.settled.push((project.id.clone(), id.clone()));
                        }
                        continue;
                    };
                    project.new.push(Fresh {
                        new: self.observed(id.clone(), &observation, &kept.corrections),
                        stored: Some(kept),
                        is_kept: true,
                    });
                } else if !item.contains_key(WAITING) {
                    tracing::warn!(%id, "a candidate can't be read, so it is left as it is");
                }
            }
        }
        for known in &self.library.learned {
            taken.insert(known.id.clone());
        }
        for observation in &self.read.observations {
            let Some(id) = item_id(&observation.id, |id| taken.contains(id)) else {
                continue;
            };
            taken.insert(id.clone());
            let cited = observation.citations.iter();
            let corrections = cited
                .filter(|cited| {
                    let message = (cited.chat.clone(), cited.message);
                    self.corrections.contains(&message)
                })
                .map(|cited| cited.message)
                .collect();
            entry(&mut all, &observation.project).new.push(Fresh {
                new: self.observed(id.clone(), observation, &corrections),
                stored: Some(Ungrouped::of(id, observation.clone(), corrections)),
                is_kept: false,
            });
        }
        for scope in self.state.pending.keys() {
            let Scope::Project(project) = scope else {
                continue;
            };
            for item in waiting(self.state, project) {
                self.item(entry(&mut all, project), item, &mut taken, night);
            }
        }
        let mut all: Vec<Project> = all.into_values().collect();
        for project in &mut all {
            self.look_again(project, night);
            let unseen = project.candidates.iter().filter(|one| one.unseen);
            project.new.extend(unseen.map(as_new));
        }
        all.sort_by_key(|project| !project.new.iter().any(|new| new.is_kept));
        all
    }

    /// What changed for the project's candidates since they were stored: instructions the user took off the list, and rejections they weren't compared with.
    fn look_again(&self, project: &mut Project, night: &mut Night) {
        let mut said: BTreeMap<NodeId, Said> = BTreeMap::new();
        for item in waiting(self.state, &project.id) {
            let Some(owner) = item.candidate else {
                continue;
            };
            let (messages, lines) = said.entry(owner).or_default();
            messages.extend(
                item.said
                    .into_iter()
                    .map(|(chat, message, _)| (chat, message)),
            );
            lines.extend(item.is_line.then_some(item.id));
        }
        let none = Said::default();
        let mut dropped = BTreeSet::new();
        for candidate in &mut project.candidates {
            if candidate.state != Standing::Open {
                continue;
            }
            let (messages, lines) = said.get(&candidate.id).unwrap_or(&none);
            let is_there = |place: &Place| match place {
                Place::Chat { chat, message, .. } => messages.contains(&(chat.clone(), *message)),
                Place::Line { item } => lines.contains(item),
            };
            if candidate.item.is_some() && candidate.forget(is_there) {
                let id = candidate.id.clone();
                night.grouped.sources.retain(|(node, _)| *node != id);
                if candidate.proofs.is_empty() {
                    night.grouped.candidates.remove(&id);
                    dropped.insert(id.clone());
                    let gone = (project.id.clone(), Gone::Dropped);
                    night.grouped.gone.insert(id, gone);
                    continue;
                }
                if messages.is_empty() && lines.is_empty() {
                    candidate.item = None;
                }
                night.grouped.candidates.insert(id, candidate.clone());
            }
            candidate.unseen |= self.was_rejected_since(candidate);
        }
        project.candidates.retain(|one| !dropped.contains(&one.id));
        let rejected = project.candidates.iter();
        let rejected = rejected.filter_map(|one| Some((one.kind, one.rejected.clone()?)));
        let rejected: Vec<(Kind, String)> = rejected.collect();
        for candidate in &mut project.candidates {
            let is_since = rejected.iter().any(|(kind, at)| {
                Bucket::of(*kind) == Bucket::of(candidate.kind) && *at > candidate.compared
            });
            candidate.unseen |= is_since && candidate.state == Standing::Open;
        }
    }

    /// Whether the user rejected something of its bucket after it was last compared.
    fn was_rejected_since(&self, candidate: &Candidate) -> bool {
        self.library.rejected.iter().any(|one| {
            let is_seen = match &one.scope {
                Scope::User => true,
                Scope::Project(of) => *of == candidate.project,
            };
            is_seen
                && Bucket::of(one.kind) == Bucket::of(candidate.kind)
                && one.at > candidate.compared
        })
    }

    /// D9 E1 and W5: an instruction without a candidate is new, and what was said again of one that has one is a new source.
    fn item(
        &self,
        project: &mut Project,
        item: Waiting,
        taken: &mut BTreeSet<NodeId>,
        night: &mut Night,
    ) {
        let proofs = self.remembered(&item);
        let Some(owner) = &item.candidate else {
            let Some(id) = item_id(&format!("w:{}", item.id), |id| taken.contains(id)) else {
                return;
            };
            taken.insert(id.clone());
            let chats = item.said.iter().map(|(chat, ..)| chat.to_string());
            let stored = Ungrouped::of_item(id.clone(), &item.id, chats.collect());
            project.new.push(Fresh {
                new: instruction(id, item, proofs),
                stored: Some(stored),
                is_kept: false,
            });
            return;
        };
        let scope = Scope::Project(project.id.clone());
        let kept = self.state.candidates.get(&scope);
        let kept = kept.and_then(|items| items.get(owner));
        if let Some(kept) = kept.and_then(|kept| Ungrouped::read(owner, kept)) {
            project.new.push(Fresh {
                new: instruction(owner.clone(), item, proofs),
                stored: Some(kept),
                is_kept: true,
            });
            return;
        }
        let candidate = project.candidates.iter_mut();
        let Some(candidate) = candidate.into_iter().find(|one| one.id == *owner) else {
            tracing::warn!(item = %item.id, "an instruction's candidate isn't there");
            return;
        };
        let before = candidate.clone();
        let new = candidate.take(proofs, self.day);
        if *candidate == before {
            return;
        }
        let id = candidate.id.clone();
        let benched = self.library.learned.iter().find(|one| one.id == id);
        if let Some(memory) = benched.filter(|_| !new.is_empty()) {
            let key = (memory.scope.clone(), id.clone(), project.id.clone());
            let evidence = night.grouped.evidence.entry(key).or_default();
            for proof in &new {
                add(evidence, proof.clone(), memory.kind);
            }
        }
        let sources = new.into_iter().map(|proof| (id.clone(), proof));
        night.grouped.sources.extend(sources);
        night.grouped.candidates.insert(id, candidate.clone());
    }

    /// The local day of a time, or the night's.
    fn local(&self, sent: Option<&str>) -> Date {
        sent.and_then(parse_rfc3339)
            .and_then(|at| day_of(self.clock, at))
            .unwrap_or_else(|| self.day.clone())
    }

    fn observed(&self, id: NodeId, one: &Observation, corrections: &BTreeSet<u64>) -> New {
        let proof = |cited: &Citation| {
            let is_typed = cited.origin == Origin::Typed;
            let first = cited.sent.clone().filter(|_| is_typed);
            Proof {
                place: Place::Chat {
                    chat: cited.chat.clone(),
                    task: cited.task.clone(),
                    message: cited.message,
                    span: cited.span,
                },
                sent: cited.sent.clone(),
                first,
                day: self.local(cited.sent.as_deref()),
                origin: cited.origin,
                words: Some(Quoted {
                    snippet: cited.snippet.clone(),
                    question: cited.question.clone(),
                }),
                rule: is_typed && one.standing_rule,
                everywhere: is_typed && one.everywhere,
                corrects: is_typed && (one.corrects_agent || corrections.contains(&cited.message)),
                remembered: false,
            }
        };
        New {
            from: From::Observation(Box::new(one.clone())),
            id,
            kind: one.kind,
            claim: one.claim.clone(),
            path: one.path.clone(),
            applies_when: one.applies_when.clone(),
            memory: one.memory.clone(),
            proofs: one.citations.iter().map(proof).collect(),
        }
    }

    /// The sources of a waiting instruction (D9 W2, E1).
    fn remembered(&self, item: &Waiting) -> Vec<Proof> {
        let proof = |place: Place, sent: String| Proof {
            place,
            day: self.local(Some(&sent)),
            first: Some(sent.clone()),
            sent: Some(sent),
            origin: Origin::Typed,
            words: Some(Quoted {
                snippet: Excerpt::whole(&item.text),
                question: None,
            }),
            rule: true,
            everywhere: true,
            corrects: false,
            remembered: true,
        };
        let said = item.said.iter().map(|(chat, message, span)| {
            let known = (self.said_at)(chat, *message).unwrap_or_default();
            let place = Place::Chat {
                chat: chat.clone(),
                task: known.task,
                message: *message,
                span: *span,
            };
            proof(place, known.at.unwrap_or_else(|| item.at.clone()))
        });
        let line = item.is_line.then(|| {
            let item_id = item.id.clone();
            proof(Place::Line { item: item_id }, item.at.clone())
        });
        said.chain(line).collect()
    }

    /// Groups one bucket, or the pointers, which need no call.
    async fn bucket(
        &self,
        caller: &mut Caller<'_>,
        (project, bucket): (&Project, Option<Bucket>),
        night: &mut Night,
        stop: &mut Option<Stop>,
    ) -> Result<(), DreamError> {
        let fresh = project.new.iter();
        let fresh: Vec<&Fresh> = fresh
            .filter(|fresh| Bucket::of(fresh.new.kind) == bucket)
            .collect();
        if fresh.is_empty() {
            return Ok(());
        }
        let mut known = known(&project.id, bucket, &project.candidates, self.library);
        // An unseen one is a new line in its own call and a known one in the others.
        let mut twins = BTreeMap::new();
        for (at, fresh) in fresh.iter().enumerate() {
            let own = |one: &&Candidate| one.unseen && one.id == fresh.new.id;
            if let Some(unseen) = project.candidates.iter().find(own) {
                twins.insert(known.len(), at);
                known.push(Known::Candidate(unseen));
            }
        }
        let mut work = Bucketed {
            project: &project.id,
            known,
            new: fresh.iter().map(|fresh| fresh.new.clone()).collect(),
            made: (self.began, self.day),
            unmet: BTreeSet::new(),
            asks: self.asks(),
        };
        let mut groups = work.direct();
        as_one(&mut groups, &twins);
        let sure: BTreeSet<Shown> = groups.groups.iter().flatten().copied().collect();
        let asked = (0..fresh.len()).filter(|at| !sure.contains(&Shown::New(*at)));
        let asked: Vec<usize> = asked.collect();
        work.unmet = asked.iter().map(|at| work.new[*at].id.clone()).collect();
        let (alone, rest): (Vec<usize>, Vec<usize>) = asked
            .into_iter()
            .partition(|at| work.new[*at].failed().is_some());
        let alone = alone.into_iter().map(|at| vec![at]);
        let (unseen, mut together): (Vec<usize>, Vec<usize>) = rest
            .into_iter()
            .partition(|at| work.new[*at].candidate().is_some());
        // The unseen ones that find no room tonight are known ones for the others, so each night leaves fewer.
        let room = BATCH.saturating_sub(together.len());
        together.extend(unseen.into_iter().take(room));
        let mut failed: BTreeMap<usize, String> = BTreeMap::new();
        for places in iter::once(together).chain(alone) {
            let (Some(bucket), Some(first)) = (bucket, places.first()) else {
                continue;
            };
            let known = work.new[*first].failed();
            let round = self.round((&work, &places, bucket), &twins);
            if stop.is_some() || known == Some(&round.hash) {
                continue;
            }
            match self.ask(caller, &round).await? {
                Answers::Good(all) => {
                    if round.batches == 1 {
                        for at in &places {
                            work.unmet.remove(&work.new[*at].id);
                        }
                    }
                    for mut good in all {
                        as_one(&mut good, &twins);
                        groups.groups.extend(good.groups);
                        groups.pairs.extend(good.pairs);
                    }
                }
                Answers::Failed => {
                    // One that failed among others is asked about alone from then on.
                    let hash = known.map_or_else(String::new, |_| round.hash);
                    failed.extend(places.into_iter().map(|at| (at, hash.clone())));
                }
                Answers::Later(why) => *stop = why,
            }
        }
        let done: BTreeSet<Shown> = groups.groups.iter().flatten().copied().collect();
        work.apply(groups, &mut night.grouped);
        for (at, fresh) in fresh.iter().enumerate() {
            if done.contains(&Shown::New(at)) {
                if fresh.is_kept {
                    let id = fresh.new.id.clone();
                    night.settled.push((project.id.clone(), id));
                }
                continue;
            }
            let hash = failed.remove(&at);
            let is_hopeless = |hash: &String| !hash.is_empty();
            if !hash
                .as_ref()
                .or(fresh.new.failed())
                .is_some_and(is_hopeless)
            {
                night.wait_in(&project.id, &fresh.new);
            }
            if let From::Candidate(candidate) = &fresh.new.from {
                let mut candidate = candidate.as_ref().clone();
                candidate.failed = hash.or(candidate.failed);
                let id = candidate.id.clone();
                night.grouped.candidates.insert(id, candidate);
            } else {
                self.wait(&project.id, fresh, hash.is_some(), night);
            }
        }
        Ok(())
    }

    const fn asks(&self) -> Asks<'_> {
        Asks {
            had: self.had,
            is_corrected: self.is_corrected,
        }
    }

    /// GR6: keeps one for the next night, or lets it go on by itself after the third that failed.
    fn wait(&self, project: &ProjectId, fresh: &Fresh, has_failed: bool, night: &mut Night) {
        let Some(mut kept) = fresh.stored.clone() else {
            return;
        };
        if has_failed {
            kept.failed.0.insert(self.day.clone());
        }
        let item = match &fresh.new.from {
            From::Item(item) => Some(item.clone()),
            From::Observation(_) | From::Candidate(_) => None,
        };
        if kept.failed.0.len() < NIGHTS {
            if fresh.is_kept && !has_failed {
                return;
            }
            // An instruction that nobody was asked about waits on its own list.
            if item.is_some() && !has_failed {
                return;
            }
            night.waiting.push(kept.put(project));
        } else {
            let new = &fresh.new;
            let alone = Bucketed {
                project,
                known: Vec::new(),
                new: vec![new.clone()],
                made: (self.began, self.day),
                unmet: BTreeSet::from([new.id.clone()]),
                asks: self.asks(),
            };
            let groups = Groups {
                groups: vec![vec![Shown::New(0)]],
                pairs: Vec::new(),
            };
            alone.apply(groups, &mut night.grouped);
            if let Some(candidate) = night.grouped.candidates.get_mut(&new.id) {
                candidate.failed = Some(String::new());
            }
        }
        if let Some(item) = item {
            let moved = (project.clone(), Moved::To(fresh.new.id.clone()));
            night.grouped.items.insert(item, moved);
        }
    }

    /// The calls that show each of these new ones with all that is known.
    fn round(
        &self,
        (work, places, bucket): (&Bucketed<'_>, &[usize], Bucket),
        twins: &BTreeMap<usize, usize>,
    ) -> Round {
        let hide = |line: Line| Line {
            text: redacted(&line.text, self.redact).0,
            when: redacted(&line.when, self.redact).0,
            ..line
        };
        let known = work.known.iter().map(|known| hide(known.line()));
        let known: Vec<Line> = known.collect();
        let is_shown = |at: &usize| twins.get(at).is_none_or(|new| !places.contains(new));
        let shown: Vec<usize> = (0..known.len()).filter(is_shown).collect();
        let new: Vec<Line> = work.new.iter().map(|new| hide(new.line())).collect();
        let mut questions = Vec::new();
        let mut batches = BTreeSet::new();
        let mut hash = Sha256::new();
        for mut call in calls(shown.len(), places.len()) {
            for place in &mut call.known {
                *place = shown[*place];
            }
            for place in &mut call.new {
                *place = places[*place];
            }
            batches.insert(call.new.clone());
            let text = call.text(&known, &new);
            let ids = |one: &Shown| match one {
                Shown::Known(at) => mark(work.known[*at]),
                Shown::New(at) => format!("n:{}", work.new[*at].id),
            };
            let shown = call.known.iter().copied().map(Shown::Known);
            let shown = shown.chain(call.new.iter().copied().map(Shown::New));
            let names: Vec<(String, Shown)> = shown.map(|one| (ids(&one), one)).collect();
            let mut chats = BTreeSet::new();
            for at in &call.new {
                let proofs = work.new[*at].proofs.iter();
                chats.extend(proofs.filter_map(Proof::chat).cloned());
            }
            hash.update(&text);
            questions.push(Question {
                key: key(work.project, bucket, &text, &names),
                chats: chats.into_iter().collect(),
                text,
                call,
                names,
            });
        }
        Round {
            questions,
            batches: batches.len(),
            hash: hex(&hash.finalize()[..16]),
        }
    }

    /// Asks every call of a round; one that fails fails them all, so that nothing is matched against half of what is known (GR6).
    async fn ask(&self, caller: &mut Caller<'_>, round: &Round) -> Result<Answers, DreamError> {
        if !has_room(caller, round)? {
            return Ok(Answers::Later(caller.held()));
        }
        let mut good = Vec::new();
        for question in &round.questions {
            let declined = format!("b:{}", question.key);
            if caller.run().stored(Trace::Debates, &declined)?.is_some() {
                return Ok(Answers::Failed);
            }
            let mut tries = 0;
            let answer = loop {
                match question.ask(caller).await? {
                    Asked::Good(kept) => break stored(&kept, &question.names),
                    Asked::Stop(stop) => return Ok(Answers::Later(Some(stop))),
                    Asked::Bad if tries == 0 => tries = 1,
                    Asked::Declined => {
                        let run = caller.run();
                        run.append(Trace::Debates, &declined, &question.chats, Map::new())?;
                        break None;
                    }
                    Asked::Bad | Asked::Failed => break None,
                }
            };
            match answer {
                Some(groups) => good.push(groups),
                None => return Ok(Answers::Failed),
            }
        }
        Ok(Answers::Good(good))
    }

    /// SO7: drops what had no new source for too long, after tonight's are in.
    fn expire(&self, night: &mut Night) {
        let none = Days::default();
        for (scope, items) in &self.state.candidates {
            let Scope::Project(project) = scope else {
                continue;
            };
            // What still waits, or stands in an unread chat, may be a new source.
            if night.unfinished.contains(project) || self.read.unread.contains(project) {
                continue;
            }
            let days = self.days.get(project).unwrap_or(&none);
            let grouped = &mut night.grouped;
            for (id, item) in items {
                if grouped.gone.contains_key(id) {
                    continue;
                }
                let kept = grouped.candidates.get(id).cloned();
                let Some(candidate) = kept.or_else(|| Candidate::read(id, item)) else {
                    continue;
                };
                if !is_expired(&candidate, &days.0, self.day) {
                    continue;
                }
                grouped.candidates.remove(id);
                grouped.sources.retain(|(node, _)| node != id);
                grouped
                    .gone
                    .insert(id.clone(), (project.clone(), Gone::Expired));
                let own = waiting(self.state, project).into_iter();
                for item in own.filter(|item| item.candidate.as_ref() == Some(id)) {
                    let moved = (project.clone(), Moved::Left(Left::Expired));
                    grouped.items.insert(item.id, moved);
                }
            }
        }
    }
}

impl Night {
    /// Notes that something new of a project waits for another night, with the day of its first words.
    fn wait_in(&mut self, project: &ProjectId, new: &New) {
        self.unfinished.insert(project.clone());
        let first = new.proofs.iter().map(|proof| &proof.day).min();
        let days = self.waits_since.entry(project.clone()).or_default();
        days.0.extend(first.cloned());
    }

    /// The changes of dream state that the groups lead to; those of memory are D3's (GR8, E2).
    #[must_use]
    pub fn changes(&self, state: &State) -> Vec<Change> {
        let mut changes = self.waiting.clone();
        let grouped = &self.grouped;
        let puts = grouped.candidates.values().cloned();
        changes.extend(puts.filter_map(Candidate::put));
        for (project, id) in &self.settled {
            if !grouped.candidates.contains_key(id) {
                changes.push(remove(project, id));
            }
        }
        for (id, (project, _)) in &grouped.gone {
            changes.push(remove(project, id));
        }
        let sources = grouped.sources.iter();
        changes.extend(sources.filter_map(|(node, proof)| source(node, proof)));
        for (node, task) in &grouped.not_working {
            changes.push(Change::of(Event::NotWorking {
                node: node.clone(),
                task: task.clone(),
            }));
        }
        for (item, (project, moved)) in self.moves(state) {
            match moved {
                Moved::To(candidate) => {
                    let hides = self.hidden.contains(&item);
                    changes.extend(to_candidate(state, (&project, &item), &candidate, hides));
                }
                Moved::Left(why) => changes.extend(off_the_list(&item, &project, why)),
            }
        }
        changes
    }

    /// The instructions that stand behind a candidate or its memory, each with its project.
    pub(crate) fn items_of(&self, state: &State, id: &NodeId) -> BTreeMap<NodeId, ProjectId> {
        let moves = self.moves(state);
        let mut all = BTreeMap::new();
        for scope in state.pending.keys() {
            let Scope::Project(project) = scope else {
                continue;
            };
            let kept = waiting(state, project).into_iter();
            let kept = kept.filter(|item| item.candidate.as_ref() == Some(id));
            let kept = kept.filter(|item| !moves.contains_key(&item.id));
            all.extend(kept.map(|item| (item.id, project.clone())));
        }
        let tonight = moves.into_iter();
        let tonight = tonight.filter(|(_, (_, place))| matches!(place, Moved::To(to) if to == id));
        all.extend(tonight.map(|(item, (project, _))| (item, project)));
        all
    }

    /// The instructions of a project behind a memory that say one of tonight's sources.
    pub(crate) fn said_tonight(
        &self,
        state: &State,
        (id, project): (&NodeId, &ProjectId),
        proofs: &[Proof],
    ) -> Vec<NodeId> {
        let behind = self.items_of(state, id);
        let all = waiting(state, project).into_iter();
        let all = all.filter(|item| behind.contains_key(&item.id));
        let said = all.filter(|item| {
            proofs.iter().any(|proof| match &proof.place {
                Place::Chat { chat, message, .. } => {
                    let mut said = item.said.iter();
                    said.any(|(of, at, _)| of == chat && at == message)
                }
                Place::Line { item: line } => *line == item.id,
            })
        });
        said.map(|item| item.id).collect()
    }

    /// The change that puts an instruction behind this claim instead.
    pub(crate) fn put_behind(
        &self,
        state: &State,
        (project, item): (&ProjectId, &NodeId),
        claim: &NodeId,
    ) -> Option<Change> {
        to_candidate(state, (project, item), claim, self.hidden.contains(item))
    }

    /// Takes the instructions of a candidate that is done off the list (D9 E2).
    pub(crate) fn let_go(&mut self, state: &State, candidate: &Candidate, why: Left) {
        for (item, project) in self.items_of(state, &candidate.id) {
            let left = (project, Moved::Left(why));
            self.grouped.items.insert(item, left);
        }
    }

    /// Hides the instructions of a candidate from the agent until the user says yes (D9 SL8).
    pub(crate) fn hide(&mut self, state: &State, candidate: &Candidate) {
        for (item, project) in self.items_of(state, &candidate.id) {
            let moved = (project, Moved::To(candidate.id.clone()));
            self.grouped.items.insert(item.clone(), moved);
            self.hidden.insert(item);
        }
    }

    /// Whether something said on `day` or before still waits to be grouped or compared in one of these projects (BE3).
    pub(crate) fn waits_for(&self, state: &State, project: Option<&ProjectId>, day: &Date) -> bool {
        let is_own = |of: &ProjectId| project.is_none_or(|project| project == of);
        let is_said = |days: &Days| days.0.is_empty() || days.0.iter().any(|one| one <= day);
        let mut ungrouped = self.waits_since.iter();
        ungrouped.any(|(of, days)| is_own(of) && is_said(days))
            || self.every(state).any(|one| {
                let mut said = one.proofs.iter();
                one.unseen && is_own(&one.project) && said.any(|proof| proof.day <= *day)
            })
    }

    /// Every candidate as it stands after tonight's groups and debates.
    pub(crate) fn every<'a>(
        &'a self,
        state: &'a State,
    ) -> impl Iterator<Item = Cow<'a, Candidate>> {
        let grouped = &self.grouped;
        let kept = state.candidates.values().flatten();
        let kept = kept.filter(|(id, _)| {
            !grouped.candidates.contains_key(*id) && !grouped.gone.contains_key(*id)
        });
        let kept = kept.filter_map(|(id, item)| Candidate::read(id, item).map(Cow::Owned));
        kept.chain(grouped.candidates.values().map(Cow::Borrowed))
    }

    /// The candidate with this id, as it stands after them.
    pub(crate) fn one(&self, state: &State, id: &NodeId) -> Option<Candidate> {
        if self.grouped.gone.contains_key(id) {
            return None;
        }
        self.grouped.candidates.get(id).cloned().or_else(|| {
            let mut kept = state.candidates.values();
            kept.find_map(|items| Candidate::read(id, items.get(id)?))
        })
    }

    /// The candidates that went into another one, which may have gone into a third.
    pub(crate) fn taken(&self, state: &State) -> BTreeMap<NodeId, Taken> {
        let gone = &self.grouped.gone;
        let mut all = BTreeMap::new();
        for (id, (project, _)) in gone {
            let items = state.candidates.get(&Scope::Project(project.clone()));
            let item = items.and_then(|items| items.get(id));
            let Some(candidate) = item.and_then(|item| Candidate::read(id, item)) else {
                continue;
            };
            let mut into = id;
            let mut seen = BTreeSet::new();
            while let Some((_, Gone::Merged(next))) = gone.get(into) {
                if !seen.insert(into) {
                    break;
                }
                into = next;
            }
            if into != id {
                let places = candidate.proofs.into_iter().map(|proof| proof.place);
                let taken = Taken {
                    into: into.clone(),
                    places: places.collect(),
                };
                all.insert(id.clone(), taken);
            }
        }
        all
    }

    /// Every instruction that moves, also those whose candidate went into another.
    fn moves(&self, state: &State) -> BTreeMap<NodeId, (ProjectId, Moved)> {
        let grouped = &self.grouped;
        let mut moves = grouped.items.clone();
        for (gone, (project, why)) in &grouped.gone {
            let Gone::Merged(into) = why else {
                continue;
            };
            let own = waiting(state, project).into_iter();
            for item in own.filter(|item| item.candidate.as_ref() == Some(gone)) {
                let is_live = !grouped.candidates.contains_key(into)
                    && !state
                        .candidates
                        .get(&Scope::Project(project.clone()))
                        .is_some_and(|items| items.contains_key(into));
                let place = if is_live {
                    Moved::Left(Left::Merged)
                } else {
                    Moved::To(into.clone())
                };
                moves.entry(item.id).or_insert((project.clone(), place));
            }
        }
        moves
    }
}

/// The calls that show some new ones with all that is known.
struct Round {
    questions: Vec<Question>,
    /// How many sets of new ones they show.
    batches: usize,
    /// The hash of their texts.
    hash: String,
}

/// One call, with the real id of each line it shows.
struct Question {
    key: String,
    chats: Vec<ChatId>,
    text: String,
    call: Call,
    names: Vec<(String, Shown)>,
}

/// Where an instruction stands: in messages, and in lines of the preferences box.
type Said = (BTreeSet<(ChatId, u64)>, BTreeSet<NodeId>);

/// How the calls of a round ended.
enum Answers {
    Good(Vec<Groups>),
    /// One of them got no answer that can be used.
    Failed,
    /// Nothing was asked, or no longer.
    Later(Option<Stop>),
}

fn entry<'a>(all: &'a mut BTreeMap<ProjectId, Project>, id: &ProjectId) -> &'a mut Project {
    all.entry(id.clone()).or_insert_with(|| Project {
        id: id.clone(),
        candidates: Vec::new(),
        new: Vec::new(),
    })
}

/// A candidate that no grouping has seen, as a new line (GR6).
fn as_new(candidate: &Candidate) -> Fresh {
    Fresh {
        new: New {
            from: From::Candidate(Box::new(candidate.clone())),
            id: candidate.id.clone(),
            kind: candidate.kind,
            claim: candidate.claim.clone(),
            path: candidate.path.clone(),
            applies_when: candidate.applies_when.clone(),
            memory: None,
            proofs: candidate.proofs.clone(),
        },
        stored: None,
        is_kept: false,
    }
}

fn instruction(id: NodeId, item: Waiting, proofs: Vec<Proof>) -> New {
    New {
        from: From::Item(item.id),
        id,
        kind: Kind::Preference,
        claim: Some(item.text),
        path: None,
        applies_when: String::new(),
        memory: None,
        proofs,
    }
}

/// The name of a known one in a stored answer.
fn mark(known: Known<'_>) -> String {
    let (_, id) = known.since();
    let kind = match known {
        Known::Candidate(_) => 'c',
        Known::Learned(_) => 'm',
        Known::Rejected(_) => 'r',
    };
    format!("{kind}:{id}")
}

/// The key of a call: the same only for the same text about the same things (PAID).
fn key(project: &ProjectId, bucket: Bucket, text: &str, names: &[(String, Shown)]) -> String {
    let mut hash = Sha256::new();
    hash.update(GROUPING);
    hash.update(text);
    for (name, _) in names {
        hash.update(name);
        hash.update("\n");
    }
    let hash = hex(&hash.finalize()[..16]);
    format!("g:{project}:{}:{hash}:{LOGIC}", bucket.word())
}

impl Question {
    async fn ask(&self, caller: &mut Caller<'_>) -> Result<Asked, DreamError> {
        let messages = [Message {
            role: Speaker::User,
            parts: vec![Part::Text {
                text: self.text.clone(),
                provider: None,
            }],
        }];
        let ask = Ask {
            role: Role::Dream,
            phase: Phase::Read,
            trace: Trace::Debates,
            key: &self.key,
            chats: &self.chats,
            system: GROUPING,
            messages: &messages,
            thinking: Some(THINKING),
            output_limit: ANSWER_TOKENS,
            schema: Some(GROUPING_SCHEMA),
        };
        caller.ask(&ask, &|reply| self.keep(reply)).await
    }

    /// The answer with real ids, which is what is stored.
    fn keep(&self, reply: &Reply) -> Option<Map<String, Value>> {
        if !reply.is_whole() {
            return None;
        }
        let groups = answer::read(&reply.text, &self.call)?;
        let name = |one: &Shown| {
            let mut all = self.names.iter();
            all.find(|(_, shown)| shown == one)
                .map(|(name, _)| name.clone())
        };
        let list = |ones: &[Shown]| ones.iter().map(name).collect::<Option<Vec<String>>>();
        let named = groups.groups.iter().map(|group| list(group));
        let named = named.collect::<Option<Vec<_>>>()?;
        let pairs = groups.pairs.iter().map(|pair| list(pair));
        let pairs = pairs.collect::<Option<Vec<_>>>()?;
        match json!({ "groups": named, "contradicts": pairs }) {
            Value::Object(fields) => Some(fields),
            _ => None,
        }
    }
}

/// Whether the calls still to be paid fit what is left for reading; a round too big for any night runs all the same.
fn has_room(caller: &mut Caller<'_>, round: &Round) -> Result<bool, DreamError> {
    if caller.over().is_some() {
        return Ok(true);
    }
    let mut due = Vec::new();
    for question in &round.questions {
        if caller
            .run()
            .stored(Trace::Debates, &question.key)?
            .is_none()
        {
            let input = GROUPING.len() + GROUPING_SCHEMA.len() + question.text.len();
            let input = u64::try_from(input / BYTES_A_TOKEN).unwrap_or(u64::MAX);
            due.push(input.saturating_add(ANSWER_TOKENS.into()));
        }
    }
    let total = due.iter().copied().fold(0, u64::saturating_add);
    Ok(total > caller.share(Phase::Read) || caller.fits(Phase::Read, &due)?)
}

/// Takes an unseen one that was shown as a known line for the new one it is.
fn as_one(groups: &mut Groups, twins: &BTreeMap<usize, usize>) {
    let all = groups.groups.iter_mut().flatten();
    for one in all.chain(groups.pairs.iter_mut().flatten()) {
        if let Shown::Known(at) = one
            && let Some(new) = twins.get(at)
        {
            *one = Shown::New(*new);
        }
    }
}

/// The groups of a stored answer.
fn stored(kept: &Map<String, Value>, names: &[(String, Shown)]) -> Option<Groups> {
    let shown = |name: &Value| {
        let name = name.as_str()?;
        let mut all = names.iter();
        all.find(|(known, _)| known == name).map(|(_, one)| *one)
    };
    let lists = |field: &str| {
        let lists = kept.get(field)?.as_array()?.iter();
        let lists = lists.map(|list| list.as_array()?.iter().map(shown).collect());
        lists.collect::<Option<Vec<Vec<Shown>>>>()
    };
    let pairs = lists("contradicts")?.into_iter();
    let pairs = pairs.map(|pair| <[Shown; 2]>::try_from(pair).ok());
    Some(Groups {
        groups: lists("groups")?,
        pairs: pairs.collect::<Option<_>>()?,
    })
}

fn remove(project: &ProjectId, id: &NodeId) -> Change {
    Change::Remove {
        store: ItemStore::Candidates,
        scope: Scope::Project(project.clone()),
        id: id.clone(),
    }
}

/// The ledger's line of a source; a line of the preferences box is in no chat and has none (S25).
pub(crate) fn source(node: &NodeId, proof: &Proof) -> Option<Change> {
    let Place::Chat {
        chat,
        task,
        message,
        ..
    } = &proof.place
    else {
        return None;
    };
    Some(Change::Event {
        key: format!("source:{node}:{chat}:{message}"),
        event: Event::Source {
            node: node.clone(),
            chat: chat.clone(),
            task: task.clone(),
            message: *message,
            day: proof.day.clone(),
            origin: proof.origin,
        },
    })
}

/// Texts as one short hash; each with its length, so that no two lists give the same.
pub(crate) fn digest<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    let mut hash = Sha256::new();
    for text in texts {
        hash.update(format!("{}:", text.len()));
        hash.update(text);
    }
    hex(&hash.finalize()[..16])
}

/// Bytes as lowercase hex digits.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}
