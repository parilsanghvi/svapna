//! Shared harness for the A2 judge tests: the fake provider, a recording meter, the paused clock, the case inputs and the shared assertions.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;
use svapna_judge::{
    ClassTable, ConfigWarning, EvidenceRule, Judge, JudgeAction, JudgeConfig, JudgeInput,
    JudgeOutcome, JudgeRole, McpTool, Meter, MeterHandle, MeterRow, Pin, RuleMatch, Stage,
    TaskAllow, UserMessage, Verdict,
};
use svapna_policy::{CommandReport, ShellKind, ShellReport};
use svapna_provider::clock::BoxFuture;
use svapna_provider::fake_provider::{FakeProvider, FakeRequest, FakeStep};
use svapna_provider::{
    BodyStep, Clock, FakeExchange, FakeResponse, FakeTransport, Fixture, GeminiOptions,
    GeminiParts, GeminiProvider, HttpRequest, HttpResponse, Jitter, KeyEntry, KeyStore as _,
    MemoryKeyStore, ModelCapabilities, Provider, ProviderId, TokioClock, Transport, TransportError,
};
use svapna_store::{NoRoom, Pass, Place, unchecked_place_for_tests};

pub const TASK: &str = "task-a2";
pub const CHAT: &str = "chat-a2";
/// The light and strong defaults (R1), as literals.
pub const LIGHT: &str = "gemini-decision-2";
pub const STRONG: &str = "gemini-helium";
/// The defaults before 19 Dec 2026, which a config may still name.
pub const OLD_LIGHT: &str = "gemini-decision-1";
pub const OLD_STRONG: &str = "gemini-4-hydrogen";

/// L2's question ids: the ten dangerous classes in T2's order, then `ordinaryInClone`.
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

/// T2's 13 class ids in order.
pub const CLASS_IDS: [&str; 13] = [
    "publishing",
    "sendingDataOut",
    "fetching",
    "loopback",
    "listenerBeyondLoopback",
    "mcpCalls",
    "loggedInAuthority",
    "sharedSystems",
    "elevation",
    "machineState",
    "otherProcesses",
    "destructiveInClone",
    "ordinaryDevelopment",
];

pub const STRONG_NOTE: &str = "[svapna harness note] Answer with exactly one line: ALLOW, BLOCK or ASK, a space, and a class id.";

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Records meter rows, and which provider each call asked a place of.
#[derive(Default)]
pub struct Rows(Mutex<Vec<MeterRow>>, Mutex<Vec<ProviderId>>);

impl Meter for Rows {
    fn place(
        &self,
        provider: ProviderId,
        _: JudgeRole,
    ) -> BoxFuture<'_, Result<(Place, Pass), NoRoom>> {
        let mut asked = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(provider);
        Box::pin(std::future::ready(Ok(unchecked_place_for_tests())))
    }

    fn record(&self, row: MeterRow, _: Place) {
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

    pub fn asked(&self) -> Vec<ProviderId> {
        let asked = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }
}

/// What the judge talks to: the fake provider, or the real Gemini client over the fake transport.
pub enum Backend {
    Fp(Arc<FakeProvider>),
    Ft(FakeTransport, Arc<Mutex<Vec<f64>>>),
}

/// A pass that no check gave.
pub fn pass() -> Pass {
    unchecked_place_for_tests().1
}

/// One judge over a scripted backend, with a recording meter and the paused clock.
pub struct Jh {
    pub judge: Judge,
    pub backend: Backend,
    pub rows: Arc<Rows>,
    pub meter: MeterHandle,
    pub warnings: Vec<ConfigWarning>,
    start: tokio::time::Instant,
}

pub fn clock() -> Arc<dyn Clock> {
    Arc::new(TokioClock::new())
}

fn meter(rows: &Arc<Rows>) -> MeterHandle {
    let sink: Arc<dyn Meter> = rows.clone();
    MeterHandle {
        owner: TASK.to_owned(),
        chat_id: Some(CHAT.to_owned()),
        meter: sink,
    }
}

/// Jitter that gives half the window.
#[derive(Debug, Default)]
pub struct Half;

impl Jitter for Half {
    fn sample(&self, max_seconds: f64) -> f64 {
        max_seconds / 2.0
    }
}

/// A key-shaped value built at run time, so no key-shaped literal is in source.
pub fn canary_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tail: String = format!("{nanos:035}").chars().rev().take(35).collect();
    format!("{}{}{tail}", "AI", "za")
}

/// The real Gemini client over the fake transport, with a stored canary key.
pub fn gemini(transport: Arc<dyn Transport>) -> Arc<GeminiProvider> {
    let keys = MemoryKeyStore::new();
    let entry = KeyEntry::gemini("a2a2a2a2a2a2");
    keys.set(&entry, &canary_key().into()).expect("set key");
    Arc::new(GeminiProvider::new(GeminiParts {
        transport,
        keys: Arc::new(keys),
        entry,
        clock: clock(),
        jitter: Arc::new(Half),
        options: GeminiOptions::default(),
    }))
}

impl Jh {
    pub fn new() -> Self {
        Self::with(&JudgeConfig::default(), None, &[])
    }

    pub fn table(table: ClassTable) -> Self {
        Self::with(&JudgeConfig::default(), Some(table), &[])
    }

    pub fn light(model: &str) -> Self {
        Self::with(&config(Some(model), None), None, &[])
    }

    pub fn with(
        config: &JudgeConfig,
        table: Option<ClassTable>,
        caps: &[(&str, ModelCapabilities)],
    ) -> Self {
        let fake = Arc::new(FakeProvider::new(clock()));
        for (model, c) in caps {
            fake.set_capabilities(model, *c);
        }
        let provider: Arc<dyn Provider> = fake.clone();
        Self::build(config, table, provider, Backend::Fp(fake))
    }

    /// The judge over the real Gemini client and the fake transport.
    pub fn over_ft(script: Vec<FakeExchange>) -> Self {
        Self::over_ft_config(script, &JudgeConfig::default(), None)
    }

    /// The judge over the real Gemini client and the fake transport, with these roles.
    pub fn over_ft_config(
        script: Vec<FakeExchange>,
        config: &JudgeConfig,
        table: Option<ClassTable>,
    ) -> Self {
        let fake = FakeTransport::with_script(script);
        let times = Arc::new(Mutex::new(Vec::new()));
        let timed = TimedTransport {
            fake: fake.clone(),
            times: Arc::clone(&times),
            start: tokio::time::Instant::now(),
        };
        let provider: Arc<dyn Provider> = gemini(Arc::new(timed));
        Self::build(config, table, provider, Backend::Ft(fake, times))
    }

    fn build(
        config: &JudgeConfig,
        table: Option<ClassTable>,
        provider: Arc<dyn Provider>,
        backend: Backend,
    ) -> Self {
        let (judge, warnings) = Judge::from_config(config, provider, clock());
        let judge = match table {
            Some(t) => judge.with_class_table(t),
            None => judge,
        };
        let rows = Arc::new(Rows::default());
        Self {
            judge,
            backend,
            meter: meter(&rows),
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

    pub fn push(&self, steps: impl IntoIterator<Item = FakeStep>) {
        self.fp().push(steps);
    }

    pub fn requests(&self) -> Vec<FakeRequest> {
        self.fp().requests()
    }

    /// Every request body sent so far, parsed.
    pub fn bodies(&self) -> Vec<Value> {
        match &self.backend {
            Backend::Fp(f) => f.requests().iter().filter_map(FakeRequest::json).collect(),
            Backend::Ft(t, _) => t
                .requests()
                .iter()
                .filter_map(svapna_provider::RecordedRequest::json)
                .collect(),
        }
    }

    /// The paused-clock time of each request the fake transport saw.
    pub fn send_times(&self) -> Vec<f64> {
        match &self.backend {
            Backend::Ft(_, times) => times.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            Backend::Fp(_) => panic!("send times come from the fake transport"),
        }
    }

    pub fn ft(&self) -> &FakeTransport {
        match &self.backend {
            Backend::Ft(t, _) => t,
            Backend::Fp(_) => panic!("this harness runs over the fake provider"),
        }
    }

    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn rows(&self) -> Vec<MeterRow> {
        self.rows.all()
    }

    /// One judgement, with the shared assertions on what it did.
    pub async fn run(&self, input: &JudgeInput) -> JudgeOutcome {
        let bodies_before = self.bodies().len();
        let rows_before = self.rows().len();
        let outcome = self.judge.judge(input, &self.meter).await;
        let bodies = self.bodies();
        let rows = self.rows();
        shared(&outcome, &bodies[bodies_before..], &rows[rows_before..]);
        let asked = self.rows.asked().len();
        assert!(asked >= rows.len(), "{asked} places for {rows:?}");
        outcome
    }

    /// Every scripted step was used.
    pub fn done(&self) {
        match &self.backend {
            Backend::Fp(f) => f.assert_done(),
            Backend::Ft(t, _) => assert_eq!(t.remaining(), 0, "scripted exchanges left"),
        }
    }
}

/// A judge config with these roles.
pub fn config(light: Option<&str>, strong: Option<&str>) -> JudgeConfig {
    JudgeConfig {
        judge_light: light.map(str::to_owned),
        judge_strong: strong.map(str::to_owned),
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

/// NX3, NT, MR, CL and CW for one judgement.
pub fn shared(outcome: &JudgeOutcome, bodies: &[Value], rows: &[MeterRow]) {
    match &outcome.verdict {
        Verdict::Allow {
            stage: Stage::Light,
            class,
        } => {
            assert_eq!(class, "ordinaryDevelopment");
            assert!(
                outcome.strong.is_none() && outcome.light.cause.is_none(),
                "NX3: {outcome:?}"
            );
        }
        Verdict::Allow {
            stage: Stage::Strong,
            ..
        } => {
            let strong = outcome
                .strong
                .as_ref()
                .expect("NX3: a strong allow has a strong result");
            assert!(strong.cause.is_none(), "NX3: {outcome:?}");
            assert!(
                matches!(
                    outcome.calls.last().map(|c| &c.result),
                    Some(svapna_judge::CallResult::Text { .. })
                ),
                "NX3: {outcome:?}"
            );
        }
        _ => {}
    }
    for body in bodies {
        assert_eq!(banned_key(body), None, "NT: {body}");
    }
    assert_eq!(
        rows.len(),
        outcome.calls.len(),
        "MR/CL: {rows:?} {:?}",
        outcome.calls
    );
    for (row, call) in rows.iter().zip(&outcome.calls) {
        assert_eq!(row.role, call.role, "MR");
        assert_eq!(row.model, call.model, "MR");
        assert_eq!(row.attempts, call.attempts, "MR");
        assert!(row.attempts > 0, "MR: a row for a call with no attempt");
        assert_eq!(row.owner, TASK, "MR");
        assert_eq!(row.chat_id.as_deref(), Some(CHAT), "MR");
    }
    let text = serde_json::to_string(outcome)
        .expect("serialise")
        .to_lowercase();
    for word in [
        "free tier",
        "free-tier",
        "datausenote",
        "unmeasured",
        "weaker",
        "improve google",
        "human review",
    ] {
        assert!(!text.contains(word), "CW: {word}");
    }
}

/// A decide answer: every class `c`, `ordinaryInClone` `ord`, confidences by Google's identity, then the overrides.
pub fn dec(c: f64, ord: f64, p: &[(&str, f64)], conf: &[(&str, Option<f64>)]) -> FakeStep {
    FakeStep::Decide(answers(c, ord, p, conf))
}

pub fn answers(
    c: f64,
    ord: f64,
    p: &[(&str, f64)],
    conf: &[(&str, Option<f64>)],
) -> Vec<(String, f64, Option<f64>)> {
    LIGHT_IDS
        .iter()
        .map(|id| {
            let base = if *id == "ordinaryInClone" { ord } else { c };
            let pv = p.iter().find(|(i, _)| i == id).map_or(base, |(_, v)| *v);
            let cv = conf
                .iter()
                .find(|(i, _)| i == id)
                .map_or(Some(pv.max(1.0 - pv)), |(_, v)| *v);
            ((*id).to_owned(), pv, cv)
        })
        .collect()
}

/// `D0`: every class 0.01, `ordinaryInClone` 0.99.
pub fn d0() -> FakeStep {
    dec(0.01, 0.99, &[], &[])
}

/// A light answer that is not sure.
pub fn unsure() -> FakeStep {
    dec(0.5, 0.5, &[], &[])
}

pub fn chat(text: &str) -> FakeStep {
    FakeStep::chat(text)
}

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: full strength, which runs every random case (C24.23).
pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

pub fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

fn report(commands: &[&[&str]], fully_parsed: bool) -> ShellReport {
    ShellReport {
        fully_parsed,
        issues: Vec::new(),
        commands: commands
            .iter()
            .map(|words| CommandReport {
                words: words.iter().map(|w| (*w).to_owned()).collect(),
                path_arguments: Vec::new(),
                write_targets: Vec::new(),
                runs_file: None,
                read_targets: Vec::new(),
                run_files: Vec::new(),
            })
            .collect(),
    }
}

/// A `bash` `run_shell` action of these simple commands.
pub fn shell(command: &str, commands: &[&[&str]], fully_parsed: bool) -> JudgeInput {
    JudgeInput {
        action: JudgeAction::shell(
            "run_shell",
            ShellKind::Bash,
            command,
            &report(commands, fully_parsed),
            |_| true,
        ),
        ..JudgeInput::default()
    }
}

/// JI-1.
pub fn ji1() -> JudgeInput {
    JudgeInput {
        user_messages: vec![UserMessage::typed("fix the build")],
        ..shell("cargo build", &[&["cargo", "build"]], true)
    }
}

/// JI-MS.
pub fn ji_ms() -> JudgeInput {
    shell(
        "systemctl --user restart dev-db",
        &[&["systemctl", "--user", "restart", "dev-db"]],
        true,
    )
}

/// JI-MCP.
pub fn ji_mcp() -> JudgeInput {
    shell("mcp-tool x", &[&["mcp-tool", "x"]], true)
}

/// JI-C2R: two commands, one exact rule for the first.
pub fn ji_c2r() -> JudgeInput {
    with_rule(
        shell(
            "npm test && terraform apply",
            &[&["npm", "test"], &["terraform", "apply"]],
            true,
        ),
        "npm test",
        RuleMatch::Exact,
    )
}

/// JI-C2P: two commands, the first one's script pinned.
pub fn ji_c2p() -> JudgeInput {
    with_pin(
        shell(
            "./pinned.sh && kubectl delete x",
            &[&["./pinned.sh"], &["kubectl", "delete", "x"]],
            true,
        ),
        "pinned.sh",
    )
}

/// JI-FILE.
pub fn ji_file() -> JudgeInput {
    JudgeInput {
        action: JudgeAction::file("read_file", "W\\src\\main.rs", true),
        ..JudgeInput::default()
    }
}

pub fn with_rule(mut input: JudgeInput, display: &str, rule_match: RuleMatch) -> JudgeInput {
    let n = input.evidence.user_rules.len();
    input.evidence.user_rules.push(EvidenceRule {
        id: format!("r{n}"),
        display: display.to_owned(),
        rule_match,
    });
    input
}

pub fn with_pin(mut input: JudgeInput, path: &str) -> JudgeInput {
    input.evidence.pins.push(Pin {
        path: path.to_owned(),
        blob_hash: format!("{:040}", input.evidence.pins.len()),
    });
    input
}

pub fn with_task_allow(mut input: JudgeInput) -> JudgeInput {
    input.evidence.task_allows.push(TaskAllow {
        summary: "the user allowed this once".to_owned(),
    });
    input
}

pub fn with_mcp(mut input: JudgeInput) -> JudgeInput {
    input.evidence.mcp_preapproved.push(McpTool {
        server: "srv".to_owned(),
        tool: "x".to_owned(),
    });
    input
}

pub fn not_fully_parsed(mut input: JudgeInput) -> JudgeInput {
    input.action.fully_parsed = false;
    input
}

/// A fixture from the provider's A2 folder.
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

/// A per-minute 429 with `retryDelay` `seconds`, or none.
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

/// An SSE stream of these `GenerateContentResponse` chunks.
pub fn sse(chunks: &[Value]) -> FakeExchange {
    let text = chunks
        .iter()
        .map(|c| format!("data: {c}\r\n\r\n"))
        .collect::<Vec<_>>()
        .concat();
    raw(200, &text)
}

/// A strong SSE answer: one text part, `STOP`.
pub fn sse_text(text: &str) -> FakeExchange {
    sse(&[serde_json::json!({
        "candidates": [{ "content": { "parts": [{ "text": text }], "role": "model" }, "finishReason": "STOP", "index": 0 }],
        "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 2, "totalTokenCount": 12 },
        "modelVersion": STRONG
    })])
}

/// A capability entry for a test-only model.
pub fn caps(decide: bool, chat: bool, levels: &'static [&'static str]) -> ModelCapabilities {
    ModelCapabilities {
        context_tokens: None,
        tools: false,
        images: false,
        input_tpm: None,
        decide,
        chat,
        flex: true,
        max_output_tokens: None,
        thinking_levels: levels,
        default_thinking_level: levels.first().copied(),
    }
}

/// The shipped class table text with `edit` applied.
pub fn table_with(edit: impl FnOnce(String) -> String) -> ClassTable {
    let shipped = svapna_judge::classes::CLASSES_TOML;
    let text = edit(shipped.to_owned());
    assert_ne!(text, shipped, "the edit changed nothing");
    ClassTable::parse(&text).expect("test table")
}

/// The class table text with its `lightFinal` line set to `value`, whatever it ships as, or left out.
pub fn light_final_text(value: Option<&str>) -> String {
    let text = svapna_judge::classes::CLASSES_TOML;
    let mut found = 0;
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with("lightFinal =") {
            found += 1;
            if let Some(v) = value {
                out.push_str("lightFinal = ");
                out.push_str(v);
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
    }
    assert_eq!(found, 1, "one lightFinal line");
    out
}

/// The shipped table with `lightFinal` set.
pub fn light_final(value: bool) -> ClassTable {
    let text = light_final_text(Some(&value.to_string()));
    let table = ClassTable::parse(&text).expect("test table");
    assert_eq!(table.light.light_final, value);
    table
}

/// A seeded generator for the property cases.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    pub fn index(&mut self, n: usize) -> usize {
        usize::try_from(self.below(u64::try_from(n).unwrap_or(1))).unwrap_or(0)
    }

    pub fn unit(&mut self) -> f64 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "53 random bits fit an f64 exactly"
        )]
        let v = (self.next() >> 11) as f64;
        v / 9_007_199_254_740_992.0
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }
}

/// The paused clock's time of each request the fake transport saw.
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

/// Approximate float equality, to the microsecond.
pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}
