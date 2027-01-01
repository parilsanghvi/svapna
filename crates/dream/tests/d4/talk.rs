//! A chat as a list of turns, the same chat as the code under test holds it, and answers to it with what every check of one must hold to.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::{Range, RangeInclusive};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_dream::reading::{
    Chat, Checked, Form, Input, Known, Memories, Message, Observation, Outline, Reading, Reason,
    Said, Span, Task, Unusable, check,
};
use svapna_dream::{Label, Origin, Question, Why};
use svapna_memory::{NodeId, RedactionValues};
use svapna_store::rfc3339_utc;

use crate::h::log_lines;
use crate::lab::{CH1, K3, P8, TK1, TK2, chat, node_id, time};
use crate::nodes::PA;
use crate::oracle;
use crate::rec::{STARTED, prj, tk};

/// The third memory of the cases.
pub const T5: &str = "t5v6w7y8";
/// The value of the held key, and of the token.
pub const HK: &str = "svk-test-9f8e7d6c5b4a3210";
pub const GH: &str = "ght-test-aaaabbbbccccdddd";
pub const PK: &str = "-----BEGIN RSA PRIVATE KEY-----";
/// In every answer, and nowhere else (NORAW).
pub const RAW: &str = "RAW-7f3a";
/// The version of the prompt and the rules.
pub const LOGIC: &str = "2";
pub const HINTS: [&str; 3] = ["standing_rule", "everywhere", "corrects_agent"];

/// The agent's texts of T-D4-34.
pub const AQ: &str = "I can squash the commits. Should I always squash before merging?";
pub const AS: &str = "The upload now retries three times.";
pub const AE: &str = "Shall I start?\n\nI found two call sites and changed both.";
pub const AU: &str = "See https://example.com/a?b=1 for the list.";

/// How a task ended, and what svapna counted.
#[derive(Debug, Clone)]
pub struct Ended {
    pub label: Label,
    pub runs: usize,
    pub failed: u32,
    pub kept: bool,
    pub undone: bool,
    pub files: usize,
    /// Each command that failed, and how often.
    pub failing: Vec<(String, u32)>,
}

impl Default for Ended {
    /// One passed gate run and one file.
    fn default() -> Self {
        Self {
            label: Label::PassedFirst,
            runs: 1,
            failed: 0,
            kept: false,
            undone: false,
            files: 1,
            failing: Vec::new(),
        }
    }
}

impl Ended {
    pub fn failing(commands: &[(&str, u32)]) -> Self {
        let own = |(command, times): &(&str, u32)| ((*command).to_owned(), *times);
        Self {
            failing: commands.iter().map(own).collect(),
            ..Self::default()
        }
    }
}

/// The memories in front of a task.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    pub shown: &'static [&'static str],
    pub opened: &'static [&'static str],
    pub declared: &'static [&'static str],
}

/// One record of a chat.
#[derive(Debug, Clone)]
pub enum Turn {
    /// The user's spans, each with the origin that is stored for it.
    User(Vec<(String, String)>),
    Agent(String),
    /// svapna stopped the agent for repeating a call that fails.
    Stop,
    Close(Ended),
    /// A record as it stands, which only the store gets.
    Raw(Value),
}

/// The turns of a chat, each with its own `seq` from 1 on; a user message opens a task when none is open.
#[derive(Debug, Clone, Default)]
pub struct Script {
    pub turns: Vec<Turn>,
    pub seen: BTreeMap<usize, Seen>,
}

pub fn task_id(at: usize) -> String {
    match at {
        0 => TK1.to_owned(),
        1 => TK2.to_owned(),
        _ => tk(at + 1),
    }
}

/// When a record is stored, one second after the one before it.
pub fn at(seq: u64) -> SystemTime {
    time(STARTED) + Duration::from_secs(seq)
}

pub fn ids(list: &[&str]) -> Vec<NodeId> {
    list.iter().map(|id| node_id(id)).collect()
}

/// A character `n` times.
pub fn fill(c: char, n: usize) -> String {
    std::iter::repeat_n(c, n).collect()
}

impl Script {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn turn(mut self, turn: Turn) -> Self {
        self.turns.push(turn);
        self
    }

    pub fn typed(self, text: &str) -> Self {
        self.says(&[("typed", text)])
    }

    pub fn pasted(self, text: &str) -> Self {
        self.says(&[("pasted", text)])
    }

    pub fn says(self, spans: &[(&str, &str)]) -> Self {
        let own = |(origin, text): &(&str, &str)| ((*origin).to_owned(), (*text).to_owned());
        self.turn(Turn::User(spans.iter().map(own).collect()))
    }

    pub fn agent(self, text: &str) -> Self {
        self.turn(Turn::Agent(text.to_owned()))
    }

    pub fn raw(self, record: Value) -> Self {
        self.turn(Turn::Raw(record))
    }

    pub fn close(self) -> Self {
        self.ended(Ended::default())
    }

    pub fn ended(self, ended: Ended) -> Self {
        self.turn(Turn::Close(ended))
    }

    /// What the task at this place, from 0, was shown, opened and declared.
    pub fn saw(mut self, task: usize, seen: Seen) -> Self {
        self.seen.insert(task, seen);
        self
    }

    pub fn last(&self) -> u64 {
        u64::try_from(self.turns.len()).expect("small")
    }

    /// Each turn with its `seq`, and the task it belongs to; none outside one.
    pub fn walk(&self) -> impl Iterator<Item = (u64, Option<usize>, &Turn)> {
        let (mut started, mut open) = (0, false);
        self.turns.iter().zip(1..).map(move |(turn, seq)| {
            if matches!(turn, Turn::User(_)) && !open {
                open = true;
                started += 1;
            }
            let task = open.then(|| started - 1);
            if matches!(turn, Turn::Close(_)) {
                open = false;
            }
            (seq, task, turn)
        })
    }

    /// The chat as the code under test holds it, without a store.
    pub fn plain(&self) -> Chat {
        let mut messages = Vec::new();
        let mut tasks: Vec<Task> = Vec::new();
        let mut stops = BTreeMap::<usize, u32>::new();
        for (seq, task, turn) in self.walk() {
            if let Some(task) = task
                && task == tasks.len()
            {
                let seen = self.seen.get(&task).copied().unwrap_or_default();
                tasks.push(Task {
                    id: task_id(task),
                    first: seq,
                    last: None,
                    shown: ids(seen.shown),
                    opened: ids(seen.opened),
                    declared: ids(seen.declared),
                    outline: None,
                });
            }
            let said = match turn {
                Turn::User(spans) => {
                    let own = |(origin, text): &(String, String)| Span {
                        text: text.clone(),
                        typed: origin == "typed",
                    };
                    Said::User(spans.iter().map(own).collect())
                }
                Turn::Agent(text) => Said::Agent(text.clone()),
                Turn::Stop => {
                    *stops.entry(task.expect("an open task")).or_default() += 1;
                    continue;
                }
                Turn::Close(ended) => {
                    let at = task.expect("an open task");
                    let stops = stops.get(&at).copied().unwrap_or(0);
                    tasks[at].last = Some(seq);
                    tasks[at].outline = Some(outline(ended, stops));
                    continue;
                }
                Turn::Raw(_) => continue,
            };
            let at = Some(at(seq));
            messages.push(Message { seq, at, said });
        }
        Chat {
            id: chat(CH1),
            project: prj(PA),
            messages,
            tasks,
        }
    }
}

fn outline(ended: &Ended, loop_stops: u32) -> Outline {
    let twice = ended.failing.iter().filter(|(_, times)| *times > 1);
    Outline {
        label: ended.label,
        gate_runs: ended.runs,
        failed_runs: ended.failed,
        loop_stops,
        outside_failed: 0,
        discarded: ended.label == Label::Discarded,
        kept: ended.kept,
        undone: ended.undone,
        files: ended.files,
        commands: twice.map(|(command, _)| command.clone()).collect(),
    }
}

/// Every place of a value that may not be shown, as an agent call hides it.
pub fn hide(text: &str, values: &[(String, String)]) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    for (name, value) in values {
        let marker = format!("[redacted:{name}]");
        let places = text.match_indices(value.as_str());
        found.extend(places.map(|(at, _)| (at..at + value.len(), marker.clone())));
    }
    found.sort_by_key(|(place, _)| place.start);
    found
}

/// The three memories of the cases, by their ids.
pub fn memories() -> Memories {
    let known = |title: &str, summary: &str, hint: &str| Known {
        title: title.to_owned(),
        summary: summary.to_owned(),
        hint: hint.to_owned(),
    };
    let rows = [
        (
            K3,
            known(
                "Package manager",
                "This project uses pnpm.",
                "When you install or run packages.",
            ),
        ),
        (
            P8,
            known("Merges", "Squash before merging.", "When you merge."),
        ),
        (
            T5,
            known("Test folders", "Beside the code.", "When you add a test."),
        ),
    ];
    Memories {
        project: prj(PA),
        known: rows.map(|(id, known)| (node_id(id), known)).into(),
    }
}

pub fn overlap(earlier: &str, later: Option<&str>) -> Question {
    Question {
        earlier: earlier.to_owned(),
        later: later.map(str::to_owned),
        why: Why::Overlap,
    }
}

pub fn keep(earlier: &str) -> Question {
    Question {
        earlier: earlier.to_owned(),
        later: None,
        why: Why::Kept,
    }
}

/// A chat with all that stands beside it when it is read.
pub struct Case {
    pub script: Script,
    pub chat: Chat,
    pub memories: Memories,
    pub questions: Vec<Question>,
    pub requests: BTreeMap<String, String>,
    /// What is hidden from the model.
    pub hidden: Vec<(String, String)>,
    /// What no kept text may hold.
    pub held: Vec<(String, String)>,
    /// The paths on the default branch.
    pub main: Vec<String>,
    /// The paths that were looked for there.
    pub asked: RefCell<Vec<String>>,
    pub form: Form,
    /// The part that is read; the whole chat when none is named.
    pub part: Option<RangeInclusive<u64>>,
}

impl From<Script> for Case {
    fn from(script: Script) -> Self {
        let chat = script.plain();
        Self::with_chat(script, chat)
    }
}

impl Case {
    pub fn with_chat(script: Script, chat: Chat) -> Self {
        Self {
            script,
            chat,
            memories: memories(),
            questions: Vec::new(),
            requests: BTreeMap::new(),
            hidden: Vec::new(),
            held: Vec::new(),
            main: Vec::new(),
            asked: RefCell::default(),
            form: Form::Whole,
            part: None,
        }
    }

    /// One question, and what the user typed to start the earlier task.
    pub fn ask(mut self, question: Question, request: Option<&str>) -> Self {
        let request = request.map(|text| (question.earlier.clone(), text.to_owned()));
        self.requests.extend(request);
        self.questions.push(question);
        self
    }

    /// The held key and the token are known to svapna.
    pub fn with_secrets(mut self) -> Self {
        self.hidden = vec![
            ("svapna key".to_owned(), HK.to_owned()),
            ("GITHUB_TOKEN".to_owned(), GH.to_owned()),
        ];
        self.held.clone_from(&self.hidden);
        self
    }

    pub fn on_main(mut self, paths: &[&str]) -> Self {
        self.main = paths.iter().map(|path| (*path).to_owned()).collect();
        self
    }

    pub fn part(mut self, part: RangeInclusive<u64>) -> Self {
        self.part = Some(part);
        self
    }

    pub fn form(mut self, form: Form) -> Self {
        self.form = form;
        self
    }

    pub fn reading<T>(&self, f: impl FnOnce(&Reading<'_>) -> T) -> T {
        let questions = |_: u64, _: u64| self.questions.clone();
        let redact = |text: &str| hide(text, &self.hidden);
        let reading = Reading::new(
            &self.chat,
            &self.memories,
            &questions,
            &self.requests,
            &redact,
        );
        let Ok(reading) = reading else {
            panic!("the memories are the project's own");
        };
        f(&reading)
    }

    pub fn input(&self) -> Input {
        let part = self.part.clone().unwrap_or(1..=self.script.last().max(1));
        self.reading(|reading| reading.render(&part, self.form))
    }

    pub fn text(&self) -> String {
        self.input().text().to_owned()
    }

    /// The check of an answer as the model sent it.
    pub fn check_text(&self, answer: &str) -> Result<Checked, Unusable> {
        let input = self.input();
        let values = RedactionValues::new(self.held.clone());
        let exists = |path: &str| {
            self.asked.borrow_mut().push(path.to_owned());
            self.main.iter().any(|known| known == path)
        };
        let run = || check(answer, &input, &self.chat, &values, &exists, LOGIC);
        let (checked, lines) = log_lines(run);
        let Ok(checked) = checked else {
            assert_eq!(lines, [] as [&str; 0], "an answer that can't be used");
            return Err(Unusable);
        };
        assert_eq!(lines.len(), 1, "one line for a part: {lines:?}");
        assert!(!lines[0].contains(RAW), "{}", lines[0]);
        let stored = serde_json::to_string(&checked).expect("JSON");
        assert!(!stored.contains(RAW), "{stored}");
        for one in &checked.observations {
            let said = one.claim.iter().chain(&one.path);
            for text in said.chain([&one.applies_when]) {
                let is_words = text.len() > 8;
                assert!(
                    !is_words || !lines[0].contains(text.as_str()),
                    "{}",
                    lines[0]
                );
            }
            for cited in &one.citations {
                let want = oracle::origin_of(&self.script, cited);
                assert_eq!(cited.origin, want, "{cited:?}");
                assert!(oracle::is_in_its_span(&self.script, cited), "{cited:?}");
                let mut before = self.chat.messages.iter();
                let sent = before.rfind(|message| message.seq <= cited.message);
                let sent = sent.and_then(|message| message.at);
                assert_eq!(cited.sent, sent.map(rfc3339_utc), "{cited:?}");
            }
        }
        Ok(checked)
    }

    pub fn check(&self, answer: &Value) -> Checked {
        let mut answer = answer.clone();
        answer["raw"] = json!(RAW);
        let checked = self.check_text(&answer.to_string());
        let checked = checked.expect("an answer of the right form");
        let entries = ["observations", "bad_tasks", "answers"]
            .map(|list| answer[list].as_array().map_or(0, Vec::len));
        let kept = checked.observations.len() + checked.suspects.len() + checked.answers.len();
        let dropped: u32 = checked.dropped.values().sum();
        let dropped = usize::try_from(dropped).expect("small");
        assert_eq!(
            kept + dropped,
            entries.iter().sum::<usize>(),
            "{:?}",
            checked.dropped
        );
        checked
    }

    /// The observation as it is kept, or the one reason it isn't.
    pub fn one(&self, observation: Value) -> Result<Observation, Reason> {
        self.trimmed(observation).map(|(kept, _)| kept)
    }

    /// The same, with what was taken out of it.
    pub fn trimmed(&self, observation: Value) -> Result<(Observation, Vec<Reason>), Reason> {
        let mut checked = self.check(&answer([observation]));
        let list = |counts: &BTreeMap<Reason, u32>| -> Vec<Reason> {
            let each = |(reason, times): (&Reason, &u32)| {
                std::iter::repeat_n(*reason, usize::try_from(*times).expect("small"))
            };
            counts.iter().flat_map(each).collect()
        };
        let (dropped, trimmed) = (list(&checked.dropped), list(&checked.trimmed));
        if let Some(kept) = checked.observations.pop() {
            return Ok((kept, trimmed));
        }
        assert_eq!(trimmed, [], "nothing is taken out of what isn't kept");
        Err(dropped[0])
    }

    /// One `bad_tasks` entry.
    pub fn bad(&self, entry: &Value) -> Checked {
        self.check(&json!({ "observations": [], "bad_tasks": [entry], "answers": [] }))
    }

    /// One `answers` entry.
    pub fn answered(&self, entry: &Value) -> Checked {
        self.check(&json!({ "observations": [], "bad_tasks": [], "answers": [entry] }))
    }
}

// ANS

/// An observation with the fields a case doesn't name.
pub fn obs(kind: &str, claim: &str, cites: &[(&str, &str)]) -> Value {
    json!({
        "kind": kind,
        "claim": claim,
        "applies_when": "When working in this project.",
        "standing_rule": false,
        "everywhere": false,
        "corrects_agent": false,
        "citations": cites.iter().map(|(id, quote)| cite(id, quote)).collect::<Vec<_>>(),
    })
}

pub fn cite(message: &str, quote: &str) -> Value {
    json!({ "message": message, "quote": quote })
}

/// The object with these fields in place of its own.
pub fn with(mut object: Value, fields: Value) -> Value {
    let Value::Object(fields) = fields else {
        panic!("not an object: {fields}");
    };
    for (name, value) in fields {
        object[name.as_str()] = value;
    }
    object
}

/// All three hints as the model would like them.
pub fn hinted(object: Value) -> Value {
    let hints = json!({ "standing_rule": true, "everywhere": true, "corrects_agent": true });
    with(object, hints)
}

pub fn answer(observations: impl IntoIterator<Item = Value>) -> Value {
    let observations: Vec<Value> = observations.into_iter().collect();
    json!({ "observations": observations, "bad_tasks": [], "answers": [] })
}

pub fn bad_task(task: &str, cause: &str, message: &str, quote: &str) -> Value {
    json!({ "task": task, "cause": cause, "user_said_wrong": false, "citation": cite(message, quote) })
}

pub fn hints(one: &Observation) -> [bool; 3] {
    [one.standing_rule, one.everywhere, one.corrects_agent]
}

pub fn origins(one: &Observation) -> Vec<Origin> {
    one.citations.iter().map(|cited| cited.origin).collect()
}

/// The lines of a golden text, each with its end.
pub fn lines(all: &[&str]) -> String {
    all.iter().map(|line| format!("{line}\n")).collect()
}
