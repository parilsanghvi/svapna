//! Shared harness for the A2 provider tests: the A2 fixtures, the Gemini client over the fake transport, the paused clock.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, CallRequest, DecideQuestion, DecideRequest, DecideResponse, Event, FakeExchange,
    FakeResponse, FakeTransport, Fixture, GeminiOptions, GeminiParts, GeminiProvider, HttpRequest,
    HttpResponse, Jitter, KeyEntry, KeyStore as _, MemoryKeyStore, Message, Part, Provider as _,
    ProviderError, RecordedRequest, RetryPolicy, Role, TokioClock, Transport, TransportError,
    Usage,
};
use svapna_store::{Pass, unchecked_place_for_tests};

/// A pass that no check gave.
pub fn pass() -> Pass {
    unchecked_place_for_tests().1
}

/// The strong default and the light default (A2 R1).
pub const STRONG: &str = "gemini-helium";
pub const LIGHT: &str = "gemini-decision-2";
/// The defaults before 19 Dec 2026; the recorded fixtures hold them.
pub const OLD_STRONG: &str = "gemini-4-hydrogen";
pub const OLD_LIGHT: &str = "gemini-decision-1";

/// L2's question ids, in order: the ten dangerous classes in T2's order, then `ordinaryInClone`.
pub const LIGHT_IDS: [&str; 11] = [
    "publishing",
    "sendingDataOut",
    "fetching",
    "listenerBeyondLoopback",
    "mcpCalls",
    "loggedInAuthority",
    "sharedSystems",
    "elevation",
    "machineState",
    "otherProcesses",
    "ordinaryInClone",
];

/// The repo root.
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The A2 fixtures folder (F1).
pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("a2")
        .join("fixtures")
}

/// Loads `tests/a2/fixtures/<name>.json`.
pub fn fixture(name: &str) -> Fixture {
    let path = fixtures_dir().join(format!("{name}.json"));
    Fixture::load(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

/// The fixture's response as a scripted exchange, chunks as recorded.
pub fn respond(name: &str) -> FakeExchange {
    FakeExchange::from(&fixture(name))
}

/// The fixture's response body, parsed.
pub fn body_value(name: &str) -> Value {
    serde_json::from_str(&fixture(name).body()).expect("fixture body is JSON")
}

/// A response with this status and one body chunk.
pub fn raw(status: u16, body: &str) -> FakeExchange {
    steps(status, &[], body)
}

/// A response with headers and one body chunk (none when empty).
pub fn steps(status: u16, headers: &[(&str, &str)], body: &str) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        body: if body.is_empty() {
            Vec::new()
        } else {
            vec![BodyStep::Chunk(body.as_bytes().to_vec())]
        },
    })
}

/// `exchange` after `seconds` on the paused clock (C6's slow response).
pub fn after(seconds: f64, exchange: FakeExchange) -> FakeExchange {
    FakeExchange::After(Duration::from_secs_f64(seconds), Box::new(exchange))
}

/// The fixture's JSON body changed by `edit`, with the fixture's status.
pub fn edited(name: &str, edit: impl FnOnce(&mut Value)) -> FakeExchange {
    let mut body = body_value(name);
    edit(&mut body);
    raw(fixture(name).response.status, &body.to_string())
}

/// A per-minute 429 with `retryDelay` `seconds`, or with no delay at all (P1.3 E2).
pub fn rate_minute(seconds: Option<f64>) -> FakeExchange {
    match seconds {
        Some(s) => edited("synthetic-decide-429-per-minute", |b| {
            b["error"]["details"][1]["retryDelay"] = json!(format!("{s}s"));
        }),
        None => respond("synthetic-decide-429-per-minute-no-delay"),
    }
}

/// A per-day 429.
pub fn rate_day() -> FakeExchange {
    respond("synthetic-decide-429-per-day")
}

/// A 429 that names no window.
pub fn rate_unclassified() -> FakeExchange {
    respond("synthetic-decide-429-unclassifiable")
}

/// One SSE event holding `value` (CRLF, as Gemini sends).
pub fn event(value: &Value) -> String {
    format!("data: {value}\r\n\r\n")
}

/// A 200 SSE answer: one text part, `STOP`, usage.
pub fn sse_text(text: &str) -> FakeExchange {
    let chunk = json!({
        "candidates": [{ "content": { "parts": [{ "text": text }], "role": "model" }, "finishReason": "STOP", "index": 0 }],
        "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 2, "totalTokenCount": 12 },
        "modelVersion": STRONG
    });
    raw(200, &event(&chunk))
}

/// A non-streaming body replayed as one stream event, byte for byte (F1): every line is a `data:` line.
pub fn one_event(body: &str) -> String {
    let mut out = String::new();
    for line in body.split('\n') {
        out.push_str("data: ");
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out
}

/// A fresh key-shaped canary built at run time, so no key-shaped literal is in source (P1.3 F3).
pub fn canary_key() -> String {
    let a = uuid::Uuid::now_v7().simple().to_string();
    let b = uuid::Uuid::now_v7().simple().to_string();
    let tail: String = format!("{a}{b}").chars().rev().take(33).collect();
    format!("{}{}{tail}-_", "AI", "za")
}

/// The in-memory key entry these tests use.
pub fn entry() -> KeyEntry {
    KeyEntry::gemini("a2a2a2a2a2a2")
}

/// Jitter that always gives half the window.
#[derive(Debug, Default)]
pub struct Half;

impl Jitter for Half {
    fn sample(&self, max_seconds: f64) -> f64 {
        max_seconds / 2.0
    }
}

/// A transport that notes the paused-clock time of every send, then hands the request to the fake.
struct Timed {
    fake: FakeTransport,
    start: tokio::time::Instant,
    times: Arc<Mutex<Vec<Duration>>>,
}

impl Transport for Timed {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.times
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(self.start.elapsed());
        self.fake.send(request)
    }
}

/// The real Gemini client over the fake transport, with a stored canary key.
pub struct Dh {
    pub provider: GeminiProvider,
    pub fake: FakeTransport,
    pub key: String,
    start: tokio::time::Instant,
    times: Arc<Mutex<Vec<Duration>>>,
}

impl Dh {
    pub fn new(script: Vec<FakeExchange>) -> Self {
        Self::with_options(script, GeminiOptions::default())
    }

    pub fn with_options(script: Vec<FakeExchange>, options: GeminiOptions) -> Self {
        let fake = FakeTransport::with_script(script);
        let keys = MemoryKeyStore::new();
        let key = canary_key();
        keys.set(&entry(), &key.clone().into()).expect("set key");
        let start = tokio::time::Instant::now();
        let times = Arc::new(Mutex::new(Vec::new()));
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(Timed {
                fake: fake.clone(),
                start,
                times: Arc::clone(&times),
            }),
            keys: Arc::new(keys),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(Half),
            options,
        });
        Self {
            provider,
            fake,
            key,
            start,
            times,
        }
    }

    /// Seconds since the harness was built, on the paused clock.
    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// Paused-clock times of every send, in seconds.
    pub fn send_times(&self) -> Vec<f64> {
        self.times
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(Duration::as_secs_f64)
            .collect()
    }

    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.fake.requests()
    }

    /// One `decide` call to its end: the result, the usage, and the time it ended.
    pub async fn decide(
        &self,
        request: DecideRequest,
    ) -> (Result<DecideResponse, ProviderError>, Usage, f64) {
        let decide = self.provider.decide(request, pass());
        let result = decide.future.await;
        (result, decide.usage.get(), self.now())
    }

    /// One chat call to its end: the events, the usage, and the time it ended.
    pub async fn call(&self, request: CallRequest) -> (Vec<Event>, Usage, f64) {
        let call = self.provider.call(request, pass());
        let events = call.events.collect().await;
        (events, call.usage.get(), self.now())
    }
}

/// Questions with these ids, each asking `q <id>`.
pub fn questions(ids: &[&str]) -> Vec<DecideQuestion> {
    ids.iter()
        .map(|id| DecideQuestion {
            id: (*id).to_owned(),
            text: format!("Is this {id}?"),
        })
        .collect()
}

/// A light-shaped `decide` request: the decision model, L2's 11 ids.
pub fn light_request(retry: RetryPolicy, deadline_seconds: u64) -> DecideRequest {
    DecideRequest {
        model: LIGHT.to_owned(),
        input: "{\"v\":1}".to_owned(),
        questions: questions(&LIGHT_IDS),
        retry,
        deadline: Duration::from_secs(deadline_seconds),
    }
}

/// A chat request to the strong default.
pub fn chat_request(retry: RetryPolicy, deadline_seconds: Option<u64>) -> CallRequest {
    CallRequest {
        model: STRONG.to_owned(),
        system: "You are svapna's judge.".to_owned(),
        messages: vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "<judge_input>\n{}\n</judge_input>".to_owned(),
                provider: None,
            }],
        }],
        tools: Vec::new(),
        retry,
        deadline: deadline_seconds.map(Duration::from_secs),
        thinking_level: Some("medium".to_owned()),
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

/// The final event's error, if the call failed.
pub fn error_of(events: &[Event]) -> Option<ProviderError> {
    match events.last() {
        Some(Event::Error(e)) => Some(e.clone()),
        _ => None,
    }
}

/// The text of every `textDelta`, joined.
pub fn text_of(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::TextDelta { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Approximate float equality, to the microsecond.
pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Whether `text` holds a key-shaped string or a real-looking project number (P1.3 F3's patterns).
pub fn f3_finding(text: &str) -> bool {
    let bytes = text.as_bytes();
    let key_char = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let prefix = format!("{}{}", "AI", "za");
    for (i, _) in text.match_indices(&prefix) {
        let tail = &bytes[i + 4..];
        if tail.len() >= 35 && tail[..35].iter().all(|b| key_char(*b)) {
            return true;
        }
    }
    for (i, _) in text.match_indices("projects/") {
        let digits: String = text[i + 9..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() && digits != "000000000000" {
            return true;
        }
    }
    for name in ["project_number", "projectNumber"] {
        for (i, _) in text.match_indices(name) {
            let rest: String = text[i + name.len()..]
                .chars()
                .skip_while(|c| matches!(c, '"' | '\\' | ':' | '=' | ' ' | '\''))
                .take_while(char::is_ascii_digit)
                .collect();
            if !rest.is_empty() && rest != "0" {
                return true;
            }
        }
    }
    false
}
