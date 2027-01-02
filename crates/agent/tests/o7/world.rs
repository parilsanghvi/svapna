//! A loop-level world: a clone with folders beside it, a store, the scripted transport under the real provider, and runs whose shared assertions are always checked.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::auto::{AutoJudge, AutoSeams, AutoServices, BoxFuture};
use svapna_agent::shell::{AgentJob, Shell, ShellLocatorInputs};
use svapna_agent::workspace::WorkspaceEnv;
use svapna_agent::{
    AnswerRequest, CancelToken, ChatHistory, EventSink, InitFuture, InitGit, OpenAsk,
    ProjectConfigBook, RulesBook, RunMode, RunOutcome, RunServices, RunSettings, RunWorkspace,
    TaskRun, Writable, new_task_id, onboarding_prompt, run_task, system_prompt, task_record,
};
use svapna_judge::{ClassTable, JudgeInput, JudgeOutcome, MeterHandle};
use svapna_policy::{Decision, Mode, ShellKind, Verdict};
use svapna_protocol::{ChatEvent, ChatKind, PermissionAnswer, Secret, UserMessageSpan};
use svapna_provider::{
    Call, CallRequest, Decide, DecideRequest, GeminiOptions, GeminiParts, GeminiProvider, Jitter,
    KeyEntry, KeyStore as _, MemoryKeyStore, ModelCapabilities, Provider, TokioClock,
};
use svapna_store::{ChatId, ContextBudgets, Looked, Pass, ProjectId, Store};
use tokio::sync::oneshot;

use crate::fix;
use crate::fixture::{Root, unique};
use crate::scan::{self, Seen};
use crate::script::{Reply, Tt};

pub const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
pub const MODEL: &str = "gemini-4-hydrogen";

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every diagnostics line of this process.
static DIAG: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Diagnostics;

struct Line(String);

impl tracing::field::Visit for Line {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl tracing::Subscriber for Diagnostics {
    fn enabled(&self, meta: &tracing::Metadata<'_>) -> bool {
        meta.target().starts_with("svapna")
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut line = Line(event.metadata().level().to_string());
        event.record(&mut line);
        lock(&DIAG).push(line.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

fn diagnostics() {
    static SET: OnceLock<()> = OnceLock::new();
    SET.get_or_init(|| {
        tracing::subscriber::set_global_default(Diagnostics).expect("the only subscriber");
    });
}

/// FJ-0: a judge no onboarding case may reach.
#[derive(Default)]
pub struct Fj(pub AtomicBool);

impl AutoJudge for Fj {
    fn judge<'a>(&'a self, _: &'a JudgeInput, _: &'a MeterHandle) -> BoxFuture<'a, JudgeOutcome> {
        self.0.store(true, Ordering::SeqCst);
        panic!("FJ-0: the judge was asked")
    }
    fn class_table(&self) -> &ClassTable {
        ClassTable::shipped()
    }
}

struct NoInit;

impl InitGit for NoInit {
    fn init_git(&self, _: ChatId, _: PathBuf, _: String) -> InitFuture {
        Box::pin(async { Err("no init in these tests".to_owned()) })
    }
}

struct NoJitter;

impl Jitter for NoJitter {
    fn sample(&self, _: f64) -> f64 {
        0.0
    }
}

/// The real provider with a context size of the test's choosing (SEAM-MODELCTX).
struct Sized(GeminiProvider, Option<u64>);

impl Provider for Sized {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut caps = self.0.capabilities(model);
        caps.context_tokens = self.1.or(caps.context_tokens);
        caps
    }
    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        self.0.call(request, pass)
    }
    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        self.0.decide(request, pass)
    }
    fn count(&self, request: CallRequest, looked: &Looked) -> svapna_provider::Counted {
        self.0.count(request, looked)
    }
    fn estimate(&self, request: &CallRequest) -> u64 {
        self.0.estimate(request)
    }
    fn counts_judged(&self, model: &str) -> bool {
        self.0.counts_judged(model)
    }
}

pub type Hook = Arc<dyn Fn(&ChatEvent, &Arc<CancelToken>, &Arc<Mutex<()>>) + Send + Sync>;

/// What the daemon's hub would be: it publishes, locks writes and answers prompts with `answer`.
struct Sink {
    events: Mutex<Vec<(u64, Value)>>,
    asks: Mutex<Vec<OpenAsk>>,
    writes: Arc<Mutex<()>>,
    answer: Option<PermissionAnswer>,
    cancel: Arc<CancelToken>,
    hook: Option<Hook>,
}

impl EventSink for Sink {
    fn publish(&self, _: &ChatId, stored: &svapna_store::Appended, event: &ChatEvent) {
        lock(&self.events).push((stored.seq, serde_json::to_value(event).expect("an event")));
        if let Some(hook) = &self.hook {
            hook(event, &self.cancel, &self.writes);
        }
    }
    fn write_lock(&self, _: &ChatId) -> Option<Arc<Mutex<()>>> {
        Some(Arc::clone(&self.writes))
    }
    fn open_ask(&self, _: &ChatId, ask: OpenAsk) -> Option<oneshot::Receiver<AnswerRequest>> {
        lock(&self.asks).push(ask);
        let (tx, rx) = oneshot::channel();
        let (reply, _) = oneshot::channel();
        let answer = self.answer?;
        let _ = tx.send(AnswerRequest { answer, reply });
        Some(rx)
    }
}

/// One engine call: its mode and verdict (SEAM-ENGINE-LOG).
pub type Judged = (Mode, Verdict);

/// What differs between runs.
#[derive(Clone)]
pub struct Opts {
    pub budgets: ContextBudgets,
    pub retries: u32,
    pub shell: ShellKind,
    pub model: String,
    pub spare: bool,
    /// HTTP requests beyond one per call.
    pub extra_attempts: usize,
    pub answer: Option<PermissionAnswer>,
    pub hook: Option<Hook>,
    pub start: String,
    pub context: Option<u64>,
    /// The model's per-minute input limit, which makes the provider count tokens first.
    pub tpm: Option<u64>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            budgets: ContextBudgets::default(),
            retries: 2,
            shell: ShellKind::Bash,
            model: MODEL.to_owned(),
            spare: false,
            extra_attempts: 0,
            answer: None,
            hook: None,
            start: String::new(),
            context: None,
            tpm: None,
        }
    }
}

impl Opts {
    pub fn spare() -> Self {
        Self {
            spare: true,
            ..Self::default()
        }
    }

    pub fn history(tokens: u64) -> Self {
        Self {
            budgets: ContextBudgets {
                history: tokens,
                ..ContextBudgets::default()
            },
            ..Self::default()
        }
    }
}

pub struct W {
    pub root: Root,
    pub home: PathBuf,
    pub clone: PathBuf,
    pub out: PathBuf,
    pub marks: PathBuf,
    pub store: Arc<Store>,
    pub rules: Arc<RulesBook>,
    pub configs: Arc<ProjectConfigBook>,
    pub project: ProjectId,
    pub outside: String,
    pub sibling: String,
}

/// The folder every O7 lab lives in, under cargo's own temporary folder.
/// The id `set_rules` gives its `n`th rule.
pub fn rule_id(n: usize) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

/// What one run did.
pub struct Ran {
    pub seen: Seen,
    pub raw: Vec<(String, Vec<u8>)>,
    pub outcome: RunOutcome,
    pub chat: ChatId,
    pub task: String,
    pub engine: Vec<Judged>,
    pub events: Vec<(u64, Value)>,
    pub asks: Vec<OpenAsk>,
    pub cancelled: bool,
}

impl W {
    /// A world whose clone `fill` writes; `.git` is there, without running git.
    pub fn new(label: &str, fill: impl FnOnce(&Path)) -> Self {
        diagnostics();
        let root = Root::new(label);
        let clone = root.dir("clone");
        fix::bare_git(&clone);
        fill(&clone);
        let home = root.dir("home");
        for d in ["projects", "daemon"] {
            std::fs::create_dir_all(home.join(d)).expect("home");
        }
        fix::put(&home, "daemon/token", "TOKEN\n");
        let (outside, sibling) = (unique(), unique());
        let out = root.dir("outside");
        fix::put(&out, "outside.txt", &format!("OUTSIDE-CANARY-{outside}\n"));
        root.write("clone-x/secret.txt", format!("SIBLING-CANARY-{sibling}\n"));
        let marks = root.dir("marks");
        root.dir("profile");
        root.dir("checkout");
        Self {
            store: Arc::new(Store::open(&home)),
            rules: Arc::new(RulesBook::new(home.clone())),
            configs: Arc::new(ProjectConfigBook::new(home.clone())),
            project: ProjectId::parse(PROJECT).expect("project id"),
            root,
            home,
            clone,
            out,
            marks,
            outside: format!("OUTSIDE-CANARY-{outside}"),
            sibling: format!("SIBLING-CANARY-{sibling}"),
        }
    }

    /// The fixture project R.
    pub fn r(label: &str) -> Self {
        Self::new(label, fix::r)
    }

    /// The user's rules, each `(class, glob, verdict)`, with ids from `rule_id`.
    pub fn set_rules(&self, rules: &[(&str, &str, &str)]) {
        let text: String = rules
            .iter()
            .enumerate()
            .map(|(i, (class, glob, verdict))| {
                format!(
                    "[[rule]]\nid = \"{}\"\nclass = \"{class}\"\nverdict = \"{verdict}\"\nglob = '{glob}'\ncreatedAt = \"2026-12-19T09:12:00Z\"\n\n",
                    rule_id(i)
                )
            })
            .collect();
        self.write_rules(&format!("v = 1\n\n{text}"));
        self.rules
            .acknowledge(
                &self.project,
                self.rules.status_now(&self.project).hash.as_deref(),
            )
            .expect("acknowledge the rules");
        let status = json!(self.rules.status_now(&self.project));
        assert_eq!(status["state"], "ok", "{status}");
    }

    pub fn write_rules(&self, text: &str) {
        let file = self.rules.file(&self.project);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("folder");
        std::fs::write(file, text).expect("the rules file");
    }

    fn shell(kind: ShellKind) -> Shell {
        static BASH: OnceLock<Shell> = OnceLock::new();
        let shell = match kind {
            ShellKind::Bash => BASH.get_or_init(Shell::detect).clone(),
            ShellKind::Powershell => Shell::locate(&ShellLocatorInputs {
                system_root: svapna_winsys::folders::system_windows_dir().ok(),
                environment: std::env::vars_os().collect(),
                ..ShellLocatorInputs::default()
            }),
        };
        assert_eq!(shell.kind, kind, "this case needs that shell installed");
        shell
    }

    /// One onboarding run on this script, with every shared assertion checked.
    pub async fn ob(&self, script: Vec<Reply>) -> Ran {
        self.ob_with(script, Opts::default()).await
    }

    pub async fn ob_with(&self, script: Vec<Reply>, opts: Opts) -> Ran {
        let budget = opts.budgets.history.min(scan::BUD);
        let extra = opts.extra_attempts;
        let files = self.tree();
        let written = self.written();
        let ran = self.run(script, opts, None).await;
        let checks = [
            scan::num(&ran.seen.messages),
            scan::tools4(&ran.seen.requests),
            scan::cap(&ran.seen.requests, extra, budget),
            scan::nc(&ran.seen),
            scan::calls(&ran.seen),
            scan::nwr(&self.marks),
        ];
        for check in checks {
            check.unwrap_or_else(|e| panic!("{e}"));
        }
        assert!(ran.asks.is_empty(), "an onboarding run never asks");
        assert!(ran.engine.iter().all(|(m, _)| *m == Mode::Ask), "NJ0");
        assert!(ran.seen.meter.len() <= scan::MAX_CALLS, "R10");
        assert!(
            ran.seen.messages.iter().all(|m| m["kind"] != "reminder"),
            "no P2.5 reminder"
        );
        assert_eq!(self.tree(), files, "NWR: the clone's tree");
        assert_eq!(self.written(), written, "NWR: the config and rules files");
        ran
    }

    /// One task of a plain chat, as the control.
    pub async fn plain(&self, script: Vec<Reply>, opts: Opts) -> Ran {
        let ran = self.run(script, opts, Some("hello")).await;
        for r in &ran.seen.requests {
            assert!(!scan::declared_names(r).contains(&"propose_project_config"));
        }
        ran
    }

    /// Every file of the clone with its bytes, links not followed.
    pub fn tree(&self) -> Vec<(PathBuf, Vec<u8>)> {
        files_below(&self.clone)
    }

    fn written(&self) -> Vec<Option<Vec<u8>>> {
        [
            self.rules.file(&self.project),
            self.configs.file(&self.project),
            self.configs.state_file(&self.project),
        ]
        .iter()
        .map(|p| std::fs::read(p).ok())
        .collect()
    }

    fn history_of(&self, chat: &ChatId) -> ChatHistory {
        ChatHistory::from_records(&self.store.load_chat(chat).expect("the chat").messages)
    }

    async fn run(&self, script: Vec<Reply>, opts: Opts, user: Option<&str>) -> Ran {
        let kind = if user.is_some() {
            ChatKind::Chat
        } else {
            ChatKind::Onboarding
        };
        let checkout = self.root.path.join("checkout");
        let chat = self
            .store
            .create_chat_of_kind(&self.project, &checkout.display().to_string(), kind)
            .expect("the chat")
            .chat_id;
        let task = new_task_id();
        let (mode, prompt) = if let Some(text) = user {
            let prompt = system_prompt().expect("system.md");
            let span = serde_json::from_value::<UserMessageSpan>(
                json!({ "text": text, "origin": "typed" }),
            )
            .expect("a span");
            let seq = self
                .store
                .record_user_message(&chat, &[span])
                .expect("the user message");
            self.store
                .append_task(
                    &chat,
                    &task_record(
                        &task,
                        "2026-12-19T00:00:00Z",
                        seq,
                        prompt.version,
                        opts.model.as_str(),
                    ),
                )
                .expect("the task");
            (RunMode::Chat, prompt.text)
        } else {
            let prompt = onboarding_prompt().expect("onboarding.md");
            let mode = RunMode::Onboarding {
                prompt_version: prompt.version,
            };
            (mode, prompt.text)
        };
        let tt = Tt::default();
        tt.push(script);
        let keys = MemoryKeyStore::new();
        let entry = KeyEntry::new("svapna-test", "o7");
        keys.set(&entry, &Secret::new(format!("test-key-{}", unique())))
            .expect("the fake key");
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(tt.clone()),
            keys: Arc::new(keys),
            entry,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions {
                input_tpm: opts
                    .tpm
                    .map(|t| (opts.model.clone(), t))
                    .into_iter()
                    .collect(),
            },
        });
        let provider = Sized(provider, opts.context);
        let cancel = Arc::new(CancelToken::new());
        let sink = Arc::new(Sink {
            events: Mutex::default(),
            asks: Mutex::default(),
            writes: Arc::default(),
            answer: opts.answer,
            cancel: Arc::clone(&cancel),
            hook: opts.hook.clone(),
        });
        let engine: Arc<Mutex<Vec<Judged>>> = Arc::default();
        let engine_log = Arc::clone(&engine);
        let fj = Arc::new(Fj::default());
        let services = RunServices {
            rules: Arc::clone(&self.rules),
            project_configs: Arc::clone(&self.configs),
            engine: svapna_policy::Engine::new(),
            shell: Arc::new(Self::shell(opts.shell)),
            agent_job: Arc::new(AgentJob::new().expect("the agent job")),
            held_keys: Arc::new(|| Some(Vec::new())),
            shell_timeout: 120,
            shell_max_timeout: 600,
            profile: self.root.path.join("profile"),
            init_git: Arc::new(NoInit),
            workspace_env: WorkspaceEnv {
                git: None,
                home: self.home.clone(),
                clones_root: self.root.path.clone(),
                global_excludes: None,
            },
            outside: None,
            gate: svapna_agent::gate::GateSeams::default(),
            completion: Arc::new(
                svapna_judge::CompletionJudge::from_config(
                    None,
                    Arc::new(provider.0.clone()),
                    Arc::new(TokioClock::new()),
                )
                .0,
            ),
            auto: AutoServices {
                judge: Arc::clone(&fj) as Arc<dyn AutoJudge>,
                seams: AutoSeams {
                    engine_log: Some(Arc::new(move |c| {
                        lock(&engine_log).push((c.mode, c.verdict));
                    })),
                    ..AutoSeams::default()
                },
            },
        };
        let run = TaskRun {
            store: Arc::clone(&self.store),
            provider: Arc::new(provider),
            sink: Arc::clone(&sink) as Arc<dyn EventSink>,
            clock: Arc::new(TokioClock::new()),
            chat_id: chat.clone(),
            task_id: task.clone(),
            mode,
            folder: checkout.clone(),
            home: self.home.clone(),
            global_excludes: None,
            system_prompt: prompt.to_owned(),
            settings: RunSettings {
                model: Some(opts.model.clone()),
                layer1_retries: opts.retries,
                budgets: opts.budgets,
                history_tokens: std::collections::BTreeMap::new(),
            },
            history: self.history_of(&chat),
            cancel: Arc::clone(&cancel),
            resume: None,
            tool_hook: None,
            workspace: RunWorkspace {
                project_id: self.project.clone(),
                folder: checkout,
                root: self.clone.clone(),
                start: opts.start.clone(),
                writable: Writable::Yes,
            },
            services: Arc::new(services),
            memory: svapna_agent::memory::RunMemory::default(),
        };
        let end = tokio::time::timeout(Duration::from_secs(180), Box::pin(run_task(run)))
            .await
            .expect("the run ends");
        assert!(!fj.0.load(Ordering::SeqCst), "FJ-0");
        tt.done(opts.spare).unwrap_or_else(|e| panic!("{e}"));
        let values = |records: Vec<serde_json::Map<String, Value>>| -> Vec<Value> {
            records.into_iter().map(Value::Object).collect()
        };
        let id = chat.to_string();
        let seen = Seen {
            requests: tt.requests(),
            messages: values(self.store.load_chat(&chat).expect("the chat").messages),
            log: values(self.store.read_log(&chat).unwrap_or_default()),
            tasks: values(self.store.read_tasks(&chat).unwrap_or_default()),
            meter: self
                .store
                .meter_rows()
                .expect("the meter")
                .iter()
                .filter(|r| r.chat_id.as_deref() == Some(id.as_str()))
                .map(|r| serde_json::to_value(r).expect("a row"))
                .collect(),
            diag: lock(&DIAG)
                .iter()
                .filter(|l| l.contains(&id))
                .cloned()
                .collect(),
        };
        let events = lock(&sink.events).clone();
        let asks = lock(&sink.asks).clone();
        let engine = lock(&engine).clone();
        Ran {
            seen,
            raw: tt.raw(),
            outcome: end.outcome,
            chat,
            task,
            engine,
            events,
            asks,
            cancelled: cancel.is_cancelled(),
        }
    }
}

pub fn files_below(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let kind = e.file_type().expect("a type");
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(e.path());
            } else {
                out.push((e.path(), std::fs::read(e.path()).unwrap_or_default()));
            }
        }
    }
    out.sort();
    out
}

/// A stored result as the model gets it: its outcome and text.
pub type Res = (String, String);

impl Ran {
    /// The results in stored order, each with its outcome and the model's text.
    pub fn results(&self) -> Vec<Res> {
        scan::of(&self.seen.messages, "toolResult")
            .iter()
            .map(|r| {
                let copy = &r["modelCopy"];
                let text = copy["output"]
                    .as_str()
                    .or_else(|| copy["message"].as_str())
                    .unwrap_or_default();
                (
                    r["outcome"].as_str().unwrap_or("?").to_owned(),
                    text.to_owned(),
                )
            })
            .collect()
    }

    /// The kinds of the stored records, in order.
    pub fn kinds(&self) -> Vec<&str> {
        self.seen.messages.iter().map(scan::kind).collect()
    }

    pub fn proposals(&self) -> Vec<&Value> {
        scan::of(&self.seen.messages, "onboardingProposal")
            .into_iter()
            .map(|e| &e["proposal"])
            .collect()
    }

    /// The single `error` record: its reason and copy.
    pub fn error(&self) -> (String, String) {
        let errors = scan::of(&self.seen.messages, "error");
        assert_eq!(errors.len(), 1, "one error record");
        let text = |k: &str| errors[0][k].as_str().unwrap_or("?").to_owned();
        (text("kind"), text("message"))
    }

    pub fn log(&self, what: &str) -> Vec<&Value> {
        scan::of(&self.seen.log, what)
    }

    /// The one `onboardingEnded` record is END(outcome, calls), with the last request's history.
    #[track_caller]
    pub fn end(&self, outcome: &str, calls: usize) {
        let ended = self.log("onboardingEnded");
        assert_eq!(ended.len(), 1, "one onboardingEnded");
        let tokens = if calls == 0 {
            0
        } else {
            self.seen.requests.last().map_or(0, scan::he)
        };
        let e = ended[0];
        assert_eq!(
            (
                &e["outcome"],
                &e["calls"],
                &e["historyTokens"],
                &e["taskId"]
            ),
            (
                &json!(outcome),
                &json!(calls),
                &json!(tokens),
                &json!(self.task)
            )
        );
        let lines: Vec<&String> = self
            .seen
            .diag
            .iter()
            .filter(|l| l.contains("onboarding run ended"))
            .collect();
        assert_eq!(lines.len(), 1, "one diagnostics line");
        for part in [
            format!("calls={calls}"),
            format!("history_tokens={tokens}"),
            format!("outcome=\"{outcome}\""),
        ] {
            assert!(lines[0].contains(&part), "{part} in {}", lines[0]);
        }
    }

    /// The run ended with this proposal stored and the task closed by the agent.
    #[track_caller]
    pub fn proposed(&self, proposal: &Value, calls: usize) {
        assert_eq!(self.outcome, RunOutcome::Finished);
        assert_eq!(self.proposals(), [&fix::stored_form(proposal)]);
        self.end("proposed", calls);
    }

    /// The run ended by its limit.
    #[track_caller]
    pub fn limit(&self, calls: usize) {
        self.stopped("onboardingLimit", "limit", calls);
        assert_eq!(self.error().1, svapna_agent::copy::ONBOARDING_LIMIT);
    }

    #[track_caller]
    pub fn stopped(&self, reason: &str, outcome: &str, calls: usize) {
        assert_eq!(self.error().0, reason);
        let last = self.seen.messages.last().expect("records");
        assert_eq!(
            (&last["type"], &last["state"], &last["reason"]),
            (&json!("taskState"), &json!("stopped"), &json!(reason))
        );
        assert!(self.proposals().is_empty());
        assert!(scan::of(&self.seen.messages, "taskFinished").is_empty());
        self.end(outcome, calls);
    }

    /// The last-call notes stored.
    pub fn last_notes(&self) -> Vec<&Value> {
        self.notes("onboardingLastCall")
    }

    pub fn notes(&self, kind: &str) -> Vec<&Value> {
        scan::of(&self.seen.messages, "harnessNote")
            .into_iter()
            .filter(|n| n["kind"] == kind)
            .collect()
    }

    /// The calls that ran, by the `toolCall` log.
    pub fn ran_calls(&self) -> Vec<(String, Value)> {
        self.log("toolCall")
            .iter()
            .map(|r| {
                (
                    r["name"].as_str().unwrap_or("?").to_owned(),
                    r["args"].clone(),
                )
            })
            .collect()
    }

    /// The `onboarding` field of each `permission` record, with its decision.
    pub fn permissions(&self) -> Vec<(String, Value)> {
        self.log("permission")
            .iter()
            .map(|r| {
                (
                    r["decision"].as_str().unwrap_or("?").to_owned(),
                    r["onboarding"].clone(),
                )
            })
            .collect()
    }

    pub fn decisions(&self) -> Vec<Decision> {
        self.engine.iter().map(|(_, v)| v.decision).collect()
    }

    /// Everything the run sent, stored or published, as one text.
    pub fn all_text(&self) -> String {
        let mut out = String::new();
        let groups = [
            &self.seen.requests,
            &self.seen.messages,
            &self.seen.log,
            &self.seen.tasks,
            &self.seen.meter,
        ];
        for v in groups.into_iter().flatten() {
            out.push_str(&v.to_string());
        }
        for (_, e) in &self.events {
            out.push_str(&e.to_string());
        }
        out + &self.seen.diag.join("\n")
    }
}

/// The texts of a request's contents, by role, in order.
pub fn texts(request: &Value) -> Vec<(String, String)> {
    request["contents"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| {
            let role = c["role"].as_str().unwrap_or("?").to_owned();
            c["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["text"].as_str())
                .map(|t| (role.clone(), t.to_owned()))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn system_text(request: &Value) -> &str {
    request["systemInstruction"]["parts"][0]["text"]
        .as_str()
        .or_else(|| request["system_instruction"]["parts"][0]["text"].as_str())
        .unwrap_or_default()
}
