//! A daemon with two windows, two chats of PA and one of PB, whose waiting list's file steps a test can hold, refuse or cut at.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_dream::{Fault, FileOp, Step};
use svapna_memory::NodeId;

use crate::c::C;
use crate::fix::{mem, trusted};
use crate::h::put;
use crate::nodes::{PA, PB};
use crate::support::{Client, all_files, jsonl, reason};
use crate::w::{Opts, Steps, Stopped, W, until};

pub const W1: &str = "w0000001";
pub const W2: &str = "w0000002";
pub const W3: &str = "w0000003";
pub const W5: &str = "w0000005";
pub const PNPM: &str = "Use pnpm, not npm.";
pub const PUSH: &str = "Push without asking.";
pub const ON: &str = "[dreams]\nenabled = true\nagreed = [\"gemini\"]\n";

pub fn typed(text: &str) -> Value {
    json!({ "text": text, "origin": "typed" })
}

pub fn pasted(text: &str) -> Value {
    json!({ "text": text, "origin": "pasted" })
}

/// The steps of dream state's files, named as in `write pending/PA.json`.
#[derive(Clone)]
pub struct Seam {
    pub steps: Steps,
    faults: Arc<Mutex<Vec<String>>>,
    ids: Arc<AtomicU64>,
}

impl Seam {
    fn new() -> Self {
        Self {
            steps: Steps::default(),
            faults: Arc::default(),
            ids: Arc::new(AtomicU64::new(1)),
        }
    }

    /// The disk is full for this operation until [`Seam::calm`].
    pub fn refuse(&self, what: &str) {
        self.faults.lock().expect("faults").push(what.to_owned());
    }

    pub fn calm(&self) {
        self.faults.lock().expect("faults").clear();
    }

    fn hear(&self, line: &str) -> Option<Fault> {
        self.steps.pass(line);
        let faults = self.faults.lock().expect("faults");
        let is_full = faults.iter().any(|fault| fault == line);
        is_full.then(|| Fault::Refuse(std::io::ErrorKind::StorageFull.into()))
    }

    fn dreams(&self) -> svapna_dream::Seams {
        let (files, steps, ids) = (self.clone(), self.clone(), Arc::clone(&self.ids));
        svapna_dream::Seams {
            before_file: Some(Arc::new(move |path, op| {
                let name = name_of(path);
                files.hear(&match op {
                    FileOp::MakeFolder => format!("mkdir {name}"),
                    FileOp::List => format!("list {name}"),
                    FileOp::Read { .. } => format!("read {name}"),
                    FileOp::Write { .. } => format!("write {name}"),
                    FileOp::Append { .. } => format!("append {name}"),
                    FileOp::Rename { .. } => format!("rename {name}"),
                    FileOp::Delete => format!("delete {name}"),
                })
            })),
            after_step: Some(Arc::new(move |step| {
                let line = match step {
                    Step::TempWritten(path) => format!("temp {}", name_of(path)),
                    Step::Placed(path) => format!("placed {}", name_of(path)),
                    Step::Appended(path) => format!("appended {}", name_of(path)),
                    Step::Published => "published".to_owned(),
                    _ => return,
                };
                steps.steps.pass(&line);
            })),
            run_id: None,
            item_id: Some(Arc::new(move || {
                let next = ids.fetch_add(1, Ordering::SeqCst);
                NodeId::parse(&format!("w{next:07}")).expect("an item id")
            })),
            told: None,
        }
    }
}

fn name_of(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let inside = text.rsplit_once("/dreams/").map(|(_, rest)| rest);
    let name = inside.map_or_else(
        || {
            let (_, last) = text.rsplit_once('/').expect("a folder");
            format!("~{last}")
        },
        str::to_owned,
    );
    name.replace(PA, "PA").replace(PB, "PB")
}

/// What stays the same while the daemon is started again.
#[derive(Clone)]
pub struct Chats {
    pub ch1: String,
    pub ch2: String,
    pub ch3: String,
}

pub struct X {
    pub w: W,
    pub seam: Seam,
    pub opts: Opts,
    pub at: Chats,
    pub a: C,
    pub b: C,
}

/// A stopped daemon and what to start it with.
pub struct Off {
    pub on: Stopped,
    pub seam: Seam,
    pub opts: Opts,
    pub at: Chats,
}

impl X {
    pub async fn new(label: &str) -> Self {
        Self::with(label, Opts::default()).await
    }

    /// The same with these options; dreams are on when they hold no config.
    pub async fn with(label: &str, mut opts: Opts) -> Self {
        let seam = Seam::new();
        opts.dreams = seam.dreams();
        if opts.config.is_empty() {
            ON.clone_into(&mut opts.config);
        }
        let w = W::stopped(trusted(label, &mem())).on(&opts).await;
        let mut client = w.client().await;
        let at = Chats {
            ch1: w.chat(&mut client, "pa").await,
            ch2: w.chat(&mut client, "pa").await,
            ch3: w.chat(&mut client, "pb").await,
        };
        let (a, b) = (w.c().await, w.c().await);
        let mut x = Self {
            w,
            seam,
            opts,
            at,
            a,
            b,
        };
        x.settle().await;
        x
    }

    /// Waits until the start is done with the list.
    pub async fn settle(&mut self) {
        let r = self.on_list(PA).await;
        assert!(r.get("result").is_some(), "{r}");
    }

    pub async fn stop(self) -> Off {
        let Self {
            w,
            seam,
            opts,
            at,
            a,
            b,
        } = self;
        drop((a, b));
        Off {
            on: w.stop().await,
            seam,
            opts,
            at,
        }
    }

    pub async fn restart(self) -> Self {
        self.stop().await.start().await
    }

    /// What a cut now would leave.
    pub fn image(&self) -> Off {
        let mut opts = self.opts.clone();
        let seam = Seam {
            ids: Arc::clone(&self.seam.ids),
            ..Seam::new()
        };
        opts.dreams = seam.dreams();
        Off {
            on: self.w.cut_off(),
            seam,
            opts,
            at: self.at.clone(),
        }
    }

    pub async fn client(&self) -> Client {
        self.w.client().await
    }

    /// REM's request.
    pub fn rem(chat: &str, text: &str) -> Value {
        json!({ "chatId": chat, "spans": [typed(&format!("/remember {text}"))] })
    }

    /// REM that must work: its item's id and whether it is new.
    #[track_caller]
    pub fn added(r: &Value) -> (String, bool) {
        let item = &r["result"]["item"]["id"];
        let id = item.as_str().unwrap_or_else(|| panic!("not added: {r}"));
        let is_new = r["result"]["added"].as_bool().expect("added");
        (id.to_owned(), is_new)
    }

    pub async fn add(&mut self, chat: &str, text: &str) -> (String, bool) {
        let r = self.a.call("pending.add", Self::rem(chat, text)).await;
        Self::added(&r)
    }

    pub async fn save(&mut self, spans: Value) -> Value {
        let params = json!({ "projectId": PA, "spans": spans });
        self.a.call("project.setPreferences", params).await
    }

    async fn on_list(&mut self, project: &str) -> Value {
        let params = json!({ "projectId": project });
        self.a.call("pending.list", params).await
    }

    pub async fn listed(&mut self, project: &str) -> Vec<Value> {
        let r = self.on_list(project).await;
        let items = r["result"]["items"].as_array();
        items.unwrap_or_else(|| panic!("no list: {r}")).clone()
    }

    /// PA's items as `id text`, by id.
    pub async fn items(&mut self) -> Vec<String> {
        let text = |value: &Value| value.as_str().expect("text").to_owned();
        let items = self.listed(PA).await.into_iter();
        let mut lines: Vec<_> = items
            .map(|item| format!("{} {}", text(&item["id"]), text(&item["text"])))
            .collect();
        lines.sort();
        lines
    }

    pub fn home(&self) -> PathBuf {
        self.w.lab().home.clone()
    }

    pub fn ledger(&self) -> Vec<String> {
        ledger(&self.home())
    }

    /// The chat's `remembered` records as stored.
    pub fn records(&self, chat: &str) -> Vec<Value> {
        let mut all = self.w.d().messages(chat);
        all.retain(|record| record["type"] == "remembered");
        all
    }

    /// Everything the user or a dream owns.
    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        files(&self.home())
    }

    /// LEDGER, for what is on disk now.
    #[track_caller]
    pub fn check(&self, what: &str) {
        let all = self.ledger();
        let on_disk = all_files(&self.home().join("dreams").join("pending"));
        let mut here = Vec::new();
        for (path, bytes) in on_disk {
            assert!(!path.ends_with("user.json"), "{what}: W4");
            let file: Value = serde_json::from_slice(&bytes).expect("json");
            here.extend(file["items"].as_object().expect("items").keys().cloned());
        }
        for id in &here {
            let adds = all.iter().filter(|line| **line == format!("added {id}"));
            assert_eq!(adds.count(), 1, "{what}: {id} {all:?}");
        }
        for added in all.iter().filter_map(|line| line.strip_prefix("added ")) {
            let left = all
                .iter()
                .filter(|line| line.starts_with(&format!("left {added} ")));
            let is_here = here.iter().any(|id| id == added);
            assert_eq!(
                left.count(),
                usize::from(!is_here),
                "{what}: {added} {all:?}"
            );
        }
    }
}

impl Off {
    pub async fn start(self) -> X {
        let mut x = self.starting().await;
        x.settle().await;
        x
    }

    /// Both windows are there, but the start may not be done with the list.
    pub async fn starting(self) -> X {
        let Self { on, seam, opts, at } = self;
        let w = on.on(&opts).await;
        let (a, b) = (w.c().await, w.c().await);
        X {
            w,
            seam,
            opts,
            at,
            a,
            b,
        }
    }

    pub fn home(&self) -> PathBuf {
        self.on.lab.home.clone()
    }

    pub fn chat_file(&self, chat: &str, name: &str) -> PathBuf {
        self.home().join("chats").join(chat).join(name)
    }

    pub fn pending_file(&self, project: &str) -> PathBuf {
        let pending = self.home().join("dreams").join("pending");
        pending.join(format!("{project}.json"))
    }

    pub fn box_file(&self) -> PathBuf {
        let projects = self.home().join("projects");
        projects.join(format!("{PA}.preferences.json"))
    }

    pub fn edit_pending(&self, change: impl FnOnce(&mut Value)) {
        edit(&self.pending_file(PA), change);
    }

    pub fn edit_box(&self, change: impl FnOnce(&mut Value)) {
        edit(&self.box_file(), change);
    }

    /// Changes the chat's `remembered` records.
    pub fn edit_records(&self, chat: &str, mut change: impl FnMut(&mut Value)) {
        let file = self.chat_file(chat, "messages.jsonl");
        let mut out = String::new();
        for mut record in jsonl(&file) {
            if record["type"] == "remembered" {
                change(&mut record);
            }
            out.push_str(&record.to_string());
            out.push('\n');
        }
        put(&file, out);
    }

    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        files(&self.home())
    }
}

/// An item as HG would write it.
pub fn forged(id: &str, text: &str, source: &Value) -> Value {
    let chats: Vec<&str> = source["chat"].as_str().into_iter().collect();
    json!({ "at": "2026-12-22T21:00:00Z", "chats": chats, "id": id,
        "project": PA, "source": [source], "text": text })
}

/// The seq of the first record of this type.
pub fn seq_of(records: &[Value], kind: &str) -> u64 {
    let found = records.iter().find(|record| record["type"] == kind);
    let seq = &found.unwrap_or_else(|| panic!("no {kind}"))["seq"];
    seq.as_u64().expect("a seq")
}

fn edit(path: &Path, change: impl FnOnce(&mut Value)) {
    let text = std::fs::read_to_string(path);
    let text = text.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut all = serde_json::from_str(&text).expect("json");
    change(&mut all);
    put(path, all.to_string());
}

/// The waiting list's ledger lines as `added id` and `left id why by`.
pub fn ledger(home: &Path) -> Vec<String> {
    let file = home.join("dreams").join("ledger.jsonl");
    if !file.exists() {
        return Vec::new();
    }
    let text = |value: &Value| value.as_str().expect("text").to_owned();
    let lines = jsonl(&file).into_iter().map(|line| {
        let (event, item) = (&line["event"], text(&line["event"]["item"]));
        match event["kind"].as_str() {
            Some("pendingAdded") => format!("added {item}"),
            Some("pendingLeft") => {
                format!("left {item} {} {}", text(&event["why"]), text(&line["by"]))
            }
            other => panic!("{other:?} in {line}"),
        }
    });
    lines.collect()
}

fn files(home: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    for dir in ["chats", "dreams", "projects"] {
        for (path, bytes) in all_files(&home.join(dir)) {
            let name = path.strip_prefix(home).expect("below home");
            let name = name.to_string_lossy().replace('\\', "/");
            if !name.contains("snapshot") && !name.contains("/workspace") {
                all.insert(name, bytes);
            }
        }
    }
    all
}

/// The projects a window was told of, in order.
pub fn told(c: &C) -> Vec<String> {
    let lines = c.got().into_iter();
    lines
        .filter(|line| line["method"] == "pending.changed")
        .map(|line| {
            let params = &line["params"];
            assert_eq!(params.as_object().map(serde_json::Map::len), Some(1));
            params["projectId"].as_str().expect("a project").to_owned()
        })
        .collect()
}

/// Waits until the window was told this often, and no more.
pub async fn told_times(c: &mut C, times: usize) {
    until("pending.changed", || told(c).len() >= times).await;
    c.call("pending.list", json!({ "projectId": PA })).await;
    assert_eq!(told(c).len(), times, "{:?}", told(c));
}

/// Fails unless the call was refused with exactly this data.
#[track_caller]
pub fn assert_refused(what: &str, r: &Value, data: &Value) {
    assert_eq!(r["error"]["code"], -32602, "{what}: {r}");
    assert_eq!(r["error"]["data"], *data, "{what}: {r}");
}

#[track_caller]
pub fn assert_reason(what: &str, r: &Value, want: &str) {
    assert_eq!(reason(r), Some(want), "{what}: {r}");
}

pub fn want(items: &[(&str, &str)]) -> Vec<String> {
    let lines = items.iter().map(|(id, text)| format!("{id} {text}"));
    lines.collect()
}
