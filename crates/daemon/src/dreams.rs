//! Dreams in the daemon: the facts as they happen, the one worker that acts on them, `dream.now` and `dream.status` (V2.5 D6).

mod pc;
mod steps;
mod worker;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use svapna_dream::{
    DreamFacts, DreamState, DreamStep, Due, Failures, MemoryIs, Models, NowAnswer, RunSummary,
    Standing, Status, Steps, Trigger, WaitingFor, answer_now, due, night_of, stay_awake,
};
use svapna_judge::DEFAULT_JUDGE_STRONG;
use svapna_memory::{Date, StateName};
use svapna_protocol::{
    DreamActivity, DreamNowParams, DreamNowRefusal, DreamNowResult, DreamStatus, DreamStatusParams,
    DreamWhy, WindowOpenParams, WindowOpenResult, method,
};
use svapna_provider::Clock;
use svapna_store::{
    Config, ConfigValue, DreamSettings, Provider, SetConfigError, Store, parse_rfc3339, rfc3339_utc,
};
use svapna_winsys::power::PowerNotice;
use tokio::sync::{Notify, oneshot, watch};
use tokio::time::Instant;

use crate::chats::{ChatError, ChatHub, blocking, notification_line, params_as};
use crate::conn::Shared;

pub use pc::{AtLogin, Held, Pc, ThisPc, at_login, is_installed};
pub use worker::start;

/// Whether dreams may run at all; the PR that switches them on makes it true (T1).
const SWITCHED_ON: bool = false;

/// The whole exit takes at most this long (P5).
const EXIT_LIMIT: Duration = Duration::from_secs(5);

/// The part of [`EXIT_LIMIT`] left for ending the process once the dream's thread didn't end.
const EXIT_REST: Duration = Duration::from_millis(200);

/// Time asleep is read in two parts, so a smaller growth is no sleep.
const A_SLEEP: Duration = Duration::from_secs(1);

/// How long after Windows said that the PC falls asleep it isn't asked to stay awake.
const FALLING_ASLEEP: Duration = Duration::from_mins(1);

/// Makes the steps of one run.
pub type StepsMaker = Arc<dyn Fn() -> Box<dyn Steps> + Send + Sync>;

/// Test-only parts of dreams (D6); every field is empty in the product.
#[derive(Clone, Default)]
pub struct DreamSeams {
    /// Whether dreams may run at all, in place of the constant.
    pub switched_on: Option<bool>,
    /// The wall clock.
    pub wall: Option<Arc<dyn svapna_store::Clock>>,
    /// The PC.
    pub pc: Option<Arc<dyn Pc>>,
    /// The steps of a dream.
    pub steps: Option<StepsMaker>,
    /// What ends the process when a dream doesn't end in time.
    pub exit: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What the user can change about dreams (O5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DreamChoice {
    /// They may work, and send chats to these providers.
    Yes(Vec<String>),
    /// They may not.
    No,
    /// Whether svapna may keep the PC awake for them.
    KeepAwake(bool),
}

/// What the worker does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doing {
    /// Nothing; an open run is one whose last try failed.
    Nothing,
    /// A run works, at this step.
    Working(Option<DreamStep>),
    /// A run waits to go on.
    Paused,
}

/// The facts, written where they happen (S3 to S8).
struct Known {
    settings: DreamSettings,
    windows: HashSet<u64>,
    no_task: Option<Duration>,
    mains: Option<Duration>,
    up: Duration,
    asleep: Duration,
    /// When Windows said that the PC is about to sleep.
    falls_asleep: Option<Duration>,
    /// Whether dream state could be read at the last look.
    usable: bool,
    memory: MemoryIs,
    memory_moved: bool,
    ended: Vec<SystemTime>,
    failures: Failures,
    next_try: Option<(Failures, String)>,
    wish: bool,
    doing: Doing,
    counted: Option<(Date, u64)>,
    awake: Option<Held>,
    /// What the windows know; a new one starts from idle.
    told: DreamStatus,
}

/// Everything the worker, the connections and Windows' own threads share.
struct Board {
    clock: Arc<dyn Clock>,
    store: Arc<Store>,
    chats: Arc<ChatHub>,
    pc: Arc<dyn Pc>,
    switched_on: bool,
    cap: u64,
    models: Models,
    standing: Arc<Standing>,
    known: Mutex<Known>,
    /// Whether the worker has ended; changed only while `known` is locked.
    is_over: AtomicBool,
    /// Wakes the worker.
    changed: Notify,
    stop: watch::Sender<bool>,
    answered: (Mutex<bool>, Condvar),
}

/// The daemon's one handle on when dreams run.
pub struct Dreams {
    board: Arc<Board>,
    /// Held while a choice is stored, so that two windows' choices don't mix.
    #[cfg_attr(
        not(feature = "test-support"),
        expect(dead_code, reason = "the settings page calls it (D10a)")
    )]
    choosing: Mutex<()>,
    stopping: OnceLock<Instant>,
    ended: Mutex<Option<oneshot::Receiver<()>>>,
    seams: DreamSeams,
}

impl Dreams {
    /// Dreams under the settings of `config`; nothing runs before [`start`].
    pub fn new(
        config: &Config,
        store: &Arc<Store>,
        chats: &Arc<ChatHub>,
        clock: Arc<dyn Clock>,
        seams: DreamSeams,
    ) -> Self {
        let pc = seams.pc.clone().unwrap_or_else(|| Arc::new(ThisPc));
        let tick = clock.now();
        let settings = config.dreams();
        let cap = settings.nightly_tokens;
        let known = Known {
            settings: settings.clone(),
            windows: HashSet::new(),
            no_task: Some(tick),
            mains: pc.on_mains().then_some(tick),
            up: tick,
            asleep: pc.time_asleep(),
            falls_asleep: None,
            usable: false,
            memory: MemoryIs::Unavailable,
            memory_moved: true,
            ended: Vec::new(),
            failures: Failures::default(),
            next_try: None,
            wish: false,
            doing: Doing::Nothing,
            counted: None,
            awake: None,
            told: idle(cap),
        };
        let board = Arc::new(Board {
            clock,
            store: Arc::clone(store),
            chats: Arc::clone(chats),
            pc,
            switched_on: seams.switched_on.unwrap_or(SWITCHED_ON),
            cap,
            models: models(config),
            standing: Arc::default(),
            known: Mutex::new(known),
            is_over: AtomicBool::new(false),
            changed: Notify::new(),
            stop: watch::Sender::new(false),
            answered: (Mutex::new(false), Condvar::new()),
        });
        let weak = Arc::downgrade(&board);
        chats.set_tasks_hook(Arc::new(move || with(&weak, Board::tasks_moved)));
        Self {
            board,
            choosing: Mutex::new(()),
            stopping: OnceLock::new(),
            ended: Mutex::new(None),
            seams,
        }
    }

    /// A window of svapna is there, or its connection is gone (S8).
    pub fn window(&self, conn: u64, open: bool) {
        self.board.write(|known, _| {
            if open {
                known.windows.insert(conn);
            } else {
                known.windows.remove(&conn);
            }
        });
    }

    /// Whether the user has switched dreams on.
    pub fn agreed(&self) -> bool {
        self.board.known().settings.enabled == Some(true)
    }

    /// Asks for the flex tier again, which a new key may have (C5).
    pub fn new_key(&self) {
        self.board.standing.forget_tiers();
    }

    /// Makes the user's choice hold at once: a no and the wish to sleep even when they can't be stored, anything else only once it is (O5). Blocking.
    /// # Errors
    /// Fails if `config.toml` can't be written.
    #[cfg_attr(
        not(feature = "test-support"),
        expect(dead_code, reason = "the settings page calls it (D10a)")
    )]
    pub fn choose(&self, choice: &DreamChoice) -> Result<(), SetConfigError> {
        let board = &self.board;
        let set = |key: &str, value| board.store.set_config_value(key, &value);
        match choice {
            DreamChoice::Yes(providers) => {
                let _one = locked(&self.choosing);
                let now = board.store.clock().now();
                set("dreams.agreed", ConfigValue::Strings(providers.clone()))?;
                set("dreams.agreed_at", ConfigValue::String(rfc3339_utc(now)))?;
                set("dreams.enabled", ConfigValue::Bool(true))?;
                board.write(|known, _| {
                    known.settings.enabled = Some(true);
                    known.settings.agreed.clone_from(providers);
                    known.settings.agreed_at = Some(now);
                });
                board.at_login();
            }
            DreamChoice::No => {
                let off = || {
                    board.write(|known, _| {
                        known.settings.enabled = Some(false);
                        known.wish = false;
                    });
                };
                off();
                let _one = locked(&self.choosing);
                off();
                board.at_login();
                return set("dreams.enabled", ConfigValue::Bool(false));
            }
            DreamChoice::KeepAwake(on) => {
                if !on {
                    board.write(|known, _| known.settings.keep_awake = false);
                }
                let _one = locked(&self.choosing);
                set("dreams.keep_awake", ConfigValue::Bool(*on))?;
                board.write(|known, _| known.settings.keep_awake = *on);
            }
        }
        Ok(())
    }

    /// Waits until dream state was looked at once after the start, so that no change of memory overtakes its repair (ST1). Blocking.
    pub fn wait_answered(&self) {
        self.board.wait_answered();
    }

    /// Ends the worker as soon as it can, dropping the call it waits for; the first call starts the clock of the exit (P5).
    pub fn stop(&self) {
        self.stopping.get_or_init(Instant::now);
        self.board.stop.send_replace(true);
    }

    /// Waits for the worker's end, and gives how much of [`EXIT_LIMIT`] is left then; none when it didn't end in time (P5).
    pub async fn ended(&self) -> Option<Duration> {
        let stopped = *self.stopping.get_or_init(Instant::now);
        let ended = locked(&self.ended).take();
        if let Some(ended) = ended {
            let limit = stopped + EXIT_LIMIT - EXIT_REST;
            let _ = tokio::time::timeout_at(limit, ended).await.ok()?;
        }
        Some(EXIT_LIMIT.saturating_sub(stopped.elapsed()))
    }

    /// Ends the process as a crash would, since a dream didn't end (P5).
    pub fn exit(&self) {
        match &self.seams.exit {
            Some(exit) => exit(),
            None => std::process::exit(0),
        }
    }
}

/// `dream.now` (N1 to N3).
pub async fn now(shared: Arc<Shared>, params: Option<Value>) -> Result<Value, ChatError> {
    let DreamNowParams {} = params_as(params.as_ref())?;
    let answer = blocking(move || {
        let state = shared.pending.dreams();
        shared.dreams.board.wished(state.as_deref())
    })
    .await?;
    let why = refusal(answer);
    let result = DreamNowResult {
        started: why.is_none(),
        why,
    };
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// `window.open` (S8).
pub fn window_open(shared: &Shared, conn: u64, params: Option<&Value>) -> Result<Value, ChatError> {
    let WindowOpenParams {} = params_as(params)?;
    shared.dreams.window(conn, true);
    serde_json::to_value(WindowOpenResult {}).map_err(|_| ChatError::Internal)
}

/// The status of a dream that nobody waits for.
const fn idle(cap: u64) -> DreamStatus {
    DreamStatus {
        state: DreamActivity::Idle,
        why: None,
        step: None,
        next: None,
        tokens: 0,
        cap,
    }
}

/// `dream.status` (N5).
pub fn status(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let DreamStatusParams {} = params_as(params)?;
    serde_json::to_value(shared.dreams.board.status()).map_err(|_| ChatError::Internal)
}

impl Board {
    fn known(&self) -> MutexGuard<'_, Known> {
        locked(&self.known)
    }

    fn wall(&self) -> &dyn svapna_store::Clock {
        self.store.clock()
    }

    /// Writes facts and wakes the worker; what no longer allows it ends the power request at once (P4).
    fn write(&self, write: impl FnOnce(&mut Known, Duration)) {
        let mut known = self.known();
        write(&mut known, self.clock.now());
        self.look(&mut known, false);
        drop(known);
        self.changed.notify_one();
    }

    fn tasks_moved(&self) {
        self.write(|known, tick| {
            known.no_task = (!self.chats.has_task_at_work()).then_some(tick);
        });
    }

    fn power(&self, notice: PowerNotice) {
        self.write(|known, tick| match notice {
            PowerNotice::Sleeps => {
                known.falls_asleep = Some(tick);
                known.awake = None;
            }
            PowerNotice::Woke => {
                known.falls_asleep = None;
                known.up = tick;
            }
            PowerNotice::Source => {}
        });
    }

    fn memory_moved(&self, state: StateName) {
        self.write(|known, _| {
            known.memory = memory_is(state);
            known.memory_moved = true;
        });
    }

    /// Reads what has no notice of its own, and drops the power request or, for the worker, takes it (P4).
    fn look(&self, known: &mut Known, take: bool) {
        let tick = self.clock.now();
        if !self.pc.on_mains() {
            known.mains = None;
        } else if known.mains.is_none() {
            known.mains = Some(tick);
        }
        let asleep = self.pc.time_asleep();
        if asleep > known.asleep + A_SLEEP {
            known.asleep = asleep;
            known.falls_asleep = None;
            known.up = tick;
        }
        let falls_asleep = known
            .falls_asleep
            .is_some_and(|at| tick.saturating_sub(at) < FALLING_ASLEEP);
        let facts = self.facts(known, &self.models.dream);
        let working = matches!(known.doing, Doing::Working(_));
        if !known.usable || !stay_awake(self.wall(), &facts, working) {
            known.awake = None;
        } else if take && !falls_asleep && known.awake.is_none() {
            known.awake = self.pc.stay_awake();
        }
    }

    /// The facts for a request to `model`; every model svapna knows is one provider's (D10a CO5).
    fn facts(&self, known: &Known, _model: &str) -> DreamFacts {
        let tick = self.clock.now();
        let since_input = self.pc.since_input().unwrap_or_default();
        let settings = &known.settings;
        DreamFacts {
            now: self.wall().now(),
            tick,
            on: settings.enabled.filter(|_| self.switched_on),
            agreed_at: settings.agreed_at,
            keep_awake: settings.keep_awake,
            ended: known.ended.clone(),
            failures: known.failures.clone(),
            wish: known.wish,
            input: tick.saturating_sub(since_input),
            up: known.up,
            no_task: known.no_task,
            mains: known.mains,
            memory: known.memory,
            provider_agreed: settings
                .agreed
                .iter()
                .any(|name| name == Provider::Gemini.as_str()),
            purge: false,
            window: !known.windows.is_empty(),
            note_waits: false,
        }
    }

    /// Looks at everything anew and tells every window what changed.
    fn refresh(&self) -> DreamFacts {
        let mut known = self.known();
        self.look(&mut known, true);
        self.tell(&mut known);
        self.facts(&known, &self.models.dream)
    }

    fn tell(&self, known: &mut Known) {
        let Some(status) = self.status_of(known) else {
            return;
        };
        if known.told == status {
            return;
        }
        let name = method::DREAM_STATUS;
        let line = notification_line(name, serde_json::to_value(&status).ok());
        known.told = status;
        self.chats.broadcast(name, name, &line);
    }

    fn status(&self) -> DreamStatus {
        let mut known = self.known();
        let told = known.told.clone();
        self.status_of(&mut known).unwrap_or(told)
    }

    /// The status now; none in the moment before a run that may start does.
    fn status_of(&self, known: &mut Known) -> Option<DreamStatus> {
        let facts = self.facts(known, &self.models.dream);
        let tonight = night_of(self.wall(), facts.now);
        let mut status = idle(self.cap);
        status.tokens = tonight.map_or(0, |night| self.tokens(known, &night));
        if let Doing::Working(step) = known.doing {
            status.state = DreamActivity::Running;
            status.step = Some(wire_step(step?));
            return Some(status);
        }
        let paused = known.doing == Doing::Paused || known.wish;
        match due(self.wall(), &facts) {
            Due::Start(_) => return None,
            Due::Wait { until, why } => {
                status.state = DreamActivity::Waiting;
                status.why = Some(wire_why(why));
                if why == WaitingFor::Retry {
                    status.next = until.map(|until| next_try(known, &facts, until));
                }
            }
            Due::Off if paused => status.why = Some(DreamWhy::Off),
            Due::Off | Due::Done { .. } => return Some(status),
        }
        if paused {
            status.state = DreamActivity::Paused;
        }
        Some(status)
    }

    fn tokens(&self, known: &Known, night: &Date) -> u64 {
        let counted = known.counted.as_ref();
        let counted = counted
            .filter(|(of, _)| of == night)
            .map(|(_, spent)| *spent);
        self.standing.spent(night).or(counted).unwrap_or_default()
    }

    /// The answer to `/dream now`, which it also carries out (N1 to N3). Blocking.
    fn wished(&self, state: Option<&DreamState>) -> NowAnswer {
        if !self.switched_on {
            return NowAnswer::Off;
        }
        if self.known().settings.enabled == Some(true) {
            self.wait_answered();
        }
        let working = || matches!(self.known().doing, Doing::Working(_));
        let (used, usable) = match state {
            Some(state) if !working() => (self.cap_used(state), is_usable(state)),
            Some(_) => (false, true),
            None => (false, false),
        };
        let mut known = self.known();
        known.usable = usable;
        let facts = self.facts(&known, &self.models.dream);
        // The worker may not have woken yet for a wish that nothing holds back.
        let begins = known.wish && matches!(due(self.wall(), &facts), Due::Start(_));
        let working = begins || matches!(known.doing, Doing::Working(_));
        let answer = answer_now(&facts, working, used, usable && !self.is_over.load(Relaxed));
        if matches!(answer, NowAnswer::Started | NowAnswer::AlreadyRunning) {
            known.wish = true;
            drop(known);
            self.changed.notify_one();
        }
        answer
    }

    fn cap_used(&self, state: &DreamState) -> bool {
        let Some(night) = night_of(self.wall(), self.wall().now()) else {
            return false;
        };
        let full = state
            .budget(&night, self.cap)
            .is_ok_and(|budget| budget.ended() || budget.spent() >= self.cap);
        full || self.standing.unwritten(&night)
    }

    /// Notes whether dream state can be used, what the night has cost by what is stored, and when each automatic run ended (S1, N5).
    fn count(&self, state: &DreamState) {
        let night = night_of(self.wall(), self.wall().now());
        let counted = night.and_then(|night| {
            let spent = state.budget(&night, self.cap).ok()?.spent();
            Some((night, spent))
        });
        let runs = state.runs();
        let usable = is_usable(state);
        let mut known = self.known();
        known.usable = usable;
        known.counted = counted;
        if let Ok(runs) = runs {
            known.ended = runs.iter().filter_map(ended_by_itself).collect();
        }
    }

    fn at_login(&self) {
        if self.switched_on {
            let on = self.known().settings.enabled;
            pc::set_at_login(&*self.pc, on);
        }
    }

    fn answered(&self) {
        *locked(&self.answered.0) = true;
        self.answered.1.notify_all();
    }

    fn wait_answered(&self) {
        let (answered, told) = &self.answered;
        let wait = told.wait_while(locked(answered), |answered| !*answered);
        drop(wait.unwrap_or_else(PoisonError::into_inner));
    }

    fn is_stopping(&self) -> bool {
        *self.stop.borrow()
    }
}

/// Whether dream state can be read; one that couldn't is looked at again.
fn is_usable(state: &DreamState) -> bool {
    !matches!(state.status(), Status::Unavailable { .. })
}

/// When a run ended that counts as its night's own; one whose beginning can't be read counts too (S1).
fn ended_by_itself(run: &RunSummary) -> Option<SystemTime> {
    if run.trigger == Some(Trigger::Now) {
        return None;
    }
    parse_rfc3339(&run.ended_at)
}

/// The time of the next try, worked out once for each failed one, so that it doesn't move by a second.
fn next_try(known: &mut Known, facts: &DreamFacts, until: Duration) -> String {
    if let Some((failures, at)) = &known.next_try
        && *failures == known.failures
    {
        return at.clone();
    }
    let at = rfc3339_utc(facts.now + until.saturating_sub(facts.tick));
    known.next_try = Some((known.failures.clone(), at.clone()));
    at
}

/// C1's models.
fn models(config: &Config) -> Models {
    let strong = config.role_model("judgeStrong");
    let skeptic = config.role_model("dreamSkeptic").or(strong);
    Models {
        dream: config.model_for("dream").to_owned(),
        skeptic: skeptic.unwrap_or(DEFAULT_JUDGE_STRONG).to_owned(),
    }
}

fn memory_is(state: StateName) -> MemoryIs {
    match state {
        StateName::Ok => MemoryIs::Ok,
        StateName::Held => MemoryIs::Held,
        StateName::Unavailable => MemoryIs::Unavailable,
    }
}

fn refusal(answer: NowAnswer) -> Option<DreamNowRefusal> {
    Some(match answer {
        NowAnswer::Started => return None,
        NowAnswer::NotAnswered => DreamNowRefusal::NotAnswered,
        NowAnswer::Off => DreamNowRefusal::Off,
        NowAnswer::AlreadyRunning => DreamNowRefusal::AlreadyRunning,
        NowAnswer::ProviderNotAgreed => DreamNowRefusal::ProviderNotAgreed,
        NowAnswer::PurgeWaiting => DreamNowRefusal::PurgeWaiting,
        NowAnswer::MemoryHeld => DreamNowRefusal::MemoryHeld,
        NowAnswer::MemoryUnavailable => DreamNowRefusal::MemoryUnavailable,
        NowAnswer::CapUsed => DreamNowRefusal::CapUsed,
        NowAnswer::DreamStateUnavailable => DreamNowRefusal::DreamStateUnavailable,
    })
}

fn wire_why(why: WaitingFor) -> DreamWhy {
    match why {
        WaitingFor::Input => DreamWhy::Input,
        WaitingFor::Task => DreamWhy::Task,
        WaitingFor::Battery => DreamWhy::Battery,
        WaitingFor::Memory => DreamWhy::Memory,
        WaitingFor::Retry => DreamWhy::Retry,
        WaitingFor::Off => DreamWhy::Off,
        WaitingFor::Provider => DreamWhy::Provider,
        WaitingFor::Purge => DreamWhy::Purge,
    }
}

fn wire_step(step: DreamStep) -> svapna_protocol::DreamStep {
    use svapna_protocol::DreamStep as Wire;
    match step {
        DreamStep::LateFacts => Wire::LateFacts,
        DreamStep::Read => Wire::Read,
        DreamStep::Labels => Wire::Labels,
        DreamStep::Group => Wire::Group,
        DreamStep::Debate => Wire::Debate,
        DreamStep::Promotions => Wire::Promotions,
        DreamStep::Build => Wire::Build,
    }
}

fn with(board: &Weak<Board>, f: impl FnOnce(&Board)) {
    if let Some(board) = board.upgrade() {
        f(&board);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
