//! The days since the last dream, worked through one by one, oldest first (V2.5 D7 OD).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::{Date, DeleteReason, Kind, NodeId, Scope};
use svapna_store::parse_rfc3339;

use super::facts::{Act, Did, Facts, Final, Memory, Said, TaskUse};
use super::history::who;
use super::numbers::{
    BLAMED, CONTRADICTED, DECAY, FIRST_SCORE, IN_ROOT, LAST_DAYS, LINE, LOOKS, PASSED, RESCUED,
    REVIEWED, SLOW_DECAY,
};
use crate::change::{BenchState, Event, Ids, Label, Origin};
use crate::labels::{after, before};
use crate::state::{LedgerState, NodeState, Source};
use crate::text::Text as _;
use crate::writer::{Op, Told};

/// What a night's days are worked out from.
#[derive(Clone, Copy)]
pub struct Tonight<'a> {
    /// What reading and the user's records say.
    pub facts: &'a Facts,
    /// The files of tonight's tree, without its roots and tombstones.
    pub memories: &'a BTreeMap<NodeId, Memory>,
    /// The typed sources that the ledger hasn't got yet, tonight's and those whose evidence waits (FA2, FA3, ST6).
    pub again: &'a [Again],
    /// The day of the night.
    pub today: &'a Date,
    /// Its time, RFC 3339 in UTC.
    pub at: &'a str,
    /// Whether the ledger has a line with this key.
    pub knows: &'a dyn Fn(&str) -> bool,
}

/// The user said a memory again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Again {
    /// The memory.
    pub node: NodeId,
    /// Where they said it.
    pub source: Source,
    /// Whether tonight found it; else it waits since an earlier night.
    pub is_new: bool,
}

/// One operation, with the bench line that goes when it is left out (E2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The operation.
    pub op: Op,
    /// Its line.
    pub line: Option<(String, Event)>,
}

/// What the days come to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Worked {
    /// The ledger's new lines, in order.
    pub lines: Vec<(String, Event)>,
    /// The operations.
    pub steps: Vec<Step>,
    /// What the note is told.
    pub told: Vec<Told>,
}

/// Works through every day since each scope's last one, then through what holds for tonight (OD1, OD3).
#[must_use]
pub fn days(state: &LedgerState, tonight: Tonight<'_>) -> Worked {
    let mut walk = Walk::new(state, tonight);
    walk.first_sight();
    walk.sort_in();
    for day in walk.all_days() {
        walk.work(&day);
    }
    walk.take(tonight.today);
    walk.say_again();
    walk.marks();
    walk.looks();
    walk.unhide();
    walk.hide();
    walk.last_days();
    walk.end()
}

/// What a day brings a memory, in the order of [`Rank`].
#[derive(Clone)]
enum Item<'a> {
    Act(&'a Act),
    Said(&'a Said),
    Reward(&'a str, i64, &'a NodeId),
    Strike(&'a str, NodeId),
}

/// What the user did and typed by its time; then the tasks by theirs, then by id (OD1).
type Rank = (bool, Option<SystemTime>, String);

struct Walk<'a> {
    before: &'a LedgerState,
    ledger: LedgerState,
    tonight: Tonight<'a>,
    yesterday: Date,
    /// The days on which any project was worked on.
    any_active: BTreeSet<Date>,
    /// The tasks that ended on each day.
    ended: BTreeMap<&'a Date, Vec<&'a TaskUse>>,
    items: BTreeMap<Date, Vec<(Rank, Item<'a>)>>,
    /// The final labels that may save a memory, by day.
    savers: BTreeMap<Date, Vec<(&'a Final, &'a NodeId)>>,
    /// The memories FA1 and FA2 look at on a day that was worked through before the last one.
    near: BTreeMap<Date, BTreeSet<NodeId>>,
    gave: BTreeMap<(NodeId, String), i64>,
    seen_first: BTreeSet<NodeId>,
    demote: BTreeSet<NodeId>,
    gone_tonight: BTreeSet<NodeId>,
    lines: Vec<(String, Event)>,
    keys: BTreeSet<String>,
    steps: Vec<Step>,
    told: Vec<Told>,
}

fn time(at: &str) -> Option<SystemTime> {
    parse_rfc3339(at)
}

impl<'a> Walk<'a> {
    fn new(state: &'a LedgerState, tonight: Tonight<'a>) -> Self {
        let mut ended: BTreeMap<&Date, Vec<&TaskUse>> = BTreeMap::new();
        for task in tonight.facts.tasks.values() {
            ended.entry(&task.ended).or_default().push(task);
        }
        let any_active = state.days.values().flat_map(|days| &days.0).cloned();
        Self {
            before: state,
            ledger: state.clone(),
            tonight,
            yesterday: before(tonight.today),
            any_active: any_active.collect(),
            ended,
            items: BTreeMap::new(),
            savers: BTreeMap::new(),
            near: BTreeMap::new(),
            gave: tonight.facts.gave.clone(),
            seen_first: BTreeSet::new(),
            demote: BTreeSet::new(),
            gone_tonight: BTreeSet::new(),
            lines: Vec::new(),
            keys: BTreeSet::new(),
            steps: Vec::new(),
            told: Vec::new(),
        }
    }

    fn end(mut self) -> Worked {
        self.pinned_below();
        for id in std::mem::take(&mut self.demote) {
            let is_hidden = self.steps.iter().any(|step| *step.op.subject().1 == id);
            let Some(memory) = self.memory(&id).filter(|_| !is_hidden) else {
                continue;
            };
            // The user may have placed it after the day it fell.
            if self.is_kept(&id, memory) {
                continue;
            }
            let scope = memory.scope.clone();
            let line = self.last_bench(&id, BenchState::Deletion);
            let op = Op::Demote { scope, id };
            self.steps.push(Step { op, line });
        }
        Worked {
            lines: self.lines,
            steps: self.steps,
            told: self.told,
        }
    }

    /// Takes the memory's newest bench line out of the plain ones when it is of `state`; one that a later day ended stays (E2).
    fn last_bench(&mut self, id: &NodeId, state: BenchState) -> Option<(String, Event)> {
        let is_its =
            |(_, event): &(_, Event)| matches!(event, Event::Bench { node, .. } if node == id);
        let last = self.lines.iter().rposition(is_its)?;
        let is_own = matches!(&self.lines[last].1, Event::Bench { state: of, .. } if *of == state);
        is_own.then(|| self.lines.remove(last))
    }

    /// Adds a line whose key is new; false when it is known or its memory has no score.
    fn add(&mut self, key: String, event: Event) -> bool {
        if (self.tonight.knows)(&key) || self.keys.contains(&key) || !self.ledger.takes(&event) {
            return false;
        }
        self.count(&key, &event);
        self.ledger.add(&key, event.clone(), self.tonight.at);
        self.keys.insert(key.clone());
        self.lines.push((key, event));
        true
    }

    /// What each task gave a memory since its score was last set (PT4).
    fn count(&mut self, key: &str, event: &Event) {
        match event {
            Event::ScoreSet { node, .. } => self.gave.retain(|(of, _), _| of != node),
            Event::Score { node, delta, .. } => {
                let who = who(key).unwrap_or_default();
                *self.gave.entry((node.clone(), who)).or_default() += delta;
            }
            _ => {}
        }
    }

    fn memory(&self, id: &NodeId) -> Option<&'a Memory> {
        self.tonight.memories.get(id)
    }

    fn known(&self, id: &NodeId) -> Option<&NodeState> {
        self.ledger.nodes.get(id)
    }

    fn score(&self, id: &NodeId) -> Option<u32> {
        self.known(id)?.score
    }

    fn state_of(&self, id: &NodeId) -> BenchState {
        let bench = self.known(id).and_then(|node| node.bench.as_ref());
        bench.map_or(BenchState::None, |bench| bench.state)
    }

    /// The memories with a score, never an index (NU3).
    fn scored(&self) -> Vec<(&'a NodeId, &'a Memory)> {
        let all = self.tonight.memories.iter();
        all.filter(|(id, memory)| memory.kind != Kind::Index && self.score(id).is_some())
            .collect()
    }

    /// Whether the user pinned, wrote, edited or placed it, by tonight's tree (FA5, ST2).
    fn is_kept(&self, id: &NodeId, memory: &Memory) -> bool {
        let placed = self.known(id).is_some_and(|node| node.placed.is_some());
        memory.pinned || memory.by_user || placed
    }

    /// Up to which day the scope was worked through before tonight.
    fn done(&self, scope: &Scope) -> Option<&'a Date> {
        self.before.decayed.get(scope).map(|day| &day.0)
    }

    /// The day something of `wanted` counts on: that day, or the last ended one when it was worked through already (OD2).
    fn date(&self, scope: &Scope, wanted: &Date) -> Date {
        if self.done(scope).is_some_and(|done| wanted <= done) {
            return self.yesterday.clone();
        }
        wanted.min(self.tonight.today).clone()
    }

    fn active(&self, scope: &Scope) -> Option<&BTreeSet<Date>> {
        match scope {
            Scope::User => Some(&self.any_active),
            Scope::Project(project) => self.ledger.days.get(project).map(|days| &days.0),
        }
    }

    /// The active days after `from` up to `to`.
    fn count_days(&self, scope: &Scope, from: &Date, to: &Date) -> usize {
        let days = self.active(scope).into_iter().flatten();
        days.filter(|day| *day > from && *day <= to).count()
    }

    /// Whether what the user did counts at all: before the first dream only places do (NU4).
    fn is_since_first(&self, act: &Act) -> bool {
        let began = self.ledger.began.as_deref().and_then(time);
        began.is_some_and(|began| time(&act.at).is_some_and(|at| at >= began))
    }

    fn acts_on(&self, id: &NodeId) -> impl Iterator<Item = &'a Act> {
        let acts = self.tonight.facts.acts.iter();
        let id = id.clone();
        acts.filter(move |act| act.node == id)
    }

    /// The day a deleted memory came back; before it the memory counts as gone (RP5).
    fn back_since(&self, id: &NodeId) -> Option<&'a Date> {
        let back = Did::Restored { buried: true };
        let acts = self.acts_on(id).filter(|act| act.did == back);
        let acts = acts.filter(|act| self.is_since_first(act));
        acts.last().map(|act| &act.day)
    }

    /// Whether it has a score at the end of `day`.
    fn is_there(&self, id: &NodeId, day: &Date) -> bool {
        let first = self.known(id).and_then(|node| node.first.as_ref());
        first.is_none_or(|first| first <= day)
            && self.back_since(id).is_none_or(|since| since <= day)
    }

    /// Whether it was pinned at the end of `day` (DY2).
    fn is_pinned(&self, id: &NodeId, day: &Date) -> bool {
        let mut pinned = self.tonight.facts.pinned.contains(id);
        for act in self.acts_on(id).filter(|act| act.day <= *day) {
            match act.did {
                Did::Pinned => pinned = true,
                Did::Unpinned | Did::Restored { buried: true } => pinned = false,
                _ => {}
            }
        }
        pinned
    }

    /// Its typed sources, tonight's too.
    fn typed(&self, id: &NodeId) -> Vec<Source> {
        let known = self.known(id).into_iter().flat_map(|node| &node.sources);
        let again = self.tonight.again.iter();
        let again = again.filter(|one| one.node == *id).map(|one| &one.source);
        let mut all: Vec<Source> = Vec::new();
        for one in known.chain(again) {
            let is_same = |other: &Source| (&other.chat, other.message) == (&one.chat, one.message);
            if one.origin == Origin::Typed && !all.iter().any(is_same) {
                all.push(one.clone());
            }
        }
        all.sort_by(|a, b| (&a.day, &a.chat, a.message).cmp(&(&b.day, &b.chat, b.message)));
        all
    }

    /// NU4: a memory nobody has seen yet gets its score before anything else.
    fn first_sight(&mut self) {
        for (id, memory) in self.tonight.memories {
            if memory.kind == Kind::Index || !memory.live || self.score(id).is_some() {
                continue;
            }
            let made = |did| matches!(did, Did::Made | Did::Restored { buried: true });
            let acts = self.acts_on(id);
            let acts = acts.filter(|act| made(act.did) && self.is_since_first(act));
            let day = acts.last().map_or(self.tonight.today, |act| &act.day);
            let event = Event::ScoreSet {
                node: id.clone(),
                value: FIRST_SCORE,
                day: day.clone(),
            };
            if self.add(format!("scoreSet:{id}:first"), event) {
                self.seen_first.insert(id.clone());
            }
        }
    }

    /// Puts everything that isn't decay under the day it counts on.
    fn sort_in(&mut self) {
        for act in &self.tonight.facts.acts {
            let rank = (false, time(&act.at), String::new());
            // After midnight a night still has the day on which it began.
            let day = (&act.day).min(self.tonight.today).clone();
            self.put(day, &act.node, rank, Item::Act(act));
        }
        for said in &self.tonight.facts.said {
            if let Some(memory) = self.memory(&said.node) {
                let rank = (false, said.at.as_deref().and_then(time), said.by.clone());
                let day = self.date(&memory.scope, &said.day);
                self.put(day, &said.node, rank, Item::Said(said));
            }
        }
        for (id, memory) in self.scored() {
            for source in self.typed(id) {
                let day = self.date(&memory.scope, &source.day);
                self.near.entry(day).or_default().insert(id.clone());
            }
            // A night that ran on that day didn't look at it yet, and no night may have come since.
            let known = self.known(id);
            let benched = known.and_then(|node| node.benched.as_ref());
            let done = self.done(&memory.scope).max(benched);
            let scored = known.and_then(|node| node.scored.as_ref());
            if let Some(day) = scored.filter(|day| done < Some(day)).cloned() {
                self.near.entry(day).or_default().insert(id.clone());
            }
        }
        self.sort_tasks();
        for items in self.items.values_mut() {
            items.sort_by(|(one, _), (other, _)| one.cmp(other));
        }
    }

    fn put(&mut self, day: Date, node: &NodeId, rank: Rank, item: Item<'a>) {
        let near = self.near.entry(day.clone()).or_default();
        near.insert(node.clone());
        self.items.entry(day).or_default().push((rank, item));
    }

    /// PT1 to PT3: what the tasks give whose labels are final.
    fn sort_tasks(&mut self) {
        let facts = self.tonight.facts;
        let mut closed: BTreeMap<&str, &Date> = BTreeMap::new();
        for label in &facts.finals {
            let task = label.task.as_str();
            let (Some(own), true) = (facts.tasks.get(task), self.ledger.labels.contains_key(task))
            else {
                continue;
            };
            closed.insert(task, &label.closed);
            let used = own.used.as_ref();
            for node in used.into_iter().flat_map(|used| &used.declared) {
                let Some(memory) = self.memory(node) else {
                    continue;
                };
                let day = self.date(&memory.scope, &label.closed);
                let was_shown = used.is_some_and(|used| used.shown.contains(node));
                if let Some(points) = reward(label, was_shown) {
                    let rank = (true, own.at, format!("{task}:reward:{node}"));
                    let item = Item::Reward(task, points, node);
                    self.put(day.clone(), node, rank, item);
                }
                self.near
                    .entry(day.clone())
                    .or_default()
                    .insert(node.clone());
                self.savers.entry(day).or_default().push((label, node));
            }
        }
        let causes: Vec<_> = self.ledger.causes.iter().collect();
        let mut found = Vec::new();
        for (task, blame) in causes {
            let Some(node) = &blame.node else { continue };
            let label = self.ledger.labels.get(task).map(|found| found.label);
            let is_bad = matches!(
                label,
                Some(Label::PassedAfterRetry | Label::Corrected | Label::Failed)
            );
            if is_bad && !(self.tonight.knows)(&format!("strike:{node}:{task}")) {
                found.push((task.clone(), node.clone()));
            }
        }
        for (task, node) in found {
            let own = facts.tasks.get_key_value(&task);
            let (Some((task, own)), Some(memory)) = (own, self.memory(&node)) else {
                continue;
            };
            let had = own.used.as_ref().is_some_and(|used| used.had(&node));
            if had {
                let day = closed.get(task.as_str());
                let day = day.map_or_else(
                    || self.yesterday.clone(),
                    |day| self.date(&memory.scope, day),
                );
                let rank = (true, own.at, format!("{task}:strike"));
                self.put(day, &node, rank, Item::Strike(task, node.clone()));
            }
        }
    }

    /// The days before today on which anything happens, the last ended one always.
    fn all_days(&self) -> BTreeSet<Date> {
        let scopes = self.tonight.memories.values().map(|memory| &memory.scope);
        let scopes: BTreeSet<&Scope> = scopes.collect();
        let mut all: BTreeSet<Date> = self.near.keys().cloned().collect();
        for scope in scopes {
            let days = self.active(scope).into_iter().flatten();
            let new = days.filter(|day| self.done(scope).is_none_or(|done| *day > done));
            all.extend(new.cloned());
        }
        // One that came back under the line falls on the next day, also on one without work.
        let back = self.scored().into_iter().filter_map(|(id, _)| {
            let benched = self.before.nodes.get(id)?.benched.as_ref()?;
            Some((id, after(benched, 1)))
        });
        all.extend(
            back.filter(|(id, day)| self.is_loose(id, day))
                .map(|(_, day)| day),
        );
        all.insert(self.yesterday.clone());
        all.retain(|day| day < self.tonight.today);
        all
    }

    /// One ended day (OD1).
    fn work(&mut self, day: &Date) {
        self.take(day);
        self.decay(day);
        self.fall(day);
        self.rescue(day);
    }

    /// What the user did and typed that day, then the points.
    fn take(&mut self, day: &Date) {
        for (_, item) in self.items.remove(day).unwrap_or_default() {
            match item {
                Item::Act(act) => self.act(act),
                Item::Said(said) => self.contradict(said, day),
                Item::Reward(task, points, node) => self.reward(task, node, points, day),
                Item::Strike(task, node) => self.strike(task, &node, day),
            }
        }
    }

    /// US2.
    fn act(&mut self, act: &Act) {
        let Some(memory) = self.memory(&act.node) else {
            return;
        };
        let (node, day, commit) = (act.node.clone(), act.day.clone(), act.commit);
        if act.did == Did::Placed {
            let key = format!("placedByUser:{node}:{commit}");
            self.add(key, Event::PlacedByUser { node, day });
            return;
        }
        let has_score = memory.kind != Kind::Index && self.score(&node).is_some();
        if !has_score || !self.is_since_first(act) {
            return;
        }
        match act.did {
            Did::Restored { buried } => {
                if !self.clear(act) {
                    return;
                }
                let is_low = self.score(&node) < Some(FIRST_SCORE);
                if is_low || (buried && !self.seen_first.contains(&node)) {
                    let event = Event::ScoreSet {
                        node: node.clone(),
                        value: FIRST_SCORE,
                        day: day.clone(),
                    };
                    self.add(format!("scoreSet:{node}:restore:{commit}"), event);
                }
                if self.state_of(&node) != BenchState::None {
                    self.off(&node, &day);
                }
            }
            Did::Reworded => drop(self.clear(act)),
            Did::Recoded => {
                let key = format!("codeChanged:{node}:{commit}");
                self.add(key, Event::CodeChanged { node, day });
            }
            Did::Pinned => {
                let bench = self.known(&node).and_then(|node| node.bench.as_ref());
                // A bench of that day or a later one came after the pin.
                if bench.is_some_and(|b| b.state == BenchState::Deletion && b.since < day) {
                    self.off(&node, &day);
                }
            }
            Did::Placed | Did::Made | Did::Unpinned => {}
        }
    }

    fn clear(&mut self, act: &Act) -> bool {
        let node = act.node.clone();
        let event = Event::Cleared {
            node: node.clone(),
            day: act.day.clone(),
            at: act.at.clone(),
        };
        self.add(format!("cleared:{node}:{}", act.commit), event)
    }

    fn bench(&mut self, id: &NodeId, state: BenchState, since: &Date, from: &Date) -> bool {
        // A stale bench that starts again has the day it counts from in its key (E1).
        let day = if state == BenchState::Stale && self.state_of(id) == state {
            from
        } else {
            since
        };
        let key = format!("bench:{id}:{}:{}", state.as_str(), day.as_str());
        let event = Event::Bench {
            node: id.clone(),
            state,
            since: since.clone(),
            from: from.clone(),
            until: None,
        };
        self.add(key, event)
    }

    fn off(&mut self, id: &NodeId, day: &Date) -> bool {
        self.bench(id, BenchState::None, day, day)
    }

    /// Whether the user's words in this task contradict the memory (PT4).
    fn is_against(&self, task: &str, id: &NodeId) -> bool {
        let by = format!("t:{task}");
        self.known(id)
            .is_some_and(|node| node.contradicted.contains(&by))
    }

    /// PT4: the task's total for the memory becomes exactly -25.
    fn contradict(&mut self, said: &Said, day: &Date) {
        let Some(memory) = self.memory(&said.node) else {
            return;
        };
        let at = said.at.as_deref().and_then(time);
        let is_older = |than: &str| at.is_some_and(|at| time(than).is_some_and(|than| at < than));
        let fresh = self.ledger.fresh.as_ref();
        let is_confirmed = self
            .known(&said.node)
            .is_some_and(|node| node.contradicted.contains(&said.by));
        if memory.kind == Kind::Index
            || !is_confirmed
            || is_older(&memory.created)
            || fresh.is_some_and(|fresh| is_older(&fresh.at))
        {
            return;
        }
        let who = said.by.split_once(':').map_or(&*said.by, |(_, who)| who);
        let node = said.node.clone();
        let gave = self.gave.get(&(node.clone(), who.to_owned()));
        let delta = CONTRADICTED - gave.copied().unwrap_or_default();
        let key = format!("score:{node}:contradicted:{who}");
        let day = day.clone();
        self.add(key, Event::Score { node, delta, day });
    }

    /// Whether a task may still give or take: it ended after the memory's first day, and what it said against it isn't charged twice (PT1, PT4).
    fn is_late_enough(&self, task: &str, id: &NodeId) -> bool {
        let ended = self.tonight.facts.tasks.get(task).map(|task| &task.ended);
        let known = self.known(id);
        let first = known.and_then(|node| node.first.as_ref().or(node.anew.as_ref()));
        ended.is_some_and(|ended| first.is_none_or(|first| ended > first))
    }

    /// PT2.
    fn reward(&mut self, task: &str, id: &NodeId, points: i64, day: &Date) {
        let is_index = self.memory(id).is_none_or(|m| m.kind == Kind::Index);
        if is_index || !self.is_late_enough(task, id) || self.is_against(task, id) {
            return;
        }
        let event = Event::Score {
            node: id.clone(),
            delta: points,
            day: day.clone(),
        };
        self.add(format!("score:{id}:reward:{task}"), event);
    }

    /// Whether the task started before the memory's text was last cleared (US3).
    fn is_of_old_text(&self, task: &str, id: &NodeId) -> bool {
        let cleared = self.known(id).and_then(|node| node.cleared.as_deref());
        let started = self.tonight.facts.started.get(task);
        let pair = cleared.and_then(time).zip(started.and_then(|at| time(at)));
        pair.is_some_and(|(cleared, started)| started < cleared)
    }

    /// PT3.
    fn strike(&mut self, task: &str, id: &NodeId, day: &Date) {
        let is_index = self.memory(id).is_none_or(|m| m.kind == Kind::Index);
        let has_score = !is_index && self.score(id).is_some();
        if !has_score || !self.is_late_enough(task, id) || self.is_of_old_text(task, id) {
            return;
        }
        let event = Event::Strike {
            node: id.clone(),
            task: task.to_owned(),
            day: day.clone(),
        };
        if !self.add(format!("strike:{id}:{task}"), event) {
            return;
        }
        let strikes = self.known(id).map(|node| node.strikes.clone());
        let strikes = strikes.unwrap_or_default();
        let charged = match strikes.len() {
            0 | 1 => &[][..],
            2 => &strikes[..],
            more => &strikes[more - 1..],
        };
        for strike in charged {
            if self.is_against(&strike.task, id) {
                continue;
            }
            let event = Event::Score {
                node: id.clone(),
                delta: BLAMED,
                day: day.clone(),
            };
            self.add(format!("score:{id}:blame:{}", strike.task), event);
        }
    }

    /// DY: one line for each scope with a memory and an active day.
    fn decay(&mut self, day: &Date) {
        let mut scopes: BTreeMap<(bool, &Scope), Vec<(&NodeId, &Memory)>> = BTreeMap::new();
        for (id, memory) in self.scored() {
            if self.is_there(id, day) {
                let key = (memory.scope == Scope::User, &memory.scope);
                scopes.entry(key).or_default().push((id, memory));
            }
        }
        for ((_, scope), memories) in scopes {
            let is_active = self.active(scope).is_some_and(|days| days.contains(day));
            if !is_active || self.done(scope).is_some_and(|done| day <= done) {
                continue;
            }
            let tasks = self.ended.get(day).into_iter().flatten();
            let tasks: Vec<_> = tasks
                .filter(|task| match scope {
                    Scope::User => true,
                    Scope::Project(project) => task.project == *project,
                })
                .filter_map(|task| task.used.as_ref())
                .collect();
            let mut amounts: BTreeMap<u32, Ids> = BTreeMap::new();
            for (id, memory) in memories {
                let known = self.known(id);
                let is_new = known.is_some_and(|n| n.anew.as_ref().is_some_and(|a| day <= a));
                let is_used = tasks.iter().any(|used| used.declared.contains(id));
                let is_hidden = self.state_of(id) == BenchState::Stale || !memory.live;
                if is_new || is_used || is_hidden || self.is_pinned(id, day) {
                    continue;
                }
                let in_root = if tasks.is_empty() {
                    memory.in_root
                } else {
                    tasks.iter().any(|used| used.shown.contains(id))
                };
                let slow = matches!(memory.kind, Kind::UserPreference | Kind::Behavior);
                let whole = if slow { SLOW_DECAY } else { DECAY };
                let lost = if in_root { whole / 2 } else { whole };
                amounts.entry(lost).or_default().0.insert(id.clone());
                self.near.entry(day.clone()).or_default().insert(id.clone());
            }
            let event = Event::Decay {
                scope: scope.clone(),
                day: day.clone(),
                amounts,
            };
            let key = format!("decay:{}:{}", scope.text(), day.as_str());
            self.add(key, event);
        }
    }

    /// The memories FA1 and FA2 look at on `day`: all on the last ended one, else those with something on it and no newer line.
    fn looked_at(&self, day: &Date) -> Vec<(&'a NodeId, &'a Memory)> {
        let near = self.near.get(day);
        let mut all = self.scored();
        all.retain(|(id, _)| {
            let node = self.known(id);
            let is_newer = |of: Option<&Date>| of.is_some_and(|of| of > day);
            let is_near = *day == self.yesterday
                || near.is_some_and(|near| near.contains(*id))
                || self.is_loose(id, day);
            // On the last ended day an earlier run of today may have written a newer one.
            is_near
                && self.is_there(id, day)
                && (*day == self.yesterday || !is_newer(node.and_then(|n| n.scored.as_ref())))
        });
        all
    }

    /// Whether it began the night under the line and on no bench, as one does whose code was found again.
    fn is_loose(&self, id: &NodeId, day: &Date) -> bool {
        self.before.nodes.get(id).is_some_and(|node| {
            let is_low = node.score.is_some_and(|score| score < LINE);
            is_low && node.bench.is_none() && node.benched.as_ref() < Some(day)
        })
    }

    /// FA1.
    fn fall(&mut self, day: &Date) {
        for (id, memory) in self.looked_at(day) {
            let node = self.known(id);
            let is_newer =
                node.is_some_and(|n| n.benched.as_ref().max(n.scored.as_ref()) > Some(day));
            let is_low = self.score(id).is_some_and(|score| score < LINE);
            let is_free = self.state_of(id) == BenchState::None && !is_newer;
            if !is_low || !is_free || !memory.live || self.is_pinned(id, day) {
                continue;
            }
            let from = self.yesterday.clone();
            let fell = self.bench(id, BenchState::Deletion, day, &from);
            if fell && memory.in_root {
                self.demote.insert(id.clone());
            }
        }
    }

    /// FA2, and a deletion bench that has lost its reason.
    fn rescue(&mut self, day: &Date) {
        for (id, _) in self.looked_at(day) {
            let bench = self.known(id).and_then(|node| node.bench.clone());
            let Some(bench) = bench.filter(|b| b.state == BenchState::Deletion && b.since <= *day)
            else {
                continue;
            };
            if self.is_pinned(id, day) {
                self.off(id, day);
                continue;
            }
            if let Some(key) = self.saved_by(id, &bench.since, day) {
                if self.score(id) < Some(RESCUED) {
                    let event = Event::ScoreSet {
                        node: id.clone(),
                        value: RESCUED,
                        day: day.clone(),
                    };
                    self.add(key, event);
                }
                self.off(id, day);
            } else if self.score(id) >= Some(LINE) {
                self.off(id, day);
            }
        }
    }

    /// The key of what saves a memory that fell on `since`: the user's words, or a task that used it.
    fn saved_by(&self, id: &NodeId, since: &Date, day: &Date) -> Option<String> {
        let memory = self.memory(id)?;
        let typed = self.typed(id);
        let is_new = |key: &String| !(self.tonight.knows)(key) && !self.keys.contains(key);
        let words = typed
            .iter()
            .filter(|source| source.day > *since && self.date(&memory.scope, &source.day) == *day);
        let mut words =
            words.map(|source| format!("scoreSet:{id}:rescue:{}:{}", source.chat, source.message));
        if let Some(key) = words.find(is_new) {
            return Some(key);
        }
        let last_typed = typed.iter().map(|source| &source.day);
        let last_typed = last_typed.filter(|typed| *typed <= day).max();
        let against = self.known(id).and_then(|node| node.against.as_ref());
        let is_doubted = against.is_some_and(|against| last_typed.is_none_or(|t| against >= t));
        let savers = self.savers.get(day).into_iter().flatten();
        let mut savers = savers.filter(|(label, of)| *of == id && self.saves(label, id, since));
        savers
            .find(|(label, _)| {
                let is_good = matches!(label.label, Label::PassedFirst | Label::ReviewedClean);
                is_good || !is_doubted
            })
            .map(|(label, _)| format!("scoreSet:{id}:rescue:{}", label.task))
            .filter(is_new)
    }

    /// Whether the task's use of the memory counts for it (FA2, D7-P1).
    fn saves(&self, label: &Final, id: &NodeId, since: &Date) -> bool {
        let task = label.task.as_str();
        let ended = self.tonight.facts.tasks.get(task).map(|task| &task.ended);
        let blame = self.ledger.causes.get(task);
        let is_given_up = match label.label {
            Label::Discarded | Label::Abandoned => true,
            Label::NoSignal => label.unread,
            _ => false,
        };
        !is_given_up
            && ended.is_some_and(|ended| ended > since)
            && blame.is_none_or(|blame| blame.node.as_ref() != Some(id))
            && !self.is_against(task, id)
    }

    /// ST6: the user said a hidden memory again, so its days start anew.
    fn say_again(&mut self) {
        for Again {
            node: id,
            source,
            is_new,
        } in self.tonight.again
        {
            let bench = self.known(id).and_then(|node| node.bench.clone());
            let (Some(memory), Some(bench)) = (self.memory(id), bench) else {
                continue;
            };
            let is_typed = source.origin == Origin::Typed && *is_new;
            let from = (&source.day).max(&self.yesterday).clone();
            if bench.state != BenchState::Stale || !is_typed || from <= bench.from {
                continue;
            }
            if self.bench(id, BenchState::Stale, &bench.since, &from) {
                let told = Told::CodeGone(memory.scope.clone(), id.clone());
                self.told.push(told);
            }
        }
    }

    /// RP1, RP2 and US3: what tasks say of a memory that was in front of them.
    fn marks(&mut self) {
        let mut counts: BTreeMap<(bool, NodeId), usize> = BTreeMap::new();
        for mark in &self.tonight.facts.marks {
            let (key, node, task, is_missed) = match mark {
                Event::NotWorking { node, task } => ("notWorking", node, task, false),
                Event::Missed { node, task } => ("missed", node, task, true),
                _ => continue,
            };
            let is_index = self.memory(node).is_none_or(|m| m.kind == Kind::Index);
            if is_index || self.is_of_old_text(task, node) {
                continue;
            }
            let had = self.marks_of(node, is_missed);
            counts.entry((is_missed, node.clone())).or_insert(had);
            self.add(format!("{key}:{node}:{task}"), mark.clone());
        }
        for ((is_missed, id), had) in counts {
            let Some(memory) = self.memory(&id) else {
                continue;
            };
            // Each new pair of tasks is told once.
            if self.marks_of(&id, is_missed) / 2 > had / 2 {
                let scope = memory.scope.clone();
                self.told.push(if is_missed {
                    Told::Missed(scope, id)
                } else {
                    Told::NotWorking(scope, id)
                });
            }
        }
    }

    fn marks_of(&self, id: &NodeId, is_missed: bool) -> usize {
        self.known(id).map_or(0, |node| {
            if is_missed {
                node.missed.len()
            } else {
                node.not_working.len()
            }
        })
    }

    /// ST2: tonight's looks at code, and the user's own memories whose code is gone.
    fn looks(&mut self) {
        for look in &self.tonight.facts.looks {
            let Event::Look {
                project,
                day,
                stale,
                found,
            } = look
            else {
                continue;
            };
            let has_score = |id: &&NodeId| self.score(id).is_some();
            let stale: BTreeSet<NodeId> = stale.0.iter().filter(has_score).cloned().collect();
            let found: BTreeSet<NodeId> = found.0.iter().filter(has_score).cloned().collect();
            if stale.is_empty() && found.is_empty() {
                continue;
            }
            let event = Event::Look {
                project: project.clone(),
                day: day.clone(),
                stale: Ids(stale.clone()),
                found: Ids(found),
            };
            let is_new = self.add(format!("look:{project}:{}", day.as_str()), event);
            for id in stale.iter().filter(|_| is_new) {
                let looks = self.known(id).map_or(0, |node| node.gone.0.len());
                let Some(memory) = self.memory(id) else {
                    continue;
                };
                if looks == LOOKS && memory.live && self.is_kept(id, memory) {
                    let told = Told::CodeGone(memory.scope.clone(), id.clone());
                    self.told.push(told);
                }
            }
            self.gone_tonight.extend(stale);
        }
    }

    /// ST4: some of its code is there again.
    fn unhide(&mut self) {
        for (id, memory) in self.scored() {
            let is_found = self.known(id).is_some_and(|node| node.gone.0.is_empty());
            if memory.live || self.state_of(id) != BenchState::Stale || !is_found {
                continue;
            }
            let day = self.yesterday.clone();
            if self.off(id, &day) {
                let line = self.last_bench(id, BenchState::None);
                let (scope, id) = (memory.scope.clone(), id.clone());
                let op = Op::Unbench { scope, id };
                self.steps.push(Step { op, line });
            }
        }
    }

    /// ST2: all of its code was gone in its last two looks.
    fn hide(&mut self) {
        for (id, memory) in self.scored() {
            let gone = self.known(id).map(|node| node.gone.0.clone());
            let gone = gone.unwrap_or_default();
            let is_on = matches!(self.state_of(id), BenchState::None | BenchState::Deletion);
            if gone.len() < LOOKS || !is_on || !memory.live || self.is_kept(id, memory) {
                continue;
            }
            let newest = gone.last().filter(|_| self.gone_tonight.contains(id));
            let since = newest.unwrap_or(&self.yesterday).clone();
            let from = self.yesterday.clone();
            if self.bench(id, BenchState::Stale, &since, &from) {
                let line = self.last_bench(id, BenchState::Stale);
                let (scope, id) = (memory.scope.clone(), id.clone());
                let op = Op::BenchStale { scope, id };
                self.steps.push(Step { op, line });
            }
        }
    }

    /// FA3, FA5 and ST5: what has had its 30 days.
    fn last_days(&mut self) {
        for (id, memory) in self.scored() {
            let Some(bench) = self.known(id).and_then(|node| node.bench.clone()) else {
                continue;
            };
            let count = |to: &Date| self.count_days(&memory.scope, &bench.from, to);
            let is_due = count(&self.yesterday) >= LAST_DAYS;
            let is_kept = self.is_kept(id, memory);
            let reason = match bench.state {
                BenchState::Stale if self.gone_tonight.contains(id) && !is_kept => {
                    DeleteReason::Stale
                }
                BenchState::Deletion if self.score(id) < Some(LINE) && !memory.pinned => {
                    DeleteReason::Faded
                }
                _ => continue,
            };
            if !is_due {
                continue;
            }
            let (scope, id) = (memory.scope.clone(), id.clone());
            if is_kept {
                let was_due = self
                    .done(&scope)
                    .is_some_and(|done| count(done) >= LAST_DAYS);
                if !was_due {
                    self.told.push(Told::BelowLine(scope, id));
                }
            } else if reason == DeleteReason::Stale || !self.may_be_saved(&id, &bench.since) {
                let op = Op::Delete { scope, id, reason };
                self.steps.push(Step { op, line: None });
            }
        }
    }

    /// Whether a task without a label has declared it, or the user said it again today (FA3).
    fn may_be_saved(&self, id: &NodeId, since: &Date) -> bool {
        let facts = self.tonight.facts;
        let mut waiting = facts.tasks.iter().filter(|(task, own)| {
            let declared = own.used.as_ref().is_some_and(|u| u.declared.contains(id));
            declared && !self.ledger.labels.contains_key(*task)
        });
        let today = self.tonight.today;
        let mut typed = self.typed(id).into_iter();
        facts.open.contains(id)
            || waiting.next().is_some()
            || typed.any(|source| source.day > *since && source.day >= *today)
    }

    /// FA4: a pinned memory whose score went under the line tonight.
    fn pinned_below(&mut self) {
        for (id, memory) in self.scored() {
            let old = self.before.nodes.get(id).and_then(|node| node.score);
            let was_above = old.is_none_or(|old| old >= LINE);
            if memory.pinned && was_above && self.score(id) < Some(LINE) {
                let told = Told::BelowLine(memory.scope.clone(), id.clone());
                self.told.push(told);
            }
        }
    }
}

/// PT2: the points of a label for a memory that was declared, and shown in the root or not.
fn reward(label: &Final, was_shown: bool) -> Option<i64> {
    let points = match label.label {
        Label::PassedFirst => PASSED,
        Label::ReviewedClean => REVIEWED,
        _ => return None,
    };
    let points = if was_shown { IN_ROOT } else { points };
    (!label.weakened).then_some(points)
}
