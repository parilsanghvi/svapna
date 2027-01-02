//! A PC at night: chats in its store, a ledger, and SC, the scripted model behind the real provider and the real caller.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::reading::{BLAME, INSTRUCTIONS, Memories, Night, PROBE, Read};
use svapna_dream::{
    By, Caller, Change, CorrectedBy, DreamError, EndReason, Event, Evidence, Facts, HistoryGit,
    LedgerState, Models, Parts, Pause, PauseCheck, Questions, Run, Standing, State, Stop, Trigger,
    finalize, look, night_of,
};
use svapna_memory::{Date, RedactionValues};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, FakeExchange, FakeResponse, FakeTransport, GeminiOptions, GeminiParts,
    GeminiProvider, HttpRequest, HttpResponse, Jitter, KeyEntry, KeyStore as _, MemoryKeyStore,
    Provider, TokioClock, Transport, TransportError,
};
use svapna_store::git::history::History;
use svapna_store::git::modes::GitError;
use svapna_store::git::run::Cancel;
use svapna_store::{ChatId, ProjectId, Store};

use crate::h::put;
use crate::lab::{Home, node_id, only, pa, watermark};
use crate::nodes::PA;
use crate::rec::{Nights, Pc, name_of_task, prj};
use crate::stored::Place;
use crate::talk::{self, Script, hide};

const MODEL: &str = "gemini-helium";
/// A night's tokens, for every case that isn't about them.
const PLENTY: u64 = 1_000_000_000;
/// Every chat of these cases says one of these words first, and no other does.
const NAMES: [&str; 4] = ["alpha", "beta", "gamma", "delta"];

/// One scripted result (SC).
#[derive(Debug, Clone)]
pub enum A {
    /// This whole answer.
    Ok(Value),
    /// This text, as a whole answer.
    Text(String),
    /// This text, and the output limit was hit.
    Cut(String),
    /// The provider blocked the prompt.
    Blocked,
    /// The provider blocked its own answer.
    Safety,
    /// HTTP 400.
    Refused,
    /// The provider is down until the caller gives up.
    Down,
    BadKey,
    /// The question doesn't fit in what is left of the night.
    NoBudget,
}

impl A {
    /// An answer with nothing in it.
    pub fn nothing() -> Self {
        Self::Ok(talk::answer([]))
    }

    pub fn bad() -> Self {
        Self::Text("this isn't JSON".to_owned())
    }

    fn exchange(&self) -> FakeExchange {
        let answer = |text: &str, finish: &str| {
            let content = json!({ "parts": [{ "text": text }], "role": "model" });
            json!({ "candidates": [{ "content": content, "finishReason": finish, "index": 0 }] })
        };
        let error = |status: u16, message: &str| {
            let error = json!({ "code": status, "message": message, "status": "INVALID_ARGUMENT" });
            respond(status, json!({ "error": error }).to_string())
        };
        let mut chunk = match self {
            Self::Ok(value) => answer(&value.to_string(), "STOP"),
            Self::Text(text) => answer(text, "STOP"),
            Self::Cut(text) => answer(text, "MAX_TOKENS"),
            Self::Safety => answer("", "SAFETY"),
            Self::Blocked => json!({ "promptFeedback": { "blockReason": "PROHIBITED_CONTENT" } }),
            Self::Refused => return error(400, "Request contains an invalid argument."),
            Self::Down => return error(500, "An internal error."),
            Self::BadKey => return fixture("synthetic-400-api-key-invalid"),
            Self::NoBudget => panic!("it can't be sent"),
        };
        chunk["usageMetadata"] = json!({
            "promptTokenCount": 1_000, "candidatesTokenCount": 100, "totalTokenCount": 1_100,
        });
        respond(200, format!("data: {chunk}\r\n\r\n"))
    }
}

fn respond(status: u16, body: String) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: Vec::new(),
        body: vec![BodyStep::Chunk(body.into_bytes())],
    })
}

/// The provider's own recorded shapes.
fn fixture(name: &str) -> FakeExchange {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../provider/tests/fixtures");
    let file = dir.join(format!("{name}.json"));
    let known = svapna_provider::Fixture::load(&file);
    (&known.unwrap_or_else(|e| panic!("{name}: {e}"))).into()
}

/// One request as it left; those that the caller only repeats aren't listed.
#[derive(Debug, Clone)]
pub struct Sent {
    /// `F` for a part's whole text, `T` for its short one, `B` for a blame call and `P` for the probe.
    pub form: char,
    pub text: String,
    pub body: Value,
}

impl Sent {
    fn of(body: Value) -> Self {
        assert_eq!(body["cacheControl"], json!({ "mode": "OFF" }), "T-CW-09");
        let text = body["contents"][0]["parts"][0]["text"].as_str();
        let text = text.expect("one text").to_owned();
        let system = body["systemInstruction"]["parts"][0]["text"].as_str();
        let is_agents = |line: &str| line.starts_with('[') && line.ends_with("| the agent]");
        let form = match system.expect("instructions") {
            system if system == BLAME => 'B',
            system if system != INSTRUCTIONS => panic!("whose instructions? {system}"),
            _ if text == PROBE => 'P',
            _ if text.lines().any(is_agents) => 'F',
            _ => 'T',
        };
        Self { form, text, body }
    }

    /// Such as `F alpha`.
    pub fn brief(&self) -> String {
        let places = NAMES
            .iter()
            .filter_map(|name| Some((self.text.find(name)?, *name)));
        match places.min() {
            Some((_, name)) => format!("{} {name}", self.form),
            None => self.form.to_string(),
        }
    }
}

type Act = Box<dyn FnOnce() + Send>;
type Wild = Box<dyn FnMut(&Sent) -> A + Send>;

#[derive(Default)]
struct Lines {
    answers: VecDeque<A>,
    wild: Option<Wild>,
    /// How often the caller has met `Down`.
    down: usize,
    count: Option<u64>,
    sent: Vec<Sent>,
    act: Option<Act>,
}

/// SC; clones share it.
#[derive(Clone, Default)]
pub struct Sc {
    fake: FakeTransport,
    state: Arc<Mutex<Lines>>,
}

impl Sc {
    fn state(&self) -> MutexGuard<'_, Lines> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn answer(&self, answers: impl IntoIterator<Item = A>) {
        self.state().answers.extend(answers);
    }

    /// Answers each request the script has nothing for.
    pub fn wild(&self, answer: impl FnMut(&Sent) -> A + Send + 'static) {
        self.state().wild = Some(Box::new(answer));
    }

    /// What the provider counts for each question from now on.
    pub fn counts_as(&self, tokens: u64) {
        self.state().count = Some(tokens);
    }

    /// Runs `act` once the next request is out, before its answer comes.
    pub fn while_out(&self, act: impl FnOnce() + Send + 'static) {
        self.state().act = Some(Box::new(act));
    }

    /// The requests since the last time this was asked; every scripted answer must have been used.
    pub fn take(&self) -> Vec<Sent> {
        let mut state = self.state();
        assert!(state.answers.is_empty(), "left over: {:?}", state.answers);
        assert_eq!(self.fake.in_flight(), 0, "a request is still held");
        std::mem::take(&mut state.sent)
    }

    /// The same in short words.
    pub fn asked(&self) -> Vec<String> {
        self.take().iter().map(Sent::brief).collect()
    }

    fn reply(&self, request: &HttpRequest) -> (FakeExchange, Option<Act>) {
        let mut state = self.state();
        if request.path.contains(":countTokens") {
            let is_over = matches!(state.answers.front(), Some(A::NoBudget));
            if is_over {
                state.answers.pop_front();
            }
            let known = state.count.unwrap_or(1_000);
            let tokens = if is_over { PLENTY * 10 } else { known };
            let body = json!({ "totalTokens": tokens }).to_string();
            return (respond(200, body), None);
        }
        let body: Value = serde_json::from_slice(&request.body).expect("a JSON body");
        let is_flex = body["serviceTier"] == "flex";
        let sent = Sent::of(body);
        let answer = state.answers.front().cloned().unwrap_or_else(|| {
            let Some(wild) = &mut state.wild else {
                panic!("nobody expected {}: {}", sent.brief(), sent.text);
            };
            let answer = wild(&sent);
            state.answers.push_front(answer.clone());
            answer
        });
        // The caller repeats a refused request at the standard price, and one that failed three times (D6 C5, C7).
        let is_again = match answer {
            A::Refused => is_flex,
            A::Down => {
                state.down = (state.down + 1) % 3;
                state.down > 0
            }
            _ => false,
        };
        let exchange = answer.exchange();
        if is_again {
            return (exchange, None);
        }
        state.answers.pop_front();
        state.sent.push(sent);
        (exchange, state.act.take())
    }
}

impl Transport for Sc {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        assert_eq!(self.fake.in_flight(), 0, "two requests at once (D6 C2)");
        let (exchange, act) = self.reply(&request);
        if let Some(act) = act {
            act();
        }
        self.fake.push(exchange);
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

/// Git has nothing to say about any commit.
struct NoGit;

impl HistoryGit for NoGit {
    fn history(
        &self,
        _: &Path,
        _: &History<'_>,
        _: Duration,
        _: &dyn Cancel,
    ) -> Result<Option<Vec<u8>>, GitError> {
        Ok(None)
    }
}

#[derive(Debug)]
struct Never;

impl Cancel for Never {
    fn is_cancelled(&self) -> bool {
        false
    }
}

pub struct Rig {
    pub pc: Pc,
    pub sc: Sc,
    pub cap: u64,
    /// The paths on the default branch.
    pub main: Vec<String>,
    /// What no text may hold.
    pub secrets: Vec<(String, String)>,
    /// The tasks that git shows were undone, found each night.
    pub undone: Vec<String>,
    /// The memories of each project.
    pub memories: BTreeMap<ProjectId, Memories>,
    names: RefCell<Vec<(ChatId, String)>>,
    /// The store that the open reading works with.
    live: Arc<Mutex<Option<Arc<Store>>>>,
    standing: Arc<Standing>,
    pub provider: Arc<dyn Provider>,
}

type Redact = Box<dyn Fn(&str) -> Vec<(Range<usize>, String)> + Send + Sync>;
type Exists = Box<dyn Fn(&ProjectId, &str) -> bool + Send + Sync>;

/// All a night's reading goes by, as it was at one moment.
struct Known {
    store: Arc<Store>,
    state: Arc<State>,
    facts: Facts,
    evidence: Evidence,
    questions: Questions,
    values: RedactionValues,
    redact: Redact,
    exists: Exists,
}

impl Known {
    fn night<'a>(&'a self, rig: &'a Rig, day: &'a Date) -> Night<'a> {
        Night {
            store: &self.store,
            clock: &*rig.pc.clock,
            day,
            state: &self.state.ledger,
            facts: &self.facts,
            evidence: &self.evidence,
            questions: &self.questions,
            memories: &rig.memories,
            values: &self.values,
            redact: &*self.redact,
            exists: &*self.exists,
        }
    }
}

/// A night's reading that isn't committed yet.
pub struct Tonight {
    pub run: Run,
    pub read: Read,
    pub stop: Option<Stop>,
    day: Date,
}

/// The moment a night's run begins; 0 is 22 Dec, 22:05 in `Asia/Kolkata`.
pub fn moment(night: usize) -> String {
    format!("2026-12-{:02}T16:35:00.000Z", 22 + night)
}

impl Rig {
    pub fn new(label: &str) -> Self {
        let home = Home::new(label);
        let w = home.open();
        let pc = Pc::on(Nights { w, home });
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
                input_tpm: [(MODEL.to_owned(), PLENTY * 100)].into(),
            },
        });
        Self {
            pc,
            sc,
            cap: PLENTY,
            main: Vec::new(),
            secrets: Vec::new(),
            undone: Vec::new(),
            memories: [(prj(PA), talk::memories())].into(),
            names: RefCell::default(),
            live: Arc::default(),
            standing: Arc::default(),
            provider: Arc::new(provider),
        }
    }

    /// A chat of PA whose tasks start with this number; `name` is in its first message.
    pub fn chat(&self, name: &str, first: usize, script: &Script) -> ChatId {
        let place = Place {
            first,
            late: u64::try_from(first).expect("small") * 100,
            ..Place::default()
        };
        self.chat_at(name, script, place)
    }

    pub fn chat_at(&self, name: &str, script: &Script, place: Place) -> ChatId {
        let chat = script.write_at(&self.pc, place);
        self.call(&chat, name);
        chat
    }

    /// The name of a chat in `brief`.
    pub fn call(&self, chat: &ChatId, name: &str) {
        let known = (chat.clone(), name.to_owned());
        self.names.borrow_mut().push(known);
    }

    /// The user deletes the chat while a reading is under way.
    pub fn delete_live(&self, chat: &ChatId) -> impl Fn() + Send + Sync + 'static {
        let (live, chat) = (Arc::clone(&self.live), chat.clone());
        move || {
            let live = live.lock().expect("live");
            let store = live.as_ref().expect("a reading");
            store.delete_chat(&chat).expect("delete");
        }
    }

    /// 15, 16 and 17 Dec are active days of PA, so the window of a task of 14 Dec is over; their chat has nothing to read.
    pub fn past_the_window(&self) {
        let chat = self.pc.fillers(PA, 700);
        let last = self.pc.store.last_seq(&chat).expect("last seq");
        self.call(&chat, "fillers");
        self.is_read(&chat, last);
    }

    /// The labels and corrections of these tasks, by their short names.
    pub fn labels(&self, changes: &[Change], tasks: &[&str]) -> Vec<String> {
        let mut all = self.brief(changes);
        all.retain(|line| {
            let mut words = line.split(' ');
            let is_label = matches!(words.next(), Some("label" | "correction"));
            is_label && words.next().is_some_and(|task| tasks.contains(&task))
        });
        all
    }

    /// It is the evening of this night.
    pub fn at(&self, night: usize) {
        self.pc.clock.set(&moment(night));
        self.pc.nights.home.fc.set(&moment(night));
    }

    /// svapna ends and starts again.
    pub fn restart(&mut self) {
        self.pc.nights.w = self.pc.nights.home.open();
        self.standing = Arc::default();
    }

    pub fn state(&self) -> LedgerState {
        self.pc.nights.state()
    }

    /// The chat is read up to this message.
    pub fn is_read(&self, chat: &ChatId, seq: u64) {
        self.pc.nights.apply(&[watermark(&chat.to_string(), seq)]);
    }

    fn known(&self) -> Known {
        let store = Arc::new(self.pc.reopened());
        let state = self.pc.nights.w.read().expect("read");
        let clock = &*self.pc.clock;
        let facts = Facts::read(&store, &state.ledger, clock).expect("the facts");
        let looked = look(&store, &state.ledger, &facts, &NoGit, clock, &Never);
        let mut evidence = Evidence::default();
        for task in facts
            .chats
            .iter()
            .flat_map(|chat| chat.tasks.iter().flatten())
        {
            evidence.looked.insert(task.task.clone(), facts.read_at);
        }
        let undone = self.undone.iter().cloned();
        evidence.undone = undone.map(|task| (task, CorrectedBy::Undone)).collect();
        let (secrets, main) = (self.secrets.clone(), self.main.clone());
        Known {
            store,
            state,
            facts,
            evidence,
            questions: looked.questions,
            values: RedactionValues::new(secrets.clone()),
            redact: Box::new(move |text| hide(text, &secrets)),
            exists: Box::new(move |_, path| main.iter().any(|known| known == path)),
        }
    }

    /// The step that asks, in the open run or a new one.
    pub async fn try_read(&self) -> Result<Tonight, DreamError> {
        let run = self.pc.nights.w.begin(Trigger::Schedule).expect("begin");
        let day = night_of(&*self.pc.clock, run.started_at()).expect("a night");
        let known = self.known();
        *self.live.lock().expect("live") = Some(Arc::clone(&known.store));
        let parts = Parts {
            state: Arc::clone(&self.pc.nights.w.dreams),
            store: Arc::clone(&known.store),
            provider: self.provider.clone(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoWait),
            pause: Arc::new(Go),
            standing: Arc::clone(&self.standing),
        };
        let models = Models {
            dream: MODEL.to_owned(),
            skeptic: MODEL.to_owned(),
        };
        let mut caller = Caller::new(parts, &run, models, self.cap);
        let (read, stop) = known.night(self, &day).read(&mut caller).await?;
        drop(caller);
        Ok(Tonight {
            run,
            read,
            stop,
            day,
        })
    }

    pub async fn read(&self) -> Tonight {
        self.try_read().await.expect("a reading")
    }

    /// Where words of the user still wait after this reading, by project and from which day on.
    pub fn unheard(&self, tonight: &Tonight) -> Vec<(String, Option<String>)> {
        let known = self.known();
        let left = known.night(self, &tonight.day).unheard(&tonight.read);
        let left = left.into_iter().map(|(project, day)| {
            let project = project.map_or("none", |id| if id == prj(PA) { "PA" } else { "another" });
            (project.to_owned(), day.map(|day| day.as_str().to_owned()))
        });
        left.collect()
    }

    /// What the night's one commit holds: D2's events, D4's, and the candidates; `looked_at` are the observations that grouping has seen.
    pub fn changes(&self, tonight: &mut Tonight, looked_at: &BTreeSet<String>) -> Vec<Change> {
        let known = self.known();
        let night = known.night(self, &tonight.day);
        tonight.read.without_deleted(&known.facts);
        let read = &tonight.read;
        let heard = night.heard(read);
        let clock = &*self.pc.clock;
        let state = &known.state;
        let mut changes = finalize(&state.ledger, &known.facts, &known.evidence, &heard, clock);
        changes.extend(night.events(read));
        let in_use = |id: &_| {
            let all = state.candidates.values();
            all.flat_map(BTreeMap::keys).any(|known| known == id)
        };
        changes.extend(read.ungrouped(looked_at, in_use));
        changes
    }

    pub fn commit(&self, mut tonight: Tonight) -> Vec<Change> {
        let changes = self.changes(&mut tonight, &BTreeSet::new());
        let all = only(changes.clone());
        let done = tonight.run.commit(self.pc.nights.w.at(), |_| Ok(all));
        done.expect("the commit");
        changes
    }

    /// A whole night: the reading, and its commit unless the run is to be tried again.
    pub async fn night(&self, night: usize) -> Vec<Change> {
        self.at(night);
        let tonight = self.read().await;
        if tonight.stop == Some(Stop::Retry) {
            assert_eq!(tonight.read.failed, BTreeMap::new());
            tonight.run.drop_run(EndReason::Cancelled).expect("drop");
            return Vec::new();
        }
        self.commit(tonight)
    }

    fn name(&self, chat: &ChatId) -> String {
        let names = self.names.borrow();
        let known = names.iter().find(|(known, _)| known == chat);
        known.map_or_else(|| chat.to_string(), |(_, name)| name.clone())
    }

    /// D4's events, labels and corrections in short words, sorted; the rest of D2's are left out.
    pub fn brief(&self, changes: &[Change]) -> Vec<String> {
        let end = |to: &Option<u64>| to.map_or("null".to_owned(), |to| to.to_string());
        let words = |change: &Change| {
            let Change::Event { key, event } = change else {
                return None;
            };
            if let Some(own) = event.own_key() {
                assert_eq!(*key, own, "{event:?}");
            }
            Some(match event {
                Event::Watermark { chat, seq } => format!("mark {} {seq}", self.name(chat)),
                Event::PartFailed {
                    chat,
                    from,
                    to,
                    day,
                } => {
                    let (chat, to) = (self.name(chat), end(to));
                    format!("failed {chat} {from} {to} {}", day.as_str())
                }
                Event::PartSkipped { chat, from, to } => {
                    format!("skipped {} {from} {}", self.name(chat), end(to))
                }
                Event::Cause { task, cause, node } => {
                    let node = node.as_ref().map(|node| format!(" {node}"));
                    let node = node.unwrap_or_default();
                    format!("cause {} {}{node}", name_of_task(task), said(cause))
                }
                Event::Correction { task, by, .. } => {
                    format!("correction {} {}", name_of_task(task), by.as_str())
                }
                Event::Label { task, label, .. } => {
                    format!("label {} {}", name_of_task(task), label.as_str())
                }
                _ => return None,
            })
        };
        let mut all: Vec<String> = changes.iter().filter_map(words).collect();
        all.sort();
        all
    }

    /// The same without labels and corrections.
    pub fn own(&self, changes: &[Change]) -> Vec<String> {
        let mut all = self.brief(changes);
        all.retain(|line| !line.starts_with("label ") && !line.starts_with("correction "));
        all
    }

    /// Each line of a run's answers, by key.
    pub fn trace(&self, run: &Run) -> Vec<(String, Value)> {
        let folder = self.pc.nights.home.d().join("runs");
        let file = folder.join(run.id().as_str()).join("observations.jsonl");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let read = |line: &str| {
            let line: Value = serde_json::from_str(line).expect("a line");
            (line["key"].as_str().expect("a key").to_owned(), line)
        };
        text.lines().map(read).collect()
    }

    /// The keys alone, with each chat's name in place of its id and each task's short one.
    pub fn keys(&self, run: &Run) -> Vec<String> {
        let short = |key: String| {
            let words = key.split(':').map(|word| {
                if let Ok(chat) = ChatId::parse(word) {
                    let name = self.name(&chat);
                    if name != word {
                        return name;
                    }
                    return name_of_task(word);
                }
                word.to_owned()
            });
            words.collect::<Vec<_>>().join(":")
        };
        self.trace(run)
            .into_iter()
            .map(|(key, _)| short(key))
            .collect()
    }

    /// Makes the first line of a chat's file unreadable; gives back the bytes from before.
    pub fn break_file(&self, chat: &ChatId, name: &str) -> Vec<u8> {
        let file = self.pc.file(chat, name);
        let before = std::fs::read(&file).expect("the file");
        let mut bytes = b"{broken".to_vec();
        let rest = before
            .iter()
            .position(|byte| *byte == b'\n')
            .expect("a line");
        bytes.extend(&before[rest..]);
        put(&file, bytes);
        before
    }

    /// Every byte below svapna's home that isn't a chat's own, as one text.
    pub fn stored(&self) -> String {
        let mut all = String::new();
        gather(&self.pc.nights.home.d(), &mut all);
        all
    }

    /// The candidates of PA, by the claim or the path of each.
    pub fn candidates(&self) -> Vec<Value> {
        let state = self.pc.nights.w.read().expect("read");
        let own = state.candidates.get(&pa());
        let own = own.into_iter().flat_map(BTreeMap::values);
        own.map(|item| serde_json::to_value(item).expect("JSON"))
            .collect()
    }
}

fn gather(folder: &Path, all: &mut String) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            gather(&path, all);
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            all.push_str(&String::from_utf8_lossy(&bytes));
        }
    }
}

/// A cause's or an origin's own word.
fn said(word: &impl serde::Serialize) -> String {
    let word = serde_json::to_value(word).expect("JSON");
    word.as_str().expect("a word").to_owned()
}

/// The user's own change of the ledger.
pub fn blamed(rig: &Rig, task: &str, cause: svapna_dream::reading::Cause, node: Option<&str>) {
    let event = Event::Cause {
        task: task.to_owned(),
        cause,
        node: node.map(node_id),
    };
    let change = crate::lab::event(format!("cause:{task}"), event);
    let changed = rig.pc.nights.w.change(By::Svapna, |_| vec![change]);
    changed.expect("a cause");
}

/// What a chat's user types to teach something, behind the chat's name.
pub const RULE: &str = "always use pnpm in this project";

/// One closed task, at seq 1 to 3, that a memory can be learned from.
pub fn lesson(name: &str) -> Script {
    let said = format!("{name}: {RULE}.");
    Script::new().typed(&said).agent("I used pnpm.").close()
}

/// The same with `parts` tasks of 4 records, each so long that it is a part of its own.
pub fn long(name: &str, parts: usize) -> Script {
    (0..parts).fold(Script::new(), |script, n| {
        let said = format!("{name}: {RULE}, says part {n}. ");
        script
            .typed(&(said + &talk::fill('\u{1F41F}', 5_800)))
            .agent("I used pnpm.")
            .typed(&talk::fill('\u{1F41F}', 5_800))
            .close()
    })
}

/// The answer that learns it from this message; `claim` tells one answer from another.
pub fn learned(message: &str, claim: &str) -> Value {
    talk::answer([talk::obs("preference", claim, &[(message, RULE)])])
}

pub const PNPM: &str = "The user wants pnpm in this project.";

/// `learned` for the first part of a chat, or for a later one, which begins with the agent's last words.
pub fn lesson_of(sent: &Sent) -> A {
    let message = if sent.text.starts_with("[m1 | the agent]") {
        "m2"
    } else {
        "m1"
    };
    A::Ok(learned(message, PNPM))
}

/// The claims of what was read.
pub fn claims(read: &Read) -> Vec<&str> {
    let claims = read.observations.iter();
    claims.filter_map(|one| one.claim.as_deref()).collect()
}

/// The id of the block of a text that holds these words.
pub fn id_in(text: &str, words: &str) -> String {
    let at = text
        .find(words)
        .unwrap_or_else(|| panic!("no {words}: {text}"));
    let header = text[..at].rfind("\n[").map_or(0, |at| at + 1);
    let id = text[header..].trim_start_matches('[').split(' ').next();
    id.expect("an id").to_owned()
}
