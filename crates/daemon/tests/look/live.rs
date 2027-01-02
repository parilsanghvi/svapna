//! The end look's live sender (docs/specs/end-look.md EL12 to EL14): every call is on the list of money before it goes out, and the answers are saved. Test code only.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    HttpRequest, HttpResponse, ResponseBody, Transport, TransportError,
};

/// EL14, in billionths of a dollar.
pub const RUN_LIMIT: u64 = 250_000_000;
pub const MONTH_LIMIT: u64 = 2_000_000_000;
pub const CALLS_A_TASK: usize = 6;
pub const MAX_OUTPUT: u64 = 8_192;

/// Billionths of a dollar for one token (`docs/versions.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub input: u64,
    pub cached: u64,
    pub output: u64,
}

pub fn price(model: &str) -> Option<Price> {
    match model {
        // Input as if all of it were written to the cache, which costs 1.25 times the input price (GV CW6).
        "gemini-helium" | "gemini-4-hydrogen" => Some(Price {
            input: 1_875,
            cached: 75,
            output: 7_500,
        }),
        "gemini-decision-1" | "gemini-decision-2" => Some(Price {
            input: 100,
            cached: 100,
            output: 0,
        }),
        _ => None,
    }
}

/// The real cost of an answer from its counts (a chat's or a judge's), or `None` without them.
pub fn cost(price: Price, usage: &Value) -> Option<u64> {
    let n = |name: &str| usage[name].as_u64().unwrap_or(0);
    let prompt = usage["promptTokenCount"]
        .as_u64()
        .or(usage["total_input_tokens"].as_u64())?;
    let cached = n("cachedContentTokenCount").min(prompt);
    let output = n("candidatesTokenCount").saturating_add(n("thoughtsTokenCount"));
    Some(
        ((prompt - cached).saturating_mul(price.input))
            .saturating_add(cached.saturating_mul(price.cached))
            .saturating_add(output.saturating_mul(price.output)),
    )
}

/// The counts of a whole streamed answer, later fields over earlier ones; `None` when it was cut or has none at its end, so the most it can cost stays.
fn counts(events: &[Value]) -> Option<Value> {
    let end = events
        .iter()
        .position(|e| e["candidates"][0]["finishReason"].is_string())?;
    if events.iter().any(|e| e["error"].is_object())
        || !events[end..].iter().any(|e| e["usageMetadata"].is_object())
    {
        return None;
    }
    let all = events.iter().filter_map(|e| e["usageMetadata"].as_object());
    let fields = all.flatten().filter(|(_, v)| !v.is_null());
    Some(Value::Object(
        fields.map(|(k, v)| (k.clone(), v.clone())).collect(),
    ))
}

/// The month of a time such as `2026-12-25T01:02:03Z`.
fn month_of(at: &str) -> Option<&str> {
    let b = at.as_bytes();
    let shape = b.len() >= 19
        && b[..10].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
        && b[10] == b'T';
    let month = at.get(5..7)?;
    (shape && ("01"..="12").contains(&month)).then(|| &at[..7])
}

/// What the lines have cost, the most for a call without counts.
fn sum<'a>(lines: impl Iterator<Item = &'a Value>) -> u64 {
    lines
        .map(|l| {
            l["costNanoUsd"]
                .as_u64()
                .or(l["mostNanoUsd"].as_u64())
                .unwrap_or(0)
        })
        .fold(0, u64::saturating_add)
}

/// The clock of the list: this PC's time, such as `2026-12-25T01:02:03+05:30`; its first letters are the month that counts.
pub type Now = Box<dyn Fn() -> String + Send + Sync>;

/// The one list of money on this PC. While it is open no other run can open it.
pub struct Ledger {
    path: PathBuf,
    _lock: std::fs::File,
    run: String,
    task: String,
    now: Now,
    lines: Vec<Value>,
}

impl Ledger {
    /// Refuses while another run holds the list, and when a line can't be read.
    pub fn open(path: &Path, run: &str, task: &str, now: Now) -> Result<Self, String> {
        use std::os::windows::fs::OpenOptionsExt as _;
        let lock = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(path.with_extension("lock"))
            .map_err(|e| {
                format!("another run holds the list of money, or it can't be used: {e}")
            })?;
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("the list of money can't be read: {e}")),
        };
        let mut lines = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let read = serde_json::from_str::<Value>(line).ok().filter(|l| {
                l["at"].as_str().is_some_and(|at| month_of(at).is_some())
                    && l["run"].is_string()
                    && l["task"].is_string()
                    && l["mostNanoUsd"].is_u64()
                    && (l["costNanoUsd"].is_null() || l["costNanoUsd"].is_u64())
            });
            lines.push(
                read.ok_or_else(|| format!("line {} of the list of money can't be read", i + 1))?,
            );
        }
        Ok(Self {
            path: path.to_owned(),
            _lock: lock,
            run: run.to_owned(),
            task: task.to_owned(),
            now,
            lines,
        })
    }

    /// Writes the line of a call that may be sent, or says which limit stops it (EL14).
    pub fn before(&mut self, model: &str, most: u64) -> Result<usize, String> {
        let at = (self.now)();
        let month = month_of(&at).ok_or("the clock gives no month")?;
        let mine = |l: &Value| l["run"] == self.run.as_str();
        let calls = self
            .lines
            .iter()
            .filter(|l| mine(l) && l["task"] == self.task.as_str())
            .count();
        if calls >= CALLS_A_TASK {
            return Err(format!("the task made its {CALLS_A_TASK} calls"));
        }
        if sum(self.lines.iter().filter(|l| mine(l))).saturating_add(most) > RUN_LIMIT {
            return Err("the next call could pass the run's $0.25".to_owned());
        }
        let now = self
            .lines
            .iter()
            .filter(|l| l["at"].as_str().and_then(month_of) == Some(month));
        if sum(now).saturating_add(most) > MONTH_LIMIT {
            return Err("the next call could pass the month's $2".to_owned());
        }
        self.lines.push(json!({
            "at": at, "run": self.run, "task": self.task, "model": model,
            "mostNanoUsd": most, "costNanoUsd": null,
        }));
        if let Err(e) = self.write() {
            self.lines.pop();
            return Err(format!("the list of money can't be written: {e}"));
        }
        Ok(self.lines.len() - 1)
    }

    /// Puts the real cost in the place of the most the call could cost.
    pub fn after(&mut self, line: usize, cost: u64) -> std::io::Result<()> {
        self.lines[line]["costNanoUsd"] = cost.into();
        self.write()
    }

    pub fn task_cost(&self) -> u64 {
        let mine = |l: &&Value| l["run"] == self.run.as_str() && l["task"] == self.task.as_str();
        sum(self.lines.iter().filter(mine))
    }

    fn write(&self) -> std::io::Result<()> {
        let new = self.path.with_extension("new");
        let mut file = std::fs::File::create(&new)?;
        for line in &self.lines {
            writeln!(file, "{line}")?;
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, &self.path)
    }
}

/// The run's folders and their marks, such as `("{PROJECT}", "C:\\…")`; the longest folder goes first.
#[derive(Debug, Clone, Default)]
pub struct Marks(Vec<(String, String)>);

impl Marks {
    pub fn new(mut marks: Vec<(String, String)>) -> Self {
        marks.sort_by_key(|(_, folder)| std::cmp::Reverse(folder.len()));
        Self(marks)
    }

    fn forms(mark: &str, folder: &str) -> [(String, String); 4] {
        let name = mark.trim_matches(['{', '}']);
        let slashes = folder.replace('\\', "/");
        // Git Bash writes C:\x as /c/x.
        let bash = slashes
            .split_once(':')
            .filter(|(drive, _)| drive.len() == 1)
            .map_or_else(String::new, |(drive, rest)| {
                format!("/{}{rest}", drive.to_ascii_lowercase())
            });
        [
            (format!("{{{name}:doubled}}"), folder.replace('\\', "\\\\")),
            (format!("{{{name}}}"), folder.to_owned()),
            (format!("{{{name}:slashes}}"), slashes),
            (format!("{{{name}:bash}}"), bash),
        ]
    }

    /// The text with every form of a folder replaced by its mark, in any letter case.
    pub fn put(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (mark, folder) in &self.0 {
            for (mark, form) in Self::forms(mark, folder) {
                out = replace_any_case(&out, &form, &mark);
            }
        }
        out
    }

    /// The text with every mark replaced by this run's folder.
    pub fn take(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (mark, folder) in &self.0 {
            for (mark, form) in Self::forms(mark, folder) {
                out = out.replace(&mark, &form);
            }
        }
        out
    }
}

fn replace_any_case(text: &str, from: &str, to: &str) -> String {
    let (low, from) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    if from.is_empty() {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut at = 0;
    while let Some(i) = low[at..].find(&from) {
        out.push_str(&text[at..at + i]);
        out.push_str(to);
        at += i + from.len();
    }
    out + &text[at..]
}

fn each_text(value: &mut Value, change: &impl Fn(&str) -> String) {
    match value {
        Value::String(s) => *s = change(s),
        Value::Array(a) => a.iter_mut().for_each(|v| each_text(v, change)),
        Value::Object(o) => o.values_mut().for_each(|v| each_text(v, change)),
        _ => {}
    }
}

/// The events of a streamed answer.
fn events(body: &str) -> Vec<Value> {
    body.replace("\r\n", "\n")
        .split("\n\n")
        .filter_map(|e| serde_json::from_str(e.trim().strip_prefix("data:")?.trim()).ok())
        .collect()
}

fn chunk_of(event: &Value) -> String {
    format!("data: {event}\r\n\r\n")
}

fn parts(event: &mut Value) -> impl Iterator<Item = &mut Value> {
    event["candidates"][0]["content"]["parts"]
        .as_array_mut()
        .into_iter()
        .flatten()
}

/// The answer as a script for the stand-in, one step for each event, with marks and without Google's signatures and ids.
pub fn saved_answer(body: &str, marks: &Marks) -> Value {
    let mut events = events(body);
    for event in &mut events {
        if let Some(e) = event.as_object_mut() {
            e.remove("responseId");
        }
        if event["candidates"][0]["content"]["parts"].is_array() {
            for part in parts(event) {
                if let Some(p) = part.as_object_mut() {
                    p.remove("thoughtSignature");
                }
            }
        }
    }
    for thought in [true, false] {
        join_split_folders(&mut events, thought, marks);
    }
    for event in &mut events {
        each_text(event, &|s| marks.put(s));
    }
    let steps: Vec<Value> = events
        .iter()
        .map(|e| json!({ "chunk": chunk_of(e) }))
        .collect();
    json!({ "status": 200, "steps": steps })
}

/// Saved answers with this run's folders in the place of the marks; the marks stand inside JSON inside each event.
pub fn replayed(mut script: Vec<Value>, marks: &Marks) -> Vec<Value> {
    if marks.0.is_empty() {
        return script;
    }
    for step in script
        .iter_mut()
        .filter_map(|r| r["steps"].as_array_mut())
        .flatten()
    {
        let Some(chunk) = step["chunk"].as_str() else {
            continue;
        };
        let mut all = String::new();
        for mut event in events(chunk) {
            each_text(&mut event, &|s| marks.take(s));
            all.push_str(&chunk_of(&event));
        }
        step["chunk"] = all.into();
    }
    script
}

/// A folder's name that the stream cut in two: the whole text moves into the first event, so its mark fits.
fn join_split_folders(events: &mut [Value], thought: bool, marks: &Marks) {
    let is_mine = |p: &Value| p["text"].is_string() && (p["thought"] == true) == thought;
    let mut whole = String::new();
    let mut marked = String::new();
    for event in events.iter_mut() {
        if !event["candidates"][0]["content"]["parts"].is_array() {
            continue;
        }
        for part in parts(event).filter(|p| is_mine(p)) {
            let text = part["text"].as_str().unwrap_or("");
            whole.push_str(text);
            marked.push_str(&marks.put(text));
        }
    }
    if marks.put(&whole) == marked {
        return;
    }
    let mut whole = Some(whole);
    for event in events {
        if !event["candidates"][0]["content"]["parts"].is_array() {
            continue;
        }
        for part in parts(event).filter(|p| is_mine(p)) {
            part["text"] = whole.take().unwrap_or_default().into();
        }
    }
}

/// What a text may not hold in a saved file, named without showing it (EL13).
pub fn leak(text: &str, secrets: &[(&str, &str)]) -> Option<String> {
    let low = text.to_ascii_lowercase();
    for (name, secret) in secrets {
        if !secret.is_empty() && low.contains(&secret.to_ascii_lowercase()) {
            return Some((*name).to_owned());
        }
    }
    let b = text.as_bytes();
    let drive = (0..b.len().saturating_sub(2)).any(|i| {
        let start = i == 0
            || !b[i - 1].is_ascii_alphanumeric()
            || (i > 1 && b[i - 2] == b'\\' && b"nrt".contains(&b[i - 1]));
        start
            && b[i].is_ascii_alphabetic()
            && b[i + 1] == b':'
            && (b[i + 2] == b'\\' || (b[i + 2] == b'/' && b.get(i + 3) != Some(&b'/')))
    });
    // Git Bash's /c/work; three letters at least, so a pattern such as /e/g is none.
    let bash = b.windows(6).enumerate().any(|(i, w)| {
        let start = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b"._-/~}".contains(&b[i - 1]));
        start
            && w[0] == b'/'
            && w[1].is_ascii_alphabetic()
            && w[2] == b'/'
            && w[3..]
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c))
    });
    (drive || bash).then(|| "a path with a drive".to_owned())
}

fn all_texts(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|v| all_texts(v, out)),
        Value::Object(o) => {
            for (k, v) in o {
                out.push(k.clone());
                all_texts(v, out);
            }
        }
        _ => {}
    }
}

/// Every text a reader finds in the saved answers: each one by itself, and the streamed ones put together.
fn texts_of(answers: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for answer in answers {
        let mut joined = [String::new(), String::new()];
        let steps = answer["steps"].as_array().into_iter().flatten();
        for mut event in steps.filter_map(|s| s["chunk"].as_str()).flat_map(events) {
            all_texts(&event, &mut out);
            if event["candidates"][0]["content"]["parts"].is_array() {
                for part in parts(&mut event) {
                    let text = part["text"].as_str().unwrap_or("");
                    joined[usize::from(part["thought"] == true)].push_str(text);
                }
            }
        }
        out.extend(joined);
    }
    out
}

/// What a live task needs besides the network.
pub struct Task {
    pub ledger: Ledger,
    pub marks: Marks,
    /// The saved answers, and `live-stop.txt` beside them when a limit stopped the task.
    pub saved: PathBuf,
    pub fingerprint: String,
    /// What the saved file may never hold: a name for the report, and the text.
    pub secrets: Vec<(&'static str, String)>,
}

struct State {
    task: Task,
    answers: Vec<Value>,
    cut: bool,
}

impl State {
    fn stop(&self, why: &str) {
        let _ = std::fs::write(self.task.saved.with_file_name("live-stop.txt"), why);
    }

    fn save(&self, model: &str) {
        let at = (self.task.ledger.now)();
        let file = json!({
            "model": model, "date": at.get(..10), "costNanoUsd": self.task.ledger.task_cost(),
            "fingerprint": self.task.fingerprint, "maxOutputTokens": MAX_OUTPUT,
            "cutByLimit": self.cut, "replies": self.answers,
        });
        let text = format!("{file:#}\n");
        let secrets: Vec<(&str, &str)> = self
            .task
            .secrets
            .iter()
            .map(|(n, s)| (*n, s.as_str()))
            .collect();
        let raw = secrets
            .iter()
            .find(|(_, s)| !s.is_empty() && text.to_lowercase().contains(&s.to_lowercase()))
            .map(|(name, _)| (*name).to_owned());
        let read = || {
            texts_of(&self.answers)
                .iter()
                .find_map(|t| leak(t, &secrets))
        };
        if let Some(what) = raw.or_else(read) {
            let _ = std::fs::remove_file(&self.task.saved);
            self.stop(&format!(
                "the saved answers hold {what}, so they were not kept"
            ));
        } else if let Err(e) = std::fs::write(&self.task.saved, text) {
            self.stop(&format!("the answers can't be saved: {e}"));
        }
    }
}

/// Sends to the real provider through `inner`, which a test replaces.
pub struct Live<T> {
    inner: Arc<T>,
    state: Arc<Mutex<State>>,
}

fn held(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T: Transport + 'static> Live<T> {
    pub fn new(inner: T, task: Task) -> Self {
        let state = State {
            task,
            answers: Vec::new(),
            cut: false,
        };
        Self {
            inner: Arc::new(inner),
            state: Arc::new(Mutex::new(state)),
        }
    }
}

/// The model a path or a decisions body names.
fn model_of(path: &str, body: &Value) -> String {
    path.split_once("/models/")
        .and_then(|(_, rest)| rest.split_once(':'))
        .map_or_else(
            || {
                body["model"]
                    .as_str()
                    .unwrap_or("")
                    .trim_start_matches("models/")
                    .to_owned()
            },
            |(model, _)| model.to_owned(),
        )
}

async fn read_all(mut response: HttpResponse) -> Result<(u16, Vec<u8>), TransportError> {
    let mut all = Vec::new();
    while let Some(chunk) = response.body.next_chunk().await? {
        all.extend(chunk);
    }
    Ok((response.status, all))
}

/// The input tokens by the provider's own free count, so the most a call can cost is exact (EL14).
async fn input_tokens<T: Transport>(
    inner: &T,
    request: &HttpRequest,
    model: &str,
    body: &Value,
) -> Option<u64> {
    let mut whole = body.as_object()?.clone();
    whole.remove("generationConfig");
    whole.remove("cacheControl");
    whole.insert("model".to_owned(), format!("models/{model}").into());
    let count = HttpRequest {
        method: "POST".to_owned(),
        path: format!("/v1/models/{model}:countTokens"),
        api_key: request.api_key.clone(),
        headers: Vec::new(),
        body: json!({ "generateContentRequest": whole })
            .to_string()
            .into_bytes(),
    };
    let (status, all) = read_all(inner.send(count).await.ok()?).await.ok()?;
    let answer: Value = serde_json::from_slice(&all).ok()?;
    (status == 200).then(|| answer["totalTokens"].as_u64())?
}

impl<T: Transport + 'static> Transport for Live<T> {
    fn send(
        &self,
        mut request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let (inner, state) = (Arc::clone(&self.inner), Arc::clone(&self.state));
        Box::pin(async move {
            if request.path.contains(":countTokens") {
                return inner.send(request).await;
            }
            let refuse = |why: &str| {
                held(&state).stop(why);
                Err(TransportError::Build)
            };
            let Ok(mut body) = serde_json::from_slice::<Value>(&request.body) else {
                return refuse("a request that is not JSON");
            };
            let model = model_of(&request.path, &body);
            let Some(price) = price(&model) else {
                return refuse(&format!("no price is known for the model '{model}'"));
            };
            let chat = request.path.contains("enerateContent");
            let most = if chat {
                let asked = body["generationConfig"]["maxOutputTokens"].as_u64();
                body["generationConfig"]["maxOutputTokens"] =
                    asked.map_or(MAX_OUTPUT, |n| n.min(MAX_OUTPUT)).into();
                request.body = body.to_string().into_bytes();
                let Some(tokens) = input_tokens(&*inner, &request, &model, &body).await else {
                    return refuse("the input's tokens couldn't be counted");
                };
                tokens
                    .saturating_mul(price.input)
                    .saturating_add(MAX_OUTPUT * price.output)
            } else {
                // A token is never under one byte, and a decision's output isn't billed.
                (request.body.len() as u64).saturating_mul(price.input)
            };
            let before = held(&state).task.ledger.before(&model, most);
            let line = match before {
                Ok(line) => line,
                Err(why) => return refuse(&why),
            };
            let response = inner.send(request).await?;
            if response.status == 503 || response.status == 429 {
                let _ = held(&state).task.ledger.after(line, 0);
            }
            Ok(HttpResponse {
                status: response.status,
                headers: response.headers,
                body: Box::new(Recorded {
                    inner: response.body,
                    all: Vec::new(),
                    ok: response.status == 200,
                    chat,
                    line,
                    price,
                    model,
                    state,
                }),
            })
        })
    }
}

/// Passes the answer on as it comes, then puts its real cost on the list and saves it.
struct Recorded {
    inner: Box<dyn ResponseBody>,
    all: Vec<u8>,
    ok: bool,
    chat: bool,
    line: usize,
    price: Price,
    model: String,
    state: Arc<Mutex<State>>,
}

impl Recorded {
    fn ended(&mut self) {
        if !std::mem::take(&mut self.ok) {
            return;
        }
        let text = String::from_utf8_lossy(&self.all).into_owned();
        let events = events(&text);
        let usage = if self.chat {
            counts(&events)
        } else {
            serde_json::from_str::<Value>(&text)
                .ok()
                .map(|answer| answer["usage"].clone())
        };
        let mut state = held(&self.state);
        if let Some(real) = usage.and_then(|u| cost(self.price, &u)) {
            let _ = state.task.ledger.after(self.line, real);
        }
        if self.chat {
            state.cut |= events
                .iter()
                .any(|e| e["candidates"][0]["finishReason"] == "MAX_TOKENS");
            let answer = saved_answer(&text, &state.task.marks);
            state.answers.push(answer);
            state.save(&self.model);
        }
    }
}

impl ResponseBody for Recorded {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            let chunk = self.inner.next_chunk().await?;
            match &chunk {
                Some(bytes) => self.all.extend(bytes),
                None => self.ended(),
            }
            Ok(chunk)
        })
    }
}
