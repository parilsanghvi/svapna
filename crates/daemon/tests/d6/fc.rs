//! FC, the clock that only the dream's thread sleeps on, and the fake PC with its log PW of power requests.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

use svapna_daemon_lib::provider::Clock;
use svapna_daemon_lib::{Held, Pc};
use svapna_provider::clock::BoxFuture;
use svapna_store::rfc3339_utc;
use svapna_winsys::power::PowerNotice;

use crate::lab::{KOLKATA, time};

const EAST: Duration = Duration::from_mins(330);

/// A local time in December 2026, such as `22 23:00` or `22 23:00:05`.
pub fn at(text: &str) -> SystemTime {
    let (day, clock) = text.split_once(' ').expect("a day and a time");
    let seconds = if clock.len() == 5 { ":00" } else { "" };
    time(&format!("2026-12-{day}T{clock}{seconds}.000Z")) - EAST
}

/// The same back, always with its seconds.
pub fn label(at: SystemTime) -> String {
    rfc3339_utc(at + EAST)[8..19].replace('T', " ")
}

/// The local day on which the night of `at` began, worked out here and not by svapna.
pub fn night(at: SystemTime) -> String {
    rfc3339_utc(at + EAST - Duration::from_hours(22))[..10].to_owned()
}

fn on_dream_thread() -> bool {
    std::thread::current().name() == Some("dream")
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Time {
    tick: Duration,
    asleep: Duration,
    wall: SystemTime,
    offset: i32,
    naps: BTreeMap<u64, (Duration, Option<Waker>)>,
    next: u64,
    /// Whether the dream's thread has to stand still before it sleeps, and whether it does.
    halt: (bool, bool),
}

/// The clock; clones share it.
#[derive(Clone)]
pub struct Fc(Arc<Mutex<Time>>);

struct Nap {
    fc: Fc,
    id: u64,
}

impl Future for Nap {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let mut time = locked(&self.fc.0);
        let tick = time.tick;
        let (due, waker) = time.naps.get_mut(&self.id).expect("this nap");
        if *due <= tick {
            return Poll::Ready(());
        }
        *waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl Drop for Nap {
    fn drop(&mut self) {
        locked(&self.fc.0).naps.remove(&self.id);
    }
}

impl Fc {
    pub fn new(start: &str) -> Self {
        Self(Arc::new(Mutex::new(Time {
            tick: Duration::from_hours(24),
            asleep: Duration::ZERO,
            wall: at(start),
            offset: KOLKATA,
            naps: BTreeMap::new(),
            next: 0,
            halt: (false, false),
        })))
    }

    pub fn wall(&self) -> SystemTime {
        locked(&self.0).wall
    }

    pub fn label(&self) -> String {
        label(self.wall())
    }

    pub fn asleep(&self) -> Duration {
        locked(&self.0).asleep
    }

    /// Time since the PC was started, sleep included.
    fn since_boot(&self) -> Duration {
        let time = locked(&self.0);
        time.tick + time.asleep
    }

    /// Sleeps on this clock, whatever thread asks.
    pub fn nap(&self, by: Duration) -> impl Future<Output = ()> + Send + 'static {
        let mut time = locked(&self.0);
        let id = time.next;
        time.next += 1;
        let due = time.tick.saturating_add(by);
        time.naps.insert(id, (due, None));
        drop(time);
        Nap {
            fc: self.clone(),
            id,
        }
    }

    /// Lets time go by, and wakes who waited for it.
    pub fn advance(&self, by: Duration) {
        let mut time = locked(&self.0);
        time.tick += by;
        time.wall += by;
        let tick = time.tick;
        let due = time.naps.values_mut().filter(|(due, _)| *due <= tick);
        let wakers: Vec<Waker> = due.filter_map(|(_, waker)| waker.take()).collect();
        drop(time);
        wakers.into_iter().for_each(Waker::wake);
    }

    /// The PC is asleep for this long: nothing runs, and no tick goes by.
    pub fn sleep_through(&self, by: Duration) {
        let mut time = locked(&self.0);
        time.asleep += by;
        time.wall += by;
    }

    /// Someone sets the PC's clock.
    pub fn set_wall(&self, to: &str) {
        locked(&self.0).wall = at(to);
    }

    pub fn set_offset(&self, seconds: i32) {
        locked(&self.0).offset = seconds;
    }

    /// How long until the first nap ends; zero while one that ended wasn't noticed yet.
    pub fn next(&self) -> Option<Duration> {
        let time = locked(&self.0);
        let first = time.naps.values().map(|(due, _)| *due).min()?;
        Some(first.saturating_sub(time.tick))
    }

    /// From here on the dream's thread stands still where it would sleep, or goes on again.
    pub fn halt(&self, halt: bool) {
        locked(&self.0).halt = (halt, false);
    }

    pub fn is_halted(&self) -> bool {
        locked(&self.0).halt.1
    }

    fn stand_still(&self) {
        while locked(&self.0).halt.0 {
            locked(&self.0).halt.1 = true;
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn naps(&self) -> Vec<Duration> {
        let time = locked(&self.0);
        let mut all: Vec<Duration> = time.naps.values().map(|(due, _)| *due).collect();
        all.sort();
        all
    }
}

impl Clock for Fc {
    fn now(&self) -> Duration {
        locked(&self.0).tick
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        if on_dream_thread() {
            self.stand_still();
            Box::pin(self.nap(duration))
        } else {
            Box::pin(tokio::time::sleep(duration))
        }
    }
}

impl svapna_store::Clock for Fc {
    fn now(&self) -> SystemTime {
        self.wall()
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        locked(&self.0).offset
    }
}

type Notify = Arc<dyn Fn(PowerNotice) + Send + Sync>;

struct State {
    /// From when to when the user typed, in time since boot.
    typed: Vec<(Duration, Duration)>,
    mains: bool,
    notify: Option<(u64, Notify)>,
    held: Vec<u64>,
    log: Vec<String>,
    installed: Option<PathBuf>,
    run: Option<OsString>,
    writes: Vec<String>,
    refuses: bool,
}

/// The PC: plugged in, awake, last touched when the test says; clones share it.
#[derive(Clone)]
pub struct FakePc {
    fc: Fc,
    state: Arc<Mutex<State>>,
    looks: Arc<AtomicU64>,
    ids: Arc<AtomicU64>,
}

struct Request(FakePc, u64);

impl Drop for Request {
    fn drop(&mut self) {
        self.0.let_go(self.1, "dropped");
    }
}

struct Listening(FakePc, u64);

impl Drop for Listening {
    fn drop(&mut self) {
        let mut state = locked(&self.0.state);
        if state.notify.as_ref().is_some_and(|(id, _)| *id == self.1) {
            state.notify = None;
        }
    }
}

impl FakePc {
    pub fn new(fc: &Fc) -> Self {
        Self {
            fc: fc.clone(),
            state: Arc::new(Mutex::new(State {
                typed: vec![(Duration::ZERO, Duration::ZERO)],
                mains: true,
                notify: None,
                held: Vec::new(),
                log: Vec::new(),
                installed: None,
                run: None,
                writes: Vec::new(),
                refuses: false,
            })),
            looks: Arc::default(),
            ids: Arc::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    fn let_go(&self, id: u64, how: &str) {
        let mut state = self.state();
        let before = state.held.len();
        state.held.retain(|held| *held != id);
        if state.held.len() < before {
            let line = format!("{} {how}", self.fc.label());
            state.log.push(line);
        }
    }

    /// The user types between these times, without a pause.
    pub fn types(&self, from: &str, to: &str) {
        let boot = |text: &str| {
            let (now, then) = (self.fc.wall(), at(text));
            let here = self.fc.since_boot();
            match then.duration_since(now) {
                Ok(later) => here + later,
                Err(ago) => here.saturating_sub(ago.duration()),
            }
        };
        let span = (boot(from), boot(to));
        self.state().typed.push(span);
    }

    /// One key press.
    pub fn touched(&self, when: &str) {
        self.types(when, when);
    }

    /// Windows tells of what happened.
    pub fn tell(&self, notice: PowerNotice) {
        let notify = self.state().notify.clone();
        if let Some((_, notify)) = notify {
            notify(notice);
        }
    }

    pub fn plug(&self, mains: bool) {
        self.state().mains = mains;
        self.tell(PowerNotice::Source);
    }

    /// The PC falls asleep now, and wakes after this long.
    pub fn sleeps_for(&self, by: Duration) {
        self.tell(PowerNotice::Sleeps);
        let held = std::mem::take(&mut self.state().held);
        assert_eq!(held.len(), 0, "a request is still held in sleep");
        self.fc.sleep_through(by);
        self.tell(PowerNotice::Woke);
    }

    pub fn listens(&self) -> bool {
        self.state().notify.is_some()
    }

    pub fn looks(&self) -> u64 {
        self.looks.load(Ordering::SeqCst)
    }

    /// How many power requests are held.
    pub fn held(&self) -> usize {
        self.state().held.len()
    }

    /// PW, such as `22 22:00:00 taken`.
    pub fn log(&self) -> Vec<String> {
        self.state().log.clone()
    }

    /// PW until now, which then begins anew.
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.state().log)
    }

    pub fn install(&self, program: &str) {
        self.state().installed = Some(PathBuf::from(program));
    }

    pub fn set_entry(&self, command: Option<&str>) {
        self.state().run = command.map(OsString::from);
    }

    pub fn entry(&self) -> Option<String> {
        let run = self.state().run.clone();
        run.map(|run| run.into_string().expect("text"))
    }

    pub fn writes(&self) -> Vec<String> {
        self.state().writes.clone()
    }

    pub fn refuse(&self, refuses: bool) {
        self.state().refuses = refuses;
    }
}

impl Pc for FakePc {
    fn since_input(&self) -> Option<Duration> {
        let now = self.fc.since_boot();
        let state = self.state();
        let past = state.typed.iter().filter(|(from, _)| *from <= now);
        let last = past.map(|(_, to)| (*to).min(now)).max();
        now.checked_sub(last.unwrap_or_default())
    }

    fn on_mains(&self) -> bool {
        if on_dream_thread() {
            self.looks.fetch_add(1, Ordering::SeqCst);
        }
        self.state().mains
    }

    fn time_asleep(&self) -> Duration {
        self.fc.asleep()
    }

    fn stay_awake(&self) -> Option<Held> {
        let id = self.ids.fetch_add(1, Ordering::SeqCst);
        let mut state = self.state();
        state.held.push(id);
        let line = format!("{} taken", self.fc.label());
        state.log.push(line);
        drop(state);
        Some(Box::new(Request(self.clone(), id)))
    }

    fn listen(&self, notify: Box<dyn Fn(PowerNotice) + Send + Sync>) -> Option<Held> {
        let id = self.ids.fetch_add(1, Ordering::SeqCst);
        self.state().notify = Some((id, Arc::from(notify)));
        Some(Box::new(Listening(self.clone(), id)))
    }

    fn installed(&self) -> Option<PathBuf> {
        self.state().installed.clone()
    }

    fn at_login(&self) -> io::Result<Option<OsString>> {
        Ok(self.state().run.clone())
    }

    fn set_at_login(&self, command: Option<&OsStr>) -> io::Result<()> {
        let mut state = self.state();
        let line = command.map_or("removed".to_owned(), |command| {
            format!("wrote {}", command.to_string_lossy())
        });
        state.writes.push(line);
        if state.refuses {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        state.run = command.map(OsStr::to_owned);
        Ok(())
    }
}
