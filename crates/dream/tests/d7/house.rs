//! One svapna home over a world: its ledger, its memories, and its nights, each checked at its end.

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::scores::{
    Act, Again as Heard, Did, Facts, Final, Memory, Said, TaskUse, Tonight, Used, days,
};
use svapna_dream::{BenchState, Event, Ids, LedgerState, Op, Source, Told};
use svapna_memory::{Date, Kind, NodeId, Scope};

use crate::fold::{add, part};
use crate::world::*;

/// How many memories one night may change (D3 WR5).
const MOST: usize = 50;
/// The night of what was there before the test's first one.
const BEFORE: i64 = -1;

#[derive(Debug, Clone)]
pub struct Line {
    pub night: i64,
    pub at: String,
    pub key: String,
    pub event: Event,
}

/// What a night wrote, did and told.
#[derive(Debug, Clone, Default)]
pub struct Night {
    pub keys: Vec<String>,
    pub events: Vec<Event>,
    pub ops: Vec<String>,
    pub told: Vec<String>,
}

/// What two homes are compared by: the score, the strikes, and the bench with its first day.
pub type Standing = (u32, usize, Option<(BenchState, Date)>);

#[derive(Clone)]
pub struct Home {
    pub world: World,
    /// The last day that its ledger was worked through before the first night.
    pub begins: i64,
    pub state: LedgerState,
    pub lines: Vec<Line>,
    pub keys: BTreeSet<String>,
    pub mem: BTreeMap<NodeId, Memory>,
    pub nights: BTreeMap<i64, Night>,
    /// The memories that are deleted, each with its night and the reason's word.
    pub gone: BTreeMap<NodeId, (i64, String)>,
    tombs: BTreeMap<NodeId, Memory>,
    done_acts: usize,
    acts: Vec<Act>,
    pinned: BTreeSet<NodeId>,
    benched_in: BTreeMap<NodeId, i64>,
    /// The user's words that an earlier run has handed over.
    heard: BTreeSet<String>,
    /// The words against a memory that a night has had, each by its minute.
    asked: BTreeSet<(NodeId, i64)>,
}

fn told(one: &Told) -> String {
    let (what, id) = match one {
        Told::BelowLine(_, id) => ("belowLine", id),
        Told::CodeGone(_, id) => ("codeGone", id),
        Told::NotWorking(_, id) => ("notWorking", id),
        Told::Missed(_, id) => ("missed", id),
        other => panic!("the days say {other:?}"),
    };
    format!("{what} {id}")
}

fn op_text(op: &Op) -> String {
    match op {
        Op::Demote { id, .. } => format!("demote {id}"),
        Op::BenchStale { id, .. } => format!("benchStale {id}"),
        Op::Unbench { id, .. } => format!("unbench {id}"),
        Op::Delete { id, reason, .. } => format!("delete {id} {}", reason.as_str()),
        other => panic!("the days ask for {other:?}"),
    }
}

impl Home {
    pub fn new(world: World) -> Self {
        let memory = |start: &Start| Memory {
            scope: start.scope.clone(),
            kind: start.kind,
            live: start.live,
            in_root: start.in_root,
            pinned: start.pinned,
            by_user: start.by_user,
            created: utc(on(-40, 0)),
        };
        let mem: BTreeMap<_, _> = world
            .start
            .iter()
            .map(|(id, start)| (id.clone(), memory(start)))
            .collect();
        let pinned = mem.iter().filter(|(_, one)| one.pinned);
        Self {
            pinned: pinned.map(|(id, _)| id.clone()).collect(),
            world,
            begins: -1,
            state: LedgerState::default(),
            lines: Vec::new(),
            keys: BTreeSet::new(),
            mem,
            nights: BTreeMap::new(),
            gone: BTreeMap::new(),
            tombs: BTreeMap::new(),
            done_acts: 0,
            acts: Vec::new(),
            benched_in: BTreeMap::new(),
            heard: BTreeSet::new(),
            asked: BTreeSet::new(),
        }
    }

    /// A home whose ledger starts anew at this minute, with the files as they are.
    pub fn anew(world: World, mem: BTreeMap<NodeId, Memory>, minute: i64) -> Self {
        let done = world.acts.iter().take_while(|act| act.at <= minute);
        let pinned = mem.iter().filter(|(_, one)| one.pinned);
        Self {
            done_acts: done.count(),
            pinned: pinned.map(|(id, _)| id.clone()).collect(),
            mem,
            ..Self::new(world)
        }
    }

    /// The home as it was when `DAY(n)` had ended, with these scores since long ago.
    pub fn after(world: World, n: i64, scores: &[(&str, u32)]) -> Self {
        let mut home = Self::new(world);
        home.begins = n;
        let old = -30;
        let at = utc(on(old, NIGHT));
        for (node, value) in scores {
            let event = Event::ScoreSet {
                node: id(node),
                value: *value,
                day: day(old),
            };
            home.write(BEFORE, &at, &format!("scoreSet:{node}:first"), event);
        }
        for (of, days) in home.world.days.clone() {
            for one in days.range(..=n) {
                let key = format!("day:{of}:{}", day_text(*one));
                let event = Event::Day {
                    project: of.clone(),
                    day: day(*one),
                };
                home.write(BEFORE, &at, &key, event);
            }
        }
        let all: BTreeSet<Scope> = home.mem.values().map(|one| one.scope.clone()).collect();
        for scope in all {
            let key = format!("decay:{}:{}", scope_text(&scope), day_text(n));
            let event = Event::Decay {
                scope,
                day: day(n),
                amounts: BTreeMap::new(),
            };
            home.write(BEFORE, &at, &key, event);
        }
        if home.mem.contains_key(&id(PLACED)) {
            home.known_placed(PLACED, -20);
        }
        home
    }

    pub fn known_placed(&mut self, node: &str, on_day: i64) {
        let key = format!("placedByUser:{node}:{}", commit(9_999));
        let event = Event::PlacedByUser {
            node: id(node),
            day: day(on_day),
        };
        self.write(BEFORE, &utc(on(on_day, NIGHT)), &key, event);
    }

    /// A bench since `since`, written in the night after that day.
    pub fn known_bench(mut self, node: &str, state: BenchState, since: i64) -> Self {
        let key = format!("bench:{node}:{}:{}", state.as_str(), day_text(since));
        let event = Event::Bench {
            node: id(node),
            state,
            since: day(since),
            from: day(since),
            until: None,
        };
        self.write(BEFORE, &utc(on(since + 1, NIGHT)), &key, event);
        self.benched_in.insert(id(node), since);
        if state == BenchState::Stale {
            self.mem.get_mut(&id(node)).expect("a memory").live = false;
        }
        self
    }

    pub fn known_strike(mut self, node: &str, task: usize, on_day: i64) -> Self {
        let key = format!("strike:{node}:{}", tk(task));
        let event = Event::Strike {
            node: id(node),
            task: tk(task),
            day: day(on_day),
        };
        self.write(BEFORE, &utc(on(on_day, NIGHT)), &key, event);
        self
    }

    pub fn known_mark(mut self, node: &str, task: usize, is_missed: bool) -> Self {
        let (key, event) = mark(&id(node), &tk(task), is_missed);
        self.write(BEFORE, &utc(on(-5, NIGHT)), &key, event);
        self
    }

    /// Adds a line; its key is new, and it names no memory without a score (ONCE, SCORED).
    pub fn write(&mut self, night: i64, at: &str, key: &str, event: Event) {
        assert!(self.keys.insert(key.to_owned()), "twice: {key}");
        self.is_sound(key, &event);
        add(&mut self.state, key, &event, at);
        self.lines.push(Line {
            night,
            at: at.to_owned(),
            key: key.to_owned(),
            event,
        });
    }

    fn is_sound(&self, key: &str, event: &Event) {
        let has_score = |id: &NodeId| {
            let known = self.state.nodes.get(id);
            assert!(known.is_some_and(|known| known.score.is_some()), "{key}");
        };
        match event {
            Event::Score { node, .. } | Event::Strike { node, .. } => has_score(node),
            Event::Decay { amounts, .. } => {
                amounts.values().flat_map(|ids| &ids.0).for_each(has_score);
            }
            _ => {}
        }
        let is_index = |id: &NodeId| self.mem.get(id).is_some_and(|one| one.kind == Kind::Index);
        if !matches!(event, Event::PlacedByUser { .. }) {
            assert!(!event.node().is_some_and(is_index), "an index in {key}");
        }
    }

    /// The nights of these days.
    pub fn sleep(mut self, nights: impl IntoIterator<Item = i64>) -> Self {
        for n in nights {
            self.run(on(n, NIGHT));
        }
        self
    }

    pub fn night(&mut self, n: i64) -> Night {
        self.run(on(n, NIGHT))
    }

    /// One night that begins at `now`.
    pub fn run(&mut self, now: i64) -> Night {
        self.run_until(now, now)
    }

    /// What the days are worked out from in a night that comes to its commit at `until`; what D2, D4 and D5 write is written.
    pub fn ready(&mut self, now: i64, until: i64) -> Facts {
        let n = now.div_euclid(DAY);
        self.see_acts(until);
        // A label settles a task, unless its cause is found tonight, long after it.
        let known = self.world.tasks.iter().filter(|task| {
            let is_late = task.cause.as_ref().is_some_and(|(night, ..)| *night <= n)
                && !self.keys.contains(&format!("cause:{}", task.id));
            self.state.labels.contains_key(&task.id) && !is_late
        });
        let settled: BTreeSet<String> = known.map(|task| task.id.clone()).collect();
        let finals = self.plain(n, now, &utc(now));
        self.facts(n, now, finals, &settled)
    }

    /// The same night, when it comes to its commit at `until`.
    pub fn run_until(&mut self, now: i64, until: i64) -> Night {
        let n = now.div_euclid(DAY);
        let at = utc(now);
        let from = self.lines.len();
        let facts = self.ready(now, until);
        let again = self.heard(n, now);
        let today = day(n);
        let worked = days(
            &self.state,
            Tonight {
                facts: &facts,
                memories: &self.mem,
                again: &again,
                today: &today,
                at: &at,
                knows: &|key| self.keys.contains(key),
            },
        );
        for (key, event) in worked.lines {
            self.benches(n, &event);
            self.write(n, &at, &key, event);
        }
        self.sources(n, &at);
        let mut night = Night {
            told: worked.told.iter().map(told).collect(),
            ..Night::default()
        };
        for step in worked.steps.into_iter().take(MOST) {
            night.ops.push(op_text(&step.op));
            self.does(n, &step.op);
            if let Some((key, event)) = step.line {
                self.benches(n, &event);
                self.write(n, &at, &key, event);
            }
        }
        if !night.ops.is_empty() {
            self.forget_acts(&day(n));
        }
        for line in &self.lines[from..] {
            night.keys.push(line.key.clone());
            night.events.push(line.event.clone());
        }
        // A second run on one day adds to it.
        let all = self.nights.entry(n).or_default();
        all.keys.extend(night.keys.iter().cloned());
        all.events.extend(night.events.iter().cloned());
        all.ops.extend(night.ops.iter().cloned());
        all.told.extend(night.told.iter().cloned());
        night
    }

    /// After a dream's commit, the user's own are read from its day on.
    fn forget_acts(&mut self, today: &Date) {
        let (old, new): (Vec<Act>, Vec<Act>) = std::mem::take(&mut self.acts)
            .into_iter()
            .partition(|act| act.day < *today);
        self.acts = new;
        for act in old {
            match act.did {
                Did::Pinned => drop(self.pinned.insert(act.node)),
                Did::Unpinned | Did::Restored { buried: true } => {
                    self.pinned.remove(&act.node);
                }
                _ => {}
            }
        }
    }

    /// Lets the user's commits up to `now` change the files.
    fn see_acts(&mut self, now: i64) {
        while let Some(act) = self.world.acts.get(self.done_acts).cloned() {
            if act.at > now {
                break;
            }
            self.done_acts += 1;
            if let Some(did) = self.changes(&act) {
                self.acts.push(Act {
                    node: act.node,
                    commit: commit(act.commit),
                    at: utc(act.at),
                    day: day(act.at.div_euclid(DAY)),
                    did,
                });
            }
        }
    }

    fn changes(&mut self, act: &UserAct) -> Option<Did> {
        if let What::Make(in_root) = act.what {
            assert!(!self.mem.contains_key(&act.node), "made twice");
            let made = Memory {
                scope: pa(),
                kind: Kind::ProjectConvention,
                live: true,
                in_root,
                pinned: false,
                by_user: true,
                created: utc(act.at),
            };
            self.mem.insert(act.node.clone(), made);
            return Some(Did::Made);
        }
        if act.what == What::Restore
            && let Some(old) = self.tombs.remove(&act.node)
        {
            let back = Memory {
                live: true,
                in_root: false,
                pinned: false,
                by_user: true,
                ..old
            };
            self.mem.insert(act.node.clone(), back);
            self.gone.remove(&act.node);
            return Some(Did::Restored { buried: true });
        }
        let one = self.mem.get_mut(&act.node)?;
        match act.what {
            What::Restore => {
                (one.live, one.by_user) = (true, true);
                Some(Did::Restored { buried: false })
            }
            _ if !one.live => None,
            What::Reword => {
                one.by_user = true;
                Some(Did::Reworded)
            }
            What::Recode => {
                one.by_user = true;
                Some(Did::Recoded)
            }
            What::Place(in_root) => {
                one.in_root = in_root;
                Some(Did::Placed)
            }
            What::Pin => (!std::mem::replace(&mut one.pinned, true)).then_some(Did::Pinned),
            What::Unpin => std::mem::replace(&mut one.pinned, false).then_some(Did::Unpinned),
            What::Delete => {
                self.buried(&act.node);
                None
            }
            What::Make(_) => unreachable!("made above"),
        }
    }

    fn buried(&mut self, node: &NodeId) {
        let old = self.mem.remove(node).expect("a memory");
        self.tombs.insert(node.clone(), old);
        self.benched_in.remove(node);
    }

    /// What D2, D4 and D5 write; the labels of tonight.
    fn plain(&mut self, n: i64, now: i64, at: &str) -> Vec<Final> {
        for (of, days) in self.world.days.clone() {
            // The first ones are there from the nights before.
            let known = self.state.days.get(&of).map_or(0, |days| days.0.len());
            for one in days.range(..n).skip(known) {
                let key = format!("day:{of}:{}", day_text(*one));
                let event = Event::Day {
                    project: of.clone(),
                    day: day(*one),
                };
                self.once(n, at, &key, event);
            }
        }
        let mut finals = Vec::new();
        let is_new = |task: &&Task| {
            let is_labelled = self.state.labels.contains_key(&task.id);
            let has_cause = self.state.causes.contains_key(&task.id) || task.cause.is_none();
            task.to.is_some_and(|to| to <= now) && !(is_labelled && has_cause)
        };
        let new: Vec<Task> = self.world.tasks.iter().filter(is_new).cloned().collect();
        for task in new {
            let (project, ended) = (task.project.clone(), day(task.ended()));
            let seen = Event::Seen {
                project: project.clone(),
                task: task.id.clone(),
                started: utc(task.from),
                ended: ended.clone(),
            };
            self.once(n, at, &format!("seen:{}", task.id), seen);
            let label = Event::Label {
                project,
                chat: chat(),
                task: task.id.clone(),
                label: task.label,
                ended,
                failed_runs: 0,
                weakened: task.weakened,
                failed_commands: Some(0),
            };
            if n >= task.night() && self.once(n, at, &format!("label:{}", task.id), label) {
                finals.push(Final {
                    task: task.id.clone(),
                    closed: day(task.ended() + 3),
                    label: task.label,
                    weakened: task.weakened,
                    unread: task.unread,
                });
            }
            if let Some((night, cause, node)) = task.cause.clone().filter(|cause| cause.0 <= n) {
                assert!(night <= n);
                let is_scored =
                    |id: &NodeId| self.mem.get(id).is_none_or(|m| m.kind != Kind::Index);
                let event = Event::Cause {
                    task: task.id.clone(),
                    cause,
                    node: node.filter(is_scored),
                };
                self.once(n, at, &format!("cause:{}", task.id), event);
            }
        }
        finals
    }

    fn once(&mut self, n: i64, at: &str, key: &str, event: Event) -> bool {
        let is_new = !self.keys.contains(key);
        if is_new {
            self.write(n, at, key, event);
        }
        is_new
    }

    fn facts(&mut self, n: i64, now: i64, finals: Vec<Final>, settled: &BTreeSet<String>) -> Facts {
        let mut facts = Facts {
            finals,
            acts: self.acts.clone(),
            pinned: self.pinned.clone(),
            ..Facts::default()
        };
        let at = utc(now);
        for said in self.world.against.clone() {
            let key = format!("contradicted:{}:{}", said.node, said.by);
            if said.found > n || said.at > now {
                continue;
            }
            // Words against a memory that isn't there are never handed over again.
            let is_first = self.asked.insert((said.node.clone(), said.at));
            if !is_first || !self.mem.contains_key(&said.node) {
                continue;
            }
            let event = Event::Contradicted {
                node: said.node.clone(),
                by: said.by.clone(),
            };
            if self.once(n, &at, &key, event) {
                self.gave(&said.node, &mut facts);
                facts.said.push(Said {
                    node: said.node,
                    by: said.by,
                    at: Some(utc(said.at)),
                    day: day(said.at.div_euclid(DAY)),
                });
            }
        }
        for task in self.world.tasks.iter().filter(|task| task.from <= now) {
            facts.started.insert(task.id.clone(), utc(task.from));
            let Some(to) = task.to.filter(|to| *to <= now) else {
                facts.open.extend(task.declared.iter().cloned());
                continue;
            };
            if settled.contains(&task.id) {
                continue;
            }
            let used = Used {
                shown: task.shown.clone(),
                opened: task.opened.clone(),
                declared: task.declared.clone(),
            };
            let one = TaskUse {
                project: task.project.clone(),
                at: task.has_records.then(|| time(to)),
                ended: day(task.ended()),
                used: task.has_records.then_some(used),
            };
            facts.tasks.insert(task.id.clone(), one);
        }
        for one in self.world.marks.iter().filter(|one| one.night == n) {
            facts
                .marks
                .push(mark(&one.node, &one.task, one.is_missed).1);
        }
        facts.looks = self.looks(n);
        facts
    }

    /// What each task gave the memory since its score was last set, as the lines say (PT4).
    fn gave(&self, node: &NodeId, facts: &mut Facts) {
        let mut all: BTreeMap<String, i64> = BTreeMap::new();
        for line in &self.lines {
            match &line.event {
                Event::ScoreSet { node: of, .. } if of == node => all.clear(),
                Event::Score {
                    node: of, delta, ..
                } if of == node => {
                    *all.entry(part(&line.key, 3).to_owned()).or_default() += delta;
                }
                _ => {}
            }
        }
        let all = all.into_iter();
        facts
            .gave
            .extend(all.map(|(who, by)| ((node.clone(), who), by)));
    }

    /// One look for each project with a day of work since the last one (ST1).
    fn looks(&self, n: i64) -> Vec<Event> {
        let mut all = Vec::new();
        for (of, days) in &self.world.days {
            let Some(newest) = days.range(..n).next_back().map(|one| day(*one)) else {
                continue;
            };
            if self.state.looked.get(of).is_some_and(|old| newest <= old.0) {
                continue;
            }
            let (mut stale, mut found) = (BTreeSet::new(), BTreeSet::new());
            for (id, one) in &self.mem {
                let is_stale = self
                    .state
                    .nodes
                    .get(id)
                    .and_then(|known| known.bench.as_ref());
                let is_stale = is_stale.is_some_and(|bench| bench.state == BenchState::Stale);
                if one.scope != Scope::Project(of.clone()) || !(one.live || is_stale) {
                    continue;
                }
                match self.world.answer(id, n) {
                    Some(true) => stale.insert(id.clone()),
                    Some(false) => found.insert(id.clone()),
                    None => false,
                };
            }
            if !(stale.is_empty() && found.is_empty()) {
                all.push(Event::Look {
                    project: of.clone(),
                    day: newest,
                    stale: Ids(stale),
                    found: Ids(found),
                });
            }
        }
        all
    }

    /// What the user said again and the ledger hasn't got.
    fn heard(&mut self, n: i64, now: i64) -> Vec<Heard> {
        let all = self.world.again.iter();
        let all = all.filter(|one| one.found <= n && one.at <= now);
        let all = all.filter(|one| self.mem.contains_key(&one.node));
        let mut new = Vec::new();
        for one in all.filter(|one| !self.keys.contains(&source_key(one))) {
            new.push(Heard {
                node: one.node.clone(),
                source: source(one),
                is_new: self.heard.insert(source_key(one)),
            });
        }
        new
    }

    fn sources(&mut self, n: i64, at: &str) {
        for one in self.world.again.clone() {
            if one.found > n || one.written > n || !self.mem.contains_key(&one.node) {
                continue;
            }
            let own = source(&one);
            let event = Event::Source {
                node: one.node.clone(),
                chat: own.chat,
                task: own.task,
                message: own.message,
                day: own.day,
                origin: own.origin,
            };
            self.once(n, at, &source_key(&one), event);
        }
    }

    fn benches(&mut self, n: i64, event: &Event) {
        if let Event::Bench {
            node, state, from, ..
        } = event
        {
            if *state == BenchState::None {
                self.benched_in.remove(node);
            } else {
                assert!(
                    *from >= day(n - 1),
                    "a bench can't count days before its night"
                );
                let is_today = *from == day(n);
                self.benched_in
                    .insert(node.clone(), n - i64::from(!is_today));
            }
        }
    }

    /// What D3 makes of an operation, once KEPT and WARNED hold for it.
    fn does(&mut self, n: i64, op: &Op) {
        let node = op.subject().1.clone();
        let one = self.mem.get(&node).expect("a memory that is there");
        let is_placed = self
            .state
            .nodes
            .get(&node)
            .is_some_and(|known| known.placed.is_some());
        let is_kept = one.pinned || one.by_user || is_placed;
        let is_back = matches!(op, Op::Unbench { .. });
        assert!(
            is_back || !is_kept,
            "NIGHT({n}) touches what the user keeps: {op:?}"
        );
        if let Op::Delete { reason, .. } = op {
            let since = self.benched_in.get(&node);
            let since = since.unwrap_or_else(|| panic!("{node} was on no bench"));
            let had = self.world.active(&one.scope);
            let had = had.iter().filter(|day| *day > since && **day < n).count();
            assert!(
                had >= 30,
                "{node} had {had} days of work to be noticed in, NIGHT({n})"
            );
            self.gone
                .insert(node.clone(), (n, reason.as_str().to_owned()));
            self.buried(&node);
            return;
        }
        let one = self.mem.get_mut(&node).expect("a memory that is there");
        assert_eq!(one.live, !is_back, "{op:?}");
        one.in_root = false;
        one.live = !matches!(op, Op::BenchStale { .. });
    }

    /// The score in thousandths; none once it is deleted.
    pub fn score(&self, node: &str) -> Option<u32> {
        let node = id(node);
        self.mem.get(&node)?;
        self.state.nodes.get(&node)?.score
    }

    pub fn bench(&self, node: &str) -> Option<(BenchState, String, String)> {
        let node = id(node);
        self.mem.get(&node)?;
        let bench = self.state.nodes.get(&node)?.bench.as_ref()?;
        let text = |day: &Date| day.as_str().to_owned();
        Some((bench.state, text(&bench.since), text(&bench.from)))
    }

    pub fn is_live(&self, node: &str) -> bool {
        self.mem.get(&id(node)).is_some_and(|one| one.live)
    }

    /// The keys of D7's lines about a memory, without its `first`, in their order.
    pub fn about(&self, node: &str) -> Vec<String> {
        let node = id(node);
        let own = self.lines.iter().filter(|line| line.night != BEFORE);
        let own = own.filter(|line| line.event.node() == Some(&node));
        let own = own.filter(|line| {
            !matches!(
                line.event,
                Event::Source { .. } | Event::Contradicted { .. } | Event::Cause { .. }
            )
        });
        let keys = own.map(|line| line.key.clone());
        keys.filter(|key| part(key, 2) != "first").collect()
    }

    /// What moved a memory, a word a line, with the days that cost it something.
    pub fn story(&self, node: &str) -> Vec<String> {
        let own = id(node);
        let about = self.about(node);
        let mut words = Vec::new();
        for line in self.lines.iter().filter(|line| line.night != BEFORE) {
            match &line.event {
                Event::Decay { amounts, .. } => {
                    if amounts.values().any(|ids| ids.0.contains(&own)) {
                        words.push("decay".to_owned());
                    }
                }
                Event::Score { .. } | Event::ScoreSet { .. } | Event::Bench { .. }
                    if about.contains(&line.key) =>
                {
                    words.push(part(&line.key, 2).to_owned());
                }
                _ if about.contains(&line.key) => words.push(part(&line.key, 0).to_owned()),
                _ => {}
            }
        }
        words
    }

    pub fn has(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn event(&self, key: &str) -> &Event {
        let mut lines = self.lines.iter();
        let line = lines.find(|line| line.key == key);
        &line.unwrap_or_else(|| panic!("no line {key}")).event
    }

    /// The night in which a line was written.
    pub fn written(&self, key: &str) -> Option<i64> {
        let mut lines = self.lines.iter();
        lines.find(|line| line.key == key).map(|line| line.night)
    }

    pub fn standings(&self) -> BTreeMap<NodeId, Standing> {
        let own = self.mem.keys().filter_map(|id| {
            let known = self.state.nodes.get(id)?;
            let bench = known.bench.as_ref().map(|b| (b.state, b.since.clone()));
            Some((id.clone(), (known.score?, known.strikes.len(), bench)))
        });
        own.collect()
    }

    /// Each night's words for the note, with its night.
    pub fn told(&self) -> Vec<(i64, String)> {
        let all = self.nights.iter();
        all.flat_map(|(n, night)| night.told.iter().map(|one| (*n, one.clone())))
            .collect()
    }

    pub fn ops(&self) -> Vec<(i64, String)> {
        let all = self.nights.iter();
        all.flat_map(|(n, night)| night.ops.iter().map(|one| (*n, one.clone())))
            .collect()
    }
}

fn mark(node: &NodeId, task: &str, is_missed: bool) -> (String, Event) {
    let (node, task) = (node.clone(), task.to_owned());
    if is_missed {
        let key = format!("missed:{node}:{task}");
        (key, Event::Missed { node, task })
    } else {
        let key = format!("notWorking:{node}:{task}");
        (key, Event::NotWorking { node, task })
    }
}

fn source(one: &Again) -> Source {
    Source {
        chat: chat(),
        task: None,
        message: one.message,
        day: day(one.at.div_euclid(DAY)),
        origin: one.origin,
    }
}

pub fn source_key(one: &Again) -> String {
    format!("source:{}:{CH1}:{}", one.node, one.message)
}
