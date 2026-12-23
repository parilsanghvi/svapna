//! What a chat delete records, and what a delete that failed part way leaves (T-P1.2-138 to 143; S8, S41, S44).

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_store::layout::{chat_dir, deleted_path, log_path, messages_path, meta_path};
use svapna_store::{ChatId, StoreError};

use super::chats::full_chat;
use super::jsonl::{PROJECT, project};
use super::support::{Home, SHARE_READ, json_file, names, snapshot, write};

type Change = fn(&Path);

const OTHER: &str = "019ad000-0000-7000-8000-000000000002";
const KEPT: [&str; 3] = ["deleted.json", "tasks.jsonl", "tasks.jsonl.torn"];
const BEGAN: &str = "2026-12-01T00:00:00Z";
const LATER: &str = "2026-12-05T00:00:00Z";

fn folder(home: &Home, id: &ChatId) -> PathBuf {
    chat_dir(home.root(), id)
}

/// The recorded delete day and project.
fn recorded(home: &Home, id: &ChatId) -> (String, Value) {
    let file = json_file(&deleted_path(home.root(), id));
    let at = file["deletedAt"].as_str().expect("deletedAt");
    (at[..10].to_owned(), file["projectId"].clone())
}

/// Keeps a file from being deleted until dropped.
fn hold(file: &Path) -> File {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(file)
        .expect("hold the file")
}

fn set(file: &Path, field: &str, to: &Value) {
    let mut value = json_file(file);
    value[field] = to.clone();
    write(file, value.to_string());
}

/// T-P1.2-138: the record is written before the first file goes, so a delete that can't write it removes nothing (S41).
#[test]
fn t138_recorded_first() {
    let mut home = Home::new("t138a");
    let id = full_chat(&mut home);
    let in_the_way = deleted_path(home.root(), &id).join("x");
    write(&in_the_way, "x");
    let before = snapshot(&folder(&home, &id));
    let e = home.store.delete_chat(&id).expect_err("no record");
    assert!(!matches!(e, StoreError::DeleteIncomplete { .. }), "{e:?}");
    assert_eq!(snapshot(&folder(&home, &id)), before);
    assert!(home.store.load_chat(&id).is_ok(), "the chat still works");

    std::fs::remove_dir_all(deleted_path(home.root(), &id)).expect("remove");
    home.store.delete_chat(&id).expect("delete");
    assert_eq!(names(&folder(&home, &id)), KEPT);
}

/// T-P1.2-138: the project is in the record from the start, and the time in the end is when the delete finished (S41).
#[test]
fn t138_the_time_it_finished() {
    let mut home = Home::new("t138b");
    let id = full_chat(&mut home);
    home.clock.set(BEGAN);
    let held = hold(&log_path(home.root(), &id));
    let during = std::thread::scope(|scope| {
        let watch = scope.spawn(|| {
            let record = deleted_path(home.root(), &id);
            let begun = Instant::now();
            while !record.exists() {
                assert!(begun.elapsed() < Duration::from_secs(30), "no record");
                std::thread::sleep(Duration::from_millis(1));
            }
            let during = recorded(&home, &id);
            home.clock.set(LATER);
            drop(held);
            during
        });
        home.store.delete_chat(&id).expect("delete");
        watch.join().expect("the watcher")
    });
    assert_eq!(during, ("2026-12-01".to_owned(), json!(PROJECT)));
    assert_eq!(
        recorded(&home, &id),
        ("2026-12-05".to_owned(), json!(PROJECT))
    );
    assert_eq!(names(&folder(&home, &id)), KEPT);
}

/// T-P1.2-139: a delete that failed part way and is repeated keeps the project it recorded and gets a new time (S41, S8).
#[test]
fn t139_a_repeat_keeps_the_project() {
    let rows: [(&str, Change); 4] = [
        ("as it was left", |_| {}),
        ("meta.json names another", |meta| {
            set(meta, "projectId", &json!(OTHER));
        }),
        ("meta.json can't be read", |meta| write(meta, "{broken")),
        ("meta.json is gone", |meta| {
            let _ = std::fs::remove_file(meta);
        }),
    ];
    for (what, change) in rows {
        let mut home = Home::new("t139");
        let id = full_chat(&mut home);
        home.clock.set(BEGAN);
        let held = hold(&log_path(home.root(), &id));
        let e = home.store.delete_chat(&id).expect_err(what);
        assert!(matches!(e, StoreError::DeleteIncomplete { .. }), "{e:?}");
        assert_eq!(
            recorded(&home, &id),
            ("2026-12-01".to_owned(), json!(PROJECT)),
            "{what}"
        );
        drop(held);

        change(&meta_path(home.root(), &id));
        home.clock.set(LATER);
        home.reopen();
        home.store.delete_chat(&id).expect(what);
        assert_eq!(names(&folder(&home, &id)), KEPT, "{what}");
        assert_eq!(
            recorded(&home, &id),
            ("2026-12-05".to_owned(), json!(PROJECT)),
            "{what}"
        );
        let of = home.store.chat_project(&id).expect(what);
        assert_eq!(of, Some(project()), "{what}");
    }
}

/// T-P1.2-140: `deleted.json` beside a chat's own files changes nothing: it is listed, loads, keeps its project, and is never purged (S41).
#[test]
fn t140_beside_a_live_chat() {
    for (what, gone) in [
        ("every file", None),
        ("no messages.jsonl", Some("messages.jsonl")),
        ("no meta.json", Some("meta.json")),
    ] {
        let mut home = Home::new("t140");
        let id = full_chat(&mut home);
        let dir = folder(&home, &id);
        let record = json!({ "v": 1, "deletedAt": "2026-10-01T00:00:00.000Z", "projectId": OTHER });
        write(&deleted_path(home.root(), &id), record.to_string());
        if let Some(name) = gone {
            std::fs::remove_file(dir.join(name)).expect("remove");
        }
        home.reopen();
        let before = snapshot(&dir);
        assert_eq!(home.store.purge_expired_deleted_chats(), 0, "{what}");
        assert_eq!(snapshot(&dir), before, "{what}");
        assert_eq!(
            home.store.list_chats().expect("list"),
            std::slice::from_ref(&id),
            "{what}"
        );
        if gone.is_none() {
            let loaded = home.store.load_chat(&id).expect(what);
            assert_eq!(loaded.messages.len(), 1, "{what}");
        }
        if gone != Some("meta.json") {
            let of = home.store.chat_project(&id).expect(what);
            assert_eq!(of, Some(project()), "{what}");
        }
    }
}

/// T-P1.2-141: a `meta.json` that is missing or can't be read never blocks a delete, and the record then names no project (S41).
#[test]
fn t141_an_unreadable_meta() {
    let rows: [(&str, Change); 4] = [
        ("missing", |meta| {
            std::fs::remove_file(meta).expect("remove");
        }),
        ("not JSON", |meta| write(meta, "{broken")),
        ("a newer format", |meta| set(meta, "v", &json!(2))),
        ("no project id", |meta| {
            set(meta, "projectId", &json!("not-an-id"));
        }),
    ];
    for (what, change) in rows {
        let mut home = Home::new("t141");
        let id = full_chat(&mut home);
        change(&meta_path(home.root(), &id));
        home.clock.set(BEGAN);
        home.store.delete_chat(&id).expect(what);
        assert_eq!(names(&folder(&home, &id)), KEPT, "{what}");
        let record = json_file(&deleted_path(home.root(), &id));
        let fields: Vec<&String> = record.as_object().expect("an object").keys().collect();
        assert_eq!(fields, ["deletedAt", "v"], "{what}: {record}");
        assert_eq!(home.store.chat_project(&id).expect(what), None, "{what}");
    }
}

/// T-P1.2-142: a `projectId` that is missing or isn't one is read as absent, and the purge runs the same (S44).
#[test]
fn t142_a_bad_project_id() {
    let mut home = Home::new("t142");
    let rows = [
        ("a good one", Some(json!(PROJECT))),
        ("missing", None),
        ("null", Some(Value::Null)),
        ("a number", Some(json!(7))),
        ("a list", Some(json!([PROJECT]))),
        ("an object", Some(json!({ "id": PROJECT }))),
        ("empty", Some(json!(""))),
        ("a path", Some(json!("..\\projects"))),
        ("a name", Some(json!("not-an-id"))),
    ];
    home.clock.set(BEGAN);
    let mut ids = Vec::new();
    for (what, project_id) in &rows {
        let id = full_chat(&mut home);
        home.store.delete_chat(&id).expect(what);
        let file = deleted_path(home.root(), &id);
        let mut record = json_file(&file);
        let fields = record.as_object_mut().expect("an object");
        fields.remove("projectId");
        if let Some(project_id) = project_id {
            fields.insert("projectId".to_owned(), project_id.clone());
        }
        write(&file, record.to_string());
        let want = (*what == "a good one").then(project);
        assert_eq!(home.store.chat_project(&id).expect(what), want, "{what}");
        ids.push((what, id));
    }
    home.clock.set("2026-12-30T00:00:00Z");
    home.reopen();
    assert_eq!(home.store.purge_expired_deleted_chats(), 0, "29 days");
    home.clock.set("2027-01-01T00:00:00Z");
    assert_eq!(home.store.purge_expired_deleted_chats(), rows.len());
    for (what, id) in &ids {
        assert!(!folder(&home, id).exists(), "{what}");
    }
}

/// T-P1.2-143: after a delete that failed part way the same run still lists and loads the chat, and deletes it when asked again (S8).
#[test]
fn t143_again_in_the_same_run() {
    for (what, held, messages) in [
        ("log.jsonl", log_path as fn(&Path, &ChatId) -> PathBuf, 0),
        ("messages.jsonl", messages_path, 1),
    ] {
        let mut home = Home::new("t143");
        let id = full_chat(&mut home);
        let file = held(home.root(), &id);
        let lock = hold(&file);
        for _ in 0..2 {
            let e = home.store.delete_chat(&id).expect_err(what);
            match e {
                StoreError::DeleteIncomplete { remaining, .. } => {
                    assert_eq!(remaining, [file.clone(), meta_path(home.root(), &id)]);
                }
                other => panic!("{what}: {other:?}"),
            }
            let listed = home.store.list_chats().expect("list");
            assert_eq!(listed, std::slice::from_ref(&id), "{what}");
            let loaded = home.store.load_chat(&id).expect(what);
            assert_eq!(loaded.messages.len(), messages, "{what}");
            assert_eq!(loaded.meta.project_id, project(), "{what}");
        }
        drop(lock);
        home.store.delete_chat(&id).expect(what);
        assert_eq!(names(&folder(&home, &id)), KEPT, "{what}");
        let listed = home.store.list_chats().expect("list");
        assert_eq!(listed, [] as [ChatId; 0], "{what}");
        let e = home.store.load_chat(&id).expect_err(what);
        assert!(matches!(e, StoreError::ChatNotFound(_)), "{what}: {e:?}");
    }
}
