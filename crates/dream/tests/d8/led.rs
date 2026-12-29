//! LED, which writes `ledger.jsonl` line by line from task strings, and REPORT, which reads it with svapna's code and holds every answer against MODEL.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_dream::helping::{Compared, Records, Table};
use svapna_store::rfc3339_utc_seconds;

use crate::lab::Home;
use crate::model;
use crate::nodes::{PA, PB};

pub const HELIUM: &str = "6a5ec930";
pub const HYDROGEN: &str = "9eb90f39";
pub const PNPM: &str = "pnpm0001";

const DAY: u64 = 86_400;
/// Midnight of 1 Dec 2026 in India, day 1.
const FIRST: u64 = 1_796_063_400;

/// So many seconds after local midnight of day `day`.
pub fn at(day: usize, clock: &str) -> u64 {
    let (hours, minutes) = clock.split_once(':').expect("a clock");
    let number = |text: &str| text.parse::<u64>().expect("a number");
    let day = u64::try_from(day).expect("small");
    FIRST + (day - 1) * DAY + number(hours) * 3600 + number(minutes) * 60
}

pub fn utc(seconds: u64) -> String {
    rfc3339_utc_seconds(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

/// The local day of a time.
fn day_of(seconds: u64) -> String {
    utc(seconds + 19_800)[..10].to_owned()
}

/// The night of day `day`.
pub fn night(day: usize) -> u64 {
    at(day, "22:40")
}

pub fn run_id(n: usize) -> String {
    format!("019b0000-0000-7000-8000-{n:012}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum On {
    /// The newest dream before it started.
    Newest,
    /// The dream with this place, from 0 on.
    Dream(usize),
    None,
    Unknown,
}

/// When something is written down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    At(u64),
    /// For `seen` the night of the task's day, for a label the last run.
    Usual,
    Never,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub project: String,
    pub started: u64,
    pub letter: char,
    pub on: On,
    pub calls: Option<u64>,
    pub model: &'static str,
    pub prompt: u64,
    pub thinking: Option<&'static str>,
    pub shown: Vec<&'static str>,
    pub opened: Vec<&'static str>,
    pub declared: Vec<&'static str>,
    pub seen: When,
    pub labelled: When,
}

#[derive(Clone, Debug)]
pub struct Dream {
    pub at: u64,
    pub logic: u64,
    /// The lists, by scope.
    pub scopes: BTreeMap<String, Value>,
}

/// A day with tasks, dreams at night, and changes by the user, as they become lines.
#[derive(Clone, Debug, Default)]
pub struct Led {
    pub tasks: Vec<Task>,
    pub dreams: Vec<Dream>,
    pub edits: Vec<(u64, Vec<String>)>,
    /// Labels come on the third night after each task, not in the last run.
    pub nightly: bool,
}

pub fn scope_of(name: &str) -> String {
    match name {
        "PA" => PA.to_owned(),
        "PB" => PB.to_owned(),
        other => other.to_owned(),
    }
}

fn facts_of(letter: char) -> (&'static str, bool, bool) {
    match letter {
        'P' => ("passedFirst", true, false),
        'R' => ("passedAfterRetry", true, false),
        'C' => ("corrected", true, false),
        'F' => ("failed", true, false),
        'c' => ("corrected", false, false),
        'n' => ("noSignal", false, false),
        'v' => ("reviewedClean", false, false),
        'k' => ("noSignal", true, false),
        'u' => ("noSignal", false, true),
        'w' => ("noSignal", true, true),
        'f' => ("failed", true, true),
        'a' => ("abandoned", true, false),
        'd' => ("discarded", false, false),
        other => panic!("no task is called {other}"),
    }
}

/// `P*30 |D| (Pn)*20` with every repetition written out: letters, and the words between bars.
fn spelled(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last: Range<usize> = 0..0;
    let mut chars = text.chars().peekable();
    let mut open = None;
    while let Some(c) = chars.next() {
        match c {
            ' ' => {}
            '|' => {
                let word: String = chars.by_ref().take_while(|c| *c != '|').collect();
                out.push(word);
            }
            '(' => open = Some(out.len()),
            ')' => last = open.take().expect("an open bracket")..out.len(),
            '*' => {
                let mut times = String::new();
                while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                    times.push(digit);
                }
                let part = out[last.clone()].to_vec();
                for _ in 1..times.parse().expect("a number") {
                    out.extend(part.iter().cloned());
                }
            }
            c => {
                out.push(c.to_string());
                last = out.len() - 1..out.len();
            }
        }
    }
    out
}

impl Led {
    /// SER: five tasks of PA a day from day 1 on.
    pub fn ser(text: &str) -> Self {
        Self::default().and("PA", text)
    }

    /// The same for another project, at the same times.
    pub fn and(mut self, project: &str, text: &str) -> Self {
        let (mut day, mut hour) = (1, 0);
        let mut slept = 0;
        for word in spelled(text) {
            if word.starts_with('D') {
                // The night of the last task's day, or of the next when that one has its dream.
                let tonight = if hour == 0 && day - 1 > slept {
                    day - 1
                } else {
                    day
                };
                if tonight == day {
                    (day, hour) = (day + 1, 0);
                }
                slept = tonight;
                self.dream(night(tonight), &word);
            } else if word.starts_with('U') {
                let scope = word.split_once(' ').map_or("PA", |(_, scope)| scope);
                let next = at(day, "09:00") + hour * 3600;
                self.edits.push((next - 1800, vec![scope_of(scope)]));
            } else {
                let letter = word.chars().next().expect("a letter");
                let started = at(day, "09:00") + hour * 3600;
                self.task(project, started, letter);
                hour += 1;
                if hour == 5 {
                    (day, hour) = (day + 1, 0);
                }
            }
        }
        self
    }

    pub fn task(&mut self, project: &str, started: u64, letter: char) -> &mut Task {
        self.tasks.push(Task {
            project: scope_of(project),
            started,
            letter,
            on: On::Newest,
            calls: Some(10),
            model: HELIUM,
            prompt: 6,
            thinking: Some("high"),
            shown: Vec::new(),
            opened: Vec::new(),
            declared: Vec::new(),
            seen: When::Usual,
            labelled: When::Usual,
        });
        self.tasks.last_mut().expect("the task")
    }

    /// `D`, `D user`, `D PB`, `D none`, each also with `logic2`.
    pub fn dream(&mut self, at: u64, words: &str) -> &mut Dream {
        let mut dream = Dream {
            at,
            logic: 1,
            scopes: BTreeMap::new(),
        };
        let mut scope = "PA";
        for word in words.split(' ').skip(1) {
            match word.strip_prefix("logic") {
                Some(logic) => dream.logic = logic.parse().expect("a number"),
                None => scope = word,
            }
        }
        if scope != "none" {
            let lists = json!({ "promoted": [PNPM] });
            dream.scopes.insert(scope_of(scope), lists);
        }
        self.dreams.push(dream);
        self.dreams.last_mut().expect("the dream")
    }

    /// The task with this place, from 1 on, among those after the first dream.
    pub fn after(&mut self, n: usize) -> &mut Task {
        let first = self.dreams[0].at;
        let mut later = self.tasks.iter_mut().filter(|task| task.started > first);
        later.nth(n - 1).expect("the task")
    }

    pub fn change_after(&mut self, range: Range<usize>, change: impl Fn(&mut Task)) {
        for n in range {
            change(self.after(n));
        }
    }

    /// The third night after the last task.
    pub fn last_run(&self) -> u64 {
        let starts = self.tasks.iter().map(|task| task.started);
        let last = starts.chain(self.dreams.iter().map(|d| d.at)).max();
        last.map_or(night(1), |last| night_after(last, 3))
    }

    pub fn run_of(&self, dream: usize) -> String {
        let runs = self.runs();
        let place = runs.iter().position(|at| *at == self.dreams[dream].at);
        run_id(place.expect("its run"))
    }

    fn seen_at(task: &Task) -> Option<u64> {
        match task.seen {
            When::At(at) => Some(at),
            When::Usual => Some(night_after(task.started, 0)),
            When::Never => None,
        }
    }

    fn labelled_at(&self, task: &Task) -> Option<u64> {
        match task.labelled {
            When::At(at) => Some(at),
            When::Usual if self.nightly => Some(night_after(task.started, 3)),
            When::Usual => Some(self.last_run()),
            When::Never => None,
        }
    }

    fn runs(&self) -> Vec<u64> {
        let own = self.tasks.iter();
        let own = own.flat_map(|task| [Self::seen_at(task), self.labelled_at(task)]);
        let mut runs: BTreeSet<u64> = own.flatten().collect();
        runs.extend(self.dreams.iter().map(|dream| dream.at));
        if !runs.is_empty() || !self.edits.is_empty() {
            runs.insert(self.last_run());
        }
        runs.into_iter().collect()
    }

    /// The lines, run by run.
    pub fn lines(&self) -> Vec<Value> {
        let runs = self.runs();
        let mut days: BTreeSet<(u64, &str)> = BTreeSet::new();
        for task in &self.tasks {
            days.insert((night_after(task.started, 0) + 4800, &task.project));
        }
        let seen: Vec<_> = self.tasks.iter().map(Self::seen_at).collect();
        let labelled: Vec<_> = self
            .tasks
            .iter()
            .map(|task| self.labelled_at(task))
            .collect();
        let mut all = Vec::new();
        for (n, now) in runs.iter().enumerate() {
            let run = run_id(n);
            let since = n.checked_sub(1).map_or(0, |n| runs[n]);
            let is_now =
                |time: u64| (since < time && time <= *now) || (n + 1 == runs.len() && time > *now);
            let mut line = |key: String, event: Value| {
                all.push(json!({"v": 1, "key": key, "at": utc(*now), "by": run, "event": event}));
            };
            for (place, task) in self.tasks.iter().enumerate() {
                if seen[place] == Some(*now) {
                    let task_id = task_id(place);
                    let event = json!({"kind": "seen", "project": task.project, "task": task_id, "started": utc(task.started), "ended": day_of(task.started)});
                    line(format!("seen:{task_id}"), event);
                }
            }
            for (end, project) in days.iter().filter(|(end, _)| is_now(*end)) {
                let day = day_of(end - 4800);
                let event = json!({"kind": "day", "project": project, "day": day});
                line(format!("day:{project}:{day}"), event);
            }
            for (place, (time, scopes)) in self.edits.iter().enumerate() {
                if is_now(*time) {
                    let event =
                        json!({"kind": "userChanged", "time": utc(*time), "scopes": scopes});
                    line(format!("userChanged:{place:040x}"), event);
                }
            }
            for (place, task) in self.tasks.iter().enumerate() {
                if labelled[place] == Some(*now) {
                    let task_id = task_id(place);
                    line(format!("label:{task_id}"), label_of(task, &task_id));
                    line(
                        format!("taskMemory:{task_id}"),
                        self.memory_of(task, &task_id),
                    );
                }
            }
            for dream in self.dreams.iter().filter(|dream| dream.at == *now) {
                let event = json!({"kind": "dreamed", "model": HELIUM, "logic": dream.logic, "scopes": dream.scopes});
                line(format!("dreamed:{run}"), event);
            }
        }
        all
    }

    fn memory_of(&self, task: &Task, id: &str) -> Value {
        let (_, gate, unread) = facts_of(task.letter);
        let newest = || {
            self.dreams
                .iter()
                .rposition(|dream| dream.at < task.started)
        };
        let dream = match task.on {
            On::None => None,
            On::Unknown => Some("unknown".to_owned()),
            On::Dream(n) => Some(self.run_of(n)),
            On::Newest => newest().map(|n| self.run_of(n)),
        };
        json!({
            "kind": "taskMemory", "project": task.project, "task": id, "started": utc(task.started),
            "gate": gate, "unread": unread, "dream": dream, "shown": task.shown,
            "opened": task.opened, "declared": task.declared, "modelCalls": task.calls,
            "model": task.model, "prompt": task.prompt, "thinking": task.thinking,
        })
    }

    pub fn text(&self) -> String {
        joined(&self.lines())
    }

    /// REPORT of it, held against MODEL.
    pub fn report(&self, label: &str) -> Report {
        Report::of(label, &self.text())
    }
}

/// 22:40 local on the day `days` after the one of `time`; a night after midnight belongs to its own day.
fn night_after(time: u64, days: u64) -> u64 {
    FIRST + ((time - FIRST) / DAY + days) * DAY + 81_600
}

pub fn task_id(place: usize) -> String {
    format!("3ea14f85-7d60-4c31-ae94-{place:012}")
}

fn label_of(task: &Task, id: &str) -> Value {
    json!({
        "kind": "label", "project": task.project, "chat": crate::lab::CH1, "task": id,
        "label": facts_of(task.letter).0, "ended": day_of(task.started), "failedRuns": 0,
        "weakened": false, "failedCommands": 0,
    })
}

pub fn joined(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// What svapna says of a ledger.
#[derive(Clone, Debug)]
pub struct Report {
    pub text: String,
    pub table: Table,
    /// MODEL's numbers of the same ledger.
    pub numbers: model::Numbers,
}

pub fn read(home: &Home) -> Records {
    let read = Records::read(home.lab.home.clone(), &*home.fc);
    read.unwrap_or_else(|e| panic!("the ledger: {e}"))
}

impl Report {
    pub fn of(label: &str, ledger: &str) -> Self {
        let name = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let home: String = label.chars().map(name).collect();
        Self::in_home(&Home::bare(&home), label, ledger)
    }

    /// Writes the ledger into this home, reads it, and holds the answers against MODEL and the rules for every case.
    pub fn in_home(home: &Home, label: &str, ledger: &str) -> Self {
        home.write("ledger.jsonl", ledger);
        let records = read(home);
        let (text, table) = (records.report(), records.table());
        let numbers = model::numbers(ledger);
        assert_same(label, &text, &numbers.text());
        assert_same(label, &said(&table), &numbers.answer());
        assert_counted(&text);
        assert_once(ledger);
        Self {
            text,
            table,
            numbers,
        }
    }

    /// The lines of the n-th dream's block, from 1 on, without its first.
    pub fn block(&self, n: usize) -> Vec<String> {
        let blocks = self.text.split("\n\n").filter(|b| b.starts_with("dream "));
        let block = blocks.collect::<Vec<_>>()[n - 1];
        block.lines().skip(1).map(str::to_owned).collect()
    }

    /// The two rates of the n-th dream's block.
    pub fn rates(&self, n: usize) -> [String; 2] {
        ["passed the first time", "not corrected"].map(|rate| {
            let start = format!("  {rate}: ");
            let lines = self.block(n);
            let mut own = lines.iter().filter_map(|line| line.strip_prefix(&start));
            own.next().expect("the rate").to_owned()
        })
    }

    /// The two rates of a project's block.
    pub fn project(&self, project: &str) -> [String; 2] {
        let start = format!("project {}\n", scope_of(project));
        let mut blocks = self.text.split("\n\n");
        let block = blocks.find(|block| format!("{block}\n").starts_with(&start));
        let block = block.unwrap_or_else(|| panic!("no {project}: {}", self.text));
        let mut lines = block.lines().skip(1);
        ["passed the first time", "not corrected"].map(|rate| {
            let line = lines.next().expect("a rate");
            let line = line.strip_prefix(&format!("  {rate}: "));
            line.expect("its name").to_owned()
        })
    }

    pub fn dreams(&self) -> usize {
        self.text.matches("\ndream ").count()
    }

    /// `n of m` after a dream, and after a day without a promotion.
    pub fn drops(&self) -> (String, String) {
        let line = self.text.lines().last().expect("a line");
        let rest = line.strip_prefix("  a drop of 25 points: after a dream ");
        let both = rest.and_then(|rest| rest.split_once(", after a day without a promotion "));
        let (dreams, days) = both.expect("the last line");
        (dreams.to_owned(), days.to_owned())
    }
}

/// The user's answer in MODEL's words.
pub fn said(table: &Table) -> String {
    let mut out = String::new();
    for window in &table.windows {
        let rates = [window.passed_first, window.not_corrected].map(|rate| match rate {
            Compared::NoTests => "noTests".to_owned(),
            Compared::TooFew => "tooFew".to_owned(),
            Compared::Rates { before, after } => {
                let [before, after] =
                    [before, after].map(|s| format!("{}/{} {}%", s.n, s.of, s.percent()));
                format!("{before} then {after}")
            }
        });
        let (run, at, project) = (&window.run, &window.at, &window.project);
        out.push_str(&format!("{run} {at} {project}: {}\n", rates.join(" | ")));
    }
    let drops = table.drops.map_or("none".to_owned(), |(dreams, days)| {
        format!("{} of {}, {} of {}", dreams.n, dreams.of, days.n, days.of)
    });
    let (compared, cut, filling) = (table.compared, table.cut, table.filling);
    out + &format!("compared {compared}, cut {cut}, filling {filling}, drops {drops}\n")
}

fn assert_same(label: &str, svapna: &str, model: &str) {
    if svapna == model {
        return;
    }
    let mut lines = svapna.lines().zip(model.lines());
    let first = lines.find(|(one, other)| one != other);
    panic!(
        "{label}: svapna and MODEL differ first in {first:#?}\nsvapna:\n{svapna}\nMODEL:\n{model}"
    );
}

/// COUNTED: a percentage stands right behind its two counts.
fn assert_counted(text: &str) {
    for (place, _) in text.match_indices('%') {
        let before: Vec<&str> = text[..place].rsplitn(5, ' ').collect();
        let [percent, all, of, good, _] = before[..] else {
            panic!("{text}");
        };
        let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let is_so = percent.strip_prefix('(').is_some_and(is_number)
            && is_number(all)
            && of == "of"
            && is_number(good);
        assert!(
            is_so,
            "a percentage without its counts: {}",
            &text[..=place]
        );
    }
}

/// ONCE: each key is on one line.
fn assert_once(ledger: &str) {
    let mut keys = BTreeSet::new();
    for line in ledger.lines() {
        let line: Value = serde_json::from_str(line).expect("a line");
        let key = line["key"].to_string();
        assert!(keys.insert(key.clone()), "{key} twice");
    }
}
