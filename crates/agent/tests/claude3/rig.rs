//! Chats on both providers in a plain folder, the runs of the agent's loop, and what the daemon keeps between them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_agent::auto::{AutoJudge, AutoSeams, AutoServices, BoxFuture};
use svapna_agent::memory::RunMemory;
use svapna_agent::shell::{AgentJob, Shell};
use svapna_agent::workspace::WorkspaceEnv;
use svapna_agent::{
    CancelToken, ChatHistory, EventSink, InitFuture, InitGit, ProjectConfigBook, RepairSettings,
    RulesBook, RunMode, RunOutcome, RunServices, RunSettings, RunWorkspace, TaskRun, Writable,
    continued_record, new_task_id, repair_history, run_task, system_prompt, task_record,
};
use svapna_judge::{ClassTable, CompletionJudge, JudgeInput, JudgeOutcome, MeterHandle};
use svapna_protocol::{
    ChatEvent, ChatMode, ChatPicture, ProviderId, ReadOnlyReason, Secret, TaskRunState,
    UserMessageSpan,
};
use svapna_provider::{
    ClaudeParts, ClaudeProvider, GeminiOptions, GeminiParts, GeminiProvider, Jitter, KeyEntry,
    KeyStore as _, MemoryKeyStore, Providers, TokioClock,
};
use svapna_store::{Appended, ChatId, ContextBudgets, ProjectId, QueueEntry, Store};
use tokio::sync::watch;

use crate::cl::{self, Cl, Reply, SONNET};
use crate::fixture::{Root, unique};
use crate::gm::Tt;

pub const HELIUM: &str = "gemini-helium";

const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
const AT: &str = "2026-12-31T00:00:00Z";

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

/// The diagnostics lines that name a task.
pub fn lines(task: &str) -> Vec<String> {
    let all = lock(&LINES);
    let named = all.iter().filter(|line| line.contains(task));
    named.cloned().collect()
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

/// Every back-off without a server's delay is over at once.
struct NoJitter;

impl Jitter for NoJitter {
    fn sample(&self, _: f64) -> f64 {
        0.0
    }
}

/// What the daemon keeps in memory between runs.
#[derive(Default)]
pub struct Kept {
    points: Mutex<HashMap<(String, String), usize>>,
    without_notes: Mutex<HashSet<String>>,
    queue: Mutex<Vec<QueueEntry>>,
    /// The pictures of the next message (b8).
    pub pictures: Mutex<Vec<ChatPicture>>,
    /// The model each chat was changed to, as it changes.
    picked: Mutex<HashMap<String, watch::Sender<Option<String>>>>,
    /// As `picked`, for the thinking level.
    levels: Mutex<HashMap<String, watch::Sender<Option<String>>>>,
    /// Whether the chat is in Plan mode.
    pub is_planning: AtomicBool,
}

impl Kept {
    pub fn queue(&self, text: &str) {
        lock(&self.queue).push(QueueEntry {
            queue_id: new_task_id(),
            spans: vec![span(text)],
            pictures: std::mem::take(&mut lock(&self.pictures)),
        });
    }

    /// Tells a run of the chat, if one listens.
    fn pick(&self, chat: &ChatId, model: Option<String>) {
        let mut picked = lock(&self.picked);
        let tx = picked.entry(chat.as_str().to_owned()).or_default();
        tx.send_replace(model);
    }

    fn pick_level(&self, chat: &ChatId, level: Option<String>) {
        let mut levels = lock(&self.levels);
        let tx = levels.entry(chat.as_str().to_owned()).or_default();
        tx.send_replace(level);
    }
}

/// The menu of models of one chat, for a run's hook to use.
#[derive(Clone)]
pub struct Menu {
    store: Arc<Store>,
    kept: Arc<Kept>,
    chat: ChatId,
}

impl Menu {
    /// The user picks another model for the chat, as `chat.setModel` stores it.
    pub fn pick(&self, model: &str) {
        let record = json!({ "type": "modelChanged", "model": model });
        let record = record.as_object().expect("a record");
        let stored = self.store.append_message(&self.chat, record);
        stored.expect("the record");
        self.kept.pick(&self.chat, Some(model.to_owned()));
    }

    /// The user picks a thinking level, as `chat.setThinkingLevel` stores it; `None` for the default.
    pub fn level(&self, level: Option<&str>) {
        let record = json!({ "type": "thinkingLevelChanged", "level": level });
        let record = record.as_object().expect("a record");
        let stored = self.store.append_message(&self.chat, record);
        stored.expect("the record");
        self.kept.pick_level(&self.chat, level.map(str::to_owned));
    }
}

pub type Hook = Box<dyn Fn(&Value, &CancelToken) + Send + Sync>;

struct Sink {
    kept: Arc<Kept>,
    providers: Arc<Providers>,
    cancel: Arc<CancelToken>,
    hook: Option<Hook>,
    sent: Mutex<Vec<Value>>,
}

fn key_of(chat: &ChatId, task: &str) -> (String, String) {
    (chat.as_str().to_owned(), task.to_owned())
}

impl EventSink for Sink {
    fn publish(&self, _: &ChatId, _: &Appended, event: &ChatEvent) {
        let event = serde_json::to_value(event).expect("an event");
        lock(&self.sent).push(event.clone());
        if let Some(hook) = &self.hook {
            hook(&event, &self.cancel);
        }
    }
    fn model_watch(&self, chat: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        let picked = lock(&self.kept.picked);
        picked.get(chat.as_str()).map(watch::Sender::subscribe)
    }
    fn thinking_watch(&self, chat: &ChatId) -> Option<watch::Receiver<Option<String>>> {
        let levels = lock(&self.kept.levels);
        levels.get(chat.as_str()).map(watch::Sender::subscribe)
    }
    fn mode(&self, _: &ChatId) -> ChatMode {
        if self.kept.is_planning.load(Ordering::SeqCst) {
            ChatMode::Plan
        } else {
            ChatMode::Ask
        }
    }
    fn reasoning_from(&self, chat: &ChatId, task: &str) -> Option<usize> {
        lock(&self.kept.points).get(&key_of(chat, task)).copied()
    }
    fn reasoning_refused(&self, chat: &ChatId, task: &str, before: usize) {
        lock(&self.kept.points).insert(key_of(chat, task), before);
    }
    fn are_notes_refused(&self, model: &str) -> bool {
        lock(&self.kept.without_notes).contains(model)
    }
    fn notes_refused(&self, model: &str) {
        lock(&self.kept.without_notes).insert(model.to_owned());
    }
    fn has_key(&self, provider: ProviderId) -> bool {
        matches!(self.providers.key(provider), Ok(Some(_)))
    }
    fn has_queued(&self, _: &ChatId) -> bool {
        !lock(&self.kept.queue).is_empty()
    }
    fn take_queued(&self, _: &ChatId) -> Vec<QueueEntry> {
        std::mem::take(&mut lock(&self.kept.queue))
    }
    fn restore_queued(&self, _: &ChatId, entries: Vec<QueueEntry>) {
        let mut queue = lock(&self.kept.queue);
        drop(queue.splice(0..0, entries));
    }
}

/// What a run does besides its script.
#[derive(Default)]
pub struct With {
    pub hook: Option<Hook>,
    /// The user stops while a tool works.
    pub stops_in_tool: bool,
}

/// The user stops as soon as a window hears of this.
pub fn stop_at(kind: &'static str) -> With {
    With {
        hook: Some(Box::new(move |event, cancel| {
            if event["type"] == kind {
                cancel.cancel();
            }
        })),
        stops_in_tool: false,
    }
}

/// A run's end.
pub struct Ran {
    pub outcome: RunOutcome,
    pub task: String,
    /// What a window was sent.
    pub sent: Vec<Value>,
}

impl Ran {
    pub fn of(&self, kind: &str) -> Vec<Value> {
        let all = self.sent.iter().filter(|event| event["type"] == kind);
        all.cloned().collect()
    }

    /// The stop's kind and text.
    pub fn stop(&self) -> (String, String) {
        let errors = self.of("error");
        assert_eq!(errors.len(), 1, "{:?}", self.sent);
        let field = |name: &str| errors[0][name].as_str().expect(name).to_owned();
        (field("kind"), field("message"))
    }
}

/// A chat and the model it was created on.
pub struct Chat {
    pub id: ChatId,
    pub first: String,
}

pub struct Rig {
    pub root: Root,
    pub store: Arc<Store>,
    home: PathBuf,
    folder: PathBuf,
    pub cl: Cl,
    pub gm: Tt,
    pub keys: MemoryKeyStore,
    providers: Arc<Providers>,
    pub kept: Arc<Kept>,
    /// Stands at the end of the system prompt, as a project's rules do.
    pub rules: String,
    /// Stands in the description of a tool.
    pub shell_timeout: u32,
    pub budgets: ContextBudgets,
    /// The history's budget of single models.
    pub history_tokens: BTreeMap<String, u64>,
}

/// A key of Claude's shape, made at run time so that no source holds one.
fn claude_key() -> String {
    let random = uuid::Uuid::now_v7().simple().to_string();
    let tail: String = random.chars().rev().cycle().take(40).collect();
    format!("{}{}{tail}", "sk-ant", "-api03-")
}

pub fn entry(provider: ProviderId) -> KeyEntry {
    KeyEntry::new("svapna-test", provider.as_str())
}

fn span(text: &str) -> UserMessageSpan {
    let span = json!({ "text": text, "origin": "typed" });
    serde_json::from_value(span).expect("a span")
}

impl Rig {
    /// Both keys are stored, and CL answers with this script.
    pub fn new(label: &str, script: impl IntoIterator<Item = Reply>) -> Self {
        Self::reading(label, script, &[])
    }

    /// As `new`, with these models reading pictures (b8).
    pub fn reading(
        label: &str,
        script: impl IntoIterator<Item = Reply>,
        models: &'static [&'static str],
    ) -> Self {
        diagnostics();
        let root = Root::new(label);
        let (home, folder) = (root.dir("home"), root.dir("work"));
        root.dir("profile");
        root.write("work/a.txt", "alpha\n");
        root.write("work/b.txt", "beta\n");
        root.write("work/long.txt", "one line of a long file\n".repeat(400));
        let keys = MemoryKeyStore::new();
        let key = claude_key();
        for (provider, key) in [
            (ProviderId::Claude, key.clone()),
            (ProviderId::Gemini, format!("test-key-{}", unique())),
        ] {
            keys.set(&entry(provider), &Secret::new(key))
                .expect("a key");
        }
        let (cl, gm) = (Cl::new(&key, script), Tt::default());
        let gemini = GeminiProvider::new(GeminiParts {
            transport: Arc::new(gm.clone()),
            keys: Arc::new(keys.clone()),
            entry: entry(ProviderId::Gemini),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
        });
        let parts = ClaudeParts {
            transport: Arc::new(cl.clone()),
            keys: Arc::new(keys.clone()),
            entry: entry(ProviderId::Claude),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
        };
        let claude = ClaudeProvider::new(parts, gemini.secrets().clone());
        Self {
            store: Arc::new(Store::open(&home)),
            root,
            home,
            folder,
            cl,
            gm,
            keys,
            providers: Arc::new(
                Providers::new(gemini)
                    .with_claude_client(claude)
                    .with_picture_models(models),
            ),
            kept: Arc::default(),
            rules: String::new(),
            shell_timeout: 120,
            budgets: ContextBudgets::default(),
            history_tokens: BTreeMap::new(),
        }
    }

    pub fn push(&self, script: impl IntoIterator<Item = Reply>) {
        for reply in script {
            self.cl.push(reply);
        }
    }

    pub fn remove_key(&self, provider: ProviderId) {
        self.keys.delete(&entry(provider)).expect("no key");
    }

    pub fn chat(&self) -> Chat {
        self.chat_on(SONNET)
    }

    pub fn chat_on(&self, model: &str) -> Chat {
        let project = ProjectId::parse(PROJECT).expect("a project id");
        let folder = self.folder.display().to_string();
        let meta = self.store.create_chat(&project, &folder);
        Chat {
            id: meta.expect("a chat").chat_id,
            first: model.to_owned(),
        }
    }

    /// The model the chat's records name.
    pub fn model(&self, chat: &Chat) -> String {
        let picked = self.history(chat).tail().model.clone();
        picked.unwrap_or_else(|| chat.first.clone())
    }

    pub fn menu(&self, chat: &Chat) -> Menu {
        Menu {
            store: Arc::clone(&self.store),
            kept: Arc::clone(&self.kept),
            chat: chat.id.clone(),
        }
    }

    /// The user picks another model for the chat.
    pub fn switch(&self, chat: &Chat, model: &str) {
        self.menu(chat).pick(model);
    }

    pub fn put(&self, chat: &Chat, record: &Value) {
        let record = record.as_object().expect("a record");
        let stored = self.store.append_message(&chat.id, record);
        stored.expect("the record");
    }

    /// The daemon starts anew: its memory is gone, and what a cut run left is repaired.
    pub fn restart(&mut self, chat: &Chat) {
        self.kept = Arc::default();
        self.store = Arc::new(Store::open(&self.home));
        let settings = RepairSettings {
            model: Some(self.model(chat)),
            prompt_version: 1,
        };
        let mut history = self.history(chat);
        repair_history(&self.store, &chat.id, &mut history, &settings).expect("a repair");
    }

    pub fn history(&self, chat: &Chat) -> ChatHistory {
        ChatHistory::from_records(&self.records(chat))
    }

    /// The user's message, and the task it opens or goes on with, as the daemon stores them.
    fn open_task(&self, chat: &Chat, text: &str) -> String {
        let history = self.history(chat);
        let is_open = |state| !matches!(state, TaskRunState::Finished | TaskRunState::Discarded);
        let open = history.last_task().filter(|last| is_open(last.state));
        let open = open.map(|last| last.task_id.clone());
        let pictures = std::mem::take(&mut *lock(&self.kept.pictures));
        let spans = [span(text)];
        let seq = if pictures.is_empty() {
            self.store.record_user_message(&chat.id, &spans)
        } else {
            let id = new_task_id();
            self.store
                .record_queued_user_message(&chat.id, &id, None, &spans, &pictures)
                .map(|stored| stored.seq)
        };
        let seq = seq.expect("the message");
        let task = open.clone().unwrap_or_else(new_task_id);
        let record = if open.is_some() {
            continued_record(&task, seq, AT)
        } else {
            task_record(&task, AT, seq, 1, self.model(chat).as_str())
        };
        self.store.append_task(&chat.id, &record).expect("the task");
        task
    }

    /// The next run: of a message, or of the task that stopped.
    fn ready(&self, chat: &Chat, text: Option<&str>, with: With) -> (TaskRun, Arc<Sink>) {
        let last = self.history(chat);
        let model = self.model(chat);
        self.kept.pick(&chat.id, last.tail().model.clone());
        self.kept.pick_level(&chat.id, last.tail().thinking.clone());
        let (task_id, resume) = if let Some(text) = text {
            (self.open_task(chat, text), None)
        } else {
            let cause = last.tail().resume_cause(Some(&chat.first));
            let cause = cause.expect("a task to go on with");
            assert!(last.declines().may_go_on(&model), "{model}");
            let task = last.last_task().expect("a task").task_id.clone();
            (task, Some(cause))
        };
        let cancel = Arc::new(CancelToken::new());
        let sink = Arc::new(Sink {
            kept: Arc::clone(&self.kept),
            providers: Arc::clone(&self.providers),
            cancel: Arc::clone(&cancel),
            hook: with.hook,
            sent: Mutex::default(),
        });
        let stopper = Arc::clone(&cancel);
        let tool_hook = with.stops_in_tool.then(|| {
            let hook: Arc<dyn Fn() + Send + Sync> = Arc::new(move || stopper.cancel());
            hook
        });
        let prompt = system_prompt().expect("system.md").text;
        let run = TaskRun {
            store: Arc::clone(&self.store),
            provider: self.providers.clone(),
            sink: sink.clone(),
            clock: Arc::new(TokioClock::new()),
            chat_id: chat.id.clone(),
            task_id,
            mode: RunMode::Chat,
            folder: self.folder.clone(),
            home: self.home.clone(),
            global_excludes: None,
            system_prompt: format!("{prompt}{}", self.rules),
            settings: RunSettings {
                model: Some(model),
                layer1_retries: 2,
                budgets: self.budgets,
                history_tokens: self.history_tokens.clone(),
            },
            history: self.history(chat),
            cancel,
            resume,
            tool_hook,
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
            services: Arc::new(self.services()),
            memory: RunMemory::default(),
        };
        (run, sink)
    }

    fn services(&self) -> RunServices {
        static SHELL: OnceLock<Shell> = OnceLock::new();
        let provider = self.providers.clone();
        let (end_check, _) =
            CompletionJudge::from_config(None, provider, Arc::new(TokioClock::new()));
        RunServices {
            outside: None,
            rules: Arc::new(RulesBook::new(self.home.clone())),
            project_configs: Arc::new(ProjectConfigBook::new(self.home.clone())),
            engine: svapna_policy::Engine::new(),
            shell: Arc::new(SHELL.get_or_init(Shell::detect).clone()),
            agent_job: Arc::new(AgentJob::new().expect("the agent job")),
            held_keys: Arc::new(|| Some(Vec::new())),
            shell_timeout: self.shell_timeout,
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
            completion: Arc::new(end_check),
            auto: AutoServices {
                judge: Arc::new(NoJudge),
                seams: AutoSeams::default(),
            },
        }
    }

    pub async fn run(&self, chat: &Chat, text: Option<&str>, with: With) -> Ran {
        let (run, sink) = self.ready(chat, text, with);
        let task = run.task_id.clone();
        let end = tokio::time::timeout(Duration::from_secs(120), Box::pin(run_task(run)));
        let outcome = end.await.expect("the run ends").outcome;
        let sent = lock(&sink.sent).clone();
        Ran {
            outcome,
            task,
            sent,
        }
    }

    pub async fn say(&self, chat: &Chat, text: &str) -> Ran {
        self.run(chat, Some(text), With::default()).await
    }

    /// Continue.
    pub async fn resume(&self, chat: &Chat) -> Ran {
        self.run(chat, None, With::default()).await
    }

    /// The daemon is killed right after a record of this type is stored, and starts anew.
    pub async fn killed(&mut self, chat: &Chat, text: Option<&str>, kind: &'static str) {
        let (told, stored) = tokio::sync::oneshot::channel::<()>();
        let (let_go, held) = std::sync::mpsc::channel::<()>();
        let (told, held) = (Mutex::new(Some(told)), Mutex::new(held));
        let hook: Hook = Box::new(move |event, _| {
            if event["type"] != kind {
                return;
            }
            let told = lock(&told).take();
            if let Some(told) = told {
                let _ = told.send(());
                let _ = lock(&held).recv();
            }
        });
        let with = With {
            hook: Some(hook),
            stops_in_tool: false,
        };
        let (run, _) = self.ready(chat, text, with);
        let run = tokio::spawn(Box::pin(run_task(run)));
        stored.await.expect("the record");
        run.abort();
        assert!(run.await.is_err(), "the run was over before the kill");
        drop(let_go);
        self.restart(chat);
    }

    pub fn records(&self, chat: &Chat) -> Vec<Map<String, Value>> {
        self.store.load_chat(&chat.id).expect("the chat").messages
    }

    /// The stored messages of one type.
    pub fn stored(&self, chat: &Chat, kind: &str) -> Vec<Value> {
        let all = self.records(chat).into_iter().map(Value::Object);
        all.filter(|record| record["type"] == kind).collect()
    }

    /// The `modelCall` records of a chat's log.
    pub fn calls(&self, chat: &Chat) -> Vec<Value> {
        let log = self.store.read_log(&chat.id).expect("the log");
        let all = log.into_iter().map(Value::Object);
        all.filter(|record| record["type"] == "modelCall").collect()
    }

    /// The attempts of each call.
    pub fn attempts(&self, chat: &Chat) -> Vec<u64> {
        let calls = self.calls(chat);
        let attempts = calls.iter().map(|call| call["attempts"].as_u64());
        attempts.map(|n| n.expect("a number")).collect()
    }

    /// A chat's meter rows, as stored.
    pub fn rows(&self, chat: &Chat) -> Vec<Value> {
        let rows = self.store.meter_rows().expect("the meter");
        rows.iter()
            .filter(|row| row.chat_id.as_deref() == Some(chat.id.as_str()))
            .map(|row| serde_json::to_value(row).expect("a row"))
            .collect()
    }

    /// The requests Claude got.
    pub fn bodies(&self) -> Vec<Value> {
        self.cl.seen().iter().map(cl::Seen::json).collect()
    }

    pub fn last_body(&self) -> Value {
        self.bodies().pop().expect("a request")
    }

    /// Every request was accepted, and every answer asked for.
    pub fn done(&self) {
        let refused = self.cl.refused();
        assert!(refused.is_empty(), "Claude refused: {refused:?}");
        self.used();
    }

    pub fn used(&self) {
        assert_eq!(self.cl.left(), 0, "answers nobody asked for");
        self.gm.done(false).expect("Gemini's script");
    }
}
