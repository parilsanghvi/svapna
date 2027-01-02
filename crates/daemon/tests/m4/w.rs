//! A daemon on a lab's memory, with a hook at each of memory's steps that a test can hold.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use svapna_agent::shell::redaction_values;
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    Clock, GeminiOptions, KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, TokioClock,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{MemorySeams, MemoryStep};
use svapna_memory::{
    Action, Actor, Change, CommitId, MemoryRepo, NodeFile, RefResult, RefResults, Scope, Seams,
    StateName, WriteInputs,
};
use svapna_protocol::Secret;
use svapna_store::RunId;

use crate::build::Files;
use crate::client::C;
use crate::fixtures::{mv, trusted};
use crate::h::{Lab, real_git};
use crate::support::{Client, D, ManualClock, NoJitter, Root, Tt, canary_key};

const HANG: Duration = Duration::from_secs(60);

#[derive(Default)]
struct StepState {
    log: Vec<String>,
    held: Vec<String>,
    waiting: Vec<String>,
    /// How many may go on past each hold.
    passes: Vec<String>,
    /// The held steps that no new one waits at.
    open: Vec<String>,
}

/// Every step memory took, in order, and the ones that wait for the test.
#[derive(Clone, Default)]
pub struct Steps(Arc<(Mutex<StepState>, Condvar)>);

impl Steps {
    pub fn pass(&self, name: &str) {
        let (state, moved) = &*self.0;
        let mut state = state.lock().expect("steps");
        state.log.push(name.to_owned());
        let free = |names: &[String]| !names.iter().any(|held| held == name);
        if free(&state.held) || !free(&state.open) {
            return;
        }
        state.waiting.push(name.to_owned());
        let until = Instant::now() + HANG;
        loop {
            if let Some(at) = state.passes.iter().position(|pass| pass == name) {
                state.passes.remove(at);
                break;
            }
            if !state.held.iter().any(|held| held == name) || Instant::now() > until {
                break;
            }
            let wait = Duration::from_millis(100);
            state = moved.wait_timeout(state, wait).expect("steps").0;
        }
        let at = state.waiting.iter().position(|waiting| waiting == name);
        state.waiting.remove(at.expect("this wait"));
    }

    /// Every later step of this name waits.
    pub fn hold(&self, name: &str) {
        self.0.0.lock().expect("steps").held.push(name.to_owned());
    }

    /// Those that wait go on waiting, and no later one does.
    pub fn let_later(&self, name: &str) {
        self.0.0.lock().expect("steps").open.push(name.to_owned());
    }

    pub fn release_all(&self) {
        self.0.0.lock().expect("steps").held.clear();
        self.0.1.notify_all();
    }

    /// Lets one waiting step go on.
    pub fn let_one(&self, name: &str) {
        self.0.0.lock().expect("steps").passes.push(name.to_owned());
        self.0.1.notify_all();
    }

    pub fn waiting(&self, name: &str) -> usize {
        let state = self.0.0.lock().expect("steps");
        state.waiting.iter().filter(|w| *w == name).count()
    }

    pub fn count(&self, name: &str) -> usize {
        self.log().iter().filter(|step| *step == name).count()
    }

    pub fn log(&self) -> Vec<String> {
        self.0.0.lock().expect("steps").log.clone()
    }

    /// Waits until this many steps of this name are held.
    pub async fn held(&self, name: &str, n: usize) {
        until(name, || self.waiting(name) >= n).await;
    }

    /// Waits until this many steps of this name were taken.
    pub async fn seen(&self, name: &str, n: usize) {
        until(name, || self.count(name) >= n).await;
    }
}

/// Waits for something a daemon's thread does.
pub async fn until(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + HANG;
    while !done() {
        assert!(Instant::now() < until, "waited 60 seconds for {what}");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// The key store in memory, which can stop answering and counts how often svapna looks at the keys it holds.
#[derive(Clone, Default)]
pub struct Keys {
    pub inner: MemoryKeyStore,
    pub broken: Arc<AtomicBool>,
    pub reads: Arc<AtomicUsize>,
    /// A look is its step `key`.
    pub steps: Steps,
    /// The tool server whose kept values can't be read now.
    pub locked: Arc<Mutex<Option<String>>>,
}

impl Keys {
    pub fn count(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    pub fn break_it(&self, broken: bool) {
        self.broken.store(broken, Ordering::SeqCst);
    }

    pub fn lock_server(&self, server: Option<&str>) {
        *self.locked.lock().expect("a server") = server.map(str::to_owned);
    }

    fn is_locked(&self, entry: &KeyEntry) -> bool {
        let locked = self.locked.lock().expect("a server");
        locked.as_ref().is_some_and(|id| entry.user.contains(id))
    }
}

impl KeyStore for Keys {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        // One look reads an entry per provider, so Gemini's stands for all of them.
        if !entry.user.starts_with("claude-") {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.steps.pass("key");
        }
        if self.broken.load(Ordering::SeqCst) || self.is_locked(entry) {
            return Err(KeyStoreError::Unavailable);
        }
        self.inner.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.inner.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.inner.delete(entry)
    }
}

/// The clock the test moves, which also counts how often the tidy began to wait for its next look.
#[derive(Clone, Default)]
pub struct Moved {
    clock: ManualClock,
    waits: Arc<AtomicUsize>,
    /// How often memory's own check began to wait for its next look.
    checks: Arc<AtomicUsize>,
    next_check: Arc<Mutex<Duration>>,
}

impl Clock for Moved {
    fn now(&self) -> Duration {
        self.clock.now()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        let sleep = self.clock.sleep(duration);
        if duration == Duration::from_mins(10) {
            self.waits.fetch_add(1, Ordering::SeqCst);
        }
        if duration == Duration::from_secs(20) {
            *self.next_check.lock().expect("a time") = self.clock.now() + duration;
            self.checks.fetch_add(1, Ordering::SeqCst);
        }
        sleep
    }
}

impl Moved {
    /// Moves the time on, and waits until the look at memory that this makes due is over.
    pub async fn tick(&self, by: Duration) {
        until("the first wait of memory's own check", || {
            self.checks.load(Ordering::SeqCst) > 0
        })
        .await;
        let before = self.checks.load(Ordering::SeqCst);
        let is_due = *self.next_check.lock().expect("a time") <= self.now() + by;
        self.clock.advance(by);
        if is_due {
            until("memory's own check waits again", || {
                self.checks.load(Ordering::SeqCst) > before
            })
            .await;
        }
    }

    /// Moves the time on once the tidy waits for its next look.
    pub async fn on(&self, steps: &Steps, by: Duration) {
        let looks = looks(steps).len();
        until("the next wait for a look", || {
            self.waits.load(Ordering::SeqCst) > looks
        })
        .await;
        self.clock.advance(by);
    }
}

/// Moves the time to the next look and says what came of it.
pub async fn look_after(clock: &Moved, steps: &Steps, by: Duration) -> String {
    let before = looks(steps).len();
    clock.on(steps, by).await;
    until("the look", || looks(steps).len() > before).await;
    looks(steps)[before].clone()
}

/// What came of each look so far.
pub fn looks(steps: &Steps) -> Vec<String> {
    let log = steps.log();
    log.iter()
        .filter_map(|step| step.strip_prefix("looked "))
        .map(str::to_owned)
        .collect()
}

/// Holds the first tool of a chat's loop, which no clock limits, until it is let go.
#[derive(Clone, Default)]
pub struct HeldTool(Arc<(AtomicBool, AtomicBool)>);

impl HeldTool {
    pub fn hook(&self) -> svapna_agent::run::ToolHook {
        let held = Arc::clone(&self.0);
        Arc::new(move || {
            held.0.store(true, Ordering::SeqCst);
            let until = Instant::now() + HANG;
            while !held.1.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    }

    /// Waits until the tool runs.
    pub async fn runs(&self) {
        until("the tool runs", || self.0.0.load(Ordering::SeqCst)).await;
    }

    pub fn let_go(&self) {
        self.0.1.store(true, Ordering::SeqCst);
    }
}

/// How a daemon is started.
#[derive(Clone)]
pub struct Opts {
    /// `None` is a system without git.
    pub git: Option<PathBuf>,
    pub clock: Option<Moved>,
    pub clones: Option<PathBuf>,
    pub tool_hook: Option<svapna_agent::run::ToolHook>,
    pub write_timeout: Option<Duration>,
    pub keys: Keys,
    pub steps: Steps,
    pub tt: Tt,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            git: Some(real_git()),
            clock: None,
            clones: None,
            tool_hook: None,
            write_timeout: None,
            keys: Keys::default(),
            steps: Steps::default(),
            tt: Tt::default(),
        }
    }
}

/// A running daemon and the home it serves, which outlives it.
pub struct W {
    d: Option<D>,
    pub steps: Steps,
    pub tt: Tt,
    pub lab: Option<Lab>,
}

impl Drop for W {
    fn drop(&mut self) {
        self.steps.release_all();
    }
}

impl W {
    /// A daemon whose memory is this lab's; it may still be starting.
    pub fn starting(lab: Lab, opts: &Opts) -> Self {
        let on = opts.steps.clone();
        let repo = opts.steps.clone();
        let seams = MemorySeams {
            git: Some(opts.git.clone()),
            on_step: Some(Arc::new(move |step| on.pass(&name_of(step)))),
            repo: Seams {
                after_step: Some(Arc::new(move |step| repo.pass(&format!("repo {step:?}")))),
                write_timeout: opts.write_timeout,
            },
            dreams: svapna_dream::Seams::default(),
        };
        let clock: Arc<dyn Clock> = match &opts.clock {
            Some(clock) => Arc::new(clock.clone()),
            None => Arc::new(TokioClock::new()),
        };
        let clones = opts.clones.clone();
        let key = canary_key();
        let entry = svapna_daemon_lib::gemini_entry(&lab.home).expect("entry");
        // With no secret at all a problem has no title, so the test's own key makes this the same on every machine.
        if opts.keys.inner.get(&entry).expect("a key store").is_none() {
            let own = Secret::new(key.clone());
            opts.keys.inner.set(&entry, &own).expect("a key");
        }
        let daemon = TestDaemon::start_with_memory(
            &lab.home,
            TestParts {
                keys: Arc::new(opts.keys.clone()),
                transport: Arc::new(opts.tt.clone()),
                clock,
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: None,
                tool_hook: opts.tool_hook.clone(),
            },
            TestOptions {
                clones_root: Some(clones.unwrap_or_else(|| lab.dir.join("svwt"))),
                ..TestOptions::default()
            },
            svapna_agent::gate::GateSeams::default(),
            seams,
        )
        .expect("start the daemon");
        Self {
            d: Some(D {
                daemon,
                tt: opts.tt.clone(),
                keys: opts.keys.inner.clone(),
                home: Root::new("m4"),
                key,
            }),
            steps: opts.steps.clone(),
            tt: opts.tt.clone(),
            lab: Some(lab),
        }
    }

    /// The same, once memory's start steps have ended.
    pub async fn on(lab: Lab, opts: &Opts) -> Self {
        let w = Self::starting(lab, opts);
        let repo = w.repo();
        tokio::task::spawn_blocking(move || repo.status())
            .await
            .expect("the start steps");
        w
    }

    /// A daemon on the standard memory.
    pub async fn mv(label: &str) -> Self {
        Self::holding(label, &mv()).await
    }

    /// A daemon on this memory, which must be `ok`.
    pub async fn holding(label: &str, tree: &Files) -> Self {
        let w = Self::on(trusted(label, tree), &Opts::default()).await;
        let status = w.repo().status();
        assert_eq!(status.state, StateName::Ok, "{label}: {status:?}");
        w
    }

    pub fn lab(&self) -> &Lab {
        self.lab.as_ref().expect("a lab")
    }

    pub fn d(&self) -> &D {
        self.d.as_ref().expect("a daemon")
    }

    pub fn daemon(&self) -> &TestDaemon {
        &self.d().daemon
    }

    pub fn repo(&self) -> Arc<MemoryRepo> {
        self.daemon().memory_repo().expect("the repo")
    }

    /// A connection past its handshake.
    pub async fn client(&self) -> C {
        C::new(&self.lab().home).await
    }

    /// One of the shared harness' connections, for its chat helpers.
    pub async fn chat_client(&self) -> Client {
        self.d().ready().await
    }

    pub fn live(&self) -> String {
        let live = self.lab().hg(&["rev-parse", "refs/heads/live"]);
        live.trim().to_owned()
    }

    pub fn head(&self) -> CommitId {
        let last = self.repo().status().last;
        last.expect("an accepted commit")
    }

    /// The user's own write through the repo, counted as the daemon's methods will.
    pub fn write(&self, old: &Files, new: &Files, action: Action) -> CommitId {
        let commit = self.write_quietly(old, new, action);
        self.daemon().memory_wrote();
        commit
    }

    /// The same, before the daemon is told.
    pub fn write_quietly(&self, old: &Files, new: &Files, action: Action) -> CommitId {
        let changes = changes(old, new);
        let inputs = WriteInputs {
            refs: Some(all_present(&changes)),
            ..WriteInputs::default()
        };
        let repo = self.repo();
        repo.write(&changes, self.head(), &inputs, Actor::User, action)
            .expect("the write")
    }

    /// The commit of this dream run, and the daemon told.
    pub fn dreamt(&self, old: &Files, new: &Files, run: &RunId) -> CommitId {
        let changes = changes(old, new);
        let inputs = WriteInputs {
            refs: Some(all_present(&changes)),
            ..WriteInputs::default()
        };
        let made = self.repo().write_run(&changes, self.head(), &inputs, run);
        self.daemon().memory_wrote();
        made.expect("the run's write")
    }

    /// Someone else's commit on `live`, which the daemon hasn't looked at.
    pub fn outside(&self, old: &Files, new: &Files) -> CommitId {
        crate::fixtures::outside(self.lab(), self.head(), old, new)
    }

    /// Stops the daemon while the test goes on; its home stays here.
    pub fn stopping(&mut self) -> impl Future<Output = ()> + Send + 'static {
        let d = self.d.take().expect("a daemon");
        async move {
            let _ = d.daemon.stop().await.expect("stop");
        }
    }

    /// Stops the daemon and gives back its home.
    pub async fn stop(mut self) -> Lab {
        self.steps.release_all();
        let d = self.d.take().expect("a daemon");
        let _ = d.daemon.stop().await.expect("stop");
        self.lab.take().expect("a lab")
    }
}

/// The changes that make one tree of another.
pub fn changes(old: &Files, new: &Files) -> Vec<svapna_memory::Change> {
    let put = new
        .0
        .iter()
        .filter(|(path, bytes)| old.0.get(*path) != Some(*bytes))
        .map(|(path, bytes)| svapna_memory::Change::Put {
            path: path.clone(),
            bytes: bytes.clone(),
        });
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    put.chain(gone.map(|path| svapna_memory::Change::Remove { path: path.clone() }))
        .collect()
}

/// What a checkout that holds every code reference of these changes says (M2 CR5).
fn all_present(changes: &[Change]) -> RefResults {
    let mut results = RefResults::default();
    for change in changes {
        let Change::Put { path, bytes } = change else {
            continue;
        };
        let (Scope::Project(project), Ok(node)) = (path.scope(), NodeFile::parse(path, bytes))
        else {
            continue;
        };
        for code_ref in node.code_refs {
            results.insert(project.clone(), code_ref, RefResult::Present);
        }
    }
    results
}

fn name_of(step: MemoryStep<'_>) -> String {
    match step {
        MemoryStep::Called(method) => format!("called {method}"),
        MemoryStep::Ended(method, outcome) => format!("ended {method} {outcome}"),
        MemoryStep::Publishing => "publishing".to_owned(),
        MemoryStep::Looked(look) => format!("looked {look:?}"),
    }
}

/// Runs the named test again in a process of its own with these variables and no other secret, and says whether this is that process.
pub fn alone(test: &str, env: &[(&str, &str)]) -> bool {
    if std::env::var("M4_ALONE").is_ok_and(|name| name == test) {
        return true;
    }
    let mut run = Command::new(std::env::current_exe().expect("current exe"));
    let secrets = redaction_values(&[]);
    for (name, value) in std::env::vars_os() {
        let value = value.to_string_lossy();
        if secrets.iter().any(|(_, secret)| *secret == value) {
            run.env_remove(name);
        }
    }
    let out = run
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env("M4_ALONE", test)
        .envs(env.iter().copied())
        .output()
        .expect("run the test alone");
    let printed = String::from_utf8_lossy(&out.stdout);
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && printed.contains("1 passed"),
        "{test} alone:\n{printed}\n{errors}"
    );
    false
}

/// Everything the process logs from here on, one string a line.
#[derive(Clone, Default)]
pub struct Logged(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Logged {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Logged {
    /// Only for a test that runs alone: the subscriber is the whole process's.
    pub fn start() -> Self {
        let logged = Self::default();
        let to = logged.clone();
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || to.clone())
            .init();
        logged
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("log")).into_owned()
    }

    pub fn lines(&self, having: &str) -> Vec<String> {
        let text = self.text();
        let lines = text.lines().filter(|line| line.contains(having));
        lines.map(str::to_owned).collect()
    }
}
