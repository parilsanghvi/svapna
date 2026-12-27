//! The one thread that dreams (V2.5 D6 ST, S6, P).

use std::pin::pin;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::thread;

use svapna_dream::{
    DreamState, DreamStep, Due, Ending, Failures, MemoryIs, Parts, Pause, PauseCheck, Steps,
    Trigger, Wanted, Watch, Way, due, go_on, night_of, timer, work,
};
use svapna_memory::MemoryStatus;
use svapna_provider::{Provider, RandomJitter};
use svapna_store::RunId;
use svapna_winsys::priority::work_behind;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::purge::clean;
use super::steps::Dreaming;
use super::{Board, CLEAN_AGAIN, Doing, locked, memory_is, not_usable, with};
use crate::conn::Shared;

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
    let Some(state) = shared.pending.dreams() else {
        return;
    };
    let weak = Arc::downgrade(board);
    let moved = move |status: MemoryStatus| with(&weak, |board| board.memory_moved(status.state));
    shared.memory.on_change(moved);
    if let Some(status) = shared.memory.state_now() {
        board.memory_moved(status);
    }
    let weak = Arc::downgrade(board);
    let listen = || {
        let notify = move |notice| with(&weak, |board| board.power(notice));
        board.pc.listen(Box::new(notify))
    };
    let _notices = board.switched_on.then(listen).flatten();
    board.at_login();
    loop {
        if std::mem::take(&mut board.known().memory_moved) {
            if let Err(error) = state.recover() {
                tracing::warn!(%error, "dream state isn't settled");
            }
            board.count(&state);
            board.known().clean = true;
        }
        clean_up(shared, &state);
        board.answered();
        if board.is_stopping() {
            return;
        }
        let facts = board.refresh();
        if let Due::Start(way) = due(board.wall(), &facts) {
            dream(shared, &state, way).await;
            continue;
        }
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
    known.purge = waits;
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
        (trigger, known.models.clone(), known.settings.nightly_tokens)
    };
    let parts = Parts {
        state: Arc::clone(state),
        store: Arc::clone(&board.store),
        provider: Arc::new(shared.services.provider.clone()) as Arc<dyn Provider>,
        meter: svapna_store::Provider::Gemini,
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
    board.count(state);
    board.known().clean = true;
    let memory = shared.memory.state_now().map(memory_is);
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
        let night = night_of(board.wall(), board.wall().now());
        known.failures.add(board.clock.now(), night);
        known.doing = Doing::Nothing;
        known.wish = false;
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
        facts.provider_agreed = board.is_agreed(&known, Some(model));
        let moved = known.memory_moved;
        drop(known);
        let mut way = locked(&self.way);
        *way = go_on(board.wall(), &facts, *way)?;
        // Dream state is repaired after each change of memory's state, also one that is over; the worker does it and goes on.
        if moved { Err(Pause::Memory) } else { Ok(()) }
    }

    fn wanted(&self) -> Option<Wanted> {
        let known = self.board.known();
        Some(Wanted {
            models: known.models.clone(),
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
