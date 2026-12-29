//! The O6 harness over O3's: a checkout with a critical folder, tests and a check script, chats under CFG, closes, cards and answers, and the assertions every case shares (SO, N1-SWEEP).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

pub use crate::h::*;

/// The checkout's files, each holding `v1`.
const FILES: [&str; 11] = [
    "README.md",
    "src/app.rs",
    "src/util.rs",
    "src/auth/login.rs",
    "src/auth/token.rs",
    "tests/a.rs",
    "tests/b.rs",
    "Cargo.lock",
    "package.json",
    "docs/x.md",
    "tools/readme.txt",
];

/// Everything of a checkout a bring-back could change: HEAD, git's status and every file's bytes.
pub type Snap = (String, String, BTreeMap<String, Vec<u8>>);

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: full strength, which runs every random scenario (C24.23).
pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

/// A daemon, its chats on one project, and the project's config as last set.
pub struct L {
    pub g: G,
    chats: Vec<Chat>,
    at: Cell<usize>,
    conf: RefCell<ProjectConfig>,
}

/// An edit of a file that holds `v1`.
pub fn m(path: &str) -> Value {
    ed(path, "v1", "v2")
}

/// A new file.
pub fn a(path: &str) -> Value {
    wr(path, "new\n")
}

/// `finish_task` asking for a review.
pub fn fin_as(summary: &str, level: &str, reason: &str) -> Value {
    call(
        "finish_task",
        &json!({ "summary": summary, "review": { "level": level, "reason": reason } }),
    )
}

/// The reasons of a review or card as `row:level[paths]+omitted(detail)`.
#[track_caller]
pub fn reasons(v: &Value) -> Vec<String> {
    let list = v["reasons"].as_array().expect("reasons");
    list.iter()
        .map(|r| {
            assert_eq!(r.get("paths").is_some(), r.get("omitted").is_some(), "{r}");
            let mut s = format!("{}:{}", word(&r["row"]), word(&r["level"]));
            if r["paths"].is_array() {
                s.push_str(&format!("[{}]", words(&r["paths"]).join(" ")));
            }
            if r["omitted"].as_u64().is_some_and(|n| n > 0) {
                s.push_str(&format!("+{}", r["omitted"]));
            }
            if let Some(detail) = r["detail"].as_str() {
                s.push_str(&format!("({detail})"));
            }
            s
        })
        .collect()
}

/// A card's sections as `id[paths]+omitted`, a `*` after a flagged one's id.
#[track_caller]
pub fn sections(card: &Value) -> Vec<String> {
    let list = card["sections"].as_array().expect("sections");
    list.iter()
        .map(|s| {
            assert_eq!(s["id"], s["kind"], "K2: {s}");
            let paths: Vec<String> = s["paths"]
                .as_array()
                .expect("paths")
                .iter()
                .map(|p| word(&p["path"]))
                .collect();
            assert!(!paths.is_empty(), "K2: {s}");
            let flag = if s["flagged"] == true { "*" } else { "" };
            let more = match s["omitted"].as_u64().expect("omitted") {
                0 => String::new(),
                n => format!("+{n}"),
            };
            format!("{}{flag}[{}]{more}", word(&s["id"]), paths.join(" "))
        })
        .collect()
}

pub fn words(v: &Value) -> Vec<String> {
    v.as_array()
        .map_or_default(|a| a.iter().map(word).collect())
}

pub fn level(v: &Value) -> String {
    word(&v["level"])
}

pub fn id(card: &Value) -> String {
    word(&card["cardId"])
}

fn put(top: &Path, rel: &str, text: &str) {
    let path = top.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

fn walk(top: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    for e in std::fs::read_dir(dir).expect("dir").flatten() {
        let path = e.path();
        if e.file_name() == ".git" {
            continue;
        }
        if e.file_type().expect("type").is_dir() {
            walk(top, &path, out);
        } else {
            let rel = path.strip_prefix(top).expect("rel");
            let rel = rel.to_string_lossy().replace('\\', "/");
            out.insert(rel, std::fs::read(&path).expect("read"));
        }
    }
}

impl L {
    pub async fn new(label: &str) -> Self {
        Self::with(label, |_| {}).await
    }

    /// R with a chat under CFG as `change` leaves it.
    pub async fn with(label: &str, change: impl FnOnce(&mut ProjectConfig)) -> Self {
        Self::world(label, |_| {}, change).await
    }

    /// As [`L::with`], `lay` changing the checkout before its commit.
    pub async fn world(
        label: &str,
        lay: impl FnOnce(&Path),
        change: impl FnOnce(&mut ProjectConfig),
    ) -> Self {
        let l = Self::bare(label, lay, change).await;
        l.config(|_| {}).await;
        l
    }

    /// As [`L::world`] with no config set yet.
    pub async fn bare(
        label: &str,
        lay: impl FnOnce(&Path),
        change: impl FnOnce(&mut ProjectConfig),
    ) -> Self {
        let g = G::new(&format!("o6{label}"));
        let repo = &g.w.repo;
        gout(repo, &["config", "--unset", "core.hooksPath"]);
        for rel in FILES {
            put(repo, rel, "v1\n");
        }
        let check = format!("#!/bin/sh\n# v1\n[ ! -e {} ]\n", g.at("fail"));
        put(repo, "scripts/check.sh", &check);
        lay(repo);
        gout(repo, &["add", "-A"]);
        gout(repo, &["commit", "-q", "-m", "r"]);
        let mut conf = cfg(vec![ck("unit", "sh scripts/check.sh")], vec![]);
        conf.critical_paths = vec!["src/auth/**".to_owned()];
        conf.test_files = vec!["tests/**".to_owned()];
        conf.check_config = vec!["jest.config.*".to_owned()];
        conf.gate_retries = 2;
        change(&mut conf);
        g.d.tt.route(|body| {
            let last = body["contents"].as_array().and_then(|c| c.last())?;
            let reminded = last.to_string().contains("haven't called finish_task");
            reminded.then(|| say("still stopping"))
        });
        let l = Self {
            g,
            chats: Vec::new(),
            at: Cell::new(0),
            conf: RefCell::new(conf),
        };
        l.and_chat().await
    }

    /// Adds a chat on the same project; [`L::at`] switches to it.
    pub async fn and_chat(mut self) -> Self {
        let mut c = self.g.d.client().await;
        let chat = self.g.chat(&mut c).await;
        self.chats.push(chat);
        self
    }

    pub fn at(&self, n: usize) {
        self.at.set(n);
    }

    pub fn chat(&self) -> &Chat {
        &self.chats[self.at.get()]
    }

    pub fn id(&self) -> &str {
        &self.chat().id
    }

    /// Changes the project's config in the app.
    pub async fn config(&self, change: impl FnOnce(&mut ProjectConfig)) {
        let conf = {
            let mut conf = self.conf.borrow_mut();
            change(&mut conf);
            conf.clone()
        };
        let mut c = self.g.d.client().await;
        self.g.set(&mut c, self.chat(), &conf).await;
    }

    /// Changes the config file as another program would.
    pub fn config_outside(&self, from: &str, to: &str) {
        let file = self.g.config_file(self.chat());
        let text = std::fs::read_to_string(&file).expect("config");
        assert!(text.contains(from), "{from} in {text}");
        std::fs::write(&file, text.replacen(from, to, 1)).expect("write");
    }

    pub async fn mode(&self, mode: &str) {
        let mut c = self.g.d.client().await;
        self.g.mode(&mut c, self.chat(), mode).await;
    }

    pub async fn restart(self) -> Self {
        self.cut(|_, _| {}).await
    }

    /// Restarts on a home `cut` left as a crash would have, given the home and the current chat's id.
    pub async fn cut(self, cut: impl FnOnce(&Path, &str)) -> Self {
        let Self { g, chats, at, conf } = self;
        let chat = chats[at.get()].id.clone();
        let g = g.restart(|home| cut(home, &chat)).await;
        Self { g, chats, at, conf }
    }

    /// Sets `core.hooksPath` in the checkout.
    pub fn hooks(&self, path: &str) {
        gout(&self.g.w.repo, &["config", "core.hooksPath", path]);
    }

    /// The user's own change in the checkout.
    pub fn user(&self, rel: &str, text: &str) {
        put(&self.g.w.repo, rel, text);
    }

    pub fn text(&self, rel: &str) -> Option<String> {
        std::fs::read_to_string(self.g.w.repo.join(rel)).ok()
    }

    pub fn snap(&self) -> Snap {
        let repo = &self.g.w.repo;
        let mut files = BTreeMap::new();
        walk(repo, repo, &mut files);
        (
            gout(repo, &["rev-parse", "HEAD"]),
            gout(repo, &["status", "--porcelain", "--untracked-files=all"]),
            files,
        )
    }

    /// A connection that gets the chat's events from now on.
    pub async fn listen(&self) -> Client {
        self.listen_after(self.last_seq()).await
    }

    pub async fn listen_after(&self, seq: u64) -> Client {
        let mut c = self.g.d.client().await;
        let r = c
            .call(
                "chat.subscribe",
                json!({ "chatId": self.id(), "afterSeq": seq }),
            )
            .await;
        assert!(r.get("result").is_some(), "chat.subscribe: {r}");
        c
    }

    pub fn last_seq(&self) -> u64 {
        let last = self.messages().pop();
        last.map_or(0, |r| r["seq"].as_u64().expect("seq"))
    }

    pub fn messages(&self) -> Vec<Value> {
        self.g.d.messages(self.id())
    }

    pub fn tasks(&self) -> Vec<Value> {
        self.g.d.tasks(self.id())
    }

    pub fn recs(&self, kind: &str) -> Vec<Value> {
        recs(&self.g.d, self.id(), kind)
    }

    pub fn trecs(&self, kind: &str) -> Vec<Value> {
        trecs(&self.g.d, self.id(), kind)
    }

    /// One message run to its end, every prompt allowed once.
    pub async fn run(&self, replies: Vec<Reply>) -> Vec<(u64, Value)> {
        self.run_as(replies, always("allowOnce")).await
    }

    pub async fn run_as(
        &self,
        replies: Vec<Reply>,
        answer: impl FnMut(&Value) -> Option<&'static str>,
    ) -> Vec<(u64, Value)> {
        let mut c = self.listen().await;
        self.g.d.tt.push_all(replies);
        let ev = run_with(&self.g.d, &mut c, self.id(), answer).await;
        assert_eq!(self.g.d.tt.remaining(), 0, "unused replies: {ev:#?}");
        ev
    }

    /// A task that makes `parts` and stops short of `finish_task`; answers its id.
    pub async fn leave(&self, parts: &[Value]) -> String {
        let ev = self.run(vec![calls(parts), cut_off("stopping here")]).await;
        assert_eq!(end_state(&ev)["state"], "waiting", "{ev:#?}");
        self.g.task_id(self.chat())
    }

    /// A task that makes `parts` and closes with `end`, its review step done; answers its id.
    pub async fn close_with(&self, parts: &[Value], end: Value) -> String {
        let mut turn = parts.to_vec();
        turn.push(end);
        self.closing(vec![calls(&turn)]).await
    }

    /// A task whose run on `replies` closes it, its review step done; answers its id.
    pub async fn closing(&self, replies: Vec<Reply>) -> String {
        let ev = self.run(replies).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
        let task = self.g.task_id(self.chat());
        self.settled(&task).await;
        task
    }

    pub async fn done(&self, parts: &[Value]) -> String {
        self.close_with(parts, finish("did it")).await
    }

    /// As [`L::done`], the user changing the checkout while the task is open, since the next task's copy has any earlier edit.
    pub async fn done_over(&self, parts: &[Value], user: impl FnOnce(&Self)) -> String {
        self.leave(parts).await;
        user(self);
        self.closing(vec![calls(&[finish("did it")])]).await
    }

    /// A task that makes `parts` and that the user marks done.
    pub async fn marked(&self, parts: &[Value]) -> String {
        let task = self.leave(parts).await;
        self.act_ok("markDone").await;
        task
    }

    /// A task that makes `parts` and that the user closes as abandoned.
    pub async fn abandoned(&self, parts: &[Value]) -> String {
        let task = self.leave(parts).await;
        self.act_ok("close").await;
        task
    }

    pub async fn act_ok(&self, method: &str) -> Value {
        let r = self.act(method).await;
        assert!(r.get("result").is_some(), "task.{method}: {r}");
        r
    }

    /// `task.<method>`, sent again while the last run still lets go of the chat.
    pub async fn act(&self, method: &str) -> Value {
        self.call(&format!("task.{method}"), json!({ "chatId": self.id() }))
            .await
    }

    /// "Bring back now", as its result.
    pub async fn click(&self) -> Value {
        let r = self.act("bringBack").await;
        assert!(r.get("result").is_some(), "task.bringBack: {r}");
        r["result"].clone()
    }

    pub async fn call(&self, method: &str, params: Value) -> Value {
        let mut c = self.g.d.client().await;
        let mut r = c.call(method, params.clone()).await;
        for _ in 0..500 {
            if reason(&r) != Some("chatBusy") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
            r = c.call(method, params.clone()).await;
        }
        r
    }

    /// `review.answer` as sent, `opened` left out when `None`.
    pub async fn answer(&self, card: &str, answer: &str, opened: Option<&[&str]>) -> Value {
        self.call("review.answer", self.answer_params(card, answer, opened))
            .await
    }

    pub fn answer_params(&self, card: &str, answer: &str, opened: Option<&[&str]>) -> Value {
        let mut params = json!({ "chatId": self.id(), "cardId": card, "answer": answer });
        if let Some(opened) = opened {
            params["opened"] = json!(opened);
        }
        params
    }

    /// Bring back on the pending card with every section it needs opened, as its result.
    pub async fn bring(&self) -> Value {
        let card = self.card();
        let mut opened: Vec<String> = card["sections"]
            .as_array()
            .expect("sections")
            .iter()
            .filter(|s| s["flagged"] == true)
            .map(|s| word(&s["id"]))
            .collect();
        if opened.is_empty() {
            opened.push("diff".to_owned());
        }
        let opened: Vec<&str> = opened.iter().map(String::as_str).collect();
        let r = self.answer(&id(&card), "bringBack", Some(&opened)).await;
        assert!(r.get("result").is_some(), "review.answer: {r}");
        r["result"].clone()
    }

    /// Keep in the private copy on the pending card.
    pub async fn keep(&self) {
        let r = self.answer(&id(&self.card()), "keep", None).await;
        assert_eq!(r["result"], json!({}), "{r}");
    }

    /// Waits for the review step of `task`: a card over it, or P2.8's record.
    pub async fn settled(&self, task: &str) {
        if self.floor(task).is_none() {
            return;
        }
        eventually("the review step", || {
            self.messages().iter().any(|r| {
                matches!(
                    r["type"].as_str(),
                    Some("reviewCard" | "taskBroughtBack" | "taskBringBackHeld")
                ) && words(&r["taskIds"]).iter().any(|t| t == task)
            })
        })
        .await;
    }

    /// `chat.list`'s `pendingReviewId` and `pendingReviewMode`, null when left out.
    pub async fn pending(&self) -> (Value, Value) {
        let mut c = self.g.d.client().await;
        let i = info(&mut c, self.id()).await;
        (i["pendingReviewId"].clone(), i["pendingReviewMode"].clone())
    }

    pub fn cards(&self) -> Vec<Value> {
        self.recs("reviewCard")
    }

    /// The chat's newest card.
    #[track_caller]
    pub fn card(&self) -> Value {
        self.cards()
            .pop()
            .unwrap_or_else(|| panic!("no card: {:#?}", self.messages()))
    }

    /// `taskFinished.review` of a closed task.
    pub fn floor(&self, task: &str) -> Option<Value> {
        self.finished(task).get("review").cloned()
    }

    #[track_caller]
    pub fn finished(&self, task: &str) -> Value {
        self.recs("taskFinished")
            .into_iter()
            .find(|r| r["taskId"] == task)
            .unwrap_or_else(|| panic!("no taskFinished of {task}"))
    }

    /// The task's `finished` record's `gate`.
    #[track_caller]
    pub fn gate_of(&self, task: &str) -> Value {
        self.trecs("finished")
            .into_iter()
            .find(|r| r["taskId"] == task)
            .unwrap_or_else(|| panic!("no finished record of {task}"))["gate"]
            .clone()
    }

    /// `(level, reasons)` of a closed task.
    #[track_caller]
    pub fn floor_of(&self, task: &str) -> (String, Vec<String>) {
        let floor = self.floor(task).expect("a review");
        (level(&floor), reasons(&floor))
    }

    /// The answers and P2.8's records in `tasks.jsonl` order, each as its type and what it says.
    pub fn trail(&self) -> Vec<String> {
        self.tasks()
            .iter()
            .filter_map(|r| match r["type"].as_str()? {
                "reviewAnswered" => Some(format!("answered {}", word(&r["answer"]))),
                "bringBackHeld" => Some(format!("held {}", word(&r["reason"]))),
                kind @ ("bringBackStarted" | "broughtBack") => Some(kind.to_owned()),
                _ => None,
            })
            .collect()
    }

    /// The tasks each `broughtBack` record names.
    pub fn brought(&self) -> Vec<Vec<String>> {
        let records = self.trecs("broughtBack");
        records.iter().map(|r| words(&r["taskIds"])).collect()
    }

    /// The assertions every case shares, over every chat: O3's records, the replayed events with no stored-only field (SO), and no task of a floor above `auto` brought back without its answer (N1).
    pub async fn audit(&self) {
        for (n, chat) in self.chats.iter().enumerate() {
            let was = self.at.replace(n);
            let last = self.last_seq();
            let mut c = self.listen_after(0).await;
            let mut events = Vec::new();
            while events.last().is_none_or(|(seq, _)| *seq < last) && last > 0 {
                let next = c.chat_event(&chat.id, Duration::from_secs(10)).await;
                let next = next.unwrap_or_else(|| panic!("no event {last}"));
                let seq = next["seq"].as_u64().expect("seq");
                events.push((seq, next["event"].clone()));
            }
            let asked = |e: &Value| e["gateCheck"].is_object() || e["type"] == "autoVerdict";
            if events.iter().any(|(_, e)| asked(e)) {
                self.g.audit_asked(chat, &events);
            } else {
                self.g.audit(chat, &events);
            }
            self.sweep();
            self.at.set(was);
        }
    }

    /// N1-SWEEP over the chat's records.
    #[track_caller]
    pub fn sweep(&self) {
        let mut floors: HashMap<String, String> = HashMap::new();
        let mut answers: HashMap<String, String> = HashMap::new();
        let mut answered = Vec::new();
        let mut brought = Vec::new();
        for r in self.tasks() {
            let tasks = words(&r["taskIds"]);
            match r["type"].as_str() {
                Some("finished") => {
                    let floor = level(&r["gate"]["review"]);
                    floors.insert(word(&r["taskId"]), floor);
                }
                Some("reviewAnswered") => {
                    assert!(!answered.contains(&r["cardId"]), "one answer a card: {r}");
                    answered.push(r["cardId"].clone());
                    answers.extend(tasks.into_iter().map(|t| (t, word(&r["answer"]))));
                }
                Some("bringBackStarted") => {
                    for task in tasks {
                        let auto =
                            matches!(floors.get(&task).map(String::as_str), Some("auto" | ""));
                        let yes = answers.get(&task).is_some_and(|a| a == "broughtBack");
                        assert!(auto || yes, "N1: {task} written with no approval: {r}");
                    }
                }
                Some("broughtBack") => {
                    for task in tasks {
                        assert!(!brought.contains(&task), "{task} brought back twice");
                        brought.push(task);
                    }
                }
                _ => {}
            }
        }
        if let Some(card) = self
            .cards()
            .pop()
            .filter(|c| !answered.contains(&c["cardId"]))
        {
            for task in words(&card["taskIds"]) {
                assert!(
                    !brought.contains(&task),
                    "N1: {task} waits on a card: {card}"
                );
            }
        }
    }
}

/// Leaves in a chat's `tasks.jsonl` only the records `keep` holds for.
pub fn only_tasks(home: &Path, chat: &str, keep: impl Fn(&Value) -> bool) {
    let path = home.join("chats").join(chat).join("tasks.jsonl");
    let kept = jsonl(&path).into_iter().filter(|r| keep(r));
    let text: String = kept.map(|r| format!("{r}\n")).collect();
    std::fs::write(&path, text).expect("tasks");
}

/// The backups' folder made unusable while it lives, so a bring-back fails before it stores or writes anything.
pub struct NoBackups {
    dir: PathBuf,
    aside: PathBuf,
}

impl NoBackups {
    pub fn new(l: &L) -> Self {
        let dir = svapna_store::layout::backups_dir(l.g.d.home());
        let aside = dir.with_extension("aside");
        std::fs::create_dir_all(&dir).expect("backups");
        std::fs::rename(&dir, &aside).expect("aside");
        std::fs::write(&dir, "").expect("a file in its place");
        Self { dir, aside }
    }
}

impl Drop for NoBackups {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.dir);
        let _ = std::fs::rename(&self.aside, &self.dir);
    }
}

/// A folder or file moved aside, and back when dropped.
pub struct Aside(PathBuf, PathBuf);

impl Aside {
    pub fn new(path: PathBuf) -> Self {
        let to = path.with_extension("aside");
        std::fs::rename(&path, &to).expect("aside");
        Self(path, to)
    }

    pub fn blob(clone: &Path, commit: &str, path: &str) -> Self {
        Self::object(clone, &format!("{commit}:{path}"))
    }

    /// The tree of `commit`, so git can't read what the commit holds, though the commit is there.
    pub fn tree(clone: &Path, commit: &str) -> Self {
        Self::object(clone, &format!("{commit}^{{tree}}"))
    }

    fn object(clone: &Path, rev: &str) -> Self {
        let id = gout(clone, &["rev-parse", rev]);
        Self::new(clone.join(".git/objects").join(&id[..2]).join(&id[2..]))
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = std::fs::rename(&self.1, &self.0);
    }
}
