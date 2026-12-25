//! A home with a waiting list on it, and chats that are only a list of records; the list is started again on the same home, or on a copy of it as a cut left it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_dream::{
    Added, By, Change, Event, ItemStore, Left, ListError, Listed, PendingList, Records, Refusal,
    Remembered, Said, Saved,
};
use svapna_memory::{NodeId, RedactionValues};
use svapna_protocol::UserMessageSpan;
use svapna_store::{Clock as _, ProjectId, StoreError, rfc3339_utc_seconds};

use crate::h::{files_below, put};
use crate::lab::*;
use crate::nodes::{PA, PB};

pub const W4: &str = "w0000004";
pub const W5: &str = "w0000005";
pub const W6: &str = "w0000006";
pub const TK3: &str = "50c361a7-9f82-4e53-80b6-c1723d4e5f66";
pub const PNPM: &str = "Use pnpm, not npm.";
/// A value that isn't a secret of anyone.
pub const HELD: &str = "TESTONLY-0123456789-abc";

pub fn typed(text: &str) -> UserMessageSpan {
    span(text, "typed")
}

pub fn pasted(text: &str) -> UserMessageSpan {
    span(text, "pasted")
}

fn span(text: &str, origin: &str) -> UserMessageSpan {
    serde_json::from_value(json!({ "text": text, "origin": origin })).expect("a span")
}

pub fn project_id(text: &str) -> ProjectId {
    ProjectId::parse(text).expect("a project id")
}

/// One chat as the store would keep it.
#[derive(Clone)]
struct Chat {
    project: &'static str,
    task: Option<String>,
    seq: u64,
    said: Vec<Remembered>,
    is_unread: bool,
}

#[derive(Clone)]
pub struct Chats(BTreeMap<&'static str, Chat>);

impl Default for Chats {
    fn default() -> Self {
        let chat = |project| Chat {
            project,
            task: Some(TK1.to_owned()),
            seq: 11,
            said: Vec::new(),
            is_unread: false,
        };
        Self([(CH1, chat(PA)), (CH2, chat(PA)), (CH3, chat(PB))].into())
    }
}

impl Chats {
    fn records(&self) -> Records {
        let read = self.0.iter().filter(|(_, chat)| !chat.is_unread);
        Records {
            said: read.clone().flat_map(|(_, c)| c.said.clone()).collect(),
            read: read.map(|(id, _)| chat(id)).collect(),
            unread: self.0.values().any(|chat| chat.is_unread),
        }
    }
}

type Secrets = Arc<Mutex<Option<Vec<(String, String)>>>>;

/// Everything but the running list.
pub struct L {
    pub home: Home,
    pub chats: Arc<Mutex<Chats>>,
    /// Each project `changed` was told of, in order.
    changed: Arc<Mutex<Vec<String>>>,
    ids: Arc<AtomicU64>,
    pub secrets: Secrets,
    has_git: bool,
    on: Option<(World, Arc<PendingList>)>,
}

impl L {
    /// A started list on an empty home, whose memory is unavailable.
    pub fn new(label: &str) -> Self {
        Self::with(Home::bare(label), false).started()
    }

    /// The same with a trusted memory, for what needs a dream run.
    pub fn dreaming(label: &str) -> Self {
        Self::with(Home::new(label), true).started()
    }

    fn with(home: Home, has_git: bool) -> Self {
        Self {
            home,
            chats: Arc::default(),
            changed: Arc::default(),
            ids: Arc::new(AtomicU64::new(1)),
            secrets: Arc::new(Mutex::new(Some(vec![(
                "GITHUB_TOKEN".to_owned(),
                HELD.to_owned(),
            )]))),
            has_git,
            on: None,
        }
    }

    pub fn started(mut self) -> Self {
        self.start();
        self
    }

    /// The daemon's start: compare, recover, finish.
    pub fn start(&mut self) {
        let records = self.records();
        self.start_with(records);
    }

    pub fn start_with(&mut self, records: Records) {
        self.open();
        self.list().compare(records).expect("compare");
        self.w().recover().expect("recover");
        self.list().finish().expect("finish");
    }

    /// Opens the list and compares nothing yet.
    pub fn open(&mut self) {
        self.stop();
        let ids = Arc::clone(&self.ids);
        let draws = move || node_id(&format!("w{:07}", ids.fetch_add(1, Ordering::SeqCst)));
        let has_git = self.has_git;
        let w = self.home.starting_with(
            |opening| if has_git { opening } else { opening.no_git() },
            |seams| svapna_dream::Seams {
                item_id: Some(Arc::new(draws)),
                ..seams
            },
        );
        let _ = w.mem.status();
        let (secrets, changed) = (Arc::clone(&self.secrets), Arc::clone(&self.changed));
        let list = PendingList::new(
            Arc::clone(&w.dreams),
            move || {
                let values = secrets.lock().expect("secrets").clone();
                values.map(RedactionValues::new)
            },
            move |project| {
                changed.lock().expect("changed").push(project.to_string());
            },
        );
        self.on = Some((w, Arc::new(list)));
    }

    pub fn stop(&mut self) {
        self.on = None;
    }

    pub fn restart(&mut self) {
        self.stop();
        self.start();
    }

    pub fn w(&self) -> &World {
        &self.on.as_ref().expect("a started list").0
    }

    pub fn list(&self) -> &Arc<PendingList> {
        &self.on.as_ref().expect("a started list").1
    }

    pub fn records(&self) -> Records {
        self.chats.lock().expect("chats").records()
    }

    fn chat(&self, id: &str, change: impl FnOnce(&mut Chat)) {
        change(self.chats.lock().expect("chats").0.get_mut(id).expect("it"));
    }

    /// The chat's next task opens.
    pub fn task(&self, id: &str, task: &str) {
        self.chat(id, |chat| {
            chat.task = Some(task.to_owned());
            chat.seq += 1;
        });
    }

    pub fn unread(&self, id: &str, is_unread: bool) {
        self.chat(id, |chat| chat.is_unread = is_unread);
    }

    pub fn delete_chat(&self, id: &str) {
        self.chats.lock().expect("chats").0.remove(id);
    }

    /// HG in the chat's `remembered` records.
    pub fn edit_said(&self, id: &str, change: impl FnOnce(&mut Vec<Remembered>)) {
        self.chat(id, |chat| change(&mut chat.said));
    }

    /// How many `remembered` records there are.
    pub fn said(&self) -> usize {
        self.records().said.len()
    }

    pub fn say(&self, id: &str, spans: &[UserMessageSpan]) -> Result<Added, ListError> {
        let project = self.chats.lock().expect("chats").0[id].project;
        let (chats, fc, item_spans) = (&self.chats, &self.home.fc, spans.to_vec());
        self.list()
            .add(&chat(id), &project_id(project), spans, |item| {
                let mut chats = chats.lock().expect("chats");
                let kept = chats.0.get_mut(id).expect("the chat");
                kept.seq += 1;
                let said = Said {
                    seq: kept.seq,
                    at: rfc3339_utc_seconds(fc.now()),
                    task: kept.task.clone(),
                };
                kept.said.push(Remembered {
                    chat: chat(id),
                    project: project_id(project),
                    seq: said.seq,
                    at: said.at.clone(),
                    task: said.task.clone(),
                    item: item.clone(),
                    spans: item_spans,
                });
                Ok(said)
            })
    }

    /// REM.
    pub fn rem(&self, id: &str, text: &str) -> Result<Added, ListError> {
        self.say(id, &[typed(&format!("/remember {text}"))])
    }

    /// REM that must work: its item's id and whether it is new.
    #[track_caller]
    pub fn add(&self, id: &str, text: &str) -> (String, bool) {
        let added = self
            .rem(id, text)
            .unwrap_or_else(|e| panic!("{text}: {e:?}"));
        (added.id.to_string(), added.added)
    }

    /// A box save of one typed span with these lines.
    pub fn save(&self, lines: &[&str]) -> Result<Saved, ListError> {
        self.save_spans(vec![typed(&lines.join("\n"))])
    }

    pub fn save_spans(&self, spans: Vec<UserMessageSpan>) -> Result<Saved, ListError> {
        self.list().save(&project_id(PA), spans)
    }

    pub fn try_drop(&self, id: &str) -> Result<(), ListError> {
        PendingList::drop(self.list(), &node_id(id))
    }

    #[track_caller]
    pub fn drop_item(&self, id: &str) {
        self.try_drop(id).expect("drop");
    }

    #[track_caller]
    pub fn listed(&self, project: &str) -> Vec<Listed> {
        self.list().list(&project_id(project)).expect("list")
    }

    /// PA's items, oldest first, as `id text`.
    #[track_caller]
    pub fn items(&self) -> Vec<String> {
        lines_of(&self.listed(PA))
    }

    /// PB's.
    #[track_caller]
    pub fn items_pb(&self) -> Vec<String> {
        lines_of(&self.listed(PB))
    }

    pub fn pending_file(&self, project: &str) -> PathBuf {
        let pending = self.home.d().join("pending");
        pending.join(format!("{project}.json"))
    }

    pub fn box_file(&self) -> PathBuf {
        let projects = self.home.lab.home.join("projects");
        projects.join(format!("{PA}.preferences.json"))
    }

    pub fn json(path: &Path) -> Value {
        let text = std::fs::read_to_string(path);
        let text = text.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&text).expect("json")
    }

    /// One of PA's items as its file holds it.
    #[track_caller]
    pub fn kept(&self, id: &str) -> Value {
        let all = Self::json(&self.pending_file(PA));
        let item = all["items"].get(id);
        item.unwrap_or_else(|| panic!("no {id} in {all}")).clone()
    }

    /// An item's sources: `box`, or a chat's name and `seq`.
    #[track_caller]
    pub fn sources(&self, id: &str) -> Vec<String> {
        let kept = self.kept(id);
        let sources = kept["source"].as_array().expect("a list");
        sources
            .iter()
            .map(|source| match source["chat"].as_str() {
                None => {
                    assert_eq!(*source, json!({ "form": "preferences" }));
                    "box".to_owned()
                }
                Some(id) => {
                    let known = [(CH1, "CH1"), (CH2, "CH2"), (CH3, "CH3")];
                    let name = known.iter().find(|(known, _)| *known == id);
                    format!("{} {}", name.map_or("?", |(_, name)| name), source["seq"])
                }
            })
            .collect()
    }

    /// HG changes PA's pending file while svapna is stopped.
    pub fn edit_pending(&self, change: impl FnOnce(&mut Value)) {
        edit(&self.pending_file(PA), change);
    }

    pub fn edit_box(&self, change: impl FnOnce(&mut Value)) {
        edit(&self.box_file(), change);
    }

    /// The waiting list's ledger lines as `added id` and `left id why by`.
    pub fn ledger(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.home.d().join("ledger.jsonl"));
        let mut out = Vec::new();
        for line in text.unwrap_or_default().lines() {
            let line: Value = serde_json::from_str(line).expect("a ledger line");
            let event = &line["event"];
            let text = |value: &Value| value.as_str().expect("text").to_owned();
            let item = || text(&event["item"]);
            match event["kind"].as_str() {
                Some("pendingAdded") => {
                    assert_eq!(line["key"], format!("pendingAdded:{}", item()));
                    out.push(format!("added {}", item()));
                }
                Some("pendingLeft") => {
                    assert_eq!(line["key"], format!("pendingLeft:{}", item()));
                    let (why, by) = (text(&event["why"]), text(&line["by"]));
                    out.push(format!("left {} {why} {by}", item()));
                }
                _ => {}
            }
        }
        out
    }

    /// The projects `changed` was told of since the last call.
    pub fn told(&self) -> Vec<String> {
        std::mem::take(&mut self.changed.lock().expect("changed"))
    }

    /// Everything in dream state but the snapshot, and the boxes.
    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut all = BTreeMap::new();
        for dir in ["dreams", "projects"] {
            let path = self.home.lab.home.join(dir);
            if !path.exists() {
                continue;
            }
            for (name, bytes) in files_below(&path) {
                let name = format!("{dir}/{}", name.display());
                if !name.contains("snapshot") {
                    all.insert(name, bytes);
                }
            }
        }
        all
    }

    /// OUTCOME: what a dream or the note does to an item that is over.
    pub fn outcome(&self, id: &str, why: Left) {
        let changes = leaving(id, why);
        self.w().change(By::User, |_| changes).expect("the outcome");
    }

    /// LEDGER and QUIET.
    #[track_caller]
    pub fn check(&self, what: &str) {
        let ledger = self.ledger();
        let mut here = BTreeSet::new();
        for project in [PA, PB] {
            let path = self.pending_file(project);
            if !path.exists() {
                continue;
            }
            let all = Self::json(&path);
            for (id, item) in all["items"].as_object().expect("items") {
                assert!(here.insert(id.clone()), "{what}: {id} is on two lists");
                assert_eq!(item["project"], project, "{what}: {id}");
            }
        }
        let starting = |start: String| ledger.iter().filter(move |l| l.starts_with(&start)).count();
        for id in &here {
            assert_eq!(starting(format!("added {id}")), 1, "{what}: {ledger:?}");
            assert_eq!(starting(format!("left {id} ")), 0, "{what}: {ledger:?}");
        }
        let unique: BTreeSet<_> = ledger
            .iter()
            .map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" "))
            .collect();
        assert_eq!(unique.len(), ledger.len(), "{what}: {ledger:?}");
        for line in ledger.iter().filter_map(|line| line.strip_prefix("added ")) {
            let has_left = starting(format!("left {line} ")) == 1;
            assert_ne!(here.contains(line), has_left, "{what}: {line} {ledger:?}");
        }
        assert!(!self.pending_file("user").exists(), "{what}: MN, W4");
        let text = std::fs::read_to_string(self.home.d().join("ledger.jsonl"));
        let text = text.unwrap_or_default();
        for word in ["pnpm", "tabs", "commits"] {
            assert!(!text.contains(word), "{what}: {word} is in the ledger");
        }
    }

    /// Three more starts change no byte and send nothing.
    #[track_caller]
    pub fn settled(&mut self, what: &str) {
        let (files, items) = (self.files(), self.items());
        self.told();
        for n in 1..=3 {
            self.restart();
            assert_eq!(self.files(), files, "{what}: restart {n}");
            assert_eq!(self.items(), items, "{what}: restart {n}");
            assert_eq!(self.told(), [""; 0], "{what}: restart {n}");
        }
        self.check(what);
    }

    /// Copies the home, the chats and the clock once a line of the log starts with `at`, as a power cut there leaves them.
    pub fn image_at(&self, at: &str) -> Image {
        let taken: Arc<Mutex<Option<(PathBuf, Chats)>>> = Arc::default();
        let (to, chats) = (Arc::clone(&taken), Arc::clone(&self.chats));
        let (from, dir) = (self.home.lab.home.clone(), self.home.lab.dir.clone());
        self.w().seam.on(at, move || {
            let mut to = to.lock().expect("the image");
            if to.is_none() {
                let image = dir.join("image");
                copy(&from, &image);
                *to = Some((image, chats.lock().expect("chats").clone()));
            }
        });
        Image {
            taken,
            ids: Arc::clone(&self.ids),
            now: self.home.fc.text(),
            at: at.to_owned(),
        }
    }
}

/// What a cut leaves.
pub struct Image {
    taken: Arc<Mutex<Option<(PathBuf, Chats)>>>,
    ids: Arc<AtomicU64>,
    now: String,
    at: String,
}

impl Image {
    /// svapna stopped on it.
    #[track_caller]
    pub fn stopped(self, label: &str) -> L {
        let taken = self.taken.lock().expect("the image").take();
        let (dir, chats) = taken.unwrap_or_else(|| panic!("never came to `{}`", self.at));
        let home = Home::bare(label);
        copy(&dir, &home.lab.home);
        home.fc.set(&self.now);
        let mut l = L::with(home, false);
        l.chats = Arc::new(Mutex::new(chats));
        l.ids = self.ids;
        l
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a folder").flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

fn edit(path: &Path, change: impl FnOnce(&mut Value)) {
    let mut all = L::json(path);
    change(&mut all);
    put(path, all.to_string());
}

fn lines_of(items: &[Listed]) -> Vec<String> {
    let lines = items
        .iter()
        .map(|item| format!("{} {}", item.id, item.text));
    lines.collect()
}

/// `id text` for each.
pub fn want(items: &[(&str, &str)]) -> Vec<String> {
    let lines = items.iter().map(|(id, text)| format!("{id} {text}"));
    lines.collect()
}

pub fn names(ids: &[NodeId]) -> Vec<String> {
    ids.iter().map(NodeId::to_string).collect()
}

/// The two changes that take one of PA's items off.
pub fn leaving(id: &str, why: Left) -> Vec<Change> {
    let left = Event::PendingLeft {
        item: node_id(id),
        project: project_id(PA),
        why,
    };
    let remove = Change::Remove {
        store: ItemStore::Pending,
        scope: pa(),
        id: node_id(id),
    };
    vec![event(format!("pendingLeft:{id}"), left), remove]
}

#[track_caller]
pub fn refusal<T: std::fmt::Debug>(what: &str, got: Result<T, ListError>) -> Refusal {
    match got {
        Err(ListError::Refused { why, .. }) => why,
        other => panic!("{what}: expected a refusal, got {other:?}"),
    }
}

/// Fails unless the box was refused for this line.
#[track_caller]
pub fn assert_line<T: std::fmt::Debug>(
    what: &str,
    got: Result<T, ListError>,
    why: &Refusal,
    line: usize,
) {
    match got {
        Err(ListError::Refused { why: got, line: at }) => {
            assert_eq!((&got, at), (why, Some(line)), "{what}");
        }
        other => panic!("{what}: expected a refusal, got {other:?}"),
    }
}

pub fn no_disk() -> StoreError {
    StoreError::Io {
        file: PathBuf::from("messages.jsonl"),
        source: full(),
    }
}
