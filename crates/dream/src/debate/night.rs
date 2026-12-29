//! One night's debates, one after another (V2.5 D5 DB5 to DB8, AF).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};
use svapna_memory::{Date, NodeId, RedactionValues, Scope};
use svapna_provider::{Message, Part, Role as Says};
use svapna_store::{ChatId, Clock, ProjectId, parse_rfc3339};

use super::answer::{Advocated, Doubted, Judged, Kept, Speaker, keep};
use super::case::{Case, Facing, Given, Rejected, texts};
use super::prompt::{LOGIC, THINKING, form, instructions, request};
use super::text::holds_secret;
use super::verdict::{Came, Judging, Outcome, decide_and_tell};
use crate::DreamError;
use crate::budget::Phase;
use crate::caller::{Ask, Asked, Caller, Reply, Role, Stop};
use crate::change::Left;
use crate::grouping::{Candidate, Library, Night, Standing, Texts, hex, is_debatable};
use crate::labels::day_of;
use crate::numbers::{ANSWER_TOKENS, BYTES_A_TOKEN, MOST, NIGHTS};
use crate::reading::WHOLE;
use crate::run::Trace;
use crate::state::{Days, State};
use crate::told::Noticed;

/// The verdict and the reason of a candidate that a check of code ended (AF3, DB7).
const FAILED: &str = "failedCheck";

/// What the debates work with.
#[derive(Clone, Copy)]
pub struct Debating<'a> {
    /// The calendar.
    pub clock: &'a (dyn Clock + 'a),
    /// The day on which the run's night began.
    pub day: &'a Date,
    /// What dreams remember.
    pub state: &'a State,
    /// The days each project was worked on, tonight's included.
    pub days: &'a BTreeMap<ProjectId, Days>,
    /// Memory as it is now.
    pub library: &'a Library,
    /// A live memory's texts as they are now; none for one that is gone or can't be read.
    pub texts: &'a (dyn Fn(&Scope, &NodeId) -> Option<Texts> + Send + Sync),
    /// A project's name.
    pub name: &'a (dyn Fn(&ProjectId) -> String + Send + Sync),
    /// The values that may go nowhere.
    pub values: &'a RedactionValues,
    /// The candidates that another project says too, which are worth a debate for that (US2).
    pub paired: &'a BTreeSet<NodeId>,
}

/// Which of them are debated (DB5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Those the user asked svapna to remember.
    Asked,
    /// The others.
    Rest,
}

/// What a night's debates lead to; the candidates themselves are in the grouping's night.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Debated {
    /// What came of each candidate that got a verdict.
    pub outcomes: BTreeMap<NodeId, Outcome>,
    /// Those refused after three nights without one, and those with a secret (DB7).
    pub given_up: BTreeSet<NodeId>,
    /// How many were held.
    held: usize,
}

/// What came of one debate.
enum Ended {
    /// The validator's answer led to this.
    Judged(Outcome),
    /// A role gave no good answer (DB7).
    Failed,
    /// An answer's memory, or the case itself, held a secret (DB6).
    Secret,
    /// Nothing more tonight, as far as this step goes.
    Later(Option<Stop>),
}

impl Debating<'_> {
    /// Debates those that may be stored after the best verdict, and writes what came of it into `night`; with why it ended early, if it did.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn debate(
        &self,
        caller: &mut Caller<'_>,
        night: &mut Night,
    ) -> Result<(Debated, Option<Stop>), DreamError> {
        let mut debated = Debated::default();
        for turn in [Turn::Asked, Turn::Rest] {
            let (is_over, stop) = self.debate_some(caller, night, turn, &mut debated).await?;
            if is_over {
                return Ok((debated, stop));
            }
        }
        Ok((debated, None))
    }

    /// One turn, which adds to `debated`; with whether nothing more is debated tonight, and why.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn debate_some(
        &self,
        caller: &mut Caller<'_>,
        night: &mut Night,
        turn: Turn,
        debated: &mut Debated,
    ) -> Result<(bool, Option<Stop>), DreamError> {
        let grouped = &mut night.grouped;
        for conflict in &grouped.conflicts {
            if let Some(candidate) = grouped.candidates.get_mut(&conflict.candidate) {
                candidate.contradicts.insert(conflict.memory.to_string());
            }
        }
        let is_asked = turn == Turn::Asked;
        let ready = self.ready(night).into_iter();
        for mut candidate in ready.filter(|one| one.item.is_some() == is_asked) {
            if debated.held == MOST {
                return Ok((true, None));
            }
            debated.held += 1;
            let ended = match self.one(caller, &candidate).await? {
                Ended::Later(stop) => return Ok((true, stop)),
                ended => ended,
            };
            let hides = matches!(&ended, Ended::Judged(outcome) if outcome.hides);
            self.settle(caller, &mut candidate, ended, debated)?;
            if candidate.state == Standing::Refused {
                candidate.item = None;
                night.let_go(self.state, &candidate, Left::DebateRejected);
            } else if hides {
                night.hide(self.state, &candidate);
            }
            let id = candidate.id.clone();
            night.grouped.candidates.insert(id, candidate);
        }
        Ok((false, None))
    }

    /// Those worth a debate, in their order (DB5).
    fn ready(&self, night: &Night) -> Vec<Candidate> {
        let grouped = &night.grouped;
        let is_changed =
            |id: &NodeId| grouped.candidates.contains_key(id) || grouped.gone.contains_key(id);
        let kept = self.state.candidates.values().flatten();
        let kept = kept.filter(|(id, _)| !is_changed(id));
        let kept = kept.filter_map(|(id, item)| Candidate::read(id, item));
        let none = Days::default();
        let mut ready: Vec<Candidate> = kept
            .chain(grouped.candidates.values().cloned())
            .filter(|one| {
                let days = self.days.get(&one.project).unwrap_or(&none);
                is_debatable(one, &days.0, self.paired.contains(&one.id))
            })
            .collect();
        ready.sort_by_cached_key(|one| {
            let waits = one.item.is_some();
            let (sources, made) = if waits {
                (0, String::new())
            } else {
                (one.counted().count(), one.made.clone())
            };
            (
                !waits,
                Reverse(sources),
                made,
                one.first(),
                one.id.to_string(),
            )
        });
        ready
    }

    /// The live memories it speaks against, as far as they can be read (CF1).
    fn facing(&self, candidate: &Candidate) -> Vec<Facing> {
        let learned = self.library.learned.iter().filter(|one| !one.benched);
        let own = learned.filter(|one| match &one.scope {
            Scope::User => true,
            Scope::Project(project) => *project == candidate.project,
        });
        let own = own.filter(|one| candidate.contradicts.contains(&one.id.to_string()));
        let facing = own.filter_map(|one| {
            Some(Facing {
                id: one.id.clone(),
                is_users: matches!(one.scope, Scope::User),
                texts: (self.texts)(&one.scope, &one.id)?,
            })
        });
        facing.collect()
    }

    /// What the user rejected before, a memory or a candidate.
    fn rejected(&self, candidate: &Candidate) -> Option<Rejected> {
        let before = candidate.rejected_before.as_ref()?;
        let stone = self.library.rejected.iter().find(|one| one.id == before.id);
        let text = if let Some(stone) = stone {
            format!("{}: {}", stone.title, stone.summary)
        } else {
            let mut items = self.state.candidates.values();
            let item = items.find_map(|items| items.get(&before.id))?;
            crate::grouping::Rejected::read(&before.id, item)?.claim
        };
        let day = parse_rfc3339(&before.at).and_then(|at| day_of(self.clock, at))?;
        Some(Rejected { text, day })
    }

    async fn one(
        &self,
        caller: &mut Caller<'_>,
        candidate: &Candidate,
    ) -> Result<Ended, DreamError> {
        let facing = self.facing(candidate);
        let rejected = self.rejected(candidate);
        let name = (self.name)(&candidate.project);
        let given = Given {
            candidate,
            project: &name,
            facing: &facing,
            rejected: rejected.as_ref(),
        };
        if holds_secret(texts(&given), self.values) {
            return Ok(Ended::Secret);
        }
        let case = Case::of(&given);
        let none = Days::default();
        let debate = Debate {
            chats: candidate.chats(),
            name: key(candidate, case.text()),
            judging: Judging {
                candidate,
                case: &case,
                days: &self.days.get(&candidate.project).unwrap_or(&none).0,
                values: self.values,
            },
        };
        if !debate.has_room(caller)? {
            return Ok(Ended::Later(None));
        }
        debate.hold(caller).await
    }

    /// Writes what came of a debate into its candidate.
    fn settle(
        &self,
        caller: &Caller<'_>,
        candidate: &mut Candidate,
        ended: Ended,
        debated: &mut Debated,
    ) -> Result<(), DreamError> {
        let came = match &ended {
            Ended::Later(_) => return Ok(()),
            Ended::Failed if candidate.failed_on(self.day) < NIGHTS => return Ok(()),
            Ended::Failed | Ended::Secret => &Came::Failed,
            Ended::Judged(outcome) => &outcome.came,
        };
        let (verdict, reason) = words(came, candidate.again);
        candidate.close(self.day, came, (verdict, reason));
        let key = format!("v:{}", candidate.id);
        if caller.run().stored(Trace::Debates, &key)?.is_none() {
            let word = |name: &str, word: &str| (name.to_owned(), Value::from(word));
            let fields = Map::from_iter([word("verdict", verdict), word("reason", reason)]);
            let chats = candidate.chats();
            let run = caller.run();
            run.append(Trace::Debates, &key, &chats, fields)?;
        }
        let id = candidate.id.clone();
        if let Ended::Judged(outcome) = ended {
            debated.outcomes.insert(id, outcome);
        } else {
            debated.given_up.insert(id);
        }
        Ok(())
    }
}

/// The verdict and the reason as they are stored; a text gets another try only once.
const fn words(came: &Came, again: bool) -> (&'static str, &'static str) {
    match came {
        Came::Ready(_) | Came::Short(_) => ("accept", "none"),
        Came::NotYet(reason) => ("notYet", reason.as_str()),
        Came::Rejected(reason) => ("reject", reason.as_str()),
        Came::Again if !again => ("retry", FAILED),
        Came::Again | Came::Failed => (FAILED, FAILED),
    }
}

/// What a line of a debate says for the user to read.
pub(crate) enum Line {
    /// How it ended: the verdict's word and the reason's.
    Ended(String, String),
    /// The text it was about, and why it should be kept.
    For(Advocated),
    /// Why it shouldn't.
    Against(String),
}

/// What an answer in the trace of the debates says, and about which candidate; none for any other line.
pub(crate) fn read_line(key: &str, fields: &Map<String, Value>) -> Option<(NodeId, Line)> {
    let mut parts = key.split(':');
    let what = parts.next()?;
    let id = NodeId::parse(parts.next()?)?;
    let line = match (what, parts.nth(1)) {
        ("v", None) => {
            let word = |name: &str| fields.get(name)?.as_str().map(str::to_owned);
            Line::Ended(word("verdict")?, word("reason")?)
        }
        ("d", Some(speaker)) if speaker == Speaker::Advocate.as_str() => {
            match Kept::read(fields)? {
                Kept::Answer(answer) => Line::For(answer),
                Kept::Secret => return None,
            }
        }
        ("d", Some(speaker)) if speaker == Speaker::Skeptic.as_str() => match Kept::read(fields)? {
            Kept::Answer(Doubted { argument }) => Line::Against(argument),
            Kept::Secret => return None,
        },
        _ => return None,
    };
    Some((id, line))
}

/// The part of a key that names the candidate and its case; a second try at a text doesn't find the first one's answers.
fn key(candidate: &Candidate, case: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(instructions());
    hash.update([u8::from(candidate.again)]);
    hash.update(case);
    format!("d:{}:{}", candidate.id, hex(&hash.finalize()[..16]))
}

/// One candidate's three calls.
struct Debate<'a> {
    judging: Judging<'a>,
    chats: Vec<ChatId>,
    name: String,
}

impl Debate<'_> {
    fn key(&self, speaker: Speaker) -> String {
        format!("{}:{}:{LOGIC}", self.name, speaker.as_str())
    }

    /// Whether the budget has room for every call that isn't answered yet (DB5).
    fn has_room(&self, caller: &mut Caller<'_>) -> Result<bool, DreamError> {
        if caller.over().is_some() {
            return Ok(true);
        }
        let mut due = Vec::new();
        for (speaker, size) in Speaker::ALL.into_iter().zip(reserves(self.judging.case)) {
            let key = self.key(speaker);
            if caller.run().stored(Trace::Debates, &key)?.is_none() {
                due.push(size);
            }
        }
        caller.fits(Phase::Debate, &due)
    }

    /// The three calls, each once the one before it is stored (DB1).
    async fn hold(&self, caller: &mut Caller<'_>) -> Result<Ended, DreamError> {
        let kept = match self.ask(caller, Speaker::Advocate, None, None).await? {
            Ok(kept) => kept,
            Err(ended) => return Ok(ended),
        };
        let advocated: Advocated = match Kept::read(&kept) {
            Some(Kept::Answer(answer)) => answer,
            Some(Kept::Secret) => return Ok(Ended::Secret),
            None => return Ok(Ended::Failed),
        };
        let own = Some(&advocated);
        let kept = match self.ask(caller, Speaker::Skeptic, own, None).await? {
            Ok(kept) => kept,
            Err(ended) => return Ok(ended),
        };
        // Without the skeptic there is no verdict (DB8).
        let Some(Kept::Answer(Doubted { argument })) = Kept::read(&kept) else {
            return Ok(Ended::Failed);
        };
        let doubt = Some(&*argument);
        let kept = match self.ask(caller, Speaker::Validator, own, doubt).await? {
            Ok(kept) => kept,
            Err(ended) => return Ok(ended),
        };
        let judged: Judged = match Kept::read(&kept) {
            Some(Kept::Answer(answer)) => answer,
            Some(Kept::Secret) => return Ok(Ended::Secret),
            None => return Ok(Ended::Failed),
        };
        let teller = caller.teller();
        let id = &self.judging.candidate.id;
        let tell = |rule| {
            teller.tell(|| Noticed::NotLet {
                candidate: id.clone(),
                rule,
            });
        };
        let outcome = decide_and_tell(&self.judging, &advocated.memory, &judged, &tell);
        Ok(Ended::Judged(outcome))
    }

    /// One role's answer, asked for once more when it is bad (DB7), or how the debate ends without it.
    async fn ask(
        &self,
        caller: &mut Caller<'_>,
        speaker: Speaker,
        advocated: Option<&Advocated>,
        doubted: Option<&str>,
    ) -> Result<Result<Map<String, Value>, Ended>, DreamError> {
        let case = self.judging.case;
        let part = |text: String| Part::Text {
            text,
            provider: None,
        };
        let own = request(speaker, advocated, doubted);
        let messages = [Message {
            role: Says::User,
            parts: vec![part(case.text().to_owned()), part(own)],
        }];
        let ask = Ask {
            role: match speaker {
                Speaker::Advocate | Speaker::Validator => Role::Dream,
                Speaker::Skeptic => Role::Skeptic,
            },
            phase: Phase::Debate,
            trace: Trace::Debates,
            key: &self.key(speaker),
            chats: &self.chats,
            system: instructions(),
            messages: &messages,
            thinking: Some(THINKING),
            output_limit: ANSWER_TOKENS,
            schema: Some(form(speaker)),
        };
        // Two bad answers before a restart count as they would without it.
        let bad = format!("b:{}", ask.key);
        if caller.run().stored(Trace::Debates, &bad)?.is_some() {
            return Ok(Err(Ended::Failed));
        }
        let values = self.judging.values;
        let given = advocated.map(|own| &own.memory);
        let mut is_second = false;
        loop {
            let keep = |reply: &Reply| {
                let is_whole = reply.finish == WHOLE;
                is_whole.then(|| keep(speaker, &reply.text, given, case, values))?
            };
            match caller.ask(&ask, &keep).await? {
                Asked::Good(kept) => return Ok(Ok(kept)),
                Asked::Stop(stop) => return Ok(Err(Ended::Later(Some(stop)))),
                Asked::Bad if !is_second => is_second = true,
                Asked::Bad | Asked::Failed => {
                    let run = caller.run();
                    run.append(Trace::Debates, &bad, &self.chats, Map::new())?;
                    return Ok(Err(Ended::Failed));
                }
            }
        }
    }
}

/// What the three calls of a case set aside at most, in the order they are made; what the roles before one wrote counts as a whole answer each.
#[must_use]
pub fn reserves(case: &Case<'_>) -> [u64; 3] {
    let mut before = 0;
    Speaker::ALL.map(|speaker| {
        let own = request(speaker, None, None);
        let bytes = instructions().len() + case.text().len() + own.len() + form(speaker).len();
        let input = u64::try_from(bytes / BYTES_A_TOKEN).unwrap_or(u64::MAX);
        let answer = u64::from(ANSWER_TOKENS);
        let whole = input.saturating_add(answer).saturating_add(before);
        before += answer;
        whole
    })
}
