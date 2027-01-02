//! The live sender over a scripted transport: the prices typed by hand, a list of money in a temp folder, a clock the test sets, and what the list held at each send.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};

pub use crate::fixture::Root;
use crate::live::{Ledger, Live, Marks, Task};
pub use crate::support::{Reply, Req, Step, Tt, chunk, text};

pub const CANARY: &str = "CANARY-key-5e21c07b";
pub const CHAT: &str = "gemini-helium";
pub const JUDGE: &str = "gemini-decision-2";

/// Billionths of a dollar a token: $1.875 (input that is written to the cache), $0.075 and $7.50 per 1M.
pub const IN: u64 = 1_875;
pub const CACHED: u64 = 75;
pub const OUT: u64 = 7_500;
pub const RUN: u64 = 250_000_000;
pub const MONTH: u64 = 2_000_000_000;

/// The most a call with 1,000 counted input tokens can cost.
pub const TOKENS: u64 = 1_000;
pub const MOST: u64 = 1_875_000 + 8_192 * 7_500;

pub fn temp(label: &str) -> Root {
    Root::in_base(&std::env::temp_dir(), &format!("look-{label}"))
}

/// Answers the free count, then the scripted replies in order; keeps the list's text as it was at each send.
#[derive(Clone)]
pub struct Fake {
    pub tt: Tt,
    pub list: PathBuf,
    at_send: Arc<Mutex<Vec<(String, String)>>>,
}

impl Fake {
    pub fn new(list: &Path, tokens: u64) -> Self {
        let fake = Self {
            tt: Tt::default(),
            list: list.to_owned(),
            at_send: Arc::default(),
        };
        fake.count(Reply::error(200, &json!({ "totalTokens": tokens })));
        fake
    }

    /// The answer to every count from now on.
    pub fn count(&self, reply: Reply) {
        self.tt.route(move |body| {
            body.get("generateContentRequest")
                .is_some()
                .then(|| reply.clone())
        });
    }

    /// Every request but the free counts.
    pub fn sent(&self) -> Vec<Req> {
        let all = self.tt.requests().into_iter();
        all.filter(|r| !r.path.contains(":countTokens")).collect()
    }

    /// The list's lines on the disk when each paid request went out.
    pub fn lists_at_send(&self) -> Vec<Vec<Value>> {
        let all = self.at_send.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter()
            .filter(|(path, _)| !path.contains(":countTokens"))
            .map(|(_, list)| parse(list))
            .collect()
    }
}

impl Transport for Fake {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let list = std::fs::read_to_string(&self.list).unwrap_or_default();
        self.at_send
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((request.path.clone(), list));
        self.tt.send(request)
    }
}

pub fn parse(list: &str) -> Vec<Value> {
    list.lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

/// A line of an earlier call; `cost` `None` is a call whose real cost never came.
pub fn line(at: &str, run: &str, most: u64, cost: Option<u64>) -> Value {
    json!({ "at": at, "run": run, "task": "earlier", "model": CHAT, "mostNanoUsd": most, "costNanoUsd": cost })
}

/// How a rig starts.
pub struct Setup {
    pub at: &'static str,
    pub run: &'static str,
    pub task: &'static str,
    pub lines: Vec<Value>,
    pub tokens: u64,
    pub marks: Vec<(&'static str, String)>,
    pub secrets: Vec<(&'static str, String)>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            at: "2026-12-25T10:00:00Z",
            run: "this-run",
            task: "explain-1",
            lines: Vec::new(),
            tokens: TOKENS,
            marks: Vec::new(),
            secrets: vec![("the key", CANARY.to_owned())],
        }
    }
}

pub fn marks(of: &[(&str, String)]) -> Marks {
    let own = of.iter().map(|(m, f)| ((*m).to_owned(), f.clone()));
    Marks::new(own.collect())
}

/// One live sender on one list.
pub struct Rig {
    // First, so the list's lock is free before the folder goes.
    pub live: Option<Live<Fake>>,
    pub root: Root,
    pub list: PathBuf,
    pub saved: PathBuf,
    pub fake: Fake,
    pub clock: Arc<Mutex<String>>,
}

impl Rig {
    pub fn new(label: &str) -> Self {
        Self::with(label, Setup::default())
    }

    pub fn with(label: &str, setup: Setup) -> Self {
        let root = temp(label);
        let list = root.path.join("spend.jsonl");
        if !setup.lines.is_empty() {
            let text: String = setup.lines.iter().map(|l| format!("{l}\n")).collect();
            std::fs::write(&list, text).expect("list");
        }
        let fake = Fake::new(&list, setup.tokens);
        let mut rig = Self {
            saved: root.path.join("live-answers.json"),
            root,
            list,
            fake,
            clock: Arc::new(Mutex::new(setup.at.to_owned())),
            live: None,
        };
        rig.open(setup.run, setup.task, &setup.marks, setup.secrets);
        rig
    }

    /// Ends the task's process and starts another on the same list.
    pub fn next(&mut self, run: &str, task: &str) {
        self.live = None;
        self.open(run, task, &[], vec![("the key", CANARY.to_owned())]);
    }

    fn open(
        &mut self,
        run: &str,
        task: &str,
        of: &[(&str, String)],
        secrets: Vec<(&'static str, String)>,
    ) {
        let clock = Arc::clone(&self.clock);
        let now = move || clock.lock().expect("clock").clone();
        let ledger = Ledger::open(&self.list, run, task, Box::new(now)).expect("the list");
        let task = Task {
            ledger,
            marks: marks(of),
            saved: self.saved.clone(),
            fingerprint: "f1".to_owned(),
            secrets,
        };
        self.live = Some(Live::new(self.fake.clone(), task));
    }

    pub fn live(&self) -> &Live<Fake> {
        self.live.as_ref().expect("a live sender")
    }

    pub async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.live().send(request).await
    }

    /// Sends a chat request and reads its answer to the end; `None` when nothing was sent on.
    pub async fn chat(&self) -> Option<(u16, String)> {
        let response = self.send(chat(CHAT, &json!({}))).await.ok()?;
        let (status, body, _) = drain(response).await;
        Some((status, body))
    }

    pub fn lines(&self) -> Vec<Value> {
        parse(&std::fs::read_to_string(&self.list).unwrap_or_default())
    }

    pub fn costs(&self) -> Vec<Value> {
        let lines = self.lines().into_iter();
        lines.map(|l| l["costNanoUsd"].clone()).collect()
    }

    /// Why the task stopped, as the script reads it.
    pub fn stop(&self) -> String {
        std::fs::read_to_string(self.root.path.join("live-stop.txt")).unwrap_or_default()
    }

    pub fn saved_text(&self) -> Option<String> {
        std::fs::read_to_string(&self.saved).ok()
    }
}

/// A streamed chat request; `extra` is laid over the body.
pub fn chat(model: &str, extra: &Value) -> HttpRequest {
    let mut body = json!({
        "contents": [{ "role": "user", "parts": [{ "text": "Explain src/print.js to me." }] }],
        "systemInstruction": { "parts": [{ "text": "You are svapna." }] },
    });
    for (k, v) in extra.as_object().into_iter().flatten() {
        body[k] = v.clone();
    }
    HttpRequest {
        method: "POST".to_owned(),
        path: format!("/v1/models/{model}:streamGenerateContent?alt=sse"),
        api_key: svapna_protocol::Secret::new(CANARY.to_owned()),
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    }
}

/// A judge's request to the Decisions API.
pub fn decide(input: &str) -> HttpRequest {
    HttpRequest {
        method: "POST".to_owned(),
        path: "/v1beta/decisions".to_owned(),
        api_key: svapna_protocol::Secret::new(CANARY.to_owned()),
        headers: Vec::new(),
        body: json!({ "model": JUDGE, "input": input, "questions": {} })
            .to_string()
            .into_bytes(),
    }
}

/// The status, the whole body, and how it ended.
pub async fn drain(mut response: HttpResponse) -> (u16, String, Result<(), TransportError>) {
    let mut all = Vec::new();
    let end = loop {
        match response.body.next_chunk().await {
            Ok(Some(bytes)) => all.extend(bytes),
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    let body = String::from_utf8_lossy(&all).into_owned();
    (response.status, body, end)
}

pub fn usage(prompt: u64, cached: u64, candidates: u64, thoughts: u64) -> Value {
    json!({
        "promptTokenCount": prompt, "cachedContentTokenCount": cached,
        "candidatesTokenCount": candidates, "thoughtsTokenCount": thoughts,
    })
}

/// A last event with this usage.
pub fn last(usage: &Value) -> Value {
    let mut c = chunk(&[], Some("STOP"));
    c["usageMetadata"] = usage.clone();
    c
}

/// An answer of one text and this usage.
pub fn answer(say: &str, usage: &Value) -> Reply {
    Reply::sse(&[chunk(&[text(say)], None), last(usage)])
}

/// Fails with every broken row, not only the first.
#[track_caller]
pub fn none(bad: &[String]) {
    assert!(bad.is_empty(), "{} broken:\n{}", bad.len(), bad.join("\n"));
}
