//! A fake laptop and a fake daemon that know the facts, one timer and svapna's rules, and nothing else (FACTS, SLEEPER, PW).

use std::collections::VecDeque;
use std::time::{Duration, SystemTime};

use svapna_dream::{
    DreamFacts as Facts, Due, Failures, MemoryIs, Way, due, go_on, is_too_old, night_of,
    stay_awake, timer,
};

use crate::facts::*;

/// Something that happens at a time of its own; what the user types isn't one, as Windows tells nobody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum E {
    /// A task runs or is queued, or the last one ended.
    Task(bool),
    Mains(bool),
    Window(bool),
    Memory(MemoryIs),
    KeepAwake(bool),
    Yes,
    No,
    /// `/dream now`.
    Now,
    /// The user puts the PC to sleep.
    Sleep,
    Wake,
    /// The daemon ends and starts again.
    Restart,
    /// The wall clock is set this many minutes forward, and nobody says so.
    Clock(i64),
}

/// An open run.
#[derive(Debug, Clone)]
pub struct Open {
    pub begun: SystemTime,
    /// Begun with `/dream now` (S1).
    pub now: bool,
    /// How many of the calls are answered.
    pub done: usize,
}

/// The calls of SHORT, with the minutes each takes.
pub const SHORT: [(&str, u32); 5] = [("r1", 2), ("g1", 2), ("a", 2), ("s", 2), ("v", 2)];

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a state of the laptop of its own"
)]
pub struct Sim {
    pub facts: Facts,
    pub calls: Vec<(&'static str, u32)>,
    pub open: Option<Open>,
    /// It falls asleep five minutes after the last input and the last power request.
    pub sleeper: bool,
    /// Every request fails.
    pub broken: bool,
    /// Every build fails.
    pub bad_build: bool,
    /// What the runs did, as `22 22:05:00 new idle`.
    pub story: Vec<String>,
    /// When a power request was taken and dropped.
    pub power: Vec<String>,
    /// Each firing of the timer.
    pub fired: Vec<Duration>,
    events: VecDeque<(Duration, E)>,
    typed: Vec<(Duration, Duration)>,
    way: Option<Way>,
    answer_at: Option<Duration>,
    timer: Option<Duration>,
    note_at: Option<Duration>,
    asleep: bool,
    held: bool,
    /// Since when nothing but the user keeps the laptop awake.
    let_go: Duration,
}

fn name(way: Way) -> &'static str {
    match way {
        Way::Idle => "idle",
        Way::Window => "window",
        Way::Wish => "wish",
    }
}

impl Sim {
    /// FACTS at this time, and SHORT in each run.
    pub fn new(now: &str) -> Self {
        Self {
            facts: facts(now),
            calls: SHORT.to_vec(),
            open: None,
            sleeper: false,
            broken: false,
            bad_build: false,
            story: Vec::new(),
            power: Vec::new(),
            fired: Vec::new(),
            events: VecDeque::new(),
            typed: Vec::new(),
            way: None,
            answer_at: None,
            timer: None,
            note_at: None,
            asleep: false,
            held: false,
            let_go: Duration::ZERO,
        }
    }

    pub fn on(mut self, when: &str, event: E) -> Self {
        let place = self.events.partition_point(|(at, _)| *at <= tick(when));
        self.events.insert(place, (tick(when), event));
        self
    }

    /// The user types from one time to the other.
    pub fn types(mut self, from: &str, to: &str) -> Self {
        self.typed.push((tick(from), tick(to)));
        self.typed.sort_unstable();
        self
    }

    /// One key press or a bump of the mouse.
    pub fn key(self, when: &str) -> Self {
        self.types(when, when)
    }

    pub fn change(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }

    /// Lets time pass until then.
    pub fn until(mut self, end: &str) -> Self {
        let end = tick(end);
        self.look();
        loop {
            let event = self.events.front().map(|(at, _)| *at);
            let own = [self.answer_at, self.timer, self.falls_asleep()];
            let own = own.into_iter().flatten().filter(|_| !self.asleep).min();
            let next = event.into_iter().chain(own).min();
            let Some(next) = next.filter(|at| *at <= end) else {
                break;
            };
            self.pass_to(next);
            if event == Some(next) {
                self.happen();
            } else if self.answer_at == Some(next) || self.timer == Some(next) {
                if self.timer == Some(next) {
                    self.fired.push(next);
                }
                self.look();
            } else {
                self.sleep();
            }
        }
        self.pass_to(end);
        self
    }

    fn pass_to(&mut self, at: Duration) {
        let by = at.saturating_sub(self.facts.tick);
        self.facts.tick += by;
        self.facts.now += by;
    }

    fn tell(&mut self, what: &str) {
        let line = format!("{} {what}", say(self.facts.now));
        self.story.push(line);
    }

    fn falls_asleep(&self) -> Option<Duration> {
        if !self.sleeper || self.asleep || self.held {
            return None;
        }
        let mut last = self.let_go.max(self.facts.input).max(self.facts.up);
        for (from, to) in &self.typed {
            if *from <= last + 5 * MINUTE {
                last = last.max(*to);
            }
        }
        Some((last + 5 * MINUTE).max(self.facts.tick))
    }

    fn sleep(&mut self) {
        self.tell("sleeps");
        self.asleep = true;
        self.timer = None;
        self.hold(false);
    }

    fn hold(&mut self, held: bool) {
        if held != self.held {
            let line = format!(
                "{} {}",
                say(self.facts.now),
                if held { "on" } else { "off" }
            );
            self.power.push(line);
            self.held = held;
            self.let_go = self.facts.tick;
        }
    }

    /// Everything that happens at this moment, and then one look.
    fn happen(&mut self) {
        let mut noticed = false;
        while let Some((at, event)) = self.events.front().copied() {
            if at > self.facts.tick {
                break;
            }
            self.events.pop_front();
            noticed |= !matches!(event, E::Clock(_));
            self.take(event);
        }
        if noticed {
            self.look();
        }
    }

    fn take(&mut self, event: E) {
        let now = self.facts.tick;
        let facts = &mut self.facts;
        match event {
            E::Task(runs) => facts.no_task = (!runs).then_some(now),
            E::Mains(on) => facts.mains = on.then_some(now),
            E::Window(open) => facts.window = open,
            E::Memory(memory) => facts.memory = memory,
            E::KeepAwake(on) => facts.keep_awake = on,
            E::Yes => (facts.on, facts.agreed_at) = (Some(true), Some(facts.now)),
            E::No => facts.on = Some(false),
            E::Now => facts.wish = true,
            E::Sleep => self.sleep(),
            E::Wake => {
                facts.up = now;
                self.asleep = false;
                self.let_go = now;
                self.answer_at = self.answer_at.map(|at| at.max(now));
                self.tell("wakes");
            }
            E::Restart => {
                (facts.up, facts.wish) = (now, false);
                facts.failures = Failures::default();
                (self.way, self.answer_at) = (None, None);
            }
            E::Clock(minutes) => {
                let by = MINUTE * u32::try_from(minutes.unsigned_abs()).expect("small");
                facts.now = if minutes < 0 {
                    facts.now - by
                } else {
                    facts.now + by
                };
            }
        }
    }

    /// What the daemon does at each firing, event and answer.
    fn look(&mut self) {
        if self.asleep {
            return;
        }
        let now = self.facts.tick;
        for (from, to) in &self.typed {
            if *from <= now {
                self.facts.input = self.facts.input.max(*to.min(&now));
            }
        }
        if self.note_at.is_some_and(|at| at <= now) {
            self.note_at = None;
        }
        self.facts.note_waits = self.note_at.is_some();
        if self.answer_at.is_some_and(|at| at <= now) {
            self.answer_at = None;
            self.open.as_mut().expect("a run").done += 1;
        }
        if self.answer_at.is_none() {
            self.work();
        }
        self.hold(stay_awake(&HOME, &self.facts, self.way.is_some()));
        let wait = timer(&HOME, &self.facts).filter(|_| self.way.is_none());
        self.timer = wait.map(|wait| now + wait);
    }

    fn work(&mut self) {
        for _ in 0..4 {
            let way = match self.way {
                Some(way) => way,
                None => match due(&HOME, &self.facts) {
                    Due::Start(way) => self.start(way),
                    _ => return,
                },
            };
            match go_on(&HOME, &self.facts, way) {
                Ok(way) => self.way = Some(way),
                Err(why) => {
                    self.way = None;
                    self.tell(&format!("pause {}", format!("{why:?}").to_lowercase()));
                    continue;
                }
            }
            let done = self.open.as_ref().expect("a run").done;
            match self.calls.get(done).copied() {
                Some((call, minutes)) if !self.broken => {
                    self.tell(call);
                    self.answer_at = Some(self.facts.tick + MINUTE * minutes);
                    return;
                }
                None if !self.bad_build => self.end(),
                _ => {
                    self.tell("fails");
                    let night = night_of(&HOME, self.facts.now);
                    self.facts.failures.add(self.facts.tick, night);
                    (self.way, self.facts.wish) = (None, false);
                }
            }
        }
        panic!("it starts again and again: {:?}", self.story);
    }

    fn start(&mut self, way: Way) -> Way {
        let old = self
            .open
            .take_if(|open| is_too_old(open.begun, self.facts.now));
        if old.is_some() {
            self.tell("drop");
        }
        let kind = if self.open.is_some() { "again" } else { "new" };
        self.open.get_or_insert(Open {
            begun: self.facts.now,
            now: way == Way::Wish,
            done: 0,
        });
        self.tell(&format!("{kind} {}", name(way)));
        way
    }

    fn end(&mut self) {
        self.tell("end");
        let open = self.open.take().expect("a run");
        if !open.now {
            self.facts.ended.push(self.facts.now);
        }
        self.facts.failures = Failures::default();
        (self.way, self.facts.wish) = (None, false);
        let day = Duration::from_hours(24).as_secs();
        let since = (local_seconds(self.facts.now) + day - 5 * HOUR.as_secs()) % day;
        self.note_at = Some(self.facts.tick + Duration::from_secs(day - since));
    }

    /// The story without the calls.
    pub fn outline(&self) -> Vec<&str> {
        let calls = |line: &&str| {
            let what = &line[12..];
            !self.calls.iter().any(|(call, _)| *call == what)
        };
        self.story
            .iter()
            .map(String::as_str)
            .filter(calls)
            .collect()
    }

    /// The times and ways at which a run was begun or went on.
    pub fn starts(&self) -> Vec<&str> {
        let starts = |line: &&str| line[12..].starts_with("new") || line[12..].starts_with("again");
        self.story
            .iter()
            .map(String::as_str)
            .filter(starts)
            .collect()
    }

    /// Fails unless the story, the starts and the power requests are these.
    pub fn assert_story(&self, what: &str, story: &[&str], power: &[&str]) {
        assert_eq!(self.story, story, "{what}");
        assert_eq!(self.power, power, "{what}: power");
    }
}
