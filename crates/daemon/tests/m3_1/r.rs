//! A task's runs without a daemon, over a reader that takes every tree: for memories the checker refuses, and for reads that fail in every way.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Map, Value, json};
use svapna_agent::auto::{AutoJudge, AutoSeams, AutoServices};
use svapna_agent::memory::{MemorySource, RunMemory, StartMemory};
use svapna_agent::shell::{AgentJob, Shell};
use svapna_agent::workspace::WorkspaceEnv;
use svapna_agent::{
    AnswerRequest, CancelToken, ChatHistory, EventSink, InitFuture, InitGit, OpenAsk,
    ProjectConfigBook, RulesBook, RunMode, RunOutcome, RunServices, RunSettings, RunWorkspace,
    TaskRun, Writable, new_task_id, run_task, system_prompt, task_record,
};
use svapna_protocol::{ChatEvent, ChatKind, Secret, UserMessageSpan};
use svapna_provider::{
    GeminiOptions, GeminiParts, GeminiProvider, KeyEntry, KeyStore as _, MemoryKeyStore, TokioClock,
};
use svapna_store::{Appended, ChatId, ContextBudgets, ProjectId, Store};
use tokio::sync::oneshot;

use crate::h3::{Fj, FjSeam};
use crate::support::{NoJitter, Req, Root, Tt, canary_key, say, turn};
use crate::t::{Got, results_in};
use crate::w::U;

pub const MODEL: &str = "gemini-4-hydrogen";

struct NoInit;

impl InitGit for NoInit {
    fn init_git(&self, _: ChatId, _: PathBuf, _: String) -> InitFuture {
        Box::pin(async { Err("no init in these tests".to_owned()) })
    }
}

#[derive(Default)]
struct Sink {
    events: Mutex<Vec<Value>>,
    writes: Arc<Mutex<()>>,
}

impl EventSink for Sink {
    fn publish(&self, _: &ChatId, _: &Appended, event: &ChatEvent) {
        let event = serde_json::to_value(event).expect("an event");
        self.events.lock().expect("events").push(event);
    }
    fn write_lock(&self, _: &ChatId) -> Option<Arc<Mutex<()>>> {
        Some(Arc::clone(&self.writes))
    }
    fn open_ask(&self, _: &ChatId, ask: OpenAsk) -> Option<oneshot::Receiver<AnswerRequest>> {
        panic!("a memory call asked: {ask:?}")
    }
}

/// A chat with one open task.
pub struct R {
    pub source: Option<MemorySource>,
    pub tt: Tt,
    root: Root,
    store: Arc<Store>,
    project: ProjectId,
    chat: ChatId,
    task: String,
}

fn values(records: Vec<Map<String, Value>>) -> Vec<Value> {
    records.into_iter().map(Value::Object).collect()
}

fn span(text: &str) -> UserMessageSpan {
    serde_json::from_value(json!({ "text": text, "origin": "typed" })).expect("a span")
}

/// The reader of this memory, lent as the daemon lends its own.
pub fn lends(u: &Arc<U>) -> MemorySource {
    let u = Arc::clone(u);
    Arc::new(move || Some(u.lent()))
}

impl R {
    /// A task of this project that opened on this memory.
    pub async fn on(u: &Arc<U>, project: &str) -> Self {
        let start = u.open(project, 2_000).await.start;
        Self::with(Some(lends(u)), project, &start)
    }

    /// A task with this start record.
    pub fn with(source: Option<MemorySource>, project: &str, start: &StartMemory) -> Self {
        let root = Root::new("m3-run");
        for dir in ["home/projects", "home/daemon", "folder", "profile"] {
            std::fs::create_dir_all(root.path.join(dir)).expect("mkdir");
        }
        root.write("folder/a.txt", "one\n");
        let store = Arc::new(Store::open(root.path.join("home")));
        let project = ProjectId::parse(project).expect("a project id");
        let folder = root.path.join("folder").display().to_string();
        let chat = store.create_chat_of_kind(&project, &folder, ChatKind::Chat);
        let chat = chat.expect("a chat").chat_id;
        let seq = store.record_user_message(&chat, &[span("go")]);
        let seq = seq.expect("the message");
        let task = new_task_id();
        let version = system_prompt().expect("system.md").version;
        let mut record = task_record(&task, "2026-12-19T10:00:00Z", seq, version, MODEL);
        start.record_in(&mut record);
        store.append_task(&chat, &record).expect("the task");
        Self {
            source,
            tt: Tt::default(),
            root,
            store,
            project,
            chat,
            task,
        }
    }

    fn says(&self, text: &str) {
        let said = self.store.record_user_message(&self.chat, &[span(text)]);
        said.expect("the message");
    }

    pub fn messages(&self) -> Vec<Value> {
        values(self.store.load_chat(&self.chat).expect("the chat").messages)
    }

    /// One run of the task, which makes these turns of calls and then only talks; the new results.
    pub async fn calls(&self, turns: &[&[Value]]) -> Vec<Got> {
        let messages = self.messages();
        let before = results_in(&messages).len();
        if messages.len() > 1 {
            self.says("on");
        }
        for parts in turns {
            self.tt.push(turn(parts, "STOP"));
        }
        self.tt.push(say("ok"));
        let outcome = self.run().await;
        assert_eq!(outcome, RunOutcome::Waiting, "{:#?}", self.messages());
        assert_eq!(self.tt.remaining(), 0);
        results_in(&self.messages()).split_off(before)
    }

    /// One call in a run of its own.
    pub async fn call(&self, part: Value) -> Got {
        let mut got = self.calls(&[&[part]]).await;
        assert_eq!(got.len(), 1);
        got.remove(0)
    }

    /// Closes the task with `finish_task`; its `taskFinished` as stored.
    pub async fn finish(&self) -> Value {
        self.says("on");
        self.tt.push(crate::w::fin("done"));
        let outcome = self.run().await;
        assert_eq!(outcome, RunOutcome::Finished, "{:#?}", self.messages());
        let messages = self.messages();
        let close = messages.iter().rfind(|r| r["type"] == "taskFinished");
        close.expect("a close").clone()
    }

    pub fn requests(&self) -> Vec<Req> {
        self.tt.model_requests()
    }

    /// Runs the task on the scripted turns.
    pub async fn run(&self) -> RunOutcome {
        static SHELL: OnceLock<Shell> = OnceLock::new();
        let home = self.root.path.join("home");
        let folder = self.root.path.join("folder");
        let keys = MemoryKeyStore::new();
        let entry = KeyEntry::new("svapna-test", "m3");
        keys.set(&entry, &Secret::new(canary_key())).expect("a key");
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(self.tt.clone()),
            keys: Arc::new(keys),
            entry,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
        });
        let (completion, _) = svapna_judge::CompletionJudge::from_config(
            None,
            Arc::new(provider.clone()),
            Arc::new(TokioClock::new()),
        );
        let services = RunServices {
            rules: Arc::new(RulesBook::new(home.clone())),
            project_configs: Arc::new(ProjectConfigBook::new(home.clone())),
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
                home: home.clone(),
                clones_root: self.root.path.clone(),
                global_excludes: None,
            },
            outside: None,
            gate: svapna_agent::gate::GateSeams::default(),
            completion: Arc::new(completion),
            auto: AutoServices {
                judge: Arc::new(FjSeam(Fj::new())) as Arc<dyn AutoJudge>,
                meter_provider: svapna_store::Provider::Fake,
                seams: AutoSeams::default(),
            },
        };
        let messages = self.store.load_chat(&self.chat).expect("the chat").messages;
        let run = TaskRun {
            store: Arc::clone(&self.store),
            provider: Arc::new(provider),
            sink: Arc::new(Sink::default()),
            clock: Arc::new(TokioClock::new()),
            chat_id: self.chat.clone(),
            task_id: self.task.clone(),
            mode: RunMode::Chat,
            folder: folder.clone(),
            home,
            global_excludes: None,
            system_prompt: system_prompt().expect("system.md").text.to_owned(),
            settings: RunSettings {
                model: MODEL.to_owned(),
                layer1_retries: 2,
                budgets: ContextBudgets::default(),
                meter_provider: svapna_store::Provider::Fake,
            },
            history: ChatHistory::from_records(&messages),
            cancel: Arc::new(CancelToken::new()),
            resume: None,
            tool_hook: None,
            workspace: RunWorkspace {
                project_id: self.project.clone(),
                folder: folder.clone(),
                root: folder,
                start: String::new(),
                writable: Writable::Yes,
            },
            services: Arc::new(services),
            memory: RunMemory {
                source: self.source.clone(),
                opened: None,
            },
        };
        let limit = crate::w::HANG;
        let end = tokio::time::timeout(limit, run_task(run)).await;
        end.expect("the run ends").outcome
    }
}
