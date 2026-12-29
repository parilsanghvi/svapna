//! A daemon on a lab's memory with one folder a project, and a hook before each of its reads of memory that a test can hold.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::auto::AutoSeams;
use svapna_agent::cancel::CancelToken;
use svapna_agent::memory::{LentReader, MemoryRead, OpenedMemory, ReadHook, open_task};
use svapna_daemon_lib::provider::{GeminiOptions, KeyStore, MemoryKeyStore, TokioClock};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{AutoSetup, MemorySeams, ResumeGate};
use svapna_memory::{
    Action, Actor, CommitId, MemoryReader, MemoryRepo, RepoState, Scope, Seams, StateName,
    WriteInputs,
};
use svapna_store::ProjectId;

use crate::build::Files;
use crate::c::C;
use crate::fix::{HEADING, between, record, trusted, unrecorded};
use crate::h::{Change, Lab, put, real_git};
use crate::h3::{Fj, FjSeam};
use crate::h24::long;
use crate::nodes::{PA, PB};
use crate::support::{Client, D, NoJitter, Req, Root, Tt, canary_key};

pub const HANG: Duration = Duration::from_secs(60);
/// The project of the folder `pn`, which memory holds nothing of.
pub const PN: &str = "e5f6a7b8-2c3d-4e5f-8a9b-0c1d2e3f4a5b";

type Act = Box<dyn Fn() + Send>;

#[derive(Default)]
struct StepState {
    log: Vec<String>,
    held: Vec<String>,
    waiting: Vec<String>,
    acts: HashMap<String, Act>,
}

/// Every step taken, in order, and those that wait for the test.
#[derive(Clone, Default)]
pub struct Steps(Arc<(Mutex<StepState>, Condvar)>);

impl Steps {
    pub fn pass(&self, name: &str) {
        let (state, moved) = &*self.0;
        let mut state = state.lock().expect("steps");
        state.log.push(name.to_owned());
        if let Some(act) = state.acts.remove(name) {
            act();
        }
        state.waiting.push(name.to_owned());
        let until = Instant::now() + HANG;
        while state.held.iter().any(|held| held == name) && Instant::now() < until {
            let wait = Duration::from_millis(50);
            state = moved.wait_timeout(state, wait).expect("steps").0;
        }
        let at = state.waiting.iter().position(|waiting| waiting == name);
        state.waiting.remove(at.expect("this wait"));
    }

    /// Every later step of this name waits.
    pub fn hold(&self, name: &str) {
        self.0.0.lock().expect("steps").held.push(name.to_owned());
    }

    pub fn release(&self) {
        let held = self.0.0.lock().expect("steps").held.clone();
        for name in held {
            self.release_one(&name);
        }
    }

    /// Steps of this name go on, and others still wait.
    pub fn release_one(&self, name: &str) {
        self.0
            .0
            .lock()
            .expect("steps")
            .held
            .retain(|held| held != name);
        self.0.1.notify_all();
    }

    /// Does this just before the next step of this name goes on.
    pub fn before(&self, name: &str, act: impl Fn() + Send + 'static) {
        let mut state = self.0.0.lock().expect("steps");
        state.acts.insert(name.to_owned(), Box::new(act));
    }

    pub fn log(&self) -> Vec<String> {
        self.0.0.lock().expect("steps").log.clone()
    }

    /// The steps since the last call.
    pub fn taken(&self) -> Vec<String> {
        std::mem::take(&mut self.0.0.lock().expect("steps").log)
    }

    pub fn count(&self, name: &str) -> usize {
        self.log().iter().filter(|step| *step == name).count()
    }

    /// Waits until a step of this name is held.
    pub async fn held(&self, name: &str) {
        until(name, || {
            let state = self.0.0.lock().expect("steps");
            let is_held = state.held.iter().any(|held| held == name);
            is_held && state.waiting.iter().any(|waiting| waiting == name)
        })
        .await;
    }

    pub fn hook(&self) -> ReadHook {
        let steps = self.clone();
        Arc::new(move |read| steps.pass(&name_of(read)))
    }
}

/// `check`, or a node as `user/root` or `PA/0d4vh8tr`.
fn name_of(read: MemoryRead<'_>) -> String {
    match read {
        MemoryRead::Check => "check".to_owned(),
        MemoryRead::Tree => "tree".to_owned(),
        MemoryRead::Node(Scope::User, id) => format!("user/{id}"),
        MemoryRead::Node(Scope::Project(project), id) => {
            let known = [(PA, "PA"), (PB, "PB"), (PN, "PN")];
            let known = known.iter().find(|(full, _)| *full == project.to_string());
            format!("{}/{id}", known.expect("a known project").1)
        }
    }
}

/// Waits for something a daemon's thread does.
pub async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + HANG;
    while !done() {
        assert!(Instant::now() < until, "waited 60 seconds for {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// How a daemon is started.
#[derive(Clone)]
pub struct Opts {
    pub config: String,
    /// `None` is a system without git.
    pub git: Option<PathBuf>,
    pub gate: Option<ResumeGate>,
    /// Memory's own steps, as `repo ReaderStopped`.
    pub repo_steps: Steps,
    /// Auto's judge.
    pub auto: Option<Arc<Fj>>,
    /// Dream state's own steps.
    pub dreams: svapna_dream::Seams,
    /// The keychain, in place of the lab's own.
    pub key_store: Option<Arc<dyn KeyStore>>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            config: String::new(),
            git: Some(real_git()),
            gate: None,
            repo_steps: Steps::default(),
            auto: None,
            dreams: svapna_dream::Seams::default(),
            key_store: None,
        }
    }
}

fn auto_with(judge: &Arc<Fj>) -> AutoSetup {
    AutoSetup {
        elevated: Some(false),
        elevation_reads: None,
        notice_version: None,
        availability: None,
        judge: Some(Arc::new(FjSeam(Arc::clone(judge)))),
        seams: AutoSeams::default(),
    }
}

/// The config that gives the section this budget.
pub fn budget(tokens: u64) -> String {
    format!("[context.budget_tokens]\nroot_profile = {tokens}\n")
}

/// Daemon options with this budget for the section.
pub fn with_budget(tokens: u64) -> Opts {
    Opts {
        config: budget(tokens),
        ..Opts::default()
    }
}

/// A running daemon, the home it serves and the folders its chats are in.
pub struct W {
    d: Option<D>,
    pub steps: Steps,
    pub repo_steps: Steps,
    pub tt: Tt,
    keys: MemoryKeyStore,
    lab: Option<Lab>,
    folders: Option<Root>,
}

impl Drop for W {
    fn drop(&mut self) {
        self.steps.release();
        self.repo_steps.release();
    }
}

/// What is left of a stopped daemon.
pub struct Stopped {
    pub lab: Lab,
    folders: Root,
    pub tt: Tt,
    keys: MemoryKeyStore,
}

fn record_project(home: &Path, project: &str, folder: &Path) {
    let record = json!({
        "v": 1,
        "projectId": project,
        "rootCommits": [],
        "lastKnownPath": folder.display().to_string(),
        "createdAt": "2026-12-18T09:00:00Z",
    });
    let file = home.join("projects").join(format!("{project}.json"));
    put(&file, record.to_string());
}

impl Stopped {
    /// A daemon on the same home, with the same transport and keys; it may still be starting.
    pub fn start(self, opts: &Opts) -> W {
        let Self {
            lab,
            folders,
            tt,
            keys,
        } = self;
        put(&lab.home.join("config.toml"), &opts.config);
        let steps = Steps::default();
        let repo_steps = opts.repo_steps.clone();
        let on = repo_steps.clone();
        let seams = MemorySeams {
            git: Some(opts.git.clone()),
            on_step: None,
            repo: Seams {
                after_step: Some(Arc::new(move |step| on.pass(&format!("repo {step:?}")))),
                write_timeout: None,
            },
            dreams: opts.dreams.clone(),
        };
        let own_keys: Arc<dyn KeyStore> = Arc::new(keys.clone());
        let daemon = TestDaemon::start_with_memory(
            &lab.home,
            TestParts {
                keys: opts.key_store.clone().unwrap_or(own_keys),
                transport: Arc::new(tt.clone()),
                clock: Arc::new(TokioClock::new()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: opts.gate.clone(),
                tool_hook: None,
            },
            TestOptions {
                clones_root: Some(folders.path.join("svwt")),
                auto: opts.auto.as_ref().map(auto_with),
                ..TestOptions::default()
            },
            svapna_agent::gate::GateSeams::default(),
            seams,
        )
        .expect("start the daemon");
        daemon.on_memory_read(steps.hook());
        W {
            d: Some(D {
                daemon,
                tt: tt.clone(),
                keys: keys.clone(),
                home: Root::new("m3-unused"),
                key: canary_key(),
            }),
            steps,
            repo_steps,
            tt,
            keys,
            lab: Some(lab),
            folders: Some(folders),
        }
    }

    /// The same, once memory's start steps have ended.
    pub async fn on(self, opts: &Opts) -> W {
        let w = self.start(opts);
        w.ready().await;
        w
    }
}

impl W {
    /// Everything a daemon on this lab needs, with the projects' folders recorded.
    pub fn stopped(lab: Lab) -> Stopped {
        let folders = Root::new("m3");
        for (folder, project) in [("pa", PA), ("pb", PB), ("pn", PN)] {
            let dir = folders.path.join(folder);
            put(&dir.join("a.txt"), "one\n");
            record_project(&lab.home, project, &long(&dir));
        }
        std::fs::create_dir_all(folders.path.join("svwt")).expect("the clones' folder");
        Stopped {
            lab,
            folders,
            tt: Tt::default(),
            keys: MemoryKeyStore::new(),
        }
    }

    pub async fn on(lab: Lab, opts: &Opts) -> Self {
        Self::stopped(lab).on(opts).await
    }

    /// A daemon on this memory, which must be `ok`.
    pub async fn holding(label: &str, tree: &Files, opts: &Opts) -> Self {
        let w = Self::on(trusted(label, tree), opts).await;
        let status = w.repo().status();
        assert_eq!(status.state, StateName::Ok, "{label}: {status:?}");
        w
    }

    /// Waits for memory's start steps.
    pub async fn ready(&self) {
        let repo = self.repo();
        let status = tokio::task::spawn_blocking(move || repo.status());
        status.await.expect("the start steps");
    }

    pub fn d(&self) -> &D {
        self.d.as_ref().expect("a daemon")
    }

    pub fn lab(&self) -> &Lab {
        self.lab.as_ref().expect("a lab")
    }

    pub fn repo(&self) -> Arc<MemoryRepo> {
        self.d().daemon.memory_repo().expect("the repo")
    }

    /// The trusted commit.
    pub fn head(&self) -> CommitId {
        self.repo().status().last.expect("an accepted commit")
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        long(&self.folders.as_ref().expect("folders").path.join(name))
    }

    /// EDIT: svapna's own write.
    pub fn edit(&self, old: &Files, new: &Files) -> CommitId {
        let changes: Vec<svapna_memory::Change> = between(old, new)
            .into_iter()
            .map(|change| match change {
                Change::Put(path, bytes) => svapna_memory::Change::Put {
                    path: crate::nodes::path(&path),
                    bytes,
                },
                Change::Remove(path) => svapna_memory::Change::Remove {
                    path: crate::nodes::path(&path),
                },
                Change::Entry(..) => unreachable!("no fixture change of this kind"),
            })
            .collect();
        self.repo()
            .write(
                &changes,
                self.head(),
                &WriteInputs::default(),
                Actor::User,
                Action::Edit,
            )
            .expect("the write")
    }

    /// A connection that also stored the key.
    pub async fn client(&self) -> Client {
        self.d().ready().await
    }

    /// A connection whose requests can overlap; the key must be stored already.
    pub async fn c(&self) -> C {
        C::new(&self.lab().home).await
    }

    /// A new chat in one of the folders, whose project must be the one recorded for it.
    pub async fn chat(&self, c: &mut Client, folder: &str) -> String {
        let (chat, project) = crate::h24::new_chat(c, &self.folder(folder)).await;
        let want = [("pa", PA), ("pb", PB), ("pn", PN)];
        let want = want.iter().find(|(name, _)| *name == folder);
        assert_eq!(Some(project.as_str()), want.map(|(_, id)| *id));
        chat
    }

    /// The open records of the chat's tasks.
    pub fn starts(&self, chat: &str) -> Vec<Value> {
        let mut all = self.d().tasks(chat);
        all.retain(|record| record.get("type").is_none());
        all
    }

    /// SM of the chat's newest task.
    #[track_caller]
    pub fn sm(&self, chat: &str) -> Value {
        self.starts(chat).last().expect("a task")["memory"].clone()
    }

    /// One message whose run ends by itself; its request.
    pub async fn run(&self, c: &mut Client, chat: &str) -> Req {
        let before = self.tt.model_requests().len();
        self.tt.push(crate::support::cut_off("ok"));
        let events = self.d().run(c, chat, "hi").await;
        let last = &events.last().expect("events").1;
        assert_eq!(last["state"], "waiting", "{last}");
        let requests = self.tt.model_requests();
        assert_eq!(requests.len(), before + 1);
        requests[before].clone()
    }

    /// One message whose task finishes; its request.
    pub async fn task(&self, c: &mut Client, chat: &str) -> Req {
        let before = self.tt.model_requests().len();
        self.tt.push(fin("done"));
        let events = self.d().run(c, chat, "do it").await;
        let states: Vec<&Value> = events
            .iter()
            .filter(|(_, e)| e["type"] == "taskState")
            .map(|(_, e)| &e["state"])
            .collect();
        assert_eq!(states.last(), Some(&&json!("finished")), "{events:?}");
        self.tt.model_requests()[before].clone()
    }

    /// Waits until nothing runs.
    pub async fn quiet(&self) {
        until("the runs to end", || self.d().daemon.running_tasks() == 0).await;
    }

    /// Ends the daemon as Quit does.
    pub async fn stop(mut self) -> Stopped {
        self.steps.release();
        self.repo_steps.release();
        let d = self.d.take().expect("a daemon");
        let _ = d.daemon.stop().await.expect("stop");
        Stopped {
            lab: self.lab.take().expect("a lab"),
            folders: self.folders.take().expect("folders"),
            tt: self.tt.clone(),
            keys: self.keys.clone(),
        }
    }

    pub async fn restart(self, opts: &Opts) -> Self {
        self.stop().await.on(opts).await
    }

    /// A copy of the home as it is now, as after a crash at this moment; what still runs here can't reach it.
    pub fn cut_off(&self) -> Stopped {
        let image = crate::h24::crash_image(self.d(), "m3");
        let mut lab = Lab::empty("image");
        lab.mem = self.lab().mem.clone();
        std::fs::remove_dir_all(&lab.home).expect("an empty home");
        copy(&image.path, &lab.home);
        let folders = Root::new("m3-image");
        for name in ["pa", "pb", "pn"] {
            put(&folders.path.join(name).join("a.txt"), "one\n");
        }
        std::fs::create_dir_all(folders.path.join("svwt")).expect("the clones' folder");
        Stopped {
            lab,
            folders,
            tt: Tt::default(),
            keys: self.keys.clone(),
        }
    }

    /// The same, with a daemon started on it.
    pub async fn crashed(&self, opts: &Opts) -> Self {
        self.cut_off().on(opts).await
    }
}

pub fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in std::fs::read_dir(from).expect("list").flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            std::fs::copy(&path, &to).expect("copy");
        }
    }
}

/// A turn that calls only `finish_task`.
pub fn fin(summary: &str) -> crate::support::Reply {
    crate::h24::one("finish_task", &json!({ "summary": summary }))
}

/// `system.md` as sent with no section, read from the file by the test.
pub fn prompt() -> String {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../agent/prompts/system.md");
    let source = std::fs::read_to_string(file).expect("system.md");
    let (_, rest) = source.split_once('\n').expect("a version line");
    rest.trim_end().to_owned()
}

/// SYS.
#[track_caller]
pub fn sys(req: &Req) -> String {
    let parts = &req.body["systemInstruction"]["parts"];
    assert_eq!(parts.as_array().map(Vec::len), Some(1), "{parts}");
    parts[0]["text"].as_str().expect("text").to_owned()
}

/// SLOT without its heading, when it is the only section.
#[track_caller]
pub fn slot(req: &Req) -> Option<String> {
    let sys = sys(req);
    let rest = sys.strip_prefix(&prompt()).expect("the prompt comes first");
    (!rest.is_empty()).then(|| {
        let body = rest.strip_prefix(HEADING);
        body.unwrap_or_else(|| panic!("not the section: {rest}"))
            .to_owned()
    })
}

pub fn not_ready() -> Value {
    json!({
        "state": "notReady", "shown": { "user": [], "project": [] },
        "cut": false, "offered": false,
    })
}

pub fn unavailable(reason: &str) -> Value {
    json!({
        "state": "unavailable", "reason": reason,
        "shown": { "user": [], "project": [] }, "cut": false, "offered": false,
    })
}

/// SM with these entries at this commit.
pub fn shown(state: &str, commit: CommitId, user: &[&str], project: &[&str], cut: bool) -> Value {
    json!({
        "state": state, "commit": commit.to_string(),
        "shown": { "user": user, "project": project }, "cut": cut, "offered": true,
    })
}

/// The same for a commit without any memory the task can see.
pub fn nothing_stored(commit: CommitId) -> Value {
    let mut start = shown("ok", commit, &[], &[], false);
    start["offered"] = json!(false);
    start
}

/// A reader of a lab's memory that takes every tree, asked as a task open asks it.
pub struct U {
    pub lab: Lab,
    pub reader: Arc<MemoryReader>,
    pub steps: Steps,
}

impl U {
    pub fn on(lab: Lab, state: RepoState) -> Self {
        let memory = lab.memory_on(state, real_git());
        Self {
            reader: Arc::new(memory.reader),
            steps: Steps::default(),
            lab,
        }
    }

    pub fn of(label: &str, tree: &Files) -> Self {
        let lab = unrecorded(label, tree);
        let live = lab.mem.commit;
        Self::on(lab, RepoState::Ok { live })
    }

    /// The same reader's home at another trusted commit.
    pub fn at(self, live: CommitId) -> Self {
        put(&self.lab.live_file(), format!("{live}\n"));
        record(&self.lab, live);
        Self::on(self.lab, RepoState::Ok { live })
    }

    pub fn lent(&self) -> LentReader {
        LentReader {
            reader: Arc::clone(&self.reader),
            held: Box::new(()),
            before_read: Some(self.steps.hook()),
            hidden: BTreeSet::new(),
        }
    }

    pub async fn open(&self, project: &str, budget: u64) -> OpenedMemory {
        let project = ProjectId::parse(project).expect("a project id");
        open_task(Some(self.lent()), project, budget, &CancelToken::new()).await
    }
}

/// Runs the named test again in a process of its own, and says whether this is that process.
pub fn alone(test: &str) -> bool {
    if std::env::var("M3_ALONE").is_ok_and(|name| name == test) {
        return true;
    }
    let out = Command::new(std::env::current_exe().expect("current exe"))
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env("M3_ALONE", test)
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

/// Everything the process logs from here on.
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
