//! The O3 harness: a world with a gate's config, the fake checks, the gate's seams, readers for its records, and the assertions every case shares (NC, ONE, NOPERM, CALLS).

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::auto::{AutoSeams, EngineCall, IoCounts};
use svapna_agent::gate::{CompletionInput, GateBook, GateSeams};
use svapna_daemon_lib::AutoSetup;
use svapna_daemon_lib::provider::{
    GeminiOptions, KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, TokioClock,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_protocol::{Escalation, ProjectCheck, ProjectConfig, Secret};

pub use crate::h3::{Fj, FjSeam, allow_l, ask, block, writable};
pub use crate::h25::*;

/// What every fake check's command holds and no record, event or log line may (NC).
pub const CANARY: &str = "CANARY-";
/// P1.5 S2's result of a call the user stopped.
pub const STOPPED: &str = "interrupted by the user";
/// O0-P 3b's result while the project's settings wait for the user.
pub const HELD: &str = "Task not finished: the project's settings need the user's attention in svapna, so its checks wait. The task is still open; call finish_task again once the user says it is sorted.";
/// O0-P 3b's result of a run a restart cut off.
pub const CUT_OFF: &str = "interrupted by a restart while the checks ran; the task is still open";
/// O0-P 3b's result of a run that Mark done cancelled.
pub const CANCELLED: &str = "The user stopped the checks and marked the task done.";
/// O0-P 3b's note of Let it try again.
pub const RETRY: &str = "[svapna harness note, not from the user] The user chose to let you try again after the last failed finish_task. Fix the cause, then call finish_task again.";
/// O0-P 3b's note that asks for a plan.
pub const PLAN: &str = "[svapna harness note, not from the user] finish_task has failed more times than this project allows, so svapna will ask the user what to do. Don't call any tool. Write a short plan for the user: what fails, what you think causes it, and what you would change next.";

static NEXT: AtomicU32 = AtomicU32::new(1);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A check whose command ends in a canary comment; `.` and 10 minutes.
pub fn ck(name: &str, command: &str) -> ProjectCheck {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    ProjectCheck {
        name: name.to_owned(),
        command: format!("{command} # {CANARY}{n}"),
        folder: ".".to_owned(),
        timeout_minutes: 10,
    }
}

pub fn in_folder(mut check: ProjectCheck, folder: &str) -> ProjectCheck {
    folder.clone_into(&mut check.folder);
    check
}

pub fn pass(name: &str) -> ProjectCheck {
    ck(name, "echo PASS-OUT")
}

pub fn fail(name: &str) -> ProjectCheck {
    ck(name, "echo FAIL-OUT; exit 1")
}

pub fn ex(name: &str, code: i32) -> ProjectCheck {
    ck(name, &format!("exit {code}"))
}

/// CFG(test, constraint) with the defaults for what's left out.
pub fn cfg(test: Vec<ProjectCheck>, constraint: Vec<ProjectCheck>) -> ProjectConfig {
    ProjectConfig {
        test,
        constraint,
        ..ProjectConfig::default()
    }
}

/// `config` with `gateRetries = retries`.
pub fn allowing(retries: i64, config: ProjectConfig) -> ProjectConfig {
    ProjectConfig {
        gate_retries: retries,
        ..config
    }
}

/// `config` with `escalation = showPlan`.
pub fn planned(config: ProjectConfig) -> ProjectConfig {
    ProjectConfig {
        escalation: Escalation::ShowPlan,
        ..config
    }
}

/// What layer 5's hook was given (H1).
#[derive(Debug, Clone)]
pub struct Judged {
    pub tree: String,
    pub start: Option<String>,
    pub guarded: bool,
    pub layers: Value,
}

type AtT1 = Box<dyn FnMut() + Send>;

/// The gate's seams, kept across restarts: what layer 5 was given, an action right after T1, and the live book.
#[derive(Clone, Default)]
pub struct Seams {
    judged: Arc<Mutex<Vec<Judged>>>,
    at_t1: Arc<Mutex<Option<AtT1>>>,
    book: Arc<Mutex<Option<GateBook>>>,
}

impl Seams {
    fn gate(&self) -> GateSeams {
        let (judged, at_t1) = (Arc::clone(&self.judged), Arc::clone(&self.at_t1));
        GateSeams {
            live_book: Some(Arc::clone(&self.book)),
            completion_input: Some(Arc::new(move |i: &CompletionInput<'_>| {
                lock(&judged).push(Judged {
                    tree: i.tree.to_owned(),
                    start: i.start_commit.map(str::to_owned),
                    guarded: i.guard.is_some(),
                    layers: serde_json::to_value(i.layers).expect("layers"),
                });
                if let Some(f) = lock(&at_t1).as_mut() {
                    f();
                }
            })),
        }
    }

    pub fn judged(&self) -> Vec<Judged> {
        lock(&self.judged).clone()
    }

    /// Runs `f` on every run right after T1 and the guard; `None` takes it off.
    pub fn after_t1(&self, f: Option<AtT1>) {
        *lock(&self.at_t1) = f;
    }

    pub fn book(&self) -> Option<GateBook> {
        lock(&self.book).clone()
    }

    fn forget(&self) {
        *lock(&self.book) = None;
    }
}

/// Auto's test inputs, kept across restarts: the fake judge, elevation, availability, the notice version, the engine's calls and faults, and the files opened for scripts.
#[derive(Clone)]
pub struct Auto {
    pub fj: Arc<Fj>,
    pub elevated: bool,
    pub available: Option<svapna_protocol::AutoAvailability>,
    pub notice: Option<u32>,
    pub fault: Arc<Mutex<Option<String>>>,
    pub io: Arc<IoCounts>,
    engine: Arc<Mutex<Vec<EngineCall>>>,
}

impl Auto {
    fn new() -> Self {
        Self {
            fj: Fj::new(),
            elevated: false,
            available: None,
            notice: None,
            fault: Arc::default(),
            io: Arc::default(),
            engine: Arc::default(),
        }
    }

    fn setup(&self) -> AutoSetup {
        let (engine, fault) = (Arc::clone(&self.engine), Arc::clone(&self.fault));
        AutoSetup {
            elevated: Some(self.elevated),
            elevation_reads: None,
            notice_version: self.notice,
            availability: self.available,
            judge: Some(Arc::new(FjSeam(Arc::clone(&self.fj)))),
            seams: AutoSeams {
                engine_log: Some(Arc::new(move |e| lock(&engine).push(e))),
                engine_fault: Some(Arc::new(move |action| {
                    let svapna_policy::Action::Shell { command, .. } = action else {
                        return false;
                    };
                    lock(&fault).as_ref() == Some(command)
                })),
                io: Some(Arc::clone(&self.io)),
                ..AutoSeams::default()
            },
        }
    }

    /// Makes the engine fail on `command`, or on nothing.
    pub fn fail_on(&self, command: Option<&str>) {
        *lock(&self.fault) = command.map(str::to_owned);
    }

    pub fn opened(&self) -> u64 {
        self.io.opens.load(Ordering::SeqCst)
    }

    /// The engine calls on shell commands since the last time, as (mode, with the scripts predicate).
    pub fn take_shell_calls(&self) -> Vec<(svapna_policy::Mode, bool)> {
        std::mem::take(&mut *lock(&self.engine))
            .into_iter()
            .filter(|e| e.verdict.shell.is_some())
            .map(|e| (e.mode, e.known_run))
            .collect()
    }
}

/// SEAM-KEYS: the daemon's key store, whose next reads can be made to fail, and whose next one can run an action first.
#[derive(Clone)]
pub struct Keys {
    inner: MemoryKeyStore,
    failing: Arc<AtomicUsize>,
    pub before: Arc<Mutex<Option<OnRead>>>,
}

pub type OnRead = Box<dyn FnOnce() + Send>;

impl Keys {
    fn new() -> Self {
        Self {
            inner: MemoryKeyStore::new(),
            failing: Arc::default(),
            before: Arc::default(),
        }
    }

    pub fn fail_next(&self, reads: usize) {
        self.failing.store(reads, Ordering::SeqCst);
    }
}

impl KeyStore for Keys {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        let before = lock(&self.before).take();
        if let Some(f) = before {
            f();
        }
        let failed = self
            .failing
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
        if failed.is_ok() {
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

/// A world, a daemon with the gate's seams, and MK, the folder outside every clone where checks leave marks.
pub struct G {
    pub w: World,
    pub d: D,
    pub marks: PathBuf,
    pub seams: Seams,
    pub keys: Keys,
    pub opts: Opts,
    pub auto: Auto,
}

/// A chat on R with its clone.
pub struct Chat {
    pub id: String,
    pub project: String,
    pub clone: PathBuf,
}

#[expect(
    clippy::too_many_arguments,
    reason = "a daemon's parts, kept apart across restarts"
)]
fn boot(
    w: &World,
    home: Root,
    tt: Tt,
    keys: &Keys,
    key: String,
    opts: &Opts,
    seams: &Seams,
    auto: &Auto,
) -> D {
    if let Some(text) = &opts.config {
        std::fs::write(home.path.join("config.toml"), text).expect("config");
    }
    let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
    keys.set(&entry, &Secret::new(key.clone())).expect("key");
    let daemon = TestDaemon::start_with_gate(
        &home.path,
        TestParts {
            keys: Arc::new(keys.clone()),
            transport: Arc::new(tt.clone()),
            clock: opts
                .clock
                .clone()
                .unwrap_or_else(|| Arc::new(TokioClock::new())),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
            resume_gate: None,
            tool_hook: None,
        },
        TestOptions {
            clones_root: Some(w.svwt.clone()),
            shell: opts.shell.clone(),
            auto: Some(auto.setup()),
            ..TestOptions::default()
        },
        seams.gate(),
    )
    .expect("start the daemon");
    D {
        daemon,
        tt,
        keys: keys.inner.clone(),
        home,
        key,
    }
}

impl G {
    pub fn new(label: &str) -> Self {
        Self::with(label, Opts::default())
    }

    pub fn with(label: &str, opts: Opts) -> Self {
        diagnostics();
        let w = world(&format!("o3-{label}"));
        let marks = w.base.join("marks");
        std::fs::create_dir_all(&marks).expect("marks");
        let (seams, keys, auto) = (Seams::default(), Keys::new(), Auto::new());
        let home = Root::new(&format!("o3-{label}-home"));
        let d = boot(
            &w,
            home,
            Tt::default(),
            &keys,
            canary_key(),
            &opts,
            &seams,
            &auto,
        );
        Self {
            w,
            d,
            marks,
            seams,
            keys,
            opts,
            auto,
        }
    }

    /// Stops the daemon, lets `cut` change its home as a crash would have left it, and starts another on it; ready means its repair is done (P1.5 W7).
    pub async fn restart(self, cut: impl FnOnce(&Path)) -> Self {
        let Self {
            w,
            d,
            marks,
            seams,
            keys,
            opts,
            auto,
        } = self;
        let D {
            daemon,
            tt,
            home,
            key,
            ..
        } = d;
        let _ = daemon.stop().await.expect("stop");
        cut(&home.path);
        seams.forget();
        let d = boot(&w, home, tt, &keys, key, &opts, &seams, &auto);
        let _ = d.client().await;
        Self {
            w,
            d,
            marks,
            seams,
            keys,
            opts,
            auto,
        }
    }

    /// Kills the daemon where it is: its home as it is on disk now, every process of its agent job gone, and another daemon on that home.
    pub async fn crash(self, label: &str) -> Self {
        let image = crash_image(&self.d, label);
        let Self {
            w,
            d,
            marks,
            seams,
            keys,
            opts,
            auto,
        } = self;
        let D {
            daemon,
            tt,
            home,
            key,
            ..
        } = d;
        let _ = daemon.stop().await.expect("stop");
        drop(home);
        seams.forget();
        let d = boot(&w, image, tt, &keys, key, &opts, &seams, &auto);
        let _ = d.client().await;
        Self {
            w,
            d,
            marks,
            seams,
            keys,
            opts,
            auto,
        }
    }

    pub async fn chat(&self, c: &mut Client) -> Chat {
        let (id, project, clone) = clone_chat(&self.d, c, &self.w).await;
        Chat { id, project, clone }
    }

    /// Runs one message to its end, every prompt allowed once.
    pub async fn go(&self, c: &mut Client, chat: &Chat) -> Vec<(u64, Value)> {
        run_with(&self.d, c, &chat.id, always("allowOnce")).await
    }

    /// TASK: `src/a.txt`'s `a2` becomes `A2`, then `finish_task`, and `after` if the run goes on.
    pub async fn task(
        &self,
        c: &mut Client,
        chat: &Chat,
        after: impl IntoIterator<Item = Reply>,
    ) -> Vec<(u64, Value)> {
        self.d
            .tt
            .push_all([calls(&[ed("src/a.txt", "a2", "A2")]), fin("did a")]);
        self.d.tt.push_all(after);
        self.go(c, chat).await
    }

    /// Starts `message` without waiting for its end.
    pub async fn begin(&self, c: &mut Client, chat: &Chat, replies: Vec<Reply>) {
        self.d.tt.push_all(replies);
        let r = self.d.send(c, &chat.id, "go").await;
        assert!(r.get("result").is_some(), "chat.send: {r}");
    }

    /// The rest of a run begun with [`G::begin`], every prompt allowed once.
    pub async fn rest(&self, c: &mut Client, chat: &Chat) -> Vec<(u64, Value)> {
        self.d
            .collect_answering(c, &chat.id, always("allowOnce"))
            .await
    }

    /// Sets `config`, with room for ten failed runs, and lets the open task call `finish_task` again in a new message, which ends with the failure's answer or the close.
    pub async fn retry(
        &self,
        c: &mut Client,
        chat: &Chat,
        config: &ProjectConfig,
        fails: bool,
    ) -> Vec<(u64, Value)> {
        let config = ProjectConfig {
            gate_retries: 10,
            ..config.clone()
        };
        self.set(c, chat, &config).await;
        self.d.tt.push(fin("again"));
        if fails {
            self.d.tt.push(say("it failed"));
        }
        let ev = self.go(c, chat).await;
        assert_eq!(self.d.tt.remaining(), 0, "unused replies: {ev:#?}");
        ev
    }

    /// Sets the chat's mode, the project's Auto notice acknowledged first.
    pub async fn mode(&self, c: &mut Client, chat: &Chat, mode: &str) {
        if mode == "auto" {
            let r = c
                .call(
                    "autoNotice.acknowledge",
                    json!({
                        "projectId": chat.project,
                        "version": svapna_protocol::AUTO_NOTICE_VERSION,
                    }),
                )
                .await;
            assert!(r.get("result").is_some(), "autoNotice.acknowledge: {r}");
        }
        let r = c
            .call("chat.setMode", json!({ "chatId": chat.id, "mode": mode }))
            .await;
        assert!(r.get("result").is_some(), "chat.setMode: {r}");
    }

    pub fn mark(&self, name: &str) -> PathBuf {
        self.marks.join(name)
    }

    pub fn marked(&self, name: &str) -> bool {
        self.mark(name).exists()
    }

    pub fn marked_text(&self, name: &str) -> String {
        std::fs::read_to_string(self.mark(name)).unwrap_or_default()
    }

    /// MK's file `name` as the check's shell writes it.
    pub fn at(&self, name: &str) -> String {
        format!("'{}'", posix(&self.marks.join(name)))
    }

    /// `mk(x)`: leaves the mark `name` and a line in `order`.
    pub fn mk(&self, name: &str) -> ProjectCheck {
        ck(
            name,
            &format!(
                "touch {}; echo {name} >> {}",
                self.at(name),
                self.at("order")
            ),
        )
    }

    /// `wait(x)`: says it started, then runs until [`G::release`].
    pub fn wait(&self, name: &str) -> ProjectCheck {
        ck(name, &self.waiting(name))
    }

    pub fn waiting(&self, name: &str) -> String {
        format!(
            "echo $$ >> {}; until [ -e {} ]; do sleep 0.05; done",
            self.at(&format!("{name}.started")),
            self.at(&format!("{name}.go"))
        )
    }

    pub fn release(&self, name: &str) {
        std::fs::write(self.mark(&format!("{name}.go")), "").expect("go");
    }

    /// Waits for the check `name` to run, answering the run's prompts until then.
    pub async fn started(&self, c: &mut Client, chat: &Chat, name: &str) -> Vec<(u64, Value)> {
        self.started_at(c, chat, &format!("{name}.started")).await
    }

    /// Waits for the mark `name`, answering the run's prompts until then.
    pub async fn started_at(&self, c: &mut Client, chat: &Chat, name: &str) -> Vec<(u64, Value)> {
        let mut seen = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(60);
        while !self.marked(name) {
            assert!(Instant::now() < deadline, "{name} never ran: {seen:#?}");
            let Some(n) = c.chat_event(&chat.id, Duration::from_millis(100)).await else {
                continue;
            };
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                let r = answer(c, &chat.id, &e, "allowOnce").await;
                assert!(r.get("result").is_some(), "permission.answer: {r}");
            }
            seen.push((n["seq"].as_u64().expect("seq"), e));
        }
        seen
    }

    /// `projectConfig.set` with the file's current hash, which must succeed.
    pub async fn set(&self, c: &mut Client, chat: &Chat, config: &ProjectConfig) {
        let r = c
            .call(
                "projectConfig.set",
                json!({
                    "projectId": chat.project,
                    "baseHash": self.config_hash(chat),
                    "config": config,
                }),
            )
            .await;
        assert!(r.get("result").is_some(), "projectConfig.set: {r}");
    }

    pub fn config_file(&self, chat: &Chat) -> PathBuf {
        let name = format!("{}.config.toml", chat.project);
        self.d.home().join("projects").join(name)
    }

    /// O1 H1's hash of the config on disk, `null` with no file.
    pub fn config_hash(&self, chat: &Chat) -> Value {
        std::fs::read(self.config_file(chat))
            .map_or(Value::Null, |b| json!(svapna_agent::rules::sha256_hex(&b)))
    }

    /// `projectConfig.acknowledge` with the file's current hash, which must succeed.
    pub async fn acknowledge(&self, c: &mut Client, chat: &Chat) {
        let r = c
            .call(
                "projectConfig.acknowledge",
                json!({ "projectId": chat.project, "hash": self.config_hash(chat) }),
            )
            .await;
        assert!(r.get("result").is_some(), "projectConfig.acknowledge: {r}");
    }

    /// The chat's last gate card.
    pub fn card(&self, chat: &Chat) -> Value {
        recs(&self.d, &chat.id, "gateCard")
            .pop()
            .unwrap_or_else(|| panic!("no card: {:#?}", self.d.messages(&chat.id)))
    }

    /// The card's answers as stored, oldest first.
    pub fn card_answers(&self, chat: &Chat) -> Vec<(String, String)> {
        recs(&self.d, &chat.id, "gateCardAnswered")
            .iter()
            .map(|r| (word(&r["cardId"]), word(&r["answer"])))
            .collect()
    }

    /// Runs `message` with replies that call `finish_task` with each of `summaries`, then `after` if the run goes on.
    pub async fn calls_finish(
        &self,
        c: &mut Client,
        chat: &Chat,
        summaries: &[&str],
        after: Option<&str>,
    ) -> Vec<(u64, Value)> {
        self.d.tt.push_all(summaries.iter().map(|s| fin(s)));
        self.d.tt.push_all(after.map(say));
        let ev = self.go(c, chat).await;
        assert_eq!(self.d.tt.remaining(), 0, "unused replies: {ev:#?}");
        ev
    }

    /// TASK under `config` with `gateRetries = 0`, whose first failed run stores a card.
    pub async fn to_card(
        &self,
        c: &mut Client,
        chat: &Chat,
        config: ProjectConfig,
    ) -> Vec<(u64, Value)> {
        self.set(c, chat, &allowing(0, config)).await;
        let ev = self.task(c, chat, []).await;
        assert_eq!(end_state(&ev)["state"], "waiting", "{ev:#?}");
        self.d.wait_idle(&chat.id).await;
        ev
    }

    /// `gate.answer` for the card `card`.
    pub async fn answer_once(
        &self,
        c: &mut Client,
        chat: &Chat,
        card: &str,
        answer: &str,
    ) -> Value {
        c.call(
            "gate.answer",
            json!({ "chatId": chat.id, "cardId": card, "answer": answer }),
        )
        .await
    }

    /// `gate.answer` for the chat's last card, sent again while the run that stored it still lets go of the chat.
    pub async fn answer_card(&self, c: &mut Client, chat: &Chat, answer: &str) -> Value {
        let card = word(&self.card(chat)["cardId"]);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let r = self.answer_once(c, chat, &card, answer).await;
            if reason(&r) != Some("chatBusy") || Instant::now() > deadline {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Let it try again on the chat's last card, then its run to the end, scripted with `replies`.
    pub async fn try_again(
        &self,
        c: &mut Client,
        chat: &Chat,
        replies: Vec<Reply>,
    ) -> Vec<(u64, Value)> {
        self.d.tt.push_all(replies);
        let r = self.answer_card(c, chat, "tryAgain").await;
        assert_eq!(r["result"], json!({}), "{r}");
        let ev = self.rest(c, chat).await;
        assert_eq!(self.d.tt.remaining(), 0, "unused replies: {ev:#?}");
        ev
    }

    /// The events already sent for the chat and not yet read.
    pub async fn drain(&self, c: &mut Client, chat: &Chat) -> Vec<(u64, Value)> {
        let last = self
            .d
            .messages(&chat.id)
            .last()
            .map_or(0, |r| r["seq"].as_u64().expect("seq"));
        let mut out: Vec<(u64, Value)> = Vec::new();
        while out.last().is_none_or(|(seq, _)| *seq < last) {
            let n = c.chat_event(&chat.id, Duration::from_secs(10)).await;
            let n = n.unwrap_or_else(|| panic!("no event {last} after {out:#?}"));
            out.push((n["seq"].as_u64().expect("seq"), n["event"].clone()));
        }
        out
    }

    /// Waits for P2.8's record of the closed task, which a stopped daemon in this process could still write into the next one's files.
    pub async fn settled(&self, chat: &Chat) {
        eventually("brought back or held", || {
            self.d.messages(&chat.id).iter().any(is_bring_back)
        })
        .await;
    }

    /// `chat.cancel`, which must succeed.
    pub async fn stop(&self, c: &mut Client, chat: &Chat) {
        let r = c.call("chat.cancel", json!({ "chatId": chat.id })).await;
        assert!(r.get("result").is_some(), "chat.cancel: {r}");
    }

    /// Everything the chat has on disk: its messages and its tasks.
    pub fn records(&self, chat: &Chat) -> (Vec<Value>, Vec<Value>) {
        (self.d.messages(&chat.id), self.d.tasks(&chat.id))
    }

    /// The gate's records of the chat, in order.
    pub fn gates(&self, chat: &Chat) -> Vec<Value> {
        self.d
            .messages(&chat.id)
            .into_iter()
            .filter(|r| r["type"].as_str().is_some_and(|t| t.starts_with("gate")))
            .collect()
    }

    pub fn finished(&self, chat: &Chat) -> Vec<Value> {
        recs(&self.d, &chat.id, "gateFinished")
    }

    /// The `gateCheck` log records, in order (C10).
    pub fn logged(&self, chat: &Chat) -> Vec<Value> {
        self.d
            .log(&chat.id)
            .into_iter()
            .filter(|r| r["type"] == "gateCheck")
            .collect()
    }

    /// `(name, outcome)` of each [`G::logged`].
    pub fn outcomes(&self, chat: &Chat) -> Vec<(String, String)> {
        self.logged(chat)
            .iter()
            .map(|r| (word(&r["name"]), word(&r["outcome"])))
            .collect()
    }

    /// The outcome and model text of each `finish_task` result.
    pub fn answers(&self, chat: &Chat) -> Vec<(String, String)> {
        results_of(&self.d, &chat.id)
            .into_iter()
            .filter(|(name, _, _)| name == "finish_task")
            .map(|(_, outcome, text)| (outcome, text))
            .collect()
    }

    /// The last `finished` mirror's `gate`.
    pub fn mirror(&self, chat: &Chat) -> Value {
        trecs(&self.d, &chat.id, "finished")
            .pop()
            .expect("a finished record")["gate"]
            .clone()
    }

    #[track_caller]
    pub fn task_finished(&self, chat: &Chat) -> Value {
        recs(&self.d, &chat.id, "taskFinished")
            .pop()
            .unwrap_or_else(|| panic!("no taskFinished: {}", self.last_of(chat)))
    }

    /// The chat's last records and checks and the daemon's lines that name it, for a failure's message.
    pub fn last_of(&self, chat: &Chat) -> String {
        let last = |all: Vec<Value>, n: usize| {
            let skip = all.len().saturating_sub(n);
            all[skip..]
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let named = diagnosed(chat);
        format!(
            "chat {}\nrecords:\n{}\nchecks:\n{}\ndaemon:\n{}",
            chat.id,
            last(self.d.messages(&chat.id), 12),
            last(self.logged(chat), 2),
            named[named.len().saturating_sub(20)..].join("\n")
        )
    }

    /// The chat's task id, from its first open record.
    pub fn task_id(&self, chat: &Chat) -> String {
        word(&trecs(&self.d, &chat.id, "").pop().expect("a task")["taskId"])
    }

    /// The assertions every case shares over a chat's records, and over the events one client got.
    #[track_caller]
    pub fn audit(&self, chat: &Chat, events: &[(u64, Value)]) {
        self.sound(chat, events);
        no_prompt(&self.d.messages(&chat.id), &self.d.log(&chat.id));
        self.no_command(chat);
    }

    /// As [`G::audit`] for a chat whose checks may ask (U2, U3): each gate prompt has its form, and only its summary shows the command.
    #[track_caller]
    pub fn audit_asked(&self, chat: &Chat, events: &[(u64, Value)]) {
        self.sound(chat, events);
        gate_prompts(&self.d.messages(&chat.id), &self.d.log(&chat.id));
        self.no_command(chat);
    }

    #[track_caller]
    fn sound(&self, chat: &Chat, events: &[(u64, Value)]) {
        let records = self.d.messages(&chat.id);
        for (i, r) in records.iter().enumerate() {
            assert_eq!(
                r["seq"],
                json!(i + 1),
                "a seq gap: {:#?}",
                records
                    .iter()
                    .map(|r| format!("{} {}", r["seq"], r["type"]))
                    .collect::<Vec<_>>()
            );
        }
        for (seq, e) in events {
            let at = usize::try_from(*seq).expect("seq") - 1;
            assert_eq!(&as_event(&records[at]), e, "record {seq} and its event");
        }
        one_end(&records);
        for (i, r) in self.d.tt.model_requests().iter().enumerate() {
            pairing(&r.body).unwrap_or_else(|e| panic!("CALLS: request {i}: {e}\n{}", r.body));
        }
        sweep(self.d.still_home(), &self.d.key, &self.d.tt.requests());
    }

    /// NC: no record or log line holds a check's command, but for a gate prompt's summary.
    #[track_caller]
    pub fn no_command(&self, chat: &Chat) {
        let mut files: Vec<PathBuf> = ["messages.jsonl", "tasks.jsonl", "log.jsonl"]
            .iter()
            .map(|f| self.d.chat_dir(&chat.id).join(f))
            .collect();
        files.push(diagnostics().clone());
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let held = text.lines().find(|l| {
                l.contains(CANARY)
                    && serde_json::from_str::<Value>(l).map_or(true, |mut r| {
                        if r["gateCheck"].is_object() {
                            r["summary"].take();
                        }
                        r.to_string().contains(CANARY)
                    })
            });
            assert_eq!(held, None, "NC: {}", file.display());
        }
    }
}

/// ONE: each `gateStarted` has one `gateFinished` after it, and a task's runs count from 1 with no gap.
#[track_caller]
fn one_end(records: &[Value]) {
    let mut runs: BTreeMap<String, Vec<(u64, bool)>> = BTreeMap::new();
    for r in records {
        let run = r["run"].as_u64().unwrap_or_default();
        let task = runs.entry(word(&r["taskId"])).or_default();
        if r["type"] == "gateStarted" {
            assert!(task.iter().all(|(_, ended)| *ended), "ONE: {r}");
            assert_eq!(run, task.len() as u64 + 1, "ONE: run numbers: {r}");
            task.push((run, false));
        } else if r["type"] == "gateFinished" {
            let last = task.last_mut().expect("ONE: a gateStarted first");
            assert_eq!(*last, (run, false), "ONE: {r}");
            last.1 = true;
        }
    }
    let open = runs.values().flatten().find(|(_, ended)| !ended);
    assert_eq!(open, None, "ONE: a run with no end: {records:#?}");
}

fn finishes(records: &[Value]) -> Vec<&Value> {
    records
        .iter()
        .filter(|r| r["type"] == "toolCall" && r["name"] == "finish_task")
        .map(|r| &r["callId"])
        .collect()
}

/// NOPERM: no check asked, got a permission verdict, a `started` marker or a judge's verdict.
#[track_caller]
fn no_prompt(records: &[Value], log: &[Value]) {
    gate_prompts(records, log);
    for r in records {
        assert_ne!(r["type"], "autoVerdict", "NOPERM: {r}");
        assert_eq!(r.get("gateCheck"), None, "NOPERM: {r}");
    }
}

/// NOPERM with U2 and U3: every prompt of a `finish_task` call is a gate prompt with its form and its own ask id; no check got a permission verdict, a `started` marker or a judge's verdict.
#[track_caller]
fn gate_prompts(records: &[Value], log: &[Value]) {
    let finishes = finishes(records);
    let mut asks = Vec::new();
    for r in records {
        let ours = finishes.contains(&&r["callId"]);
        if r["type"] == "permissionAsked" {
            assert_eq!(ours, r["gateCheck"].is_object(), "NOPERM: {r}");
            assert!(!asks.contains(&&r["askId"]), "U7: {r}");
            asks.push(&r["askId"]);
            if ours {
                assert_eq!(r["tool"], "run_shell", "U2: {r}");
                assert_eq!(r["offers"], json!(["allowOnce", "deny"]), "U2: {r}");
                assert!(r["alwaysAllow"].is_null(), "U2: {r}");
            }
        }
        assert!(r["type"] != "autoVerdict" || !ours, "U6: {r}");
    }
    for r in log {
        if matches!(r["type"].as_str(), Some("permission" | "started")) {
            assert!(!finishes.contains(&&r["callId"]), "NOPERM: {r}");
        }
    }
}

pub fn word(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// `v` with the values no case can know made fixed, each checked for its form first: durations 0, times `T`.
#[track_caller]
pub fn fixed(v: &Value) -> Value {
    let mut v = v.clone();
    fix(&mut v);
    v
}

#[track_caller]
fn fix(v: &mut Value) {
    match v {
        Value::Array(items) => items.iter_mut().for_each(fix),
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                match key.as_str() {
                    "durationMs" => {
                        assert!(item.is_u64(), "durationMs: {item}");
                        *item = json!(0);
                    }
                    "startedAt" | "at" | "storedAt" => {
                        let time = word(item);
                        assert!(time.ends_with('Z') && time.contains('T'), "{key}: {time}");
                        *item = json!("T");
                    }
                    _ => fix(item),
                }
            }
        }
        _ => {}
    }
}

/// A `GateCheck` with no duration, as [`fixed`] leaves it.
pub fn check_end(name: &str, result: &str, code: Option<i32>) -> Value {
    let mut v = json!({ "name": name, "result": result, "durationMs": 0 });
    if let Some(code) = code {
        v["exitCode"] = json!(code);
    }
    v
}

pub fn layer(layer: &str, state: &str, checks: &[Value]) -> Value {
    json!({ "layer": layer, "state": state, "checks": checks })
}

/// Runs the test `name` (its full path) again in a child copy of this binary with `set` added to its environment; panics unless it passed.
pub fn in_child(name: &str, set: &[(&str, String)]) {
    let mut cmd = std::process::Command::new(std::env::current_exe().expect("current exe"));
    cmd.args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .stdin(std::process::Stdio::null());
    for (key, value) in set {
        cmd.env(key, value);
    }
    let out = cmd.output().expect("child test");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && text.contains("1 passed"),
        "child run of {name} failed:\n{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const CHILD: &str = "SVAPNA_O3_CHILD";

/// Whether this process is a child copy started by [`in_child`].
pub fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// For each process id it reads: `gone`, `unread`, or its start time, its name and whether it has exited.
const LOOK: &str = r#"while ($null -ne ($id = [Console]::In.ReadLine())) {
  try { $p = [Diagnostics.Process]::GetProcessById([int]$id) } catch [ArgumentException] { 'gone'; continue }
  try { "$($p.StartTime.ToFileTimeUtc()) $($p.ProcessName) $($p.HasExited)" } catch { 'unread' }
  $p.Dispose()
}"#;

/// The file clock may run this far behind the process clock, in 100 ns steps.
const CLOCK_SLACK: u64 = 500_000;

/// Tells a marked process from a later one with its id; started before the check, so that looking takes no time. Started before the daemon: PowerShell takes over every handle that is open then, and one of a git call kept memory's start waiting for good.
pub struct Look(Mutex<(Child, BufReader<ChildStdout>)>);

impl Look {
    pub fn start() -> Self {
        let mut child = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", LOOK])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("powershell");
        let out = BufReader::new(child.stdout.take().expect("stdout"));
        let look = Self(Mutex::new((child, out)));
        let own = look.ask(std::process::id());
        assert!(own.ends_with(" False"), "{own}");
        look
    }

    fn ask(&self, pid: u32) -> String {
        let mut both = lock(&self.0);
        let (child, out) = &mut *both;
        writeln!(child.stdin.as_mut().expect("stdin"), "{pid}").expect("ask");
        let mut line = String::new();
        out.read_line(&mut line).expect("answer");
        line.trim().to_owned()
    }

    /// The process that `mark` names with [`PID_OF`], or `None` if it is gone; one that can't be read counts as still there.
    pub fn marked(&self, mark: &Path) -> Option<String> {
        let text = std::fs::read_to_string(mark).expect("mark");
        let pid = text
            .trim()
            .parse()
            .unwrap_or_else(|e| panic!("{text}: {e}"));
        let seen = self.ask(pid);
        if seen == "gone" {
            return None;
        }
        let file = std::fs::metadata(mark).expect("mark");
        let made = file.last_write_time();
        let mut parts = seen.split(' ');
        let started: Option<u64> = parts.next().and_then(|t| t.parse().ok());
        let Some(started) = started else {
            return Some(format!("{pid}: {seen}"));
        };
        if started > made + CLOCK_SLACK {
            return None;
        }
        let before = made.saturating_sub(started) / 10_000;
        let age = file.modified().expect("time").elapsed().unwrap_or_default();
        let name = parts.next().unwrap_or_default();
        let exited = parts.next().unwrap_or_default();
        Some(format!(
            "{pid} {name}, exited: {exited}, started {before} ms before its mark, marked {} ms ago",
            age.as_millis()
        ))
    }
}

/// Prints the Windows id of the shell's last background process.
pub const PID_OF: &str = "cat /proc/$!/winpid";

/// The process's one diagnostics log.
pub fn diagnostics() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let name = format!("svapna-o3-daemon-{}.log", unique());
        let path = crate::fixture::lab::base().join(name);
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

/// The diagnostics lines that name the chat.
pub fn diagnosed(chat: &Chat) -> Vec<String> {
    std::fs::read_to_string(diagnostics())
        .expect("log")
        .lines()
        .filter(|l| l.contains(&chat.id))
        .map(str::to_owned)
        .collect()
}

/// Waits up to `seconds` for `f` to hold.
pub async fn eventually_within(seconds: u64, what: &str, mut f: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !f() {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
