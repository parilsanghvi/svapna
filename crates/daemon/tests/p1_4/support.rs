//! Shared harness for the P1.4 daemon tests (p1.4-agent-loop-tests.md, "Conventions": TT, EG, SP, N3, PV, CS).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    Clock, Fixture, GeminiOptions, HttpRequest, HttpResponse, Jitter, MemoryKeyStore, ResponseBody,
    TokioClock, Transport, TransportError,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestParts};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::sync::{Semaphore, watch};

pub use crate::fixture::{F0, Root, unique};

pub const PROTO: u32 = svapna_protocol::PROTOCOL_VERSION;

// ---------------------------------------------------------------- transport

/// One step of a scripted response body.
#[derive(Clone)]
pub enum Step {
    /// These bytes arrive as one chunk.
    Chunk(Vec<u8>),
    /// Wait this long on the tokio clock first.
    Wait(Duration),
    /// Wait until the test opens the gate.
    Gate(Arc<Semaphore>),
    /// The connection fails here.
    Fail,
}

/// One scripted answer.
#[derive(Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub steps: Vec<Step>,
}

impl Reply {
    /// A 200 SSE answer, one chunk per value.
    pub fn sse(values: &[Value]) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
            steps: values
                .iter()
                .map(|v| Step::Chunk(format!("data: {v}\r\n\r\n").into_bytes()))
                .collect(),
        }
    }

    /// An error answer with a JSON body.
    pub fn error(status: u16, body: &Value) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            steps: vec![Step::Chunk(body.to_string().into_bytes())],
        }
    }

    /// A provider fixture, replayed in its recorded chunks.
    pub fn fixture(name: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("provider")
            .join("tests")
            .join("fixtures")
            .join(format!("{name}.json"));
        let f = Fixture::load(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        Self {
            status: f.response.status,
            headers: f.response.headers.clone(),
            steps: f
                .response
                .chunks
                .iter()
                .map(|c| Step::Chunk(c.as_bytes().to_vec()))
                .collect(),
        }
    }

    /// The same answer with a step inserted before step `at`.
    pub fn with_step(mut self, at: usize, step: Step) -> Self {
        self.steps.insert(at.min(self.steps.len()), step);
        self
    }
}

/// A request the transport received.
#[derive(Clone, Debug)]
pub struct Req {
    pub path: String,
    pub body: Value,
    pub raw: Vec<u8>,
    pub key: String,
}

impl Req {
    pub fn is_model_call(&self) -> bool {
        self.path.contains(":streamGenerateContent")
    }
}

type Router = Box<dyn Fn(&Value) -> Option<Reply> + Send + Sync>;

#[derive(Default)]
struct TtState {
    script: VecDeque<Reply>,
    requests: Vec<Req>,
}

/// The test-owned transport (TT): replies in order or routed by request body; an empty script refuses the connection like the provider's fake.
#[derive(Clone, Default)]
pub struct Tt {
    state: Arc<Mutex<TtState>>,
    router: Arc<Mutex<Option<Router>>>,
}

impl Tt {
    pub fn push(&self, reply: Reply) {
        self.lock().script.push_back(reply);
    }

    pub fn push_all(&self, replies: impl IntoIterator<Item = Reply>) {
        for r in replies {
            self.push(r);
        }
    }

    pub fn route(&self, router: impl Fn(&Value) -> Option<Reply> + Send + Sync + 'static) {
        *self.router.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(router));
    }

    pub fn requests(&self) -> Vec<Req> {
        self.lock().requests.clone()
    }

    /// The model-call requests only (not `countTokens`).
    pub fn model_requests(&self) -> Vec<Req> {
        self.requests()
            .into_iter()
            .filter(Req::is_model_call)
            .collect()
    }

    pub fn remaining(&self) -> usize {
        self.lock().script.len()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, TtState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Transport for Tt {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let routed = self
            .router
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(|r| r(&body));
        let reply = {
            let mut s = self.lock();
            s.requests.push(Req {
                path: request.path.clone(),
                body,
                raw: request.body.clone(),
                key: request.api_key.expose().to_owned(),
            });
            routed.or_else(|| s.script.pop_front())
        };
        Box::pin(async move {
            let Some(reply) = reply else {
                return Err(TransportError::Connect);
            };
            Ok(HttpResponse {
                status: reply.status,
                headers: reply
                    .headers
                    .into_iter()
                    .map(|(n, v)| (n.to_ascii_lowercase(), v))
                    .collect(),
                body: Box::new(TtBody {
                    steps: reply.steps.into(),
                }),
            })
        })
    }
}

struct TtBody {
    steps: VecDeque<Step>,
}

impl ResponseBody for TtBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            loop {
                match self.steps.pop_front() {
                    None => return Ok(None),
                    Some(Step::Chunk(b)) => return Ok(Some(b)),
                    Some(Step::Wait(d)) => tokio::time::sleep(d).await,
                    Some(Step::Gate(g)) => {
                        let permit = g.acquire().await;
                        if let Ok(p) = permit {
                            p.forget();
                        }
                    }
                    Some(Step::Fail) => return Err(TransportError::Io),
                }
            }
        })
    }
}

/// A gate a scripted body waits on until the test opens it.
pub fn gate() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(0))
}

// ------------------------------------------------------------- SSE builders

pub const MODEL_VERSION: &str = "gemini-4-hydrogen-001";

pub fn usage_meta() -> Value {
    json!({ "promptTokenCount": 10, "candidatesTokenCount": 5, "totalTokenCount": 15 })
}

/// One stream chunk holding `parts`, with an optional finish reason (and then usage).
pub fn chunk(parts: &[Value], finish: Option<&str>) -> Value {
    let mut cand = json!({ "content": { "parts": parts, "role": "model" }, "index": 0 });
    let mut c = json!({ "modelVersion": MODEL_VERSION });
    if let Some(f) = finish {
        cand["finishReason"] = json!(f);
        c["usageMetadata"] = usage_meta();
    }
    c["candidates"] = json!([cand]);
    c
}

pub fn text(s: &str) -> Value {
    json!({ "text": s })
}

pub fn call(name: &str, args: &Value) -> Value {
    json!({ "functionCall": { "name": name, "args": args } })
}

pub fn call_signed(name: &str, args: &Value, sig: &str, gid: &str) -> Value {
    json!({ "functionCall": { "name": name, "args": args, "id": gid }, "thoughtSignature": sig })
}

/// A whole turn: one chunk per part, then a final empty chunk with the finish reason and usage.
pub fn turn(parts: &[Value], finish: &str) -> Reply {
    let mut values: Vec<Value> = parts
        .iter()
        .map(|p| chunk(std::slice::from_ref(p), None))
        .collect();
    values.push(chunk(&[], Some(finish)));
    Reply::sse(&values)
}

pub fn say(s: &str) -> Reply {
    turn(&[text(s)], "STOP")
}

/// An answer cut off by the length limit, which leaves its task open even when nothing changed (P2.5 AO1).
pub fn cut_off(s: &str) -> Reply {
    turn(&[text(s)], "MAX_TOKENS")
}

/// A per-minute 429 with a short server delay.
pub fn quick_429(delay: &str) -> Reply {
    Reply::error(
        429,
        &json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
            "details": [
                { "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                  "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }] },
                { "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay }
            ] } }),
    )
}

/// A 503 with no delay.
pub fn quick_503() -> Reply {
    Reply::error(
        503,
        &json!({ "error": { "code": 503, "status": "UNAVAILABLE", "message": "overloaded",
            "details": [{ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "0s" }] } }),
    )
}

// ------------------------------------------------------------------- clock

/// A clock that moves only when the test advances it (H30).
#[derive(Clone)]
pub struct ManualClock {
    now: Arc<watch::Sender<Duration>>,
}

impl Default for ManualClock {
    fn default() -> Self {
        Self {
            now: Arc::new(watch::channel(Duration::ZERO).0),
        }
    }
}

impl ManualClock {
    pub fn advance(&self, by: Duration) {
        self.now.send_modify(|t| *t += by);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        *self.now.borrow()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        let mut rx = self.now.subscribe();
        let deadline = *rx.borrow() + duration;
        Box::pin(async move {
            loop {
                if *rx.borrow_and_update() >= deadline {
                    return;
                }
                if rx.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
    }
}

pub struct NoJitter;

impl Jitter for NoJitter {
    fn sample(&self, _max: f64) -> f64 {
        0.0
    }
}

// ------------------------------------------------------------------ daemon

/// A key-shaped canary assembled at run time (P1.3 F3).
pub fn canary_key() -> String {
    let n = format!("{:0>35}", unique().replace('x', "Q"));
    format!("{}{}{}", "AI", "za", &n[n.len() - 35..])
}

/// The longest a `chat.subscribe` is held.
const OPENING: Duration = Duration::from_secs(120);

/// A `chat.subscribe` held by [`D::hold_opening`].
pub struct Opening {
    is_reached: tokio::sync::oneshot::Receiver<()>,
    go: std::sync::mpsc::Sender<()>,
}

impl Opening {
    /// Waits until it is held, lets `change` happen, then lets it go on.
    pub async fn during(self, change: impl Future<Output = ()>) {
        let reached = tokio::time::timeout(OPENING, self.is_reached).await;
        reached.expect("a chat.subscribe").expect("the hook");
        let done = tokio::time::timeout(OPENING / 2, change).await;
        done.expect("the change while it is held");
        self.go.send(()).expect("it is still held");
    }
}

/// A test daemon with its parts.
pub struct D {
    pub daemon: TestDaemon,
    pub tt: Tt,
    pub keys: MemoryKeyStore,
    pub home: Root,
    pub key: String,
}

/// How a test daemon is set up.
#[derive(Default)]
pub struct Setup {
    pub config: Option<String>,
    pub clock: Option<Arc<dyn Clock>>,
    pub excludes: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// P1.5 W6: holds queued resumes.
    pub resume_gate: Option<svapna_daemon_lib::ResumeGate>,
    /// P1.5 W15: called by the tools at each file entry and 64 KB read.
    pub tool_hook: Option<svapna_agent::run::ToolHook>,
}

impl D {
    pub fn start(label: &str) -> Self {
        Self::with(label, Setup::default())
    }

    pub fn with_config(label: &str, config: &str) -> Self {
        Self::with(
            label,
            Setup {
                config: Some(config.to_owned()),
                ..Setup::default()
            },
        )
    }

    pub fn with(label: &str, setup: Setup) -> Self {
        let home = Root::new(&format!("{label}-home"));
        let home_path = setup.home.clone().unwrap_or_else(|| home.path.clone());
        std::fs::create_dir_all(&home_path).expect("home");
        if let Some(cfg) = &setup.config {
            std::fs::write(home_path.join("config.toml"), cfg).expect("config");
        }
        let tt = Tt::default();
        let keys = MemoryKeyStore::new();
        let clock = setup.clock.unwrap_or_else(|| Arc::new(TokioClock::new()));
        let daemon = TestDaemon::start_with_excludes(
            &home_path,
            TestParts {
                keys: Arc::new(keys.clone()),
                transport: Arc::new(tt.clone()),
                clock,
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: setup.resume_gate,
                tool_hook: setup.tool_hook,
            },
            setup.excludes,
        )
        .expect("start the test daemon");
        Self {
            daemon,
            tt,
            keys,
            home,
            key: canary_key(),
        }
    }

    pub fn home(&self) -> &Path {
        self.daemon.home()
    }

    /// The home once memory's start steps, which make and remove files in it, are done.
    pub fn still_home(&self) -> &Path {
        if let Some(memory) = self.daemon.memory_repo() {
            let _ = memory.status();
        }
        self.home()
    }

    /// Restarts the daemon on the same home, keeping the transport and key store.
    pub async fn restart(self) -> Self {
        let Self {
            daemon,
            tt,
            keys,
            home,
            key,
        } = self;
        let path = daemon.home().to_path_buf();
        let _ = daemon.stop().await.expect("stop");
        let daemon = TestDaemon::start(
            &path,
            TestParts {
                keys: Arc::new(keys.clone()),
                transport: Arc::new(tt.clone()),
                clock: Arc::new(TokioClock::new()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: None,
                tool_hook: None,
            },
        )
        .expect("restart");
        Self {
            daemon,
            tt,
            keys,
            home,
            key,
        }
    }

    /// A connection that completed the handshake.
    pub async fn client(&self) -> Client {
        let mut c =
            Client::open(&svapna_ipc::home::pipe_name_for_home(self.home()).expect("pipe")).await;
        let token =
            std::fs::read_to_string(self.home().join("daemon").join("token")).expect("token");
        let r = c
            .call(
                "daemon.hello",
                json!({
                    "protocolVersion": PROTO,
                    "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                    "token": token.trim(),
                }),
            )
            .await;
        assert!(r.get("result").is_some(), "hello: {r}");
        c
    }

    /// A handshaken connection that also stored the canary key.
    pub async fn ready(&self) -> Client {
        let mut c = self.client().await;
        let r = c
            .call(
                "provider.setKey",
                json!({ "provider": "gemini", "key": self.key }),
            )
            .await;
        assert_eq!(r["result"], json!({}), "{r}");
        c
    }

    /// Waits up to 5 s for `meta.state` `idle`, or `stopped` after a stopped run (P1.5 M1, M2; see T-P1.4-156).
    pub async fn wait_idle(&self, chat: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !matches!(self.meta(chat)["state"].as_str(), Some("idle" | "stopped")) {
            assert!(Instant::now() < deadline, "the chat never went idle");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub fn chat_dir(&self, chat: &str) -> PathBuf {
        self.home().join("chats").join(chat)
    }

    pub fn messages(&self, chat: &str) -> Vec<Value> {
        jsonl(&self.chat_dir(chat).join("messages.jsonl"))
    }

    pub fn tasks(&self, chat: &str) -> Vec<Value> {
        jsonl(&self.chat_dir(chat).join("tasks.jsonl"))
    }

    pub fn log(&self, chat: &str) -> Vec<Value> {
        jsonl(&self.chat_dir(chat).join("log.jsonl"))
    }

    pub fn meta(&self, chat: &str) -> Value {
        let text = std::fs::read_to_string(self.chat_dir(chat).join("meta.json")).expect("meta");
        serde_json::from_str(&text).expect("meta json")
    }

    /// Every meter row, in file order.
    pub fn meter(&self) -> Vec<Value> {
        let dir = self.home().join("usage").join("meter");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_or_default(|r| r.filter_map(Result::ok).map(|e| e.path()).collect());
        files.sort();
        files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
            .flat_map(|p| jsonl(p))
            .collect()
    }

    /// Holds the next `chat.subscribe` of this daemon once the chat's state is noted for it and before any of it is sent; works once for each daemon.
    pub fn hold_opening(&self) -> Opening {
        let (reached, is_reached) = tokio::sync::oneshot::channel();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let next = Mutex::new(Some((reached, wait)));
        self.daemon.on_chat_opening(Arc::new(move |_| {
            let next = next.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some((reached, wait)) = next {
                let _ = reached.send(());
                let _ = wait.recv_timeout(OPENING);
            }
        }));
        Opening { is_reached, go }
    }

    /// Creates a chat on `folder` and returns its id.
    pub async fn create(&self, c: &mut Client, folder: &Path) -> String {
        let r = c
            .call(
                "chat.create",
                json!({ "folder": folder.display().to_string() }),
            )
            .await;
        r["result"]["chatId"]
            .as_str()
            .unwrap_or_else(|| panic!("chat.create: {r}"))
            .to_owned()
    }

    /// Sends one message, retrying for up to 3 s while a finished run still claims the chat (T-P1.4-156).
    pub async fn send(&self, c: &mut Client, chat: &str, message: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let r = self.send_once(c, chat, message).await;
            if reason(&r) != Some("chatBusy") || Instant::now() > deadline {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Sends one typed message once.
    pub async fn send_once(&self, c: &mut Client, chat: &str, message: &str) -> Value {
        c.call(
            "chat.send",
            json!({ "chatId": chat, "message": [{ "text": message, "origin": "typed" }] }),
        )
        .await
    }

    /// Sends, asserts acceptance, and collects the run's events (N3 checked on each).
    pub async fn run(&self, c: &mut Client, chat: &str, message: &str) -> Vec<(u64, Value)> {
        let r = self.send(c, chat, message).await;
        assert!(r.get("result").is_some(), "chat.send: {r}");
        self.collect(c, chat).await
    }

    /// Collects a chat's events until `taskState` waiting, stopped or finished (with a handoff note right after it); each `seq` must already be stored (N3).
    pub async fn collect(&self, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
        let mut out = Vec::new();
        let mut stored = StoredSeqs::new(self.chat_dir(chat).join("messages.jsonl"));
        loop {
            // A hang is 30 s with no event; a long run under load keeps going while it makes progress.
            let n = c
                .chat_event(chat, Duration::from_secs(30))
                .await
                .unwrap_or_else(|| panic!("the run did not end; events so far: {out:#?}"));
            let seq = n["seq"].as_u64().expect("seq");
            let event = n["event"].clone();
            assert!(
                stored.has(seq),
                "N3: event {seq} {event} was sent before it was stored"
            );
            stored.same_time(seq, &n);
            let end = event["type"] == "taskState" && event["state"] != "running";
            out.push((seq, event));
            if end {
                self.take_handoff(c, chat, &mut out).await;
                return out;
            }
        }
    }

    /// After a `finished` end, takes the handoff note stored right after it (CH1), which arrives as the next event.
    async fn take_handoff(&self, c: &mut Client, chat: &str, out: &mut Vec<(u64, Value)>) {
        let Some((seq, event)) = out.last() else {
            return;
        };
        if event["state"] != "finished" {
            return;
        }
        let next = seq + 1;
        let noted = self
            .messages(chat)
            .iter()
            .any(|r| r["seq"] == next && r["type"] == "harnessNote" && r["kind"] == "handoff");
        if !noted {
            return;
        }
        let n = c
            .chat_event(chat, Duration::from_secs(30))
            .await
            .unwrap_or_else(|| panic!("CH1: the handoff note {next} was stored but not sent"));
        assert_eq!(
            n["seq"], next,
            "CH1: the handoff note follows the finish: {n}"
        );
        out.push((next, n["event"].clone()));
    }

    /// As [`D::collect`], answering each prompt or init offer (P2.4 A1, N2) with what `answer` returns for its event; `None` leaves it waiting.
    pub async fn collect_answering(
        &self,
        c: &mut Client,
        chat: &str,
        mut answer: impl FnMut(&Value) -> Option<&'static str>,
    ) -> Vec<(u64, Value)> {
        let mut out = Vec::new();
        let mut stored = StoredSeqs::new(self.chat_dir(chat).join("messages.jsonl"));
        loop {
            let n = c
                .chat_event(chat, Duration::from_secs(30))
                .await
                .unwrap_or_else(|| panic!("the run did not end; events so far: {out:#?}"));
            let seq = n["seq"].as_u64().expect("seq");
            let event = n["event"].clone();
            assert!(
                stored.has(seq),
                "N3: event {seq} {event} was sent before it was stored"
            );
            stored.same_time(seq, &n);
            let end = event["type"] == "taskState" && event["state"] != "running";
            let asked = matches!(
                event["type"].as_str(),
                Some("permissionAsked" | "initGitOffered")
            );
            out.push((seq, event.clone()));
            if end {
                self.take_handoff(c, chat, &mut out).await;
                return out;
            }
            if asked && let Some(a) = answer(&event) {
                let r = c
                    .call(
                        "permission.answer",
                        json!({ "chatId": chat, "askId": event["askId"], "answer": a }),
                    )
                    .await;
                assert!(r.get("result").is_some(), "permission.answer: {r}");
            }
        }
    }

    /// The shared end-of-case checks: store parity (SP), pairing validator (PV) and key sweep (CS).
    pub fn check_all(&self, chat: &str, events: &[(u64, Value)]) {
        store_parity(&self.messages(chat), events);
        for (i, r) in self.tt.model_requests().iter().enumerate() {
            pairing(&r.body).unwrap_or_else(|e| panic!("PV: request {i}: {e}\n{}", r.body));
        }
        sweep(self.still_home(), &self.key, &self.tt.requests());
    }
}

/// The seqs stored in a `messages.jsonl`, read on from the last whole line so a long run is not re-read per event (N3).
struct StoredSeqs {
    path: PathBuf,
    offset: u64,
    seqs: std::collections::HashMap<u64, Option<Value>>,
}

impl StoredSeqs {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            offset: 0,
            seqs: std::collections::HashMap::new(),
        }
    }

    fn has(&mut self, seq: u64) -> bool {
        if !self.seqs.contains_key(&seq) {
            self.read_on();
        }
        self.seqs.contains_key(&seq)
    }

    /// UI-2 TM1: `note` carries its record's `storedAt`, or neither has one.
    #[track_caller]
    fn same_time(&self, seq: u64, note: &Value) {
        let stored = self.seqs.get(&seq).and_then(Option::as_ref);
        assert_eq!(note.get("storedAt"), stored, "TM1: event {seq}: {note}");
    }

    fn read_on(&mut self) {
        use std::io::{Read as _, Seek as _, SeekFrom};
        let Ok(mut file) = std::fs::File::open(&self.path) else {
            return;
        };
        if file.metadata().is_ok_and(|m| m.len() < self.offset) {
            self.offset = 0;
            self.seqs.clear();
        }
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(self.offset)).is_err() || file.read_to_end(&mut bytes).is_err()
        {
            return;
        }
        let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else {
            return;
        };
        for line in bytes[..end].split(|b| *b == b'\n') {
            if let Ok(v) = serde_json::from_slice::<Value>(line)
                && let Some(seq) = v["seq"].as_u64()
            {
                self.seqs.insert(seq, v.get("storedAt").cloned());
            }
        }
        self.offset += end as u64 + 1;
    }
}

/// Reads a JSONL file (missing: empty).
pub fn jsonl(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{}: {e}: {l}", path.display())))
        .collect()
}

// ------------------------------------------------------------------ client

/// A JSON-RPC pipe client that keeps notifications aside.
pub struct Client {
    pipe: Option<NamedPipeClient>,
    buf: Vec<u8>,
    next_id: i64,
    pub notes: VecDeque<Value>,
}

impl Client {
    pub async fn open(name: &str) -> Self {
        let start = Instant::now();
        loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => {
                    return Self {
                        pipe: Some(pipe),
                        buf: Vec::new(),
                        next_id: 1,
                        notes: VecDeque::new(),
                    };
                }
                Err(_) if start.elapsed() < Duration::from_secs(5) => {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(e) => panic!("open {name}: {e}"),
            }
        }
    }

    /// Closes the pipe (a client that went away, H31).
    pub fn close(&mut self) {
        self.pipe = None;
    }

    async fn line(&mut self, wait: Duration) -> Option<Value> {
        let deadline = Instant::now() + wait;
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                return Some(serde_json::from_slice(&line).expect("json line"));
            }
            let pipe = self.pipe.as_mut()?;
            let mut chunk = vec![0_u8; 65536];
            let left = deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(left, pipe.read(&mut chunk)).await {
                Ok(Ok(n)) if n > 0 => self.buf.extend_from_slice(&chunk[..n]),
                _ => return None,
            }
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let mut bytes = line.to_string().into_bytes();
        bytes.push(b'\n');
        self.pipe
            .as_mut()
            .expect("open")
            .write_all(&bytes)
            .await
            .expect("write");
        loop {
            let v = self
                // 90 s: a task close runs git over the whole clone, which is slow while the full test suite loads the machine.
                .line(Duration::from_secs(90))
                .await
                .unwrap_or_else(|| panic!("no answer to {method}"));
            if v.get("id") == Some(&json!(id)) {
                return v;
            }
            self.notes.push_back(v);
        }
    }

    /// As [`Client::call`], but `None` when the pipe closes before the answer (P1.5 T2).
    pub async fn try_call(&mut self, method: &str, params: Value) -> Option<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let mut bytes = line.to_string().into_bytes();
        bytes.push(b'\n');
        self.pipe.as_mut()?.write_all(&bytes).await.ok()?;
        loop {
            let v = self.line(Duration::from_secs(20)).await?;
            if v.get("id") == Some(&json!(id)) {
                return Some(v);
            }
            self.notes.push_back(v);
        }
    }

    /// The next `chat.event` of `chat` (others are kept aside).
    pub async fn chat_event(&mut self, chat: &str, wait: Duration) -> Option<Value> {
        let is_ours = |v: &Value| v["method"] == "chat.event" && v["params"]["chatId"] == chat;
        if let Some(i) = self.notes.iter().position(is_ours) {
            return self.notes.remove(i).map(|v| v["params"].clone());
        }
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let v = self.line(left).await?;
            if is_ours(&v) {
                return Some(v["params"].clone());
            }
            self.notes.push_back(v);
        }
    }

    /// The next line of any kind, set-aside ones first (P1.5 `chat.subscriptionEnded` checks).
    pub async fn next_note(&mut self, wait: Duration) -> Option<Value> {
        if let Some(v) = self.notes.pop_front() {
            return Some(v);
        }
        self.line(wait).await
    }

    /// Whether any chat event for `chat` arrives within `wait`.
    pub async fn quiet(&mut self, chat: &str, wait: Duration) -> bool {
        self.chat_event(chat, wait).await.is_none()
    }
}

/// -32602's reason, if any.
pub fn reason(r: &Value) -> Option<&str> {
    r["error"]["data"]["reason"].as_str()
}

pub fn code(r: &Value) -> Option<i64> {
    r["error"]["code"].as_i64()
}

// ------------------------------------------------------------------ checks

const STORED_ONLY: &[(&str, &[&str])] = &[
    ("messageStarted", &["model"]),
    ("partEnd", &["provider", "text"]),
    ("toolCall", &["provider"]),
    ("messageEnded", &["finishKind"]),
    (
        "toolResult",
        &[
            "modelCopy",
            "action",
            "gate",
            "gateFailure",
            "memory",
            "at",
            "stoppedByUser",
        ],
    ),
    (
        "gateStarted",
        &[
            "configHash",
            "gateRetries",
            "escalation",
            "startedAt",
            "tree",
            "filesChanged",
        ],
    ),
    ("gateCardAnswered", &["at"]),
    ("planProposed", &["callId"]),
    ("autoVerdict", &["actionKey", "summary"]),
    ("userMessage", &["queueId"]),
    ("userMessage", &["author"]),
    ("taskFinished", &["taskRecord"]),
    ("taskDiscarded", &["taskRecord"]),
    ("reviewCard", &["riskyPaths"]),
    ("harnessNote", &["base", "after", "folder"]),
    ("historySummarised", &["wordsTokens", "taskStart"]),
    ("summaryFailed", &["calledTool"]),
];

/// A stored record as its event: `v`, `seq`, `storedAt` and stored-only fields removed.
pub fn as_event(record: &Value) -> Value {
    let mut r = record.as_object().cloned().unwrap_or_default();
    r.remove("v");
    r.remove("seq");
    r.remove("storedAt");
    let kind = r
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    for (k, fields) in STORED_ONLY {
        if *k == kind {
            for f in *fields {
                r.remove(*f);
            }
        }
    }
    Value::Object(r)
}

/// SP: stored records equal the notifications one to one and `seq` has no gap (M5, S9); `events` may be the chat's tail.
#[track_caller]
pub fn store_parity(records: &[Value], events: &[(u64, Value)]) {
    for (i, r) in records.iter().enumerate() {
        assert_eq!(
            r["seq"].as_u64(),
            Some(i as u64 + 1),
            "seq gap at record {i}: {r}"
        );
    }
    assert!(records.len() >= events.len(), "more events than records");
    let tail = &records[records.len() - events.len()..];
    for (r, (seq, e)) in tail.iter().zip(events) {
        assert_eq!(r["seq"].as_u64(), Some(*seq), "seq mismatch: {r} vs {e}");
        assert_eq!(&as_event(r), e, "record {seq} differs from its event");
        for (_, fields) in STORED_ONLY {
            for f in *fields {
                if e["type"] == "textDelta" && *f == "text" {
                    continue;
                }
                let leaked = STORED_ONLY
                    .iter()
                    .any(|(k, fs)| e["type"] == *k && fs.contains(f));
                assert!(
                    !(leaked && e.get(*f).is_some()),
                    "stored-only {f} sent: {e}"
                );
            }
        }
    }
}

/// Checks how a run's events end; answers where its body ends.
#[track_caller]
fn run_end(ev: &[&Value]) -> usize {
    let (last, before) = (ev[ev.len() - 1], ev[ev.len() - 2]);
    assert_eq!(last["type"], "taskState");
    if last["state"] == "stopped" {
        assert_eq!(before["type"], "error", "{ev:#?}");
        assert_eq!(before["kind"], last["reason"], "H6");
    } else if last["state"] == "finished" {
        assert_eq!(before["type"], "taskFinished", "{ev:#?}");
        assert_eq!(before["by"], "harness", "AO2: {ev:#?}");
        return ev.len() - 2;
    } else {
        assert_eq!(last["state"], "waiting");
        assert!(last.get("reason").is_none());
    }
    ev.len() - 1
}

/// EG: the G3 grammar over one run's events, with P1.5's `resumed` start, `cancelRequested` and interrupted ends (W1, W4, W21), and svapna's close of a task that only answered (P2.5 AO2).
#[track_caller]
pub fn grammar(events: &[(u64, Value)]) {
    let ev: Vec<&Value> = events.iter().map(|(_, e)| e).collect();
    let ty = |e: &Value| e["type"].as_str().unwrap_or_default().to_owned();
    let resumed = ty(ev[0]) == "resumed";
    assert!(ty(ev[0]) == "userMessage" || resumed, "{ev:#?}");
    assert!(
        ty(ev[1]) == "taskState" && ev[1]["state"] == "running",
        "{ev:#?}"
    );
    let body_start = if resumed {
        assert_eq!(ty(ev[2]), "harnessNote", "a resume's note: {ev:#?}");
        3
    } else {
        2
    };
    let mut open: Option<String> = None;
    let mut calls: Vec<String> = Vec::new();
    let mut answered = 0;
    let mut last_part: i64 = -1;
    let mut closed_parts: Vec<i64> = Vec::new();
    for e in &ev[body_start..run_end(&ev)] {
        let t = ty(e);
        match t.as_str() {
            "cancelRequested" => {}
            "messageStarted" => {
                assert!(open.is_none(), "nested message: {ev:#?}");
                assert_eq!(
                    answered,
                    calls.len(),
                    "unanswered calls before a new message: {ev:#?}"
                );
                assert_eq!(e["role"], "model");
                open = e["messageId"].as_str().map(str::to_owned);
                calls.clear();
                answered = 0;
                last_part = -1;
                closed_parts.clear();
            }
            "textDelta" | "partEnd" | "toolCall" => {
                let id = open
                    .as_deref()
                    .unwrap_or_else(|| panic!("{t} outside a message: {ev:#?}"));
                assert_eq!(e["messageId"], id);
                let p = e["partIndex"].as_i64().expect("partIndex");
                assert!(p >= last_part, "partIndex went back: {ev:#?}");
                assert!(
                    !closed_parts.contains(&p),
                    "part {p} used after it closed: {ev:#?}"
                );
                last_part = p;
                if t != "textDelta" {
                    closed_parts.push(p);
                }
                if t == "toolCall" {
                    calls.push(e["callId"].as_str().expect("callId").to_owned());
                }
            }
            "retrying" => assert!(
                open.is_some() && last_part == -1,
                "retrying after a part: {ev:#?}"
            ),
            "messageEnded" => {
                assert_eq!(open.as_deref(), e["messageId"].as_str(), "{ev:#?}");
                open = None;
            }
            "toolResult" => {
                assert!(open.is_none(), "result inside a message: {ev:#?}");
                assert_eq!(
                    e["callId"].as_str(),
                    calls.get(answered).map(String::as_str),
                    "results out of order: {ev:#?}"
                );
                answered += 1;
                let d = e["display"].as_str().expect("display");
                assert!(
                    !d.is_empty() && !d.contains('\n') && !d.contains('\r'),
                    "display: {d:?}"
                );
            }
            "layer1Reask" => {
                assert_eq!(answered, calls.len(), "reask before every result: {ev:#?}");
            }
            "error" => assert_eq!(answered, calls.len(), "error before every result: {ev:#?}"),
            other => panic!("unexpected {other} mid-run: {ev:#?}"),
        }
    }
    assert!(open.is_none());
    assert_eq!(answered, calls.len(), "a call has no result: {ev:#?}");
}

/// PV: Gemini's pairing rules over one request body (N6).
pub fn pairing(body: &Value) -> Result<(), String> {
    let contents = body["contents"].as_array().ok_or("no contents")?;
    if contents.is_empty() {
        return Err("empty contents".into());
    }
    if contents[0]["role"] != "user" {
        return Err("does not start with user".into());
    }
    for (i, c) in contents.iter().enumerate() {
        let parts = c["parts"]
            .as_array()
            .ok_or(format!("content {i} has no parts"))?;
        if parts.is_empty() {
            return Err(format!("content {i} is empty"));
        }
        for p in parts {
            if p.get("text").is_some_and(|t| t == "") && p.get("thoughtSignature").is_none() {
                return Err(format!("content {i}: an empty text part with no signature"));
            }
        }
        let calls: Vec<&Value> = parts.iter().filter_map(|p| p.get("functionCall")).collect();
        let responses_here = parts.iter().any(|p| p.get("functionResponse").is_some());
        if c["role"] == "model" && responses_here {
            return Err(format!("content {i}: a model content with a response"));
        }
        if c["role"] == "user" && responses_here {
            let prev = i.checked_sub(1).map(|j| &contents[j]);
            let has_calls = prev.is_some_and(|p| {
                p["role"] == "model"
                    && p["parts"]
                        .as_array()
                        .is_some_and(|ps| ps.iter().any(|x| x.get("functionCall").is_some()))
            });
            if !has_calls {
                return Err(format!("content {i}: responses with no calls before them"));
            }
        }
        if !calls.is_empty() {
            if c["role"] != "model" {
                return Err(format!("content {i}: calls in a {} content", c["role"]));
            }
            let next = contents
                .get(i + 1)
                .ok_or(format!("content {i}: calls with nothing after them"))?;
            let resp: Vec<&Value> = next["parts"].as_array().map_or_default(|ps| {
                ps.iter()
                    .filter_map(|p| p.get("functionResponse"))
                    .collect()
            });
            if next["role"] != "user" || resp.len() != calls.len() {
                return Err(format!(
                    "content {i}: {} calls, {} responses next",
                    calls.len(),
                    resp.len()
                ));
            }
            for (fc, fr) in calls.iter().zip(&resp) {
                if fc["name"] != fr["name"] {
                    return Err(format!(
                        "content {i}: response {} for call {}",
                        fr["name"], fc["name"]
                    ));
                }
                if let Some(id) = fc.get("id")
                    && fr.get("id") != Some(id)
                {
                    return Err(format!(
                        "content {i}: response id {:?} for call id {id}",
                        fr.get("id")
                    ));
                }
                let r = &fr["response"];
                let ok = r.as_object().is_some_and(|m| {
                    m.len() == 1
                        && (m.contains_key("output")
                            || m.get("error").is_some_and(Value::is_string))
                });
                if !ok {
                    return Err(format!("content {i}: response shape {r}"));
                }
            }
        }
    }
    Ok(())
}

/// The encodings of the key a sweep looks for.
pub fn encodings(key: &str) -> Vec<Vec<u8>> {
    use std::fmt::Write as _;
    let mut hex = String::new();
    let mut pct = String::new();
    let mut ju = String::new();
    let mut utf16 = Vec::new();
    for b in key.bytes() {
        let _ = write!(hex, "{b:02x}");
        let _ = write!(pct, "%{b:02X}");
        let _ = write!(ju, "\\u{:04x}", u32::from(b));
        utf16.extend_from_slice(&[b, 0]);
    }
    vec![
        key.as_bytes().to_vec(),
        key.to_lowercase().into_bytes(),
        hex.to_uppercase().into_bytes(),
        hex.into_bytes(),
        pct.into_bytes(),
        ju.into_bytes(),
        utf16,
    ]
}

pub fn holds(haystack: &[u8], key: &str) -> bool {
    encodings(key)
        .iter()
        .any(|e| haystack.windows(e.len()).any(|w| w == e.as_slice()))
}

/// CS: the key is in no file under home and no request body or path.
#[track_caller]
pub fn sweep(home: &Path, key: &str, requests: &[Req]) {
    for (path, bytes) in all_files(home) {
        assert!(!holds(&bytes, key), "the key is in {}", path.display());
    }
    for r in requests {
        assert!(
            !holds(&r.raw, key) && !r.path.contains(key),
            "the key is in a request body or path"
        );
    }
}

pub fn all_files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(bytes) = std::fs::read(&p) {
                out.push((p, bytes));
            }
        }
    }
    out
}

/// The event types of a run, for compact assertions.
pub fn types(events: &[(u64, Value)]) -> Vec<String> {
    events
        .iter()
        .map(|(_, e)| e["type"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// The events of one type.
pub fn of_type<'a>(events: &'a [(u64, Value)], t: &str) -> Vec<&'a Value> {
    events
        .iter()
        .map(|(_, e)| e)
        .filter(|e| e["type"] == t)
        .collect()
}

/// A JSON object from a value.
pub fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// How every stub of an earlier task's value begins (task-boundary CB4).
pub const SHORTENED_PREFIX: &str = "[shortened by svapna:";

/// Whether `b` is `a` with zero or more values replaced by CB4 stubs, keys and order otherwise unchanged.
pub fn shortened_from(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (_, Value::String(s)) if s.starts_with(SHORTENED_PREFIX) => true,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| shortened_from(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((kp, p), (kq, q))| kp == kq && shortened_from(p, q))
        }
        _ => false,
    }
}

/// C3+ (P1.5 C3 as amended by task-boundary CB6): every field but `contents` equal, `store: false` in both (T-GV-14); `a`'s contents a prefix of `b`'s, element by element, where a pair across a task boundary (a new user text content after `a`'s history) may show earlier values as CB4 stubs.
#[track_caller]
pub fn c3_plus(a: &Value, b: &Value, label: &str) {
    let strip = |v: &Value| {
        let mut m = obj(v);
        m.remove("contents");
        m
    };
    assert_eq!(strip(a), strip(b), "{label}: C3 fields");
    assert_eq!(a["store"], json!(false), "{label}: GS1: no store false");
    assert!(a.get("cacheControl").is_none(), "{label}: T-CW-05");
    let ca = a["contents"].as_array().cloned().unwrap_or_default();
    let cb = b["contents"].as_array().cloned().unwrap_or_default();
    assert!(ca.len() <= cb.len(), "{label}: C3: the history shrank");
    if cb[..ca.len()] == ca[..] {
        return;
    }
    let new_message = cb[ca.len()..]
        .iter()
        .any(|c| c["role"] == "user" && c["parts"][0]["text"].is_string());
    assert!(
        new_message,
        "{label}: C3: contents changed within a task (CB7)"
    );
    for (i, (x, y)) in ca.iter().zip(&cb).enumerate() {
        assert!(
            shortened_from(x, y),
            "{label}: C3+: contents[{i}] is not the earlier content shortened"
        );
    }
}
