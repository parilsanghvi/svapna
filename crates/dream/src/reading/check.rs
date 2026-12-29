//! What of an answer is worth keeping: code decides whose words a quote is, and every doubt drops it (D4 OUT).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};
use svapna_memory::{NodeId, RedactionValues, TextKind, check_text};
use svapna_store::{ChatId, ProjectId, rfc3339_utc};

use super::answer::{self, BadTask, Cause, Cited, Claimed, Kind, Relation, Unusable};
use super::chat::{Chat, Said, Task, tasks_in};
use super::commands::{Advice, reads_as_rule, signs_outside, stands_in, ticked};
use super::excerpt::Excerpt;
use super::render::{Input, Stands};
use super::{paths, quote, reply};
use crate::change::Origin;
use crate::debate::is_about_one_project;
use crate::state::Blame;
use crate::text;

/// The most observations of an answer that are looked at (OUT2).
const OBSERVATIONS: usize = 20;
/// The most citations of an observation.
const CITATIONS: usize = 3;
/// The most characters of a claim.
const CLAIM: usize = 300;
/// The most characters of when it applies.
const APPLIES_WHEN: usize = 200;

/// Why something of an answer isn't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// There were too many before it.
    TooMany,
    /// It says nothing.
    Empty,
    /// It is too long.
    TooLong,
    /// It isn't one clean line (OUT13).
    BadText,
    /// It cites a message that wasn't sent.
    UnknownMessage,
    /// The quote is too short or too long.
    QuoteLength,
    /// The quote isn't there (OUT3).
    NotFound,
    /// The message is nothing but a "no" (OUT8).
    BareNo,
    /// The message is nothing but a yes, and nothing was asked.
    BareYes,
    /// The quote is there but for curly and straight quotation marks.
    OtherMarks,
    /// Nobody whose word counts for its kind said it (OUT6).
    Unsupported,
    /// The path isn't one, or no cited text names it.
    BadPath,
    /// Nothing is at the path.
    NothingThere,
    /// It holds a command that the user didn't type (OUT7).
    Command,
    /// It holds a secret (OUT10).
    Secret,
    /// It names a task that isn't in the part.
    UnknownTask,
    /// It answers a question nobody asked.
    UnknownQuestion,
    /// An earlier entry is about the same.
    Repeated,
    /// It names a memory that wasn't in front of the agent (OUT9).
    UnknownMemory,
    /// The words behind it are about another task.
    OtherTask,
    /// It rests on nothing.
    NoCitation,
}

impl Reason {
    /// The rule behind it, by its name in the spec.
    pub(super) const fn rule(self) -> &'static str {
        match self {
            Self::TooMany | Self::Empty | Self::TooLong | Self::QuoteLength => "D4.OUT2",
            Self::NotFound | Self::OtherMarks | Self::NoCitation => "D4.OUT3",
            Self::BareYes => "D4.OUT5",
            Self::Unsupported | Self::BadPath | Self::NothingThere => "D4.OUT6",
            Self::Command => "D4.OUT7",
            Self::BareNo => "D4.OUT8",
            Self::Secret => "D4.OUT10",
            Self::UnknownMessage | Self::UnknownTask | Self::UnknownQuestion | Self::Repeated => {
                "D4.OUT12"
            }
            Self::BadText => "D4.OUT13",
            Self::UnknownMemory | Self::OtherTask => "D4.R4",
        }
    }
}

/// Something of an answer that isn't kept.
#[derive(Debug, Clone, Copy)]
pub(super) enum Lost<'a> {
    /// An observation: what it said, or the path it named.
    Said(&'a str),
    /// The memory a task's trouble was put down to.
    Blamed(&'a str),
}

/// Where the words behind an observation stand (R1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Citation {
    /// The chat.
    #[serde(with = "text")]
    pub chat: ChatId,
    /// The task they were said in.
    pub task: Option<String>,
    /// The message's `seq`; for facts, that of the task's end.
    pub message: u64,
    /// The place of the span in its message, for the hash of a memory's evidence (D3 FM3); 0 for anything but the user's words.
    pub span: usize,
    /// When that message was sent, RFC 3339 in UTC; none when nobody wrote it down (D5 SO1).
    pub sent: Option<String>,
    /// Whose words they are.
    pub origin: Origin,
    /// The words around the quote.
    pub snippet: Excerpt,
    /// What the agent had asked or said right before (OUT5).
    pub question: Option<String>,
}

/// How an observation stands to a memory that the agent had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Related {
    /// The memory.
    #[serde(with = "text")]
    pub id: NodeId,
    /// How.
    pub relation: Relation,
}

/// One thing worth remembering, not yet debated (R1).
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a hint of its own for the debate"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    /// Its id, the same whenever the same answer is read again.
    pub id: String,
    /// The project it was seen in.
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
    /// The user stated a rule, as the model read it.
    pub standing_rule: bool,
    /// The user meant every project, as the model read it.
    pub everywhere: bool,
    /// The user corrected the agent, as the model read it.
    pub corrects_agent: bool,
    /// The memory it speaks of.
    pub memory: Option<Related>,
    /// Nothing the user typed of their own accord stands behind it.
    pub no_typed_support: bool,
    /// What it rests on.
    pub citations: Vec<Citation>,
}

impl Observation {
    /// Whether they differ in nothing but their ids (OUT12).
    fn is_same(&self, other: &Self) -> bool {
        let id = self.id.clone();
        *self
            == Self {
                id,
                ..other.clone()
            }
    }
}

/// The words behind a cause or an answer, without the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    /// The message's `seq`.
    pub message: u64,
    /// Whose words they are.
    pub origin: Origin,
    /// They are three words or more, and not only a yes or a no (R3).
    pub says_something: bool,
}

impl Heard {
    /// Whether the user typed them of their own accord.
    #[must_use]
    pub fn is_typed(self) -> bool {
        self.origin == Origin::Typed
    }

    /// Whether they are the user's words at all, an answer to the agent included.
    #[must_use]
    pub fn is_users(self) -> bool {
        matches!(self.origin, Origin::Typed | Origin::Reply)
    }
}

/// What the model says of a task that went badly (R3, R4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suspect {
    /// The task.
    pub task: String,
    /// Why; none when it blamed a memory that wasn't there.
    pub cause: Option<Cause>,
    /// The memory it blames.
    #[serde(with = "or_none")]
    pub memory: Option<NodeId>,
    /// The user said that work was wrong, as the model read it.
    pub said_wrong: bool,
    /// What it rests on.
    pub heard: Heard,
}

/// The answer to one of D2's questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answered {
    /// The task whose work the question was about.
    pub earlier: String,
    /// Whether the user's words say that it was wrong.
    pub corrects: bool,
    /// What it rests on.
    pub heard: Option<Heard>,
}

/// Why a short message counted as an answer; counted to see in the trial nights whether the rule is too wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Short {
    /// Its last paragraph asked nothing.
    AskedEarlier,
    /// Its text stands in an earlier task.
    EarlierTask,
}

/// What is kept of an answer, and only numbers of the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    /// The observations.
    pub observations: Vec<Observation>,
    /// The tasks that went badly.
    pub suspects: Vec<Suspect>,
    /// The answers.
    pub answers: Vec<Answered>,
    /// How many entries weren't kept, for each reason.
    pub dropped: BTreeMap<Reason, u32>,
    /// How many citations and memories were taken out of entries that were.
    pub trimmed: BTreeMap<Reason, u32>,
    /// How many of the part's messages are answers for no other reason than that they are short.
    pub short: BTreeMap<Short, u32>,
}

/// An id that may be missing.
mod or_none {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};
    use svapna_memory::NodeId;

    #[expect(clippy::ref_option, reason = "serde gives the field by reference")]
    pub(super) fn serialize<S: Serializer>(id: &Option<NodeId>, to: S) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => to.collect_str(id),
            None => to.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<NodeId>, D::Error> {
        let id = Option::<String>::deserialize(from)?;
        let parsed = id.map(|id| NodeId::parse(&id).ok_or_else(|| D::Error::custom("not an id")));
        parsed.transpose()
    }
}

/// Checks a model's `answer` to `input` against the records of `chat`. `values` are the secrets nothing may hold, `exists` is asked last whether a path is on the default branch, and `logic` is the version of the prompt and these rules.
/// # Errors
/// The answer isn't of the form that was asked for.
pub fn check(
    answer: &str,
    input: &Input,
    chat: &Chat,
    values: &RedactionValues,
    exists: &dyn Fn(&str) -> bool,
    logic: &str,
) -> Result<Checked, Unusable> {
    check_and_tell(answer, input, (chat, values), exists, logic, &|_, _| {})
}

/// As [`check`], and tells what isn't kept.
pub(super) fn check_and_tell(
    answer: &str,
    input: &Input,
    (chat, values): (&Chat, &RedactionValues),
    exists: &dyn Fn(&str) -> bool,
    logic: &str,
    tell: &dyn Fn(Lost<'_>, Reason),
) -> Result<Checked, Unusable> {
    let answer: answer::Answer = answer::parse(answer)?;
    let check = Check {
        input,
        chat,
        values,
        exists,
        later: None,
    };
    let mut kept = Checked {
        short: check.short(),
        ..Checked::default()
    };
    for (at, claimed) in answer.observations.into_iter().enumerate() {
        if at >= OBSERVATIONS {
            count(&mut kept.dropped, Reason::TooMany);
            continue;
        }
        let id = format!("{}:{}:{logic}:{at}", chat.id, input.part().start());
        let mut trimmed = Vec::new();
        let said = match &claimed.path {
            Some(path) if claimed.kind == Kind::Pointer => path.clone(),
            _ => claimed.claim.clone(),
        };
        match check.observation(id, claimed, &mut trimmed) {
            Ok(observation)
                if kept
                    .observations
                    .iter()
                    .any(|one| one.is_same(&observation)) =>
            {
                count(&mut kept.dropped, Reason::Repeated);
            }
            Ok(observation) => {
                kept.observations.push(observation);
                for reason in trimmed {
                    count(&mut kept.trimmed, reason);
                }
            }
            Err(reason) => {
                tell(Lost::Said(&said), reason);
                count(&mut kept.dropped, reason);
            }
        }
    }
    let mut seen = BTreeSet::new();
    for bad in answer.bad_tasks {
        let found = if seen.insert(bad.task.clone()) {
            check.suspect(&bad, &mut kept.trimmed)
        } else {
            Err(Reason::Repeated)
        };
        let blamed = bad.memory.as_deref().filter(|_| bad.cause == Cause::Memory);
        match found {
            Ok(suspect) => {
                if let Some(memory) = blamed.filter(|_| suspect.memory.is_none()) {
                    tell(Lost::Blamed(memory), Reason::UnknownMemory);
                }
                kept.suspects.push(suspect);
            }
            Err(reason) => {
                if let Some(memory) = blamed {
                    tell(Lost::Blamed(memory), reason);
                }
                count(&mut kept.dropped, reason);
            }
        }
    }
    let mut seen = BTreeSet::new();
    for answered in answer.answers {
        let found = if seen.insert(answered.question.clone()) {
            check.answer(&answered)
        } else {
            Err(Reason::Repeated)
        };
        match found {
            Ok(answered) => kept.answers.push(answered),
            Err(reason) => count(&mut kept.dropped, reason),
        }
    }
    tracing::info!(
        chat = %chat.id,
        from = input.part().start(),
        observations = kept.observations.len(),
        suspects = kept.suspects.len(),
        answers = kept.answers.len(),
        dropped = ?kept.dropped,
        trimmed = ?kept.trimmed,
        short = ?kept.short,
        "a part of a chat was read"
    );
    Ok(kept)
}

/// What caused `task` to go wrong, from an answer to the text of [`Reading::render_with`](super::render::Reading::render_with) with the same `later`; none when it can't be used or blames a memory that wasn't there (R5).
#[must_use]
pub fn check_blame(
    answer: &str,
    input: &Input,
    chat: &Chat,
    task: &Task,
    later: Option<u64>,
) -> Option<Blame> {
    let answered: answer::Blamed = answer::parse(answer).ok()?;
    let values = RedactionValues::new(Vec::new());
    let check = Check {
        input,
        chat,
        values: &values,
        exists: &|_| false,
        later,
    };
    let heard = heard(&check.cite(&answered.citation).ok()?);
    let memory = answered.memory.as_deref();
    let node = check.blamed((answered.cause, memory), task, heard).ok()?;
    Some(Blame {
        cause: answered.cause,
        node,
    })
}

fn count<K: Ord>(counts: &mut BTreeMap<K, u32>, key: K) {
    *counts.entry(key).or_default() += 1;
}

struct Check<'a> {
    input: &'a Input,
    chat: &'a Chat,
    values: &'a RedactionValues,
    exists: &'a dyn Fn(&str) -> bool,
    /// The message that a blame call's text ends with.
    later: Option<u64>,
}

/// Whose words a block holds.
struct Source<'a> {
    seq: u64,
    span: usize,
    origin: Origin,
    /// The whole text, as stored.
    text: &'a str,
    question: Option<&'a str>,
    /// Whether a value was hidden in the text, or in the agent's text that the question is from.
    hides: bool,
}

/// A quote that is where it should be.
struct Found<'a> {
    seq: u64,
    span: usize,
    origin: Origin,
    /// The whole text it stands in, as stored.
    text: &'a str,
    place: Range<usize>,
    sent: &'a [Range<usize>],
    question: Option<&'a str>,
    hides: bool,
}

impl<'a> Check<'a> {
    fn observation(
        &self,
        id: String,
        claimed: Claimed,
        trimmed: &mut Vec<Reason>,
    ) -> Result<Observation, Reason> {
        let is_pointer = claimed.kind == Kind::Pointer;
        let claim = (!is_pointer).then_some(claimed.claim);
        if let Some(claim) = &claim {
            if claim.trim().is_empty() {
                return Err(Reason::Empty);
            }
            is_line(claim, CLAIM)?;
        }
        is_line(&claimed.applies_when, APPLIES_WHEN)?;
        let found = self.citations(&claimed.citations, trimmed)?;
        let said_by = |origins: &[Origin]| found.iter().any(|one| origins.contains(&one.origin));
        let is_supported = match claimed.kind {
            Kind::Preference => said_by(&[Origin::Typed, Origin::Reply]),
            Kind::Behavior | Kind::Convention => said_by(&[Origin::Typed]),
            Kind::AiFailure => said_by(&[Origin::Typed, Origin::Fact]),
            Kind::Pointer => true,
        };
        if !is_supported {
            return Err(Reason::Unsupported);
        }
        let path = if is_pointer {
            Some(named_path(claimed.path.as_deref(), &found)?)
        } else {
            None
        };
        let is_typed = said_by(&[Origin::Typed]);
        let applies_when = match &path {
            Some(path) if !is_typed || reads_as_rule(&claimed.applies_when, Advice::Hint) => {
                format!("looking for {path}")
            }
            _ => claimed.applies_when,
        };
        for text in claim.iter().chain([&applies_when]) {
            if !may_be_run(text, path.as_deref(), &found) {
                return Err(Reason::Command);
            }
        }
        let memory = claimed.memory.and_then(|memory| {
            let related = self.related(&memory, &found);
            if related.is_none() {
                trimmed.push(Reason::UnknownMemory);
            }
            related
        });
        let mut all: Vec<&str> = vec![&applies_when];
        all.extend(claim.as_deref());
        all.extend(path.as_deref());
        for one in &found {
            all.push(one.text);
            all.extend(one.question);
        }
        let is_clean = |text: &&str| self.values.names_in(text).is_empty();
        if found.iter().any(|one| one.hides) || !all.iter().all(is_clean) {
            return Err(Reason::Secret);
        }
        if path.as_ref().is_some_and(|path| !(self.exists)(path)) {
            return Err(Reason::NothingThere);
        }
        Ok(Observation {
            id,
            project: self.chat.project.clone(),
            kind: claimed.kind,
            claim,
            path,
            applies_when,
            standing_rule: is_typed && claimed.standing_rule,
            everywhere: is_typed && claimed.everywhere && !self.names_one_project(&found),
            corrects_agent: is_typed && claimed.corrects_agent,
            memory,
            no_typed_support: !is_typed,
            citations: found.iter().map(|one| self.citation(one)).collect(),
        })
    }

    /// Those that hold; the first reason when none does.
    fn citations(
        &self,
        cited: &[Cited],
        trimmed: &mut Vec<Reason>,
    ) -> Result<Vec<Found<'a>>, Reason> {
        let mut found = Vec::new();
        for (at, one) in cited.iter().enumerate() {
            let checked = if at < CITATIONS {
                self.cite(one)
            } else {
                Err(Reason::TooMany)
            };
            match checked {
                Ok(one) => found.push(one),
                Err(reason) => trimmed.push(reason),
            }
        }
        if found.is_empty() {
            return Err(trimmed.first().copied().unwrap_or(Reason::NoCitation));
        }
        Ok(found)
    }

    /// OUT3 to OUT5 and OUT8 for one citation.
    fn cite(&self, cited: &Cited) -> Result<Found<'a>, Reason> {
        let block = self.input.blocks.get(&cited.message);
        let block = block.ok_or(Reason::UnknownMessage)?;
        let source = self.source(&block.stands)?;
        let (text, sent) = (source.text, &block.sent);
        if !quote::has_length(&cited.quote, text) {
            return Err(Reason::QuoteLength);
        }
        let Some(place) = quote::find(text, sent, &cited.quote) else {
            return Err(if quote::differs_in_marks(text, sent, &cited.quote) {
                Reason::OtherMarks
            } else {
                Reason::NotFound
            });
        };
        Ok(Found {
            seq: source.seq,
            span: source.span,
            origin: source.origin,
            text,
            place,
            sent,
            question: source.question,
            hides: source.hides,
        })
    }

    /// Whose words a block holds, from the stored records alone (OUT4).
    fn source(&self, stands: &'a Stands) -> Result<Source<'a>, Reason> {
        let source = |seq, origin, text, hides| Source {
            seq,
            span: 0,
            origin,
            text,
            question: None,
            hides,
        };
        let (at, span) = match stands {
            Stands::Facts { task, line } => {
                let end = self.chat.tasks[*task].last.unwrap_or_default();
                return Ok(source(end, Origin::Fact, line, false));
            }
            Stands::Agent(message) => (*message, 0),
            Stands::Span { message, span } => (*message, *span),
        };
        let hides = self.input.hidden.contains(&(at, span));
        let message = &self.chat.messages[at];
        let spans = match &message.said {
            Said::Agent(text) => return Ok(source(message.seq, Origin::Agent, text, hides)),
            Said::User(spans) => spans,
        };
        let own = &spans[span];
        if !own.typed {
            return Ok(Source {
                span,
                ..source(message.seq, Origin::Pasted, &own.text, hides)
            });
        }
        let typed = spans.iter().filter(|span| span.typed);
        let typed: Vec<&str> = typed.map(|span| &*span.text).collect();
        if reply::is_bare_no(&typed) {
            return Err(Reason::BareNo);
        }
        let before = self.chat.agent_before(message.seq);
        let agent = before.map(|(_, text)| text);
        if agent.is_none() && reply::is_bare_yes(&typed) {
            return Err(Reason::BareYes);
        }
        let origin = if reply::is_reply(&typed, agent) {
            Origin::Reply
        } else {
            Origin::Typed
        };
        let question = reply::question(&typed, agent);
        let is_hidden = |(agent, _)| self.input.hidden.contains(&(agent, 0));
        Ok(Source {
            span,
            question,
            hides: hides || (question.is_some() && before.is_some_and(is_hidden)),
            ..source(message.seq, origin, &own.text, hides)
        })
    }

    /// The answers of the part that are answers only because they are short.
    fn short(&self) -> BTreeMap<Short, u32> {
        let mut counts = BTreeMap::new();
        let part = self.input.part();
        let messages = self.chat.messages.iter();
        for message in messages.filter(|message| part.contains(&message.seq)) {
            let (Said::User(spans), Some((agent, text))) =
                (&message.said, self.chat.agent_before(message.seq))
            else {
                continue;
            };
            let typed = spans.iter().filter(|span| span.typed);
            let typed: Vec<&str> = typed.map(|span| &*span.text).collect();
            let Some(at_the_end) = reply::is_only_short(&typed, text) else {
                continue;
            };
            let own = self.chat.task_at(message.seq);
            let is_earlier = own.is_some_and(|own| self.chat.messages[agent].seq < own.first);
            for (key, is_so) in [
                (Short::AskedEarlier, !at_the_end),
                (Short::EarlierTask, is_earlier),
            ] {
                if is_so {
                    count(&mut counts, key);
                }
            }
        }
        counts
    }

    /// Whether the user speaks of one project only anywhere in a message that is cited, which then never stands for all of them (D5 US1).
    fn names_one_project(&self, found: &[Found<'_>]) -> bool {
        let messages = self.chat.messages.iter();
        let mut cited = messages.filter(|message| {
            let mut typed = found.iter().filter(|one| one.origin == Origin::Typed);
            typed.any(|one| one.seq == message.seq)
        });
        cited.any(|message| match &message.said {
            Said::User(spans) => {
                let mut typed = spans.iter().filter(|span| span.typed);
                typed.any(|span| is_about_one_project(&span.text))
            }
            Said::Agent(_) => false,
        })
    }

    fn citation(&self, found: &Found<'_>) -> Citation {
        let is_typed = matches!(found.origin, Origin::Typed | Origin::Reply);
        let part = if is_typed {
            0..found.text.len()
        } else {
            let holds = |part: &&Range<usize>| {
                part.start <= found.place.start && found.place.end <= part.end
            };
            let part = found.sent.iter().find(holds);
            part.unwrap_or(&found.place).clone()
        };
        let place = found.place.start - part.start..found.place.end - part.start;
        let task = self.chat.task_at(found.seq);
        let mut messages = self.chat.messages.iter();
        let message = messages.rfind(|message| message.seq <= found.seq);
        Citation {
            chat: self.chat.id.clone(),
            task: task.map(|task| task.id.clone()),
            message: found.seq,
            span: found.span,
            sent: message.and_then(|message| message.at).map(rfc3339_utc),
            origin: found.origin,
            snippet: quote::snippet(&found.text[part], &place),
            question: found.question.map(reply::cut_question),
        }
    }

    /// The memory, if it was sent; `missed` only when a task that the words are about was shown it and didn't open it (OUT9).
    fn related(&self, memory: &answer::Related, found: &[Found<'_>]) -> Option<Related> {
        let id = self.sent_memory(&memory.id)?;
        let is_cited = |task: &Task| {
            let mut all = found.iter();
            all.any(|one| self.is_about(task, one.origin, one.seq))
        };
        let missed =
            |task: &Task| task.shown.contains(&id) && !task.opened.contains(&id) && is_cited(task);
        let fits = memory.relation != Relation::Missed
            || tasks_in(self.chat, self.input.part()).any(missed);
        fits.then_some(Related {
            id,
            relation: memory.relation,
        })
    }

    /// Whether cited words are about the work of `task`; a facts line is about its own alone.
    fn is_about(&self, task: &Task, origin: Origin, seq: u64) -> bool {
        match origin {
            Origin::Fact => task.last == Some(seq),
            _ => self.later == Some(seq) || self.chat.is_about(task, seq),
        }
    }

    fn sent_memory(&self, id: &str) -> Option<NodeId> {
        let id = NodeId::parse(id)?;
        self.input.memories.contains(&id).then_some(id)
    }

    fn suspect(
        &self,
        bad: &BadTask,
        trimmed: &mut BTreeMap<Reason, u32>,
    ) -> Result<Suspect, Reason> {
        let block = self.input.blocks.get(&bad.task);
        let Some(Stands::Facts { task, .. }) = block.map(|block| &block.stands) else {
            return Err(Reason::UnknownTask);
        };
        let task = &self.chat.tasks[*task];
        let heard = heard(&self.cite(&bad.citation)?);
        let (cause, memory) = match self.blamed((bad.cause, bad.memory.as_deref()), task, heard) {
            Ok(memory) => (Some(bad.cause), memory),
            Err(reason) if bad.user_said_wrong => {
                count(trimmed, reason);
                (None, None)
            }
            Err(reason) => return Err(reason),
        };
        Ok(Suspect {
            task: task.id.clone(),
            cause,
            memory,
            said_wrong: bad.user_said_wrong,
            heard,
        })
    }

    /// The memory a cause blames, none for another cause; the words must be about that task (R4).
    fn blamed(
        &self,
        (cause, memory): (Cause, Option<&str>),
        task: &Task,
        heard: Heard,
    ) -> Result<Option<NodeId>, Reason> {
        if !self.is_about(task, heard.origin, heard.message) {
            return Err(Reason::OtherTask);
        }
        if cause != Cause::Memory {
            return Ok(None);
        }
        let id = memory.and_then(|id| self.sent_memory(id));
        let id = id.filter(|id| {
            matches!(heard.origin, Origin::Typed | Origin::Fact)
                && task.memories().any(|own| own == id)
        });
        id.map(Some).ok_or(Reason::UnknownMemory)
    }

    fn answer(&self, answered: &answer::Answered) -> Result<Answered, Reason> {
        let question = self.input.questions.get(&answered.question);
        let question = question.ok_or(Reason::UnknownQuestion)?;
        let found = answered.citation.as_ref().map(|cited| self.cite(cited));
        let found = found.transpose()?;
        if answered.corrects && found.is_none() {
            return Err(Reason::NoCitation);
        }
        Ok(Answered {
            earlier: question.earlier.clone(),
            corrects: answered.corrects,
            heard: found.as_ref().map(heard),
        })
    }
}

fn heard(found: &Found<'_>) -> Heard {
    Heard {
        message: found.seq,
        origin: found.origin,
        says_something: reply::says_something(found.text),
    }
}

/// OUT2 and OUT13 for a text of one line.
fn is_line(text: &str, most: usize) -> Result<(), Reason> {
    if text.chars().count() > most {
        return Err(Reason::TooLong);
    }
    check_text(text, TextKind::Line).map_err(|_| Reason::BadText)
}

/// The place a pointer names, if a cited message names it too.
fn named_path(path: Option<&str>, found: &[Found<'_>]) -> Result<String, Reason> {
    let path = path.filter(|path| check_text(path, TextKind::Line).is_ok());
    let path = path.and_then(paths::clean).ok_or(Reason::BadPath)?;
    let names =
        |one: &Found<'_>| one.origin != Origin::Fact && paths::stands_in(&path, one.text, one.sent);
    if found.iter().any(names) {
        Ok(path)
    } else {
        Err(Reason::BadPath)
    }
}

/// Whether every command in the text is one the user typed, or the pointer's own path (OUT7).
fn may_be_run(text: &str, path: Option<&str>, found: &[Found<'_>]) -> bool {
    let is_typed = |command: &str| {
        let typed = found.iter().filter(|one| one.origin == Origin::Typed);
        typed.into_iter().any(|one| stands_in(command, one.text))
    };
    let is_path = |command: &str| path.is_some() && paths::clean(command).as_deref() == path;
    !signs_outside(text)
        && ticked(text).is_some_and(|commands| {
            let mut commands = commands.into_iter();
            commands.all(|command| is_path(command) || is_typed(command))
        })
}
