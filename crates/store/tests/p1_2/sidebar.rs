//! The sidebar's meta fields, `title` and `lastActivityAt` (P1.6 sidebar T1, T2): T-P1.2-124 to 132.

use serde_json::{Map, Value, json};
use svapna_store::layout::{messages_path, meta_path};
use svapna_store::{ChatId, USER_MESSAGE_TYPE};

use super::jsonl::new_chat;
use super::support::{Home, at, is_rfc3339_utc, json_file, obj, write};

fn user(spans: &[&str]) -> Map<String, Value> {
    let spans: Vec<Value> = spans
        .iter()
        .map(|t| json!({ "text": t, "origin": "typed" }))
        .collect();
    obj(json!({ "type": USER_MESSAGE_TYPE, "spans": spans }))
}

fn assistant() -> Map<String, Value> {
    obj(json!({ "type": "note", "text": "an answer" }))
}

fn disk_meta(home: &Home, id: &ChatId) -> Value {
    json_file(&meta_path(home.root(), id))
}

fn title_for(label: &str, spans: &[&str]) -> Option<String> {
    let mut home = Home::new(label);
    let id = new_chat(&mut home);
    home.store
        .append_message(&id, &user(spans))
        .expect("append");
    home.reopen();
    home.store.load_chat(&id).expect("load").meta.title
}

fn same_instant(a: &str, b: &str) -> bool {
    at(a) == at(b)
}

/// T-P1.2-124: no title before the first user message; then its spans joined; a later user message keeps it.
#[test]
fn t124_title_from_first_user_message() {
    let mut home = Home::new("t124");
    let id = new_chat(&mut home);
    assert_eq!(home.store.chat_meta(&id).expect("meta").title, None);
    assert!(
        disk_meta(&home, &id).get("title").is_none(),
        "absent, not empty"
    );
    home.store
        .append_message(&id, &assistant())
        .expect("assistant");
    assert_eq!(home.store.chat_meta(&id).expect("meta").title, None);
    assert!(disk_meta(&home, &id).get("title").is_none());
    home.store
        .append_message(&id, &user(&["fix ", "the bug"]))
        .expect("user");
    assert_eq!(
        home.store.chat_meta(&id).expect("meta").title.as_deref(),
        Some("fix the bug")
    );
    assert_eq!(disk_meta(&home, &id)["title"], json!("fix the bug"));
    home.store
        .append_message(&id, &user(&["other"]))
        .expect("second");
    assert_eq!(disk_meta(&home, &id)["title"], json!("fix the bug"));
    home.reopen();
    assert_eq!(
        home.store
            .load_chat(&id)
            .expect("load")
            .meta
            .title
            .as_deref(),
        Some("fix the bug")
    );
}

/// T-P1.2-125: `append_message_quiet` sets the title too, kept across a reload.
#[test]
fn t125_quiet_path_sets_title() {
    let mut home = Home::new("t125");
    let id = new_chat(&mut home);
    home.store
        .append_message_quiet(&id, &user(&["quiet start"]))
        .expect("quiet");
    assert_eq!(
        home.store.chat_meta(&id).expect("meta").title.as_deref(),
        Some("quiet start")
    );
    home.store.flush_meta(&id).expect("flush");
    assert_eq!(disk_meta(&home, &id)["title"], json!("quiet start"));
    home.reopen();
    assert_eq!(
        home.store
            .load_chat(&id)
            .expect("load")
            .meta
            .title
            .as_deref(),
        Some("quiet start")
    );
}

/// T-P1.2-126: control and bidi characters dropped, whitespace runs one space, ends trimmed.
#[test]
fn t126_title_cleaning() {
    let cases: [(&[&str], &str); 5] = [
        (&["a\u{0007}b\u{0000}c"], "abc"),
        (&["x\u{202E}y\u{2066}z\u{2069}\u{200E}w\u{061C}!"], "xyzw!"),
        (&["one  \t two\r\n\nthree"], "one two three"),
        (&["  padded  "], "padded"),
        (&["a\n", "\nb"], "a b"),
    ];
    for (i, (spans, want)) in cases.iter().enumerate() {
        assert_eq!(
            title_for(&format!("t126{i}"), spans).as_deref(),
            Some(*want),
            "{spans:?}"
        );
    }
}

/// T-P1.2-127: cut at 80 characters, never inside a character, after cleaning.
#[test]
fn t127_title_cut_at_80() {
    let a79 = "a".repeat(79);
    let a80 = "b".repeat(80);
    let a81 = format!("{}z", "c".repeat(80));
    let e = "é".repeat(100);
    let smile = "😀".repeat(100);
    let spaced = format!("{}{}{}", "d".repeat(10), " ".repeat(60), "f".repeat(90));
    assert_eq!(title_for("t127a", &[&a79]), Some(a79.clone()));
    assert_eq!(title_for("t127b", &[&a80]), Some(a80.clone()));
    assert_eq!(title_for("t127c", &[&a81]), Some("c".repeat(80)));
    assert_eq!(title_for("t127d", &[&e]), Some("é".repeat(80)));
    assert_eq!(title_for("t127e", &[&smile]), Some("😀".repeat(80)));
    assert_eq!(
        title_for("t127f", &[&spaced]),
        Some(format!("{} {}", "d".repeat(10), "f".repeat(69)))
    );
}

/// T-P1.2-128: a meta without `title` (an older daemon's rewrite) gets the first user message's title on load.
#[test]
fn t128_title_backfilled_on_load() {
    let mut home = Home::new("t128");
    let id = new_chat(&mut home);
    home.store.append_message(&id, &assistant()).expect("a");
    home.store
        .append_message(&id, &user(&["first\tone"]))
        .expect("u1");
    home.store
        .append_message(&id, &user(&["second"]))
        .expect("u2");
    let file = meta_path(home.root(), &id);
    let mut raw = json_file(&file);
    raw.as_object_mut().expect("o").remove("title");
    write(&file, serde_json::to_vec_pretty(&raw).expect("json"));
    home.reopen();
    assert_eq!(
        home.store
            .load_chat(&id)
            .expect("load")
            .meta
            .title
            .as_deref(),
        Some("first one")
    );
    home.store.append_message(&id, &assistant()).expect("a2");
    assert_eq!(disk_meta(&home, &id)["title"], json!("first one"));
    let bare = new_chat(&mut home);
    home.store.append_message(&bare, &assistant()).expect("a");
    home.reopen();
    assert_eq!(home.store.load_chat(&bare).expect("load").meta.title, None);
}

/// T-P1.2-129: every normal append, loud or quiet, sets `lastActivityAt` to the store's clock.
#[test]
fn t129_last_activity_on_appends() {
    let mut home = Home::new("t129");
    let id = new_chat(&mut home);
    let steps: [(&str, bool, Map<String, Value>); 3] = [
        ("2026-11-29T11:00:00Z", false, assistant()),
        ("2026-11-29T12:00:00Z", false, user(&["hi"])),
        ("2026-11-29T13:00:00Z", true, assistant()),
    ];
    for (when, quiet, body) in steps {
        home.clock.set(when);
        if quiet {
            home.store.append_message_quiet(&id, &body).expect("quiet");
            home.store.flush_meta(&id).expect("flush");
        } else {
            home.store.append_message(&id, &body).expect("append");
        }
        let held = home
            .store
            .chat_meta(&id)
            .expect("meta")
            .last_activity_at
            .expect("set");
        assert!(is_rfc3339_utc(&held) && held.ends_with('Z'), "{held}");
        assert!(same_instant(&held, when), "{held} vs {when}");
        let disk = disk_meta(&home, &id)["lastActivityAt"]
            .as_str()
            .expect("on disk")
            .to_owned();
        assert!(same_instant(&disk, when), "{disk} vs {when}");
    }
}

/// T-P1.2-130: `append_repair_quiet` stores the record but does not move `lastActivityAt`.
#[test]
fn t130_repair_is_not_activity() {
    let mut home = Home::new("t130");
    let id = new_chat(&mut home);
    home.clock.set("2026-11-29T11:00:00Z");
    home.store.append_message(&id, &user(&["go"])).expect("u");
    home.clock.set("2026-11-29T15:00:00Z");
    let stored = home
        .store
        .append_repair_quiet(&id, &assistant())
        .expect("repair");
    assert_eq!(stored.seq, 2);
    assert_eq!(stored.stored_at.as_deref(), Some("2026-11-29T15:00:00Z"));
    home.store
        .append_repair_quiet(&id, &assistant())
        .expect("repair 2");
    home.store.flush_meta(&id).expect("flush");
    let meta = home.store.chat_meta(&id).expect("meta");
    assert_eq!(meta.last_seq, 3);
    assert!(same_instant(
        meta.last_activity_at.as_deref().expect("set"),
        "2026-11-29T11:00:00Z"
    ));
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load");
    assert_eq!(loaded.meta.last_seq, 3);
    assert_eq!(loaded.messages.len(), 3);
    assert!(same_instant(
        loaded.meta.last_activity_at.as_deref().expect("set"),
        "2026-11-29T11:00:00Z"
    ));
}

/// T-P1.2-131: a meta without `lastActivityAt` falls back to the transcript's last write time, then `createdAt`.
#[test]
fn t131_last_activity_fallback() {
    let mut home = Home::new("t131");
    let id = new_chat(&mut home);
    home.store.append_message(&id, &user(&["old"])).expect("u");
    let bare = new_chat(&mut home);
    for chat in [&id, &bare] {
        let file = meta_path(home.root(), chat);
        let mut raw = json_file(&file);
        raw.as_object_mut().expect("o").remove("lastActivityAt");
        write(&file, serde_json::to_vec_pretty(&raw).expect("json"));
    }
    let written = at("2026-10-01T08:30:00Z");
    std::fs::OpenOptions::new()
        .write(true)
        .open(messages_path(home.root(), &id))
        .expect("open")
        .set_modified(written)
        .expect("set mtime");
    home.reopen();
    let got = home
        .store
        .load_chat(&id)
        .expect("load")
        .meta
        .last_activity_at
        .expect("fallback");
    assert!(same_instant(&got, "2026-10-01T08:30:00Z"), "{got}");
    assert!(is_rfc3339_utc(&got));
    let bare_meta = home.store.load_chat(&bare).expect("load").meta;
    if let Some(got) = bare_meta.last_activity_at {
        assert!(same_instant(&got, &bare_meta.created_at), "{got}");
    }
}

/// T-P1.2-132: title and last activity written by quiet appends survive a new store and `load_chat`.
#[test]
fn t132_quiet_appends_survive_reload() {
    let mut home = Home::new("t132");
    let id = new_chat(&mut home);
    let times = [
        "2026-11-29T11:00:00Z",
        "2026-11-29T11:05:00Z",
        "2026-11-29T11:09:00Z",
    ];
    for (i, when) in times.iter().enumerate() {
        home.clock.set(when);
        let body = if i == 0 {
            user(&["quiet title"])
        } else {
            assistant()
        };
        home.store.append_message_quiet(&id, &body).expect("quiet");
    }
    let held = home.store.load_chat(&id).expect("load before flush").meta;
    assert_eq!(held.title.as_deref(), Some("quiet title"));
    assert!(same_instant(
        held.last_activity_at.as_deref().expect("set"),
        times[2]
    ));
    home.store.flush_meta(&id).expect("flush");
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load").meta;
    assert_eq!(loaded.title.as_deref(), Some("quiet title"));
    assert!(same_instant(
        loaded.last_activity_at.as_deref().expect("set"),
        times[2]
    ));
    assert_eq!(loaded.last_seq, 3);
}
