//! What waits to be debated, as its item keeps it (V2.5 D5 CA).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{Date, NodeFile, NodeId, Rel, Scope};
use svapna_store::{ChatId, ProjectId};

use crate::bench::kind_of;
use crate::change::{Change, Item, ItemStore, Origin};
use crate::debate::{Came, Reach, Ready};
use crate::numbers::{AGAINST, AGAINST_MEMORY, WITH_WORDS};
use crate::reading::{Excerpt, Kind, Observation, UNGROUPED};
use crate::state::Days;
use crate::text::{self, Text as _};
use crate::writer::WAITING;

/// Where a source stands; a line of the preferences box is in no chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Place {
    /// A message.
    Chat {
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The task it belongs to.
        task: Option<String>,
        /// Its `seq`.
        message: u64,
        /// The span in it.
        span: usize,
    },
    /// A line of the project's preferences box.
    Line {
        /// Its item on the waiting list.
        #[serde(with = "text")]
        item: NodeId,
    },
}

/// The words of a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quoted {
    /// Around the quote.
    pub snippet: Excerpt,
    /// What the agent had asked.
    pub question: Option<String>,
}

/// One source of a candidate (SO1).
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a reading of its own that the counting asks for"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Proof {
    /// Where it is.
    pub place: Place,
    /// When it was sent, RFC 3339 in UTC; none when nobody wrote that down.
    pub sent: Option<String>,
    /// When its task first said it in typed words, which is what a rejection is compared with (SO6).
    pub first: Option<String>,
    /// The local day it counts for.
    #[serde(with = "text")]
    pub day: Date,
    /// Whose words.
    pub origin: Origin,
    /// Its words; none once enough newer sources have theirs.
    pub words: Option<Quoted>,
    /// The user stated a rule, as the reader took it, or asked svapna to remember it.
    pub rule: bool,
    /// The user meant every project.
    pub everywhere: bool,
    /// It corrected the agent (SO8).
    pub corrects: bool,
    /// The user asked svapna to remember it.
    pub remembered: bool,
}

/// What makes two sources one (S33).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    Task(String),
    Message(String, u64),
    Line(String),
}

impl Proof {
    pub(super) fn key(&self) -> Key {
        match &self.place {
            Place::Chat {
                task: Some(task), ..
            } => Key::Task(task.clone()),
            Place::Chat { chat, message, .. } => Key::Message(chat.to_string(), *message),
            Place::Line { item } => Key::Line(item.to_string()),
        }
    }

    pub(crate) const fn chat(&self) -> Option<&ChatId> {
        match &self.place {
            Place::Chat { chat, .. } => Some(chat),
            Place::Line { .. } => None,
        }
    }

    /// Whether the two are one source (SO1).
    fn is_one_with(&self, other: &Self) -> bool {
        let message = |proof: &Self| match &proof.place {
            Place::Chat { chat, message, .. } => Some((chat.clone(), *message)),
            Place::Line { .. } => None,
        };
        self.key() == other.key() || message(self).is_some_and(|own| message(other) == Some(own))
    }

    /// Whether such a source can count for a `kind` at all (SO2, SO3); the others are only shown.
    #[must_use]
    pub const fn counts_for(&self, kind: Kind) -> bool {
        match self.origin {
            Origin::Typed => true,
            Origin::Reply => matches!(kind, Kind::Preference),
            Origin::Fact => matches!(kind, Kind::AiFailure | Kind::Pointer),
            Origin::Pasted => matches!(kind, Kind::Pointer),
            Origin::Agent => false,
        }
    }

    /// Whether its words are there and the user typed them.
    pub(crate) const fn is_typed_word(&self) -> bool {
        matches!(self.origin, Origin::Typed) && self.words.is_some()
    }

    /// The source in a line about a memory: its task, or else its message or item (CF2).
    pub(crate) fn by(&self) -> String {
        match self.key() {
            Key::Task(task) => format!("t:{task}"),
            Key::Message(chat, message) => format!("m:{chat}:{message}"),
            Key::Line(item) => format!("l:{item}"),
        }
    }

    /// What a debate remembers of it: another quote of the same task is the same, a first typed one or a new `/remember` isn't (SO5).
    pub(crate) fn mark(&self) -> String {
        let key = self.by();
        match (&self.place, self.origin) {
            (Place::Chat { message, .. }, _) if self.remembered => {
                format!("{key}:remembered:{message}")
            }
            (_, Origin::Typed) => format!("{key}:typed"),
            _ => key,
        }
    }

    /// Which of two that are one stays: one that counts for the `kind`, then the user's own words, then what helps it most; hints are never put together.
    fn strength(&self, kind: Kind) -> (bool, u8, [bool; 4]) {
        let origin = match self.origin {
            Origin::Typed => 4,
            Origin::Reply => 3,
            Origin::Fact => 2,
            Origin::Pasted => 1,
            Origin::Agent => 0,
        };
        let (first, second) = if matches!(kind, Kind::Behavior) {
            (self.rule, self.corrects)
        } else {
            (self.corrects, self.rule)
        };
        let hints = [self.remembered, first, second, self.everywhere];
        (self.counts_for(kind), origin, hints)
    }

    /// One source of two that are one: the better quote stays, with what either knew of the task.
    fn join(self, other: Self, kind: Kind) -> Self {
        let first = [&self.first, &other.first].into_iter().flatten().min();
        let first = first.cloned();
        let task = |one: &Self| match &one.place {
            Place::Chat { task, .. } => task.clone(),
            Place::Line { .. } => None,
        };
        let known = task(&self).or_else(|| task(&other));
        let is_older = other.when() < self.when();
        let is_better = match other.strength(kind).cmp(&self.strength(kind)) {
            Ordering::Greater => true,
            // Of two `/remember`s the later one is what the user says now.
            Ordering::Equal => is_older != other.remembered,
            Ordering::Less => false,
        };
        let mut best = if is_better { other } else { self };
        if let Place::Chat { task, .. } = &mut best.place {
            *task = known;
        }
        best.first = first;
        best
    }

    /// What sources are put in order by.
    pub(crate) fn when(&self) -> (&str, Option<&str>) {
        (self.day.as_str(), self.sent.as_deref())
    }
}

/// Adds a source for a `kind`; whether its task, message or line wasn't there (SO1).
pub(super) fn add(proofs: &mut Vec<Proof>, mut proof: Proof, kind: Kind) -> bool {
    let mut place = None;
    // A message whose task is known can tie two that looked like different ones.
    while let Some(at) = proofs.iter().position(|known| known.is_one_with(&proof)) {
        proof = proofs.remove(at).join(proof, kind);
        place = Some(at);
    }
    proofs.insert(place.unwrap_or(proofs.len()), proof);
    place.is_none()
}

/// Where a candidate stands (CA2); one without a grouping yet is an [`Ungrouped`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    /// It waits for a debate or for more sources.
    Open,
    /// Its memory is on the bench.
    Benched,
    /// The debate rejected it.
    Refused,
    /// The user rejected it.
    RejectedByUser,
}

/// What the last debate said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Debated {
    /// The night.
    #[serde(with = "text")]
    pub day: Date,
    /// The verdict's word.
    pub verdict: String,
    /// Its reason.
    pub reason: String,
    /// The sources it rested on.
    pub evidence: BTreeSet<String>,
}

/// The text a debate accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Texts {
    /// The title.
    pub title: String,
    /// The summary.
    pub summary: String,
    /// When to open it.
    pub open_when: String,
    /// The body.
    pub body: String,
}

impl Texts {
    /// Those of a memory's file, without the line end that only the file has.
    pub(crate) fn of(node: &NodeFile) -> Self {
        Self {
            title: node.title.clone(),
            summary: node.summary.clone(),
            open_when: node.open_when.clone(),
            body: node.body.trim_end().to_owned(),
        }
    }

    /// The four, in this order.
    #[must_use]
    pub fn each(&self) -> [&str; 4] {
        [&self.title, &self.summary, &self.open_when, &self.body]
    }
}

/// A text a debate accepted, as the candidate keeps it until it has its sources (AF5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Accepted {
    /// Its texts.
    pub texts: Texts,
    /// What it is about, which may be another kind than the candidate's.
    pub kind: Kind,
    /// Whether only the user can let it go live (AF7).
    pub held: bool,
}

impl Accepted {
    fn of(ready: &Ready) -> Self {
        Self {
            texts: ready.texts.clone(),
            kind: ready.kind,
            held: ready.held,
        }
    }
}

/// What the user rejected before (SO6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RejectedBefore {
    /// The memory or candidate.
    #[serde(with = "text")]
    pub id: NodeId,
    /// When, RFC 3339 in UTC.
    pub at: String,
}

/// One claim on its way to a memory (CA1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Candidate {
    /// Its id, which its memory keeps.
    #[serde(with = "text")]
    pub id: NodeId,
    /// Every chat its words are from.
    chats: BTreeSet<String>,
    /// Where it stands.
    pub state: Standing,
    /// Its project.
    #[serde(with = "text")]
    pub project: ProjectId,
    /// What it is about.
    pub kind: Kind,
    /// What it says; a pointer says nothing but its place.
    pub claim: Option<String>,
    /// A pointer's place.
    pub path: Option<String>,
    /// When it matters.
    pub applies_when: String,
    /// When it became a candidate, RFC 3339 in UTC.
    pub made: String,
    /// The night in which it last got a source that counts; another quote of a known one isn't new (SO7).
    #[serde(with = "text")]
    pub fresh: Date,
    /// Whether it still has to be compared with all that is known (GR6).
    pub unseen: bool,
    /// The hash of the last call about it alone that got no good answer; empty before there is one.
    pub failed: Option<String>,
    /// When it was last compared, RFC 3339 in UTC; what was rejected since hasn't been looked at.
    pub compared: String,
    /// Its sources, in the order they were sent.
    pub proofs: Vec<Proof>,
    /// The memories it speaks against, as the reader said (GR2).
    pub contradicts: BTreeSet<String>,
    /// What speaks against it, the newest first.
    pub against: Vec<Proof>,
    /// Its last debate.
    pub debated: Option<Debated>,
    /// The nights since the last verdict or news in which its debate failed (DB7).
    #[serde(default, skip_serializing_if = "is_none")]
    pub nights: Days,
    /// Whether its text gets the one other try that needs no news (AF3).
    #[serde(default, skip_serializing_if = "is_no")]
    pub again: bool,
    /// What was accepted.
    pub text: Option<Accepted>,
    /// What the user rejected before.
    pub rejected_before: Option<RejectedBefore>,
    /// When the user rejected the candidate itself.
    pub rejected: Option<String>,
    /// The item of the waiting list it came from.
    #[serde(with = "text::or_null")]
    pub item: Option<NodeId>,
    /// What its memory still needs, while that is on the bench.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bench: Option<OnBench>,
}

/// What a memory on the bench still needs (BE, US4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OnBench {
    /// How far it reaches.
    pub reach: Reach,
    /// Whether only the user can let it go live, and hasn't yet (AF7).
    pub held: bool,
    /// Since when it waits for something but time (BE7).
    #[serde(with = "text::or_null")]
    pub waits: Option<Date>,
    /// The night whose note first named it as in its last week (BE7).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "text::or_null"
    )]
    pub warned: Option<Date>,
    /// What the user typed against it, the newest first (BE4).
    pub against: Vec<Against>,
    /// Which of that a debate or a check has looked at.
    pub seen: BTreeSet<String>,
    /// The day on which nobody could tell whether that contradicts it.
    #[serde(with = "text::or_null")]
    pub unclear: Option<Date>,
    /// The live memories it contradicts, to link them (CF3).
    pub conflicts: BTreeSet<String>,
    /// The memories of projects that it stands for (US4).
    pub sides: Vec<Side>,
}

/// Words against a memory, with the project they are from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Against {
    /// The project.
    #[serde(with = "text")]
    pub project: ProjectId,
    /// The words.
    pub proof: Proof,
}

/// A project's own memory of what a memory of the user says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Side {
    /// The project.
    #[serde(with = "text")]
    pub project: ProjectId,
    /// The memory, or the candidate that may become it.
    #[serde(with = "text")]
    pub id: NodeId,
}

impl OnBench {
    /// Notes words against it; the oldest go when there are too many.
    pub(crate) fn oppose(&mut self, project: &ProjectId, proofs: &[Proof]) {
        for proof in proofs {
            let is_known = |known: &Against| known.proof.place == proof.place;
            if !self.against.iter().any(is_known) {
                self.against.push(Against {
                    project: project.clone(),
                    proof: proof.clone(),
                });
            }
        }
        self.against
            .sort_by(|a, b| b.proof.when().cmp(&a.proof.when()));
        self.against.truncate(AGAINST_MEMORY);
    }

    /// What nobody has looked at yet.
    pub(crate) fn unseen(&self) -> impl Iterator<Item = &Against> {
        let is_seen = |one: &&Against| self.seen.contains(&one.proof.mark());
        self.against.iter().filter(move |one| !is_seen(one))
    }
}

/// What a new candidate begins with.
pub(super) struct Claim {
    pub(super) kind: Kind,
    pub(super) text: Option<String>,
    pub(super) path: Option<String>,
    pub(super) applies_when: String,
}

impl Candidate {
    pub(super) fn new(
        id: NodeId,
        project: ProjectId,
        claim: Claim,
        (made, day): (&str, &Date),
    ) -> Self {
        Self {
            id,
            chats: BTreeSet::new(),
            state: Standing::Open,
            project,
            kind: claim.kind,
            claim: claim.text,
            path: claim.path,
            applies_when: claim.applies_when,
            made: made.to_owned(),
            fresh: day.clone(),
            unseen: false,
            failed: None,
            compared: made.to_owned(),
            proofs: Vec::new(),
            contradicts: BTreeSet::new(),
            against: Vec::new(),
            debated: None,
            nights: Days::default(),
            again: false,
            text: None,
            rejected_before: None,
            rejected: None,
            item: None,
            bench: None,
        }
    }

    /// New words for a memory that says something else by now, to be compared again (D3 WR12).
    pub(crate) fn again(
        (id, project): (NodeId, ProjectId),
        (kind, claim): (Kind, String),
        proofs: Vec<Proof>,
        made: (&str, &Date),
    ) -> Self {
        let claim = Claim {
            kind,
            text: Some(claim),
            path: None,
            applies_when: String::new(),
        };
        let mut candidate = Self::new(id, project, claim, made);
        candidate.proofs = proofs;
        candidate.unseen = true;
        candidate
    }

    /// What is kept of a memory of the user's that stands for two projects' own (US3).
    pub(crate) fn of_two(
        id: NodeId,
        (kind, accepted): (Kind, Accepted),
        bench: OnBench,
        made: (&str, &Date),
    ) -> Option<Self> {
        let project = bench.sides.first()?.project.clone();
        let texts = &accepted.texts;
        let claim = Claim {
            kind,
            text: Some(format!("{}: {}", texts.title, texts.summary)),
            path: None,
            applies_when: texts.open_when.clone(),
        };
        let mut candidate = Self::new(id, project, claim, made);
        candidate.state = Standing::Benched;
        candidate.text = Some(accepted);
        candidate.bench = Some(bench);
        Some(candidate)
    }

    /// What can be told of a memory on the bench from its file alone; none when nothing says whose project it is from.
    pub(crate) fn of_file(
        scope: &Scope,
        node: &NodeFile,
        since: &Date,
        held: bool,
    ) -> Option<Self> {
        let project = match scope {
            Scope::Project(project) => project.clone(),
            Scope::User => node.evidence.first()?.project.clone(),
        };
        let kind = kind_of(node.kind)?;
        let texts = Texts::of(node);
        let path = node.code_refs.first().map(|code| code.path.clone());
        let path = path.filter(|_| kind == Kind::Pointer);
        let says = format!("{}: {}", texts.title, texts.summary);
        let claim = Claim {
            kind,
            text: path.is_none().then_some(says),
            path,
            applies_when: texts.open_when.clone(),
        };
        let conflicts = node.targets(Rel::Conflicts).map(ToString::to_string);
        let bench = OnBench {
            reach: match scope {
                Scope::Project(_) => Reach::Project,
                Scope::User => Reach::User,
            },
            held,
            waits: None,
            warned: None,
            against: Vec::new(),
            seen: BTreeSet::new(),
            unclear: None,
            conflicts: conflicts.collect(),
            sides: Vec::new(),
        };
        let made = (node.created.as_str(), since);
        let mut candidate = Self::new(node.id.clone(), project, claim, made);
        candidate.text = Some(Accepted { texts, kind, held });
        Some(candidate.benched(bench))
    }

    /// The same as a memory on the bench.
    pub(crate) fn benched(mut self, bench: OnBench) -> Self {
        self.state = Standing::Benched;
        self.bench = Some(bench);
        self
    }

    /// The same without its last verdict, so that it is debated again.
    pub(crate) fn without_verdict(mut self) -> Self {
        self.debated = None;
        self.text = None;
        self
    }

    /// Whether anything of it was said in this chat.
    pub(crate) fn rests_on(&self, chat: &ChatId) -> bool {
        let bench = self.bench.iter().flat_map(|bench| &bench.against);
        let mut proofs = self.proofs.iter().chain(&self.against);
        proofs.any(|proof| proof.chat() == Some(chat))
            || bench
                .map(|one| &one.proof)
                .any(|proof| proof.chat() == Some(chat))
    }

    /// The same without what a deleted chat said and what was decided on that; none when nothing is left (D10a CD3).
    pub(crate) fn without_chat(mut self, chat: &ChatId) -> Option<Self> {
        let is_others = |proof: &Proof| proof.chat() != Some(chat);
        let had_any = !self.proofs.is_empty();
        self.proofs.retain(is_others);
        self.against.retain(is_others);
        if let Some(bench) = &mut self.bench {
            bench.against.retain(|one| is_others(&one.proof));
        }
        let is_empty = had_any && self.proofs.is_empty();
        if self.state == Standing::Benched {
            // Its memory goes or stays by its own evidence, and the record with it.
            self.debated = None;
            self.text = self.text.filter(|_| !is_empty);
            return Some(self);
        }
        if self.state == Standing::Refused {
            self.state = Standing::Open;
        }
        (!is_empty).then(|| self.without_verdict())
    }

    /// The same as a claim of its own, after its memory went from the bench; none without a source.
    pub(crate) fn reopened(mut self, id: NodeId) -> Option<Self> {
        self.id = id;
        self.state = Standing::Open;
        self.bench = None;
        self.unseen = true;
        (!self.proofs.is_empty()).then(|| self.without_verdict())
    }

    /// Its item, as it is stored.
    pub(crate) fn item_of(self) -> Option<Item> {
        match self.put()? {
            Change::Put { item, .. } => Some(item),
            Change::Event { .. } | Change::Remove { .. } => None,
        }
    }

    /// The candidate an item holds; none for one without a grouping, and for one that isn't as svapna writes it.
    #[must_use]
    pub fn read(id: &NodeId, item: &Item) -> Option<Self> {
        let mut item = item.clone();
        // A decision that waits is the writer's (D3 WR12).
        item.remove(WAITING);
        let kept: Self = serde_json::from_value(Value::Object(item)).ok()?;
        (kept.id == *id).then_some(kept)
    }

    /// The sources that can count.
    pub(crate) fn counted(&self) -> impl Iterator<Item = &Proof> {
        let kind = self.kind;
        self.proofs
            .iter()
            .filter(move |proof| proof.counts_for(kind))
    }

    /// What a debate of it rests on now (SO5).
    #[must_use]
    pub fn evidence(&self) -> BTreeSet<String> {
        self.counted().map(Proof::mark).collect()
    }

    /// Whether something counts now that the last debate didn't have; what is gone is no news.
    #[must_use]
    pub fn has_news(&self) -> bool {
        let known = self.debated.as_ref().map(|debated| &debated.evidence);
        known.is_none_or(|known| !self.evidence().is_subset(known))
    }

    /// Takes these sources in on `day`; gives the ones whose task, message or line it hadn't got (SO1).
    pub(super) fn take(
        &mut self,
        proofs: impl IntoIterator<Item = Proof>,
        day: &Date,
    ) -> Vec<Proof> {
        let before = self.evidence();
        let mut new = Vec::new();
        for proof in proofs {
            if add(&mut self.proofs, proof.clone(), self.kind) {
                new.push(proof);
            }
        }
        if !self.evidence().is_subset(&before) {
            if *day > self.fresh {
                self.fresh = day.clone();
            }
            self.nights = Days::default();
            self.again = false;
        }
        if self.state == Standing::Refused && self.has_news() {
            self.state = Standing::Open;
        }
        new
    }

    /// What its newest source is put in order by.
    pub(super) fn last(&self) -> Option<(&str, Option<&str>)> {
        self.proofs.iter().map(Proof::when).max()
    }

    /// The day and time of its first source.
    pub(crate) fn first(&self) -> Option<(String, Option<String>)> {
        let first = self.proofs.iter().map(Proof::when).min()?;
        Some((first.0.to_owned(), first.1.map(ToOwned::to_owned)))
    }

    /// The chats its words are from.
    pub(crate) fn chats(&self) -> Vec<ChatId> {
        let proofs = self.proofs.iter().chain(&self.against);
        let mut chats: Vec<ChatId> = proofs.filter_map(Proof::chat).cloned().collect();
        chats.sort_by_key(ToString::to_string);
        chats.dedup();
        chats
    }

    /// Notes a night whose debate failed; gives how many there are now.
    pub(crate) fn failed_on(&mut self, day: &Date) -> usize {
        self.nights.0.insert(day.clone());
        self.nights.0.len()
    }

    /// Writes down how a debate ended on `day`, with its verdict's word and reason.
    pub(crate) fn close(&mut self, day: &Date, came: &Came, (verdict, reason): (&str, &str)) {
        self.nights = Days::default();
        self.debated = Some(Debated {
            day: day.clone(),
            verdict: verdict.to_owned(),
            reason: reason.to_owned(),
            evidence: self.evidence(),
        });
        let has_tried = std::mem::replace(&mut self.again, false);
        self.text = None;
        match came {
            Came::Ready(ready) | Came::Short(ready) => self.text = Some(Accepted::of(ready)),
            Came::NotYet(_) => {}
            Came::Again if !has_tried => self.again = true,
            Came::Rejected(_) | Came::Failed | Came::Again => self.state = Standing::Refused,
        }
    }

    /// Lets go of what the user no longer asks to remember: `is_there` says which places still do (D9 E2).
    pub(super) fn forget(&mut self, is_there: impl Fn(&Place) -> bool) -> bool {
        let before = self.proofs.len();
        self.proofs
            .retain(|proof| !proof.remembered || is_there(&proof.place));
        self.proofs.len() < before
    }

    /// Notes what speaks against it; the oldest go when there are too many.
    pub(super) fn oppose(&mut self, proofs: impl IntoIterator<Item = Proof>) {
        for proof in proofs {
            if !self.against.iter().any(|known| known.place == proof.place) {
                self.against.push(proof);
            }
        }
        self.against.sort_by(|a, b| b.when().cmp(&a.when()));
        self.against.truncate(AGAINST);
    }

    /// Keeps the later of two rejections.
    pub(super) fn reject_before(&mut self, before: RejectedBefore) {
        let is_later = |known: &RejectedBefore| known.at < before.at;
        if self.rejected_before.as_ref().is_none_or(is_later) {
            self.rejected_before = Some(before);
        }
    }

    /// The change that stores it, with the words of its newest sources only, those that count before the others (CA3).
    #[must_use]
    pub fn put(mut self) -> Option<Change> {
        let kind = self.kind;
        let order = |proof: &Proof| proof.counts_for(kind);
        self.proofs
            .sort_by(|a, b| (order(a), a.when()).cmp(&(order(b), b.when())));
        let old = self.proofs.len().saturating_sub(WITH_WORDS);
        for proof in &mut self.proofs[..old] {
            proof.words = None;
        }
        self.proofs.sort_by(|a, b| a.when().cmp(&b.when()));
        let proofs = self.proofs.iter().chain(&self.against);
        let bench = self.bench.iter().flat_map(|bench| &bench.against);
        let proofs = proofs.chain(bench.map(|one| &one.proof));
        self.chats = proofs
            .filter_map(Proof::chat)
            .map(ToString::to_string)
            .collect();
        let (id, scope) = (self.id.clone(), Scope::Project(self.project.clone()));
        let Ok(Value::Object(item)) = serde_json::to_value(self) else {
            return None;
        };
        Some(Change::Put {
            store: ItemStore::Candidates,
            scope,
            id,
            item,
        })
    }
}

/// A candidate the user rejected, with no more than what shows it to them when it comes up again (D10a RJ3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rejected {
    /// Its id.
    #[serde(with = "text")]
    pub id: NodeId,
    /// Always empty: it rests on no chat any more.
    chats: BTreeSet<String>,
    /// What it was about.
    pub kind: Kind,
    /// What it said; a pointer's place.
    pub claim: String,
    /// The day the user rejected it.
    #[serde(with = "text")]
    pub day: Date,
    state: Standing,
}

impl Rejected {
    /// The rejection of what an item holds now; none for one that is no claim yet, or was rejected already.
    pub(crate) fn of(id: &NodeId, item: &Item, day: Date) -> Option<Self> {
        let (kind, claim, path) = if let Some(candidate) = Candidate::read(id, item) {
            let is_open = matches!(candidate.state, Standing::Open | Standing::Refused);
            is_open.then_some((candidate.kind, candidate.claim, candidate.path))?
        } else {
            let seen = observed(id, item)?;
            (seen.kind, seen.claim, seen.path)
        };
        Some(Self {
            id: id.clone(),
            chats: BTreeSet::new(),
            kind,
            claim: claim.or(path)?,
            day,
            state: Standing::RejectedByUser,
        })
    }

    /// The change that stores it in the place of what it was.
    pub(crate) fn put(&self, scope: Scope) -> Option<Change> {
        let Ok(Value::Object(item)) = serde_json::to_value(self) else {
            return None;
        };
        Some(Change::Put {
            store: ItemStore::Candidates,
            scope,
            id: self.id.clone(),
            item,
        })
    }

    /// The candidate that a new observation is matched against, rejected at `at`.
    pub(crate) fn as_candidate(&self, project: &ProjectId, at: String) -> Candidate {
        let is_pointer = self.kind == Kind::Pointer;
        let claim = Some(self.claim.clone());
        let claim = Claim {
            kind: self.kind,
            text: claim.clone().filter(|_| !is_pointer),
            path: claim.filter(|_| is_pointer),
            applies_when: String::new(),
        };
        let made = (at.as_str(), &self.day);
        let mut candidate = Candidate::new(self.id.clone(), project.clone(), claim, made);
        candidate.state = Standing::RejectedByUser;
        candidate.rejected = Some(at);
        candidate
    }

    /// The rejection an item holds.
    #[must_use]
    pub fn read(id: &NodeId, item: &Item) -> Option<Self> {
        let kept: Self = serde_json::from_value(Value::Object(item.clone())).ok()?;
        let is_one = kept.id == *id && kept.state == Standing::RejectedByUser;
        is_one.then_some(kept)
    }
}

/// Whether an item waits to be grouped.
pub(crate) fn is_ungrouped(item: &Item) -> bool {
    item.get("state").and_then(Value::as_str) == Some(UNGROUPED)
}

/// What a chat showed and no good answer has grouped yet; none for one from the waiting list, which is shown there.
pub(crate) fn observed(id: &NodeId, item: &Item) -> Option<Observation> {
    Ungrouped::read(id, item)?.observation
}

/// What no good answer has grouped yet (D4 R2); the words of one from the waiting list stay there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Ungrouped {
    #[serde(with = "text")]
    pub(super) id: NodeId,
    pub(super) chats: BTreeSet<String>,
    state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) observation: Option<Observation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) item: Option<String>,
    /// Which of its messages were recorded as corrections when it was read (SO8).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) corrections: BTreeSet<u64>,
    /// The nights in which its bucket failed (GR6).
    #[serde(default, skip_serializing_if = "is_none")]
    pub(super) failed: Days,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde asks for a reference"
)]
const fn is_no(yes: &bool) -> bool {
    !*yes
}

fn is_none(days: &Days) -> bool {
    days.0.is_empty()
}

impl Ungrouped {
    pub(super) fn of(id: NodeId, observation: Observation, corrections: BTreeSet<u64>) -> Self {
        let cited = observation.citations.iter();
        Self {
            id,
            chats: cited.map(|cited| cited.chat.to_string()).collect(),
            state: UNGROUPED.to_owned(),
            observation: Some(observation),
            item: None,
            corrections,
            failed: Days::default(),
        }
    }

    pub(super) fn of_item(id: NodeId, item: &NodeId, chats: BTreeSet<String>) -> Self {
        Self {
            id,
            chats,
            state: UNGROUPED.to_owned(),
            observation: None,
            item: Some(item.text()),
            corrections: BTreeSet::new(),
            failed: Days::default(),
        }
    }

    pub(super) fn read(id: &NodeId, item: &Item) -> Option<Self> {
        let kept: Self = serde_json::from_value(Value::Object(item.clone())).ok()?;
        let is_one = kept.observation.is_some() != kept.item.is_some();
        (kept.id == *id && kept.state == UNGROUPED && is_one).then_some(kept)
    }

    pub(super) fn put(&self, project: &ProjectId) -> Change {
        let item = match serde_json::to_value(self) {
            Ok(Value::Object(item)) => item,
            _ => Map::new(),
        };
        Change::Put {
            store: ItemStore::Candidates,
            scope: Scope::Project(project.clone()),
            id: self.id.clone(),
            item,
        }
    }
}
