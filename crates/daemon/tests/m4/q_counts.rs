//! What the chats' task records say of memory (CN): T-M4-154 to 158.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::Action;

use crate::client::{C, assert_bad};
use crate::fixtures::*;
use crate::h::{Lab, Spy, put, snap};
use crate::h24::one;
use crate::nodes::{PA, PB};
use crate::w::{Logged, Moved, Opts, W, alone};

const WINDOW: usize = 50;
/// A memory no tree holds.
const GONE: &str = "w9w9w9w9";
/// Named only by records that don't count.
const NEVER: &str = "x9x9x9x9";

pub fn chat_no(n: usize) -> String {
    format!("0190a1b2-0000-7000-8000-{n:012x}")
}

fn chat_dir(home: &Path, chat: &str) -> PathBuf {
    home.join("chats").join(chat)
}

fn put_tasks(home: &Path, chat: &str, lines: &[String]) {
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    put(&chat_dir(home, chat).join("tasks.jsonl"), text);
}

/// A chat of this project as the store keeps it, with these task records.
pub fn put_chat(home: &Path, chat: &str, project: &str, tasks: &[Value]) {
    let meta = json!({
        "v": 1, "chatId": chat, "projectId": project, "folder": folder_of(project),
        "createdAt": "2026-12-18T10:00:00.000Z", "state": "idle", "lastSeq": 0,
    });
    put(&chat_dir(home, chat).join("meta.json"), format!("{meta}\n"));
    let lines: Vec<String> = tasks.iter().map(Value::to_string).collect();
    put_tasks(home, chat, &lines);
}

/// What one task did with memory.
#[derive(Clone, Default)]
struct Uses {
    user: Vec<&'static str>,
    project: Vec<&'static str>,
    /// Each with the opened ones that list it.
    listed: Vec<(&'static str, Vec<&'static str>)>,
    opened: Vec<&'static str>,
    declared: Vec<&'static str>,
}

#[derive(Clone)]
struct Task {
    id: String,
    minute: usize,
    closed_as: &'static str,
    uses: Uses,
}

fn task(id: String, minute: usize, uses: Uses) -> Task {
    Task {
        id,
        minute,
        closed_as: "done",
        uses,
    }
}

impl Task {
    fn at(&self) -> String {
        let (hour, minute) = (self.minute / 60, self.minute % 60);
        format!("2026-12-19T{hour:02}:{minute:02}:00.123Z")
    }

    /// Its `finished` record.
    fn record(&self) -> Value {
        let at = self.at();
        let Uses {
            user,
            project,
            listed,
            opened,
            declared,
        } = &self.uses;
        let listed = listed.iter().map(|(id, by)| json!({ "id": id, "by": by }));
        let opened = opened.iter().map(|id| json!({ "id": id, "at": at }));
        let declared = declared.iter().map(|id| {
            json!({
                "id": id, "scope": "project", "at": at, "model": "model-a", "inRoot": true, "opened": true,
            })
        });
        json!({
            "v": 1, "type": "finished", "taskId": self.id, "at": at, "by": "agent",
            "closedAs": self.closed_as,
            "memory": {
                "state": "ok", "commit": "ab".repeat(32), "offered": true, "cut": false,
                "shown": { "user": user, "project": project },
                "listed": listed.collect::<Vec<_>>(), "opened": opened.collect::<Vec<_>>(),
                "declared": declared.collect::<Vec<_>>(), "refused": [],
            },
        })
    }
}

fn records(tasks: &[Task]) -> Vec<Value> {
    tasks.iter().map(Task::record).collect()
}

/// The test's own count: `shown`, `listed`, `opened` and `declared` over the newest tasks.
fn by_hand<'a>(tasks: impl Iterator<Item = &'a Task>) -> BTreeMap<&'static str, [u64; 4]> {
    let mut all: Vec<&Task> = tasks.collect();
    all.sort_by_key(|task| std::cmp::Reverse((task.minute, task.id.clone())));
    let mut counts = BTreeMap::new();
    for task in all.iter().take(WINDOW) {
        let uses = &task.uses;
        let shown = uses.user.iter().chain(&uses.project).copied();
        let did: [BTreeSet<&'static str>; 4] = [
            shown.collect(),
            uses.listed.iter().map(|(id, _)| *id).collect(),
            uses.opened.iter().copied().collect(),
            uses.declared.iter().copied().collect(),
        ];
        for (what, ids) in did.iter().enumerate() {
            for id in ids {
                counts.entry(*id).or_insert([0; 4])[what] += 1;
            }
        }
    }
    counts
}

/// A memory's four numbers in an answer; `None` when it isn't there.
fn numbers(answer: &Value, id: &str) -> Option<[u64; 4]> {
    let items = answer["items"].as_array().expect("items");
    let item = items.iter().find(|item| item["id"] == id)?;
    let of = |key: &str| item[key].as_u64().expect("a number");
    Some(["shown", "listed", "opened", "declared"].map(of))
}

/// CN1's shape: in order, with no memory that has no use, and nothing else said.
#[track_caller]
fn assert_shape(answer: &Value) {
    let keys = |value: &Value| -> Vec<String> {
        let object = value.as_object().expect("an object");
        let mut keys: Vec<String> = object.keys().cloned().collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(answer), ["items", "tasks"]);
    let items = answer["items"].as_array().expect("items");
    for item in items {
        assert_eq!(
            keys(item),
            ["declared", "id", "listed", "opened", "shown"],
            "{item}"
        );
        let id = item["id"].as_str().expect("an id");
        assert_ne!(numbers(answer, id), Some([0; 4]), "{item}");
    }
    let ids: Vec<&str> = items
        .iter()
        .filter_map(|item| item["id"].as_str())
        .collect();
    assert!(ids.is_sorted_by(|a, b| a < b), "{ids:?}");
}

/// The answer for a scope, whose own memories have the numbers counted by hand.
async fn counted(a: &mut C, scope: &Value, own: &[&str], tasks: &[&[Task]]) -> Value {
    let answer = a.ok("counts", scope.clone()).await;
    assert_shape(&answer);
    let all = tasks.iter().copied().flatten();
    let want = by_hand(all.clone());
    assert_eq!(answer["tasks"], json!(all.count().min(WINDOW)), "{scope}");
    for id in own {
        assert_eq!(numbers(&answer, id), want.get(id).copied(), "{scope}: {id}");
    }
    answer
}

/// PA's 51 tasks, oldest first; the two oldest closed at the same time.
fn of_pa() -> Vec<Task> {
    let mut tasks: Vec<Task> = (0..=WINDOW)
        .map(|n| {
            let uses = Uses {
                user: vec![U1],
                project: vec![A1, A2],
                ..Uses::default()
            };
            task(format!("a-{n:03}"), n.max(1), uses)
        })
        .collect();
    tasks[0].uses.opened = vec![A4];
    tasks[0].uses.declared = vec![A4];
    tasks[1].uses.opened = vec![A4];
    tasks[10].closed_as = "abandoned";
    tasks[10].uses.opened = vec![A3];
    tasks[10].uses.listed = vec![(A4, vec![A1])];
    tasks[11].uses.opened = vec![A1, A2, A1];
    tasks[11].uses.listed = vec![(A3, vec![A1, A2])];
    tasks[12].uses.opened = vec![U2];
    tasks[13].uses.opened = vec![U2];
    for task in &mut tasks[20..25] {
        task.uses.opened = vec![A2];
        task.uses.declared = vec![A2];
    }
    tasks[30].uses.user = Vec::new();
    tasks[30].uses.project = vec![A1, U1];
    tasks[40].uses.project.push(GONE);
    tasks[41].uses.listed = vec![(TS, vec![A1])];
    tasks
}

/// T-M4-154 (a), (b): each scope's numbers are a count by hand over its fifty newest finished tasks, in CN1's shape.
#[tokio::test(flavor = "multi_thread")]
async fn t154_counts_match_a_count_by_hand() {
    let w = W::mv("counts").await;
    let home = w.lab().home.clone();
    let pa = of_pa();
    for part in 0..3 {
        let mut own: Vec<(usize, Value)> = pa
            .iter()
            .enumerate()
            .filter(|(n, _)| n % 3 == part)
            .map(|(n, task)| (n * 29 % 51, task.record()))
            .collect();
        own.sort_by_key(|(place, _)| *place);
        let mut own: Vec<Value> = own.into_iter().map(|(_, record)| record).collect();
        let last = |id: &str| {
            let uses = Uses {
                project: vec![NEVER],
                ..Uses::default()
            };
            task(id.to_owned(), 90, uses).record()
        };
        let mut no_section = last("n-1");
        no_section
            .as_object_mut()
            .expect("a record")
            .remove("memory");
        let mut discarded = last("n-2");
        discarded["type"] = json!("discarded");
        let mut open = last("n-3");
        open.as_object_mut().expect("a record").remove("type");
        let rest = own.split_off(4);
        own.extend([no_section, discarded, open]);
        own.extend(rest);
        put_chat(&home, &chat_no(part), PA, &own);
    }
    let pb: Vec<Task> = (0..10)
        .map(|n| {
            let uses = Uses {
                user: vec![U1, U2],
                project: vec![B1],
                opened: if n < 4 { vec![B1] } else { Vec::new() },
                ..Uses::default()
            };
            task(format!("b-{n:03}"), 100 + n, uses)
        })
        .collect();
    put_chat(&home, &chat_no(3), PB, &records(&pb));
    let pe: Vec<Task> = (0..2)
        .map(|n| {
            let uses = Uses {
                user: vec![U1],
                opened: vec![U3],
                ..Uses::default()
            };
            task(format!("e-{n:03}"), 200 + n, uses)
        })
        .collect();
    put_chat(&home, &chat_no(4), PE, &records(&pe));

    let mut a = w.client().await;
    let own = [A1, A2, A3, A4, TS, GONE, NEVER];
    let of_a = counted(&mut a, &project(PA), &own, &[&pa]).await;
    assert_eq!(of_a["tasks"], json!(50));
    for (id, want) in [
        (A1, Some([50, 0, 1, 0])),
        (A2, Some([49, 0, 6, 5])),
        (A3, Some([0, 1, 1, 0])),
        (A4, Some([0, 1, 1, 0])),
        (TS, Some([0, 1, 0, 0])),
        (GONE, Some([1, 0, 0, 0])),
        (NEVER, None),
    ] {
        assert_eq!(numbers(&of_a, id), want, "{id}");
    }
    let of_b = counted(&mut a, &project(PB), &[B1, NEVER], &[&pb]).await;
    assert_eq!(of_b["tasks"], json!(10));
    assert_eq!(numbers(&of_b, B1), Some([10, 0, 4, 0]));
    let of_user = counted(&mut a, &user(), &[U1, U2, U3, NEVER], &[&pa, &pb, &pe]).await;
    assert_eq!(of_user["tasks"], json!(50));
    for (id, want) in [(U1, [50, 0, 0, 0]), (U2, [10, 0, 1, 0]), (U3, [0, 0, 2, 0])] {
        assert_eq!(numbers(&of_user, id), Some(want), "{id}");
    }
    let none = a.ok("counts", project(crate::build::PC)).await;
    assert_eq!(none, json!({ "tasks": 0, "items": [] }));
    w.stop().await;
}

/// T-M4-154 (c) (CN2, RC6, P1.2 S41, S44): a deleted chat's tasks count as before while they are kept; without a recorded project, for the user alone.
#[tokio::test(flavor = "multi_thread")]
async fn t154_a_deleted_chat_still_counts() {
    let w = W::mv("counts-deleted").await;
    let home = w.lab().home.clone();
    let kept: Vec<Task> = (0..52)
        .map(|n| {
            let opened = if n < 5 { vec![A4] } else { Vec::new() };
            let uses = Uses {
                user: vec![U1],
                opened,
                ..Uses::default()
            };
            task(format!("a-{n:03}"), n, uses)
        })
        .collect();
    let gone: Vec<Task> = (0..3)
        .map(|n| {
            let uses = Uses {
                opened: vec![A3, U3],
                ..Uses::default()
            };
            task(format!("d-{n:03}"), 100 + n, uses)
        })
        .collect();
    let (stays, goes) = (chat_no(0), chat_no(1));
    put_chat(&home, &stays, PA, &records(&kept));
    put_chat(&home, &goes, PA, &records(&gone));

    let mut a = w.client().await;
    let own = [A3, A4];
    let before = counted(&mut a, &project(PA), &own, &[&kept, &gone]).await;
    assert_eq!(numbers(&before, A3), Some([0, 0, 3, 0]));
    assert_eq!(numbers(&before, A4), None, "out of the window");
    let of_user = counted(&mut a, &user(), &[U1, U3], &[&kept, &gone]).await;
    assert_eq!(numbers(&of_user, U3), Some([0, 0, 3, 0]));

    let deleted = a.call("chat.delete", json!({ "chatId": goes })).await;
    assert!(deleted.get("result").is_some(), "{deleted}");
    let folder = chat_dir(&home, &goes);
    assert!(folder.join("tasks.jsonl").exists() && !folder.join("meta.json").exists());
    assert_eq!(a.ok("counts", project(PA)).await, before);
    assert_eq!(a.ok("counts", user()).await, of_user);

    let file = folder.join("deleted.json");
    let recorded = std::fs::read_to_string(&file).expect("the record");
    let mut record: Value = serde_json::from_str(&recorded).expect("json");
    assert_eq!(record["projectId"], json!(PA));
    for project_id in [None, Some(json!("not-an-id"))] {
        let fields = record.as_object_mut().expect("an object");
        fields.remove("projectId");
        fields.extend(project_id.map(|id| ("projectId".to_owned(), id)));
        put(&file, record.to_string());
        let without = counted(&mut a, &project(PA), &own, &[&kept]).await;
        assert_eq!(without["tasks"], json!(50), "{record}");
        assert_eq!(numbers(&without, A3), None, "{record}");
        let next = numbers(&without, A4);
        assert_eq!(next, Some([0, 0, 3, 0]), "the next three: {record}");
        assert_eq!(a.ok("counts", user()).await, of_user, "{record}");
    }
    put(&file, recorded);
    assert_eq!(a.ok("counts", project(PA)).await, before);

    std::fs::remove_dir_all(&folder).expect("the folder");
    let of_pa = counted(&mut a, &project(PA), &own, &[&kept]).await;
    assert_eq!(numbers(&of_pa, A3), None);
    let purged = counted(&mut a, &user(), &[U1, U3], &[&kept]).await;
    assert_eq!(numbers(&purged, U3), None);
    w.stop().await;
}

/// The skipped-records lines, none of which says whose they were or what they held.
fn skipped_lines(log: &Logged) -> Vec<String> {
    let lines = log.lines("skipped=");
    for line in &lines {
        for word in [
            "NODE-TEXT",
            "jsonl",
            "0190a1b2",
            PA,
            PB,
            A1,
            "t-00",
            "t-900",
        ] {
            assert!(!line.contains(word), "{word}: {line}");
        }
    }
    lines
}

/// Three records that can't be read: cut off, of a newer format, and of the wrong type.
fn unreadable(good: &Value) -> [String; 3] {
    let text = good.to_string();
    let mut newer = good.clone();
    newer["v"] = json!(2);
    let mut wrong = good.clone();
    wrong["memory"]["shown"] = json!("NODE-TEXT");
    [
        text[..text.len() / 2].to_owned(),
        newer.to_string(),
        wrong.to_string(),
    ]
}

/// T-M4-155: each call counts what is there now, writes nothing, and says once how many records it had to skip.
#[tokio::test(flavor = "multi_thread")]
async fn t155_counted_when_asked() {
    if !alone("q_counts::t155_counted_when_asked", &[]) {
        return;
    }
    let log = Logged::start();
    let w = W::mv("counts-asked").await;
    let home = w.lab().home.clone();
    let tasks: Vec<Task> = (0..6)
        .map(|n| {
            let uses = Uses {
                user: vec![U1],
                project: vec![A1],
                ..Uses::default()
            };
            task(format!("t-{n:03}"), n, uses)
        })
        .collect();
    let (first, second) = (chat_no(0), chat_no(1));
    put_chat(&home, &first, PA, &records(&tasks[..2]));
    put_chat(&home, &second, PA, &records(&tasks[2..4]));
    let mut a = w.client().await;
    a.state("ok").await;
    counted(&mut a, &project(PA), &[A1], &[&tasks[..4]]).await;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(chat_dir(&home, &first).join("tasks.jsonl"))
        .expect("the records");
    writeln!(file, "{}", tasks[4].record()).expect("append");
    drop(file);
    counted(&mut a, &project(PA), &[A1], &[&tasks[..5]]).await;
    assert_eq!(skipped_lines(&log), [""; 0], "nothing was skipped");

    let [cut, newer, wrong] = unreadable(&tasks[5].record());
    let good = |n: usize| tasks[n].record().to_string();
    put_tasks(&home, &first, &[good(0), cut, newer, good(1), good(4)]);
    put_tasks(&home, &second, &[good(2), wrong, good(3)]);
    let files = || {
        let mut files = snap(&home);
        files.retain(|path, _| !path.starts_with("daemon"));
        files
    };
    let before = files();
    for (n, (scope, own)) in [(project(PA), A1), (user(), U1)].into_iter().enumerate() {
        counted(&mut a, &scope, &[own], &[&tasks[..5]]).await;
        let lines = skipped_lines(&log);
        assert_eq!(lines.len(), n + 1, "{lines:#?}");
        assert!(lines[n].contains("skipped=3"), "{}", lines[n]);
    }
    assert!(files() == before, "a call wrote something");
    w.stop().await;
}

/// T-M4-155 (CN3): a chat whose project can't be read is one skipped for a project alone, and a task file that can't be opened is one skipped for everyone.
#[tokio::test(flavor = "multi_thread")]
async fn t155_files_that_cant_be_read() {
    if !alone("q_counts::t155_files_that_cant_be_read", &[]) {
        return;
    }
    let log = Logged::start();
    let w = W::mv("counts-files").await;
    let home = w.lab().home.clone();
    let tasks: Vec<Task> = (0..6)
        .map(|n| {
            let uses = Uses {
                user: vec![U1],
                project: vec![A1],
                ..Uses::default()
            };
            task(format!("t-{n:03}"), n, uses)
        })
        .collect();
    let (good, other) = (&tasks[..3], &tasks[3..]);
    put_chat(&home, &chat_no(0), PA, &records(other));
    put_chat(&home, &chat_no(1), PA, &records(good));
    let mut a = w.client().await;

    let meta = chat_dir(&home, &chat_no(0)).join("meta.json");
    let whole = std::fs::read(&meta).expect("the meta");
    put(&meta, "{\"v\":1,");
    counted(&mut a, &project(PA), &[A1], &[good]).await;
    let lines = skipped_lines(&log);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(lines[0].contains("skipped=1"), "{}", lines[0]);
    counted(&mut a, &user(), &[U1], &[&tasks]).await;
    assert_eq!(skipped_lines(&log).len(), 1, "the user's skips nothing");
    put(&meta, whole);

    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(chat_dir(&home, &chat_no(0)).join("tasks.jsonl"))
        .expect("lock");
    for (n, (scope, own)) in [(project(PA), A1), (user(), U1)].into_iter().enumerate() {
        counted(&mut a, &scope, &[own], &[good]).await;
        let lines = skipped_lines(&log);
        assert_eq!(lines.len(), n + 2, "{lines:#?}");
        assert!(lines[n + 1].contains("skipped=1"), "{}", lines[n + 1]);
    }
    drop(locked);
    counted(&mut a, &project(PA), &[A1], &[&tasks]).await;
    assert_eq!(skipped_lines(&log).len(), 3);
    w.stop().await;
}

/// The open record of a task that found memory so.
pub fn opened_as(task: &str, state: &str, reason: Option<&str>) -> Value {
    let mut memory = json!({
        "state": state, "shown": { "user": [], "project": [] }, "cut": false, "offered": false,
    });
    if let Some(reason) = reason {
        memory["reason"] = json!(reason);
    }
    json!({
        "v": 1, "taskId": task, "startedAt": "2026-12-19T07:00:00.000Z", "requestSeq": 1,
        "systemPromptVersion": 1, "model": "model-a", "memory": memory,
    })
}

/// The record that closes a task, with what its open one said.
fn closing(open: &Value, closed_as: &str) -> Value {
    let mut record = json!({
        "v": 1, "type": "finished", "taskId": open["taskId"], "at": "2026-12-19T08:00:00.000Z",
        "by": "user", "closedAs": closed_as, "memory": open["memory"],
    });
    for list in ["listed", "opened", "declared", "refused"] {
        record["memory"][list] = json!([]);
    }
    record
}

fn of_chat(chat: &str) -> Value {
    json!({ "chatId": chat })
}

/// A chat's notices as `(taskId, state, reasonKind)`, each with no other field, and nothing left out.
async fn notices(a: &mut C, chat: &str) -> Vec<Value> {
    let answer = a.ok("chatNotices", of_chat(chat)).await;
    assert_eq!(answer["more"], json!(0), "{answer}");
    answer["notices"].as_array().expect("a list").clone()
}

fn held(task: &str) -> Value {
    json!({ "taskId": task, "state": "held" })
}

fn without(task: &str, reason: &str) -> Value {
    json!({ "taskId": task, "state": "unavailable", "reasonKind": reason })
}

/// T-M4-156: a chat's notices are its own tasks that opened while memory was held or unavailable, newest first, however they ended.
#[tokio::test(flavor = "multi_thread")]
async fn t156_notices_of_a_chat() {
    let w = W::mv("notices").await;
    let home = w.lab().home.clone();
    let (chat, other) = (chat_no(0), chat_no(1));
    let open = |n: usize, state: &str, reason: Option<&str>| {
        opened_as(&format!("t-{n:02}"), state, reason)
    };
    let of_held = [2, 5, 7].map(|n| open(n, "held", None));
    let mut plain = open(10, "ok", None);
    plain.as_object_mut().expect("a record").remove("memory");
    let discarded =
        json!({ "v": 1, "type": "discarded", "taskId": "t-02", "at": "2026-12-19T08:00:00.000Z" });
    let tasks = [
        open(1, "ok", None),
        of_held[0].clone(),
        discarded,
        open(3, "notReady", None),
        open(4, "unavailable", Some("guardFailed")),
        of_held[1].clone(),
        closing(&of_held[1], "abandoned"),
        open(6, "unavailable", Some("gitMissing")),
        of_held[2].clone(),
        closing(&of_held[2], "done"),
        open(8, "unavailable", Some("gitTooOld")),
        open(9, "unavailable", Some("readFailed")),
        plain,
        open(11, "held", None),
    ];
    put_chat(&home, &chat, PB, &tasks);
    put_chat(&home, &other, PB, &[opened_as("o-01", "held", None)]);
    let want = [
        held("t-11"),
        without("t-09", "readFailed"),
        held("t-07"),
        held("t-05"),
        without("t-04", "guardFailed"),
        held("t-02"),
    ];
    let mut a = w.client().await;
    assert_eq!(notices(&mut a, &chat).await, want);
    assert_eq!(notices(&mut a, &other).await, [held("o-01")]);

    let w = W::on(w.stop().await, &Opts::default()).await;
    let mut a = w.client().await;
    assert_eq!(notices(&mut a, &chat).await, want, "after a restart");
    w.stop().await;
}

/// T-M4-156 (M3 PN6): real tasks leave what a notice needs in their open records, and no chat event says it.
#[tokio::test(flavor = "multi_thread")]
async fn t156_notices_of_real_tasks() {
    let w = W::mv("notices-real").await;
    let folder = chat_folder(w.lab());
    let mut c = w.chat_client().await;
    let chat = w.d().create(&mut c, &folder).await;
    let mut a = w.client().await;
    let mut events = Vec::new();
    for state in ["ok", "held", "unavailable"] {
        match state {
            "held" => {
                let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
                w.outside(&mv(), &new);
            }
            "unavailable" => {
                put(&w.lab().repo().join("commondir"), "..\n");
                let status = a.ok("recheck", json!({})).await;
                assert_eq!(status["state"], "unavailable", "{status}");
            }
            _ => {}
        }
        w.tt.push(one("finish_task", &json!({ "summary": "done" })));
        events.extend(w.d().run(&mut c, &chat, "do it").await);
        w.d().wait_idle(&chat).await;
    }
    let opened: Vec<Value> = w
        .d()
        .tasks(&chat)
        .into_iter()
        .filter(|record| record.get("type").is_none())
        .collect();
    let states: Vec<&Value> = opened.iter().map(|r| &r["memory"]["state"]).collect();
    assert_eq!(states, ["ok", "held", "unavailable"]);
    let id = |n: usize| opened[n]["taskId"].as_str().expect("a task id");
    let want = [without(id(2), "guardFailed"), held(id(1))];
    assert_eq!(notices(&mut a, &chat).await, want);

    let got = a.call("chat.get", of_chat(&chat)).await;
    assert!(got.get("result").is_some(), "{got}");
    let told = events.iter().map(|(_, event)| event.to_string());
    for text in told.chain([got.to_string()]) {
        for word in ["guardFailed", "reasonKind", "\"state\":\"held\""] {
            assert!(!text.contains(word), "{word}: {text}");
        }
    }
    w.stop().await;
}

fn many_held(count: usize) -> Vec<Value> {
    let ids = (0..count).map(|n| format!("t-{n:03}"));
    ids.map(|id| opened_as(&id, "held", None)).collect()
}

/// T-M4-157: at most 200 notices, the newest, with how many were left out; a chat svapna doesn't have is refused as `chat.get` refuses it.
#[tokio::test(flavor = "multi_thread")]
async fn t157_at_the_cap() {
    let w = W::mv("notices-cap").await;
    let home = w.lab().home.clone();
    let mut with_git = many_held(201);
    for n in 0..5 {
        let git = opened_as(&format!("g-{n}"), "unavailable", Some("gitMissing"));
        with_git.insert(40 * n, git);
    }
    let mut a = w.client().await;
    for (n, (tasks, oldest, more)) in [
        (many_held(200), "t-000", 0),
        (many_held(201), "t-001", 1),
        (with_git, "t-001", 1),
    ]
    .into_iter()
    .enumerate()
    {
        put_chat(&home, &chat_no(n), PA, &tasks);
        let answer = a.ok("chatNotices", of_chat(&chat_no(n))).await;
        assert_eq!(answer["more"], json!(more), "row {n}");
        let notices = answer["notices"].as_array().expect("a list");
        assert_eq!(notices.len(), 200, "row {n}");
        let newest = format!("t-{:03}", 199 + more);
        assert_eq!(notices[0], held(&newest), "row {n}");
        assert_eq!(notices[199], held(oldest), "row {n}");
    }
    let empty = a.chat(&chat_folder(w.lab())).await;
    let answer = a.ok("chatNotices", of_chat(&empty)).await;
    assert_eq!(answer, json!({ "notices": [], "more": 0 }));

    let deleted = chat_no(0);
    let r = a.call("chat.delete", of_chat(&deleted)).await;
    assert!(r.get("result").is_some(), "{r}");
    assert!(chat_dir(&home, &deleted).join("tasks.jsonl").exists());
    for (what, params, is_unknown) in [
        ("unknown", of_chat(&chat_no(99)), true),
        ("deleted", of_chat(&deleted), true),
        ("malformed", of_chat("../x"), false),
        ("missing", json!({}), false),
    ] {
        let refused = a.call("memory.chatNotices", params.clone()).await;
        let get = a.call("chat.get", params).await;
        assert_eq!(refused["error"], get["error"], "{what}");
        if is_unknown {
            assert_eq!(refused["error"]["code"], -32602, "{what}");
            let data = json!({ "reason": "unknownChat" });
            assert_eq!(refused["error"]["data"], data, "{what}");
        } else {
            assert_bad(what, &refused);
        }
    }
    w.stop().await;
}

/// T-M4-157 (CN4): records that can't be read are skipped, and one line says how many.
#[tokio::test(flavor = "multi_thread")]
async fn t157_unreadable_records() {
    if !alone("q_counts::t157_unreadable_records", &[]) {
        return;
    }
    let log = Logged::start();
    let w = W::mv("notices-skipped").await;
    let home = w.lab().home.clone();
    let chat = chat_no(0);
    let good = many_held(10);
    put_chat(&home, &chat, PA, &good);
    let mut a = w.client().await;
    let want: Vec<Value> = (0..10).rev().map(|n| held(&format!("t-{n:03}"))).collect();
    assert_eq!(notices(&mut a, &chat).await, want);
    assert_eq!(skipped_lines(&log), [""; 0]);
    let mut lines: Vec<String> = good.iter().map(Value::to_string).collect();
    let bad = unreadable(&opened_as("t-900", "held", None));
    for (n, line) in bad.into_iter().enumerate() {
        lines.insert(3 * n + 1, line);
    }
    put_tasks(&home, &chat, &lines);
    assert_eq!(notices(&mut a, &chat).await, want);
    let skipped = skipped_lines(&log);
    assert_eq!(skipped.len(), 1, "{skipped:#?}");
    assert!(skipped[0].contains("skipped=3"), "{}", skipped[0]);
    w.stop().await;
}

/// A PA chat with three finished tasks and two notices.
fn with_records(lab: Lab) -> Lab {
    let uses = Uses {
        user: vec![U1],
        project: vec![A1],
        opened: vec![A2],
        ..Uses::default()
    };
    let mut tasks = vec![
        opened_as("t-1", "held", None),
        opened_as("t-2", "unavailable", Some("repoMissing")),
    ];
    tasks.extend((0..3).map(|n| task(format!("a-{n}"), n, uses.clone()).record()));
    put_chat(&lab.home, &chat_no(0), PA, &tasks);
    lab
}

/// What [`with_records`] gives whatever memory's state.
#[track_caller]
fn assert_answers(label: &str, got: &[Value; 4]) {
    for counts in &got[..2] {
        assert_eq!(counts["tasks"], json!(3), "{label}");
    }
    assert_eq!(numbers(&got[0], A1), Some([3, 0, 0, 0]), "{label}");
    assert_eq!(numbers(&got[0], A2), Some([0, 0, 3, 0]), "{label}");
    assert_eq!(numbers(&got[1], U1), Some([3, 0, 0, 0]), "{label}");
    let notices = json!({
        "notices": [without("t-2", "repoMissing"), held("t-1")], "more": 0,
    });
    assert_eq!(got[2], notices, "{label}");
    let none = json!({ "tasks": 0, "items": [] });
    assert_eq!(got[3], none, "{label}: a project nothing knows");
}

/// Asks for both, and for the counts of a project nothing knows, and checks that they touched nothing of memory's and didn't wait for it.
async fn answers(label: &str, w: &W, a: &mut C, spy: &Spy) -> [Value; 4] {
    let steps = || {
        let log = w.steps.log();
        log.iter().filter(|step| step.starts_with("repo ")).count()
    };
    let before = steps();
    spy.forget();
    let begun = Instant::now();
    let got = [
        a.ok("counts", project(PA)).await,
        a.ok("counts", user()).await,
        a.ok("chatNotices", of_chat(&chat_no(0))).await,
        a.ok("counts", project(PZ)).await,
    ];
    let took = begun.elapsed();
    assert!(took < Duration::from_secs(5), "{label}: {took:?}");
    assert_eq!(steps(), before, "{label}: a step of memory's");
    assert_eq!(spy.started().len(), 0, "{label}: a git process");
    assert_answers(label, &got);
    got
}

/// T-M4-158: both answer the same with memory held or unavailable as with it `ok`.
#[tokio::test(flavor = "multi_thread")]
async fn t158_whatever_memorys_state() {
    type Break = fn(&Lab);
    let nothing: Break = |_| {};
    let long = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.title = "t".repeat(81)));
    let mut want = None;
    let rows: [(&str, Lab, Break, &str, Option<&str>); 7] = [
        ("ok", trusted("any-ok", &mv()), nothing, "ok", None),
        (
            "held0",
            unrecorded("any-held0", &mv()),
            nothing,
            "held",
            None,
        ),
        (
            "guard",
            trusted("any-guard", &mv()),
            |lab| put(&lab.repo().join("commondir"), "..\n"),
            "unavailable",
            Some("guardFailed"),
        ),
        (
            "start check",
            trusted("any-check", &long),
            nothing,
            "unavailable",
            Some("startCheckFailed"),
        ),
        (
            "newer",
            trusted("any-newer", &mv()),
            |lab| put(&lab.home.join("memory.state.json"), "{\"v\":2}\n"),
            "unavailable",
            Some("newerFormat"),
        ),
        (
            "no repo",
            trusted("any-gone", &mv()),
            |lab| std::fs::remove_dir_all(lab.repo()).expect("remove"),
            "unavailable",
            Some("repoMissing"),
        ),
        (
            "no git",
            trusted("any-git", &mv()),
            nothing,
            "unavailable",
            Some("gitMissing"),
        ),
    ];
    for (label, lab, change, state, reason) in rows {
        change(&lab);
        let spy = lab.spy();
        let opts = Opts {
            git: (label != "no git").then(|| spy.located()),
            ..Opts::default()
        };
        let w = W::on(with_records(lab), &opts).await;
        let mut a = w.client().await;
        let status = a.ok("getStatus", json!({})).await;
        assert_eq!(status["state"], json!(state), "{label}: {status}");
        let kind = status["reason"]["kind"].as_str();
        assert_eq!(kind, reason, "{label}: {status}");
        let got = answers(label, &w, &mut a, &spy).await;
        assert_eq!(*want.get_or_insert_with(|| got.clone()), got, "{label}");
        if label == "ok" {
            a.ok("history", with_id(project(PA), A4)).await;
            assert!(!spy.started().is_empty(), "the spy sees memory's git");
            let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
            w.outside(&mv(), &new);
            let status = a.ok("getStatus", json!({})).await;
            assert_eq!(status["state"], "held", "{status}");
            assert_eq!(answers("held", &w, &mut a, &spy).await, got);
        }
        w.stop().await;
    }
}

/// T-M4-158: neither waits for memory's start or for a tidy.
#[tokio::test(flavor = "multi_thread")]
async fn t158_while_memory_is_busy() {
    const START: &str = "repo FirstRecorded";
    const GC: &str = "repo ReaderStopped";
    let lab = with_records(fresh("any-starting"));
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    opts.steps.hold(START);
    let w = W::starting(lab, &opts);
    let mut a = w.client().await;
    w.steps.held(START, 1).await;
    let got = answers("starting", &w, &mut a, &spy).await;
    assert_eq!(w.steps.waiting(START), 1);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "starting");
    w.stop().await;

    let lab = with_records(trusted("any-tidy", &mv()));
    let spy = lab.spy();
    let clock = Moved::default();
    let opts = Opts {
        git: Some(spy.located()),
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let mut a = w.client().await;
    a.state("ok").await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    w.write(&mv(), &new, Action::Pin);
    w.steps.hold(GC);
    clock.on(&w.steps, Duration::from_mins(10)).await;
    w.steps.held(GC, 1).await;
    assert_eq!(answers("tidy", &w, &mut a, &spy).await, got);
    assert_eq!(w.steps.waiting(GC), 1);
    w.stop().await;
}
