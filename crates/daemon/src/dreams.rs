//! Dreams in the daemon: the facts as they happen, the one worker that acts on them, `dream.now` and `dream.status` (V2.5 D6).

mod methods;
mod pc;
mod purge;
mod settings;
mod steps;
mod trial;
mod worker;

use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use svapna_dream::note::{NotDoneWhy, shown_from};
use svapna_dream::trial::MOST_NIGHTS;
use svapna_dream::{
    By, Change, DreamFacts, DreamState, DreamStep, Due, Event, Failures, MemoryIs, Models,
    NowAnswer, RunEnd, RunSummary, Standing, Status, Steps, Trigger, WaitingFor, answer_now, due,
    night_of, stay_awake,
};
use svapna_memory::{Date, StateName};
use svapna_protocol::{
    DreamActivity, DreamChangedParams, DreamNowParams, DreamNowRefusal, DreamNowResult, DreamSize,
    DreamStatus, DreamStatusParams, DreamWhy, ProviderId, Secret, WindowOpenParams,
    WindowOpenResult, method,
};
use svapna_provider::{Clock, provider_of};
use svapna_store::{Config, DreamSettings, LimitsFile, Store, parse_rfc3339, rfc3339_utc};
use svapna_winsys::power::PowerNotice;
use tokio::sync::{Notify, oneshot, watch};
use tokio::time::Instant;

use crate::chats::{ChatError, ChatHub, blocking, notification_line, params_as};
use crate::conn::Shared;
use crate::models::ModelBook;

pub use methods::METHODS;
pub use pc::{AtLogin, Held, Pc, ThisPc, at_login, is_installed};
pub use purge::ticked;
pub use settings::DreamChoice;
use trial::Trial;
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

/// How long a cleaning that couldn't be finished waits for its next try (D10a CD4).
const CLEAN_AGAIN: Duration = Duration::from_mins(10);

/// A note's time is looked for only in runs that ended this recently: it is at most a day after the commit (D10a NO7).
const NOTES_SINCE: Duration = Duration::from_hours(26);

/// Names the provider of a model.
pub type ProviderOf = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// Makes the steps of one run.
pub type StepsMaker = Arc<dyn Fn() -> Box<dyn Steps> + Send + Sync>;

/// What `main` read of a trial, and test-only parts of dreams that are empty in the product (D6).
#[derive(Clone, Default)]
pub struct DreamSeams {
    /// Whether dreams may run at all, in place of the constant.
    pub switched_on: Option<bool>,
    /// Whether they run on a copy of memory.
    pub trial: bool,
    /// The key of the trial's dreams.
    pub trial_key: Option<Secret>,
    /// The wall clock.
    pub wall: Option<Arc<dyn svapna_store::Clock>>,
    /// The PC.
    pub pc: Option<Arc<dyn Pc>>,
    /// The steps of a dream.
    pub steps: Option<StepsMaker>,
    /// What ends the process when a dream doesn't end in time.
    pub exit: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The provider of a model, in place of the only one there is.
    pub provider_of: Option<ProviderOf>,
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own, and any of them may go with any other"
)]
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
    /// Whether something still has to go with a deleted chat, so that no dream may work (D10a CD4).
    purge: bool,
    /// Whether the worker shall try that now.
    clean: bool,
    /// When it tries again by itself.
    clean_at: Option<Duration>,
    /// Since when memory can't be used.
    held_since: Option<SystemTime>,
    /// Why a dream that wanted to work couldn't, for the next note (S4).
    held_back: BTreeSet<NotDoneWhy>,
    ended: Vec<SystemTime>,
    failures: Failures,
    next_try: Option<(Failures, String)>,
    wish: bool,
    /// The night the user stopped last (D10a SM1).
    stopped: Option<Date>,
    /// Whether the open run was stopped.
    finish: bool,
    doing: Doing,
    counted: Option<(Date, u64)>,
    /// The nights on which a trial asked a model; none while they can't be counted.
    trial_nights: Option<BTreeSet<Date>>,
    /// How many runs were applied at the last look.
    applied: Option<usize>,
    /// When notes that may not be shown yet may be (D10a NO7).
    notes: BTreeSet<SystemTime>,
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
    /// Whether dreams run on a copy of memory (T1).
    is_trial: bool,
    provider_of: ProviderOf,
    models: Arc<ModelBook>,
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
    choosing: Mutex<()>,
    stopping: OnceLock<Instant>,
    ended: Mutex<Option<oneshot::Receiver<()>>>,
    trial: Option<Trial>,
    seams: DreamSeams,
}

impl Dreams {
    /// Dreams under the settings of `config`; nothing runs before [`start`].
    pub fn new(
        config: &Config,
        models: &Arc<ModelBook>,
        store: &Arc<Store>,
        chats: &Arc<ChatHub>,
        clock: Arc<dyn Clock>,
        seams: DreamSeams,
    ) -> Self {
        let pc = seams.pc.clone().unwrap_or_else(|| Arc::new(ThisPc));
        let tick = clock.now();
        let switched_on = seams.switched_on.unwrap_or(SWITCHED_ON);
        let trial = trial_of(&seams, store, switched_on);
        let is_trial = trial.is_some();
        let settings = match trial {
            Some(_) => trial::settings(store.root()),
            None => config.dreams().clone(),
        };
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
            purge: true,
            clean: true,
            clean_at: None,
            held_since: None,
            held_back: BTreeSet::new(),
            ended: Vec::new(),
            failures: Failures::default(),
            next_try: None,
            wish: false,
            stopped: None,
            finish: false,
            doing: Doing::Nothing,
            counted: None,
            trial_nights: Some(BTreeSet::new()),
            applied: None,
            notes: BTreeSet::new(),
            awake: None,
            told: idle(settings.nightly_tokens),
        };
        let only: ProviderOf = Arc::new(|model| provider_of(model).as_str().to_owned());
        let board = Arc::new(Board {
            clock,
            store: Arc::clone(store),
            chats: Arc::clone(chats),
            pc,
            switched_on,
            is_trial,
            provider_of: seams.provider_of.clone().unwrap_or(only),
            models: Arc::clone(models),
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
            trial,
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

    /// Whether the user has switched dreams on; a trial's yes isn't about their own memory.
    pub fn agreed(&self) -> bool {
        !self.board.is_trial && self.board.known().settings.enabled == Some(true)
    }

    /// The user changed a daily limit, so a dream that waits for midnight is looked at again (b6 D5).
    pub fn limits_moved(&self) {
        self.board.changed.notify_one();
    }

    /// Ends the model steps of tonight's dream, also of one that only waits; does nothing when there is none (D10a SM1). Blocking.
    fn stop_tonight(&self, state: &DreamState) {
        let one = locked(&self.choosing);
        let board = &self.board;
        let night = night_of(board.wall(), board.wall().now());
        let Some(night) = night.filter(|_| board.can_stop(state)) else {
            return;
        };
        let open = state.open_run().ok().flatten();
        let stopped = state.change(By::User, |now| {
            let run = match now.ledger.stopped.get(&night).and_then(|all| all.last()) {
                None => None,
                Some(last) => match &open {
                    Some((run, began)) if !is_before(began, last) => Some(run.clone()),
                    _ => return Vec::new(),
                },
            };
            let night = night.clone();
            let event = Event::Stopped { night, run };
            let key = event.own_key();
            key.map(|key| Change::Event { key, event })
                .into_iter()
                .collect()
        });
        if let Err(error) = stopped {
            tracing::warn!(%error, "tonight's dream couldn't be stopped");
            return;
        }
        board.write(|known, _| {
            known.stopped = Some(night);
            // One that works may not have its folder yet.
            known.finish = open.is_some() || matches!(known.doing, Doing::Working(_));
            known.wish = false;
        });
        drop(one);
        board.tell_changed();
    }

    /// Lets the worker look at dream state again.
    fn look_again(&self) {
        self.board.known().memory_moved = true;
        self.board.changed.notify_one();
    }

    /// A chat was deleted, and the worker takes out what goes with it.
    pub fn chat_deleted(&self) {
        self.board.write(|known, _| {
            known.purge = true;
            known.clean = true;
        });
    }

    /// Asks for the flex tier again, which a new key may have (C5).
    pub fn new_key(&self) {
        self.board.standing.forget_tiers();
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

/// The trial, when it is wanted, has a key and dreams aren't switched on (T1).
fn trial_of(seams: &DreamSeams, store: &Store, switched_on: bool) -> Option<Trial> {
    if !seams.trial {
        return None;
    }
    if switched_on {
        tracing::warn!("dreams are switched on, so there is no trial");
        return None;
    }
    let key = seams.trial_key.clone();
    if key.is_none() {
        tracing::warn!("the trial nights have no key, so there is no trial");
    }
    key.map(|key| Trial::new(store.root(), key))
}

/// `dream.now` (N1 to N3).
pub async fn now(shared: Arc<Shared>, params: Option<Value>) -> Result<Value, ChatError> {
    let DreamNowParams {} = params_as(params.as_ref())?;
    let (answer, is_ready) = blocking(move || {
        // Before the copy is there, the answer goes by the real state, which is only read.
        let state = shared.dreams.state(&shared);
        let state = state.or_else(|| shared.pending.dreams());
        let board = &shared.dreams.board;
        let answer = board.wished(state.as_deref());
        (answer, board.is_ready(&board.known()))
    })
    .await?;
    let (provider, size) = match answer {
        NowAnswer::LimitUnreadable(provider) | NowAnswer::DailyLimit(provider) => {
            (Some(provider), None)
        }
        NowAnswer::LimitTooSmall(provider, tokens) => {
            let size = tokens.map(|(needed, share)| DreamSize { needed, share });
            (Some(provider), size)
        }
        _ => (None, None),
    };
    let why = refusal(answer).map(|why| match why {
        DreamNowRefusal::ProviderNotAgreed if !is_ready => DreamNowRefusal::NotReady,
        why => why,
    });
    let result = DreamNowResult {
        started: why.is_none(),
        why,
        provider,
        size,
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
        provider: None,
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

    /// Whether dreams may run at all, on memory itself or on a copy while the trial lasts (T1).
    fn may_dream(&self, known: &Known) -> bool {
        self.switched_on || (self.is_trial && !self.is_trial_over(known))
    }

    /// Whether its nights are used up, or nobody can say (T9).
    fn is_trial_over(&self, known: &Known) -> bool {
        let Some(nights) = &known.trial_nights else {
            return true;
        };
        let tonight = night_of(self.wall(), self.wall().now());
        let is_new = tonight.is_none_or(|night| !nights.contains(&night));
        is_new && nights.len() >= MOST_NIGHTS
    }

    /// Counts tonight for a run that may ask now, so that it stops when a night begins that is one too many.
    fn asks_tonight(&self, known: &mut Known) {
        let tonight = night_of(self.wall(), self.wall().now());
        if let Some(nights) = known.trial_nights.as_mut().filter(|_| self.is_trial) {
            nights.extend(tonight);
        }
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
            let was = known.memory;
            known.memory = memory_is(state);
            known.memory_moved = true;
            if known.memory != MemoryIs::Ok {
                known.held_since.get_or_insert_with(|| self.wall().now());
            } else if let Some(since) = known.held_since.take()
                && self.was_wanted(known, since)
            {
                known.held_back.extend(not_usable(was));
            }
        });
    }

    /// Whether a run would have worked while memory couldn't be used, from `since` until now (S4).
    fn was_wanted(&self, known: &Known, since: SystemTime) -> bool {
        let facts = self.facts(known);
        if facts.on != Some(true) {
            return false;
        }
        if matches!(due(self.wall(), &facts), Due::Start(_)) {
            return true;
        }
        let morning = shown_from(self.wall(), since);
        let night = night_of(self.wall(), since);
        let had = |at: &SystemTime| night_of(self.wall(), *at) == night;
        morning <= facts.now && !facts.ended.iter().any(had)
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
        let facts = self.facts(known);
        let working = matches!(known.doing, Doing::Working(_));
        if !known.usable || !stay_awake(self.wall(), &facts, working) {
            known.awake = None;
        } else if take && !falls_asleep && known.awake.is_none() {
            known.awake = self.pc.stay_awake();
        }
    }

    /// Whether the user's yes names the provider of `model` (D10a CO5).
    fn is_agreed(&self, known: &Known, model: &str) -> bool {
        known.settings.agreed.contains(&(self.provider_of)(model))
    }

    /// Whether the user's yes covers every model of a dream, so that nothing is left to ask.
    fn is_agreed_to_all(&self, known: &Known) -> bool {
        let models = self.models(known);
        self.is_agreed(known, &models.dream) && self.is_agreed(known, &models.skeptic)
    }

    /// The models of a dream, as they are set now.
    fn models(&self, known: &Known) -> Models {
        self.models.for_dreams(&known.settings.agreed)
    }

    /// Whether this build lets the models in use dream (Claude C3 J5).
    fn is_ready(&self, known: &Known) -> bool {
        let models = self.models(known);
        self.models.may_dream(&models.dream) && self.models.may_dream(&models.skeptic)
    }

    /// The model that reads and writes, as it is set now.
    fn dream_model(&self) -> String {
        self.models(&self.known()).dream
    }

    /// Whether there is anything of tonight that a stop would end; a night being written isn't.
    fn can_stop(&self, state: &DreamState) -> bool {
        let known = self.known();
        let facts = self.facts(&known);
        let is_stopped = known.finish && !known.wish;
        let writes = known.doing == Doing::Working(Some(DreamStep::Build));
        if facts.on != Some(true) || is_stopped || writes {
            return false;
        }
        let is_due = matches!(due(self.wall(), &facts), Due::Start(_) | Due::Wait { .. });
        let works = known.doing != Doing::Nothing;
        drop(known);
        works || is_due || is_run_open(state)
    }

    /// The facts as they are now.
    fn facts(&self, known: &Known) -> DreamFacts {
        let tick = self.clock.now();
        let since_input = self.pc.since_input().unwrap_or_default();
        let settings = &known.settings;
        // Without any yes the model in use doesn't matter, and asking for it would read the key store at every look.
        let dream = (!settings.agreed.is_empty()).then(|| self.models(known).dream);
        let agreed = dream
            .as_ref()
            .is_some_and(|dream| self.is_agreed(known, dream) && self.models.may_dream(dream));
        // Without a readable file the yes is unknown too, so the provider doesn't matter (b6 L11).
        let is_lost = self.store.daily_limits().file == LimitsFile::Unreadable;
        let provider = dream.as_deref().map(provider_of);
        let provider = provider.or(is_lost.then_some(ProviderId::Gemini));
        DreamFacts {
            now: self.wall().now(),
            tick,
            on: settings.enabled.filter(|_| self.may_dream(known)),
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
            provider_agreed: agreed,
            purge: known.purge,
            window: !known.windows.is_empty(),
            note_waits: !known.notes.is_empty(),
            stopped: known.stopped.is_some()
                && known.stopped == night_of(self.wall(), self.wall().now()),
            finish: known.finish,
            daily: provider.and_then(|provider| self.standing.daily(&self.store, provider)),
        }
    }

    /// Looks at everything anew and tells every window what changed.
    fn refresh(&self) -> DreamFacts {
        let mut known = self.known();
        self.look(&mut known, true);
        self.tell(&mut known);
        let now = self.wall().now();
        let waiting = known.notes.len();
        known.notes.retain(|from| *from > now);
        let may_be_shown = known.notes.len() < waiting;
        let facts = self.facts(&known);
        drop(known);
        if may_be_shown {
            self.tell_changed();
        }
        facts
    }

    /// `dream.changed` to every window (D10a SM2).
    fn tell_changed(&self) {
        let name = method::DREAM_CHANGED;
        let line = notification_line(name, serde_json::to_value(DreamChangedParams {}).ok());
        self.chats.broadcast(name, name, &line);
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
        let facts = self.facts(known);
        let tonight = night_of(self.wall(), facts.now);
        let mut status = idle(known.settings.nightly_tokens);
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
                status.why = Some(match why {
                    WaitingFor::Provider if !self.is_ready(known) => DreamWhy::NotReady,
                    why => wire_why(why),
                });
                let daily = facts.daily.filter(|_| why == WaitingFor::DailyLimit);
                status.provider = daily.map(|daily| daily.provider);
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
        if !self.may_dream(&self.known()) {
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
        let facts = self.facts(&known);
        // The worker may not have woken yet for a wish that nothing holds back.
        let begins = known.wish && matches!(due(self.wall(), &facts), Due::Start(_));
        let working = begins || matches!(known.doing, Doing::Working(_));
        let answer = answer_now(&facts, working, used, usable && !self.is_over.load(Relaxed));
        if matches!(answer, NowAnswer::Started | NowAnswer::AlreadyRunning) {
            known.wish = true;
        }
        if answer == NowAnswer::Started {
            self.standing.wished();
        }
        if known.purge {
            known.clean = true;
        }
        drop(known);
        self.changed.notify_one();
        answer
    }

    fn cap_used(&self, state: &DreamState) -> bool {
        let Some(night) = night_of(self.wall(), self.wall().now()) else {
            return false;
        };
        let cap = self.known().settings.nightly_tokens;
        let full = state
            .budget(&night, cap)
            .is_ok_and(|budget| budget.ended() || budget.spent() >= cap);
        full || self.standing.unwritten(&night)
    }

    /// Notes whether dream state can be used, what the night has cost by what is stored, and when each automatic run ended (S1, N5).
    fn count(&self, state: &DreamState) {
        let night = night_of(self.wall(), self.wall().now());
        let cap = self.known().settings.nightly_tokens;
        let counted = night.and_then(|night| {
            let spent = state.budget(&night, cap).ok()?.spent();
            Some((night, spent))
        });
        let runs = state.runs();
        let usable = is_usable(state);
        let notes = self.notes_to_come(state);
        let (stopped, finish) = last_stop(state);
        let nights = self.is_trial.then(|| state.nights_spent());
        let mut known = self.known();
        match nights {
            Some(Ok(nights)) => known.trial_nights = Some(nights),
            Some(Err(error)) => {
                tracing::warn!(%error, "the trial's nights can't be counted, so none begins");
                known.trial_nights = None;
            }
            None => {}
        }
        known.usable = usable;
        known.counted = counted;
        known.notes.extend(notes);
        known.stopped = stopped.or(known.stopped.take());
        known.finish = finish.unwrap_or(known.finish);
        let mut is_more = false;
        if let Ok(runs) = runs {
            known.ended = runs.iter().filter_map(ended_by_itself).collect();
            let applied = runs.iter().filter(|run| run.end == RunEnd::Applied);
            let applied = applied.count();
            is_more = known.applied.is_some_and(|before| applied > before);
            known.applied = Some(applied);
        }
        drop(known);
        if is_more {
            self.tell_changed();
        }
    }

    /// When the notes may be shown whose time is still to come (D10a NO7).
    fn notes_to_come(&self, state: &DreamState) -> Vec<SystemTime> {
        let now = self.wall().now();
        let (Ok(runs), Ok(read)) = (state.runs(), state.read()) else {
            return Vec::new();
        };
        let is_recent = |run: &&RunSummary| {
            let ended = parse_rfc3339(&run.ended_at);
            ended.is_none_or(|at| now.duration_since(at).is_ok_and(|age| age < NOTES_SINCE))
        };
        let recent = runs.iter().rev().take_while(is_recent);
        let noted = recent.filter(|run| state.note(&run.run).is_ok_and(|note| note.is_some()));
        let from = noted.filter_map(|run| read.ledger.shown_from(self.wall(), run));
        from.filter(|from| *from > now).collect()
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

fn is_run_open(state: &DreamState) -> bool {
    state.open_run().is_ok_and(|open| open.is_some())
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

fn memory_is(state: StateName) -> MemoryIs {
    match state {
        StateName::Ok => MemoryIs::Ok,
        StateName::Held => MemoryIs::Held,
        StateName::Unavailable => MemoryIs::Unavailable,
    }
}

/// Why nothing could be done about memory.
const fn not_usable(memory: MemoryIs) -> Option<NotDoneWhy> {
    match memory {
        MemoryIs::Ok => None,
        MemoryIs::Held => Some(NotDoneWhy::MemoryHeld),
        MemoryIs::Unavailable => Some(NotDoneWhy::MemoryUnavailable),
    }
}

/// Whether a run that began then was there at the stop.
fn is_before(began: &str, stopped: &str) -> bool {
    let times = parse_rfc3339(began).zip(parse_rfc3339(stopped));
    times.is_some_and(|(began, stopped)| began <= stopped)
}

/// The night the user stopped last, and whether the open run was there then; neither when that can't be told now.
fn last_stop(state: &DreamState) -> (Option<Date>, Option<bool>) {
    let (Ok(read), Ok(open)) = (state.read(), state.open_run()) else {
        return (None, None);
    };
    let last = read.ledger.stopped.last_key_value();
    let at = last.and_then(|(_, all)| all.last());
    let was_there = open
        .zip(at)
        .is_some_and(|((_, began), at)| is_before(&began, at));
    (last.map(|(night, _)| night.clone()), Some(was_there))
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
        NowAnswer::LimitUnreadable(_) => DreamNowRefusal::LimitUnreadable,
        NowAnswer::LimitTooSmall(..) => DreamNowRefusal::LimitTooSmall,
        NowAnswer::DailyLimit(_) => DreamNowRefusal::DailyLimit,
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
        WaitingFor::DailyLimit => DreamWhy::DailyLimit,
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
