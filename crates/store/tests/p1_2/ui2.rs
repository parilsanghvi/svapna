//! `storedAt` on a chat's records (UI-2 TM1): U2-53 to U2-55, U2-57 and U2-58, the store's half; and the end of a delete (UC4): U2-70.

use serde_json::{Map, Value, json};
use svapna_store::layout::{log_path, messages_path, meta_path, tasks_path, workspace_path};
use svapna_store::{Appended, ChatId, StoreError};

use super::jsonl::{new_chat, records};
use super::support::{Home, append_raw, hold, json_lines, names, obj, read_str, write};

fn lines_of(home: &Home, id: &ChatId) -> Vec<String> {
    let text = read_str(&messages_path(home.root(), id));
    text.lines().map(str::to_owned).collect()
}

fn note(n: u64) -> Map<String, Value> {
    obj(json!({ "type": "note", "n": n }))
}

fn delta() -> Map<String, Value> {
    obj(json!({ "type": "textDelta", "text": "a" }))
}

fn stored(seq: u64, at: Option<&str>) -> Appended {
    Appended {
        seq,
        stored_at: at.map(str::to_owned),
    }
}

/// U2-53 (TM1): each record but a `textDelta` has the time it was stored, to the second, after `v` and `seq`; the format stays 1.
#[test]
fn u53_every_record_but_a_delta() {
    let mut home = Home::new("u53");
    let id = new_chat(&mut home);
    let at = |minute: u32| format!("2026-12-23T14:{minute:02}:09Z");
    let bodies = [
        note(1),
        delta(),
        obj(json!({ "type": "toolCall", "name": "list" })),
        delta(),
        obj(json!({ "type": "messageEnded" })),
    ];
    for (n, body) in (1..).zip(&bodies) {
        home.clock.set(&at(n));
        home.store.append_message(&id, body).expect("append");
    }
    let lines = lines_of(&home, &id);
    assert_eq!(lines.len(), bodies.len());
    for ((n, line), body) in (1..).zip(&lines).zip(&bodies) {
        let start = if body["type"] == "textDelta" {
            assert!(!line.contains("storedAt"), "{line}");
            format!("{{\"v\":1,\"seq\":{n},")
        } else {
            format!("{{\"v\":1,\"seq\":{n},\"storedAt\":\"{}\",", at(n))
        };
        let body = serde_json::to_string(body).expect("json");
        assert_eq!(*line, format!("{start}{}", &body[1..]));
    }
}

/// U2-54 (TM1): the store alone sets the time: a caller's own is dropped, one inside the body stays, and each append hands back what its line holds.
#[test]
fn u54_the_store_owns_it() {
    let mut home = Home::new("u54");
    let id = new_chat(&mut home);
    home.clock.set("2026-12-23T14:05:09Z");
    let at = "2026-12-23T14:05:09Z";
    let now = Some(at);
    for (n, own) in (1..).zip([json!("1999-01-01T00:00:00Z"), json!(9), Value::Null]) {
        let mut body = note(n);
        body.insert("storedAt".to_owned(), own.clone());
        body.insert("args".to_owned(), json!({ "storedAt": own }));
        let got = home.store.append_message_quiet(&id, &body).expect("append");
        assert_eq!(got, stored(n, now), "{own}");
        let line = lines_of(&home, &id).pop().expect("a line");
        assert_eq!(line.matches("storedAt").count(), 2, "{line}");
        let line: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(line["storedAt"], at, "{line}");
        assert_eq!(line["args"], json!({ "storedAt": own }), "{line}");
    }

    let mut body = delta();
    body.insert("storedAt".to_owned(), json!("1999-01-01T00:00:00Z"));
    let got = home.store.append_message_quiet(&id, &body).expect("append");
    assert_eq!(got, stored(4, None));
    let line = lines_of(&home, &id).pop().expect("a line");
    assert!(!line.contains("storedAt"), "{line}");

    let got = home.store.append_repair_quiet(&id, &note(5));
    assert_eq!(got.expect("append"), stored(5, now));
    let spans = serde_json::from_value(json!([{ "text": "hi", "origin": "typed" }]));
    let spans: Vec<_> = spans.expect("spans");
    let got = home
        .store
        .record_queued_user_message(&id, "m1", Some("q1"), &spans, &[]);
    assert_eq!(got.expect("append"), stored(6, now));
    home.store.record_user_message(&id, &spans).expect("append");
    let last = lines_of(&home, &id).pop().expect("a line");
    let last: Value = serde_json::from_str(&last).expect("json");
    assert_eq!(last["storedAt"], at);
}

/// U2-55 (TM1): the second is cut, not rounded; a clock that goes back gives an earlier time on a higher `seq`; a year ends right.
#[test]
fn u55_the_clock() {
    let mut home = Home::new("u55");
    let id = new_chat(&mut home);
    let rows = [
        ("2026-12-23T14:05:09.999Z", "2026-12-23T14:05:09Z"),
        ("2026-12-23T13:05:09Z", "2026-12-23T13:05:09Z"),
        ("2026-12-31T23:59:59.999Z", "2026-12-31T23:59:59Z"),
        ("2027-01-01T00:00:00Z", "2027-01-01T00:00:00Z"),
    ];
    for (n, (clock, want)) in (1..).zip(rows) {
        home.clock.set(clock);
        let got = home.store.append_message_quiet(&id, &note(n));
        assert_eq!(got.expect("append"), stored(n, Some(want)));
    }
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load").messages;
    let seqs: Vec<_> = loaded.iter().map(|m| m["seq"].as_u64()).collect();
    assert_eq!(seqs, [Some(1), Some(2), Some(3), Some(4)]);
    let times: Vec<_> = loaded.iter().map(|m| m["storedAt"].as_str()).collect();
    assert_eq!(times, rows.map(|(_, want)| Some(want)));
}

/// U2-57 (TM1, P1.2 R3): an old chat goes on with its lines as they were, and a last line torn inside its time is cut.
#[test]
fn u57_an_old_chat_goes_on() {
    let torn = "{\"v\":1,\"seq\":4,\"storedAt\":\"2026-12-2";
    for tail in ["", torn] {
        let mut home = Home::new("u57");
        let id = new_chat(&mut home);
        let file = messages_path(home.root(), &id);
        let old = records(3);
        write(&file, &old);
        append_raw(&file, tail);
        home.reopen();
        home.clock.set("2026-12-23T14:05:09Z");
        let got = home.store.append_message_quiet(&id, &note(4));
        assert_eq!(
            got.expect("append"),
            stored(4, Some("2026-12-23T14:05:09Z"))
        );
        let body = serde_json::to_string(&note(4)).expect("json");
        let start = "{\"v\":1,\"seq\":4,\"storedAt\":\"2026-12-23T14:05:09Z\",";
        let new = format!("{start}{}\n", &body[1..]);
        assert_eq!(read_str(&file), format!("{old}{new}"), "{tail:?}");
        home.reopen();
        let loaded = home.store.load_chat(&id).expect("load").messages;
        assert_eq!(loaded.len(), 4, "{tail:?}");
        assert!(loaded[..3].iter().all(|m| m.get("storedAt").is_none()));
    }
}

/// U2-58 (TM1): the task and log records and `meta.json` gain nothing.
#[test]
fn u58_only_there() {
    let mut home = Home::new("u58");
    let id = new_chat(&mut home);
    home.store.append_message(&id, &note(1)).expect("append");
    home.store.append_task(&id, &note(2)).expect("task");
    home.store.append_log(&id, &note(3)).expect("log");
    let root = home.root();
    assert_eq!(
        json_lines(&tasks_path(root, &id)),
        [json!({ "v": 1, "type": "note", "n": 2 })]
    );
    assert_eq!(
        json_lines(&log_path(root, &id)),
        [json!({ "v": 1, "type": "note", "n": 3 })]
    );
    let meta = read_str(&svapna_store::layout::meta_path(root, &id));
    assert!(!meta.contains("storedAt"), "{meta}");
}

/// U2-70 (UC4): while one file of a chat can't be removed its `workspace.json` stays too and is named with it, and a repeat delete removes both.
#[test]
fn u70_the_copys_record_goes_last() {
    for held in ["log.jsonl", "meta.json", "workspace.json"] {
        let mut home = Home::new("u70");
        let id = new_chat(&mut home);
        home.store.append_message(&id, &note(1)).expect("append");
        home.store.append_log(&id, &note(1)).expect("log");
        let record = workspace_path(home.root(), &id);
        write(&record, "{}");
        let dir = home.root().join("chats").join(id.as_str());
        let file = dir.join(held);
        let h = hold(&file, 0, std::time::Duration::from_secs(5));
        let e = home.store.delete_chat(&id).expect_err("held");
        let StoreError::DeleteIncomplete { remaining, .. } = e else {
            panic!("{held}: {e:?}");
        };
        assert!(remaining.contains(&file), "{held}: {remaining:?}");
        assert!(remaining.contains(&record), "{held}: {remaining:?}");
        assert!(record.is_file(), "{held}");
        if held == "meta.json" {
            assert!(meta_path(home.root(), &id).is_file());
            assert_eq!(
                home.store.list_chats().expect("list"),
                std::slice::from_ref(&id)
            );
        }
        h.join().expect("the lock");
        home.store.delete_chat(&id).expect("again");
        assert_eq!(names(&dir), ["deleted.json"], "{held}");
    }
}
