//! T-PERF-06 to 08: the `model call timing` line on a clock the transport moves: 300 ms to headers, 200 ms to the first body byte, 100 ms between chunks, 50 ms for an empty chunk (perf Z0.4, P1.3 I7, I8).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    BodyStep, CallRequest, Clock as _, Event, EventStream, FakeExchange, FakeResponse,
    FakeTransport, Fixture, GeminiOptions, GeminiParts, GeminiProvider, HttpRequest, HttpResponse,
    KeyEntry, KeyStore as _, MemoryKeyStore, Message, Part, Provider as _, ResponseBody, Role,
    Transport, TransportError,
};
use svapna_protocol::Secret;
use svapna_store::unchecked_place_for_tests;

use crate::l::{self, Mark};
use crate::support::{ManualClock, NoJitter};

pub const MODEL: &str = "gemini-helium";
const HEADERS: Duration = Duration::from_millis(300);
const FIRST: Duration = Duration::from_millis(200);
const GAP: Duration = Duration::from_millis(100);
const EMPTY: Duration = Duration::from_millis(50);
const FIELDS: [&str; 7] = [
    "model",
    "attempts",
    "headers_ms",
    "ttfb_ms",
    "total_ms",
    "candidates_tokens",
    "thoughts_tokens",
];

/// The fake transport, with the clock moved as each response and body chunk arrives.
struct Paced {
    fake: FakeTransport,
    clock: ManualClock,
}

impl Transport for Paced {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let clock = self.clock.clone();
        let sent = self.fake.send(request);
        Box::pin(async move {
            let mut response = sent.await?;
            clock.advance(HEADERS);
            response.body = Box::new(PacedBody {
                inner: response.body,
                clock,
                seen: false,
            });
            Ok(response)
        })
    }
}

struct PacedBody {
    inner: Box<dyn ResponseBody>,
    clock: ManualClock,
    seen: bool,
}

impl ResponseBody for PacedBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            let chunk = self.inner.next_chunk().await;
            if let Ok(Some(bytes)) = &chunk {
                if bytes.is_empty() {
                    self.clock.advance(EMPTY);
                } else if self.seen {
                    self.clock.advance(GAP);
                } else {
                    self.seen = true;
                    self.clock.advance(FIRST);
                }
            }
            chunk
        })
    }
}

/// A provider on the paced transport; `key` stored when given.
pub struct P {
    pub provider: GeminiProvider,
    pub fake: FakeTransport,
    pub clock: ManualClock,
}

impl P {
    pub fn new(script: Vec<FakeExchange>, key: Option<&str>) -> Self {
        let fake = FakeTransport::with_script(script);
        let clock = ManualClock::default();
        let keys = MemoryKeyStore::new();
        let entry = KeyEntry::gemini("0123456789ab");
        if let Some(k) = key {
            keys.set(&entry, &Secret::new(k.to_owned()))
                .expect("set key");
        }
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(Paced {
                fake: fake.clone(),
                clock: clock.clone(),
            }),
            keys: Arc::new(keys),
            entry,
            clock: Arc::new(clock.clone()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
        });
        Self {
            provider,
            fake,
            clock,
        }
    }

    pub fn events(&self, prompt: &str) -> EventStream {
        self.provider
            .call(request(prompt), unchecked_place_for_tests().1)
            .events
    }

    /// Runs one call to its end; returns its events.
    pub fn run(&self, prompt: &str) -> Vec<Event> {
        block(self.events(prompt).collect())
    }

    /// Stream requests sent so far.
    pub fn sent(&self) -> u64 {
        let n = self
            .fake
            .requests()
            .iter()
            .filter(|r| r.path.contains(":streamGenerateContent"))
            .count();
        u64::try_from(n).unwrap_or(0)
    }

    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.clock.now().as_millis()).unwrap_or(0)
    }
}

pub fn request(prompt: &str) -> CallRequest {
    CallRequest {
        model: MODEL.to_owned(),
        system: "You are svapna.".to_owned(),
        messages: vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: prompt.to_owned(),
                provider: None,
            }],
        }],
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

/// Runs a future on a current-thread runtime, failing after 20 s.
pub fn block<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime")
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(20), f)
                .await
                .expect("the call ended")
        })
}

/// One SSE chunk with text, an optional finish reason and optional usage.
pub fn chunk(text: &str, finish: Option<&str>, usage: Option<Value>) -> BodyStep {
    let mut c = json!({
        "candidates": [{ "content": { "parts": [{ "text": text }], "role": "model" }, "index": 0 }],
        "modelVersion": "gemini-4-hydrogen-001",
    });
    if let Some(f) = finish {
        c["candidates"][0]["finishReason"] = json!(f);
    }
    if let Some(u) = usage {
        c["usageMetadata"] = u;
    }
    BodyStep::Chunk(format!("data: {c}\r\n\r\n").into_bytes())
}

pub fn respond(status: u16, body: Vec<BodyStep>) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
        body,
    })
}

fn error(status: u16, body: &Value) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: vec![BodyStep::Chunk(body.to_string().into_bytes())],
    })
}

fn quota(delay: &str) -> FakeExchange {
    error(
        429,
        &json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
            "details": [
                { "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                  "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }] },
                { "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay }
            ] } }),
    )
}

pub fn usage(candidates: u64, thoughts: Option<u64>) -> Value {
    let mut u = json!({ "promptTokenCount": 11, "candidatesTokenCount": candidates });
    if let Some(t) = thoughts {
        u["thoughtsTokenCount"] = json!(t);
        u["totalTokenCount"] = json!(11 + candidates + t);
    } else {
        u["totalTokenCount"] = json!(11 + candidates);
    }
    u
}

/// A three-chunk answer whose last chunk carries usage.
pub fn answer() -> FakeExchange {
    respond(
        200,
        vec![
            chunk("Hel", None, None),
            chunk("lo", None, None),
            chunk("!", Some("STOP"), Some(usage(7, Some(3)))),
        ],
    )
}

pub fn canary_key() -> String {
    crate::support::canary_key()
}

/// The one `model call timing` line since `mark`, with exactly Z0.4's fields.
fn one_line(mark: &Mark) -> Value {
    let lines = mark.lines(l::MODEL);
    assert_eq!(lines.len(), 1, "one model call timing line: {lines:#?}");
    let line = lines.into_iter().next().unwrap_or_default();
    l::exact_keys(&line, &FIELDS);
    assert_eq!(line["model"], MODEL, "{line}");
    line
}

/// Runs `script` as one call and returns its line, the provider and its events.
fn one_call(script: Vec<FakeExchange>) -> (Value, P, Vec<Event>) {
    let p = P::new(script, Some(&canary_key()));
    let mark = Mark::now();
    let events = p.run("Say hello.");
    (one_line(&mark), p, events)
}

/// T-PERF-06: fields and times of a one-attempt answer; tokens from the last `usageMetadata`.
#[test]
fn perf06_fields_and_times() {
    let _g = l::serial();
    let (line, p, _) = one_call(vec![answer()]);
    assert_eq!(line["attempts"], 1, "{line}");
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    assert_eq!(line["total_ms"], 700, "{line}");
    assert_eq!(l::int(&line, "total_ms"), p.now_ms(), "{line}");
    assert_eq!(line["candidates_tokens"], 7, "{line}");
    assert_eq!(line["thoughts_tokens"], 3, "{line}");
}

/// T-PERF-07: retries, usage and first-byte edges.
#[test]
fn perf07_retries_and_edges() {
    let _g = l::serial();
    // a. a 429 then the answer: the second attempt's times, the total from the first send.
    let (line, p, _) = one_call(vec![quota("0s"), answer()]);
    assert_eq!(p.sent(), 2);
    assert_eq!(line["attempts"], 2, "{line}");
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    assert_eq!(line["total_ms"], 1_200, "{line}");
    // b. usage without thoughtsTokenCount: thoughts 0.
    let (line, _, _) = one_call(vec![respond(
        200,
        vec![chunk("hi", Some("STOP"), Some(usage(4, None)))],
    )]);
    assert_eq!(line["candidates_tokens"], 4, "{line}");
    assert_eq!(line["thoughts_tokens"], 0, "{line}");
    // c. no usageMetadata at all: both null.
    let (line, _, _) = one_call(vec![respond(200, vec![chunk("hi", Some("STOP"), None)])]);
    assert!(line["candidates_tokens"].is_null(), "{line}");
    assert!(line["thoughts_tokens"].is_null(), "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    // d. empty chunks first: the first non-empty one is the first byte.
    let (line, _, _) = one_call(vec![respond(
        200,
        vec![
            BodyStep::Chunk(Vec::new()),
            chunk("hi", Some("STOP"), Some(usage(1, Some(0)))),
        ],
    )]);
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert_eq!(line["ttfb_ms"], 550, "{line}");
    // e. 200 headers and a body that fails before any byte, every attempt: ttfb null.
    let script: Vec<FakeExchange> = (0..20)
        .map(|_| respond(200, vec![BodyStep::Fail]))
        .collect();
    let (line, p, _) = one_call(script);
    assert!(p.sent() <= 20, "the script ran out");
    assert_eq!(l::int(&line, "attempts"), p.sent(), "{line}");
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert!(line["ttfb_ms"].is_null(), "{line}");
    assert!(line["candidates_tokens"].is_null(), "{line}");
    assert_eq!(l::int(&line, "total_ms"), p.now_ms(), "{line}");
    // f. no connection at all: headers and ttfb null.
    let (line, p, _) = one_call(vec![]);
    assert_eq!(l::int(&line, "attempts"), p.sent(), "{line}");
    assert!(line["headers_ms"].is_null(), "{line}");
    assert!(line["ttfb_ms"].is_null(), "{line}");
    // g. an error body: its first byte counts.
    let (line, _, _) = one_call(vec![error(
        400,
        &json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": "bad" } }),
    )]);
    assert_eq!(line["attempts"], 1, "{line}");
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    assert!(line["candidates_tokens"].is_null(), "{line}");
}

/// T-PERF-08: one line per logical call, at its end: final chunk, in-stream error, a dropped stream, a drop during a back-off; none without a request.
#[test]
fn perf08_one_line_per_call() {
    let _g = l::serial();
    // b. an in-stream error after usage with only promptTokenCount: tokens 0.
    let fixture = Fixture::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("provider")
            .join("tests")
            .join("fixtures")
            .join("synthetic-in-stream-error.json"),
    )
    .expect("fixture");
    let (line, _, events) = one_call(vec![FakeExchange::from(&fixture)]);
    assert!(matches!(events.last(), Some(Event::Error(_))), "{events:?}");
    assert_eq!(line["attempts"], 1, "{line}");
    assert_eq!(line["candidates_tokens"], 0, "{line}");
    assert_eq!(line["thoughts_tokens"], 0, "{line}");
    // c. the caller drops the stream after the first text: the line comes at the drop.
    let p = P::new(
        vec![respond(
            200,
            vec![chunk("Hel", None, Some(usage(2, None))), BodyStep::Stall],
        )],
        Some(&canary_key()),
    );
    let mark = Mark::now();
    let mut events = p.events("Say hello.");
    let first = block(async {
        loop {
            match events.next().await {
                Some(Event::TextDelta { .. }) | None => break true,
                Some(_) => {}
            }
        }
    });
    assert!(first);
    assert!(
        mark.lines(l::MODEL).is_empty(),
        "a line before the stream ended"
    );
    drop(events);
    let line = one_line(&mark);
    assert_eq!(line["attempts"], 1, "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    assert_eq!(line["total_ms"], 500, "{line}");
    assert_eq!(line["candidates_tokens"], 2, "as last seen: {line}");
    assert_eq!(line["thoughts_tokens"], 0, "{line}");
    // d. no key: nothing sent, no line.
    let p = P::new(vec![answer()], None);
    let mark = Mark::now();
    let _ = p.run("Say hello.");
    assert_eq!(p.sent(), 0);
    assert!(mark.lines(l::MODEL).is_empty(), "a line without a request");
    // e. dropped during a 30 s back-off after one request.
    let p = P::new(vec![quota("30s"), answer()], Some(&canary_key()));
    let mark = Mark::now();
    let mut events = p.events("Say hello.");
    block(async {
        while let Some(e) = events.next().await {
            if matches!(e, Event::Retrying { .. }) {
                break;
            }
        }
    });
    assert!(
        mark.lines(l::MODEL).is_empty(),
        "a line during the back-off"
    );
    drop(events);
    let line = one_line(&mark);
    assert_eq!(line["attempts"], 1, "{line}");
    assert_eq!(line["headers_ms"], 300, "{line}");
    assert_eq!(line["ttfb_ms"], 500, "{line}");
    // f. three calls, three lines.
    let p = P::new(vec![answer(), answer(), answer()], Some(&canary_key()));
    let mark = Mark::now();
    for _ in 0..3 {
        let _ = p.run("Say hello.");
    }
    let lines = mark.lines(l::MODEL);
    assert_eq!(lines.len(), 3, "{lines:#?}");
    for line in &lines {
        l::exact_keys(line, &FIELDS);
        assert_eq!(line["total_ms"], 700, "{line}");
    }
}
