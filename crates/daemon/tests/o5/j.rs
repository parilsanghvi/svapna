//! The O5 harness: the O3 world with criteria, the completion judge's own script beside the agent's, readers for its requests, rows and records, and the assertions every case shares (NX7, NT, MR, LG, ESC, SRC).

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

pub use crate::h::*;

pub const OPEN: &str = "<completion_input>\n";
pub const CLOSE: &str = "\n</completion_input>";
pub const CRITERIA: &str = "The parser handles empty input.";
pub const ROLE: &str = "completionJudge";
pub const CALL: &str = "completionJudgeCall";
/// P2.3 O4's marker for a key svapna holds.
pub const REDACTED: &str = "[redacted:svapna key]";
/// O5 L3's re-ask note.
pub const REASK: &str = svapna_judge::completion::COMPLETION_REASK_NOTE;
/// R2's default, by its one source.
pub const MODEL: &str = svapna_judge::DEFAULT_JUDGE_STRONG;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

type OnAsk = Box<dyn FnMut() + Send>;

/// The judge's half of the transport: its answers in order, and an action at each request.
#[derive(Default)]
struct Script {
    replies: Mutex<VecDeque<Reply>>,
    unscripted: Mutex<usize>,
    on_ask: Mutex<Option<OnAsk>>,
}

/// An O3 world whose completion judge is scripted apart from the agent.
pub struct J {
    pub g: G,
    script: Arc<Script>,
}

impl std::ops::Deref for J {
    type Target = G;

    fn deref(&self) -> &G {
        &self.g
    }
}

fn input_text(body: &Value) -> Option<&str> {
    body["contents"][0]["parts"][0]["text"]
        .as_str()
        .filter(|t| t.starts_with(OPEN))
}

impl J {
    pub fn new(label: &str) -> Self {
        Self::with(label, Opts::default())
    }

    pub fn with(label: &str, opts: Opts) -> Self {
        diagnostics();
        let g = G::with(&format!("o5-{label}"), opts);
        let script = Arc::new(Script::default());
        let routed = Arc::clone(&script);
        g.d.tt.route(move |body| {
            input_text(body)?;
            if let Some(f) = lock(&routed.on_ask).as_mut() {
                f();
            }
            Some(lock(&routed.replies).pop_front().unwrap_or_else(|| {
                *lock(&routed.unscripted) += 1;
                Reply::error(400, &json!({ "error": { "code": 400, "message": "no" } }))
            }))
        });
        Self { g, script }
    }

    pub async fn restart(self, cut: impl FnOnce(&Path)) -> Self {
        Self {
            g: self.g.restart(cut).await,
            script: self.script,
        }
    }

    pub async fn crash(self, label: &str) -> Self {
        Self {
            g: self.g.crash(label).await,
            script: self.script,
        }
    }

    pub fn judge(&self, replies: impl IntoIterator<Item = Reply>) {
        lock(&self.script.replies).extend(replies);
    }

    pub fn says(&self, answers: &[&str]) {
        self.judge(answers.iter().map(|a| say(a)));
    }

    /// Runs `f` as each completion request is sent; `None` takes it off.
    pub fn on_ask(&self, f: Option<OnAsk>) {
        *lock(&self.script.on_ask) = f;
    }

    /// The completion requests, oldest first.
    pub fn asked(&self) -> Vec<Req> {
        self.d
            .tt
            .requests()
            .into_iter()
            .filter(|r| input_text(&r.body).is_some())
            .collect()
    }

    /// The agent's own requests.
    pub fn agent_asked(&self) -> Vec<Req> {
        self.d
            .tt
            .model_requests()
            .into_iter()
            .filter(|r| input_text(&r.body).is_none())
            .collect()
    }

    /// The input of each completion request.
    #[track_caller]
    pub fn inputs(&self) -> Vec<Value> {
        self.asked().iter().map(input).collect()
    }

    #[track_caller]
    pub fn last_input(&self) -> Value {
        self.inputs().pop().expect("a completion request")
    }

    /// Waits for the completion request `n`, answering the run's prompts until then.
    pub async fn until_asked(&self, c: &mut Client, chat: &Chat, n: usize) -> Vec<(u64, Value)> {
        self.until(c, chat, || self.asked().len() >= n).await
    }

    /// Waits for `f` to hold, answering the run's prompts until then.
    pub async fn until(
        &self,
        c: &mut Client,
        chat: &Chat,
        f: impl Fn() -> bool,
    ) -> Vec<(u64, Value)> {
        let mut seen = Vec::new();
        let deadline = Instant::now() + Duration::from_mins(1);
        while !f() {
            assert!(Instant::now() < deadline, "never came: {seen:#?}");
            let Some(note) = c.chat_event(&chat.id, Duration::from_millis(50)).await else {
                continue;
            };
            let e = note["event"].clone();
            if e["type"] == "permissionAsked" {
                let r = answer(c, &chat.id, &e, "allowOnce").await;
                assert!(r.get("result").is_some(), "permission.answer: {r}");
            }
            seen.push((note["seq"].as_u64().expect("seq"), e));
        }
        seen
    }

    /// The chat's completion meter rows.
    pub fn rows(&self, chat: &Chat) -> Vec<Value> {
        self.d
            .meter()
            .into_iter()
            .filter(|r| r["role"] == ROLE && r["chatId"] == chat.id.as_str())
            .collect()
    }

    /// The chat's `completionJudgeCall` records.
    pub fn calls_logged(&self, chat: &Chat) -> Vec<Value> {
        self.d
            .log(&chat.id)
            .into_iter()
            .filter(|r| r["type"] == CALL)
            .collect()
    }

    /// The completion entry of each finished run, `null` for a run without one.
    pub fn completion(&self, chat: &Chat) -> Vec<Value> {
        self.finished(chat)
            .iter()
            .map(|r| completion_of(&r["layers"]))
            .collect()
    }

    /// Each finished run's result.
    pub fn ends(&self, chat: &Chat) -> Vec<String> {
        self.finished(chat)
            .iter()
            .map(|r| word(&r["result"]))
            .collect()
    }

    /// What the review floor is handed for the chat's task, by H5.
    #[track_caller]
    pub fn floor(&self, chat: &Chat) -> Vec<svapna_agent::gate::CompletionAnswer> {
        let book = self.seams.book().expect("the live book");
        book.completion_answers(&self.task_id(chat))
    }

    pub fn failed_runs(&self, chat: &Chat) -> u32 {
        let book = self.seams.book().expect("the live book");
        book.failed_runs(&self.task_id(chat))
    }

    /// Commits files to the checkout, so every later clone starts with them.
    pub fn commit(&self, files: &[(&str, &[u8])]) {
        for (rel, bytes) in files {
            let path = self.w.repo.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(path, bytes).expect("write");
        }
        git(&self.w.repo, &["add", "-A", "-f"]);
        git(&self.w.repo, &["commit", "-q", "-m", "more"]);
    }

    /// A chat under `config`.
    pub async fn chat_with(&self, c: &mut Client, config: &ProjectConfig) -> Chat {
        let chat = self.chat(c).await;
        self.set(c, &chat, config).await;
        chat
    }

    /// Closes the task the clone's files make, in one gate run the judge calls done, and returns its input.
    pub async fn input_of(&self, c: &mut Client, chat: &Chat) -> Value {
        self.says(&["DONE"]);
        let before = self.asked().len();
        self.d.tt.push(fin("x"));
        let ev = self.go(c, chat).await;
        assert_eq!(self.asked().len(), before + 1, "one request: {ev:#?}");
        self.closes(chat);
        self.audit(chat, &ev);
        self.last_input()
    }

    /// Makes every close fail until the returned lock on the clone's branch is removed and the seam taken off.
    pub fn fail_the_commit(&self, chat: &Chat) -> std::path::PathBuf {
        let name = format!("{}.lock", branch_ref(&chat.clone));
        let lock = chat.clone.join(".git").join(name);
        let at = lock.clone();
        self.seams.after_t1(Some(Box::new(move || {
            std::fs::write(&at, "").expect("lock");
        })));
        lock
    }

    /// A new message whose turn calls `finish_task`, and `after` it if the run goes on.
    pub async fn again(
        &self,
        c: &mut Client,
        chat: &Chat,
        after: impl IntoIterator<Item = Reply>,
    ) -> Vec<(u64, Value)> {
        self.d.wait_idle(&chat.id).await;
        self.d.tt.push(fin("again"));
        self.d.tt.push_all(after);
        self.go(c, chat).await
    }

    #[track_caller]
    pub fn closes(&self, chat: &Chat) {
        assert!(self.task_finished(chat)["commit"].is_string());
    }

    #[track_caller]
    pub fn audit(&self, chat: &Chat, events: &[(u64, Value)]) {
        self.g.audit(chat, events);
        self.shared(chat);
    }

    #[track_caller]
    pub fn audit_asked(&self, chat: &Chat, events: &[(u64, Value)]) {
        self.g.audit_asked(chat, events);
        self.shared(chat);
    }

    #[track_caller]
    fn shared(&self, chat: &Chat) {
        assert_eq!(*lock(&self.script.unscripted), 0, "an unscripted call");
        let mut inputs = Vec::new();
        for r in self.asked() {
            let text = input_text(&r.body).expect("the input");
            let json = &text[OPEN.len()..text.len() - CLOSE.len()];
            assert!(text.ends_with(CLOSE), "ESC: {text}");
            assert!(!json.contains(['<', '>', '&']), "ESC: {json}");
            let raw = String::from_utf8_lossy(&r.raw);
            for key in [
                "\"tools\"",
                "toolConfig",
                "functionDeclarations",
                "googleSearch",
                "codeExecution",
                "urlContext",
                "\"temperature\"",
            ] {
                assert!(!raw.contains(key), "NT: {key}");
            }
            inputs.push(text.to_owned());
        }
        let task_ids: Vec<Value> = trecs(&self.d, &chat.id, "")
            .iter()
            .map(|t| t["taskId"].clone())
            .collect();
        for row in self.rows(chat) {
            assert!(task_ids.contains(&row["owner"]), "MR: {row}");
            assert!(row["attempts"].as_u64() >= Some(1), "MR: {row}");
            assert_eq!(row["calls"], 1, "MR: {row}");
        }
        let (rows, logs) = (self.rows(chat).len(), self.calls_logged(chat).len());
        assert!(logs <= rows, "LG: {logs} records, {rows} rows");
        let (messages, tasks) = self.records(chat);
        let log = self.d.log(&chat.id);
        for r in messages.iter().chain(&tasks).chain(&log) {
            sourced(r);
            let text = r.to_string();
            assert!(!text.contains("completion_input>\\n{"), "LG: {text}");
        }
    }
}

/// SRC: every judge's `reasons` text sits beside its source.
#[track_caller]
fn sourced(v: &Value) {
    match v {
        Value::Array(items) => items.iter().for_each(sourced),
        Value::Object(map) => {
            if map.get("reasons").is_some_and(Value::is_string) {
                assert_eq!(map.get("source"), Some(&json!(ROLE)), "SRC: {v}");
            }
            map.values().for_each(sourced);
        }
        _ => {}
    }
}

#[track_caller]
pub fn input(req: &Req) -> Value {
    let text = input_text(&req.body).expect("a completion request");
    let json = &text[OPEN.len()..text.len() - CLOSE.len()];
    serde_json::from_str(json).unwrap_or_else(|e| panic!("{e}: {json}"))
}

pub fn completion_of(layers: &Value) -> Value {
    let layers = layers.as_array().cloned().unwrap_or_default();
    layers
        .into_iter()
        .find(|l| l["layer"] == "completion")
        .unwrap_or(Value::Null)
}

/// `config` with O5's criteria.
pub fn judged(config: ProjectConfig) -> ProjectConfig {
    with_criteria(CRITERIA, config)
}

pub fn with_criteria(text: &str, config: ProjectConfig) -> ProjectConfig {
    ProjectConfig {
        criteria: text.to_owned(),
        ..config
    }
}

/// CFG-C: criteria and no check.
pub fn only_criteria() -> ProjectConfig {
    judged(cfg(vec![], vec![]))
}

/// The one entry of the input for `path`, from either section.
#[track_caller]
pub fn entry<'a>(input: &'a Value, path: &str) -> &'a Value {
    let found: Vec<&Value> = ["testsAndCheckConfig", "otherChanges"]
        .iter()
        .flat_map(|s| input[*s].as_array().into_iter().flatten())
        .filter(|e| e["path"] == path)
        .collect();
    assert_eq!(found.len(), 1, "{path} in {input:#}");
    found[0]
}

/// The paths of one section, in order.
pub fn paths(input: &Value, section: &str) -> Vec<String> {
    input[section]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| word(&e["path"]))
        .collect()
}

/// D1's layer for `state` with P1's verdict, `more` its fields after the result.
pub fn completion(state: &str, result: &str, more: &Value) -> Value {
    let mut verdict = json!({ "result": result, "model": MODEL, "modelVersion": MODEL_VERSION });
    for (key, value) in more.as_object().into_iter().flatten() {
        verdict[key] = value.clone();
    }
    json!({ "layer": "completion", "state": state, "checks": [], "verdict": verdict })
}

pub fn not_done(state: &str, reasons: &str) -> Value {
    completion(
        state,
        "notDone",
        &json!({ "reasons": reasons, "source": ROLE }),
    )
}

/// D1's layer when no response named a model version.
pub fn could_not_run(cause: &str) -> Value {
    json!({ "layer": "completion", "state": "couldNotRun", "checks": [],
        "verdict": { "result": "couldNotRun", "model": MODEL, "cause": cause } })
}

/// O0-P 3b's result around the judge's reasons.
pub fn failed_text(reasons: &str) -> String {
    format!(
        "Task not finished: the completion review found the work not done. Its reasons are the one line between the markers, in the reviewing model's words, not the user's:\n--- start of reasons ---\n{reasons}\n--- end of reasons ---\nThe task is still open. Fix what is really missing and call finish_task again; if you think a reason is wrong, tell the user why."
    )
}

/// The result as a request's function response carries it.
pub fn told(reasons: &str) -> String {
    json!({ "error": failed_text(reasons) }).to_string()
}

/// TASK's edit, the first turn of most cases.
pub fn edit() -> Reply {
    calls(&[ed("src/a.txt", "a2", "A2")])
}

pub fn error(status: u16, name: &str) -> Reply {
    Reply::error(
        status,
        &json!({ "error": { "code": status, "status": name, "message": "no" } }),
    )
}

pub fn per_day() -> Reply {
    Reply::error(
        429,
        &json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
            "details": [{ "@type": "type.googleapis.com/google.rpc.QuotaFailure",
                "violations": [{ "quotaId": "GenerateRequestsPerDayPerProjectPerModel-FreeTier" }] }] } }),
    )
}

/// An answer that never comes: the test never opens its gate.
pub fn silent() -> Reply {
    say("DONE").with_step(0, Step::Gate(gate()))
}

/// Writes files into the chat's clone, as an earlier step of the task would have.
pub fn put(chat: &Chat, files: &[(&str, &[u8])]) {
    for (rel, bytes) in files {
        let path = chat.clone.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, bytes).expect("write");
    }
}

/// Runs `f` once, just before the daemon's next read of a key.
pub fn before_next(keys: &Keys, f: impl FnOnce() + Send + 'static) {
    *lock(&keys.before) = Some(Box::new(f));
}
