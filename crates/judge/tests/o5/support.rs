use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::completion::COMPLETION_REASK_NOTE;
use svapna_judge::{
    CheckLayer, CheckResult, CompletionCallResult, CompletionCheck, CompletionDiff, CompletionFile,
    CompletionJudge, CompletionOutcome, CompletionQuota, CompletionSpan, CompletionTask,
    CompletionVerdict, ConfigWarning, FileContent, JudgeRole, Meter, MeterHandle, MeterRow,
    QuotaState, SpanOrigin,
};
use svapna_policy::ChangeStatus;
use svapna_provider::clock::BoxFuture;
use svapna_provider::fake_provider::{FakeChat, FakeProvider, FakeRequest, FakeStep};
use svapna_provider::{
    BodyStep, CallRequest, Clock, FakeExchange, FakeResponse, FakeTransport, Fixture,
    GeminiOptions, GeminiParts, GeminiProvider, HttpRequest, HttpResponse, Jitter, KeyEntry,
    KeyStore as _, MemoryKeyStore, ModelCapabilities, Part, Provider, TokioClock, Transport,
    TransportError, Usage,
};

pub const TASK: &str = "task-o5";
pub const CHAT: &str = "chat-o5";
pub const DEFAULT_MODEL: &str = "gemini-helium";
pub const OPEN: &str = "<completion_input>";
pub const CLOSE: &str = "</completion_input>";

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[derive(Default)]
pub struct Rows(Mutex<Vec<MeterRow>>);

impl Meter for Rows {
    fn record(&self, row: MeterRow) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(row);
    }
}

impl Rows {
    pub fn all(&self) -> Vec<MeterRow> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[derive(Default)]
pub struct Fq {
    script: Mutex<VecDeque<QuotaState>>,
    checks: Mutex<Vec<String>>,
}

impl Fq {
    pub fn with(states: &[QuotaState]) -> Self {
        Self {
            script: Mutex::new(states.iter().copied().collect()),
            checks: Mutex::new(Vec::new()),
        }
    }

    pub fn checks(&self) -> usize {
        self.providers().len()
    }

    pub fn providers(&self) -> Vec<String> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn left(&self) -> usize {
        self.script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

impl CompletionQuota for Fq {
    fn check(&self, provider: &str) -> BoxFuture<'_, QuotaState> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(provider.to_owned());
        let state = self
            .script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(QuotaState::Open);
        Box::pin(async move { state })
    }
}

pub enum Backend {
    Fp(Arc<FakeProvider>),
    Ft(FakeTransport, Arc<Mutex<Vec<f64>>>),
}

pub struct Ch {
    pub judge: CompletionJudge,
    pub backend: Backend,
    pub rows: Arc<Rows>,
    pub meter: MeterHandle,
    pub warnings: Vec<ConfigWarning>,
    start: tokio::time::Instant,
}

pub fn clock() -> Arc<dyn Clock> {
    Arc::new(TokioClock::new())
}

#[derive(Debug, Default)]
pub struct Half;

impl Jitter for Half {
    fn sample(&self, max_seconds: f64) -> f64 {
        max_seconds / 2.0
    }
}

pub fn canary_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tail: String = format!("{nanos:035}").chars().rev().take(35).collect();
    format!("{}{}{tail}", "AI", "za")
}

pub fn gemini(transport: Arc<dyn Transport>, with_key: bool) -> Arc<GeminiProvider> {
    let keys = MemoryKeyStore::new();
    let entry = KeyEntry::gemini("o5o5o5o5o5o5");
    if with_key {
        keys.set(&entry, &canary_key().into()).expect("set key");
    }
    Arc::new(GeminiProvider::new(GeminiParts {
        transport,
        keys: Arc::new(keys),
        entry,
        clock: clock(),
        jitter: Arc::new(Half),
        options: GeminiOptions::default(),
    }))
}

pub struct TimedTransport {
    pub fake: FakeTransport,
    pub times: Arc<Mutex<Vec<f64>>>,
    pub start: tokio::time::Instant,
}

impl Transport for TimedTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.times
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(self.start.elapsed().as_secs_f64());
        self.fake.send(request)
    }
}

impl Ch {
    pub fn new() -> Self {
        Self::with(None, &[])
    }

    pub fn with(model: Option<&str>, caps: &[(&str, ModelCapabilities)]) -> Self {
        let fake = Arc::new(FakeProvider::new(clock()));
        for (m, c) in caps {
            fake.set_capabilities(m, *c);
        }
        let provider: Arc<dyn Provider> = fake.clone();
        Self::build(model, provider, Backend::Fp(fake))
    }

    pub fn over_ft(script: Vec<FakeExchange>) -> Self {
        Self::over_ft_key(script, true)
    }

    pub fn over_ft_key(script: Vec<FakeExchange>, with_key: bool) -> Self {
        let fake = FakeTransport::with_script(script);
        let times = Arc::new(Mutex::new(Vec::new()));
        let timed = TimedTransport {
            fake: fake.clone(),
            times: Arc::clone(&times),
            start: tokio::time::Instant::now(),
        };
        let provider: Arc<dyn Provider> = gemini(Arc::new(timed), with_key);
        Self::build(None, provider, Backend::Ft(fake, times))
    }

    fn build(model: Option<&str>, provider: Arc<dyn Provider>, backend: Backend) -> Self {
        let (judge, warnings) = CompletionJudge::from_config(model, provider, clock());
        let rows = Arc::new(Rows::default());
        let sink: Arc<dyn Meter> = rows.clone();
        Self {
            judge,
            backend,
            meter: MeterHandle {
                owner: TASK.to_owned(),
                chat_id: Some(CHAT.to_owned()),
                meter: sink,
            },
            rows,
            warnings,
            start: tokio::time::Instant::now(),
        }
    }

    pub fn fp(&self) -> &FakeProvider {
        match &self.backend {
            Backend::Fp(f) => f,
            Backend::Ft(..) => panic!("this harness runs over the fake transport"),
        }
    }

    pub fn ft(&self) -> &FakeTransport {
        match &self.backend {
            Backend::Ft(t, _) => t,
            Backend::Fp(_) => panic!("this harness runs over the fake provider"),
        }
    }

    pub fn push(&self, steps: impl IntoIterator<Item = FakeStep>) {
        self.fp().push(steps);
    }

    pub fn requests(&self) -> Vec<CallRequest> {
        self.fp()
            .requests()
            .into_iter()
            .filter_map(|r| match r {
                FakeRequest::Call { request, .. } => Some(request),
                FakeRequest::Decide { .. } => None,
            })
            .collect()
    }

    pub fn raw_bodies(&self) -> Vec<String> {
        match &self.backend {
            Backend::Fp(f) => f
                .requests()
                .iter()
                .map(|r| match r {
                    FakeRequest::Call { body, .. } | FakeRequest::Decide { body, .. } => {
                        String::from_utf8(body.clone()).expect("UTF-8 body")
                    }
                })
                .collect(),
            Backend::Ft(t, _) => t
                .requests()
                .iter()
                .filter_map(|r| r.json().map(|v| v.to_string()))
                .collect(),
        }
    }

    pub fn bodies(&self) -> Vec<Value> {
        self.raw_bodies()
            .iter()
            .map(|b| serde_json::from_str(b).expect("JSON body"))
            .collect()
    }

    pub fn send_times(&self) -> Vec<f64> {
        match &self.backend {
            Backend::Ft(_, times) => times.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            Backend::Fp(_) => panic!("send times come from the fake transport"),
        }
    }

    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn rows(&self) -> Vec<MeterRow> {
        self.rows.all()
    }

    pub async fn run(&self, task: &CompletionTask, diff: &CompletionDiff) -> CompletionOutcome {
        self.run_q(task, diff, &Fq::default()).await
    }

    pub async fn run_q(
        &self,
        task: &CompletionTask,
        diff: &CompletionDiff,
        quota: &Fq,
    ) -> CompletionOutcome {
        let bodies_before = self.raw_bodies().len();
        let rows_before = self.rows().len();
        let outcome = self.judge.judge(task, diff, &self.meter, quota).await;
        let bodies = self.raw_bodies();
        let rows = self.rows();
        shared(&outcome, &bodies[bodies_before..], &rows[rows_before..]);
        outcome
    }

    pub async fn ci1(&self) -> CompletionOutcome {
        let (task, diff) = ci1();
        self.run(&task, &diff).await
    }

    pub fn done(&self) {
        match &self.backend {
            Backend::Fp(f) => f.assert_done(),
            Backend::Ft(t, _) => assert_eq!(t.remaining(), 0, "scripted exchanges left"),
        }
    }
}

const BANNED_KEYS: [&str; 7] = [
    "tools",
    "toolConfig",
    "functionDeclarations",
    "googleSearch",
    "codeExecution",
    "urlContext",
    "temperature",
];

fn banned_key(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => map.iter().find_map(|(k, v)| {
            if BANNED_KEYS.contains(&k.as_str()) {
                Some(k.clone())
            } else {
                banned_key(v)
            }
        }),
        Value::Array(items) => items.iter().find_map(banned_key),
        _ => None,
    }
}

pub fn first_content(body: &Value) -> String {
    body["contents"][0]["parts"][0]["text"]
        .as_str()
        .expect("first content text")
        .to_owned()
}

pub fn esc(raw: &str) {
    let body: Value = serde_json::from_str(raw).expect("JSON body");
    let content = first_content(&body);
    assert!(content.starts_with(&format!("{OPEN}\n")), "ESC: {content}");
    assert!(content.ends_with(&format!("\n{CLOSE}")), "ESC: {content}");
    assert_eq!(raw.matches(CLOSE).count(), 1, "ESC: one closing tag");
    let mut outside = body.clone();
    outside
        .as_object_mut()
        .expect("object")
        .remove("systemInstruction");
    assert_eq!(
        outside.to_string().matches(OPEN).count(),
        1,
        "ESC: one opening tag outside the prompt"
    );
}

pub fn shared(outcome: &CompletionOutcome, bodies: &[String], rows: &[MeterRow]) {
    if outcome.verdict == CompletionVerdict::Done {
        match outcome.calls.last().map(|c| &c.result) {
            Some(CompletionCallResult::Text { text }) => {
                assert_eq!(text.trim(), "DONE", "NX7: {outcome:?}");
            }
            other => panic!("NX7: done after {other:?}"),
        }
    }
    for raw in bodies {
        let body: Value = serde_json::from_str(raw).expect("JSON body");
        assert_eq!(banned_key(&body), None, "NT: {body}");
        esc(raw);
    }
    assert_eq!(
        rows.len(),
        outcome.calls.len(),
        "MR/LG: {rows:?} {:?}",
        outcome.calls
    );
    for (row, call) in rows.iter().zip(&outcome.calls) {
        assert_eq!(row.role, JudgeRole::CompletionJudge, "MR");
        assert_eq!(row.model, call.model, "MR");
        assert_eq!(row.attempts, call.attempts, "MR");
        assert!(row.attempts > 0, "MR: a row for a call with no attempt");
        assert_eq!(row.owner, TASK, "MR");
        assert_eq!(row.chat_id.as_deref(), Some(CHAT), "MR");
    }
    let rendered_open = format!("{OPEN}\n{{");
    for call in &outcome.calls {
        if let CompletionCallResult::Text { text } = &call.result {
            assert!(
                !text.contains(&rendered_open),
                "LG: the input in a call record"
            );
        }
    }
}

pub fn s(n: usize) -> String {
    "a".repeat(n)
}

pub fn typed(text: &str) -> CompletionSpan {
    CompletionSpan {
        origin: SpanOrigin::Typed,
        text: text.to_owned(),
    }
}

pub fn pasted(text: &str) -> CompletionSpan {
    CompletionSpan {
        origin: SpanOrigin::Pasted,
        text: text.to_owned(),
    }
}

pub fn t(n: usize) -> CompletionSpan {
    typed(&s(n))
}

pub fn p(n: usize) -> CompletionSpan {
    pasted(&s(n))
}

pub fn check(layer: CheckLayer, name: &str, result: CheckResult) -> CompletionCheck {
    CompletionCheck {
        layer,
        name: name.to_owned(),
        result,
    }
}

pub fn patch_file(path: &str, status: ChangeStatus, patch: &str) -> CompletionFile {
    let added = patch.lines().filter(|l| l.starts_with('+')).count();
    let removed = patch.lines().filter(|l| l.starts_with('-')).count();
    CompletionFile {
        path: path.to_owned(),
        status,
        content: FileContent::Patch {
            patch: patch.to_owned(),
            added: u64::try_from(added).expect("count"),
            removed: u64::try_from(removed).expect("count"),
        },
    }
}

pub fn sized(path: &str, len: usize) -> CompletionFile {
    CompletionFile {
        path: path.to_owned(),
        status: ChangeStatus::Modified,
        content: FileContent::Patch {
            patch: s(len),
            added: 1,
            removed: 1,
        },
    }
}

pub fn names_only(path: &str, status: ChangeStatus, content: FileContent) -> CompletionFile {
    CompletionFile {
        path: path.to_owned(),
        status,
        content,
    }
}

pub const CI1_PATCH: &str = "@@ -1,8 +1,10 @@\n pub fn parse(input: &str) -> Vec<Token> {\n-    let first = input.chars().next().unwrap();\n+    let Some(first) = input.chars().next() else {\n+        return Vec::new();\n+    };\n     let mut out = Vec::new();\n     for word in input.split(first) {\n         out.push(Token::new(word));\n     }\n     out\n }";

pub fn ci1() -> (CompletionTask, CompletionDiff) {
    (
        CompletionTask {
            criteria: "The parser handles empty input.".to_owned(),
            user_messages: vec![vec![typed(
                "Fix the parser so empty input returns an empty list.",
            )]],
            checks: vec![
                check(CheckLayer::Tests, "unit", CheckResult::Passed),
                check(CheckLayer::Constraints, "lint", CheckResult::Passed),
            ],
        },
        CompletionDiff {
            tests_and_check_config: Vec::new(),
            other_changes: vec![patch_file(
                "src/parser.rs",
                ChangeStatus::Modified,
                CI1_PATCH,
            )],
        },
    )
}

pub fn task(criteria: &str) -> CompletionTask {
    CompletionTask {
        criteria: criteria.to_owned(),
        user_messages: vec![vec![typed("Do it.")]],
        checks: Vec::new(),
    }
}

pub fn other(files: Vec<CompletionFile>) -> CompletionDiff {
    CompletionDiff {
        tests_and_check_config: Vec::new(),
        other_changes: files,
    }
}

pub fn rendered_json(content: &str) -> Value {
    let inner = content
        .strip_prefix(&format!("{OPEN}\n"))
        .and_then(|c| c.strip_suffix(&format!("\n{CLOSE}")))
        .expect("the envelope");
    serde_json::from_str(inner).expect("the rendering is JSON")
}

pub fn chat(text: &str) -> FakeStep {
    FakeStep::chat(text)
}

pub fn usage(attempts: u32) -> Usage {
    Usage {
        input_tokens: Some(100),
        output_tokens: Some(2),
        total_tokens: Some(102),
        cached_input_tokens: Some(0),
        cache_write_tokens: None,
        attempts,
        model_version: None,
        complete: true,
        service_tier: None,
        failures: Vec::new(),
    }
}

pub fn parts(parts: Vec<Part>) -> FakeStep {
    FakeStep::Chat(FakeChat {
        parts,
        usage: usage(1),
        finish: "STOP".to_owned(),
    })
}

pub fn text_part(text: &str) -> Part {
    Part::Text {
        text: text.to_owned(),
        provider: None,
    }
}

pub fn thought(text: &str, signature: &str) -> Part {
    Part::Text {
        text: text.to_owned(),
        provider: Some(json!({ "thought": true, "thoughtSignature": signature })),
    }
}

pub fn tool_call(name: &str, args: &Value) -> Part {
    Part::ToolCall {
        call_id: "c1".to_owned(),
        name: name.to_owned(),
        args: args.as_object().cloned().unwrap_or_default(),
        provider: None,
    }
}

pub fn versioned(text: &str, version: &str) -> FakeStep {
    let mut chat = FakeChat::text(text);
    chat.usage.model_version = Some(version.to_owned());
    FakeStep::Chat(chat)
}

pub fn caps(context: Option<u64>, levels: &'static [&'static str]) -> ModelCapabilities {
    ModelCapabilities {
        context_tokens: context,
        tools: false,
        images: false,
        input_tpm: None,
        decide: false,
        chat: true,
        flex: true,
        max_output_tokens: None,
        thinking_levels: levels,
        default_thinking_level: levels.first().copied(),
    }
}

pub fn cnr(cause: svapna_judge::CompletionCause) -> CompletionVerdict {
    CompletionVerdict::CouldNotRun { cause }
}

pub fn not_done(reasons: &str) -> CompletionVerdict {
    CompletionVerdict::NotDone {
        reasons: reasons.to_owned(),
    }
}

pub fn reask_note() -> &'static str {
    COMPLETION_REASK_NOTE
}

pub fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

pub fn fixture(name: &str) -> Fixture {
    let path = repo()
        .join("crates/provider/tests/a2/fixtures")
        .join(format!("{name}.json"));
    Fixture::load(&path).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
}

pub fn respond(name: &str) -> FakeExchange {
    FakeExchange::from(&fixture(name))
}

pub fn raw(status: u16, body: &str) -> FakeExchange {
    FakeExchange::Respond(FakeResponse {
        status,
        headers: Vec::new(),
        body: if body.is_empty() {
            Vec::new()
        } else {
            vec![BodyStep::Chunk(body.as_bytes().to_vec())]
        },
    })
}

pub fn after(seconds: f64, exchange: FakeExchange) -> FakeExchange {
    FakeExchange::After(secs(seconds), Box::new(exchange))
}

pub fn rate_minute(seconds: Option<f64>) -> FakeExchange {
    match seconds {
        Some(s) => {
            let f = fixture("synthetic-decide-429-per-minute");
            let mut body: Value = serde_json::from_str(&f.body()).expect("JSON");
            body["error"]["details"][1]["retryDelay"] = Value::String(format!("{s}s"));
            raw(429, &body.to_string())
        }
        None => respond("synthetic-decide-429-per-minute-no-delay"),
    }
}

pub fn sse(chunks: &[Value]) -> FakeExchange {
    let text = chunks
        .iter()
        .map(|c| format!("data: {c}\r\n\r\n"))
        .collect::<Vec<_>>()
        .concat();
    raw(200, &text)
}

pub fn chunk(parts: &Value, finish: Option<&str>) -> Value {
    let mut candidate = json!({ "content": { "parts": parts, "role": "model" }, "index": 0 });
    if let Some(f) = finish {
        candidate["finishReason"] = Value::String(f.to_owned());
    }
    json!({
        "candidates": [candidate],
        "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 2, "totalTokenCount": 12 },
        "modelVersion": DEFAULT_MODEL
    })
}

pub fn sse_text(text: &str) -> FakeExchange {
    sse(&[chunk(&json!([{ "text": text }]), Some("STOP"))])
}

pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn index(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(0)
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }
}

pub fn property_cases() -> usize {
    std::env::var("SVAPNA_PROPERTY_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2_000)
}
