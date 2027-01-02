//! Project memory in the daemon (M4): the one repo, its status, its tidying, and the methods that read and change it.

pub mod actions;
mod again;
mod checkout;
mod draft;
pub mod dream;
pub mod graph;
mod outside;
mod problems;
mod reads;
mod refs;
mod serve;
mod status;
mod tasks;
mod tidy;
pub mod typed;
mod wire;
mod writes;

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use svapna_agent::memory::{LentReader, ReadHook};
use svapna_dream::DreamState;
#[cfg(feature = "test-support")]
use svapna_memory::CheckoutGit;
use svapna_memory::{
    MemoryChecker, MemoryError, MemoryReader, MemoryRepo, MemoryStatus, Resolver, StateName,
};
use svapna_store::Store;
use svapna_store::git::modes::{GitMode, GuardedGit};
use tokio::sync::oneshot;

use crate::chats::ChatHub;
use crate::outbox::Outbox;

pub use again::check_again_loop;
pub use outside::secret_values;
pub use serve::{
    CHANGE_LIMIT, Call, Kind, MemoryCalls, Method, READ_LIMIT, Refusal, answer, is_method, start,
};
#[cfg(feature = "test-support")]
pub use tidy::Working;
pub use tidy::tidy_loop;
pub use writes::{Ready, purge as ready_purge, reject as ready_reject, undo as ready_undo};

/// What memory just did or is about to do (test-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryStep<'a> {
    /// A method is about to run, on its own thread.
    Called(&'static str),
    /// A method ended, `ok` or with a refusal's name; its answer isn't queued yet.
    Ended(&'static str, &'a str),
    /// A status is about to be read and queued, on the publisher's thread.
    Publishing,
    /// The daemon looked whether to tidy, and did what this says.
    Looked(TidyLook),
}

/// What came of a look whether to tidy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TidyLook {
    /// It wasn't time, or memory isn't ok.
    Skipped,
    /// It ran.
    Tidied,
    /// Memory was in the way; the next look tries again.
    NotNow,
    /// It failed, and waits its 24 hours.
    Failed,
}

/// Told of each step, on the thread that takes it.
pub type StepHook = Arc<dyn Fn(MemoryStep<'_>) + Send + Sync>;

/// Test-only hooks for memory (M4); every field is empty in the product.
#[derive(Clone, Default)]
pub struct MemorySeams {
    /// Memory's git in place of the one found at start; `Some(None)` is a system without git.
    pub git: Option<Option<PathBuf>>,
    /// Called at each step, on the thread that takes it; a step waits until it returns.
    pub on_step: Option<StepHook>,
    /// The repo's own hooks.
    #[cfg(feature = "test-support")]
    pub repo: svapna_memory::Seams,
    /// Dream state's own hooks.
    #[cfg(feature = "test-support")]
    pub dreams: svapna_dream::Seams,
}

impl MemorySeams {
    fn step(&self, step: MemoryStep<'_>) {
        if let Some(on_step) = &self.on_step {
            on_step(step);
        }
    }
}

/// An open memory. The hub's close waits until every clone is gone.
#[derive(Clone)]
struct Memory {
    repo: Arc<MemoryRepo>,
    reader: Arc<MemoryReader>,
    resolver: Arc<Resolver>,
    git: Arc<GuardedGit>,
    publisher: status::Publisher,
    _in_use: Sender<Infallible>,
}

/// The daemon's one handle on memory (UP1, UP2), or on the copy that trial nights dream on (V2.5 D6 T2). Nothing here is given to an agent but [`MemoryReader`].
pub struct MemoryHub {
    home: PathBuf,
    memory: Mutex<Option<Memory>>,
    all_gone: Mutex<Option<Receiver<Infallible>>>,
    started: Arc<AtomicBool>,
    checker: Arc<MemoryChecker>,
    upkeep: Arc<tidy::Upkeep>,
    closing: Mutex<Option<JoinHandle<()>>>,
    seams: MemorySeams,
    /// Set by tests alone.
    before_read: Mutex<Option<ReadHook>>,
}

impl MemoryHub {
    /// Opens the memory of the store's home with the git at `git`, and returns at once (UP1, UP5).
    pub fn open(
        store: &Arc<Store>,
        git: Option<PathBuf>,
        chats: &Arc<ChatHub>,
        clock: Arc<dyn svapna_provider::Clock>,
        seams: MemorySeams,
    ) -> Self {
        Self::open_in(store.root().to_owned(), store, git, (chats, clock), seams)
    }

    /// As [`MemoryHub::open`], with the memory in `home`.
    pub fn open_in(
        home: PathBuf,
        store: &Arc<Store>,
        git: Option<PathBuf>,
        (chats, clock): (&Arc<ChatHub>, Arc<dyn svapna_provider::Clock>),
        seams: MemorySeams,
    ) -> Self {
        let git = seams.git.clone().unwrap_or(git);
        let own_home = home.clone();
        let times = store.shared_clock();
        let runner = Arc::new(GuardedGit::new(git, home.clone(), times.clone()));
        let resolver = Resolver::new(runner.clone());
        let git = Arc::clone(&runner);
        let checker = Arc::new(MemoryChecker::new());
        let started = Arc::new(AtomicBool::new(false));
        let (publisher, asks) = status::Publisher::new();
        let first = Arc::clone(&started);
        let tell = publisher.clone();
        let listener = move |_| {
            first.store(true, Ordering::SeqCst);
            tell.everyone();
        };
        #[cfg(feature = "test-support")]
        let repo = MemoryRepo::open_with(
            home,
            runner,
            times,
            checker.clone(),
            listener,
            seams.repo.clone(),
        );
        #[cfg(not(feature = "test-support"))]
        let repo = MemoryRepo::open(home, runner, times, checker.clone(), listener);
        let repo = Arc::new(repo);
        let source = status::Source::new(&started, &repo, store);
        status::start(asks, source, Arc::clone(chats), seams.clone());
        let (in_use, all_gone) = channel();
        let upkeep = Arc::new(tidy::Upkeep::new(clock));
        let loops = Arc::clone(&upkeep);
        chats.set_loop_hook(Arc::new(move || loops.loop_ended()));
        Self {
            home: own_home,
            memory: Mutex::new(Some(Memory {
                reader: repo.reader(),
                repo,
                resolver: Arc::new(resolver),
                git,
                publisher,
                _in_use: in_use,
            })),
            all_gone: Mutex::new(Some(all_gone)),
            started,
            checker,
            upkeep,
            closing: Mutex::new(None),
            seams,
            before_read: Mutex::new(None),
        }
    }

    fn slot(&self) -> MutexGuard<'_, Option<Memory>> {
        locked(&self.memory)
    }

    /// The open memory; `None` once the daemon is stopping (UP6).
    fn memory(&self) -> Option<Memory> {
        self.slot().clone()
    }

    /// Memory's reader and nothing more, for a task open or a run (M3 IF4); `None` once the daemon is stopping.
    pub fn lend(&self) -> Option<LentReader> {
        let memory = self.memory()?;
        Some(LentReader {
            reader: Arc::clone(&memory.reader),
            held: Box::new(memory),
            hidden: BTreeSet::new(),
            before_read: locked(&self.before_read).clone(),
        })
    }

    /// Dream state on this memory, and what keeps memory open until it is dropped; `None` once the daemon is stopping.
    pub fn dreams(&self, store: &Store) -> Option<(DreamState, Box<dyn Send + Sync>)> {
        let memory = self.memory()?;
        let (home, clock) = (self.home.clone(), store.shared_clock());
        let repo = Arc::clone(&memory.repo);
        #[cfg(feature = "test-support")]
        let dreams = DreamState::open_with(home, clock, repo, self.seams.dreams.clone());
        #[cfg(not(feature = "test-support"))]
        let dreams = DreamState::open(home, clock, repo);
        Some((dreams, Box::new(memory)))
    }

    /// Copies memory as it is now into the home `to`; `None` once the daemon is stopping (V2.5 D6 T2). Blocking.
    pub fn copy_to(&self, to: &Path) -> Option<Result<(), MemoryError>> {
        Some(self.memory()?.repo.copy_to(to))
    }

    /// Opens the copy in `home` with the same git; `None` once the daemon is stopping (V2.5 D6 T2).
    pub fn open_copy(
        &self,
        home: PathBuf,
        store: &Arc<Store>,
        clock: Arc<dyn svapna_provider::Clock>,
    ) -> Option<Self> {
        let git = self.memory()?.git.binary(GitMode::Clone).ok();
        // Its status is for no window, and nothing tidies it.
        let nobody = Arc::new(ChatHub::default());
        Some(Self::open_in(
            home,
            store,
            git,
            (&nobody, clock),
            self.seams.clone(),
        ))
    }

    /// Calls `listener` at each later change of memory's state; waits for the start steps first (V2.5 D6 ST2). Blocking.
    pub fn on_change(&self, listener: impl Fn(MemoryStatus) + Send + Sync + 'static) {
        if let Some(memory) = self.memory() {
            memory.repo.on_change(listener);
        }
    }

    /// Memory's state now; `None` once the daemon is stopping.
    pub fn state_now(&self) -> Option<StateName> {
        let memory = self.slot();
        memory.as_ref().map(|memory| memory.repo.status().state)
    }

    fn has_started(&self) -> bool {
        self.started.load(Ordering::SeqCst)
    }

    /// Queues the status on a connection that has just shaken hands (ST2).
    pub fn greet(&self, outbox: &Arc<Outbox>) {
        if let Some(memory) = self.slot().as_ref() {
            memory.publisher.one(outbox);
        }
    }

    /// Takes no more work, and waits at most `limit` for what is running and for git to be gone (UP6).
    pub async fn close(&self, limit: Duration) {
        let Some(memory) = self.slot().take() else {
            return;
        };
        let all_gone = locked(&self.all_gone).take();
        let (closed, gone) = oneshot::channel::<()>();
        let closing = thread::spawn(move || {
            let Memory {
                repo,
                reader,
                resolver,
                git,
                publisher,
                _in_use: in_use,
            } = memory;
            drop((publisher, in_use));
            if let Some(all_gone) = all_gone {
                let _ = all_gone.recv();
            }
            drop((reader, resolver, git, repo));
            let _ = closed.send(());
        });
        *locked(&self.closing) = Some(closing);
        let _ = tokio::time::timeout(limit, gone).await;
    }
}

#[cfg(feature = "test-support")]
impl MemoryHub {
    /// The repo itself, for a test that writes through it.
    pub fn repo(&self) -> Option<Arc<MemoryRepo>> {
        self.memory().map(|memory| memory.repo)
    }

    /// From now on looks code references up with `git` in place of memory's own.
    pub fn look_up_with(&self, git: Arc<dyn CheckoutGit>) {
        if let Some(memory) = self.slot().as_mut() {
            memory.resolver = Arc::new(Resolver::new(git));
        }
    }

    /// Calls `hook` before each read of a task open or a run, on the read's own thread (M3 PN4).
    pub fn set_read_hook(&self, hook: ReadHook) {
        *locked(&self.before_read) = Some(hook);
    }

    /// Counts a write made through [`MemoryHub::repo`] and tells every connection, as the daemon's own writes do.
    pub fn wrote(&self) {
        self.upkeep.wrote();
        if let Some(memory) = self.slot().as_ref() {
            memory.publisher.everyone();
        }
    }

    /// Counts as a running method that writes or checks until dropped.
    pub fn working(&self) -> Working {
        self.upkeep.working()
    }

    /// Waits until a closed memory is gone for good, however long that takes.
    pub fn wait_closed(&self) {
        let closing = locked(&self.closing).take();
        if let Some(closing) = closing {
            let _ = closing.join();
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
