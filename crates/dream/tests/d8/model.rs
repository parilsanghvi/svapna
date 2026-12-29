//! MODEL: WO1 to WO6 and the report's text, written from the spec before the code was read. It reads the ledger's lines itself and shares nothing with svapna.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// India's zone, in seconds.
pub const ZONE: i64 = 19_800;

const DAY: i64 = 86_400;

/// Seconds since 1970 of an RFC 3339 time in UTC; parts of a second are kept as nanoseconds.
pub fn moment(text: &str) -> (i64, u32) {
    let number = |from: usize, to: usize| text[from..to].parse::<i64>().expect("a number");
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let clock = number(11, 13) * 3600 + number(14, 16) * 60 + number(17, 19);
    let rest = text[19..].strip_suffix('Z').expect("UTC");
    let part = rest.strip_prefix('.').unwrap_or("0");
    let nanos = format!("{part:0<9}").parse().expect("a part of a second");
    (days_from_civil(year, month, day) * DAY + clock, nanos)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Whole seconds since 1970, and the nanoseconds after them.
pub type Moment = (i64, u32);

#[derive(Clone, Debug)]
struct Task {
    id: String,
    started: Moment,
    label: String,
    gate: bool,
    unread: bool,
    /// The place of its dream among the `dreamed` lines: -1 is none yet.
    dream: Option<i64>,
    memories: BTreeSet<String>,
    calls: Option<i64>,
    model: String,
    prompt: i64,
    thinking: Option<String>,
}

#[derive(Clone, Debug)]
struct Waiting {
    started: Moment,
    since: Moment,
}

#[derive(Clone, Debug)]
struct Dream {
    run: String,
    at: String,
    logic: i64,
    /// What it promoted, by scope; a scope whose ids were all forgotten is there and empty.
    promoted: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Clone, Debug)]
struct Change {
    time: Moment,
    scopes: Vec<String>,
}

/// All that the lines say, up to some line.
#[derive(Clone, Debug, Default)]
struct Ledger {
    labels: BTreeMap<String, (String, String)>,
    tasks: BTreeMap<String, BTreeMap<String, Task>>,
    seen: BTreeMap<String, BTreeMap<String, Waiting>>,
    dreams: Vec<Dream>,
    changes: Vec<Change>,
    days: BTreeMap<String, BTreeSet<i64>>,
    newest: Moment,
}

fn text(value: &Value, name: &str) -> String {
    value[name].as_str().expect(name).to_owned()
}

fn ids(value: &Value) -> BTreeSet<String> {
    let all = value.as_array().into_iter().flatten();
    all.map(|id| id.as_str().expect("an id").to_owned())
        .collect()
}

impl Ledger {
    /// Takes in one run's lines, its dream before its tasks, so that their order says nothing.
    fn take(&mut self, lines: &[Value]) {
        let mut lines: Vec<&Value> = lines.iter().collect();
        let place = |line: &&Value| match line["event"]["kind"].as_str() {
            Some("dreamed") => 0,
            Some("label") => 1,
            _ => 2,
        };
        lines.sort_by_key(place);
        for line in lines {
            self.newest = self.newest.max(moment(&text(line, "at")));
            self.take_one(line);
        }
    }

    fn take_one(&mut self, line: &Value) {
        let event = &line["event"];
        match event["kind"].as_str().expect("a kind") {
            "label" => {
                let named = (text(event, "project"), text(event, "label"));
                self.labels.insert(text(event, "task"), named);
            }
            "taskMemory" => self.take_task(event),
            "seen" => {
                let waiting = Waiting {
                    started: moment(&text(event, "started")),
                    since: moment(&text(line, "at")),
                };
                let of = self.seen.entry(text(event, "project")).or_default();
                of.insert(text(event, "task"), waiting);
            }
            "dreamed" => {
                let scopes = event["scopes"].as_object().expect("scopes");
                let promoted = scopes.iter().filter_map(|(scope, lists)| {
                    let forgotten = ids(&lists["forgotten"]).contains("promoted");
                    let promoted = ids(&lists["promoted"]);
                    (forgotten || !promoted.is_empty()).then(|| (scope.clone(), promoted))
                });
                self.dreams.push(Dream {
                    run: text(line, "by"),
                    at: text(line, "at"),
                    logic: event["logic"].as_i64().expect("logic"),
                    promoted: promoted.collect(),
                });
            }
            "userChanged" => self.changes.push(Change {
                time: moment(&text(event, "time")),
                scopes: ids(&event["scopes"]).into_iter().collect(),
            }),
            "day" => {
                let day = moment(&format!("{}T00:00:00Z", text(event, "day"))).0 / DAY;
                let of = self.days.entry(text(event, "project")).or_default();
                of.insert(day);
            }
            _ => {}
        }
    }

    fn take_task(&mut self, event: &Value) {
        let id = text(event, "task");
        let dream = match event["dream"].as_str() {
            None => Some(-1),
            Some("unknown") => None,
            Some(run) => {
                let place = self.dreams.iter().position(|dream| dream.run == run);
                Some(i64::try_from(place.expect("a dream of this ledger")).expect("few"))
            }
        };
        let lists = ["shown", "opened", "declared"].map(|name| ids(&event[name]));
        let task = Task {
            started: moment(&text(event, "started")),
            label: self.labels[&id].1.clone(),
            gate: event["gate"].as_bool().expect("gate"),
            unread: event["unread"].as_bool().expect("unread"),
            dream,
            memories: lists.into_iter().flatten().collect(),
            calls: event["modelCalls"].as_i64(),
            model: text(event, "model"),
            prompt: event["prompt"].as_i64().expect("prompt"),
            thinking: event["thinking"].as_str().map(str::to_owned),
            id: id.clone(),
        };
        let of = self.tasks.entry(text(event, "project")).or_default();
        of.insert(id, task);
    }

    fn tasks_of(&self, project: &str) -> Vec<&Task> {
        let all = self.tasks.get(project).into_iter().flatten();
        let mut all: Vec<&Task> = all.map(|(_, task)| task).collect();
        all.sort_by(|a, b| (a.started, &a.id).cmp(&(b.started, &b.id)));
        all
    }

    /// The starts of the ended tasks that still wait for a label.
    fn waiting(&self, project: &str) -> Vec<Moment> {
        let all = self.seen.get(project).into_iter().flatten();
        let waits = all.filter(|(task, seen)| {
            let end = (seen.since.0 + 30 * DAY, seen.since.1);
            !self.labels.contains_key(*task) && self.newest <= end
        });
        waits.map(|(_, seen)| seen.started).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rate {
    Passed,
    NotCorrected,
}

impl Rate {
    const BOTH: [Self; 2] = [Self::Passed, Self::NotCorrected];

    fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed the first time",
            Self::NotCorrected => "not corrected",
        }
    }

    fn counts(self, task: &Task) -> bool {
        if task.unread {
            return false;
        }
        let label = task.label.as_str();
        match self {
            Self::Passed => {
                let verdict = ["passedFirst", "passedAfterRetry", "corrected", "failed"];
                task.gate && verdict.contains(&label)
            }
            Self::NotCorrected => !["abandoned", "discarded"].contains(&label),
        }
    }

    fn good(self, task: &Task) -> bool {
        match self {
            Self::Passed => task.label == "passedFirst",
            Self::NotCorrected => task.label != "corrected",
        }
    }
}

const REASONS: [&str; 6] = [
    "another dream",
    "another model",
    "another system prompt",
    "another thinking level",
    "new logic",
    "the user",
];

/// A window that is full.
#[derive(Clone, Debug)]
pub struct Full {
    pub before: (i64, i64),
    pub after: (i64, i64),
    calls: [(Option<f64>, usize); 2],
    wrong: (usize, usize),
    others: (usize, usize),
    first: Task,
    after_first: Task,
    last: Task,
}

impl Full {
    /// When the first task after it started.
    pub fn first_after(&self) -> Moment {
        self.after_first.started
    }

    /// When the 20th did.
    pub fn last_started(&self) -> Moment {
        self.last.started
    }

    fn fires(&self) -> bool {
        2 * self.before.0 - 3 * self.after.0 >= 15
    }
}

#[derive(Clone, Debug)]
pub enum Window {
    Full(Box<Full>),
    Cut(usize, usize),
    Open(usize, usize, usize),
}

/// Where the tasks are divided: at a dream, or at the end of a day.
enum Split<'a> {
    Dream(usize, &'a Dream),
    Day(Moment),
}

fn median(tasks: &[&Task]) -> (Option<f64>, usize) {
    let mut calls: Vec<i64> = tasks.iter().filter_map(|task| task.calls).collect();
    calls.sort_unstable();
    let n = calls.len();
    let middle = match n {
        0 => None,
        n if n % 2 == 1 => Some(whole(calls[n / 2])),
        n => Some(whole(calls[n / 2 - 1] + calls[n / 2]) / 2.0),
    };
    (middle, n)
}

fn whole(number: i64) -> f64 {
    f64::from(i32::try_from(number).expect("small"))
}

fn small(number: usize) -> i64 {
    i64::try_from(number).expect("small")
}

impl Ledger {
    fn promotes(&self, dream: usize, project: &str) -> bool {
        let promoted = &self.dreams[dream].promoted;
        promoted.contains_key(project) || promoted.contains_key("user")
    }

    fn window(&self, project: &str, split: &Split<'_>, rate: Rate) -> Window {
        let known = self.tasks_of(project);
        let known: Vec<&Task> = known.into_iter().filter(|t| t.dream.is_some()).collect();
        let waiting = self.waiting(project);
        let (at, is_after): (Moment, Box<dyn Fn(&Task) -> bool>) = match split {
            Split::Dream(place, dream) => {
                let place = small(*place);
                let after = move |task: &Task| task.dream >= Some(place);
                (moment(&dream.at), Box::new(after))
            }
            Split::Day(end) => {
                let end = *end;
                (end, Box::new(move |task: &Task| task.started >= end))
            }
        };
        let (after, before): (Vec<&Task>, Vec<&Task>) =
            known.into_iter().partition(|task| is_after(task));

        let cut = self.first_cut(project, split, at, &before, &after, &waiting);
        let counted: Vec<&Task> = after.iter().copied().filter(|t| rate.counts(t)).collect();
        let kept: Vec<&Task> = match &cut {
            Some(cut) => counted
                .into_iter()
                .filter(|task| cut.keeps.contains(&task.id))
                .collect(),
            None => counted,
        };
        let last_after = kept.get(19).map(|task| task.started);
        let kept: Vec<&Task> = kept.into_iter().take(20).collect();
        let before: Vec<&Task> = before.into_iter().filter(|t| rate.counts(t)).collect();
        let before: Vec<&Task> = before[before.len().saturating_sub(30)..].to_vec();

        let from = (before.len() == 30).then(|| before[0].started);
        let waits_before = |start: &Moment| *start < at && from.is_none_or(|from| *start > from);
        let until = last_after.or(cut.as_ref().map(|cut| cut.time));
        let waits_after = |start: &Moment| *start >= at && until.is_none_or(|end| *start < end);
        let waits = |start: &&Moment| waits_before(start) || waits_after(start);
        let waits = waiting.iter().filter(waits).count();

        if kept.len() < 20
            && waits == 0
            && let Some(cut) = cut
        {
            return Window::Cut(kept.len(), cut.reason);
        }
        if kept.len() < 20 || before.len() < 30 || waits > 0 {
            return Window::Open(before.len(), kept.len(), waits);
        }
        let good = |tasks: &[&Task]| small(tasks.iter().filter(|task| rate.good(task)).count());
        let promoted: BTreeSet<String> = match split {
            Split::Dream(_, dream) => dream.promoted.values().flatten().cloned().collect(),
            Split::Day(_) => BTreeSet::new(),
        };
        let had = |good: bool| {
            let those = kept.iter().filter(|task| rate.good(task) == good);
            let there = those.clone().filter(|t| !t.memories.is_disjoint(&promoted));
            (there.count(), those.count())
        };
        Window::Full(Box::new(Full {
            before: (good(&before), 30),
            after: (good(&kept), 20),
            calls: [median(&before), median(&kept)],
            wrong: had(false),
            others: had(true),
            first: before[0].clone(),
            after_first: kept[0].clone(),
            last: kept[19].clone(),
        }))
    }

    fn first_cut(
        &self,
        project: &str,
        split: &Split<'_>,
        at: Moment,
        before: &[&Task],
        after: &[&Task],
        waiting: &[Moment],
    ) -> Option<Cut> {
        let mut found: Vec<(usize, usize, Moment, usize)> = Vec::new();
        let mut note = |reason: usize, time: Moment, kept: usize| {
            let before = |start: &&Moment| **start < time && **start >= at;
            let place = kept + waiting.iter().filter(before).count();
            found.push((place, reason, time, kept));
        };
        let later: Vec<usize> = match split {
            Split::Dream(place, _) => (place + 1..self.dreams.len()).collect(),
            Split::Day(end) => {
                let after = |n: &usize| moment(&self.dreams[*n].at) >= *end;
                (0..self.dreams.len()).filter(after).collect()
            }
        };
        let mut logic = match split {
            Split::Dream(_, dream) => Some(dream.logic),
            Split::Day(end) => {
                let earlier = self.dreams.iter().rev().find(|d| moment(&d.at) < *end);
                earlier.map(|dream| dream.logic)
            }
        };
        let on_or_after = |dream: usize| {
            let first = after
                .iter()
                .position(|task| task.dream >= Some(small(dream)));
            first.unwrap_or(after.len())
        };
        for dream in later {
            let time = moment(&self.dreams[dream].at);
            if self.promotes(dream, project) {
                note(0, time, on_or_after(dream));
            }
            if logic.is_some_and(|logic| logic != self.dreams[dream].logic) {
                note(4, time, on_or_after(dream));
            }
            logic = logic.or(Some(self.dreams[dream].logic));
        }
        if let Some(last) = before.last() {
            let differs: [fn(&Task, &Task) -> bool; 3] = [
                |a, b| a.model != b.model,
                |a, b| a.prompt != b.prompt,
                |a, b| a.thinking != b.thinking,
            ];
            for (n, differs) in differs.iter().enumerate() {
                if let Some(first) = after.iter().position(|task| differs(last, task)) {
                    note(n + 1, after[first].started, first);
                }
            }
        }
        for change in &self.changes {
            let here = |scope: &String| scope == project || scope == "user";
            if change.time >= at && change.scopes.iter().any(here) {
                let first = after.iter().position(|task| task.started >= change.time);
                note(5, change.time, first.unwrap_or(after.len()));
            }
        }
        let first = found
            .into_iter()
            .min_by_key(|(place, reason, time, _)| (*place, *time, *reason));
        first.map(|(_, reason, time, kept)| Cut {
            reason,
            time,
            keeps: after[..kept].iter().map(|task| task.id.clone()).collect(),
        })
    }
}

struct Cut {
    reason: usize,
    time: Moment,
    /// The ids of the tasks before it.
    keeps: BTreeSet<String>,
}

/// One dream in one project.
#[derive(Clone, Debug)]
pub struct Block {
    pub run: String,
    pub at: String,
    pub project: String,
    /// None for a project without tests.
    pub rates: [Option<Window>; 2],
}

/// All the numbers.
#[derive(Clone, Debug)]
pub struct Numbers {
    changed: usize,
    labelled: usize,
    /// For each project and rate: the good ones and all, or none without a test.
    projects: BTreeMap<String, [Option<(i64, i64)>; 2]>,
    pub blocks: Vec<Block>,
    promoting: usize,
    /// Drops, and pairs of a dream and a project with a full window.
    pub after_dream: (usize, usize),
    pub quiet: (usize, usize),
    /// The days that count, as days since 1970, with each rate's first task and last.
    pub quiet_days: Vec<QuietDay>,
}

#[derive(Clone, Debug)]
pub struct QuietDay {
    pub project: String,
    pub day: i64,
    pub rates: [Option<Full>; 2],
}

/// Works all out from the ledger's text.
pub fn numbers(ledger: &str) -> Numbers {
    let lines = ledger
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line"));
    let lines: Vec<Value> = lines.collect();
    let mut whole = Ledger::default();
    whole.take(&lines);
    let projects = whole.projects();
    let mut now = Ledger::default();
    let mut done: BTreeMap<(usize, String, Rate), Window> = BTreeMap::new();
    for run in lines.chunk_by(|a, b| a["at"] == b["at"]) {
        now.take(run);
        for (place, dream) in now.dreams.iter().enumerate() {
            for project in touched(&projects, dream) {
                for rate in Rate::BOTH {
                    let key = (place, project.clone(), rate);
                    if matches!(done.get(&key), Some(Window::Full(_) | Window::Cut(..))) {
                        continue;
                    }
                    let window = now.window(&project, &Split::Dream(place, dream), rate);
                    done.insert(key, window);
                }
            }
        }
    }
    now.sum_up(&done)
}

/// The projects a dream counts for.
fn touched(all: &BTreeSet<String>, dream: &Dream) -> Vec<String> {
    let is_for_all = dream.promoted.contains_key("user");
    let own = all
        .iter()
        .filter(|project| is_for_all || dream.promoted.contains_key(*project));
    own.cloned().collect()
}

impl Ledger {
    /// Every project with an ended task or something promoted in it.
    fn projects(&self) -> BTreeSet<String> {
        let promoted = self.dreams.iter().flat_map(|dream| dream.promoted.keys());
        let promoted = promoted.filter(|scope| *scope != "user");
        let known = self.tasks.keys().chain(self.seen.keys());
        known.chain(promoted).cloned().collect()
    }

    fn has_tests(&self, project: &str) -> bool {
        self.tasks_of(project).iter().any(|task| task.gate)
    }

    fn sum_up(&self, done: &BTreeMap<(usize, String, Rate), Window>) -> Numbers {
        let all = self.projects();
        let mut projects = BTreeMap::new();
        for project in &all {
            let rates = Rate::BOTH.map(|rate| {
                let tasks = self.tasks_of(project);
                let counted: Vec<&Task> = tasks.into_iter().filter(|t| rate.counts(t)).collect();
                let good = counted.iter().filter(|task| rate.good(task)).count();
                let shown = rate == Rate::NotCorrected || self.has_tests(project);
                shown.then_some((small(good), small(counted.len())))
            });
            projects.insert(project.clone(), rates);
        }
        let mut blocks = Vec::new();
        for (place, dream) in self.dreams.iter().enumerate() {
            for project in touched(&all, dream) {
                let rates = Rate::BOTH.map(|rate| {
                    let shown = rate == Rate::NotCorrected || self.has_tests(&project);
                    shown.then(|| done[&(place, project.clone(), rate)].clone())
                });
                blocks.push(Block {
                    run: dream.run.clone(),
                    at: dream.at.clone(),
                    project,
                    rates,
                });
            }
        }
        let fulls = blocks.iter().map(|block| fulls(&block.rates));
        let after_dream = count(fulls);
        let quiet_days = self.quiet_days();
        let of_days = quiet_days.iter();
        let quiet = count(of_days.map(|day| day.rates.iter().flatten().collect()));
        Numbers {
            changed: self.dreams.len(),
            labelled: self.labels.len(),
            projects,
            promoting: self
                .dreams
                .iter()
                .filter(|d| !d.promoted.is_empty())
                .count(),
            blocks,
            after_dream,
            quiet,
            quiet_days,
        }
    }

    fn quiet_days(&self) -> Vec<QuietDay> {
        let mut found = Vec::new();
        for (project, days) in &self.days {
            let mut behind: Option<Moment> = None;
            for day in days {
                let end = ((day + 1) * DAY - ZONE, 0);
                if behind.is_some_and(|last| end <= last) {
                    continue;
                }
                let rates = Rate::BOTH.map(|rate| {
                    let window = self.window(project, &Split::Day(end), rate);
                    let Window::Full(full) = window else {
                        return None;
                    };
                    (!self.promotion_within(project, &full)).then_some(*full)
                });
                let last = rates.iter().flatten().map(|full| full.last.started).max();
                if last.is_some() {
                    behind = last;
                    found.push(QuietDay {
                        project: project.clone(),
                        day: *day,
                        rates,
                    });
                }
            }
        }
        found
    }

    fn promotion_within(&self, project: &str, full: &Full) -> bool {
        let (first, last) = (full.first.dream, full.last.dream);
        (0..self.dreams.len())
            .filter(|dream| self.promotes(*dream, project))
            .any(|dream| first < Some(small(dream)) && last >= Some(small(dream)))
    }
}

fn fulls(rates: &[Option<Window>; 2]) -> Vec<&Full> {
    let full = |window: &'_ Window| matches!(window, Window::Full(_));
    let all = rates.iter().flatten().filter(|window| full(window));
    all.filter_map(|window| match window {
        Window::Full(full) => Some(&**full),
        _ => None,
    })
    .collect()
}

fn count<'a>(all: impl Iterator<Item = Vec<&'a Full>>) -> (usize, usize) {
    let mut counts = (0, 0);
    for full in all.filter(|full| !full.is_empty()) {
        counts.0 += usize::from(full.iter().any(|full| full.fires()));
        counts.1 += 1;
    }
    counts
}

/// A whole percentage; a half goes up.
pub fn percent((n, of): (i64, i64)) -> i64 {
    (200 * n + of) / (2 * of)
}

/// The drop in tenths of a point, rounded to the nearest; no pair of 30 and 20 has a half.
fn drop(full: &Full) -> String {
    let points = 5 * (2 * full.before.0 - 3 * full.after.0);
    let tenths = match points.cmp(&0) {
        Ordering::Less => -((-points * 10 + 1) / 3),
        _ => (points * 10 + 1) / 3,
    };
    let sign = if tenths < 0 { "-" } else { "" };
    format!("{sign}{}.{}", tenths.abs() / 10, tenths.abs() % 10)
}

fn calls((median, tasks): (Option<f64>, usize)) -> String {
    let median = median.map_or("unknown".to_owned(), |median| median.to_string());
    let when = |when: &str| format!("{median} {when} ({tasks} tasks)");
    when("WHEN")
}

fn window_lines(rate: Rate, window: Option<&Window>, out: &mut String) {
    let name = rate.name();
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    match window {
        None => line(format!("  {name}: no tests to compare")),
        Some(Window::Cut(n, reason)) => {
            line(format!(
                "  {name}: cut short at {n} of 20 by {}",
                REASONS[*reason]
            ));
        }
        Some(Window::Open(before, after, waits)) => {
            let waits = match waits {
                0 => String::new(),
                n => format!(", {n} without a final label"),
            };
            line(format!(
                "  {name}: not full: before {before} of 30, after {after} of 20{waits}"
            ));
        }
        Some(Window::Full(full)) => {
            let side = |(n, of): (i64, i64)| format!("{n} of {of} ({}%)", percent((n, of)));
            let fired = if full.fires() {
                ", would have fired"
            } else {
                ""
            };
            line(format!(
                "  {name}: before {}, after {}, drop {}{fired}",
                side(full.before),
                side(full.after),
                drop(full)
            ));
            let [before, after] = full.calls.map(calls);
            line(format!(
                "    model calls: {}, {}",
                before.replace("WHEN", "before"),
                after.replace("WHEN", "after")
            ));
            let ((wrong, wrongs), (other, others)) = (full.wrong, full.others);
            line(format!(
                "    its memories: in {wrong} of {wrongs} tasks that went wrong, in {other} of {others} others"
            ));
        }
    }
}

impl Numbers {
    /// The report's text.
    pub fn text(&self) -> String {
        let mut out = format!(
            "dreams that changed memory: {}, that promoted something: {}; tasks with a final label: {}\n",
            self.changed, self.promoting, self.labelled
        );
        for (project, rates) in &self.projects {
            out.push_str(&format!("\nproject {project}\n"));
            for (rate, counts) in Rate::BOTH.iter().zip(rates) {
                let said = match counts {
                    None => "no tests to compare".to_owned(),
                    Some((_, of)) if *of < 20 => format!("too few to tell ({of} tasks)"),
                    Some((n, of)) => format!("{n} of {of} ({}%)", percent((*n, *of))),
                };
                out.push_str(&format!("  {}: {said}\n", rate.name()));
            }
        }
        for block in &self.blocks {
            let (run, at, project) = (&block.run, &block.at, &block.project);
            out.push_str(&format!("\ndream {run} {at} project {project}\n"));
            for (rate, window) in Rate::BOTH.iter().zip(&block.rates) {
                window_lines(*rate, window.as_ref(), &mut out);
            }
        }
        out.push_str("\nin all\n");
        for (n, rate) in Rate::BOTH.iter().enumerate() {
            out.push_str(&self.sum(*rate, n));
        }
        let ((dropped, of), (quiet, days)) = (self.after_dream, self.quiet);
        out.push_str(&format!(
            "  a drop of 25 points: after a dream {dropped} of {of}, after a day without a promotion {quiet} of {days}\n"
        ));
        out
    }

    fn sum(&self, rate: Rate, n: usize) -> String {
        let (mut full, mut open) = (0, 0);
        let mut cut = [0; 6];
        for window in self
            .blocks
            .iter()
            .filter_map(|block| block.rates[n].as_ref())
        {
            match window {
                Window::Full(_) => full += 1,
                Window::Cut(_, reason) => cut[*reason] += 1,
                Window::Open(..) => open += 1,
            }
        }
        let reasons = REASONS.iter().zip(cut).filter(|(_, n)| *n > 0);
        let reasons: Vec<String> = reasons.map(|(reason, n)| format!("{reason} {n}")).collect();
        let reasons = if reasons.is_empty() {
            String::new()
        } else {
            format!(" ({})", reasons.join(", "))
        };
        let cut: usize = cut.iter().sum();
        let name = rate.name();
        format!("  {name}: {full} full, {cut} cut short{reasons}, {open} not full\n")
    }
}

impl Numbers {
    /// What the user gets (SH3), as lines.
    pub fn answer(&self) -> String {
        let is =
            |block: &Block, wanted: fn(&Window) -> bool| block.rates.iter().flatten().any(wanted);
        let is_full = |block: &Block| is(block, |window| matches!(window, Window::Full(_)));
        let is_cut = |block: &Block| is(block, |window| matches!(window, Window::Cut(..)));
        let full: Vec<&Block> = self.blocks.iter().filter(|block| is_full(block)).collect();
        let runs: Vec<&String> = full.iter().map(|block| &block.run).collect();
        let mut dreams: Vec<&String> = runs.clone();
        dreams.dedup();
        let compared = dreams.len();
        let mut newest: Vec<&&Block> = Vec::new();
        for run in dreams.into_iter().rev() {
            newest.extend(full.iter().filter(|block| block.run == *run));
        }
        let mut out = String::new();
        for block in newest.into_iter().take(10) {
            let sides = block.rates.iter().map(|rate| match rate {
                None => "noTests".to_owned(),
                Some(Window::Full(full)) => {
                    let side = |(n, of)| format!("{n}/{of} {}%", percent((n, of)));
                    format!("{} then {}", side(full.before), side(full.after))
                }
                Some(_) => "tooFew".to_owned(),
            });
            let sides: Vec<String> = sides.collect();
            let (run, at, project) = (&block.run, &block.at, &block.project);
            out.push_str(&format!("{run} {at} {project}: {}\n", sides.join(" | ")));
        }
        let others = self.blocks.iter().filter(|block| !is_full(block));
        let (cut, filling): (Vec<&Block>, Vec<&Block>) = others.partition(|block| is_cut(block));
        let ((dropped, of), (quiet, days)) = (self.after_dream, self.quiet);
        let drops = if of < 5 || days < 5 {
            "none".to_owned()
        } else {
            format!("{dropped} of {of}, {quiet} of {days}")
        };
        out.push_str(&format!(
            "compared {compared}, cut {}, filling {}, drops {drops}\n",
            cut.len(),
            filling.len()
        ));
        out
    }
}
