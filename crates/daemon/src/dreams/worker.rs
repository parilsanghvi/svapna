//! The one thread that dreams (V2.5 D6 ST, S6, P).

use std::pin::pin;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::thread;

use svapna_dream::{
    DreamFacts, DreamState, DreamStep, Due, Ending, Failures, MemoryIs, Parts, Pause, PauseCheck,
    Steps, Trigger, WaitingFor, Wanted, Watch, Way, due, go_on, log_daily, night_of, timer, work,
};
use svapna_memory::MemoryStatus;
use svapna_provider::{Provider, RandomJitter};
use svapna_store::{DREAM_ROLES, RunId};
use svapna_winsys::priority::work_behind;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::purge::clean;
use super::steps::Dreaming;
use super::trial::Trial;
use super::{Board, CLEAN_AGAIN, Doing, Known, locked, memory_is, not_usable, with};
use crate::conn::Shared;
use crate::memory::MemoryHub;

/// Starts the worker, which ends with [`super::Dreams::stop`].
pub fn start(shared: &Arc<Shared>) {
    let (done, ended) = oneshot::channel();
    *locked(&shared.dreams.ended) = Some(ended);
    let (runtime, own) = (Handle::current(), Arc::clone(shared));
    let worker = move || {
        let board = Arc::clone(&own.dreams.board);
        let _over = Over(&board, Some(done));
        behind(true);
        runtime.block_on(live(&own));
    };
    if let Err(error) = thread::Builder::new().name("dream".into()).spawn(worker) {
        tracing::error!(%error, "dreams can't start");
        shared.dreams.board.gone();
    }
}

/// However the worker ends, nobody waits for it any longer.
struct Over<'a>(&'a Board, Option<oneshot::Sender<()>>);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.gone();
        if let Some(done) = self.1.take() {
            let _ = done.send(());
        }
    }
}

impl Board {
    /// Notes that the run waits for midnight from now on, if it does (b6 D5).
    fn notes_wait(&self, facts: &DreamFacts) {
        let waits = matches!(
            due(self.wall(), facts),
            Due::Wait {
                why: WaitingFor::DailyLimit,
                ..
            }
        );
        if waits
            && self.standing.waits_for_midnight(&self.store)
            && self.known().doing == Doing::Nothing
            && let Some(daily) = &facts.daily
        {
            log_daily(&self.store, daily, DREAM_ROLES[0]);
        }
    }

    fn gone(&self) {
        let mut known = self.known();
        self.is_over.store(true, Relaxed);
        known.doing = Doing::Nothing;
        known.awake = None;
        drop(known);
        self.answered();
    }
}

fn behind(behind: bool) {
    if let Err(error) = work_behind(behind) {
        tracing::warn!(%error, "the dream's thread keeps its priority");
    }
}

async fn live(shared: &Arc<Shared>) {
    let board = &shared.dreams.board;
    let mut stop = board.stop.subscribe();
    tokio::select! {
        _ = stop.wait_for(|stop| *stop) => return,
        () = shared.pending.ready() => {}
    }
    let Some(real) = shared.pending.dreams() else {
        return;
    };
    let trial = shared.dreams.trial.as_ref();
    let weak = Arc::downgrade(board);
    let has_copy = Arc::new(AtomicBool::new(false));
    let is_copy_asked = Arc::clone(&has_copy);
    let moved = move |status: MemoryStatus| {
        with(&weak, |board| {
            if is_copy_asked.load(Relaxed) {
                // Whether a dream may work is up to the copy; the real dream state is still looked at (T2).
                board.write(|known, _| known.memory_moved = true);
            } else {
                board.memory_moved(status.state);
            }
        });
    };
    shared.memory.on_change(moved);
    if let Some(status) = shared.memory.state_now() {
        board.memory_moved(status);
    }
    if let Some(trial) = trial {
        trial.open_earlier(shared);
        follow_copy(shared, &has_copy);
    }
    let weak = Arc::downgrade(board);
    let listen = || {
        let notify = move |notice| with(&weak, |board| board.power(notice));
        board.pc.listen(Box::new(notify))
    };
    let _notices = (board.switched_on || board.is_trial).then(listen).flatten();
    board.at_login();
    loop {
        if std::mem::take(&mut board.known().memory_moved) {
            if let Err(error) = real.recover() {
                tracing::warn!(%error, "dream state isn't settled");
            }
            let state = shared.dreams.state(shared);
            if let Some(copy) = state.as_ref().filter(|_| board.is_trial)
                && let Err(error) = copy.recover()
            {
                tracing::warn!(%error, "the trial's dream state isn't settled");
            }
            if let Some(state) = state {
                board.count(&state);
            }
            board.known().clean = true;
        }
        if board.known().trial_nights.is_none()
            && let Some(copy) = shared.dreams.state(shared)
        {
            board.count(&copy);
        }
        clean_up(shared, &real);
        board.answered();
        if board.is_stopping() {
            return;
        }
        let facts = board.refresh();
        if let Due::Start(way) = due(board.wall(), &facts) {
            if let Some(state) = shared.dreams.state(shared) {
                dream(shared, &state, way).await;
            } else if trial.is_some_and(|trial| trial.make(shared)) {
                follow_copy(shared, &has_copy);
            } else {
                board.known().failed(board);
            }
            continue;
        }
        board.notes_wait(&facts);
        let next = {
            let clean_at = board.known().clean_at;
            let again = clean_at.map(|at| at.saturating_sub(board.clock.now()));
            [timer(board.wall(), &facts), again]
                .into_iter()
                .flatten()
                .min()
        };
        let wait = async {
            match next {
                Some(wait) => board.clock.sleep(wait).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = stop.wait_for(|stop| *stop) => return,
            () = board.changed.notified() => {}
            () = wait => {}
        }
    }
}

/// From now on the copy's memory says whether a dream may work, if there is a copy (S4).
fn follow_copy(shared: &Shared, has_copy: &AtomicBool) {
    let copy = shared.dreams.trial.as_ref().and_then(Trial::memory);
    let Some(memory) = copy else {
        return;
    };
    let board = &shared.dreams.board;
    let weak = Arc::downgrade(board);
    memory.on_change(move |status| with(&weak, |board| board.memory_moved(status.state)));
    has_copy.store(true, Relaxed);
    if let Some(state) = memory.state_now() {
        board.memory_moved(state);
    }
}

impl Known {
    /// Counts a try that failed, for S7's waits.
    fn failed(&mut self, board: &Board) {
        let night = night_of(board.wall(), board.wall().now());
        self.failures.add(board.clock.now(), night);
        self.doing = Doing::Nothing;
        self.wish = false;
    }
}

/// Takes out what still has to go with deleted chats, when it is time to try (D10a CD4).
fn clean_up(shared: &Arc<Shared>, state: &DreamState) {
    let board = &shared.dreams.board;
    let is_time = {
        let mut known = board.known();
        let is_due = known.clean_at.is_some_and(|at| at <= board.clock.now());
        std::mem::take(&mut known.clean) || is_due
    };
    if is_time && state.purge_waits() {
        clean(shared, state);
    }
    let waits = state.purge_waits();
    let mut known = board.known();
    // Nothing is cleaned in a copy, so nothing holds its dreams back (T2).
    known.purge = waits && !board.is_trial;
    if !waits {
        known.clean_at = None;
    } else if is_time {
        known.clean_at = Some(board.clock.now() + CLEAN_AGAIN);
    }
}

/// Works on a run until it ends, pauses or fails, or the daemon stops.
async fn dream(shared: &Arc<Shared>, state: &Arc<DreamState>, way: Way) {
    let board = &shared.dreams.board;
    let trigger = match way {
        Way::Wish => Trigger::Now,
        Way::Idle | Way::Window => Trigger::Schedule,
    };
    let given = {
        let mut known = board.known();
        // The user may have stopped the night since the facts were read.
        if due(board.wall(), &board.facts(&known)) != Due::Start(way) {
            return;
        }
        known.doing = Doing::Working(None);
        (trigger, board.models(&known), known.settings.nightly_tokens)
    };
    let provider = match shared.dreams.provider(&shared.services.provider) {
        Ok(provider) => provider,
        Err(error) => {
            tracing::warn!(%error, "the trial's key can't be used");
            board.known().failed(board);
            return;
        }
    };
    let parts = Parts {
        state: Arc::clone(state),
        store: Arc::clone(&board.store),
        provider: Arc::new(provider) as Arc<dyn Provider>,
        clock: Arc::clone(&board.clock),
        jitter: Arc::new(RandomJitter),
        pause: Arc::new(Gate {
            board: Arc::clone(board),
            way: Mutex::new(way),
        }),
        standing: Arc::clone(&board.standing),
    };
    let mut steps: Box<dyn Steps> = match &shared.dreams.seams.steps {
        Some(steps) => steps(),
        None => Box::new(Dreaming::new(Arc::clone(shared))),
    };
    board.refresh();
    let mut stop = board.stop.subscribe();
    let mut work = pin!(work(parts, given, &mut *steps, &**board));
    let ending = loop {
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop) => return,
            ending = &mut work => break ending,
            () = board.changed.notified() => {
                board.refresh();
            }
        }
    };
    behind(true);
    if let (Some(trial), Ending::Applied | Ending::Empty) = (&shared.dreams.trial, &ending)
        && let Some(run) = state.ended().ok().and_then(|runs| runs.last().cloned())
    {
        trial.write_pages(shared, state, &run.run);
    }
    board.count(state);
    board.known().clean = true;
    let memory = shared.dreams.memory(shared).and_then(MemoryHub::state_now);
    let memory = memory.map(memory_is);
    let mut known = board.known();
    // Memory refused although it says it can be used, so another try at once would never end.
    let refused =
        [known.memory, memory.unwrap_or(known.memory)] == [MemoryIs::Ok; 2] && !known.memory_moved;
    if let Some(memory) = memory.filter(|memory| *memory != MemoryIs::Ok) {
        known.memory = memory;
    }
    let failed = match ending {
        Ending::Applied | Ending::Empty => {
            known.failures = Failures::default();
            known.doing = Doing::Nothing;
            known.wish = false;
            known.finish = false;
            known.held_back.clear();
            board.standing.run_ended();
            false
        }
        Ending::Paused(Pause::Memory) if refused => true,
        Ending::Paused(why) => {
            if why == Pause::Memory {
                let why = not_usable(known.memory);
                known.held_back.extend(why);
            }
            known.doing = Doing::Paused;
            false
        }
        Ending::Failed(_) => true,
    };
    if failed {
        known.failed(board);
    }
}

/// Asked before each request and between steps (P1).
struct Gate {
    board: Arc<Board>,
    way: Mutex<Way>,
}

impl PauseCheck for Gate {
    fn check(&self, model: &str) -> Result<(), Pause> {
        let board = &self.board;
        let mut known = board.known();
        board.look(&mut known, true);
        board.tell(&mut known);
        let mut facts = board.facts(&known);
        facts.provider_agreed = facts.provider_agreed
            && board.is_agreed(&known, model)
            && board.models.may_dream(model);
        let moved = known.memory_moved;
        drop(known);
        let mut way = locked(&self.way);
        *way = go_on(board.wall(), &facts, *way)?;
        board.asks_tonight(&mut board.known());
        // Dream state is repaired after each change of memory's state, also one that is over; the worker does it and goes on.
        if moved { Err(Pause::Memory) } else { Ok(()) }
    }

    fn wanted(&self) -> Option<Wanted> {
        let known = self.board.known();
        Some(Wanted {
            models: self.board.models(&known),
            cap: known.settings.nightly_tokens,
            stopped: known.finish && !known.wish,
        })
    }
}

impl Watch for Board {
    fn began(&self, run: &RunId, resumed: bool) {
        tracing::info!(%run, resumed, "a dream run began");
        self.known().usable = true;
    }

    fn step(&self, step: DreamStep) {
        // P6: tasks wait for memory's lock, so the commit isn't slowed down.
        if step == DreamStep::Build {
            behind(false);
        }
        self.known().doing = Doing::Working(Some(step));
        self.refresh();
    }
}
