//! DD: a daemon that dreams on a fake PC, with one window's connection A, and what a test does to it.

use std::collections::BTreeSet;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{
    GeminiOptions, KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, Transport, keychain::SERVICE,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{
    DreamChoice, DreamSeams, MemorySeams, ModelSeams, ResumeGate, StepsMaker, gemini_entry,
};
use svapna_dream::DreamState;
use svapna_memory::{CommitId, MemoryRepo};
use svapna_protocol::Secret;
use svapna_store::layout::meter_dir;
use svapna_winsys::power::PowerNotice;
use tokio::sync::Semaphore;

use crate::c::C;
use crate::fc::{FakePc, Fc};
use crate::h::{Lab, put, real_git};
use crate::lab::{Home, MARK, Seam, day};
use crate::script::{End, Script};
use crate::support::{D, NoJitter, Reply, Root, Step, canary_key, cut_off, gate};
use crate::tf::Tf;

pub const HANG: Duration = Duration::from_secs(60);
pub const N21: &str = "2026-12-21";
pub const N22: &str = "2026-12-22";
pub const CAP: u64 = 150_000;
/// The most a night of the trial may use.
pub const TRIAL_CAP: u64 = 80_000;

/// What the count of exits is set to when a daemon that called `exit` may go on.
const LET_GO: usize = 100;

/// The yes of a week ago.
pub const YES: &str =
    "enabled = true\nagreed = [\"gemini\"]\nagreed_at = \"2026-12-15T09:00:00Z\"\n";

/// The two models of a dream, both of the provider the yes names.
pub const MODELS: &str =
    "[models]\ndream = \"gemini-helium\"\ndreamSkeptic = \"gemini-4-hydrogen\"\n";

/// A config whose `[dreams]` holds these lines.
pub fn config(dreams: &str) -> String {
    format!("{MODELS}\n[dreams]\n{dreams}")
}

/// Waits for something a daemon's thread does by itself.
pub async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        let waited = start.elapsed();
        assert!(waited < HANG, "waited 60 seconds for {what}");
        if waited < Duration::from_millis(3) {
            tokio::task::yield_now().await;
        } else {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
}

/// Tells the provider of a model's id.
pub type ProviderOf = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// How a daemon is started.
#[expect(clippy::struct_excessive_bools, reason = "each is a choice of its own")]
#[derive(Clone)]
pub struct How {
    /// `config.toml`; none leaves the file as it is.
    pub config: Option<String>,
    /// None is the shipped constant.
    pub switched_on: Option<bool>,
    pub resume: Option<ResumeGate>,
    /// Whether to wait until the dream's thread listens.
    pub waits: bool,
    /// Whether the steps are svapna's own in place of the script's.
    pub real_steps: bool,
    /// The key the user stores; a new one when none is given.
    pub key: Option<String>,
    /// Whether the user stores no key, and has the ones from before.
    pub keyless: bool,
    /// Whether the keychain gives an error while a dream runs.
    pub locked: Arc<AtomicBool>,
    /// The entry of each look into the keychain, such as `claude-` and the home's hash.
    pub reads: Arc<Mutex<Vec<String>>>,
    /// The provider of a model; none is the only one there is.
    pub provider_of: Option<ProviderOf>,
    /// Other steps than the script's.
    pub steps: Option<StepsMaker>,
    /// Memory's git in place of the real one.
    pub git: Option<PathBuf>,
    /// The key of the trial's dreams, when there is a trial.
    pub trial: Option<String>,
    /// Whether the trial and its key are left to the variables, which only a process of the test's own may ask for.
    pub by_variables: bool,
    /// Claude's side of the network, and the key the user stores for it.
    pub claude: Option<(Arc<dyn Transport>, String)>,
    /// What this build lets Claude's models do; none is as shipped.
    pub models: Option<ModelSeams>,
}

impl Default for How {
    fn default() -> Self {
        Self {
            config: Some(config(YES)),
            switched_on: Some(true),
            resume: None,
            waits: true,
            real_steps: false,
            key: None,
            keyless: false,
            locked: Arc::default(),
            reads: Arc::default(),
            provider_of: None,
            steps: None,
            git: None,
            trial: None,
            by_variables: false,
            claude: None,
            models: None,
        }
    }
}

/// The defaults with these lines in `[dreams]`.
pub fn with(dreams: &str) -> How {
    How {
        config: Some(config(dreams)),
        ..How::default()
    }
}

/// The yes of a week ago, and svapna may keep the PC awake.
pub fn awake() -> How {
    with(&format!("{YES}keep_awake = true\n"))
}

/// The same config as before.
pub fn again() -> How {
    How {
        config: None,
        ..How::default()
    }
}

/// A keychain the test can lock.
struct Keys {
    inner: MemoryKeyStore,
    locked: Arc<AtomicBool>,
    reads: Arc<Mutex<Vec<String>>>,
    names: Names,
}

/// Every name a key was ever stored under.
type Names = Arc<Mutex<BTreeSet<String>>>;

impl KeyStore for Keys {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        let mut reads = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        reads.push(entry.user.clone());
        drop(reads);
        if self.locked.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unavailable);
        }
        self.inner.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unavailable);
        }
        let mut names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        names.insert(entry.user.clone());
        drop(names);
        self.inner.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.inner.delete(entry)
    }
}

/// A PC on which svapna isn't running.
pub struct Off {
    pub home: Home,
    pub fc: Fc,
    pub pc: FakePc,
    pub tf: Tf,
    pub script: Script,
    pub seam: Seam,
    folders: Arc<Root>,
    keys: MemoryKeyStore,
    key_names: Names,
}

pub struct Dd {
    d: Option<D>,
    off: Option<Off>,
    pub fc: Fc,
    pub pc: FakePc,
    pub tf: Tf,
    pub script: Script,
    pub seam: Seam,
    pub exits: Arc<AtomicUsize>,
    pub a: C,
    /// The key of the trial's dreams, when there is a trial.
    trial: Option<String>,
    /// How long the dream's thread may be at work with no timer set; real steps ask git.
    works: Duration,
}

/// A task that streams until the test ends it.
pub struct Task {
    pub chat: String,
    open: Arc<Semaphore>,
}

impl Off {
    /// A trusted memory and no dream state, at this local time in December.
    pub fn new(label: &str, now: &str) -> Self {
        Self::on(Home::new(label), now)
    }

    pub fn on(home: Home, now: &str) -> Self {
        let fc = Fc::new(now);
        let folders = Root::new("d6");
        put(&folders.path.join("pa").join("a.txt"), "one\n");
        std::fs::create_dir_all(folders.path.join("svwt")).expect("the clones' folder");
        let keys = MemoryKeyStore::new();
        Self {
            pc: FakePc::new(&fc),
            tf: Tf::new(&fc),
            script: Script::short(&fc),
            seam: Seam::new(&home.lab.home),
            folders: Arc::new(folders),
            home,
            fc,
            keys,
            key_names: Names::default(),
        }
    }

    /// A folder of the user's.
    pub fn folder(&self, name: &str) -> PathBuf {
        let folder = self.folders.path.join(name);
        std::fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    pub fn config_file(&self) -> PathBuf {
        self.home.lab.home.join("config.toml")
    }

    /// The home that a trial's nights work on.
    pub fn copy(&self) -> PathBuf {
        self.home.lab.home.join("dream-trial")
    }

    /// A tool server's key is stored under its home's hash, so a copy of this home gets its own.
    fn keys_of_tools_for(&self, copy: &Path) {
        let start = |home: &Path| {
            let gemini = gemini_entry(home).expect("the home's hash").user;
            gemini.replacen("gemini-", "mcp-", 1) + "-"
        };
        let (from, to) = (start(&self.home.lab.home), start(copy));
        let mut names = self
            .key_names
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let own: Vec<String> = names
            .iter()
            .filter(|name| name.starts_with(&from))
            .cloned()
            .collect();
        for name in own {
            let copy = name.replacen(&from, &to, 1);
            let key = self.keys.get(&KeyEntry::new(SERVICE, &name));
            if let Some(key) = key.expect("a read") {
                let stored = self.keys.set(&KeyEntry::new(SERVICE, &copy), &key);
                stored.expect("a write");
                names.insert(copy);
            }
        }
    }

    pub fn try_start(&self, how: &How, exits: &Arc<AtomicUsize>) -> std::io::Result<TestDaemon> {
        let script = self.script.clone();
        let steps: StepsMaker = how
            .steps
            .clone()
            .unwrap_or_else(|| Arc::new(move || script.steps()));
        let exits = Arc::clone(exits);
        let trial = if how.by_variables {
            DreamSeams::from_environment(|name| std::env::var_os(name))
        } else {
            DreamSeams {
                trial: how.trial.is_some(),
                trial_key: how.trial.clone().map(Secret::new),
                ..DreamSeams::default()
            }
        };
        let seams = DreamSeams {
            switched_on: how.switched_on,
            wall: Some(Arc::new(self.fc.clone())),
            pc: Some(Arc::new(self.pc.clone())),
            steps: (!how.real_steps).then_some(steps),
            provider_of: how.provider_of.clone(),
            exit: Some(Arc::new(move || {
                exits.fetch_add(1, Ordering::SeqCst);
                let since = Instant::now();
                tokio::task::block_in_place(|| {
                    while exits.load(Ordering::SeqCst) < LET_GO && since.elapsed() < HANG {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                });
            })),
            ..trial
        };
        let memory = MemorySeams {
            git: Some(Some(how.git.clone().unwrap_or_else(real_git))),
            on_step: None,
            repo: self.seam.memory(),
            dreams: self.seam.dreams(),
        };
        TestDaemon::start_with_dreams(
            &self.home.lab.home,
            TestParts {
                keys: Arc::new(Keys {
                    inner: self.keys.clone(),
                    locked: Arc::clone(&how.locked),
                    reads: Arc::clone(&how.reads),
                    names: Arc::clone(&self.key_names),
                }),
                transport: Arc::new(self.tf.clone()),
                clock: Arc::new(self.fc.clone()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions {
                    input_tpm: ["gemini-helium", "gemini-4-hydrogen"]
                        .map(|model| (model.to_owned(), 9_000_000))
                        .into(),
                },
                resume_gate: how.resume.clone(),
                tool_hook: None,
            },
            TestOptions {
                clones_root: Some(self.folders.path.join("svwt")),
                claude: how.claude.clone().map(|(claude, _)| claude),
                models: how.models,
                ..TestOptions::default()
            },
            svapna_agent::gate::GateSeams::default(),
            memory,
            seams,
        )
    }

    pub async fn start(self, how: &How) -> Dd {
        if let Some(config) = &how.config {
            put(&self.config_file(), config);
        }
        let exits = Arc::default();
        let daemon = self.try_start(how, &exits).expect("start the daemon");
        self.with(daemon, exits, how).await
    }

    async fn with(self, daemon: TestDaemon, exits: Arc<AtomicUsize>, how: &How) -> Dd {
        let mut a = C::new(&self.home.lab.home).await;
        let key = how.key.clone().unwrap_or_else(canary_key);
        if !how.keyless {
            let set = json!({ "provider": "gemini", "key": key });
            let r = a.call("provider.setKey", set).await;
            assert_eq!(r["result"], json!({}), "{r}");
        }
        if let Some((_, key)) = &how.claude {
            let set = json!({ "provider": "claude", "key": key });
            let r = a.call("provider.setKey", set).await;
            assert_eq!(r["result"], json!({}), "{r}");
        }
        if let Some(repo) = daemon.memory_repo() {
            let _ = self.script.memory.set(Arc::downgrade(&repo));
        }
        if how.trial.is_some() && how.switched_on != Some(true) {
            let _ = self.script.copy.set(self.copy());
        }
        let d = D {
            daemon,
            tt: self.tf.tt.clone(),
            keys: self.keys.clone(),
            home: Root::new("d6-unused"),
            key,
        };
        let dd = Dd {
            d: Some(d),
            fc: self.fc.clone(),
            pc: self.pc.clone(),
            tf: self.tf.clone(),
            script: self.script.clone(),
            seam: self.seam.clone(),
            off: Some(self),
            exits,
            a,
            trial: how.trial.clone().filter(|_| how.switched_on != Some(true)),
            works: Duration::from_millis(if how.real_steps { 10_000 } else { 200 }),
        };
        if how.waits {
            let is_on = how.switched_on == Some(true) || how.trial.is_some();
            until("the dream's thread", || !is_on || dd.pc.listens()).await;
            dd.memory_ready().await;
            dd.settle().await;
        }
        dd
    }

    /// Each run's `meta.json`, oldest first; an applied one says so in `ended`.
    pub fn runs(&self) -> Vec<Value> {
        runs(&self.home.lab.home)
    }

    /// SPENT, as dream state itself reads it.
    pub fn spent(&self, night: &str) -> u64 {
        let open = self.home.lab.open();
        let memory: Arc<MemoryRepo> = Arc::new(open.repo);
        let _ = memory.status();
        let clock = Arc::new(self.fc.clone());
        let state = DreamState::open(self.home.lab.home.clone(), clock, memory);
        state.budget(&day(night), CAP).expect("a budget").spent()
    }
}

pub fn runs(home: &Path) -> Vec<Value> {
    let folder = home.join("dreams").join("runs");
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut all: Vec<Value> = entries
        .flatten()
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path().join("meta.json")).ok()?;
            let mut meta: Value = serde_json::from_str(&text).expect("a meta");
            if entry.path().join("applied").exists() {
                assert!(meta["ended"].is_null(), "{meta}");
                meta["ended"] = json!({ "why": "applied" });
            }
            Some(meta)
        })
        .collect();
    all.sort_by_key(|meta| meta["startedAt"].to_string());
    all
}

/// A status as `running read 27000`; a time of the next try comes last.
pub fn brief(status: &Value) -> String {
    let word = |name: &str| status[name].as_str().map(|word| format!(" {word}"));
    let state = status["state"].as_str().expect("a state");
    let (why, step) = (word("why"), word("step"));
    let next = word("next").unwrap_or_default();
    let tokens = &status["tokens"];
    let said = [why, step].into_iter().flatten().collect::<String>();
    format!("{state}{said} {tokens}{next}")
}

/// Every status a connection was told of, in order.
pub fn told(c: &C) -> Vec<String> {
    let lines = c.got().into_iter();
    lines
        .filter(|line| line["method"] == "dream.status")
        .map(|line| brief(&line["params"]))
        .collect()
}

impl Dd {
    pub async fn new(label: &str, now: &str) -> Self {
        Self::with(label, now, &How::default()).await
    }

    pub async fn with(label: &str, now: &str, how: &How) -> Self {
        Off::new(label, now).start(how).await
    }

    /// The run of N21 is done; it is Mon 21 Dec, 22:31.
    pub async fn n21_done(label: &str, how: &How) -> Self {
        let dd = Self::with(label, "21 22:20", how).await;
        dd.script.nothing();
        dd.to("21 22:31").await;
        assert_eq!(dd.script.built(), 1, "last night's run");
        dd.script.calls(&["r1"], &["g1"], &[["a1", "s1", "v1"]]);
        dd.script.ends(End::Note);
        dd
    }

    pub fn d(&self) -> &D {
        self.d.as_ref().expect("a daemon")
    }

    pub fn off(&self) -> &Off {
        self.off.as_ref().expect("the PC")
    }

    pub fn lab(&self) -> &Lab {
        &self.off().home.lab
    }

    pub fn home(&self) -> &Path {
        &self.lab().home
    }

    pub async fn memory_ready(&self) {
        if let Some(repo) = self.d().daemon.memory_repo() {
            let status = tokio::task::spawn_blocking(move || repo.status());
            status.await.expect("memory's start");
        }
    }

    /// A second connection.
    pub async fn c(&self) -> C {
        C::new(self.home()).await
    }

    /// Lets the dream's thread do all it can at this moment.
    pub async fn settle(&self) {
        let (mut same, mut last) = (0, None);
        let start = Instant::now();
        while same < 2 {
            if !self.pc.listens() {
                tokio::time::sleep(Duration::from_millis(40)).await;
                return;
            }
            assert!(start.elapsed() < HANG, "the dream's thread never settles");
            let looks = self.pc.looks();
            self.pc.tell(PowerNotice::Source);
            until("a look at the facts", || {
                self.pc.looks() > looks || !self.pc.listens()
            })
            .await;
            self.wait_for_nap(Duration::from_millis(30)).await;
            let mark = (self.fc.naps(), self.tf.all().len(), self.script.log());
            let is_same = self.fc.next() != Some(Duration::ZERO) && last.as_ref() == Some(&mark);
            same = if is_same { same + 1 } else { 0 };
            last = Some(mark);
        }
        self.wait_for_nap(self.works).await;
    }

    async fn wait_for_nap(&self, at_most: Duration) {
        let start = Instant::now();
        while self.fc.next().is_none() && start.elapsed() < at_most {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// Lets time go by to this moment, and the dream's thread act at each of its timers on the way.
    pub async fn to(&self, when: &str) {
        let target = crate::fc::at(when);
        self.settle().await;
        loop {
            let left = target.duration_since(self.fc.wall()).unwrap_or_default();
            match self.fc.next() {
                Some(next) if next <= left => self.fc.advance(next),
                _ => {
                    self.fc.advance(left);
                    self.settle().await;
                    return;
                }
            }
            self.settle().await;
        }
    }

    pub async fn status(&mut self) -> String {
        let r = self.a.call("dream.status", json!({})).await;
        brief(&r["result"])
    }

    /// `dream.now`: `started`, or why not.
    pub async fn now(&mut self) -> String {
        let r = self.a.call("dream.now", json!({})).await;
        said(&r)
    }

    /// The user says yes or no, and that is what TF holds each later request against.
    #[track_caller]
    pub fn yes(&self) {
        self.tf.allow(true);
        let yes = DreamChoice::Yes(vec!["gemini".to_owned()]);
        self.d().daemon.choose(&yes).expect("a yes");
    }

    #[track_caller]
    pub fn no(&self) {
        self.d().daemon.choose(&DreamChoice::No).expect("a no");
        self.tf.allow(false);
    }

    #[track_caller]
    pub fn keep_awake(&self, on: bool) {
        let choice = DreamChoice::KeepAwake(on);
        self.d().daemon.choose(&choice).expect("a choice");
    }

    /// A new chat with a message whose answer streams until [`Dd::end`].
    pub async fn task(&mut self) -> Task {
        let chat = self.chat().await;
        self.stream(chat).await
    }

    pub async fn stream(&mut self, chat: String) -> Task {
        let open = gate();
        let held = cut_off("ok").with_step(0, Step::Gate(Arc::clone(&open)));
        self.send(&chat, held).await;
        Task { chat, open }
    }

    /// Sends a message answered like this, and waits until the model was asked.
    pub async fn send(&mut self, chat: &str, reply: Reply) {
        let before = self.tf.tt.model_requests().len();
        self.tf.tt.push(reply);
        let id = self.a.say(chat, "go").await;
        let r = self.a.answer(id).await;
        assert!(r.get("result").is_some(), "{r}");
        until("the task's request", || {
            self.tf.tt.model_requests().len() > before
        })
        .await;
    }

    pub async fn chat(&mut self) -> String {
        self.chat_in("pa").await
    }

    /// A chat whose folder is a git checkout, so that it may run commands.
    pub async fn git_chat(&mut self) -> String {
        let folder = self.off().folders.path.join("pg");
        put(&folder.join("a.txt"), "one\n");
        for args in [
            &["init", "-q"][..],
            &["add", "-A"],
            &["commit", "-q", "-m", "c1"],
        ] {
            crate::fixture::git(&folder, args);
        }
        self.chat_in("pg").await
    }

    async fn chat_in(&mut self, name: &str) -> String {
        let folder = crate::h24::long(&self.off().folders.path.join(name));
        let folder = json!({ "folder": folder.display().to_string() });
        let r = self.a.call("chat.create", folder).await;
        let chat = r["result"]["chatId"].as_str();
        chat.unwrap_or_else(|| panic!("{r}")).to_owned()
    }

    /// The task's answer ends, and it waits for its user.
    pub async fn end(&self, task: Task) {
        let before = self.running();
        task.open.add_permits(1);
        until("the task's end", || self.running() < before).await;
        tokio::time::sleep(Duration::from_millis(30)).await;
    }

    pub fn running(&self) -> u32 {
        self.d().daemon.running_tasks()
    }

    async fn memory_is(&mut self, state: &str) {
        let r = self.a.call("memory.getStatus", json!({})).await;
        assert_eq!(r["result"]["state"], state, "{r}");
    }

    /// Another program writes to memory, and svapna notices it.
    pub async fn memory_held(&mut self) -> CommitId {
        let live = self.lab().moved();
        self.memory_is("held").await;
        live
    }

    /// The user accepts it.
    pub async fn accept(&mut self, live: CommitId) {
        let last = self.d().daemon.memory_repo().expect("memory").status().last;
        let last = last.expect("a trusted commit").to_string();
        let live = json!({ "kind": "at", "commit": live.to_string() });
        let shown = json!({ "live": live, "last": last });
        let r = self.a.call("memory.acknowledge", shown).await;
        assert_eq!(r["result"]["state"], "ok", "{r}");
    }

    pub fn runs(&self) -> Vec<Value> {
        runs(self.home())
    }

    /// YES, CAP, ONE and, while svapna may not keep the PC awake, AWAKE.
    #[track_caller]
    pub fn check(&self) {
        self.tf
            .check(if self.trial.is_some() { TRIAL_CAP } else { CAP });
        let file = |name: &str| std::fs::read_to_string(self.home().join(name));
        let own = file("dream-trial.toml").unwrap_or_default();
        let config = file("config.toml").unwrap_or_default() + &own;
        if let Some(key) = &self.trial {
            let all = self.tf.all();
            assert!(all.iter().all(|seen| seen.api == *key), "KEYS: a dream's");
            let tasks = self.tf.tt.requests();
            assert!(
                tasks.iter().all(|asked| asked.key != *key),
                "KEYS: a task's"
            );
        }
        if !config.contains("keep_awake = true") {
            assert_eq!(self.pc.log(), [""; 0], "PW");
        }
        for (_, bytes) in crate::support::all_files(&meter_dir(self.home())) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            assert!(!text.contains(MARK), "the meter: {text}");
        }
        let told = self.a.got().into_iter();
        let mut told = told.filter(|line| line["method"] == "dream.status");
        assert!(!told.any(|line| line.to_string().contains(MARK)));
    }

    /// `daemon.shutdown`; gives when it was asked.
    pub async fn shut(&mut self, reason: &str) -> Instant {
        let newer = json!({ "semver": "999.0.0", "buildId": "x" });
        let params = json!({ "reason": reason, "clientVersion": newer });
        let asked = Instant::now();
        let r = self.a.call("daemon.shutdown", params).await;
        assert!(r.get("result").is_some(), "{reason}: {r}");
        asked
    }

    pub fn is_running(&self) -> bool {
        self.d().daemon.is_running()
    }

    /// Ends the daemon as Quit does; what a case leaves is checked.
    pub async fn stop(self) -> Off {
        self.check();
        self.drop_daemon().await
    }

    pub async fn drop_daemon(mut self) -> Off {
        self.script.release();
        self.exits.store(LET_GO, Ordering::SeqCst);
        let d = self.d.take().expect("a daemon");
        let _ = d.daemon.stop().await.expect("stop");
        let mut off = self.off.take().expect("the PC");
        off.script = off.script.elsewhere();
        off.seam = Seam::new(&off.home.lab.home);
        off
    }

    /// The daemon ends and starts again.
    pub async fn restart(self, how: &How) -> Self {
        self.stop().await.start(how).await
    }

    /// The home as it is at this moment, for a daemon that comes after a crash; this one's later work can't reach it.
    pub fn image(&self) -> Off {
        let off = self.off();
        let mut lab = Lab::empty("d6-image");
        lab.mem = off.home.lab.mem.clone();
        std::fs::remove_dir_all(&lab.home).expect("an empty home");
        copy(self.home(), &lab.home);
        let _ = std::fs::remove_dir_all(lab.home.join("daemon"));
        off.keys_of_tools_for(&lab.home);
        let home = Home::of(lab);
        Off {
            seam: Seam::new(&home.lab.home),
            home,
            fc: off.fc.clone(),
            pc: off.pc.clone(),
            tf: off.tf.clone(),
            script: off.script.elsewhere(),
            folders: Arc::clone(&off.folders),
            keys: off.keys.clone(),
            key_names: Arc::clone(&off.key_names),
        }
    }

    /// The daemon is killed.
    pub async fn killed(self) -> Off {
        let image = self.image();
        self.check();
        self.drop_daemon().await;
        image
    }
}

/// `started`, or why not.
pub fn said(r: &Value) -> String {
    let result = &r["result"];
    if result["started"] == true {
        assert!(result.get("why").is_none(), "{r}");
        return "started".to_owned();
    }
    let why = result["why"].as_str();
    why.unwrap_or_else(|| panic!("no reason: {r}")).to_owned()
}

/// Keeps everyone else from reading or replacing this file.
pub fn lock(path: &Path) -> std::fs::File {
    let mut open = std::fs::OpenOptions::new();
    open.read(true).share_mode(0);
    open.open(path).expect("the file")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a folder").flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            let _ = std::fs::copy(&path, &to);
        }
    }
}
