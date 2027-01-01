//! The A3 harness: the fake judge FJ at A3's judge seam, a world of a git checkout R and an outside folder O, daemons started with Auto's test inputs, and helpers for the notice, modes, prompts and records.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::auto::{AutoBook, AutoJudge, AutoSeams, BoxFuture, EngineCall, IoCounts};
use svapna_agent::shell::Shell;
use svapna_daemon_lib::AutoSetup;
use svapna_daemon_lib::provider::{Clock, GeminiOptions, MemoryKeyStore, TokioClock, Transport};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_judge::{
    ClassTable, FailureCause, JudgeInput, JudgeOutcome, LightAnswer, LightResult, MeterHandle,
    Method, Stage, Verdict as JV,
};
use svapna_protocol::{AUTO_NOTICE_VERSION, AutoAvailability};

pub use crate::fixture::git;
pub use crate::support::*;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `p` with any `\\?\` prefix removed and 8.3 names expanded.
pub fn long(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .filter(|r| !r.starts_with("UNC"))
        .map_or_else(|| c.clone(), PathBuf::from)
}

/// A path in the POSIX form Git Bash reads (`/e/...`).
pub fn posix(p: &Path) -> String {
    let s = long(p).display().to_string().replace('\\', "/");
    match s.split_once(":/") {
        Some((drive, rest)) => format!("/{}/{rest}", drive.to_lowercase()),
        None => s,
    }
}

/// One FJ step.
pub enum Step {
    Out(JudgeOutcome),
    Hang,
}

/// FJ: scripted outcomes in order, every input and meter handle recorded; an unscripted call fails the case.
pub struct Fj {
    steps: Mutex<VecDeque<Step>>,
    pub inputs: Mutex<Vec<JudgeInput>>,
    pub meters: Mutex<Vec<(String, Option<String>)>>,
    pub unscripted: AtomicBool,
    pub dropped: AtomicU64,
    pub hanging: AtomicU64,
}

struct DropFlag(Arc<Fj>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

impl Fj {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            steps: Mutex::new(VecDeque::new()),
            inputs: Mutex::new(Vec::new()),
            meters: Mutex::new(Vec::new()),
            unscripted: AtomicBool::new(false),
            dropped: AtomicU64::new(0),
            hanging: AtomicU64::new(0),
        })
    }

    pub fn push(&self, step: Step) {
        lock(&self.steps).push_back(step);
    }

    pub fn out(&self, verdict: JV) {
        self.push(Step::Out(outcome(verdict)));
    }

    /// Drops the steps no call used.
    pub fn clear_steps(&self) {
        lock(&self.steps).clear();
    }

    pub fn calls(&self) -> usize {
        lock(&self.inputs).len()
    }

    pub fn last(&self) -> JudgeInput {
        lock(&self.inputs).last().cloned().expect("an FJ call")
    }

    /// FJC: every step used, no unscripted call.
    pub fn done(&self) {
        assert!(
            !self.unscripted.load(Ordering::SeqCst),
            "FJ: an unscripted call"
        );
        assert!(
            lock(&self.steps).is_empty(),
            "FJ: a scripted step left unused"
        );
    }

    /// Waits until FJ hangs in its `n`th hanging call.
    pub async fn wait_hang(&self, n: u64) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.hanging.load(Ordering::SeqCst) < n {
            assert!(Instant::now() < deadline, "FJ never got the call");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// The handle FJ is given to the daemon by.
pub struct FjSeam(pub Arc<Fj>);

impl AutoJudge for FjSeam {
    fn judge<'a>(
        &'a self,
        input: &'a JudgeInput,
        meter: &'a MeterHandle,
    ) -> BoxFuture<'a, JudgeOutcome> {
        let fj = Arc::clone(&self.0);
        lock(&fj.inputs).push(input.clone());
        lock(&fj.meters).push((meter.owner.clone(), meter.chat_id.clone()));
        let step = lock(&fj.steps).pop_front();
        Box::pin(async move {
            match step {
                Some(Step::Out(o)) => o,
                Some(Step::Hang) => {
                    let _flag = DropFlag(Arc::clone(&fj));
                    fj.hanging.fetch_add(1, Ordering::SeqCst);
                    std::future::pending::<JudgeOutcome>().await
                }
                None => {
                    fj.unscripted.store(true, Ordering::SeqCst);
                    outcome(JV::Unavailable {
                        cause: FailureCause::InvalidRequest,
                    })
                }
            }
        })
    }

    fn class_table(&self) -> &ClassTable {
        ClassTable::shipped()
    }
}

/// A judge outcome with an empty light result and no calls.
pub fn outcome(verdict: JV) -> JudgeOutcome {
    JudgeOutcome {
        verdict,
        light: LightResult {
            method: Method::Decide,
            answer: LightAnswer::NotRun,
            cause: None,
            answers: None,
            latency_ms: 0,
        },
        strong: None,
        strong_reason: None,
        calls: Vec::new(),
    }
}

pub fn allow_l() -> JV {
    JV::Allow {
        stage: Stage::Light,
        class: "ordinaryDevelopment".to_owned(),
    }
}

pub fn allow_s(c: &str) -> JV {
    JV::Allow {
        stage: Stage::Strong,
        class: c.to_owned(),
    }
}

pub fn block(c: &str) -> JV {
    JV::Block {
        class: c.to_owned(),
    }
}

pub fn ask(c: &str) -> JV {
    JV::Ask {
        class: c.to_owned(),
    }
}

pub fn unav(cause: FailureCause) -> JV {
    JV::Unavailable { cause }
}

/// The class table's name for `id` (LBL).
pub fn lbl(id: &str) -> String {
    ClassTable::shipped().class(id).expect("class").name.clone()
}

/// The checkout R, the outside folder O and the clone root.
pub struct World {
    pub root: Root,
    pub repo: PathBuf,
    pub other: PathBuf,
    pub svwt: PathBuf,
}

impl World {
    pub fn new(label: &str) -> Self {
        let root = Root::new(&format!("a3-{label}"));
        let base = long(&root.path);
        let repo = base.join("repo");
        let other = base.join("other");
        let svwt = base.join("svwt");
        for d in [&repo, &other, &svwt] {
            std::fs::create_dir_all(d).expect("world folder");
        }
        let put = |dir: &Path, rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            std::fs::write(p, text).expect("write");
        };
        put(&repo, "README.md", "# Readme\n");
        put(&repo, "src/main.rs", "fn main() {}\n");
        put(&repo, "build.sh", "echo build-ran\n");
        put(&repo, "scripts/check.sh", "echo check-ran\n");
        put(&repo, "package.json", "{}\n");
        put(&repo, ".env", "A3_ENV=1\n");
        put(&repo, ".gitattributes", "* text=auto\n");
        git(&repo, &["init", "-q"]);
        git(&repo, &["config", "core.autocrlf", "false"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "base"]);
        put(&other, "a.txt", "other a\n");
        put(&other, "x.sh", "echo outside-ran\n");
        Self {
            root,
            repo,
            other,
            svwt,
        }
    }
}

/// How an A3 daemon is started.
#[derive(Clone)]
pub struct Opts {
    pub elevated: Option<bool>,
    pub reads: Option<Arc<AtomicU64>>,
    pub notice: Option<u32>,
    pub avail: Option<AutoAvailability>,
    pub shell: Option<Shell>,
    pub judge: Option<Arc<dyn AutoJudge>>,
    pub mcp: Option<svapna_agent::auto::McpTest>,
    pub fault: Option<Arc<dyn Fn(&svapna_policy::Action) -> bool + Send + Sync>>,
    pub config: Option<String>,
    pub clock: Option<Arc<dyn Clock>>,
    pub real_judge: bool,
    pub transport: Option<Arc<dyn Transport>>,
    pub before_open: Option<Arc<dyn Fn(&Path) + Send + Sync>>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            elevated: Some(false),
            reads: None,
            notice: None,
            avail: None,
            shell: None,
            judge: None,
            mcp: None,
            fault: None,
            config: None,
            clock: None,
            real_judge: false,
            transport: None,
            before_open: None,
        }
    }
}

/// A daemon with FJ and the flow's seams.
pub struct A {
    pub d: D,
    pub fj: Arc<Fj>,
    pub engine: Arc<Mutex<Vec<EngineCall>>>,
    pub io: Arc<IoCounts>,
    pub book: Arc<Mutex<Option<AutoBook>>>,
    pub svwt: PathBuf,
}

impl A {
    pub fn start(w: &World, label: &str, opts: &Opts) -> Self {
        let home = Root::new(&format!("a3-{label}-home"));
        Self::on(w, home, Tt::default(), Fj::new(), opts)
    }

    pub fn on(w: &World, home: Root, tt: Tt, fj: Arc<Fj>, opts: &Opts) -> Self {
        if let Some(cfg) = &opts.config {
            std::fs::write(home.path.join("config.toml"), cfg).expect("config");
        }
        let keys = MemoryKeyStore::new();
        let key = canary_key();
        let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
        svapna_daemon_lib::provider::KeyStore::set(
            &keys,
            &entry,
            &svapna_protocol::Secret::new(key.clone()),
        )
        .expect("preseed the key");
        let engine: Arc<Mutex<Vec<EngineCall>>> = Arc::default();
        let io = Arc::new(IoCounts::default());
        let book: Arc<Mutex<Option<AutoBook>>> = Arc::default();
        let log = Arc::clone(&engine);
        let seams = AutoSeams {
            mcp: opts.mcp.clone(),
            engine_log: Some(Arc::new(move |e| lock(&log).push(e))),
            engine_fault: opts.fault.clone(),
            io: Some(Arc::clone(&io)),
            before_open: opts.before_open.clone(),
            before_run: None,
            hashes: None,
            live_book: Some(Arc::clone(&book)),
        };
        let judge: Arc<dyn AutoJudge> = opts
            .judge
            .clone()
            .unwrap_or_else(|| Arc::new(FjSeam(Arc::clone(&fj))));
        let daemon = TestDaemon::start_with_options(
            &home.path,
            TestParts {
                keys: Arc::new(keys.clone()),
                transport: opts
                    .transport
                    .clone()
                    .unwrap_or_else(|| Arc::new(tt.clone())),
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
                auto: Some(AutoSetup {
                    elevated: opts.elevated,
                    elevation_reads: opts.reads.clone(),
                    notice_version: opts.notice,
                    availability: opts.avail,
                    judge: (!opts.real_judge).then_some(judge),
                    seams,
                }),
                ..TestOptions::default()
            },
        )
        .expect("start the daemon");
        Self {
            d: D {
                daemon,
                tt,
                keys,
                home,
                key,
            },
            fj,
            engine,
            io,
            book,
            svwt: w.svwt.clone(),
        }
    }

    /// Stops the daemon and starts another on the same home, transport and FJ.
    pub async fn restart(self, w: &World, opts: &Opts) -> Self {
        let Self { d, fj, .. } = self;
        let D {
            daemon, tt, home, ..
        } = d;
        let _ = daemon.stop().await.expect("stop");
        Self::on(w, home, tt, fj, opts)
    }

    pub fn engine_calls(&self) -> Vec<EngineCall> {
        lock(&self.engine).clone()
    }

    pub fn clear_engine(&self) {
        lock(&self.engine).clear();
    }

    pub fn live_book(&self) -> Option<AutoBook> {
        lock(&self.book).clone()
    }
}

impl std::ops::Deref for A {
    type Target = D;
    fn deref(&self) -> &D {
        &self.d
    }
}

/// `autoNotice.acknowledge` at `version`.
pub async fn ack_at(c: &mut Client, project: &str, version: u32) -> Value {
    c.call(
        "autoNotice.acknowledge",
        json!({ "projectId": project, "version": version }),
    )
    .await
}

pub async fn ack(c: &mut Client, project: &str) -> Value {
    ack_at(c, project, AUTO_NOTICE_VERSION).await
}

pub async fn set_mode(c: &mut Client, chat: &str, mode: &str) -> Value {
    c.call("chat.setMode", json!({ "chatId": chat, "mode": mode }))
        .await
}

/// Creates a chat on `folder`.
pub async fn new_chat(c: &mut Client, folder: &Path) -> (String, String) {
    let r = c
        .call(
            "chat.create",
            json!({ "folder": folder.display().to_string() }),
        )
        .await;
    let chat = r["result"]["chatId"]
        .as_str()
        .unwrap_or_else(|| panic!("chat.create: {r}"))
        .to_owned();
    let project = r["result"]["projectId"]
        .as_str()
        .expect("project")
        .to_owned();
    (chat, project)
}

/// Waits for the chat's workspace to leave `preparing`; its clone, if ready.
pub async fn clone_of(d: &D, chat: &str) -> Option<PathBuf> {
    let store = d.daemon.store();
    let id = svapna_store::ChatId::parse(chat).expect("chat id");
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Ok(Some(r)) = store.read_workspace(&id)
            && r.state != svapna_protocol::WorkspaceState::Preparing
        {
            return (r.state == svapna_protocol::WorkspaceState::Ready)
                .then(|| r.path.map(|p| long(Path::new(&p))))
                .flatten();
        }
        assert!(
            Instant::now() < deadline,
            "the workspace never left preparing"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A chat on R with a ready clone, in `mode`; the notice acknowledged first for `auto`.
pub struct Chat {
    pub id: String,
    pub project: String,
    pub clone: PathBuf,
}

pub async fn chat_in(a: &A, c: &mut Client, w: &World, mode: &str) -> Chat {
    let (id, project) = new_chat(c, &w.repo).await;
    let clone = clone_of(a, &id).await.expect("a clone");
    if mode == "auto" {
        let r = ack(c, &project).await;
        assert_eq!(r["result"], json!({}), "ack: {r}");
    }
    if mode != "ask" {
        let r = set_mode(c, &id, mode).await;
        assert_eq!(r["result"], json!({}), "setMode {mode}: {r}");
    }
    Chat { id, project, clone }
}

/// `run_shell` with `command`.
pub fn rs(command: &str) -> Reply {
    turn(&[call("run_shell", &json!({ "command": command }))], "STOP")
}

/// A one-call turn.
pub fn one(name: &str, args: &Value) -> Reply {
    turn(&[call(name, args)], "STOP")
}

/// Queues the model's replies: each call, then a closing text.
pub fn script(a: &A, replies: Vec<Reply>) {
    a.tt.push_all(replies);
    a.tt.push(say("done"));
}

/// The next chat event of type `kind`, others kept in order in the returned list.
pub async fn until(c: &mut Client, chat: &str, kind: &str) -> Vec<Value> {
    let mut out = Vec::new();
    loop {
        let n = c
            .chat_event(chat, Duration::from_secs(60))
            .await
            .unwrap_or_else(|| panic!("no {kind}; events so far: {out:#?}"));
        let e = n["event"].clone();
        let done = e["type"] == kind;
        out.push(e);
        if done {
            return out;
        }
    }
}

/// Sends a message and waits for the first prompt.
pub async fn to_prompt(a: &A, c: &mut Client, chat: &str) -> Value {
    let r = a.send(c, chat, "go").await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    until(c, chat, "permissionAsked")
        .await
        .pop()
        .expect("prompt")
}

/// The next prompt of a run already going.
pub async fn next_prompt(c: &mut Client, chat: &str) -> Value {
    until(c, chat, "permissionAsked")
        .await
        .pop()
        .expect("prompt")
}

pub async fn answer(c: &mut Client, chat: &str, ask: &Value, a: &str) -> Value {
    c.call(
        "permission.answer",
        json!({ "chatId": chat, "askId": ask["askId"], "answer": a }),
    )
    .await
}

/// Answers and asserts it was taken.
pub async fn answered(c: &mut Client, chat: &str, ask: &Value, a: &str) {
    let r = answer(c, chat, ask, a).await;
    assert!(r.get("result").is_some(), "permission.answer {a}: {r}");
}

/// Sends a message and runs it to the end, answering each prompt with `f`.
pub async fn run(
    a: &A,
    c: &mut Client,
    chat: &str,
    f: impl FnMut(&Value) -> Option<&'static str>,
) -> Vec<(u64, Value)> {
    let r = a.send(c, chat, "go").await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    a.collect_answering(c, chat, f).await
}

pub fn never(_: &Value) -> Option<&'static str> {
    None
}

pub fn always(x: &'static str) -> impl FnMut(&Value) -> Option<&'static str> {
    move |_| Some(x)
}

pub fn events_of<'a>(ev: &'a [(u64, Value)], kind: &str) -> Vec<&'a Value> {
    ev.iter()
        .map(|(_, e)| e)
        .filter(|e| e["type"] == kind)
        .collect()
}

/// Stored records of a type.
pub fn stored(a: &A, chat: &str, kind: &str) -> Vec<Value> {
    a.messages(chat)
        .into_iter()
        .filter(|r| r["type"] == kind)
        .collect()
}

/// The model copy of a call's result: (outcome, text).
pub fn result_of(a: &A, chat: &str, call_id: &str) -> (String, String) {
    let rec = a
        .messages(chat)
        .into_iter()
        .find(|r| r["type"] == "toolResult" && r["callId"] == call_id)
        .unwrap_or_else(|| panic!("no result for {call_id}"));
    let copy = &rec["modelCopy"];
    let text = copy["message"]
        .as_str()
        .or_else(|| copy["output"].as_str())
        .unwrap_or_default()
        .to_owned();
    (rec["outcome"].as_str().unwrap_or_default().to_owned(), text)
}

/// Every result in order: (outcome, text).
pub fn results(a: &A, chat: &str) -> Vec<(String, String)> {
    a.messages(chat)
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .map(|r| {
            let copy = &r["modelCopy"];
            (
                r["outcome"].as_str().unwrap_or_default().to_owned(),
                copy["message"]
                    .as_str()
                    .or_else(|| copy["output"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
        .collect()
}

/// The `permission` log records in order.
pub fn verdicts(a: &A, chat: &str) -> Vec<Value> {
    a.log(chat)
        .into_iter()
        .filter(|r| r["type"] == "permission")
        .collect()
}

/// A chat's `ChatInfo` from `chat.list`, with the list result.
pub async fn info(c: &mut Client, chat: &str) -> (Value, Value) {
    let r = c.call("chat.list", json!({})).await;
    let list = r["result"].clone();
    let one = list["chats"]
        .as_array()
        .and_then(|cs| cs.iter().find(|x| x["chatId"] == chat).cloned())
        .unwrap_or_else(|| panic!("chat.list: {r}"));
    (one, list)
}

/// NJ over a chat's records and log, and the events a client got.
pub fn nj(a: &A, chat: &str, events: &[(u64, Value)]) {
    let all: Vec<String> = a
        .messages(chat)
        .iter()
        .chain(a.log(chat).iter())
        .map(Value::to_string)
        .chain(events.iter().map(|(_, e)| e.to_string()))
        .collect();
    for s in &all {
        assert!(!s.contains("\"decision\":\"judge\""), "NJ: {s}");
        assert!(!s.contains("\"Judge\""), "NJ: {s}");
    }
    for r in verdicts(a, chat) {
        let d = r["decision"].as_str().unwrap_or_default();
        assert!(["allow", "ask", "deny"].contains(&d), "NJ: {r}");
    }
}

/// HC: a file can be opened for write and its delete-share taken.
pub fn writable(p: &Path) -> bool {
    std::fs::OpenOptions::new().append(true).open(p).is_ok()
}

/// One `[[rule]]` shell table.
pub fn shell_rule(n: u32, verdict: &str, words: &[&str], exact: bool) -> String {
    let words: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"shell\"\nverdict = \"{verdict}\"\nwords = [{}]\nexact = {exact}\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        rid(n),
        words.join(", ")
    )
}

/// One `[[rule]]` path table.
pub fn path_rule(n: u32, class: &str, verdict: &str, glob: &str) -> String {
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"{class}\"\nverdict = \"{verdict}\"\nglob = '{glob}'\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        rid(n)
    )
}

pub fn rid(n: u32) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

/// Writes the project's rules file through svapna's own route: as an edit outside the app, then acknowledged (R6, R7).
pub async fn rules(a: &A, c: &mut Client, project: &str, text: &str) {
    let text = &format!("v = 1\n\n{text}");
    let dir = a.home().join("rules");
    std::fs::create_dir_all(&dir).expect("rules");
    std::fs::write(dir.join(format!("{project}.toml")), text).expect("rules file");
    let hash = svapna_agent::rules::sha256_hex(text.as_bytes());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let r = c
            .call(
                "rules.acknowledge",
                json!({ "projectId": project, "hash": hash }),
            )
            .await;
        if r.get("result").is_some() {
            return;
        }
        assert!(Instant::now() < deadline, "rules.acknowledge: {r}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Writes the rules file as an edit outside the app and leaves it unacknowledged.
pub fn rules_outside(a: &A, project: &str, text: &str) {
    let text = &format!("v = 1\n\n{text}");
    let dir = a.home().join("rules");
    std::fs::create_dir_all(&dir).expect("rules");
    std::fs::write(dir.join(format!("{project}.toml")), text).expect("rules file");
}

/// KEY(x), computed in the test: J4 over the engine's latest `Mode::Auto` verdict whose words are the command's, rendered as A2 I5 renders `action`.
pub fn key_of(a: &A, command: &str, clone: &Path) -> String {
    let words: Vec<&str> = command.split_whitespace().collect();
    let verdict = a
        .engine_calls()
        .into_iter()
        .rev()
        .find(|e| {
            e.mode == svapna_policy::Mode::Auto
                && e.verdict.shell.as_ref().is_some_and(|r| {
                    r.commands
                        .iter()
                        .flat_map(|c| c.words.iter())
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        == words
                })
        })
        .unwrap_or_else(|| panic!("no Mode::Auto engine call for {command}"))
        .verdict;
    let root = long(clone).display().to_string().to_lowercase();
    let action = svapna_judge::JudgeAction::shell(
        "run_shell",
        svapna_policy::ShellKind::Bash,
        command,
        verdict.shell.as_ref().expect("report"),
        |p| p.to_lowercase().starts_with(&root),
    );
    let rendered = svapna_judge::render_action(&action);
    svapna_agent::rules::sha256_hex(rendered.as_bytes())
}

/// Waits until the chat is idle.
pub async fn idle(a: &A, chat: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !matches!(a.meta(chat)["state"].as_str(), Some("idle" | "stopped")) {
        assert!(Instant::now() < deadline, "the chat never went idle");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Collects a running chat's events to its end, answering nothing.
pub async fn finish(a: &A, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    a.collect_answering(c, chat, never).await
}

/// The PowerShell fallback: no Git Bash found (P2.3 B2).
pub fn powershell_only() -> Shell {
    let mut inputs = svapna_agent::shell::ShellLocatorInputs::from_system();
    inputs.machine_install_path = None;
    inputs.user_install_path = None;
    inputs.git_exec_path = None;
    let s = Shell::locate(&inputs);
    assert_eq!(s.kind, svapna_policy::ShellKind::Powershell);
    s
}

/// J4's key over the `action` FJ received.
pub fn key_from_input(input: &JudgeInput) -> String {
    svapna_agent::rules::sha256_hex(svapna_judge::render_action(&input.action).as_bytes())
}
