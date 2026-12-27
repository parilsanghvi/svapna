//! A delete with the user's choice that fails, that was cut off, or that is of a chat that never held anything (V2.5 D10a CD2): T-D10a-83 to 85, the store's half.

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_protocol::{WorkspaceKind, WorkspaceState};
use svapna_store::layout::{chat_dir, deleted_path, messages_path, meta_path};
use svapna_store::{ChatId, Purge, StoreError, WorkspaceRecord};

use super::jsonl::{PROJECT, new_chat};
use super::support::{Home, SHARE_READ, json_file, names, obj, snapshot, write};

type Make = fn(&Home, &ChatId);

fn ticks(memory: &str) -> Purge {
    Purge {
        memories: vec![memory.to_owned()],
        items: vec!["w0000001".to_owned()],
    }
}

fn say(home: &Home, id: &ChatId) {
    let said = obj(json!({ "type": "note", "n": 1 }));
    home.store.append_message(id, &said).expect("a message");
}

fn work(home: &Home, id: &ChatId) {
    let task = obj(json!({ "taskId": "t1" }));
    home.store.append_task(id, &task).expect("a task");
}

/// A chat with a message, a task, a log and the record of a private copy.
fn used(home: &mut Home) -> (ChatId, PathBuf) {
    let id = new_chat(home);
    say(home, &id);
    work(home, &id);
    let log = obj(json!({ "event": "e" }));
    home.store.append_log(&id, &log).expect("a log");
    let (kind, state) = (WorkspaceKind::Clone, WorkspaceState::Ready);
    let copy = WorkspaceRecord::new(kind, state, "2026-12-26T02:30:00Z".to_owned());
    let written = home.store.write_workspace(&id, &copy);
    written.expect("the copy's record");
    home.reopen();
    home.store.load_chat(&id).expect("it loads");
    let dir = chat_dir(home.root(), &id);
    (id, dir)
}

/// Keeps these files from being removed until dropped.
fn hold(dir: &Path, files: &[&str]) -> Vec<File> {
    let mut open = std::fs::OpenOptions::new();
    open.read(true).share_mode(SHARE_READ);
    let held = files.iter().map(|file| open.open(dir.join(file)));
    held.map(|file| file.expect("hold the file")).collect()
}

/// What a delete that fails says is left.
#[track_caller]
fn left_by(done: Result<(), StoreError>) -> Vec<String> {
    let Err(StoreError::DeleteIncomplete { remaining, .. }) = done else {
        panic!("{done:?}");
    };
    let names = remaining.iter().map(|path| path.file_name());
    let names = names.map(|name| name.expect("a name").to_string_lossy().into_owned());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

/// T-D10a-83 a: not one file could be removed, so the chat is as it was, and a new choice is the only one.
#[test]
fn t83_nothing_was_removed() {
    let mut home = Home::new("d83a");
    let (id, dir) = used(&mut home);
    let before = snapshot(&dir);
    let held = hold(&dir, &["log.jsonl", "messages.jsonl"]);
    let left = left_by(home.store.delete_chat_with(&id, Some(ticks("mraa0001"))));
    assert_eq!(
        left,
        ["log.jsonl", "messages.jsonl", "meta.json", "workspace.json"]
    );
    drop(held);
    assert_eq!(snapshot(&dir), before);
    for at in ["at once", "after a start"] {
        assert!(!home.store.is_being_deleted(&id), "{at}");
        let origin = home.store.chat_origin(&id).expect(at).expect(at);
        assert!(!origin.deleted, "{at}: dreams read it");
        let loaded = home.store.load_chat(&id).expect(at);
        assert_eq!(loaded.messages.len(), 1, "{at}");
        home.reopen();
    }
    let none = Purge::default();
    let done = home.store.delete_chat_with(&id, Some(none.clone()));
    done.expect("a new delete");
    assert_eq!(home.store.purge_of(&id), Some(none));
    assert_eq!(names(&dir), ["deleted.json", "tasks.jsonl"]);
}

/// T-D10a-83 d: the delete of an unused chat carries no choice, and takes its record back all the same when nothing was removed.
#[test]
fn t83_an_unused_chat_that_stays() {
    let mut home = Home::new("d83d");
    let (id, dir) = used(&mut home);
    let before = snapshot(&dir);
    let held = hold(&dir, &["log.jsonl", "messages.jsonl"]);
    let left = left_by(home.store.delete_unused_chat(&id));
    assert_eq!(left.len(), 4, "{left:?}");
    drop(held);
    assert_eq!(snapshot(&dir), before);
    assert!(!home.store.is_being_deleted(&id));
    let origin = home.store.chat_origin(&id).expect("read").expect("a chat");
    assert!(!origin.deleted, "dreams read it");
}

/// T-D10a-83 b: some files are gone, so the record stays without the choice, also after a second failure that removes nothing.
#[test]
fn t83_some_files_were_removed() {
    let mut home = Home::new("d83b");
    let (id, dir) = used(&mut home);
    let shape = json!({ "messages": 1, "spans": 1, "tasks": ["t1"] });
    let held = hold(&dir, &["log.jsonl"]);
    for at in ["first", "second"] {
        let left = left_by(home.store.delete_chat_with(&id, Some(ticks("mraa0001"))));
        assert_eq!(left, ["log.jsonl", "meta.json", "workspace.json"], "{at}");
        let record = json_file(&deleted_path(home.root(), &id));
        assert!(record.get("purge").is_none(), "{at}: {record}");
        assert_eq!(record["shape"], shape, "{at}: {record}");
        home.reopen();
        assert_eq!(home.store.purge_of(&id), None, "{at}");
        let listed = home.store.list_chats().expect("list");
        assert_eq!(listed, std::slice::from_ref(&id), "{at}");
        let deleted = home.store.deleted_chats().expect("deleted");
        assert!(deleted.is_empty(), "{at}: {deleted:?}");
    }
    drop(held);
    let other = ticks("mrbb0001");
    let done = home.store.delete_chat_with(&id, Some(other.clone()));
    done.expect("a new delete");
    assert_eq!(home.store.purge_of(&id), Some(other));
    let record = json_file(&deleted_path(home.root(), &id));
    assert_eq!(record["shape"], shape, "what it held at first");
    assert_eq!(names(&dir), ["deleted.json", "tasks.jsonl"]);
}

/// T-D10a-83 c: files are gone since an earlier delete whose record can't be read, so a failure doesn't make the chat look whole.
#[test]
fn t83_a_record_that_cant_be_read() {
    let mut home = Home::new("d83c");
    let (id, dir) = used(&mut home);
    let _held = hold(&dir, &["log.jsonl"]);
    left_by(home.store.delete_chat_with(&id, Some(ticks("mraa0001"))));
    write(&deleted_path(home.root(), &id), "{broken");
    left_by(home.store.delete_chat_with(&id, Some(ticks("mraa0001"))));
    assert!(!dir.join("messages.jsonl").exists());
    assert!(home.store.is_being_deleted(&id), "its messages are gone");
    assert_eq!(home.store.purge_of(&id), None);
}

/// T-D10a-84: a delete that was cut off keeps its choice when the start can't finish it, and the start after it does.
#[test]
fn t84_a_cut_off_delete_keeps_its_choice() {
    for files in [&["log.jsonl"][..], &["log.jsonl", "messages.jsonl"]] {
        let mut home = Home::new("d84");
        let (id, dir) = used(&mut home);
        let choice = ticks("mraa0001");
        let shape = json!({ "messages": 1, "spans": 1, "tasks": ["t1"] });
        let record = json!({
            "v": 1, "deletedAt": "2026-12-26T02:30:00.000Z", "projectId": PROJECT,
            "shape": shape, "purge": choice,
        });
        write(&deleted_path(home.root(), &id), record.to_string());
        let held = hold(&dir, files);
        for start in 1..=2 {
            home.reopen();
            left_by(home.store.delete_chat(&id));
            let kept = home.store.purge_of(&id);
            assert_eq!(kept.as_ref(), Some(&choice), "{files:?}: start {start}");
        }
        drop(held);
        home.reopen();
        home.store.delete_chat(&id).expect("the next start");
        assert_eq!(home.store.purge_of(&id), Some(choice), "{files:?}");
        let record = json_file(&deleted_path(home.root(), &id));
        assert_eq!(record["shape"], shape, "{files:?}");
        assert_eq!(names(&dir), ["deleted.json", "tasks.jsonl"], "{files:?}");
    }
}

/// T-D10a-85 a to f, h and i: only a chat that never held anything, with nothing ticked and no dream files set aside, leaves nothing.
#[test]
fn t85_what_is_left_of_a_chat() {
    let none = Purge::default();
    let rows: [(&str, Make, Purge, &[&str]); 8] = [
        ("nothing", |_, _| {}, none.clone(), &[]),
        (
            "nothing, and a tick",
            |_, _| {},
            ticks("mraa0001"),
            &["deleted.json"],
        ),
        ("a message", say, none.clone(), &["deleted.json"]),
        (
            "a task",
            work,
            none.clone(),
            &["deleted.json", "tasks.jsonl"],
        ),
        (
            "messages that can't be opened",
            |home, id| {
                let file = messages_path(home.root(), id);
                let _ = std::fs::remove_file(&file);
                std::fs::create_dir(&file).expect("a folder in its place");
            },
            none.clone(),
            &["deleted.json"],
        ),
        (
            "a cut-off delete that didn't know how much it held",
            |home, id| {
                let choice = json!({ "memories": [], "items": [] });
                let at = "2026-12-26T02:30:00.000Z";
                let record = json!({ "v": 1, "deletedAt": at, "purge": choice });
                write(&deleted_path(home.root(), id), record.to_string());
            },
            none.clone(),
            &["deleted.json"],
        ),
        (
            "messages that are missing",
            |home, id| {
                let _ = std::fs::remove_file(messages_path(home.root(), id));
                let file = meta_path(home.root(), id);
                let mut meta = json_file(&file);
                assert_eq!(meta["lastSeq"], 0, "{meta}");
                meta["lastSeq"] = json!(3);
                write(&file, meta.to_string());
            },
            none.clone(),
            &["deleted.json"],
        ),
        (
            "nothing, beside dream files that were set aside",
            |home, _| {
                let aside = home.root().join("dreams.broken-20261224T023000Z");
                std::fs::create_dir(aside).expect("a folder");
            },
            none,
            &["deleted.json"],
        ),
    ];
    for (what, make, choice, want) in rows {
        let mut home = Home::new("d85");
        let id = new_chat(&mut home);
        make(&home, &id);
        home.reopen();
        let done = home.store.delete_chat_with(&id, Some(choice.clone()));
        done.expect(what);
        let dir = chat_dir(home.root(), &id);
        assert_eq!(names(&dir), want, "{what}");
        assert_eq!(dir.exists(), !want.is_empty(), "{what}");
        let waits = (!want.is_empty()).then_some(choice);
        assert_eq!(home.store.purge_of(&id), waits, "{what}");
        let deleted = home.store.deleted_chats().expect(what);
        assert_eq!(deleted.len(), usize::from(!want.is_empty()), "{what}");
    }
}

/// T-D10a-85 g: a chat of which every line is damaged did hold something, so its cleaning waits.
#[test]
fn t85_every_line_is_damaged() {
    let mut home = Home::new("d85g");
    let id = new_chat(&mut home);
    write(&messages_path(home.root(), &id), "{broken\n{broken\n");
    home.reopen();
    let none = Purge::default();
    let done = home.store.delete_chat_with(&id, Some(none.clone()));
    done.expect("delete");
    assert_eq!(names(&chat_dir(home.root(), &id)), ["deleted.json"]);
    assert_eq!(home.store.purge_of(&id), Some(none));
}
