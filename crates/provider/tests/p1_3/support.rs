//! Shared harness for the P1.3 provider tests; nothing here touches the network or the OS key store.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, CallRequest, Event, FakeExchange, FakeResponse, FakeTransport, Fixture,
    GeminiOptions, GeminiParts, GeminiProvider, HttpRequest, HttpResponse, Jitter, KeyEntry,
    KeyStore as _, MemoryKeyStore, Message, Part, Provider as _, RecordedRequest, RetryReason,
    Role, TokioClock, Transport, TransportError, Usage,
};
use svapna_store::{Looked, Pass, unchecked_place_for_tests};

/// The default wake model.
pub const MODEL: &str = "gemini-helium";

/// The API path prefix every request uses (gemini-v1-store GV1); `/v1beta/models/` if GK1 fails.
pub const PFX: &str = "/v1/models/";

/// A pass that no check gave.
pub fn pass() -> Pass {
    unchecked_place_for_tests().1
}

/// A look that no check gave.
pub fn looked() -> Looked {
    pass().looked()
}

/// The fixtures folder.
pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

/// Loads `tests/fixtures/<name>.json`.
pub fn fixture(name: &str) -> Fixture {
    let path = fixtures_dir().join(format!("{name}.json"));
    Fixture::load(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

/// The fixture's response as a scripted exchange, chunks as recorded.
pub fn respond(name: &str) -> FakeExchange {
    FakeExchange::from(&fixture(name))
}

/// A response with these body chunks.
pub fn raw(status: u16, chunks: &[&str]) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: vec![],
        body: chunks
            .iter()
            .map(|c| BodyStep::Chunk(c.as_bytes().to_vec()))
            .collect(),
    })
}

/// A response with these body steps and headers.
pub fn steps(status: u16, headers: &[(&str, &str)], body: Vec<BodyStep>) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        body,
    })
}

/// One SSE event line for a JSON value (CRLF, as Gemini sends).
pub fn event(value: &Value) -> String {
    format!("data: {value}\r\n\r\n")
}

/// A 200 SSE response, one chunk per value.
pub fn sse(values: &[Value]) -> FakeExchange {
    let chunks: Vec<String> = values.iter().map(event).collect();
    let refs: Vec<&str> = chunks.iter().map(String::as_str).collect();
    raw(200, &refs)
}

/// A Gemini stream chunk with these parts, an optional finish reason and optional usage.
pub fn chunk(parts: &Value, finish: Option<&str>, usage: Option<&Value>) -> Value {
    let mut candidate = json!({ "content": { "parts": parts, "role": "model" }, "index": 0 });
    if let Some(f) = finish {
        candidate["finishReason"] = json!(f);
    }
    let mut c = json!({ "candidates": [candidate], "modelVersion": "gemini-4-hydrogen-001" });
    if let Some(u) = usage {
        c["usageMetadata"] = u.clone();
    }
    c
}

/// A fixture's SSE `data` values, parsed independently of the provider's reader.
pub fn data_values(fixture: &Fixture) -> Vec<Value> {
    fixture
        .body()
        .replace("\r\n", "\n")
        .split("\n\n")
        .filter_map(|block| {
            let data: Vec<&str> = block
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(str::trim_start)
                .collect();
            (!data.is_empty()).then(|| serde_json::from_str(&data.join("\n")).expect("data json"))
        })
        .collect()
}

/// The fixture's error body, parsed.
pub fn error_body(name: &str) -> Value {
    serde_json::from_str(&fixture(name).body()).expect("error body json")
}

/// The fixture's response with its JSON body changed by `edit`, as one chunk (V24).
pub fn variant(name: &str, edit: impl FnOnce(&mut Value)) -> FakeExchange {
    let f = fixture(name);
    let mut body = error_body(name);
    edit(&mut body);
    raw(f.response.status, &[&body.to_string()])
}

/// The fixture's SSE body with its data values changed by `edit`, one chunk per value (V24).
pub fn sse_variant(name: &str, edit: impl FnOnce(&mut Vec<Value>)) -> FakeExchange {
    let mut values = data_values(&fixture(name));
    edit(&mut values);
    sse(&values)
}

/// A fresh key-shaped canary built at run time, so no key-shaped literal is in source (F3).
pub fn canary_key() -> String {
    let a = uuid::Uuid::now_v7().simple().to_string();
    let b = uuid::Uuid::now_v7().simple().to_string();
    let tail: String = format!("{a}{b}").chars().rev().take(33).collect();
    format!("{}{}{tail}-_", "AI", "za")
}

/// Every encoding of `key` the leak sweeps look for (Conventions).
pub fn key_encodings(key: &str) -> Vec<String> {
    use std::fmt::Write as _;
    let mut out = vec![key.to_owned(), key.to_lowercase()];
    let mut url = String::new();
    let mut hex_lower = String::new();
    let mut utf16 = String::new();
    let mut json_u = String::new();
    for b in key.bytes() {
        if b.is_ascii_alphanumeric() {
            url.push(char::from(b));
        } else {
            let _ = write!(url, "%{b:02X}");
        }
        let _ = write!(hex_lower, "{b:02x}");
        utf16.push(char::from(b));
        utf16.push('\0');
        let _ = write!(json_u, "\\u{:04x}", u32::from(b));
    }
    out.push(url);
    out.push(hex_lower.to_uppercase());
    out.push(hex_lower);
    out.push(utf16);
    out.push(json_u);
    // base64 at all three byte offsets: each encoding's middle part is stable whatever precedes it.
    for offset in 0..3 {
        let padded = format!("{}{key}", "x".repeat(offset));
        let encoded = base64(padded.as_bytes());
        let skip = (offset * 4).div_ceil(3) + 1;
        let stable: String = encoded.chars().skip(skip).take(40).collect();
        out.push(stable);
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..=c.len() {
            let index = usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0);
            out.push(char::from(T[index]));
        }
    }
    out
}

/// The encoding of `key` found in `text`, if any.
pub fn leak(text: &str, key: &str) -> Option<String> {
    key_encodings(key)
        .into_iter()
        .find(|e| text.contains(e.as_str()))
}

/// The fixed test entry used by these provider tests (in-memory only).
pub fn entry() -> KeyEntry {
    KeyEntry::gemini("0123456789ab")
}

/// Jitter that returns a fixed fraction of each window and records the windows asked for.
#[derive(Debug, Default)]
pub struct ScriptJitter {
    fraction: Mutex<f64>,
    windows: Mutex<Vec<f64>>,
}

impl ScriptJitter {
    pub fn new(fraction: f64) -> Self {
        Self {
            fraction: Mutex::new(fraction),
            windows: Mutex::new(Vec::new()),
        }
    }

    pub fn windows(&self) -> Vec<f64> {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Jitter for ScriptJitter {
    fn sample(&self, max_seconds: f64) -> f64 {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(max_seconds);
        *self.fraction.lock().unwrap_or_else(PoisonError::into_inner) * max_seconds
    }
}

/// A transport that records the paused-clock time of each send, then hands the request to the fake.
pub struct Timed {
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

/// One provider under test with its parts.
pub struct H {
    pub provider: GeminiProvider,
    pub fake: FakeTransport,
    pub keys: MemoryKeyStore,
    pub key: String,
    pub jitter: Arc<ScriptJitter>,
    times: Arc<Mutex<Vec<Duration>>>,
}

impl H {
    /// A provider with a stored canary key, jitter at half the window, no TPM overrides.
    pub fn new(script: Vec<FakeExchange>) -> Self {
        Self::build(script, GeminiOptions::default(), true, 0.5)
    }

    /// With TPM overrides.
    pub fn with_tpm(script: Vec<FakeExchange>, tpm: &[(&str, u64)]) -> Self {
        let mut options = GeminiOptions::default();
        for (m, t) in tpm {
            options.input_tpm.insert((*m).to_owned(), *t);
        }
        Self::build(script, options, true, 0.5)
    }

    pub fn build(
        script: Vec<FakeExchange>,
        options: GeminiOptions,
        with_key: bool,
        fraction: f64,
    ) -> Self {
        let fake = FakeTransport::with_script(script);
        let keys = MemoryKeyStore::new();
        let key = canary_key();
        if with_key {
            keys.set(&entry(), &Secret::new(key.clone()))
                .expect("set key");
        }
        let jitter = Arc::new(ScriptJitter::new(fraction));
        let times = Arc::new(Mutex::new(Vec::new()));
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(Timed {
                fake: fake.clone(),
                start: tokio::time::Instant::now(),
                times: Arc::clone(&times),
            }),
            keys: Arc::new(keys.clone()),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::clone(&jitter) as Arc<dyn Jitter>,
            options,
        });
        Self {
            provider,
            fake,
            keys,
            key,
            jitter,
            times,
        }
    }

    /// Runs one call to the end; returns its EG-checked events and the final usage.
    pub async fn run(&self, request: CallRequest) -> (Vec<Event>, Usage) {
        let call = self.provider.call(request, pass());
        let events = call.events.collect().await;
        check_grammar(&events);
        (events, call.usage.get())
    }

    /// Runs the simple one-message request.
    pub async fn run_simple(&self) -> (Vec<Event>, Usage) {
        self.run(simple()).await
    }

    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.fake.requests()
    }

    /// Requests to `streamGenerateContent`.
    pub fn stream_requests(&self) -> Vec<RecordedRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.path.contains(":streamGenerateContent"))
            .collect()
    }

    /// Requests to `countTokens`.
    pub fn count_requests(&self) -> Vec<RecordedRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.path.contains(":countTokens"))
            .collect()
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

    /// The gaps between consecutive sends, in seconds.
    pub fn gaps(&self) -> Vec<f64> {
        self.send_times().windows(2).map(|w| w[1] - w[0]).collect()
    }
}

/// A user message with one text part.
pub fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: text.to_owned(),
            provider: None,
        }],
    }
}

/// A request for the default model.
pub fn request(messages: Vec<Message>) -> CallRequest {
    CallRequest {
        model: MODEL.to_owned(),
        system: "You are svapna.".to_owned(),
        messages,
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

/// The simplest request.
pub fn simple() -> CallRequest {
    request(vec![user("Say hello.")])
}

/// Approximate float equality (to the millisecond and better).
pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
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

/// The final event.
pub fn last(events: &[Event]) -> &Event {
    events.last().expect("a final event")
}

/// The `usage` event, if any.
pub fn usage_event(events: &[Event]) -> Option<Usage> {
    events.iter().find_map(|e| match e {
        Event::Usage(u) => Some(u.clone()),
        _ => None,
    })
}

/// The `retrying` events as `(attempt, waitSeconds, reason)`.
pub fn retries(events: &[Event]) -> Vec<(u32, f64, RetryReason)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Retrying {
                attempt,
                wait_seconds,
                reason,
            } => Some((*attempt, *wait_seconds, *reason)),
            _ => None,
        })
        .collect()
}

/// The model message the events describe, parts in `partIndex` order, as P1.4 stores it.
pub fn model_message(events: &[Event]) -> Message {
    let mut parts: Vec<Part> = Vec::new();
    for e in events {
        match e {
            Event::TextDelta { part_index, text } => {
                if *part_index == parts.len() {
                    parts.push(Part::Text {
                        text: String::new(),
                        provider: None,
                    });
                }
                if let Some(Part::Text { text: t, .. }) = parts.get_mut(*part_index) {
                    t.push_str(text);
                }
            }
            Event::PartEnd {
                part_index,
                provider,
            } => {
                if *part_index == parts.len() {
                    parts.push(Part::Text {
                        text: String::new(),
                        provider: None,
                    });
                }
                if let Some(Part::Text { provider: p, .. }) = parts.get_mut(*part_index) {
                    p.clone_from(provider);
                }
            }
            Event::ToolCall {
                part_index,
                call_id,
                name,
                args,
                provider,
            } => {
                assert_eq!(*part_index, parts.len(), "tool call out of order");
                parts.push(Part::ToolCall {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    provider: provider.clone(),
                });
            }
            _ => {}
        }
    }
    Message {
        role: Role::Model,
        parts,
    }
}

/// The tool calls, as `(callId, name, args, provider)`.
pub fn tool_calls(events: &[Event]) -> Vec<(String, String, Value, Option<Value>)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ToolCall {
                call_id,
                name,
                args,
                provider,
                ..
            } => Some((
                call_id.clone(),
                name.clone(),
                Value::Object(args.clone()),
                provider.clone(),
            )),
            _ => None,
        })
        .collect()
}

#[derive(Default)]
struct Grammar {
    next: usize,
    open: Option<usize>,
    content: bool,
}

impl Grammar {
    fn new_part(&mut self, index: usize, what: &str, e: &Event) {
        assert_eq!(self.open, None, "{what} while a text part is open: {e:?}");
        assert_eq!(index, self.next, "{what} skips or repeats a part: {e:?}");
        self.next += 1;
    }

    fn step(&mut self, e: &Event) {
        match e {
            Event::Retrying { .. } => {
                assert!(!self.content, "retrying after content (N3): {e:?}");
            }
            Event::TextDelta { part_index, .. } => {
                self.content = true;
                if self.open != Some(*part_index) {
                    self.new_part(*part_index, "textDelta", e);
                    self.open = Some(*part_index);
                }
            }
            Event::PartEnd { part_index, .. } => {
                self.content = true;
                if self.open == Some(*part_index) {
                    self.open = None;
                } else {
                    self.new_part(*part_index, "partEnd", e);
                }
            }
            Event::ToolCall { part_index, .. } => {
                self.content = true;
                self.new_part(*part_index, "toolCall", e);
            }
            Event::Note { .. } => panic!("Gemini writes no notes: {e:?}"),
            Event::Usage(_) | Event::Finished { .. } | Event::Error(_) => {}
        }
    }
}

/// The event grammar check (EG, I4, N3, N4).
pub fn check_grammar(events: &[Event]) {
    let n = events.len();
    assert!(n > 0, "no events");
    assert!(
        matches!(events[n - 1], Event::Finished { .. } | Event::Error(_)),
        "last event is not final: {events:?}"
    );
    let finals = events
        .iter()
        .filter(|e| matches!(e, Event::Finished { .. } | Event::Error(_)))
        .count();
    assert_eq!(finals, 1, "more than one final event: {events:?}");
    let usages: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, Event::Usage(_)))
        .map(|(i, _)| i)
        .collect();
    assert!(usages.len() <= 1, "usage more than once: {events:?}");
    if let Some(i) = usages.first() {
        assert_eq!(
            *i,
            n - 2,
            "usage not just before the final event: {events:?}"
        );
    }
    let mut g = Grammar::default();
    for e in &events[..n - 1] {
        g.step(e);
    }
    assert_eq!(g.open, None, "a text part was never closed: {events:?}");
}

/// The JSON of a request body.
pub fn body_json(r: &RecordedRequest) -> Value {
    r.json().expect("request body is JSON")
}

/// While there is only one subscriber, a line first reached on a thread without one is switched off for all; this one hears nothing (#359).
static SECOND: LazyLock<tracing::Dispatch> =
    LazyLock::new(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));

/// A thread-local tracing subscriber keeping every field as text, for the no-key-in-logs checks.
pub struct Capture {
    buf: Arc<Mutex<String>>,
    _guard: tracing::subscriber::DefaultGuard,
}

impl Capture {
    pub fn install() -> Self {
        LazyLock::force(&SECOND);
        let buf = Arc::new(Mutex::new(String::new()));
        let guard = tracing::subscriber::set_default(CaptureSub {
            buf: Arc::clone(&buf),
        });
        Self { buf, _guard: guard }
    }

    pub fn text(&self) -> String {
        self.buf
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn push_line(buf: &Mutex<String>, line: &str) {
    let mut b = buf.lock().unwrap_or_else(PoisonError::into_inner);
    b.push_str(line);
    b.push('\n');
}

/// Every byte of `text` percent-encoded, upper-case hex.
pub fn percent_all(text: &str) -> String {
    use std::fmt::Write as _;
    text.bytes().fold(String::new(), |mut out, b| {
        let _ = write!(out, "%{b:02X}");
        out
    })
}

/// Every character of `text` as a lower-case JSON `\u` escape.
pub fn json_escape_all(text: &str) -> String {
    use std::fmt::Write as _;
    text.chars().fold(String::new(), |mut out, c| {
        let _ = write!(out, "\\u{:04x}", u32::from(c));
        out
    })
}

struct CaptureSub {
    buf: Arc<Mutex<String>>,
}

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write as _;
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
}

impl tracing::Subscriber for CaptureSub {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut f = Fields(String::new());
        span.record(&mut f);
        push_line(&self.buf, &format!("span {}", f.0));
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        let mut f = Fields(String::new());
        values.record(&mut f);
        push_line(&self.buf, &format!("record {}", f.0));
    }

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut f = Fields(String::new());
        event.record(&mut f);
        push_line(&self.buf, &format!("{} {}", event.metadata().level(), f.0));
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}
