//! The harness: a svapna home with its list and connections, chats that are folders with a report folder beside them, and what FP wrote there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use svapna_mcp::{
    Answer, CallFailure, Fault, Limits, NamedFile, Part, ProgramPlace, Shown, StartFiles,
    StartGate, ToolConnections, ToolResult, ToolServerBook, Who,
};
use svapna_protocol::{
    NewToolServer, ToolServerConnection, ToolServerFaultKind as Kind, ToolServerView,
};
use svapna_store::{ProjectId, layout};
use svapna_winsys::job::KillOnCloseJob;

use crate::fixture::Root;
pub use crate::fp::*;
use crate::h1::{HOME, pa, program};
use crate::ks::Ks;
use crate::sweep::sweep;

/// Longer than anything here takes on a slow machine.
pub const LONG: Duration = Duration::from_secs(60);
/// How long the processes of an ended program may stay: 3 seconds to leave, 5 to be ended, and room.
pub const GONE: Duration = Duration::from_secs(12);

type GateAnswer = Result<StartFiles, Fault>;

pub fn limits() -> Limits {
    Limits {
        first_start: LONG,
        start: LONG,
        call: LONG,
        idle: Duration::from_mins(10),
        ..Limits::default()
    }
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The test's own agent job: every program of a test is in it and ends with it.
pub struct AgentJob(KillOnCloseJob);

impl AsRef<KillOnCloseJob> for AgentJob {
    fn as_ref(&self) -> &KillOnCloseJob {
        &self.0
    }
}

pub struct World {
    pub con: Arc<ToolConnections>,
    pub book: Arc<ToolServerBook>,
    pub ks: Ks,
    job: Arc<AgentJob>,
    told: Arc<Mutex<Vec<String>>>,
    limits: Limits,
    pub root: Root,
}

fn opened(
    home: &Path,
    ks: &Ks,
    limits: Limits,
    told: &Arc<Mutex<Vec<String>>>,
) -> (Arc<ToolServerBook>, Arc<ToolConnections>) {
    let book = ToolServerBook::new(home, HOME.to_owned(), Arc::new(ks.clone()));
    book.start();
    let book = Arc::new(book);
    let con = ToolConnections::new(home, Arc::clone(&book), limits);
    let told = Arc::clone(told);
    con.set_listener(Arc::new(move |id: &str| lock(&told).push(id.to_owned())));
    (book, con)
}

impl World {
    pub fn new(label: &str) -> Self {
        Self::with(label, limits())
    }

    pub fn with(label: &str, limits: Limits) -> Self {
        Self::on(Root::new(&format!("mcp2-{label}")), limits)
    }

    pub fn on(root: Root, limits: Limits) -> Self {
        let ks = Ks::default();
        let told = Arc::default();
        let (book, con) = opened(&root.dir("home"), &ks, limits, &told);
        let job = AgentJob(KillOnCloseJob::new().expect("the agent job"));
        Self {
            con,
            book,
            ks,
            job: Arc::new(job),
            told,
            limits,
            root,
        }
    }

    /// Starts svapna's side anew on the same home.
    pub fn restart(&mut self) {
        (self.book, self.con) = opened(&self.home(), &self.ks, self.limits, &self.told);
    }

    pub fn home(&self) -> PathBuf {
        self.root.path.join("home")
    }

    pub fn add(&self, server: &NewToolServer) -> String {
        self.book
            .add(&pa(), server)
            .unwrap_or_else(|e| panic!("add {}: {e}", server.name))
    }

    pub fn view(&self, id: &str) -> ToolServerView {
        let servers = self.book.list(&pa()).servers;
        servers
            .into_iter()
            .find(|s| s.server_id == id)
            .unwrap_or_else(|| panic!("no server {id}"))
    }

    pub fn edit(&self, id: &str, server: &NewToolServer) {
        let base = self.view(id).hash;
        self.book
            .edit(id, &base, server)
            .unwrap_or_else(|e| panic!("edit {}: {e}", server.name));
    }

    /// The fingerprint of the entry as it is now.
    pub fn fingerprint(&self, id: &str) -> String {
        self.book.fingerprint(&pa(), id).unwrap_or_default().0
    }

    pub fn state(&self, id: &str) -> Option<ToolServerConnection> {
        self.con.connection(&pa(), id)
    }

    /// The kind of the last failure that the app shows.
    pub fn failure(&self, id: &str) -> Option<Kind> {
        self.state(id)?.failure.map(|failure| failure.kind)
    }

    /// The servers whose state was told since the last time this was asked.
    pub fn told(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.told))
    }

    /// The saved list of a service, or of a program when `id` ends in its project.
    pub fn list_file(&self, id: &str) -> PathBuf {
        layout::tool_list_path(&self.home(), id)
    }

    /// The files in the folder of the saved lists, by name.
    pub fn list_files(&self) -> Vec<String> {
        let entries = std::fs::read_dir(layout::tool_lists_dir(&self.home()));
        let entries = entries.into_iter().flatten().flatten();
        let mut names: Vec<String> = entries
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// A chat with a folder of its own, whose programs do what `plan` says.
    pub fn chat(&self, name: &str, plan: &Value) -> Chat {
        let folder = self.root.dir(&format!("{name}/copy"));
        let reports = Reports::new(self.root.dir(&format!("{name}/reports")));
        let windows = std::env::var_os("SystemRoot").expect("SystemRoot");
        let env = vec![
            ("SystemRoot".into(), windows.clone()),
            (
                "Path".into(),
                Path::new(&windows).join("System32").into_os_string(),
            ),
            ("MY_VAR".into(), "hello".into()),
            ("FP_DIR".into(), reports.as_os_str().to_owned()),
        ];
        let asked = Arc::default();
        let agent_job = Arc::clone(&self.job);
        let chat = Chat {
            id: name.to_owned(),
            project: pa(),
            place: ProgramPlace {
                copy: folder.clone(),
                folder,
                env,
                agent_job,
                gate: gate(&asked, Ok(StartFiles::Same), Duration::ZERO),
            },
            reports,
            asked,
        };
        chat.plan(plan);
        chat
    }

    /// One call of `read_issue` in the chat's first task.
    pub async fn call(
        &self,
        chat: &Chat,
        id: &str,
        input: Value,
    ) -> Result<ToolResult, CallFailure> {
        self.call_as(&chat.who("task-1"), id, "read_issue", input)
            .await
    }

    pub async fn call_as(
        &self,
        who: &Who<'_>,
        id: &str,
        tool: &str,
        input: Value,
    ) -> Result<ToolResult, CallFailure> {
        let shown = self
            .card(who, id, tool)
            .await
            .map_err(CallFailure::unsent)?;
        let ready = self.con.prepare(who, id, &shown).await;
        ready
            .map_err(CallFailure::unsent)?
            .send(object(input))
            .await
    }

    /// What a card for this tool shows: the server and the tool as they are now.
    pub async fn card(&self, who: &Who<'_>, id: &str, tool: &str) -> Result<Shown, Fault> {
        let found = self.con.ready(who, id).await?;
        let version = found.list.find(tool).map(|t| t.version.clone());
        Ok(Shown {
            fingerprint: found.fingerprint,
            tool: tool.to_owned(),
            version: version.unwrap_or_default(),
        })
    }

    /// The names a lookup finds in the chat's first task.
    pub async fn names(&self, chat: &Chat, id: &str) -> Result<Vec<String>, Fault> {
        self.names_as(&chat.who("task-1"), id).await
    }

    pub async fn names_as(&self, who: &Who<'_>, id: &str) -> Result<Vec<String>, Fault> {
        let found = self.con.tools(who, id).await?;
        Ok(found.list.tools.iter().map(|t| t.name.clone()).collect())
    }

    pub fn is_alive(&self, pid: u32) -> bool {
        matches!(self.job.0.contains_live_process(pid), Ok(true))
    }

    /// Every process that programs of this test have started and that still runs.
    pub fn processes(&self) -> Vec<u32> {
        let mut pids = self.job.0.process_ids().expect("the agent job");
        pids.retain(|pid| self.is_alive(*pid));
        pids
    }

    #[track_caller]
    pub fn assert_nothing_runs(&self, what: &str) {
        let left = self.processes();
        assert!(left.is_empty(), "{what}: still running: {left:?}");
    }

    pub async fn all_gone(&self, what: &str) {
        until(&format!("{what}: every process is gone"), GONE, || {
            self.processes().is_empty()
        })
        .await;
    }

    /// SWEEP over the home and `texts`.
    #[track_caller]
    pub fn swept(&self, value: &str, texts: &[&str]) {
        let texts: Vec<(&str, &str)> = texts.iter().map(|text| ("a text", *text)).collect();
        sweep(value, &[&self.home()], &texts);
    }
}

fn gate(asked: &Arc<Mutex<Vec<Vec<NamedFile>>>>, answer: GateAnswer, wait: Duration) -> StartGate {
    let asked = Arc::clone(asked);
    Arc::new(move |files: Vec<NamedFile>| -> Answer<GateAnswer> {
        lock(&asked).push(files);
        let answer = answer.clone();
        Box::pin(async move {
            tokio::time::sleep(wait).await;
            answer
        })
    })
}

pub struct Chat {
    pub id: String,
    project: ProjectId,
    pub place: ProgramPlace,
    pub reports: Reports,
    asked: Arc<Mutex<Vec<Vec<NamedFile>>>>,
}

impl Chat {
    pub fn who<'a>(&'a self, task: &'a str) -> Who<'a> {
        Who {
            project: &self.project,
            chat: &self.id,
            task,
            place: Some(&self.place),
            hidden: &[],
        }
    }

    pub fn who_without_a_copy(&self) -> Who<'_> {
        Who {
            place: None,
            ..self.who("task-1")
        }
    }

    /// What this chat's programs do from their next start on.
    pub fn plan(&self, plan: &Value) {
        self.reports.plan(plan);
    }

    pub fn put(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.place.folder.join(rel.replace('/', "\\"));
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folders");
        std::fs::write(&path, text).expect("a file");
        path
    }

    /// Puts folders before the chat's PATH, in this order.
    pub fn path_first(&mut self, folders: &[&str]) {
        for (name, value) in &mut self.place.env {
            if name == "Path" {
                let mut path = OsString::from(folders.join(";"));
                path.push(";");
                path.push(&*value);
                *value = path;
            }
        }
    }

    pub fn answer_the_gate(&mut self, answer: GateAnswer) {
        self.place.gate = gate(&self.asked, answer, Duration::ZERO);
    }

    /// The gate says yes, after `wait`.
    pub fn slow_gate(&mut self, wait: Duration) {
        self.place.gate = gate(&self.asked, Ok(StartFiles::Same), wait);
    }

    /// The files the gate was asked about since the last time, one list for each time that named any.
    pub fn asked(&self) -> Vec<Vec<NamedFile>> {
        let mut asked = std::mem::take(&mut *lock(&self.asked));
        asked.retain(|files| !files.is_empty());
        asked
    }

    pub fn runs(&self) -> Vec<Run> {
        self.reports.runs()
    }

    #[track_caller]
    pub fn one_run(&self) -> Run {
        self.reports.one_run()
    }

    pub fn messages(&self) -> Vec<Value> {
        self.reports.messages()
    }

    pub fn heard(&self, method: &str) -> usize {
        self.reports.heard(method)
    }

    pub fn sent(&self) -> usize {
        self.reports.sent()
    }

    pub fn said_bye(&self) -> usize {
        self.reports.said_bye()
    }

    pub fn answer(&self) -> Value {
        self.reports.answer()
    }
}

/// FP as a server, started by its full path.
pub fn fp(name: &str) -> NewToolServer {
    let exe = fp_exe().display().to_string();
    program(name, &exe, Vec::new(), &[])
}

pub fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        value => panic!("no object: {value}"),
    }
}

/// Waits until `done`, and fails with `what` after `limit`.
pub async fn until(what: &str, limit: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !done() {
        assert!(Instant::now() < deadline, "not within {limit:?}: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The texts of a result that worked.
#[track_caller]
pub fn text(outcome: Result<ToolResult, CallFailure>) -> String {
    let result = outcome.unwrap_or_else(|e| panic!("the call failed: {e:?}"));
    assert!(!result.is_error, "the tool failed: {result:?}");
    let texts = result.parts.into_iter().map(|part| match part {
        Part::Text(text) => text,
        Part::LeftOut { what, .. } => panic!("left out: {what:?}"),
    });
    texts.collect::<Vec<String>>().join("\n")
}

/// The kind of a failed call, and whether it says MAYHAVE.
#[track_caller]
pub fn failed(outcome: Result<ToolResult, CallFailure>) -> (Kind, bool) {
    match outcome {
        Ok(result) => panic!("the call worked: {result:?}"),
        Err(e) => (e.fault.kind(), e.may_have_run),
    }
}

/// Everything a window or a chat could show of a fault.
pub fn words(fault: &Fault) -> String {
    let own = fault.sentence("GitHub");
    format!("{own}\n{}", fault.server_text().unwrap_or_default())
}
