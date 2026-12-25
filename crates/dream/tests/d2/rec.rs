//! REC, which writes chats through the store at given times, the usual setting TL as records and as plain facts, and nights of `finalize` on either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_dream::{
    By, Change, ChatFacts, End, Event, Evidence, Facts, Gate, GateRun, Heard, Label, LedgerState,
    Provisional, Reading, Review, SeenTask, Skipped, TaskFacts, UserMessage, Words, finalize,
    provisional,
};
use svapna_store::layout::{
    chat_dir, deleted_path, log_path, messages_path, meta_path, tasks_path,
};
use svapna_store::{ChatId, Clock, ProjectId, Store};

use crate::h::put;
use crate::lab::*;
use crate::nodes::{PA, PB};

pub const STARTED: &str = "2026-12-14T08:00:00Z";
/// TK1's end, 14 Dec in `Asia/Kolkata`.
pub const ENDED: &str = "2026-12-14T09:00:00Z";
/// WC, the moment TK1's window closes, and the second before it.
pub const WC: &str = "2026-12-17T18:30:00Z";
pub const BEFORE_WC: &str = "2026-12-17T18:29:59Z";
/// The night's run.
pub const NOW: &str = "2026-12-17T22:00:00Z";
/// The end of the 14th calendar day after WC, and the second before it.
pub const WAITED: &str = "2026-12-31T18:30:00Z";
pub const BEFORE_WAITED: &str = "2026-12-31T18:29:59Z";
/// An earlier night, on which TK1 is seen.
pub const FIRST_NIGHT: &str = "2026-12-14T17:00:00Z";

const COMMIT: &str = "5d41402abc4b2a76b9719d911017c592aaaaaaaa";

/// FC with a zone that knows clock changes.
pub struct Zone(Mutex<(SystemTime, fn(SystemTime) -> i32)>);

impl Zone {
    pub fn new(now: &str) -> Arc<Self> {
        Arc::new(Self(Mutex::new((time(now), kolkata))))
    }

    pub fn set(&self, now: &str) {
        self.0.lock().expect("clock").0 = time(now);
    }

    pub fn forward(&self, by: Duration) {
        self.0.lock().expect("clock").0 += by;
    }

    pub fn travel(&self, zone: fn(SystemTime) -> i32) {
        self.0.lock().expect("clock").1 = zone;
    }
}

impl Clock for Zone {
    fn now(&self) -> SystemTime {
        self.0.lock().expect("clock").0
    }

    fn local_offset_seconds(&self, at: SystemTime) -> i32 {
        (self.0.lock().expect("clock").1)(at)
    }
}

pub fn kolkata(_: SystemTime) -> i32 {
    KOLKATA
}

pub fn los_angeles(_: SystemTime) -> i32 {
    -28_800
}

/// Between the clock changes of 25 Oct 2026 and 28 Mar 2027, an hour before UTC, else two.
pub fn berlin(at: SystemTime) -> i32 {
    let winter = time("2026-10-25T01:00:00Z")..time("2027-03-28T01:00:00Z");
    if winter.contains(&at) { 3_600 } else { 7_200 }
}

pub fn tk(n: usize) -> String {
    format!("3ea14f85-7d60-4c31-ae94-{n:012}")
}

pub fn prj(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project id")
}

/// A project of its own for each row.
pub fn row_project(n: usize) -> String {
    format!("{n:08x}-1b7d-4e8a-9c0f-5d6e7f8a9b0c")
}

pub fn days(all: &[&str]) -> BTreeSet<svapna_memory::Date> {
    all.iter().map(|text| day(text)).collect()
}

/// A small random source with a fixed seed.
pub struct Draw(u64);

impl Draw {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let limit = u64::try_from(limit).expect("small");
        usize::try_from(self.0 % limit).expect("small")
    }
}

// What a night wrote, in short words

fn name_of_project(id: &ProjectId) -> &str {
    match id.as_str() {
        PA => "PA",
        PB => "PB",
        other => other,
    }
}

pub fn name_of_task(id: &str) -> String {
    match id {
        TK1 => "TK1".to_owned(),
        TK2 => "TK2".to_owned(),
        other => {
            let end = other.rsplit('-').next().unwrap_or(other);
            format!("t{}", end.trim_start_matches('0'))
        }
    }
}

/// Each event as a few words; its key must be the only one it may have.
pub fn brief(changes: &[Change]) -> Vec<String> {
    let words = |change: &Change| {
        let Change::Event { key, event } = change else {
            panic!("not an event: {change:?}");
        };
        assert_eq!(Some(key), event.own_key().as_ref(), "{event:?}");
        match event {
            Event::Seen {
                project,
                task,
                ended,
                ..
            } => {
                let (project, task) = (name_of_project(project), name_of_task(task));
                format!("seen {project} {task} {}", ended.as_str())
            }
            Event::Day { project, day } => {
                format!("day {} {}", name_of_project(project), day.as_str())
            }
            Event::Gone { task } => format!("gone {}", name_of_task(task)),
            Event::Correction { task, by, .. } => {
                format!("correction {} {}", name_of_task(task), by.as_str())
            }
            Event::Label { task, label, .. } => format!("label {} {label:?}", name_of_task(task)),
            other => panic!("not D2's: {other:?}"),
        }
    };
    changes.iter().map(words).collect()
}

/// The night's events of one kind, sorted.
pub fn only_kind(changes: &[Change], kind: &str) -> Vec<String> {
    let mut all = brief(changes);
    all.retain(|text| text.split(' ').next() == Some(kind));
    all.sort();
    all
}

/// Every event that names the task.
pub fn about(changes: &[Change], task: &str) -> Vec<String> {
    let name = name_of_task(task);
    let mut all = brief(changes);
    all.retain(|text| text.split(' ').any(|word| word == name));
    all
}

/// A task's label event: its label, failed runs, whether it is weakened, and its failed commands.
pub fn label_event(changes: &[Change], wanted: &str) -> Option<(Label, u32, bool, Option<u32>)> {
    changes.iter().find_map(|change| match change {
        Change::Event {
            event:
                Event::Label {
                    task,
                    label,
                    failed_runs,
                    weakened,
                    failed_commands,
                    ..
                },
            ..
        } if task == wanted => Some((*label, *failed_runs, *weakened, *failed_commands)),
        _ => None,
    })
}

pub fn label_of(changes: &[Change], task: &str) -> Option<Label> {
    label_event(changes, task).map(|(label, ..)| label)
}

// Plain facts, for the rules

/// A closed task that passed its checks the first time, was never brought back, and lies at `seq` 10 to 20 of its chat.
pub fn task(id: &str, ended: &str) -> TaskFacts {
    TaskFacts {
        task: id.to_owned(),
        started: STARTED.to_owned(),
        ended: time(ended),
        end: End::Agent,
        commit: true,
        gate: Gate {
            runs: vec![GateRun {
                passed: Some(true),
                checked: true,
                configured: true,
            }],
            failed_runs: 0,
            weakening: Some(false),
        },
        reviews: Vec::new(),
        brought: Vec::new(),
        all_kept: None,
        first_seq: 10,
        last_seq: Some(20),
        said_done: vec![19],
        failed_commands: Some(0),
    }
}

/// A closed task that changed nothing.
pub fn filler(id: &str, ended: &str) -> TaskFacts {
    TaskFacts {
        commit: false,
        gate: Gate::default(),
        ..task(id, ended)
    }
}

pub fn chat_of(
    id: &str,
    project: &str,
    tasks: Vec<TaskFacts>,
    messages: &[(u64, &str)],
) -> ChatFacts {
    let said = |(seq, at): &(u64, &str)| UserMessage {
        seq: *seq,
        at: Some(time(at)),
    };
    ChatFacts {
        chat: chat(id),
        project: Some(prj(project)),
        deleted: false,
        tasks: Some(tasks),
        messages: Reading::Read(messages.iter().map(said).collect()),
    }
}

/// The filler tasks that make 15, 16 and 17 Dec active.
pub fn fillers() -> Vec<TaskFacts> {
    [15, 16, 17]
        .map(|n| filler(&tk(n), &format!("2026-12-{n}T06:00:00Z")))
        .into()
}

/// TL: CH1 with TK1 and CH3 with the fillers, read at NOW.
pub fn tl() -> Facts {
    Facts {
        read_at: time(NOW),
        chats: vec![
            chat_of(CH1, PA, vec![task(TK1, ENDED)], &[(10, STARTED)]),
            chat_of(CH3, PA, fillers(), &[]),
        ],
    }
}

/// TL's TK1.
pub fn tk1(facts: &mut Facts) -> &mut TaskFacts {
    let tasks = facts.chats[0].tasks.as_mut().expect("tasks");
    &mut tasks[0]
}

/// One more message of CH1.
pub fn said(facts: &mut Facts, seq: u64, at: &str) {
    let Reading::Read(messages) = &mut facts.chats[0].messages else {
        panic!("CH1 isn't read");
    };
    let at = Some(time(at));
    messages.push(UserMessage { seq, at });
}

/// Every message of these chats is read.
pub fn read_past<'a>(chats: impl IntoIterator<Item = &'a ChatId>) -> Heard {
    Heard {
        watermarks: chats
            .into_iter()
            .map(|chat| (chat.clone(), 1_000))
            .collect(),
        ..Heard::default()
    }
}

pub fn all_read(facts: &Facts) -> Heard {
    read_past(facts.chats.iter().map(|chat| &chat.chat))
}

/// Every message is read, and Stage A found these words about TK1.
pub fn heard_words(facts: &Facts, words: &[(&str, u64)]) -> Heard {
    let of = |(id, message): &(&str, u64)| Words {
        task: TK1.to_owned(),
        chat: chat(id),
        message: *message,
    };
    Heard {
        words: words.iter().map(of).collect(),
        ..all_read(facts)
    }
}

/// TL as a night gets it: every message read, nothing said, no look into git.
pub struct Tl {
    pub state: LedgerState,
    pub facts: Facts,
    pub heard: Heard,
    pub evidence: Evidence,
}

impl Tl {
    pub fn new() -> Self {
        Self {
            state: LedgerState::default(),
            facts: tl(),
            heard: read_past(&[CH1, CH2, CH3].map(chat)),
            evidence: Evidence::default(),
        }
    }

    /// TL after an earlier night that saw every task in it.
    pub fn seen() -> Self {
        let mut tl = Self::new();
        let seen = |(id, ended): (String, &str)| {
            let task = SeenTask {
                project: prj(PA),
                started: STARTED.to_owned(),
                ended: day(ended),
                corrections: BTreeSet::new(),
            };
            (id, task)
        };
        let fillers = [(15, "2026-12-15"), (16, "2026-12-16"), (17, "2026-12-17")];
        tl.state.tasks = fillers
            .map(|(n, ended)| (tk(n), ended))
            .into_iter()
            .chain([(TK1.to_owned(), "2026-12-14")])
            .map(seen)
            .collect();
        tl
    }

    pub fn tk1(&mut self) -> &mut TaskFacts {
        tk1(&mut self.facts)
    }

    pub fn said(&mut self, seq: u64, at: &str) {
        said(&mut self.facts, seq, at);
    }

    /// CH2 with these messages and no ended task.
    pub fn ch2(&mut self, project: &str, messages: &[(u64, &str)]) {
        self.facts
            .chats
            .push(chat_of(CH2, project, Vec::new(), messages));
    }

    /// The chat is read up to this message and no further.
    pub fn read_to(&mut self, id: &str, seq: u64) {
        self.heard.watermarks.insert(chat(id), seq);
    }

    pub fn skip(&mut self, id: &str, from: u64, to: u64) {
        let chat = chat(id);
        self.heard.skipped.push(Skipped { chat, from, to });
    }

    /// Stage A hands over words about TK1.
    pub fn hear(&mut self, id: &str, message: u64) {
        self.hear_of(TK1, id, message);
    }

    pub fn hear_of(&mut self, task: &str, id: &str, message: u64) {
        self.heard.words.push(Words {
            task: task.to_owned(),
            chat: chat(id),
            message,
        });
    }

    pub fn delete_ch1(&mut self) {
        let chat = &mut self.facts.chats[0];
        chat.deleted = true;
        chat.messages = Reading::NotRead;
        self.tk1().failed_commands = None;
    }

    pub fn night(&self) -> Vec<Change> {
        let clock = Zone::new(NOW);
        finalize(
            &self.state,
            &self.facts,
            &self.evidence,
            &self.heard,
            &*clock,
        )
    }

    pub fn label(&self) -> Option<Label> {
        label_of(&self.night(), TK1)
    }

    pub fn label_at(&mut self, read_at: &str) -> Option<Label> {
        self.facts.read_at = time(read_at);
        self.label()
    }

    pub fn provisional(&self) -> Option<Provisional> {
        let clock = Zone::new(NOW);
        provisional(&self.state, &self.facts, &*clock, TK1)
    }
}

/// How TK1 ended in the rows that name a label it would have had.
pub fn records_for(task: &mut TaskFacts, wanted: Label) {
    let failed = GateRun {
        passed: Some(false),
        checked: false,
        configured: true,
    };
    match wanted {
        Label::PassedFirst | Label::Corrected => {}
        Label::PassedAfterRetry => {
            task.gate.runs.insert(0, failed);
            task.gate.failed_runs = 1;
        }
        Label::ReviewedClean => {
            let at = time("2026-12-14T09:10:00Z");
            task.commit = false;
            task.gate = Gate::default();
            task.reviews = vec![Review { at, kept: false }];
            task.brought = vec![at];
        }
        Label::Failed => {
            task.end = End::User;
            task.gate.runs = vec![failed];
            task.gate.failed_runs = 1;
        }
        Label::Abandoned => task.end = End::Abandoned,
        Label::Discarded => task.end = End::Discarded,
        Label::NoSignal => task.gate = Gate::default(),
    }
}

pub fn looked(task: &str, at: &str) -> Evidence {
    Evidence {
        looked: BTreeMap::from([(task.to_owned(), time(at))]),
        ..Evidence::default()
    }
}

/// One night from an empty state, with nothing left unread and no look into git.
pub fn first_night(facts: &Facts) -> Vec<Change> {
    let heard = all_read(facts);
    night_of(facts, &heard, &Evidence::default())
}

pub fn night_of(facts: &Facts, heard: &Heard, evidence: &Evidence) -> Vec<Change> {
    let clock = Zone::new(NOW);
    finalize(&LedgerState::default(), facts, evidence, heard, &*clock)
}

// Nights on a real ledger

/// Dream state that keeps each night's events, without a memory and without git.
pub struct Nights {
    pub w: World,
    pub home: Home,
}

impl Nights {
    pub fn new(label: &str) -> Self {
        let home = Home::bare(label);
        let w = home.open_no_git();
        Self { w, home }
    }

    pub fn state(&self) -> LedgerState {
        self.w.read().expect("read").ledger.clone()
    }

    pub fn apply(&self, changes: &[Change]) {
        let changes = changes.to_vec();
        self.w.change(By::Svapna, |_| changes).expect("change");
    }

    pub fn night(
        &self,
        facts: &Facts,
        heard: &Heard,
        evidence: &Evidence,
        clock: &Zone,
    ) -> Vec<Change> {
        let changes = finalize(&self.state(), facts, evidence, heard, clock);
        self.apply(&changes);
        changes
    }
}

// Records, for the reading

/// One gate run as the agent records it, by the case document's short name.
fn run_json(number: usize, name: &str) -> Value {
    let layer = |layer: &str, state: &str| {
        let check = json!({ "name": format!("{MARK} unit"), "result": state, "durationMs": 5 });
        json!({ "layer": layer, "state": state, "checks": [check] })
    };
    let denied = json!({ "layer": "tests", "state": "notRun", "reason": "denied", "checks": [] });
    let judged = |state: &str, result: &str| {
        let verdict = json!({ "result": result, "reason": MARK });
        json!({ "layer": "completion", "state": state, "checks": [], "verdict": verdict })
    };
    let (result, layers) = match name {
        "P" => ("passed", vec![layer("tests", "passed")]),
        "PU" => {
            let judge = judged("disputed", "unsure");
            ("passed", vec![layer("tests", "passed"), judge])
        }
        "F" => ("failed", vec![layer("tests", "failed")]),
        "J" => ("passed", vec![judged("passed", "done")]),
        "FJ" => ("failed", vec![judged("failed", "notDone")]),
        "D" => ("passed", vec![denied]),
        "PD" => ("passed", vec![denied, layer("constraints", "passed")]),
        "S" => ("stopped", vec![layer("tests", "stopped")]),
        "X" => ("cutOff", vec![layer("tests", "stopped")]),
        "C" => ("cancelled", vec![layer("tests", "stopped")]),
        "S0" => ("stopped", Vec::new()),
        "X0" => ("cutOff", Vec::new()),
        other => panic!("no run is called {other}"),
    };
    json!({ "run": number, "result": result, "startedAt": ENDED, "layers": layers })
}

/// The `gate` of a `finished` record with these runs, `P` after `F` as "F P", and O4's flag `none`.
fn gate_json(runs: &str) -> Value {
    let names: Vec<&str> = runs.split_whitespace().collect();
    if names.is_empty() {
        return json!({ "ran": false });
    }
    let failed = names.iter().filter(|name| name.starts_with('F')).count();
    let runs: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(n, name)| run_json(n + 1, name))
        .collect();
    json!({
        "ran": true,
        "runs": runs,
        "failedRuns": failed,
        "allowance": 2,
        "changedByChecks": [],
        "surface": { "flag": "none", "raisesFloor": false, "causes": [] },
        "testFilesAtStart": true,
        "cardAnswers": [],
    })
}

/// The record that ends a task: `how` is who finished it, or `abandoned`, `discarded`, `chatDeleted` or `legacy`; `agent0` made no commit.
pub fn end_record(id: &str, at: &str, how: &str, runs: &str, last_seq: u64) -> Value {
    let (by, closed_as, commit) = match how {
        "discarded" => {
            return json!({ "type": "discarded", "taskId": id, "at": at, "by": "user", "startCommit": COMMIT, "files": [], "flags": [], "seq": last_seq, "lastSeq": last_seq });
        }
        "chatDeleted" | "legacy" => {
            return json!({ "type": "ended", "taskId": id, "at": at, "reason": how, "lastSeq": last_seq });
        }
        "abandoned" => ("user", "abandoned", true),
        "harness" => ("harness", "done", false),
        "agent0" => ("agent", "done", false),
        by => (by, "done", true),
    };
    json!({
        "type": "finished",
        "taskId": id,
        "at": at,
        "by": by,
        "closedAs": closed_as,
        "startCommit": COMMIT,
        "commit": commit.then_some(COMMIT),
        "patchId": commit.then_some(COMMIT),
        "files": [{ "path": format!("{MARK}.ts"), "status": "modified" }],
        "skipped": [],
        "flags": [],
        "gate": gate_json(runs),
        "summary": format!("{MARK} summary"),
        "seq": last_seq,
        "lastSeq": last_seq,
    })
}

/// A review or bring-back record: `K` is Keep, `R` a pressed Bring back, `B` the files brought back, `H` held.
pub fn after_record(what: &str, tasks: &[&str], at: &str) -> Value {
    match what {
        "K" | "R" => {
            let answer = if what == "K" { "kept" } else { "broughtBack" };
            json!({ "type": "reviewAnswered", "cardId": tk(9_000), "taskIds": tasks, "answer": answer, "level": "approve", "riskyPaths": [], "at": at })
        }
        "B" => {
            json!({ "type": "broughtBack", "taskIds": tasks, "branch": format!("{MARK}-main"), "paths": [format!("{MARK}.ts")], "hashes": {}, "at": at })
        }
        "H" => {
            json!({ "type": "bringBackHeld", "taskIds": tasks, "reason": "changedSince", "paths": [format!("{MARK}.ts")], "at": at })
        }
        other => panic!("no record is called {other}"),
    }
}

/// Changes a JSON file as a whole.
pub fn edit(file: &Path, field: &str, to: Option<Value>) {
    let text = std::fs::read_to_string(file).expect("a file");
    let mut value = object(serde_json::from_str(&text).expect("JSON"));
    match to {
        Some(to) => value.insert(field.to_owned(), to),
        None => value.remove(field),
    };
    put(file, Value::Object(value).to_string());
}

/// A PC with chats on it and dream state beside them.
pub struct Pc {
    pub store: Store,
    pub nights: Nights,
    pub clock: Arc<Zone>,
}

impl Pc {
    pub fn new(label: &str) -> Self {
        Self::on(Nights::new(label))
    }

    pub fn on(nights: Nights) -> Self {
        let clock = Zone::new("2026-12-01T00:00:00Z");
        let store = Store::with_clock(&nights.home.lab.home, clock.clone());
        Self {
            store,
            nights,
            clock,
        }
    }

    /// TL as records: CH1 with TK1 closed so, and CH3 with the fillers.
    pub fn tl(label: &str, how: &str, runs: &str) -> (Self, ChatId, ChatId) {
        let pc = Self::new(label);
        let ch1 = pc.chat(PA);
        pc.task(&ch1, TK1, STARTED, ENDED, how, runs);
        let ch3 = pc.fillers(PA, 0);
        (pc, ch1, ch3)
    }

    /// A chat of the project whose tasks make 15, 16 and 17 Dec active.
    pub fn fillers(&self, project: &str, from: usize) -> ChatId {
        let chat = self.chat(project);
        for n in [15, 16, 17] {
            let at = |clock: &str| format!("2026-12-{n}T{clock}Z");
            let (start, end) = (at("05:00:00"), at("06:00:00"));
            self.task(&chat, &tk(from + n), &start, &end, "agent0", "");
        }
        chat
    }

    pub fn root(&self) -> &Path {
        &self.nights.home.lab.home
    }

    /// A new chat; each one's id sorts after the ones before it.
    pub fn chat(&self, project: &str) -> ChatId {
        self.clock.forward(Duration::from_secs(1));
        let made = self.store.create_chat(&prj(project), "C:\\work\\repo");
        made.expect("a chat").chat_id
    }

    pub fn append(&self, chat: &ChatId, at: &str, body: Value) -> u64 {
        self.clock.set(at);
        let stored = self.store.append_message(chat, &object(body));
        stored.expect("a message")
    }

    /// A message of the user, by its `seq`.
    pub fn say(&self, chat: &ChatId, at: &str) -> u64 {
        self.say_text(chat, at, "please go on")
    }

    pub fn say_text(&self, chat: &ChatId, at: &str, text: &str) -> u64 {
        let spans = json!([{ "text": format!("{MARK} {text}"), "origin": "typed" }]);
        self.append(
            chat,
            at,
            json!({ "type": "userMessage", "messageId": tk(8_000), "author": "user", "spans": spans }),
        )
    }

    pub fn finish_task(&self, chat: &ChatId, at: &str) -> u64 {
        self.append(
            chat,
            at,
            json!({ "type": "toolCall", "messageId": tk(8_001), "partIndex": 0, "callId": tk(8_002), "name": "finish_task", "args": { "summary": MARK } }),
        )
    }

    pub fn gate_started(&self, chat: &ChatId, at: &str, task: &str) -> u64 {
        self.append(
            chat,
            at,
            json!({ "type": "gateStarted", "taskId": task, "run": 1, "startedAt": at }),
        )
    }

    /// Records of the agent until the next one gets this `seq`.
    pub fn until(&self, chat: &ChatId, at: &str, seq: u64) {
        let last = self.store.last_seq(chat).expect("last seq");
        assert!(last < seq, "{seq} is past");
        for _ in last + 1..seq {
            let note =
                json!({ "type": "messageEnded", "messageId": tk(8_003), "finishReason": "stop" });
            self.append(chat, at, note);
        }
    }

    pub fn record(&self, chat: &ChatId, record: Value) {
        let stored = self.store.append_task(chat, &object(record));
        stored.expect("a task record");
    }

    pub fn open(&self, chat: &ChatId, task: &str, at: &str, request_seq: u64) {
        self.record(
            chat,
            json!({ "taskId": task, "startedAt": at, "requestSeq": request_seq, "systemPromptVersion": 4, "model": "a-model" }),
        );
    }

    /// A whole task: the user's message, its end in the chat, and its records.
    pub fn task(&self, chat: &ChatId, id: &str, start: &str, end: &str, how: &str, runs: &str) {
        self.task_with(chat, id, [start, end], how, runs, |_| ());
    }

    /// The same, with its last record changed.
    pub fn task_with(
        &self,
        chat: &ChatId,
        id: &str,
        [start, end]: [&str; 2],
        how: &str,
        runs: &str,
        change: impl FnOnce(&mut Value),
    ) {
        let first = self.say(chat, start);
        self.open(chat, id, start, first);
        if how.starts_with("agent") {
            self.finish_task(chat, end);
        }
        if !runs.is_empty() {
            self.gate_started(chat, end, id);
        }
        let last = self.append(chat, end, json!({ "type": "taskFinished", "taskId": id }));
        let mut record = end_record(id, end, how, runs, last);
        change(&mut record);
        self.record(chat, record);
    }

    /// One `run_shell` call in the product log.
    pub fn shell(&self, chat: &ChatId, task: &str, exit_code: Option<i32>, output: &str) {
        let record = json!({ "type": "toolCall", "taskId": task, "callId": tk(8_004), "name": "run_shell", "args": { "command": MARK }, "outcome": "ok", "fullResult": format!("{MARK} {output}"), "startedAt": STARTED, "durationMs": 5, "shell": "bash", "exitCode": exit_code, "timedOut": false, "stopped": false, "leftoversStopped": false });
        self.log(chat, record);
    }

    pub fn log(&self, chat: &ChatId, record: Value) {
        let stored = self.store.append_log(chat, &object(record));
        stored.expect("a log record");
    }

    pub fn delete(&self, chat: &ChatId, at: &str) {
        self.clock.set(at);
        self.store.delete_chat(chat).expect("delete");
    }

    /// Removes a chat's folder, as the purge 30 days after its delete does.
    pub fn purge(&self, chat: &ChatId) {
        std::fs::remove_dir_all(chat_dir(self.root(), chat)).expect("the chat's folder");
    }

    /// Makes a chat an onboarding one.
    pub fn onboard(&self, chat: &ChatId) {
        let meta = meta_path(self.root(), chat);
        edit(&meta, "kind", Some(json!("onboarding")));
    }

    pub fn file(&self, chat: &ChatId, name: &str) -> PathBuf {
        let of = match name {
            "tasks.jsonl" => tasks_path,
            "messages.jsonl" => messages_path,
            "log.jsonl" => log_path,
            "meta.json" => meta_path,
            "deleted.json" => deleted_path,
            other => panic!("no file is called {other}"),
        };
        of(self.root(), chat)
    }

    /// Puts a line that can't be read before the others, and gives back the bytes from before.
    pub fn damage(&self, chat: &ChatId, name: &str) -> Vec<u8> {
        let file = self.file(chat, name);
        let before = std::fs::read(&file).unwrap_or_default();
        let mut bytes = b"{broken\n".to_vec();
        bytes.extend(&before);
        bytes.extend(b"{\"v\":1,\"type\":\"started\",\"seq\":900}\n");
        put(&file, bytes);
        before
    }

    /// The store after a restart, so nothing is held from before.
    pub fn reopened(&self) -> Store {
        Store::with_clock(self.root(), self.clock.clone())
    }

    pub fn facts(&self, now: &str) -> Facts {
        self.clock.set(now);
        let state = self.nights.state();
        Facts::read(&self.reopened(), &state, &*self.clock).expect("the facts")
    }

    /// A run at `now` that reads the chats, has heard everything, and never looks in git.
    pub fn night(&self, now: &str) -> Vec<Change> {
        let facts = self.facts(now);
        self.night_with(&facts, &all_read(&facts), &Evidence::default())
    }

    pub fn night_with(&self, facts: &Facts, heard: &Heard, evidence: &Evidence) -> Vec<Change> {
        self.nights.night(facts, heard, evidence, &self.clock)
    }
}
