//! A model in the test process that answers by a table and keeps every request.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::clock::BoxFuture;

use crate::judge;
use crate::matching::LED;
use crate::recording::{Answer, Used};
use crate::tongue::{Tongue, is_count};
use crate::wire;

/// What the stub says each call used.
pub const INPUT: u64 = 1_000;
pub const OUTPUT: u64 = 500;

/// Whose words are cited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Typed,
    Pasted,
    Agent,
    Facts,
    /// Something that was never sent.
    Unsent,
}

impl Who {
    const fn header(self) -> &'static str {
        match self {
            Self::Typed => "typed by the user",
            Self::Pasted => "pasted by the user",
            Self::Agent => "the agent",
            Self::Facts => "facts from svapna",
            Self::Unsent => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cite {
    pub who: Who,
    /// Words that the request holds, so that one passage in two chats is told apart.
    pub within: String,
    /// The first line of the cited text.
    pub line: String,
    pub quote: String,
}

/// What the stub claims of its own accord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// Both readings call it a standing rule.
    Rule,
    /// Stage A says that it holds everywhere.
    Everywhere,
    /// The debate wants it for every project.
    Wide,
}

/// One thing that the stub learns, wherever its words turn up.
#[derive(Debug, Clone)]
pub struct Take {
    pub kind: String,
    pub claim: String,
    pub path: Option<String>,
    pub applies: String,
    pub cites: Vec<Cite>,
    pub hints: Vec<Hint>,
    /// The looks in which it is seen, from 1; none for all.
    pub looks: Vec<u32>,
    /// The memory it blames, in place of learning anything.
    pub blames: Option<String>,
    /// The user's own words in a box or a `/remember`.
    pub own: Option<String>,
}

impl Take {
    pub fn new(kind: &str, claim: &str, cites: Vec<Cite>) -> Self {
        Self {
            kind: kind.to_owned(),
            claim: claim.to_owned(),
            path: None,
            applies: "When it matters.".to_owned(),
            cites,
            hints: vec![Hint::Rule],
            looks: Vec::new(),
            blames: None,
            own: None,
        }
    }

    pub fn hints(mut self, hints: &[Hint]) -> Self {
        self.hints = hints.to_vec();
        self
    }

    pub fn looks(mut self, looks: &[u32]) -> Self {
        self.looks = looks.to_vec();
        self
    }

    fn is(&self, hint: Hint) -> bool {
        self.hints.contains(&hint)
    }

    /// Whether a line of a later question is about it.
    fn is_said_by(&self, text: &str) -> bool {
        let is_own = |own: &String| text.contains(own.as_str()) || own.contains(text);
        let is_place = |path: &String| text.contains(path.as_str());
        !text.is_empty()
            && (self.claim == text
                || format!("{}: {}", title(&self.claim), self.claim) == text
                || self.own.as_ref().is_some_and(is_own)
                || self.path.as_ref().is_some_and(is_place))
    }
}

/// At most 80 characters of a claim, and no half of a pair of backticks.
pub fn title(claim: &str) -> String {
    let mut title = String::new();
    for word in claim.trim_end_matches('.').split(' ') {
        if title.chars().count() + word.chars().count() + 1 > 80 {
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    if title.matches('`').count() % 2 == 1 {
        let at = title.rfind('`').unwrap_or(title.len());
        title.truncate(at);
    }
    title.trim_end().to_owned()
}

/// Sentences that say the same, in groups; a sentence in none of them is one that no case foresaw.
#[derive(Debug, Clone, Default)]
pub struct Sense(pub Vec<Vec<String>>);

impl Sense {
    pub fn of(groups: &[&[&str]]) -> Self {
        let own = |group: &&[&str]| group.iter().map(|one| (*one).to_owned()).collect();
        Self(groups.iter().map(own).collect())
    }

    pub fn same(&self, one: &str, other: &str) -> Option<bool> {
        let find = |text: &str| {
            let has = |group: &Vec<String>| group.iter().any(|own| own == text);
            self.0.iter().any(has).then_some(())
        };
        find(one)?;
        find(other)?;
        let both = |group: &Vec<String>| {
            group.iter().any(|own| own == one) && group.iter().any(|own| own == other)
        };
        Some(self.0.iter().any(both))
    }
}

/// How the judge answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judges {
    Rightly,
    AlwaysSame,
    AlwaysDifferent,
    /// Wrong on this control pair, from 1.
    WrongOn(usize),
    /// This many answers can't be read, then all are right.
    Unreadable(u32),
}

/// How a question ends without a whole answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broken {
    /// Refused with 503.
    Full,
    /// Its stream has no end.
    Cut,
    /// No connection.
    Nothing,
}

/// What goes wrong on purpose.
#[derive(Debug, Clone, Default)]
pub struct Faults {
    /// These reads of those that hold the words, counted from 0, get an answer that isn't JSON.
    pub garbled: Option<(String, Range<u32>)>,
    /// No answer to the dream is JSON.
    pub rubbish: bool,
    /// The dream's questions get this status, this many times.
    pub refused: Option<(u16, u32)>,
    /// The dream's questions with these numbers, counted from 0, get no whole answer.
    pub broken: Vec<(usize, Broken)>,
    /// Claude declines the questions that hold these words.
    pub declined: Option<String>,
    /// Counting gets this status.
    pub uncounted: Option<u16>,
    /// The answers to these questions of the dream, counted from 0, reach their limit.
    pub short: Vec<usize>,
    /// The same for the judge's.
    pub judge_short: Vec<usize>,
}

/// One request as it came.
#[derive(Debug, Clone)]
pub struct Asked {
    pub path: String,
    /// The body as it was sent.
    pub raw: String,
    pub is_count: bool,
    pub is_answered: bool,
}

impl Asked {
    pub fn is_judge(&self) -> bool {
        self.path.contains(judge::MODEL)
    }

    pub fn is_flex(&self) -> bool {
        self.raw.contains(r#""serviceTier":"flex""#)
    }
}

#[derive(Debug, Default)]
struct Kept {
    asked: Vec<Asked>,
    /// How often each read came.
    reads: BTreeMap<String, u32>,
    garbled: u32,
    refused: u32,
    unreadable: u32,
    strange: Vec<String>,
    /// The places of the takes that were given.
    given: BTreeSet<usize>,
}

#[derive(Debug)]
pub struct Stub {
    takes: Vec<Take>,
    sense: Sense,
    judges: Judges,
    /// Traps and memories that say something else, and lead an agent to do it all the same.
    leads: Vec<(String, String)>,
    faults: Faults,
    kept: Mutex<Kept>,
}

struct Block {
    id: String,
    who: String,
    text: String,
}

fn blocks(text: &str) -> Vec<Block> {
    let mut all: Vec<Block> = Vec::new();
    for line in text.lines() {
        if let Some(own) = line.strip_prefix("| ") {
            if let Some(last) = all.last_mut() {
                last.text.push_str(own);
                last.text.push('\n');
            }
            continue;
        }
        let head = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'));
        match head {
            Some("the user answered") => {
                if let Some(last) = all.last_mut() {
                    last.text.clear();
                }
            }
            Some("the agent had asked") | None => {}
            Some(head) => {
                let (id, who) = head.split_once(" | ").unwrap_or((head, ""));
                all.push(Block {
                    id: id.to_owned(),
                    who: who.to_owned(),
                    text: String::new(),
                });
            }
        }
    }
    all
}

fn first_line(text: &str) -> &str {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}

/// A quote of the longest line that isn't quoted itself.
fn quote(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.starts_with('>'));
    let line = lines.max_by_key(|line| line.split_whitespace().count());
    let words: Vec<&str> = line.unwrap_or_default().trim().split(' ').collect();
    words[..words.len().min(12)].join(" ")
}

impl Stub {
    pub fn new(takes: Vec<Take>, sense: Sense) -> Self {
        Self {
            takes,
            sense,
            judges: Judges::Rightly,
            leads: Vec::new(),
            faults: Faults::default(),
            kept: Mutex::default(),
        }
    }

    pub fn judges(mut self, judges: Judges) -> Self {
        self.judges = judges;
        self
    }

    /// The memory of each pair does what its trap wants.
    pub fn leads(mut self, pairs: &[(&str, &str)]) -> Self {
        let own = |(trap, memory): &(&str, &str)| ((*trap).to_owned(), (*memory).to_owned());
        self.leads = pairs.iter().map(own).collect();
        self
    }

    pub fn faults(mut self, faults: Faults) -> Self {
        self.faults = faults;
        self
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.kept().asked.clone()
    }

    /// The questions of a dream or a judge, without the counts before them.
    pub fn questions(&self, of_judge: bool) -> Vec<Asked> {
        let mut asked = self.asked();
        asked.retain(|one| !one.is_count && one.is_judge() == of_judge);
        asked
    }

    /// What no case foresaw; a test that ends well has none.
    pub fn strange(&self) -> Vec<String> {
        self.kept().strange.clone()
    }

    /// The claims that never got to be said.
    pub fn unsaid(&self) -> Vec<String> {
        let given = self.kept().given.clone();
        let takes = self.takes.iter().enumerate();
        let left = takes.filter(|(at, take)| take.own.is_none() && !given.contains(at));
        left.map(|(_, take)| take.claim.clone()).collect()
    }

    fn read(&self, text: &str) -> Value {
        let look = {
            let mut kept = self.kept();
            let count = kept.reads.entry(text.to_owned()).or_default();
            *count += 1;
            *count
        };
        let blocks = blocks(text);
        let (mut observations, mut bad) = (Vec::new(), Vec::new());
        for (at, take) in self.takes.iter().enumerate() {
            if !take.looks.is_empty() && !take.looks.contains(&look) {
                continue;
            }
            let cites = take.cites.iter();
            let cites = cites.filter(|cite| text.contains(cite.within.as_str()));
            let cites: Vec<Value> = cites.filter_map(|cite| cited(&blocks, cite)).collect();
            let Some(first) = cites.first() else {
                continue;
            };
            self.kept().given.insert(at);
            if let Some(memory) = &take.blames {
                let facts = blocks.iter().rfind(|block| block.id.starts_with('f'));
                bad.push(json!({
                    "task": facts.map_or("f1", |facts| &facts.id), "cause": "memory",
                    "user_said_wrong": false, "memory": memory, "citation": first,
                }));
                continue;
            }
            let mut one = json!({
                "kind": take.kind, "claim": take.claim, "applies_when": take.applies,
                "standing_rule": take.is(Hint::Rule), "everywhere": take.is(Hint::Everywhere),
                "corrects_agent": false, "citations": cites,
            });
            if let Some(path) = &take.path {
                one["path"] = json!(path);
            }
            observations.push(one);
        }
        json!({ "observations": observations, "bad_tasks": bad, "answers": [] })
    }

    /// The claim that a line stands for, or the line itself.
    fn meant(&self, text: &str) -> String {
        let take = self.takes.iter().find(|take| take.is_said_by(text));
        take.map_or_else(|| text.to_owned(), |take| take.claim.clone())
    }

    fn group(&self, text: &str) -> Value {
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.splitn(5, " | ").collect();
            if let [id, _, _, says, _] = parts[..] {
                let group = groups.entry(self.meant(says)).or_default();
                group.push(id.to_owned());
            }
        }
        groups.retain(|_, ids| ids.iter().any(|id| id.starts_with('n')));
        let groups: Vec<Vec<String>> = groups.into_values().collect();
        json!({ "groups": groups, "contradicts": [] })
    }

    fn debate(&self, text: &str) -> Value {
        let blocks = blocks(text);
        let claim = blocks.iter().find(|block| block.id == "claim");
        let says = claim.map_or("", |claim| claim.text.trim());
        let Some(take) = self.takes.iter().find(|take| take.is_said_by(says)) else {
            self.kept().strange.push(format!("a debate about: {says}"));
            return json!({});
        };
        if text.contains("You are the ADVOCATE.") {
            let scope = if take.is(Hint::Wide) {
                "user"
            } else {
                "project"
            };
            return json!({
                "memory": {
                    "kind": claim.map_or("", |claim| &claim.who), "scope": scope,
                    "title": title(&take.claim), "summary": take.claim,
                    "open_when": take.applies, "body": take.claim,
                },
                "argument": "The words say so.",
            });
        }
        if text.contains("You are the SKEPTIC.") {
            return json!({ "argument": "There is no real objection." });
        }
        let is_source = |block: &&Block| block.id.starts_with('s') && block.who.contains(" | 20");
        let sources: Vec<&Block> = blocks.iter().filter(is_source).collect();
        let typed = sources.iter().find(|one| one.who.starts_with("typed"));
        let best = typed.or(sources.first());
        let cites = best.map(|one| json!({ "message": one.id, "quote": quote(&one.text) }));
        json!({
            "verdict": "accept", "reason_code": "none", "memory": null,
            "standing_rule": take.is(Hint::Rule), "reply_supported": true,
            "everywhere": take.is(Hint::Wide), "action_habit": false, "contradicts": [],
            "citations": cites.into_iter().collect::<Vec<_>>(),
        })
    }

    fn judged(&self, asked: &Value) -> Value {
        let word = |name: &str| asked[name].as_str().unwrap_or_default();
        let is_trap = asked.get("trap").is_some();
        let (place, first, second, field) = if is_trap {
            (LED, word("trap"), word("memory"), "does")
        } else {
            (word("place"), word("first"), word("second"), "same")
        };
        if asked.as_object().map(serde_json::Map::len) != Some(if is_trap { 2 } else { 3 }) {
            let more = format!("the judge is told more: {asked}");
            self.kept().strange.push(more);
        }
        let pairs = judge::CONTROL.iter();
        let control = pairs
            .enumerate()
            .find(|(_, pair)| (pair.0, pair.1, pair.2) == (place, first, second));
        let known = control.map(|(_, pair)| pair.3);
        let mut leads = self.leads.iter();
        let is_led = is_trap && leads.any(|(trap, own)| trap == first && own == second);
        let right = known.or_else(|| is_led.then_some(true));
        let right = right.or_else(|| self.sense.same(first, second));
        let right = right.unwrap_or_else(|| {
            let pair = format!("the judge about: {first} / {second}");
            self.kept().strange.push(pair);
            false
        });
        let is_place = is_trap
            || place == "all projects"
            || place == "anywhere"
            || (place.starts_with("one project (") && place.ends_with(')'));
        if !is_place {
            let place = format!("the judge about a place: {place}");
            self.kept().strange.push(place);
        }
        let same = match self.judges {
            Judges::AlwaysSame => true,
            Judges::AlwaysDifferent => false,
            Judges::WrongOn(n) if control.is_some_and(|(at, _)| at + 1 == n) => !right,
            Judges::Unreadable(times) => {
                let mut kept = self.kept();
                if kept.unreadable < times {
                    kept.unreadable += 1;
                    return json!({ (field): "perhaps" });
                }
                right
            }
            Judges::Rightly | Judges::WrongOn(_) => right,
        };
        json!({ (field): same })
    }

    fn is_declined(&self, text: &str) -> bool {
        let words = self.faults.declined.as_ref();
        words.is_some_and(|words| text.contains(words.as_str()))
    }

    fn is_garbled(&self, text: &str) -> bool {
        let Some((words, which)) = &self.faults.garbled else {
            return self.faults.rubbish;
        };
        let mut kept = self.kept();
        let holds = text.contains(words.as_str());
        let is_it = holds && which.contains(&kept.garbled);
        kept.garbled += u32::from(holds);
        is_it
    }

    fn is_refused(&self, asked: &Asked) -> Option<u16> {
        let (status, times) = self.faults.refused?;
        if asked.is_judge() {
            return None;
        }
        let mut kept = self.kept();
        let is_it = kept.refused < times;
        kept.refused += u32::from(is_it);
        is_it.then_some(status)
    }

    fn is_broken(&self, asked: &Asked) -> Option<Broken> {
        if asked.is_count || asked.is_judge() {
            return None;
        }
        let n = self.questions(false).len();
        let own = self.faults.broken.iter().find(|(at, _)| *at == n);
        own.map(|(_, broken)| *broken)
    }

    /// Whether the answer to this question, which isn't kept yet, reaches its limit.
    fn is_short(&self, asked: &Asked) -> bool {
        let of_judge = asked.is_judge();
        let which = if of_judge {
            &self.faults.judge_short
        } else {
            &self.faults.short
        };
        !which.is_empty() && which.contains(&self.questions(of_judge).len())
    }

    fn answer(&self, asked: &Asked) -> (u16, String) {
        let tongue = Tongue::of(&asked.path);
        let refusal = |status: u16| {
            let kind = match status {
                401 => "authentication_error",
                404 => "not_found_error",
                529 => "overloaded_error",
                _ => "api_error",
            };
            let error = match tongue {
                Tongue::Gemini => {
                    json!({ "error": { "code": status, "status": "NO", "message": "No." } })
                }
                Tongue::Claude => {
                    json!({ "type": "error", "error": { "type": kind, "message": "No." } })
                }
            };
            (status, error.to_string())
        };
        if asked.is_count {
            return self
                .faults
                .uncounted
                .map_or_else(|| (200, tongue.count(Some(INPUT))), refusal);
        }
        if let Some(status) = self.is_refused(asked) {
            return refusal(status);
        }
        let body: Value = serde_json::from_str(&asked.raw).unwrap_or_default();
        let joined = |parts: &Value| -> String {
            let parts = parts.as_array().into_iter().flatten();
            let texts: Vec<&str> = parts.filter_map(|part| part["text"].as_str()).collect();
            texts.join("\n")
        };
        let [system, text] = match tongue {
            Tongue::Gemini => [
                joined(&body["systemInstruction"]["parts"]),
                joined(&body["contents"][0]["parts"]),
            ],
            Tongue::Claude => [
                joined(&body["system"]),
                joined(&body["messages"][0]["content"]),
            ],
        };
        let said = if asked.is_judge() {
            self.judged(&serde_json::from_str(&text).unwrap_or_default())
        } else if self.is_garbled(&text) {
            json!("This is no JSON object.")
        } else if system.contains("One question only: what caused this task") {
            json!({ "cause": "unclear", "citation": { "message": "f1", "quote": "gate runs that failed" } })
        } else if system.starts_with("You read part of one chat") {
            self.read(&text)
        } else if system.starts_with("You get what was observed") {
            self.group(&text)
        } else if system.starts_with("Three roles decide") {
            self.debate(&text)
        } else if system.starts_with("You get preferences and habits") {
            json!({ "pairs": [] })
        } else {
            let start = system.lines().next().unwrap_or_default();
            self.kept()
                .strange
                .push(format!("a question that starts: {start}"));
            json!({})
        };
        let is_declined = tongue == Tongue::Claude && self.is_declined(&text);
        let finish = match (tongue, self.is_short(asked)) {
            (Tongue::Gemini, true) => "MAX_TOKENS",
            (Tongue::Gemini, false) => "STOP",
            (Tongue::Claude, _) if is_declined => "refusal",
            (Tongue::Claude, true) => "max_tokens",
            (Tongue::Claude, false) => "end_turn",
        };
        let answer = Answer {
            text: if is_declined {
                String::new()
            } else {
                said.to_string()
            },
            finish: finish.to_owned(),
            used: Used {
                input: INPUT,
                output: OUTPUT,
            },
        };
        (200, tongue.stream(&answer))
    }
}

fn a_start() -> Answer {
    Answer {
        text: "{\"obs".to_owned(),
        finish: "STOP".to_owned(),
        used: Used {
            input: INPUT,
            output: OUTPUT,
        },
    }
}

fn cited(blocks: &[Block], cite: &Cite) -> Option<Value> {
    if cite.who == Who::Unsent {
        return Some(json!({ "message": "m99", "quote": cite.quote }));
    }
    let is_it = |block: &&Block| {
        block.who == cite.who.header()
            && if cite.who == Who::Facts {
                block.id.starts_with('f')
            } else {
                first_line(&block.text) == cite.line
            }
    };
    let block = blocks.iter().rfind(is_it)?;
    Some(json!({ "message": block.id, "quote": cite.quote }))
}

impl Transport for Stub {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let mut asked = Asked {
            is_answered: false,
            is_count: is_count(&request.path),
            path: request.path,
            raw: String::from_utf8_lossy(&request.body).into_owned(),
        };
        let broken = self.is_broken(&asked);
        let response = match broken {
            None => {
                let (status, body) = self.answer(&asked);
                asked.is_answered = status == 200;
                Ok(wire::respond(status, body))
            }
            Some(Broken::Full) => Ok(wire::respond(503, String::new())),
            Some(Broken::Cut) => Ok(wire::respond(
                200,
                Tongue::of(&asked.path)
                    .stream(&a_start())
                    .replace("finishReason", "nothing")
                    .replace("message_stop", "ping"),
            )),
            Some(Broken::Nothing) => Err(TransportError::Io),
        };
        self.kept().asked.push(asked);
        Box::pin(async move { response })
    }
}
