//! Chats written to a home's files before its daemon starts, a window that can ask without waiting for the answer, and the seam that holds a reading.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::FindingStep;
use svapna_protocol::{ChatKind, SpanOrigin, UserMessageSpan};
use svapna_store::{ChatId, ProjectId, Store};

use crate::support::{Client, D, Root, Setup, all_files};

pub const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
pub const NO_CHAT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";

/// The examples that the window's tests read too (T-B2-37).
pub fn examples() -> Value {
    serde_json::from_str(include_str!(
        "../../../../app/src/tests/fixtures/b2-pairs.json"
    ))
    .expect("the examples")
}

/// A home whose daemon hasn't started yet.
pub struct Seed {
    home: Root,
    folder: Root,
    store: Store,
}

impl Seed {
    pub fn new(label: &str) -> Self {
        let home = Root::new(&format!("b2-{label}-seed"));
        let store = Store::open(&home.path);
        let folder = Root::new(&format!("b2-{label}-folder"));
        Self {
            home,
            folder,
            store,
        }
    }

    /// A chat with this title, last active at `minute`; the higher, the newer.
    pub fn chat(&self, title: &str, minute: u32) -> Writer<'_> {
        self.of_kind(title, minute, ChatKind::Chat)
    }

    pub fn of_kind(&self, title: &str, minute: u32, kind: ChatKind) -> Writer<'_> {
        let project = ProjectId::parse(PROJECT).expect("a project id");
        let folder = self.folder.path.display().to_string();
        let made = self.store.create_chat_of_kind(&project, &folder, kind);
        Writer {
            seed: self,
            id: made.expect("a chat").chat_id,
            title: title.to_owned(),
            minute,
            calls: 0,
        }
    }

    pub fn start(self, label: &str) -> On {
        let Self {
            home,
            folder,
            store,
        } = self;
        drop(store);
        let setup = Setup {
            home: Some(home.path.clone()),
            ..Setup::default()
        };
        let d = D::with(&format!("b2-{label}"), setup);
        let seam = Seam::new(&d);
        On {
            seam,
            d,
            _roots: [home, folder],
        }
    }
}

/// Writes one chat's records.
pub struct Writer<'a> {
    seed: &'a Seed,
    id: ChatId,
    title: String,
    minute: u32,
    calls: u32,
}

impl Writer<'_> {
    pub fn id(&self) -> String {
        self.id.to_string()
    }

    pub fn record(&mut self, body: &Value) -> u64 {
        let body = body.as_object().expect("a record");
        let stored = self.seed.store.append_message_quiet(&self.id, body);
        stored.expect("a record").seq
    }

    /// Adds a record to the chat's log.
    pub fn log(&self, body: &Value) {
        let body = body.as_object().expect("a record");
        let stored = self.seed.store.append_log(&self.id, body);
        stored.expect("a log record");
    }

    /// Typed parts at even places, pasted ones at odd places.
    pub fn says(&mut self, parts: &[&str]) -> u64 {
        let spans: Vec<UserMessageSpan> = parts
            .iter()
            .enumerate()
            .map(|(i, text)| UserMessageSpan {
                text: (*text).to_owned(),
                origin: if i % 2 == 0 {
                    SpanOrigin::Typed
                } else {
                    SpanOrigin::Pasted
                },
            })
            .collect();
        let stored = self.seed.store.record_user_message(&self.id, &spans);
        stored.expect("a message")
    }

    /// An answer; its `partEnd` record's seq.
    pub fn answers(&mut self, text: &str) -> u64 {
        self.calls += 1;
        let message = format!("m{}", self.calls);
        self.record(&json!({ "type": "messageStarted", "messageId": message, "role": "model" }));
        let seq = self.record(
            &json!({ "type": "partEnd", "messageId": message, "partIndex": 0, "text": text }),
        );
        self.record(
            &json!({ "type": "messageEnded", "messageId": message, "finishReason": "STOP" }),
        );
        seq
    }

    /// A call of a tool with its result; the result's seq.
    pub fn tool(&mut self, name: &str, args: &Value, outcome: &str, copy: &Value) -> u64 {
        self.calls += 1;
        let (message, call) = (format!("m{}", self.calls), format!("call_{}", self.calls));
        self.record(&json!({ "type": "messageStarted", "messageId": message, "role": "model" }));
        self.record(
            &json!({ "type": "toolCall", "messageId": message, "partIndex": 0, "callId": call, "name": name, "args": args }),
        );
        self.record(
            &json!({ "type": "messageEnded", "messageId": message, "finishReason": "STOP" }),
        );
        self.result(&call, name, outcome, copy)
    }

    pub fn result(&mut self, call: &str, name: &str, outcome: &str, copy: &Value) -> u64 {
        self.record(
            &json!({ "type": "toolResult", "callId": call, "name": name, "outcome": outcome, "display": "outsideword", "modelCopy": copy }),
        )
    }

    /// The result of a tool that went well.
    pub fn output(&mut self, text: &str) -> u64 {
        self.tool("read_file", &json!({ "path": "a.txt" }), "ok", &ok(text))
    }

    /// Ends its task, so that the daemon has nothing to resume, and writes the chat's meta, with its title and when it was last active.
    pub fn done(mut self) -> String {
        self.record(&json!({ "type": "taskState", "taskId": "t1", "state": "waiting" }));
        self.seed.store.flush_meta(&self.id).expect("the meta");
        let file = self.seed.dir(&self.id()).join("meta.json");
        let mut meta: Value =
            serde_json::from_slice(&std::fs::read(&file).expect("meta")).expect("meta json");
        meta["title"] = json!(self.title);
        let (hour, minute) = (self.minute / 60, self.minute % 60);
        meta["lastActivityAt"] = json!(format!("2026-12-30T{hour:02}:{minute:02}:00.000Z"));
        std::fs::write(&file, meta.to_string()).expect("meta");
        self.id()
    }
}

impl Seed {
    fn dir(&self, chat: &str) -> PathBuf {
        self.home.path.join("chats").join(chat)
    }

    /// Puts a line that is no record behind the chat's first one.
    pub fn damage(&self, chat: &str) {
        let file = self.dir(chat).join("messages.jsonl");
        let text = std::fs::read_to_string(&file).expect("records");
        let (first, rest) = text.split_once('\n').expect("two records");
        assert!(!rest.trim().is_empty(), "a good record must follow");
        std::fs::write(&file, format!("{first}\n#garbage#\n{rest}")).expect("damage");
    }
}

pub fn ok(text: &str) -> Value {
    json!({ "type": "ok", "output": text })
}

/// A daemon on a seeded home; the seam goes first, so a held reading never outlives a failed test.
pub struct On {
    pub seam: Seam,
    pub d: D,
    _roots: [Root; 2],
}

impl On {
    pub fn dir(&self, chat: &str) -> PathBuf {
        self.d.chat_dir(chat)
    }

    /// Every file of every chat with its bytes.
    pub fn chats(&self) -> Vec<(PathBuf, Vec<u8>)> {
        files_below(&self.d.home().join("chats"))
    }

    /// As a delete that was cut off half way leaves it.
    pub fn being_deleted(&self, chat: &str) {
        let mark = json!({ "v": 1, "deletedAt": "2026-12-30T10:00:00.000Z" });
        std::fs::write(self.dir(chat).join("deleted.json"), mark.to_string()).expect("the mark");
    }
}

pub fn files_below(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = all_files(dir);
    files.sort();
    files
}

/// Holds a file so that nobody else can open it, until dropped.
pub fn held_shut(file: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut open = std::fs::OpenOptions::new();
    open.read(true).share_mode(0);
    open.open(file).expect("hold the file")
}

#[derive(Default)]
struct Steps {
    all: Vec<String>,
    hold_at: Option<String>,
    is_held: bool,
}

type Shared = Arc<(Mutex<Steps>, Condvar)>;

/// The steps of all readings as `record CHAT SEQ`, `searched CHAT` and `listing CHAT`, one of which can be held.
pub struct Seam {
    steps: Shared,
}

impl Seam {
    pub fn new(d: &D) -> Self {
        let steps = Shared::default();
        let heard = Arc::clone(&steps);
        d.daemon
            .on_finding_step(Arc::new(move |step: &FindingStep<'_>| {
                let line = match step {
                    FindingStep::Record(chat, seq) => format!("record {chat} {seq}"),
                    FindingStep::Searched(chat) => format!("searched {chat}"),
                    FindingStep::Listing(chat) => format!("listing {chat}"),
                };
                pass(&heard, line);
            }));
        Self { steps }
    }

    fn lock(&self) -> MutexGuard<'_, Steps> {
        self.steps.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds the next reading that comes to this step.
    pub fn hold(&self, line: &str) {
        self.lock().hold_at = Some(line.to_owned());
    }

    /// Waits until a reading is held.
    pub async fn held(&self) {
        let end = Instant::now() + Duration::from_secs(30);
        while !self.lock().is_held {
            assert!(Instant::now() < end, "no reading came to the held step");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    pub fn go(&self) {
        let mut steps = self.lock();
        steps.hold_at = None;
        steps.is_held = false;
        self.steps.1.notify_all();
    }

    /// How many steps begin with `start`.
    pub fn count(&self, start: &str) -> usize {
        let steps = self.lock();
        steps.all.iter().filter(|s| s.starts_with(start)).count()
    }
}

impl Drop for Seam {
    fn drop(&mut self) {
        self.go();
    }
}

fn pass(shared: &Shared, line: String) {
    let (steps, turn) = &**shared;
    let mut steps = steps.lock().unwrap_or_else(PoisonError::into_inner);
    let is_due = steps.hold_at.as_ref() == Some(&line);
    steps.all.push(line);
    if is_due {
        steps.hold_at = None;
        steps.is_held = true;
        while steps.is_held {
            steps = turn.wait(steps).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// A window that may have several questions out.
pub struct Win {
    pub c: Client,
    next: i64,
}

impl Win {
    pub async fn new(d: &D) -> Self {
        // Its hello was 1.
        Self {
            c: d.client().await,
            next: 2,
        }
    }

    /// One whose daemon also holds a key, so that a task can run.
    pub async fn ready(d: &D) -> Self {
        Self {
            c: d.ready().await,
            next: 3,
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        self.c.call(method, params).await
    }

    /// The result, which must be one.
    pub async fn good(&mut self, method: &str, params: Value) -> Value {
        let r = self.call(method, params).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        r["result"].clone()
    }

    /// Sends a question and gives its id, which [`Win::answer`] takes.
    pub async fn ask(&mut self, method: &str, params: Value) -> i64 {
        let id = self.next;
        self.next += 1;
        let call = self.c.call(method, params);
        if let Ok(early) = tokio::time::timeout(Duration::from_millis(100), call).await {
            self.c.notes.push_back(early);
        }
        id
    }

    /// Whether the answer to `id` is there already.
    pub fn has(&self, id: i64) -> bool {
        self.c.notes.iter().any(|v| v["id"] == json!(id))
    }

    pub async fn answer(&mut self, id: i64) -> Value {
        let is_it = |v: &Value| v["id"] == json!(id);
        if let Some(v) = self
            .c
            .notes
            .iter()
            .position(is_it)
            .and_then(|at| self.c.notes.remove(at))
        {
            return v;
        }
        let mut kept = std::mem::take(&mut self.c.notes);
        loop {
            let next = self.c.next_note(Duration::from_secs(60)).await;
            let v = next.unwrap_or_else(|| panic!("no answer to question {id}"));
            if is_it(&v) {
                self.c.notes = kept;
                return v;
            }
            kept.push_back(v);
        }
    }
}

/// The part of `line` that a range names, in UTF-16 units.
pub fn part(line: &str, range: &Value) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();
    let at = |name: &str| usize::try_from(range[name].as_u64().expect("a place")).expect("small");
    String::from_utf16(&units[at("start")..at("end")]).expect("no character cut in two")
}

pub async fn pause(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}
