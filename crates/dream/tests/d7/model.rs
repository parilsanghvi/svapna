//! REF: the rules of D7 once more, as a loop over days of the world itself. It shares nothing with svapna but the names of labels and benches.

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::reading::Cause;
use svapna_dream::{BenchState, Label};
use svapna_memory::{Kind, NodeId, Scope};

use crate::world::*;

/// The state of a bench, its first day, and the day from which its days count.
type Bench = (BenchState, i64, i64);

#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Entry {
    pub scope: Scope,
    pub kind: Kind,
    pub live: bool,
    pub in_root: bool,
    pub pinned: bool,
    pub by_user: bool,
    pub placed: bool,
    made: i64,
    /// When it was first made, also for one that was deleted and came back.
    created: i64,
    pub score: Option<i64>,
    first: i64,
    anew: i64,
    pub strikes: Vec<String>,
    gave: BTreeMap<String, i64>,
    /// The tasks and items whose words contradict it.
    against: BTreeSet<String>,
    against_on: Option<i64>,
    cleared: Option<i64>,
    pub bench: Option<Bench>,
    /// The newest days of a bench line, and of a line about its score.
    benched_on: Option<i64>,
    scored_on: Option<i64>,
    gone: Vec<i64>,
    /// The words that saved it once.
    used_words: BTreeSet<u64>,
}

/// What counts on each day, in its order.
type Things = BTreeMap<i64, Vec<((bool, i64, String), Thing)>>;

/// Something that counts on a day.
enum Thing {
    Act(UserAct, bool),
    Words(Against),
    Reward(Task, NodeId),
    Strike(Task, NodeId),
}

#[derive(Clone)]
pub struct Model {
    world: World,
    pub all: BTreeMap<NodeId, Entry>,
    buried: BTreeMap<NodeId, Entry>,
    worked: BTreeMap<Scope, i64>,
    looked: BTreeMap<String, i64>,
    last_run: Option<i64>,
    acts: usize,
    /// Which words against which memory have counted, and which labels are final.
    heard: BTreeSet<(NodeId, String)>,
    asked: BTreeSet<(NodeId, i64)>,
    labelled: BTreeSet<String>,
    caused: BTreeSet<String>,
    demoted: BTreeSet<NodeId>,
    handed: BTreeSet<(NodeId, u64)>,
    pins: Vec<(i64, i64, NodeId, bool)>,
    first_pins: BTreeSet<NodeId>,
    pub deleted: BTreeMap<NodeId, i64>,
}

const FULL: i64 = 100_000;

fn give(entry: &mut Entry, who: Option<&str>, delta: i64, day: i64) {
    let Some(score) = entry.score else { return };
    entry.score = Some((score + delta).clamp(0, FULL));
    if let Some(who) = who {
        *entry.gave.entry(who.to_owned()).or_default() += delta;
        entry.scored_on = entry.scored_on.max(Some(day));
    }
}

fn set(entry: &mut Entry, score: i64, day: i64) {
    entry.score = Some(score);
    entry.gave.clear();
    entry.scored_on = entry.scored_on.max(Some(day));
}

fn unbench(entry: &mut Entry, day: i64) {
    entry.bench = None;
    entry.benched_on = entry.benched_on.max(Some(day));
}

fn is_bad(label: Label) -> bool {
    matches!(
        label,
        Label::PassedAfterRetry | Label::Corrected | Label::Failed
    )
}

impl Model {
    pub fn new(world: World) -> Self {
        let entry = |start: &Start| Entry {
            scope: start.scope.clone(),
            kind: start.kind,
            live: start.live,
            in_root: start.in_root,
            pinned: start.pinned,
            by_user: start.by_user,
            placed: false,
            made: on(-40, 0),
            created: on(-40, 0),
            score: None,
            first: 0,
            anew: 0,
            strikes: Vec::new(),
            gave: BTreeMap::new(),
            against: BTreeSet::new(),
            against_on: None,
            cleared: None,
            bench: None,
            benched_on: None,
            scored_on: None,
            gone: Vec::new(),
            used_words: BTreeSet::new(),
        };
        let all: BTreeMap<_, _> = world
            .start
            .iter()
            .map(|(id, start)| (id.clone(), entry(start)))
            .collect();
        let pinned = all.iter().filter(|(_, one)| one.pinned);
        Self {
            first_pins: pinned.map(|(id, _)| id.clone()).collect(),
            all,
            world,
            buried: BTreeMap::new(),
            worked: BTreeMap::new(),
            looked: BTreeMap::new(),
            last_run: None,
            acts: 0,
            heard: BTreeSet::new(),
            asked: BTreeSet::new(),
            labelled: BTreeSet::new(),
            caused: BTreeSet::new(),
            demoted: BTreeSet::new(),
            handed: BTreeSet::new(),
            pins: Vec::new(),
            deleted: BTreeMap::new(),
        }
    }

    pub fn night(&mut self, n: i64) {
        let now = on(n, NIGHT);
        let mut things: Things = BTreeMap::new();
        let mut put = |day: i64, rank: (bool, i64, String), thing| {
            things.entry(day).or_default().push((rank, thing));
        };
        for (act, was_buried) in self.see_acts(now) {
            let day = act.at.div_euclid(DAY);
            put(
                day,
                (false, act.at, String::new()),
                Thing::Act(act, was_buried),
            );
        }
        self.first_sight(n);
        let before = self.worked.clone();
        let date = |scope: &Scope, day: i64| {
            if before.get(scope).is_some_and(|worked| day <= *worked) {
                n - 1
            } else {
                day.min(n)
            }
        };
        for words in self.world.against.clone() {
            let key = (words.node.clone(), words.by.clone());
            let is_due = words.found <= n && words.at <= now;
            if !is_due || !self.asked.insert((key.0.clone(), words.at)) {
                continue;
            }
            let Some(entry) = self.all.get_mut(&words.node) else {
                continue;
            };
            if !self.heard.insert(key) {
                continue;
            }
            // Words from before the memory was made count nothing.
            if words.at < entry.created || entry.score.is_none() {
                continue;
            }
            entry.against.insert(who(&words.by).to_owned());
            let day = date(&entry.scope, words.at.div_euclid(DAY));
            put(
                day,
                (false, words.at, words.by.clone()),
                Thing::Words(words),
            );
        }
        let mut savers: Vec<(i64, Task)> = Vec::new();
        let is_new = |task: &&Task| {
            let is_known = self.labelled.contains(&task.id)
                && (task.cause.is_none() || self.caused.contains(&task.id));
            task.to.is_some_and(|to| to <= now) && !is_known
        };
        let new: Vec<Task> = self.world.tasks.iter().filter(is_new).cloned().collect();
        for task in new {
            let is_tonight = n >= task.night() && self.labelled.insert(task.id.clone());
            let closed = task.ended() + 3;
            let rank = |what: &str| (true, task.to.expect("an end"), format!("{}{what}", task.id));
            if is_tonight && task.has_records {
                for node in &task.declared {
                    if let Some(entry) = self.all.get(node) {
                        let day = date(&entry.scope, closed);
                        put(day, rank("a"), Thing::Reward(task.clone(), node.clone()));
                    }
                }
                let mut known = task.clone();
                known.cause = known.cause.filter(|(found, ..)| *found <= n);
                savers.push((closed, known));
            }
            let is_new = task.cause.as_ref().is_some_and(|(found, ..)| *found <= n)
                && self.caused.insert(task.id.clone());
            if let Some((_, Cause::Memory, Some(node))) = &task.cause
                && (is_new || is_tonight)
                && self.caused.contains(&task.id)
                && self.labelled.contains(&task.id)
                && let Some(entry) = self.all.get(node)
            {
                let day = if is_tonight {
                    date(&entry.scope, closed)
                } else {
                    n - 1
                };
                put(day, rank("b"), Thing::Strike(task.clone(), node.clone()));
            }
        }
        self.work(n, now, things, &savers, &date);
        self.said_again(n, now);
        let gone = self.look(n);
        self.hide_and_delete(n, now, &gone);
        self.last_run = Some(n);
    }

    fn work(
        &mut self,
        n: i64,
        now: i64,
        mut things: Things,
        savers: &[(i64, Task)],
        date: &dyn Fn(&Scope, i64) -> i64,
    ) {
        // Every day that no night has ended with yet is looked at whole.
        let new = self.last_run.unwrap_or(n).min(n - 1);
        let words: Vec<Again> = self.world.again.clone();
        let words = words
            .into_iter()
            .filter(|one| one.found <= n && one.at <= now && is_typed(one));
        let words: Vec<Again> = words.collect();
        let mut old: BTreeMap<i64, BTreeSet<NodeId>> = BTreeMap::new();
        for (day, all) in &things {
            for (_, thing) in all {
                let node = match thing {
                    Thing::Act(act, _) => &act.node,
                    Thing::Words(words) => &words.node,
                    Thing::Reward(_, node) | Thing::Strike(_, node) => node,
                };
                old.entry(*day).or_default().insert(node.clone());
            }
        }
        for one in &words {
            if let Some(entry) = self.all.get(&one.node) {
                let day = date(&entry.scope, one.at.div_euclid(DAY));
                old.entry(day).or_default().insert(one.node.clone());
            }
        }
        // V4: a day with a line about its score, that no night has ended with.
        for (id, entry) in &self.all {
            let worked = self.worked.get(&entry.scope).copied();
            let own = entry.scored_on.filter(|day| Some(*day) > worked);
            if let Some(day) = own.filter(|day| entry.benched_on < Some(*day)) {
                old.entry(day).or_default().insert(id.clone());
            }
        }
        let earliest = old.keys().next().copied().unwrap_or(new).min(new);
        for day in earliest..n {
            let own = things.remove(&day).unwrap_or_default();
            self.take(day, own);
            self.decay(day);
            let near = old.get(&day).cloned().unwrap_or_default();
            let is_whole = day >= new;
            for id in self.all.keys().cloned().collect::<Vec<_>>() {
                let entry = &self.all[&id];
                let is_newer = entry.scored_on > Some(day);
                if !(is_whole || near.contains(&id)) || !self.is_there(&id, day) {
                    continue;
                }
                if day < n - 1 && is_newer {
                    continue;
                }
                self.fall(&id, day, n);
                self.rescue(&id, day, &words, savers, date);
            }
        }
        let today = things.remove(&n).unwrap_or_default();
        self.take(n, today);
        // Tonight's root stands until the night is over.
        for id in std::mem::take(&mut self.demoted) {
            self.all.get_mut(&id).expect("it").in_root = false;
        }
    }

    fn is_there(&self, id: &NodeId, day: i64) -> bool {
        let entry = &self.all[id];
        entry.score.is_some() && entry.first <= day && entry.made.div_euclid(DAY) <= day
    }

    /// Whether the memory was pinned at the end of a day.
    fn pinned_on(&self, id: &NodeId, day: i64) -> bool {
        let mut own = self
            .pins
            .iter()
            .filter(|(_, on, node, _)| node == id && *on <= day);
        own.next_back()
            .map_or_else(|| self.first_pins.contains(id), |pin| pin.3)
    }

    fn see_acts(&mut self, now: i64) -> Vec<(UserAct, bool)> {
        let mut seen = Vec::new();
        while let Some(act) = self.world.acts.get(self.acts).cloned() {
            if act.at > now {
                break;
            }
            self.acts += 1;
            let day = act.at.div_euclid(DAY);
            if act.what == What::Restore
                && let Some(mut old) = self.buried.remove(&act.node)
            {
                (old.live, old.by_user, old.in_root) = (true, true, false);
                old.made = on(day, 0);
                (old.bench, old.pinned) = (None, false);
                self.pins.push((act.at, day, act.node.clone(), false));
                self.all.insert(act.node.clone(), old);
                seen.push((act, true));
                continue;
            }
            if let What::Make(in_root) = act.what {
                let mut made = Self::new(World::new(&[CONV]))
                    .all
                    .remove(&id(CONV))
                    .expect("it");
                (made.in_root, made.by_user) = (in_root, true);
                (made.made, made.created) = (act.at, act.at);
                self.all.insert(act.node.clone(), made);
                seen.push((act, false));
                continue;
            }
            let Some(entry) = self.all.get_mut(&act.node) else {
                continue;
            };
            if !entry.live && act.what != What::Restore {
                continue;
            }
            match act.what {
                What::Restore => (entry.live, entry.by_user) = (true, true),
                What::Reword | What::Recode => entry.by_user = true,
                What::Place(in_root) => (entry.in_root, entry.placed) = (in_root, true),
                What::Pin | What::Unpin => {
                    entry.pinned = act.what == What::Pin;
                    self.pins
                        .push((act.at, day, act.node.clone(), entry.pinned));
                }
                What::Delete => {
                    let old = self.all.remove(&act.node).expect("it");
                    self.buried.insert(act.node.clone(), old);
                    continue;
                }
                What::Make(_) => unreachable!("made above"),
            }
            seen.push((act, false));
        }
        seen
    }

    fn first_sight(&mut self, n: i64) {
        for entry in self.all.values_mut() {
            if entry.score.is_none() && entry.live && entry.kind != Kind::Index {
                let made = entry.made.div_euclid(DAY);
                let day = if made < 0 { n } else { made };
                set(entry, 50_000, day);
                (entry.first, entry.anew) = (day, day);
            }
        }
    }

    fn take(&mut self, day: i64, mut things: Vec<((bool, i64, String), Thing)>) {
        things.sort_by(|(a, _), (b, _)| a.cmp(b));
        for (_, thing) in things {
            match thing {
                Thing::Act(act, was_buried) => self.act(&act, was_buried, day),
                Thing::Words(words) => {
                    let Some(entry) = self.all.get_mut(&words.node) else {
                        continue;
                    };
                    let who = who(&words.by);
                    let gave = entry.gave.get(who).copied().unwrap_or(0);
                    give(entry, Some(who), -25_000 - gave, day);
                    entry.against_on = entry.against_on.max(Some(day));
                }
                Thing::Reward(task, node) => self.reward(&task, &node, day),
                Thing::Strike(task, node) => self.strike(&task, &node, day),
            }
        }
    }

    fn act(&mut self, act: &UserAct, was_buried: bool, day: i64) {
        let Some(entry) = self.all.get_mut(&act.node) else {
            return;
        };
        if entry.kind == Kind::Index || entry.score.is_none() {
            return;
        }
        match act.what {
            What::Restore | What::Reword => {
                entry.strikes.clear();
                entry.cleared = entry.cleared.max(Some(act.at));
                if act.what == What::Restore {
                    if was_buried || entry.score < Some(50_000) {
                        set(entry, 50_000, day);
                        entry.anew = day;
                    }
                    if entry.bench.is_some() {
                        unbench(entry, day);
                    }
                }
            }
            What::Recode => entry.gone.clear(),
            What::Pin => {
                if matches!(entry.bench, Some((BenchState::Deletion, since, _)) if since < day) {
                    unbench(entry, day);
                }
            }
            _ => {}
        }
    }

    fn reward(&mut self, task: &Task, node: &NodeId, day: i64) {
        let Some(entry) = self.all.get_mut(node) else {
            return;
        };
        let points = match task.label {
            _ if task.weakened => return,
            Label::PassedFirst => 5_000,
            Label::ReviewedClean => 2_000,
            _ => return,
        };
        let points = if task.shown.contains(node) {
            1_000
        } else {
            points
        };
        let is_old = task.ended() <= entry.first;
        if entry.kind != Kind::Index && !is_old && !entry.against.contains(&task.id) {
            give(entry, Some(&task.id), points, day);
        }
    }

    fn strike(&mut self, task: &Task, node: &NodeId, day: i64) {
        let Some(entry) = self.all.get_mut(node) else {
            return;
        };
        let sets = [&task.shown, &task.opened, &task.declared];
        let had = task.has_records && sets.iter().any(|set| set.contains(node));
        let is_old = task.ended() <= entry.first || entry.cleared.is_some_and(|at| task.from < at);
        if !had || is_old || !is_bad(task.label) || entry.score.is_none() {
            return;
        }
        entry.strikes.push(task.id.clone());
        let count = entry.strikes.len();
        let from = if count == 2 { 0 } else { count - 1 };
        for task in entry
            .strikes
            .clone()
            .iter()
            .skip(from)
            .filter(|_| count > 1)
        {
            if !entry.against.contains(task) {
                give(entry, Some(task), -10_000, day);
            }
        }
    }

    /// The tasks whose records can still be read, of the days that a scope's memories live by.
    fn tasks_of(&self, scope: &Scope, day: i64) -> Vec<&Task> {
        let own = self.world.tasks.iter().filter(|task| {
            let is_its = match scope {
                Scope::User => true,
                Scope::Project(id) => task.project == *id,
            };
            is_its && task.has_records && task.to.is_some_and(|to| to.div_euclid(DAY) == day)
        });
        own.collect()
    }

    fn decay(&mut self, day: i64) {
        let scopes: BTreeSet<Scope> = self.all.values().map(|one| one.scope.clone()).collect();
        for scope in scopes {
            let is_worked = self.worked.get(&scope).is_some_and(|worked| day <= *worked);
            if is_worked || !self.world.active(&scope).contains(&day) {
                continue;
            }
            let own = self.all.iter().filter(|(_, one)| one.scope == scope);
            let there: Vec<NodeId> = own.map(|(id, _)| id.clone()).collect();
            let there: Vec<NodeId> = there
                .into_iter()
                .filter(|id| self.is_there(id, day))
                .collect();
            if there.is_empty() {
                continue;
            }
            let tasks = self.tasks_of(&scope, day);
            let mut costs = Vec::new();
            for id in there {
                let entry = &self.all[&id];
                let is_spared = !entry.live
                    || matches!(entry.bench, Some((BenchState::Stale, ..)))
                    || day <= entry.anew
                    || self.pinned_on(&id, day)
                    || tasks.iter().any(|task| task.declared.contains(&id));
                let in_root = if tasks.is_empty() {
                    entry.in_root
                } else {
                    tasks.iter().any(|task| task.shown.contains(&id))
                };
                let is_slow = matches!(entry.kind, Kind::UserPreference | Kind::Behavior);
                let whole = if is_slow { 250 } else { 500 };
                if !is_spared {
                    costs.push((id, if in_root { whole / 2 } else { whole }));
                }
            }
            for (id, cost) in costs {
                give(self.all.get_mut(&id).expect("it"), None, -cost, day);
            }
            self.worked.insert(scope, day);
        }
    }

    fn fall(&mut self, id: &NodeId, day: i64, n: i64) {
        let is_pinned = self.pinned_on(id, day);
        let entry = self.all.get_mut(id).expect("it");
        let is_newer = entry.benched_on > Some(day) || entry.scored_on > Some(day);
        if entry.score < Some(20_000)
            && entry.bench.is_none()
            && entry.live
            && !is_pinned
            && !is_newer
        {
            entry.bench = Some((BenchState::Deletion, day, n - 1));
            entry.benched_on = entry.benched_on.max(Some(day));
            let is_kept = entry.pinned || entry.by_user || entry.placed;
            if entry.in_root && !is_kept {
                self.demoted.insert(id.clone());
            }
        }
    }

    fn rescue(
        &mut self,
        id: &NodeId,
        day: i64,
        words: &[Again],
        savers: &[(i64, Task)],
        date: &dyn Fn(&Scope, i64) -> i64,
    ) {
        let is_pinned = self.pinned_on(id, day);
        let entry = self.all.get_mut(id).expect("it");
        let Some((BenchState::Deletion, since, _)) = entry.bench else {
            return;
        };
        if since > day {
            return;
        }
        if is_pinned {
            unbench(entry, day);
            return;
        }
        let typed_on = |one: &Again| one.at.div_euclid(DAY);
        let own: Vec<_> = words.iter().filter(|one| one.node == *id).collect();
        let mut new = own.iter().filter(|one| {
            typed_on(one) > since
                && date(&entry.scope, typed_on(one)) == day
                && !entry.used_words.contains(&one.message)
        });
        let word = new.next().map(|one| one.message);
        let last = own
            .iter()
            .map(|one| typed_on(one))
            .filter(|on| *on <= day)
            .max();
        let is_doubted = entry
            .against_on
            .is_some_and(|on| last.is_none_or(|last| on >= last));
        let counts_for = |task: &Task| {
            let is_good = matches!(task.label, Label::PassedFirst | Label::ReviewedClean);
            let is_given_up = matches!(task.label, Label::Discarded | Label::Abandoned)
                || (task.label == Label::NoSignal && task.unread);
            let blames = matches!(&task.cause, Some((_, _, Some(node))) if node == id);
            task.declared.contains(id)
                && task.ended() > since
                && !is_given_up
                && !blames
                && !entry.against.contains(&task.id)
                && (is_good || !is_doubted)
        };
        let by_task = savers
            .iter()
            .any(|(closed, task)| date(&entry.scope, *closed) == day && counts_for(task));
        if word.is_some() || by_task {
            if entry.score < Some(35_000) {
                set(entry, 35_000, day);
                entry.used_words.extend(word);
            }
            unbench(entry, day);
        } else if entry.score >= Some(20_000) {
            unbench(entry, day);
        }
    }

    /// ST6, only in the night in which the words are first handed over.
    fn said_again(&mut self, n: i64, now: i64) {
        for one in self.world.again.clone() {
            if one.found > n || one.at > now || !self.all.contains_key(&one.node) {
                continue;
            }
            let is_new = self.handed.insert((one.node.clone(), one.message));
            let entry = self.all.get_mut(&one.node).expect("it");
            if let Some((BenchState::Stale, since, from)) = entry.bench
                && is_new
                && is_typed(&one)
            {
                let new = one.at.div_euclid(DAY).max(n - 1);
                if new > from {
                    entry.bench = Some((BenchState::Stale, since, new));
                    entry.benched_on = entry.benched_on.max(Some(new));
                }
            }
        }
    }

    fn look(&mut self, n: i64) -> BTreeSet<NodeId> {
        let mut gone = BTreeSet::new();
        for (project, days) in self.world.days.clone() {
            let Some(newest) = days.range(..n).next_back().copied() else {
                continue;
            };
            let looked = self.looked.get(&project.to_string());
            if looked.is_some_and(|looked| newest <= *looked) {
                continue;
            }
            for (id, entry) in &mut self.all {
                if entry.scope != Scope::Project(project.clone()) || entry.score.is_none() {
                    continue;
                }
                let is_hidden = matches!(entry.bench, Some((BenchState::Stale, ..)));
                let Some(is_gone) = self.world.answer(id, n).filter(|_| entry.live || is_hidden)
                else {
                    continue;
                };
                self.looked.insert(project.to_string(), newest);
                if is_gone {
                    entry.gone.push(newest);
                    gone.insert(id.clone());
                } else {
                    entry.gone.clear();
                }
            }
        }
        gone
    }

    fn hide_and_delete(&mut self, n: i64, now: i64, gone: &BTreeSet<NodeId>) {
        for id in self.all.keys().cloned().collect::<Vec<_>>() {
            let entry = self.all.get_mut(&id).expect("it");
            if entry.score.is_none() {
                continue;
            }
            let is_hidden = matches!(entry.bench, Some((BenchState::Stale, ..)));
            let is_kept = entry.pinned || entry.by_user || entry.placed;
            if is_hidden && !entry.live && entry.gone.is_empty() {
                unbench(entry, n - 1);
                (entry.live, entry.in_root) = (true, false);
            } else if !is_hidden && entry.live && entry.gone.len() >= 2 && !is_kept {
                let last = entry.gone.last().filter(|_| gone.contains(&id));
                let since = last.copied().unwrap_or(n - 1);
                entry.bench = Some((BenchState::Stale, since, n - 1));
                entry.benched_on = entry.benched_on.max(Some(since));
                (entry.live, entry.in_root) = (false, false);
            }
            let Some((state, since, from)) = entry.bench else {
                continue;
            };
            let entry = &self.all[&id];
            let had = self.world.active(&entry.scope);
            let had = had.iter().filter(|day| **day > from && **day < n).count();
            let is_due = match state {
                BenchState::Stale => gone.contains(&id),
                _ => entry.score < Some(20_000) && !self.may_be_saved(&id, since, n, now),
            };
            if had >= 30 && is_due && !is_kept {
                let old = self.all.remove(&id).expect("it");
                self.buried.insert(id.clone(), old);
                self.deleted.insert(id, n);
            }
        }
    }

    fn may_be_saved(&self, id: &NodeId, since: i64, n: i64, now: i64) -> bool {
        let mut tasks = self.world.tasks.iter();
        let mut words = self.world.again.iter();
        tasks.any(|task| {
            let is_known = task.has_records || task.to.is_none_or(|to| to > now);
            let waits = !self.labelled.contains(&task.id);
            task.from <= now && is_known && waits && task.declared.contains(id)
        }) || words.any(|one| {
            let typed = one.at.div_euclid(DAY);
            let is_known = one.at <= now && one.found <= n;
            one.node == *id && is_typed(one) && is_known && typed > since && typed >= n
        })
    }
}

fn who(by: &str) -> &str {
    by.split_once(':').map_or(by, |(_, who)| who)
}

fn is_typed(one: &Again) -> bool {
    one.origin == svapna_dream::Origin::Typed
}
