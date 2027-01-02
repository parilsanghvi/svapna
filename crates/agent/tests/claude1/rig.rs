//! A chat in a plain folder, a store, and runs of the agent's loop on whichever provider a case gives.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_agent::auto::{AutoJudge, AutoSeams, AutoServices, BoxFuture};
use svapna_agent::shell::{AgentJob, Shell};
use svapna_agent::workspace::WorkspaceEnv;
use svapna_agent::{
    CancelToken, ChatHistory, EventSink, InitFuture, InitGit, ProjectConfigBook, RulesBook,
    RunMode, RunOutcome, RunServices, RunSettings, RunWorkspace, TaskRun, Writable, new_task_id,
    run_task, system_prompt, task_record,
};
use svapna_judge::{ClassTable, CompletionJudge, JudgeInput, JudgeOutcome, MeterHandle};
use svapna_protocol::{ChatEvent, ReadOnlyReason, UserMessageSpan};
use svapna_provider::fake_provider::{FakeChat, FakeProvider, FakeRequest};
use svapna_provider::{CallRequest, Part, Provider, TokioClock};
use svapna_store::{Appended, ChatId, ContextBudgets, ProjectId, Store};

use crate::fixture::{Root, unique};

pub const GEMINI: &str = "gemini-helium";
pub const CLAUDE: &str = "claude-sonnet-5-6";

const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every diagnostics line of this process.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Diagnostics;

struct Line(String);

impl tracing::field::Visit for Line {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write as _;
        let _ = write!(self.0, " {}={value:?}", field.name());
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
        lock(&LINES).push(line.0);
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

struct NoJudge;

impl AutoJudge for NoJudge {
    fn judge<'a>(&'a self, _: &'a JudgeInput, _: &'a MeterHandle) -> BoxFuture<'a, JudgeOutcome> {
        panic!("no case here runs in Auto")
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

#[derive(Default)]
struct Sink(Mutex<Vec<Value>>);

impl EventSink for Sink {
    fn publish(&self, _: &ChatId, _: &Appended, event: &ChatEvent) {
        lock(&self.0).push(serde_json::to_value(event).expect("an event"));
    }
}

/// A run about to start; `cancel` is its Stop.
pub struct Ready {
    run: TaskRun,
    sink: Arc<Sink>,
    pub cancel: Arc<CancelToken>,
    pub chat: ChatId,
    pub task: String,
}

/// A run's end.
pub struct Ran {
    pub outcome: RunOutcome,
    pub chat: ChatId,
    pub task: String,
    /// What a window was sent.
    pub sent: Vec<Value>,
}

impl Ready {
    pub async fn go(self) -> Ran {
        let end = tokio::time::timeout(Duration::from_secs(120), Box::pin(run_task(self.run)));
        let outcome = end.await.expect("the run ends").outcome;
        let sent = lock(&self.sink.0).clone();
        Ran {
            outcome,
            chat: self.chat,
            task: self.task,
            sent,
        }
    }
}

pub struct Rig {
    pub root: Root,
    pub store: Arc<Store>,
    home: PathBuf,
    folder: PathBuf,
    pub budgets: ContextBudgets,
}

impl Rig {
    pub fn new(label: &str) -> Self {
        diagnostics();
        let root = Root::new(label);
        let (home, folder) = (root.dir("home"), root.dir("work"));
        root.dir("profile");
        root.write("work/a.txt", "alpha\n");
        Self {
            store: Arc::new(Store::open(&home)),
            root,
            home,
            folder,
            budgets: ContextBudgets::default(),
        }
    }

    pub fn chat(&self) -> ChatId {
        let project = ProjectId::parse(PROJECT).expect("a project id");
        let folder = self.folder.display().to_string();
        let meta = self.store.create_chat(&project, &folder);
        meta.expect("a chat").chat_id
    }

    /// The user's message and the task it opens, as the daemon stores them.
    pub fn open_task(&self, chat: &ChatId, model: &str, text: &str) -> String {
        let span = json!({ "text": text, "origin": "typed" });
        let span: UserMessageSpan = serde_json::from_value(span).expect("a span");
        let seq = self.store.record_user_message(chat, &[span]);
        let task = new_task_id();
        let version = system_prompt().expect("system.md").version;
        let at = "2026-12-31T00:00:00Z";
        let record = task_record(&task, at, seq.expect("the message"), version, model);
        self.store.append_task(chat, &record).expect("the task");
        task
    }

    /// A run of a new task of `chat` on `model`.
    pub fn ready(&self, chat: ChatId, model: &str, provider: Arc<dyn Provider>) -> Ready {
        let task = self.open_task(&chat, model, "hello");
        let cancel = Arc::new(CancelToken::new());
        let sink = Arc::new(Sink::default());
        let run = TaskRun {
            store: Arc::clone(&self.store),
            provider: Arc::clone(&provider),
            sink: sink.clone(),
            clock: Arc::new(TokioClock::new()),
            chat_id: chat.clone(),
            task_id: task.clone(),
            mode: RunMode::Chat,
            folder: self.folder.clone(),
            home: self.home.clone(),
            global_excludes: None,
            system_prompt: system_prompt().expect("system.md").text.to_owned(),
            settings: RunSettings {
                model: Some(model.to_owned()),
                layer1_retries: 2,
                budgets: self.budgets,
                history_tokens: std::collections::BTreeMap::new(),
            },
            history: ChatHistory::from_records(&self.messages_of(&chat)),
            cancel: Arc::clone(&cancel),
            resume: None,
            tool_hook: None,
            workspace: RunWorkspace {
                project_id: ProjectId::parse(PROJECT).expect("a project id"),
                folder: self.folder.clone(),
                root: self.folder.clone(),
                start: String::new(),
                writable: Writable::No {
                    reason: Some(ReadOnlyReason::NotGit),
                    message: "nothing is written here".to_owned(),
                },
            },
            services: Arc::new(self.services(provider)),
            memory: svapna_agent::memory::RunMemory::default(),
        };
        Ready {
            run,
            sink,
            cancel,
            chat,
            task,
        }
    }

    /// One task of a new chat, to its end.
    pub async fn run(&self, model: &str, fake: &FakeProvider) -> Ran {
        self.ready(self.chat(), model, Arc::new(fake.clone()))
            .go()
            .await
    }

    fn services(&self, provider: Arc<dyn Provider>) -> RunServices {
        static SHELL: OnceLock<Shell> = OnceLock::new();
        RunServices {
            outside: None,
            rules: Arc::new(RulesBook::new(self.home.clone())),
            project_configs: Arc::new(ProjectConfigBook::new(self.home.clone())),
            engine: svapna_policy::Engine::new(),
            shell: Arc::new(SHELL.get_or_init(Shell::detect).clone()),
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
            gate: svapna_agent::gate::GateSeams::default(),
            completion: Arc::new(
                CompletionJudge::from_config(None, provider, Arc::new(TokioClock::new())).0,
            ),
            auto: AutoServices {
                judge: Arc::new(NoJudge),
                seams: AutoSeams::default(),
            },
        }
    }

    fn messages_of(&self, chat: &ChatId) -> Vec<Map<String, Value>> {
        self.store.load_chat(chat).expect("the chat").messages
    }

    /// The stored messages of one type.
    pub fn stored(&self, chat: &ChatId, kind: &str) -> Vec<Value> {
        let all = self.messages_of(chat).into_iter().map(Value::Object);
        all.filter(|record| record["type"] == kind).collect()
    }

    /// The `modelCall` records of a chat's log.
    pub fn calls(&self, chat: &ChatId) -> Vec<Value> {
        let log = self.store.read_log(chat).expect("the log");
        let all = log.into_iter().map(Value::Object);
        all.filter(|record| record["type"] == "modelCall").collect()
    }

    /// A chat's meter rows, as stored.
    pub fn rows(&self, chat: &ChatId) -> Vec<Value> {
        let rows = self.store.meter_rows().expect("the meter");
        rows.iter()
            .filter(|row| row.chat_id.as_deref() == Some(chat.as_str()))
            .map(|row| serde_json::to_value(row).expect("a row"))
            .collect()
    }

    /// The diagnostics lines that name a chat.
    pub fn lines(chat: &ChatId) -> Vec<String> {
        let all = lock(&LINES);
        let named = all.iter().filter(|line| line.contains(chat.as_str()));
        named.cloned().collect()
    }
}

pub fn fake() -> FakeProvider {
    FakeProvider::new(Arc::new(TokioClock::new()))
}

/// The chat requests the fake got, in order.
pub fn asked(fake: &FakeProvider) -> Vec<CallRequest> {
    let all = fake.requests().into_iter().map(|request| match request {
        FakeRequest::Call { request, .. } => request,
        FakeRequest::Decide { .. } => panic!("the agent never asks for a decision"),
    });
    all.collect()
}

/// An answer that is one tool call.
pub fn calls(name: &str, args: &Value) -> FakeChat {
    let part = Part::ToolCall {
        call_id: format!("call_{}", unique()),
        name: name.to_owned(),
        args: args.as_object().cloned().expect("an object"),
        provider: None,
    };
    FakeChat {
        parts: vec![part],
        ..FakeChat::text("")
    }
}
