//! A record that must be on the disk: T-i340-10 (issue 340 FS2, FS4, R3).

use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use svapna_store::layout::tasks_path;
use svapna_store::seams::{Fault, FileStep, Hooked, on_file_steps};
use svapna_store::{StoreError, torn_path};

use super::jsonl::{new_chat, records};
use super::support::{Home, append_raw, json_lines, obj, read_str, write};

const TORN: &str = "{\"v\":1,\"type\":\"to";

fn start(size: usize) -> Map<String, Value> {
    obj(json!({ "type": "start", "text": "x".repeat(size) }))
}

/// Where the append of `start` fails: after so many of its bytes, or at its flush.
#[derive(Clone, Copy, Debug)]
enum At {
    Byte(usize),
    Half,
    ButItsEnd,
    Flush,
}

fn failing(home: &Path, at: At, back_fails: bool) -> Hooked {
    let fault = |written| {
        Some(Fault {
            written,
            error: io::Error::other("planted"),
        })
    };
    on_file_steps(
        home,
        Box::new(move |_, step| match (step, at) {
            (FileStep::Write(_), At::Byte(n)) => fault(n),
            (FileStep::Write(b), At::Half) => fault(b.len() / 2),
            (FileStep::Write(b), At::ButItsEnd) => fault(b.len() - 1),
            (FileStep::Flush, At::Flush) => fault(0),
            (FileStep::TakeBack, _) if back_fails => fault(0),
            _ => None,
        }),
    )
}

/// T-i340-10: with no hook, a flushed append and both plain flushes work on real files, there or not.
#[test]
fn i340_10_on_a_real_file() {
    let mut home = Home::new("i340r");
    let id = new_chat(&mut home);
    home.store.flush_tasks(&id).expect("no file to flush");
    home.store
        .append_task_flushed(&id, &start(100))
        .expect("new file");
    home.store
        .append_task_flushed(&id, &start(200_000))
        .expect("longer");
    home.store
        .append_task(&id, &start(1))
        .expect("a plain one after it");
    home.store.flush_tasks(&id).expect("flush");
    home.store.append_message(&id, &start(1)).expect("message");
    home.store.flush_messages(&id).expect("messages");
    assert_eq!(json_lines(&tasks_path(home.root(), &id)).len(), 3);
}

/// T-i340-10: a flushed append reports each step after it is done, and a plain one flushes nothing.
#[test]
fn i340_10_the_steps() {
    let mut home = Home::new("i340s");
    let id = new_chat(&mut home);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (list, file) = (seen.clone(), tasks_path(home.root(), &id));
    let hook = on_file_steps(
        home.root(),
        Box::new(move |path, step| {
            assert_eq!(path, file);
            let size = std::fs::metadata(path).expect("file").len();
            let name = match step {
                FileStep::Write(_) => "write",
                FileStep::Written(_) => "written",
                FileStep::Flush => "flush",
                FileStep::Flushed => "flushed",
                FileStep::TakeBack | FileStep::TakenBack => "back",
            };
            list.lock().expect("seen").push((name, size > 0));
            None
        }),
    );
    home.store
        .append_task_flushed(&id, &start(1))
        .expect("flushed");
    home.store.append_task(&id, &start(1)).expect("plain");
    drop(hook);
    let want = [
        ("write", false),
        ("written", true),
        ("flush", true),
        ("flushed", true),
        ("write", true),
        ("written", true),
    ];
    assert_eq!(*seen.lock().expect("seen"), want);
}

/// T-i340-10: a failed line leaves every earlier byte alone and is gone, or the error says it is still there; either way the next record is whole.
#[test]
fn i340_10_a_failed_line() {
    let whole = records(3);
    let unended = whole.trim_end().to_owned();
    let befores = [
        ("three", whole.clone(), whole.clone()),
        ("torn", format!("{whole}{TORN}"), whole),
        ("no line end", unended.clone(), unended),
        ("empty", String::new(), String::new()),
        ("no file", String::new(), String::new()),
    ];
    let mut n = 0;
    for (state, before, good) in &befores {
        for at in [At::Byte(0), At::Byte(1), At::Half, At::ButItsEnd, At::Flush] {
            for (size, back_fails) in [(100, false), (200_000, false), (100, true)] {
                n += 1;
                let what = format!("{state}, {at:?}, {size}, {back_fails}");
                let mut home = Home::new(&format!("i340f{n}"));
                let id = new_chat(&mut home);
                let file = tasks_path(home.root(), &id);
                if *state != "no file" {
                    write(&file, before);
                }
                let hook = failing(home.root(), at, back_fails);
                let e = home.store.append_task_flushed(&id, &start(size));
                drop(hook);
                let e = e.expect_err(&what);
                let left = matches!(e, StoreError::LeftBehind { .. });
                assert_eq!(left, back_fails, "{what}: {e:?}");
                let text = read_str(&file);
                assert!(text.starts_with(good.as_str()), "{what}: earlier records");
                if !back_fails {
                    assert_eq!(&text, good, "{what}: taken back");
                }
                if *state == "torn" {
                    let torn = read_str(&torn_path(&file));
                    assert!(torn.contains(TORN), "{what}: {torn}");
                }
                let next = obj(json!({ "type": "next" }));
                home.store.append_task(&id, &next).expect("the next one");
                let lines = json_lines(&file);
                assert_eq!(lines.last().expect("a line")["type"], "next", "{what}");
                let stays = back_fails && matches!(at, At::ButItsEnd | At::Flush);
                let earlier = good.lines().count();
                assert_eq!(lines.len(), earlier + usize::from(stays) + 1, "{what}");
                let read = home.store.read_tasks(&id).expect("read");
                assert_eq!(read.len(), lines.len(), "{what}");
            }
        }
    }
}

/// T-i340-10: a file whose flush fails keeps its records and says so.
#[test]
fn i340_10_a_failed_plain_flush() {
    let mut home = Home::new("i340p");
    let id = new_chat(&mut home);
    let file = tasks_path(home.root(), &id);
    append_raw(&file, records(2));
    let hook = failing(home.root(), At::Flush, false);
    home.store.flush_tasks(&id).expect_err("a failed flush");
    drop(hook);
    assert_eq!(read_str(&file), records(2));
}
