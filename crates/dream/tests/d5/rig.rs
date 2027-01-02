//! A night's grouping and debates on real dream state: SC, the scripted model behind the real provider and the real caller, and what must hold after every night.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use svapna_dream::debate::{Debated, Debating, instructions};
use svapna_dream::grouping::{
    Candidate, Counted, Flags, GROUPING, Gone, Grouping, Library, Night, Place, Proof, SaidAt,
    Standing as Stands, Texts, count, is_debatable,
};
use svapna_dream::reading::{Kind, Observation, Read};
use svapna_dream::{
    Caller, Change, Days, EndReason, ItemStore, Models, Parts, Pause, PauseCheck, Run, Standing,
    State, Stop, Trigger, night_of,
};
use svapna_memory::{Date, NodeId, RedactionValues, Scope};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, FakeExchange, FakeResponse, FakeTransport, GeminiOptions, GeminiParts,
    GeminiProvider, HttpRequest, HttpResponse, Jitter, KeyEntry, KeyStore as _, MemoryKeyStore,
    Provider, TokioClock, Transport, TransportError,
};
use svapna_store::{ChatId, ProjectId, rfc3339_utc};

use crate::lab::{Home, node_id, object, only, pa};
use crate::nodes::{PA, PB};
use crate::rec::{Nights, Pc, prj, tk};
use crate::say::*;

pub const MODEL: &str = "gemini-helium";
/// The skeptic's, for the cases in which it has one of its own.
pub const OTHER: &str = "gemini-other";
/// What stands in the place of a hidden value.
pub const HIDDEN: &str = "[redacted:svapna key]";
/// A night's tokens, for every case that isn't about them.
const PLENTY: u64 = 1_000_000_000;

/// One scripted result (SC).
#[derive(Debug, Clone)]
pub enum A {
    /// Everything of one fixture is one group.
    Same,
    /// The same, and the first new line of one fixture contradicts the first line of another.
    Against(&'static str, &'static str),
    /// Every new line is a group of its own.
    Apart,
    /// These groups and, behind a `|`, these pairs: `n1 e1, n2 | n1 e2`.
    Ids(&'static str),
    /// The same, made by the test.
    Made(String),
    /// Groups and pairs by what the lines say.
    Named(Vec<Vec<String>>, Vec<[String; 2]>),
    /// The same, with something in it that must be refused.
    Wrong(Vec<Vec<String>>, Vec<[String; 2]>),
    /// This text, as a whole answer.
    Text(String),
    /// This text, and the output limit was hit.
    Cut(String),
    /// This answer of a role; `"newest"` in the place of its citations is its first source in full.
    Role(Value),
    /// The same, with something in it that must be refused.
    BadRole(Value),
    /// Whichever role asks gets its own of these three.
    Each(Box<[Value; 3]>),
    /// The provider is down until the caller gives up.
    Down,
    /// This model's quota is used up.
    Quota,
    /// The question doesn't fit in what is left of the night.
    NoBudget,
    /// Whatever the test makes of the question.
    Does(Does),
}

/// An answer worked out from its question.
#[derive(Clone)]
pub struct Does(pub Arc<dyn Fn(&Sent) -> String + Send + Sync>);

impl std::fmt::Debug for Does {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Does")
    }
}

impl A {
    pub fn bad() -> Self {
        Self::Text("this isn't JSON".to_owned())
    }

    const fn is_good(&self) -> bool {
        !matches!(
            self,
            Self::Wrong(..)
                | Self::Text(_)
                | Self::Cut(_)
                | Self::BadRole(_)
                | Self::Down
                | Self::Quota
                | Self::NoBudget
        )
    }

    fn exchange(&self, sent: &Sent, (input, output): (u64, u64)) -> FakeExchange {
        let (text, finish) = match self {
            Self::Same => (sent.together(None), "STOP"),
            Self::Against(one, other) => (sent.together(Some((one, other))), "STOP"),
            Self::Apart => {
                let groups = sent.lines().into_iter().filter(Line::is_new);
                let groups: Vec<[String; 1]> = groups.map(|line| [line.id]).collect();
                (groups_json(&groups, &json!([])), "STOP")
            }
            Self::Ids(text) => (ids(text), "STOP"),
            Self::Made(text) => (ids(text), "STOP"),
            Self::Named(groups, pairs) | Self::Wrong(groups, pairs) => {
                (sent.named(groups, pairs), "STOP")
            }
            Self::Role(answer) | Self::BadRole(answer) => (sent.filled(answer), "STOP"),
            Self::Each(answers) => {
                let own = ["A", "S", "V"].iter().position(|who| *who == sent.who);
                (sent.filled(&answers[own.expect("a role")]), "STOP")
            }
            Self::Quota => {
                let error = json!({ "code": 402, "message": "No credit.", "status": "PAYMENT" });
                return respond(402, json!({ "error": error }).to_string());
            }
            Self::Text(text) => (text.clone(), "STOP"),
            Self::Does(does) => (does.0(sent), "STOP"),
            Self::Cut(text) => (text.clone(), "MAX_TOKENS"),
            Self::Down => {
                let error =
                    json!({ "code": 500, "message": "An internal error.", "status": "INTERNAL" });
                return respond(500, json!({ "error": error }).to_string());
            }
            Self::NoBudget => panic!("it can't be sent"),
        };
        let content = json!({ "parts": [{ "text": text }], "role": "model" });
        let chunk = json!({
            "candidates": [{ "content": content, "finishReason": finish, "index": 0 }],
            "usageMetadata": { "promptTokenCount": input, "candidatesTokenCount": output, "totalTokenCount": input + output },
        });
        respond(200, format!("data: {chunk}\r\n\r\n"))
    }
}

fn groups_json(groups: &impl serde::Serialize, pairs: &Value) -> String {
    json!({ "groups": groups, "contradicts": pairs }).to_string()
}

/// The answer that `A::Ids` stands for.
pub fn ids(text: &str) -> String {
    let (groups, pairs) = text.split_once('|').unwrap_or((text, ""));
    let lists = |text: &str| -> Vec<Vec<String>> {
        let lists = text.split(',').map(|list| list.split_whitespace());
        let lists = lists.map(|list| list.map(str::to_owned).collect::<Vec<_>>());
        lists.filter(|list| !list.is_empty()).collect()
    };
    groups_json(&lists(groups), &json!(lists(pairs)))
}

fn respond(status: u16, body: String) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: Vec::new(),
        body: vec![BodyStep::Chunk(body.into_bytes())],
    })
}

/// One line of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub mark: String,
    pub kind: String,
    /// The fixture it is of, or its text.
    pub what: String,
}

impl Line {
    pub fn is_new(&self) -> bool {
        self.id.starts_with('n')
    }
}

/// One request as it was answered.
#[derive(Debug, Clone)]
pub struct Sent {
    /// The lines to group, or the case.
    pub text: String,
    pub body: Value,
    /// `G` for a grouping, `A`, `S` and `V` for the roles of a debate, `B` for the check of what speaks against a memory, `X` for the comparison of projects and `O` for one text for two.
    pub who: &'static str,
    /// What follows the case.
    pub own: String,
    pub model: String,
}

/// Who asks with this body.
fn asker(body: &Value) -> &'static str {
    let system = body["systemInstruction"]["parts"][0]["text"].as_str();
    if system == Some(GROUPING) {
        return "G";
    }
    let others = [
        (include_str!("../../prompts/check.md"), "B"),
        (include_str!("../../prompts/compare.md"), "X"),
        (include_str!("../../prompts/both.md"), "O"),
    ];
    if let Some((_, who)) = others.iter().find(|(text, _)| system == Some(*text)) {
        return who;
    }
    assert_eq!(system, Some(instructions()), "whose instructions?");
    let own = body["contents"][0]["parts"][1]["text"].as_str();
    let own = own.expect("the role's text");
    let is_by = |role: &str| own.starts_with(&format!("You are the {role}."));
    let roles = [("ADVOCATE", "A"), ("SKEPTIC", "S"), ("VALIDATOR", "V")];
    let role = roles.into_iter().find(|(role, _)| is_by(role));
    role.expect("a role").1
}

impl Sent {
    fn of(body: Value, path: &str) -> Self {
        assert_eq!(body["cacheControl"], json!({ "mode": "OFF" }), "T-CW-09");
        let part = |at: usize| body["contents"][0]["parts"][at]["text"].as_str();
        let text = part(0).expect("a text").to_owned();
        let own = part(1).unwrap_or_default().to_owned();
        let model = path
            .rsplit('/')
            .next()
            .and_then(|last| last.split(':').next());
        Self {
            who: asker(&body),
            text,
            own,
            model: model.expect("a model").to_owned(),
            body,
        }
    }

    fn asked(&self) -> String {
        format!("{}\n{}", self.text, self.own)
    }

    /// A role's answer as it goes out.
    fn filled(&self, answer: &Value) -> String {
        filled(&self.text, answer).to_string()
    }

    pub fn lines(&self) -> Vec<Line> {
        let read = |line: &str| {
            let parts: Vec<&str> = line.split(" | ").collect();
            assert!(parts.len() >= 5, "not a line of G: {line}");
            Line {
                id: parts[0].to_owned(),
                mark: parts[1].to_owned(),
                kind: parts[2].to_owned(),
                what: name_of(&parts[3..parts.len() - 1].join(" | ")),
            }
        };
        self.text.lines().map(read).collect()
    }

    /// Each line as `e1 live PNPM`.
    pub fn brief(&self) -> Vec<String> {
        let all = self.lines().into_iter();
        all.map(|line| format!("{} {} {}", line.id, line.mark, line.what))
            .collect()
    }

    /// The answer with ids in place of what the lines say.
    pub fn named(&self, groups: &[Vec<String>], pairs: &[[String; 2]]) -> String {
        let lines = self.lines();
        let known: BTreeMap<&str, &str> =
            lines.iter().map(|line| (&*line.what, &*line.id)).collect();
        let list = |names: &[String]| -> Vec<&str> {
            let ids = names.iter().map(|name| known.get(&**name).copied());
            ids.map(|id| id.expect("a line")).collect()
        };
        let groups: Vec<_> = groups.iter().map(|group| list(group)).collect();
        let pairs: Vec<_> = pairs.iter().map(|pair| list(pair)).collect();
        groups_json(&groups, &json!(pairs))
    }

    fn together(&self, against: Option<(&str, &str)>) -> String {
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let lines = self.lines();
        for line in &lines {
            let group = groups.entry(line.what.clone()).or_default();
            group.push(line.id.clone());
        }
        groups.retain(|_, ids| ids.iter().any(|id| id.starts_with('n')));
        let first = |what: &str, is_new: bool| {
            let mut own = lines.iter().filter(|line| line.what == what);
            let line = own.find(|line| !is_new || line.is_new());
            line.unwrap_or_else(|| panic!("no {what}: {}", self.text))
                .id
                .clone()
        };
        let pairs = against.map(|(one, other)| [first(one, true), first(other, false)]);
        let groups: Vec<_> = groups.into_values().collect();
        groups_json(&groups, &json!(pairs.as_slice()))
    }
}

/// The words of a source, as the text of a case shows them.
pub fn source_in(case: &str, id: &str) -> String {
    let start = format!("[{id} | ");
    let lines = case
        .split('\n')
        .skip_while(|line| !line.starts_with(&start));
    let mut own: Vec<&str> = lines
        .skip(1)
        .take_while(|line| line.starts_with("| ") || line.starts_with("[the "))
        .collect();
    assert!(!own.is_empty(), "no {id} in {case}");
    if let Some(at) = own.iter().position(|line| *line == "[the user answered]") {
        own.drain(..=at);
    }
    let own = own.iter().map(|line| line.trim_start_matches("| "));
    own.collect::<Vec<_>>().join("\n")
}

/// The answer with its citation of the first source in place of `"newest"`.
pub fn filled(case: &str, answer: &Value) -> Value {
    let mut answer = answer.clone();
    if answer["citations"] == "newest" {
        answer["citations"] = json!([{ "message": "s1", "quote": source_in(case, "s1") }]);
    }
    answer
}

#[derive(Default)]
struct Script {
    answers: VecDeque<A>,
    /// Those for one asker only, which go first.
    own: BTreeMap<&'static str, VecDeque<A>>,
    other: Option<A>,
    /// How often the caller has met `Down`.
    down: usize,
    sent: Vec<Sent>,
    /// The tokens of each answer, when a case sets them.
    output: Option<u64>,
    /// The tokens of what each asks, when a case sets them.
    input: BTreeMap<&'static str, u64>,
    /// The texts of this run that have their good answer (PAID).
    paid: BTreeSet<String>,
}

impl Script {
    fn front(&self, who: &str) -> Option<&A> {
        let own = self.own.get(who).and_then(VecDeque::front);
        own.or_else(|| self.answers.front())
    }

    fn pop(&mut self, who: &str) {
        let own = self.own.get_mut(who).and_then(VecDeque::pop_front);
        if own.is_none() {
            self.answers.pop_front();
        }
    }
}

/// SC; clones share it.
#[derive(Clone, Default)]
pub struct Sc {
    fake: FakeTransport,
    state: Arc<Mutex<Script>>,
}

impl Sc {
    fn state(&self) -> MutexGuard<'_, Script> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn answer(&self, answers: impl IntoIterator<Item = A>) {
        self.state().answers.extend(answers);
    }

    /// The next answers to what `who` asks.
    pub fn on(&self, who: &'static str, answers: impl IntoIterator<Item = A>) {
        self.state().own.entry(who).or_default().extend(answers);
    }

    /// Until the next `take`, whatever nobody scripted gets this.
    pub fn maybe(&self, answer: A) {
        self.state().other = Some(answer);
    }

    /// Every answer from here on has this many tokens; the question has 1,000.
    pub fn costs(&self, output: u64) {
        self.state().output = Some(output);
    }

    /// From here on what `who` asks has this many tokens.
    pub fn asks(&self, who: &'static str, input: u64) {
        self.state().input.insert(who, input);
    }

    /// The answers to these are gone with their lines, so they may be asked again.
    pub fn lost(&self, sent: &[Sent]) {
        let mut state = self.state();
        for one in sent {
            state.paid.remove(&one.asked());
        }
    }

    /// The requests since the last time this was asked; every scripted answer must have been used.
    pub fn take(&self) -> Vec<Sent> {
        let mut state = self.state();
        assert!(state.answers.is_empty(), "left over: {:?}", state.answers);
        state.own.retain(|_, answers| !answers.is_empty());
        assert!(state.own.is_empty(), "left over: {:?}", state.own);
        assert_eq!(self.fake.in_flight(), 0, "a request is still held");
        state.other = None;
        std::mem::take(&mut state.sent)
    }

    fn reply(&self, request: &HttpRequest) -> FakeExchange {
        let mut state = self.state();
        if request.path.contains(":countTokens") {
            let body: Value = serde_json::from_slice(&request.body).expect("a JSON body");
            let inner = &body["generateContentRequest"];
            let who = asker(if inner.is_null() { &body } else { inner });
            let is_over = matches!(state.front(who), Some(A::NoBudget));
            if is_over {
                state.pop(who);
            }
            let tokens = if is_over {
                PLENTY * 10
            } else {
                state.input.get(who).copied().unwrap_or(1_000)
            };
            return respond(200, json!({ "totalTokens": tokens }).to_string());
        }
        let body = serde_json::from_slice(&request.body).expect("a JSON body");
        let sent = Sent::of(body, &request.path);
        let answer = state.front(sent.who).or(state.other.as_ref()).cloned();
        let answer = answer.unwrap_or_else(|| panic!("nobody expected this: {}", sent.text));
        let input = state.input.get(sent.who).copied().unwrap_or(1_000);
        let exchange = answer.exchange(&sent, (input, state.output.unwrap_or(100)));
        if matches!(answer, A::Down) {
            state.down += 1;
            // The caller asks three times before it gives up (D6 C7).
            if state.down.is_multiple_of(3) {
                state.pop(sent.who);
            }
            return exchange;
        }
        let asked = sent.asked();
        assert!(!state.paid.contains(&asked), "paid twice: {asked}");
        if answer.is_good() {
            state.paid.insert(asked);
        }
        state.pop(sent.who);
        state.sent.push(sent);
        exchange
    }
}

impl Transport for Sc {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        assert_eq!(self.fake.in_flight(), 0, "two requests at once (D6 C2)");
        self.fake.push(self.reply(&request));
        self.fake.send(request)
    }
}

struct NoWait;

impl Jitter for NoWait {
    fn sample(&self, _: f64) -> f64 {
        0.0
    }
}

struct Go;

impl PauseCheck for Go {
    fn check(&self, _: &str) -> Result<(), Pause> {
        Ok(())
    }
}

pub struct Rig {
    pub pc: Pc,
    pub sc: Sc,
    pub library: Library,
    /// The tasks with a correction that is recorded by tonight.
    pub corrected: BTreeSet<String>,
    /// The messages that are recorded as corrections.
    pub corrections: BTreeSet<(ChatId, u64)>,
    /// The tasks that had a memory in front of them.
    pub had: BTreeSet<(String, String)>,
    /// The active days of PA; every day when there are none.
    pub active: Option<Vec<usize>>,
    /// The active days of other projects; every day for one that isn't here.
    pub active_in: BTreeMap<ProjectId, Vec<usize>>,
    /// The projects with a chat that wasn't read to its end.
    pub unread: BTreeSet<ProjectId>,
    /// The night's tokens.
    pub cap: u64,
    /// The skeptic's model.
    pub skeptic: &'static str,
    /// The live memories' texts that can be read.
    pub texts: BTreeMap<String, Texts>,
    /// PA's name.
    pub name: String,
    /// The values that may go nowhere.
    pub values: RedactionValues,
    /// The values that a grouping call hides; none when a case isn't about them.
    pub hidden: Vec<&'static str>,
    said_at: BTreeMap<(ChatId, u64), SaidAt>,
    standing: Arc<Standing>,
    pub provider: Arc<dyn Provider>,
}

/// What a night's grouping gave.
pub struct Out {
    pub night: Night,
    pub debated: Debated,
    /// Whether the skeptic was asked on the dream model.
    pub replaced: bool,
    pub stop: Option<Stop>,
    pub sent: Vec<Sent>,
    pub changes: Vec<Change>,
    /// The run's answers and reasons, without its spending.
    pub trace: Vec<(String, Value)>,
    pub day: Date,
    before: Arc<State>,
    seen: Vec<Observation>,
}

impl Rig {
    pub fn new(label: &str) -> Self {
        Self::on(Home::new(label))
    }

    pub fn on(home: Home) -> Self {
        let w = home.open();
        let sc = Sc::default();
        let keys = MemoryKeyStore::new();
        let entry = KeyEntry::gemini("0123456789ab");
        keys.set(&entry, &"lab".to_owned().into()).expect("a key");
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(sc.clone()),
            keys: Arc::new(keys),
            entry,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoWait),
            options: GeminiOptions {
                input_tpm: [MODEL, OTHER]
                    .map(|one| (one.to_owned(), PLENTY * 100))
                    .into(),
            },
        });
        Self {
            pc: Pc::on(Nights { w, home }),
            sc,
            library: Library::default(),
            corrected: BTreeSet::new(),
            corrections: BTreeSet::new(),
            had: BTreeSet::new(),
            active: None,
            active_in: BTreeMap::new(),
            unread: BTreeSet::new(),
            cap: PLENTY,
            skeptic: MODEL,
            texts: BTreeMap::new(),
            name: "demo-shop".to_owned(),
            values: RedactionValues::default(),
            hidden: Vec::new(),
            said_at: BTreeMap::new(),
            standing: Arc::default(),
            provider: Arc::new(provider),
        }
    }

    /// Dream state holds these from here on.
    pub fn put(&self, changes: impl IntoIterator<Item = Change>) {
        let changes: Vec<Change> = changes.into_iter().collect();
        self.pc.nights.apply(&changes);
    }

    /// No candidate, no waiting item, no memory and no fact about a task is left, for the next row of a table.
    pub fn clear(&mut self) {
        let state = self.state();
        let stores = [ItemStore::Candidates, ItemStore::Pending];
        let all = stores.into_iter().flat_map(|store| {
            let scopes = state.items(store).iter();
            scopes.flat_map(move |(scope, items)| {
                items.keys().map(move |id| Change::Remove {
                    store,
                    scope: scope.clone(),
                    id: id.clone(),
                })
            })
        });
        self.put(all.collect::<Vec<_>>());
        self.library = Library::default();
        self.corrected.clear();
        self.corrections.clear();
        self.had.clear();
        self.active = None;
        self.unread.clear();
        self.said_at.clear();
    }

    /// An item of the waiting list, said by these `/remember`s or, with `line`, in the preferences box; `at` is when the last one was.
    pub fn waits(
        &mut self,
        id: &str,
        text: &str,
        sources: &str,
        candidate: Option<&str>,
    ) -> Change {
        let (mut from, mut chats, mut last) = (Vec::new(), BTreeSet::new(), String::new());
        for source in sources.split(';').map(str::trim) {
            if let Some(clock) = source.strip_prefix("line ") {
                let one = said(&format!("c1 {clock}"));
                last = last.max(one.sent.expect("a time"));
                from.push(json!({ "form": "preferences" }));
                continue;
            }
            let one = said(source);
            let chat = cht(one.chat);
            from.push(json!({ "chat": chat.to_string(), "seq": one.message, "span": 0 }));
            chats.insert(chat.to_string());
            last = last.max(one.sent.clone().expect("a time"));
            let place = SaidAt {
                task: one.task.map(tk),
                at: one.sent,
            };
            self.said_at.insert((chat, one.message), place);
        }
        let mut item = object(json!({
            "id": id, "chats": chats, "text": text, "source": from, "project": PA, "at": last,
        }));
        if let Some(candidate) = candidate {
            item.insert("candidate".to_owned(), candidate.into());
        }
        Change::Put {
            store: ItemStore::Pending,
            scope: pa(),
            id: node_id(id),
            item,
        }
    }

    pub fn days(&self, n: usize) -> BTreeSet<Date> {
        let all = self.active.clone().unwrap_or_else(|| (0..=n).collect());
        all.into_iter().filter(|day| *day <= n).map(date).collect()
    }

    /// Whoever asks the models in this run.
    pub fn caller<'a>(&self, run: &'a Run) -> Caller<'a> {
        let parts = Parts {
            state: Arc::clone(&self.pc.nights.w.dreams),
            store: Arc::new(self.pc.reopened()),
            provider: self.provider.clone(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoWait),
            pause: Arc::new(Go),
            standing: Arc::clone(&self.standing),
        };
        let models = Models {
            dream: MODEL.to_owned(),
            skeptic: self.skeptic.to_owned(),
        };
        Caller::new(parts, run, models, self.cap)
    }

    pub fn active(&self, n: usize) -> BTreeMap<ProjectId, Days> {
        let every: Days = Days((0..=n).map(date).collect());
        let mut all: BTreeMap<_, _> = [(prj(PA), Days(self.days(n))), (prj(PB), every)].into();
        for (project, days) in &self.active_in {
            let days = days.iter().filter(|day| **day <= n);
            all.insert(project.clone(), Days(days.copied().map(date).collect()));
        }
        all
    }

    /// Where a hidden value stands in `text`, with its marker.
    fn hides(&self, text: &str) -> Vec<(Range<usize>, String)> {
        let all = self.hidden.iter();
        let found = all.flat_map(|value| text.match_indices(value));
        let mut found: Vec<Range<usize>> = found.map(|(at, value)| at..at + value.len()).collect();
        found.sort_by_key(|range| range.start);
        found
            .into_iter()
            .map(|range| (range, HIDDEN.to_owned()))
            .collect()
    }

    /// Groups on this state in this run, and changes nothing.
    pub async fn group(
        &self,
        run: &Run,
        state: &State,
        seen: &[Observation],
        n: usize,
    ) -> (Night, Option<Stop>) {
        self.group_with(&mut self.caller(run), state, seen, n).await
    }

    pub async fn group_with(
        &self,
        caller: &mut Caller<'_>,
        state: &State,
        seen: &[Observation],
        n: usize,
    ) -> (Night, Option<Stop>) {
        let run = caller.run();
        let read = Read {
            observations: seen.to_vec(),
            unread: self.unread.clone(),
            ..Read::default()
        };
        let days = self.active(n);
        let night = night_of(&*self.pc.clock, run.started_at()).expect("a night");
        let grouping = Grouping {
            clock: &*self.pc.clock,
            began: &rfc3339_utc(run.started_at()),
            day: &night,
            state,
            days: &days,
            read: &read,
            library: &self.library,
            redact: &|text| self.hides(text),
            corrections: &self.corrections,
            is_corrected: &|task| self.corrected.contains(task),
            had: &|_, task, memory| {
                let own = (task.to_owned(), memory.to_string());
                self.had.contains(&own)
            },
            said_at: &|chat, message| self.said_at.get(&(chat.clone(), message)).cloned(),
        };
        let done = grouping.group(caller).await;
        done.expect("a grouping")
    }

    /// Debates what `night` made ready on this state, and writes what came of it into `night`.
    pub async fn debate_with(
        &self,
        caller: &mut Caller<'_>,
        state: &State,
        night: &mut Night,
        n: usize,
    ) -> (Debated, Option<Stop>) {
        let day = night_of(&*self.pc.clock, caller.run().started_at()).expect("a night");
        let debating = Debating {
            clock: &*self.pc.clock,
            day: &day,
            state,
            days: &self.active(n),
            library: &self.library,
            texts: &|_, id| self.texts.get(id.as_str()).cloned(),
            name: &|project| {
                assert_eq!(*project, prj(PA), "whose name?");
                self.name.clone()
            },
            values: &self.values,
            paired: &BTreeSet::new(),
        };
        let done = debating.debate(caller, night).await;
        done.expect("a debate")
    }

    /// It is this moment.
    pub fn at(&self, now: &str) {
        self.pc.clock.set(now);
        self.pc.nights.home.fc.set(now);
    }

    /// The open run, or a new one at this moment.
    pub fn begin(&self, now: &str) -> Run {
        self.at(now);
        let run = self.pc.nights.w.begin(Trigger::Schedule).expect("begin");
        if !run.resumed() {
            self.sc.state().paid.clear();
        }
        run
    }

    /// A night's grouping, with nothing committed yet.
    pub async fn try_night(&self, now: &str, n: usize, seen: &[Observation]) -> (Run, Out) {
        self.try_steps(now, n, seen, false).await
    }

    /// The same with its debates.
    pub async fn try_debates(&self, now: &str, n: usize, seen: &[Observation]) -> (Run, Out) {
        self.try_steps(now, n, seen, true).await
    }

    async fn try_steps(
        &self,
        now: &str,
        n: usize,
        seen: &[Observation],
        with_debates: bool,
    ) -> (Run, Out) {
        let run = self.begin(now);
        let before = self.state();
        let mut caller = self.caller(&run);
        let (mut night, mut stop) = self.group_with(&mut caller, &before, seen, n).await;
        let mut debated = Debated::default();
        if with_debates && stop != Some(Stop::Retry) {
            (debated, stop) = self.debate_with(&mut caller, &before, &mut night, n).await;
        }
        drop(caller);
        let day = night_of(&*self.pc.clock, run.started_at()).expect("a night");
        let out = Out {
            changes: night.changes(&before),
            trace: self.trace(&run),
            sent: self.sc.take(),
            seen: seen.to_vec(),
            replaced: self.standing.skeptic_replaced(run.id()),
            debated,
            night,
            stop,
            day,
            before,
        };
        (run, out)
    }

    /// NIGHT(n): the grouping and its commit, unless the run is to be tried again.
    pub async fn night(&self, n: usize, seen: &[Observation]) -> Out {
        self.night_at(&at(n, "22:05"), n, seen).await
    }

    pub async fn night_at(&self, now: &str, n: usize, seen: &[Observation]) -> Out {
        let (run, out) = self.try_night(now, n, seen).await;
        self.end(run, out)
    }

    /// NIGHT(n) with its debates.
    pub async fn debates(&self, n: usize, seen: &[Observation]) -> Out {
        self.debates_at(&at(n, "22:05"), n, seen).await
    }

    pub async fn debates_at(&self, now: &str, n: usize, seen: &[Observation]) -> Out {
        let (run, out) = self.try_debates(now, n, seen).await;
        self.end(run, out)
    }

    /// The commit, unless the run is to be tried again.
    pub fn end(&self, run: Run, out: Out) -> Out {
        if out.stop == Some(Stop::Retry) {
            run.drop_run(EndReason::Cancelled).expect("drop");
            return out;
        }
        let changes = only(out.changes.clone());
        let done = run.commit(self.pc.nights.w.at(), |_| Ok(changes));
        done.expect("the commit");
        drop(run);
        out.check(&self.state());
        out
    }

    /// svapna ends and starts again.
    pub fn restart(&mut self) {
        self.pc.nights.w = self.pc.nights.home.open();
        self.standing = Arc::default();
    }

    pub fn state(&self) -> Arc<State> {
        self.pc.nights.w.read().expect("read")
    }

    /// PA's candidates and whatever has no group yet, one line each, sorted.
    pub fn all(&self) -> Vec<String> {
        let state = self.state();
        let items = state.candidates.get(&pa()).into_iter().flatten();
        let mut all: Vec<String> = items
            .map(|(id, item)| {
                Candidate::read(id, item).map_or_else(
                    || line_of_kept(id, &json!(item)),
                    |candidate| line_of(&candidate),
                )
            })
            .collect();
        all.sort();
        all
    }

    /// PA's candidates of this fixture.
    pub fn of(&self, fix: &Fix) -> Vec<Candidate> {
        let state = self.state();
        let items = state.candidates.get(&pa()).into_iter().flatten();
        let all = items.filter_map(|(id, item)| Candidate::read(id, item));
        all.filter(|one| match fix.path {
            Some(path) => one.path.as_deref() == Some(path),
            None => one.claim.as_deref() == Some(fix.claim),
        })
        .collect()
    }

    /// The only one.
    pub fn one(&self, fix: &Fix) -> Candidate {
        let mut all = self.of(fix);
        assert_eq!(all.len(), 1, "{:?}", self.all());
        all.remove(0)
    }

    /// The waiting item as its file has it.
    pub fn item(&self, id: &str) -> Option<Value> {
        let state = self.state();
        let items = state.pending.get(&pa())?;
        items.get(&node_id(id)).map(|item| json!(item))
    }

    /// The whole of PA's items, to tell whether anything changed.
    pub fn stored(&self) -> Value {
        let state = self.state();
        let of = |store| {
            let own = state.items(store).get(&pa()).into_iter().flatten();
            let own: BTreeMap<String, Value> = own
                .map(|(id, item)| (id.to_string(), json!(item)))
                .collect();
            json!(own)
        };
        json!([of(ItemStore::Candidates), of(ItemStore::Pending)])
    }

    /// Whether a debate would begin for it on NIGHT(n) (SO4, SO5).
    pub fn is_debated(&self, one: &Candidate, n: usize) -> bool {
        is_debatable(one, &self.days(n), false)
    }

    /// SO2 on NIGHT(n), once the validator has said this.
    pub fn verdict(&self, one: &Candidate, n: usize, says: &str) -> Counted {
        self.verdict_as(one, one.kind, n, says)
    }

    pub fn verdict_as(&self, one: &Candidate, kind: Kind, n: usize, says: &str) -> Counted {
        let flags = Flags {
            standing_rule: says.contains("standing_rule"),
            reply_supported: says.contains("reply_supported"),
        };
        count(one, kind, &self.days(n), flags)
    }

    /// The lines of the run's debates file, but for its spending.
    pub fn trace(&self, run: &Run) -> Vec<(String, Value)> {
        let mut all = self.whole_trace(run);
        all.retain(|(key, _)| !key.starts_with("spend:"));
        all
    }

    pub fn whole_trace(&self, run: &Run) -> Vec<(String, Value)> {
        let folder = self.pc.nights.home.d().join("runs");
        let file = folder.join(run.id().as_str()).join("debates.jsonl");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let read = |line: &str| {
            let line: Value = serde_json::from_str(line).expect("a line");
            (line["key"].as_str().expect("a key").to_owned(), line)
        };
        text.lines().map(read).collect()
    }
}

/// Something that holds a source, and every name the source goes by: two with a name in common are one (SO1).
type Holding = (String, BTreeSet<String>);

fn names(task: Option<&String>, chat: &ChatId, message: u64) -> BTreeSet<String> {
    let message = format!("{chat}:{message}");
    task.cloned().into_iter().chain([message]).collect()
}

fn names_of(place: &Place) -> BTreeSet<String> {
    match place {
        Place::Chat {
            chat,
            task,
            message,
            ..
        } => names(task.as_ref(), chat, *message),
        Place::Line { item } => [format!("line {item}")].into(),
    }
}

fn hold<'a>(holder: &str, proofs: impl IntoIterator<Item = &'a Proof>) -> Vec<Holding> {
    let proofs = proofs.into_iter();
    proofs
        .map(|proof| (holder.to_owned(), names_of(&proof.place)))
        .collect()
}

fn cited(holder: &str, one: &Observation) -> Vec<Holding> {
    let own = one.citations.iter();
    own.map(|cited| {
        let names = names(cited.task.as_ref(), &cited.chat, cited.message);
        (holder.to_owned(), names)
    })
    .collect()
}

/// What candidates and items without a group hold; the user's rejections and what is gone for its age hold nothing.
fn held_by(state: &State, expired: &BTreeSet<String>) -> Vec<Holding> {
    let mut held = Vec::new();
    for (id, item) in state.candidates.values().flatten() {
        if expired.contains(id.as_str()) {
            continue;
        }
        if let Some(one) = Candidate::read(id, item) {
            if one.state != Stands::RejectedByUser {
                held.extend(hold(id.as_str(), &one.proofs));
            }
        } else if let Some(one) = item.get("observation") {
            let one: Observation = serde_json::from_value(one.clone()).expect("an observation");
            held.extend(cited(id.as_str(), &one));
        }
    }
    held
}

/// The words of `/remember`s that the user took off the list (N12).
fn taken_back(state: &State) -> BTreeSet<String> {
    let waits = |id: &NodeId| state.pending.values().any(|items| items.contains_key(id));
    let all = state.candidates.values().flatten();
    let all = all.filter_map(|(id, item)| Candidate::read(id, item));
    let all = all.filter(|one| one.item.as_ref().is_some_and(|item| !waits(item)));
    let proofs = all.flat_map(|one| one.proofs);
    let proofs = proofs.filter(|proof| proof.remembered);
    proofs.flat_map(|proof| names_of(&proof.place)).collect()
}

/// The sources behind all these names, each with every name it goes by.
fn sources_in(all: &[&[Holding]]) -> Vec<BTreeSet<String>> {
    let mut sources: Vec<BTreeSet<String>> = Vec::new();
    for (_, names) in all.iter().copied().flatten() {
        let (shared, mut apart): (Vec<_>, Vec<_>) = sources
            .into_iter()
            .partition(|known| !known.is_disjoint(names));
        apart.push(shared.into_iter().flatten().chain(names.clone()).collect());
        sources = apart;
    }
    sources
}

impl Out {
    /// NOLOSS, WHY and NOTEXT.
    fn check(&self, after: &State) {
        let gone = &self.night.grouped.gone;
        let expired = gone.iter().filter(|(_, (_, why))| *why == Gone::Expired);
        let expired: BTreeSet<String> = expired.map(|(id, _)| id.to_string()).collect();
        let mut had = held_by(&self.before, &expired);
        for (n, one) in self.seen.iter().enumerate() {
            had.extend(cited(&format!("seen {n}"), one));
        }
        let grouped = &self.night.grouped;
        let mut has = held_by(after, &BTreeSet::new());
        for ((_, id, _), proofs) in &grouped.evidence {
            has.extend(hold(id.as_str(), proofs));
        }
        for (id, task) in &grouped.not_working {
            has.push((format!("{id} didn't help"), [task.clone()].into()));
        }
        let told = grouped.sources.iter().map(|(_, proof)| proof);
        let told = hold("the ledger", told);
        let taken_back = taken_back(&self.before);
        let items = self.before.pending.values().map(BTreeMap::len);
        let items: usize = items.sum();
        for source in sources_in(&[&had, &has, &told]) {
            let by = |all: &[Holding]| {
                let own = all.iter().filter(|(_, names)| !names.is_disjoint(&source));
                own.map(|(holder, _)| holder.clone())
                    .collect::<BTreeSet<_>>()
            };
            let (before, now) = (by(&had), by(&has));
            let is_there = !now.is_empty() || !by(&told).is_empty();
            let is_known = is_there || before.is_empty() || !taken_back.is_disjoint(&source);
            assert!(is_known, "lost: {source:?}");
            assert!(
                now.len() <= before.len() + items,
                "{source:?} is held by {now:?}, before by {before:?}"
            );
        }
        for id in gone.keys() {
            let key = format!("e:{id}");
            let own = self.trace.iter().filter(|(known, _)| *known == key);
            assert_eq!(own.count(), 1, "why is {id} gone?");
        }
        let judged = self.debated.outcomes.keys();
        for id in judged.chain(&self.debated.given_up) {
            let [line] = &self.told(&format!("v:{id}"))[..] else {
                panic!("why is {id} so?");
            };
            let words = ["verdict", "reason"].map(|name| line[name].as_str());
            assert!(words.iter().all(Option::is_some), "{line}");
        }
        for change in &self.changes {
            if let Change::Event { event, .. } = change {
                let text = serde_json::to_string(event).expect("JSON");
                assert!(!text.contains(' '), "words in the ledger: {text}");
            }
        }
    }

    /// How many model calls were answered.
    pub fn calls(&self) -> usize {
        self.sent.len()
    }

    /// Who asked, in order: `GASV` for a grouping and a clean debate.
    pub fn asked(&self) -> String {
        self.sent.iter().map(|sent| sent.who).collect()
    }

    /// What memories got tonight: `k3m9q2xa [TK5 d5 typed]`.
    pub fn evidence(&self) -> Vec<String> {
        let all = self.night.grouped.evidence.iter();
        all.map(|((scope, id, _), proofs)| {
            let user = if *scope == Scope::User { "user " } else { "" };
            format!("{user}{id} [{}]", briefs(proofs))
        })
        .collect()
    }

    /// The keys of the ledger's new lines.
    pub fn events(&self) -> Vec<String> {
        let keys = self.changes.iter().filter_map(|change| match change {
            Change::Event { key, .. } => Some(key.clone()),
            _ => None,
        });
        keys.collect()
    }

    /// What speaks against memories: `k3m9q2xa [TK5 d5 typed]`.
    pub fn conflicts(&self) -> Vec<String> {
        let all = self.night.grouped.conflicts.iter();
        all.map(|one| format!("{} [{}]", one.memory, briefs(&one.proofs)))
            .collect()
    }

    /// The new sources of candidates for the ledger, the notation of each.
    pub fn sources(&self) -> Vec<String> {
        let all = self.night.grouped.sources.iter();
        let mut all: Vec<String> = all.map(|(_, proof): &(_, Proof)| brief(proof)).collect();
        all.sort();
        all
    }

    /// The one answer or reason under a key that starts so.
    pub fn told(&self, start: &str) -> Vec<&Value> {
        let own = self.trace.iter().filter(|(key, _)| key.starts_with(start));
        own.map(|(_, line)| line).collect()
    }
}
