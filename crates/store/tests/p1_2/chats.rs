//! Chats (T-P1.2-20 meta part, 21, 34 to 39, 46 (b), 49 to 52, 89 (b), 92 to 98, 102, 103, 106, 120).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::{SpanOrigin, UserMessageSpan};
use svapna_store::layout::{
    deleted_path, log_path, messages_path, meta_path, tasks_path, usage_dir,
};
use svapna_store::{
    ChatId, ChatState, DELETED_TASKS_RETENTION, ProjectId, Provider, StoreError, USER_MESSAGE_TYPE,
    UserMessageError, torn_path, user_message_from_wire,
};

use super::jsonl::{PROJECT, call, new_chat, project, records};
use super::support::{
    Home, SHARE_READ, SHARE_WRITE, hold, is_rfc3339_utc, json_file, json_lines, names, obj, read,
    read_str, snapshot, write,
};

fn span(text: &str, origin: SpanOrigin) -> UserMessageSpan {
    UserMessageSpan {
        text: text.to_owned(),
        origin,
    }
}

fn note(n: u64) -> serde_json::Map<String, Value> {
    obj(json!({ "type": "note", "n": n }))
}

/// T-P1.2-34: mixed typed and pasted spans are stored exactly as sent, with `author: user`, as one line (A5, R7).
#[test]
fn t34_spans_stored_exactly() {
    let mut home = Home::new("t34");
    let id = new_chat(&mut home);
    let spans = vec![
        span("fix this: ", SpanOrigin::Typed),
        span("line1\r\nline2\n\ttab", SpanOrigin::Pasted),
        span(" and ", SpanOrigin::Typed),
        span("again", SpanOrigin::Typed),
        span(
            "quotes \" backslash \\ emoji 🙂 RTL مرحبا combining e\u{301}",
            SpanOrigin::Pasted,
        ),
        span("{\"looks\":\"like json\"}\n", SpanOrigin::Pasted),
    ];
    let seq = home.store.record_user_message(&id, &spans).expect("record");
    assert_eq!(seq, 1);
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load");
    let rec = &loaded.messages[0];
    assert_eq!(rec["author"], json!("user"));
    assert_eq!(rec["type"], json!(USER_MESSAGE_TYPE));
    let stored: Vec<UserMessageSpan> = serde_json::from_value(rec["spans"].clone()).expect("spans");
    assert_eq!(stored, spans, "spans not stored exactly as sent");
    let raw = read_str(&messages_path(home.root(), &id));
    assert_eq!(raw.matches('\n').count(), 1, "the record is not one line");
}

/// T-P1.2-35: a client cannot set the author; unknown fields are ignored (R7, S23, P1.1 K11).
#[test]
fn t35_client_cannot_set_author() {
    let mut home = Home::new("t35");
    let id = new_chat(&mut home);
    let wire = json!([
        { "text": "hi", "origin": "typed", "author": "assistant", "x": 1 },
        { "text": "pasted", "origin": "pasted" }
    ]);
    let spans = user_message_from_wire(&wire).expect("unknown fields are ignored");
    home.store.record_user_message(&id, &spans).expect("record");
    let rec = &home.store.load_chat(&id).expect("load").messages[0];
    assert_eq!(rec["author"], json!("user"));
    assert!(
        !rec["spans"].to_string().contains("assistant"),
        "a client field leaked into the record: {rec:?}"
    );
    // The wire span type has no `author` field.
    let one = serde_json::to_value(span("a", SpanOrigin::Typed)).expect("json");
    assert_eq!(
        one.as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["origin".to_owned(), "text".to_owned()])
    );
}

/// T-P1.2-36 and T-P1.2-39: empty span lists and empty-text spans are rejected, with no change and no seq used (R7, S23, S9).
#[test]
fn t36_t39_empty_spans_rejected() {
    let mut home = Home::new("t36");
    let id = new_chat(&mut home);
    let file = messages_path(home.root(), &id);
    let e = home.store.record_user_message(&id, &[]).expect_err("empty");
    assert!(
        matches!(e, StoreError::InvalidUserMessage(UserMessageError::NoSpans)),
        "{e:?}"
    );
    for bad in [
        vec![span("", SpanOrigin::Typed), span("x", SpanOrigin::Pasted)],
        vec![span("", SpanOrigin::Typed)],
    ] {
        let e = home
            .store
            .record_user_message(&id, &bad)
            .expect_err("empty text");
        assert!(
            matches!(
                e,
                StoreError::InvalidUserMessage(UserMessageError::EmptyText { .. })
            ),
            "{e:?}"
        );
    }
    assert_eq!(
        user_message_from_wire(&json!([])),
        Err(UserMessageError::NoSpans)
    );
    assert!(
        !file.exists() || read(&file).is_empty(),
        "something was written"
    );
    // A whitespace-only span is not empty and is stored exactly.
    let seq = home
        .store
        .record_user_message(&id, &[span(" ", SpanOrigin::Typed)])
        .expect("whitespace span");
    assert_eq!(seq, 1, "a rejected message used a seq");
}

/// T-P1.2-37: an unknown or missing origin rejects the whole message (R7).
#[test]
fn t37_unknown_origin_rejected() {
    for origin in [json!("Typed"), json!("auto"), json!(""), Value::Null] {
        let wire = json!([{ "text": "ok", "origin": "typed" }, { "text": "x", "origin": origin }]);
        assert_eq!(
            user_message_from_wire(&wire),
            Err(UserMessageError::UnknownOrigin { index: 1 }),
            "origin {origin}"
        );
    }
    let missing = json!([{ "text": "x" }]);
    assert!(user_message_from_wire(&missing).is_err());
    assert!(user_message_from_wire(&json!({ "text": "x" })).is_err());
}

/// T-P1.2-38: a 2 MiB pasted span round-trips byte-identical (R7, R2).
#[test]
fn t38_large_pasted_span() {
    let mut home = Home::new("t38");
    let id = new_chat(&mut home);
    let text: String = "日本語 text 🙂 \u{301}\n".repeat(2 * 1024 * 1024 / 24);
    let spans = [span(&text, SpanOrigin::Pasted)];
    home.store.record_user_message(&id, &spans).expect("record");
    home.reopen();
    let rec = &home.store.load_chat(&id).expect("load").messages[0];
    assert_eq!(rec["spans"][0]["text"].as_str(), Some(text.as_str()));
}

/// A chat with records in every file, `.torn` files, a stale temp file and two meter rows.
pub fn full_chat(home: &mut Home) -> ChatId {
    let id = new_chat(home);
    home.store.append_message(&id, &note(1)).expect("msg");
    home.store
        .append_task(&id, &obj(json!({ "task": "t1" })))
        .expect("task");
    home.store
        .append_log(&id, &obj(json!({ "event": "e" })))
        .expect("log");
    for f in [
        messages_path(home.root(), &id),
        log_path(home.root(), &id),
        tasks_path(home.root(), &id),
    ] {
        write(&torn_path(&f), "torn at 2026-11-29T00:00:00.000Z\nold\n");
    }
    write(
        &home
            .root()
            .join(format!("chats\\{id}\\meta.json.tmp.1.0011223344556677")),
        "half",
    );
    for _ in 0..2 {
        let mut c = call(Provider::Gemini, "wake", Some(10), Some(2));
        c.chat_id = Some(id.clone());
        home.store.record_model_call(&c).expect("meter");
    }
    id
}

/// T-P1.2-49: a delete keeps only the task records, adds `deleted.json`, and leaves the meter alone (A8, R3-3, S4, S41, S43, D3).
#[test]
fn t49_delete_keeps_task_records() {
    let mut home = Home::new("t49");
    let id = full_chat(&mut home);
    let dir = home.root().join("chats").join(id.as_str());
    let tasks = read(&dir.join("tasks.jsonl"));
    let tasks_torn = read(&dir.join("tasks.jsonl.torn"));
    let usage = snapshot(&usage_dir(home.root()));
    home.clock.set("2026-11-30T08:00:00Z");
    home.store.delete_chat(&id).expect("delete");
    assert_eq!(
        names(&dir),
        vec!["deleted.json", "tasks.jsonl", "tasks.jsonl.torn"]
    );
    assert_eq!(read(&dir.join("tasks.jsonl")), tasks);
    assert_eq!(read(&dir.join("tasks.jsonl.torn")), tasks_torn);
    let deleted = json_file(&deleted_path(home.root(), &id));
    let at = deleted["deletedAt"].as_str().expect("deletedAt");
    assert!(is_rfc3339_utc(at), "{at}");
    assert!(at.starts_with("2026-11-30T08:00:00"), "{at}");
    assert_eq!(
        deleted,
        json!({
            "v": 1, "deletedAt": at, "projectId": PROJECT,
            "shape": { "messages": 1, "spans": 1, "tasks": [] },
        })
    );
    assert_eq!(snapshot(&usage_dir(home.root())), usage, "meter changed");
}

/// A chat's shape is what its readable lines say; a message that can't be read may have had any number of spans (V2.5 D10a CD1).
#[test]
fn t49_the_shape_of_a_damaged_chat() {
    for (file, spans) in [("tasks.jsonl", 2), ("messages.jsonl", 1_000)] {
        let mut home = Home::new("t49d");
        let id = new_chat(&mut home);
        for _ in 0..3 {
            let said = ["one", "two"].map(|text| span(text, SpanOrigin::Typed));
            let stored = home.store.record_user_message(&id, &said);
            stored.expect("the message");
        }
        for task in ["t1", "t2", "t3"] {
            let task = obj(json!({ "taskId": task }));
            home.store.append_task(&id, &task).expect("the task");
        }
        let shape = home.store.shape_of(&id).expect("its shape");
        assert_eq!((shape.messages, shape.spans), (3, 2), "the control");
        assert_eq!(shape.tasks, ["t1", "t2", "t3"], "the control");
        let path = home.root().join("chats").join(id.as_str()).join(file);
        let text = String::from_utf8(read(&path)).expect("text");
        let mut lines: Vec<&str> = text.lines().collect();
        lines[1] = &lines[1][..lines[1].len() / 2];
        write(&path, (lines.join("\n") + "\n").as_bytes());
        home.reopen();
        let shape = home.store.shape_of(&id).expect("its shape");
        assert_eq!((shape.messages, shape.spans), (3, spans), "{file}");
        let tasks: &[&str] = if file == "tasks.jsonl" {
            &["t1", "t3"]
        } else {
            &["t1", "t2", "t3"]
        };
        assert_eq!(shape.tasks, tasks, "{file}");
    }
}

/// T-P1.2-50: a deleted chat is neither listed nor loadable, also after a restart; a repeat delete is not-found (S20).
#[test]
fn t50_deleted_chat_not_listed() {
    let mut home = Home::new("t50");
    let keep = new_chat(&mut home);
    let id = full_chat(&mut home);
    home.store.delete_chat(&id).expect("delete");
    assert_eq!(home.store.list_chats().expect("list"), vec![keep.clone()]);
    let e = home.store.load_chat(&id).expect_err("deleted");
    assert!(matches!(e, StoreError::ChatNotFound(_)), "{e:?}");
    home.reopen();
    assert_eq!(home.store.list_chats().expect("list"), vec![keep]);
    let e = home.store.delete_chat(&id).expect_err("again");
    assert!(matches!(e, StoreError::ChatNotFound(_)), "{e:?}");
    assert!(tasks_path(home.root(), &id).is_file());
}

/// T-P1.2-51: a delete retries a held file; past 2 s it reports what is left, the chat stays listed, and a repeat delete finishes it (R6, S8).
#[test]
fn t51_delete_under_lock() {
    // (a) held for 1 s: completes.
    let mut home = Home::new("t51a");
    let id = full_chat(&mut home);
    let h = hold(&log_path(home.root(), &id), 0, Duration::from_millis(1000));
    home.store.delete_chat(&id).expect("delete with a 1 s lock");
    h.join().expect("lock thread");
    assert!(!log_path(home.root(), &id).exists());

    // (b) held for 4 s: DeleteIncomplete naming log.jsonl.
    let mut home = Home::new("t51b");
    let id = full_chat(&mut home);
    let log = log_path(home.root(), &id);
    let h = hold(&log, 0, Duration::from_secs(4));
    let start = std::time::Instant::now();
    let e = home.store.delete_chat(&id).expect_err("locked past 2 s");
    let took = start.elapsed();
    match &e {
        StoreError::DeleteIncomplete { remaining, .. } => {
            assert_eq!(remaining, &[log.clone(), meta_path(home.root(), &id)]);
        }
        other => panic!("expected DeleteIncomplete, got {other:?}"),
    }
    assert!(
        took >= Duration::from_millis(1900),
        "gave up after {took:?}"
    );
    assert!(
        !messages_path(home.root(), &id).exists(),
        "removed file came back"
    );
    home.reopen();
    assert_eq!(
        home.store.list_chats().expect("list"),
        std::slice::from_ref(&id)
    );
    h.join().expect("lock thread");
    home.store.delete_chat(&id).expect("repeat delete");
    let dir = home.root().join("chats").join(id.as_str());
    assert_eq!(
        names(&dir),
        vec!["deleted.json", "tasks.jsonl", "tasks.jsonl.torn"]
    );
    assert_eq!(home.store.list_chats().expect("list"), [] as [ChatId; 0]);
}

/// T-P1.2-52: deleting an unknown valid id is a typed not-found error and creates nothing (S20).
#[test]
fn t52_delete_unknown_id() {
    let home = Home::new("t52");
    let id = ChatId::parse("019ad000-0000-7000-8000-0000000000ff").expect("id");
    let e = home.store.delete_chat(&id).expect_err("unknown");
    assert!(matches!(e, StoreError::ChatNotFound(_)), "{e:?}");
    assert!(!home.root().join("chats").join(id.as_str()).exists());
}

fn set_meta_last_seq(home: &Home, id: &ChatId, last: u64) {
    let p = meta_path(home.root(), id);
    let mut v = json_file(&p);
    v["lastSeq"] = json!(last);
    write(&p, serde_json::to_vec(&v).expect("json"));
}

/// T-P1.2-92 and T-P1.2-93: `lastSeq` is reconciled to the highest stored `seq`, behind or ahead (A13, R8).
#[test]
fn t92_t93_last_seq_reconciled() {
    for cached in [5, 10] {
        let mut home = Home::new(&format!("t92-{cached}"));
        let id = new_chat(&mut home);
        write(&messages_path(home.root(), &id), records(7));
        set_meta_last_seq(&home, &id, cached);
        home.reopen();
        assert_eq!(home.store.load_chat(&id).expect("load").meta.last_seq, 7);
        assert_eq!(home.store.append_message(&id, &note(8)).expect("append"), 8);
        assert_eq!(json_file(&meta_path(home.root(), &id))["lastSeq"], json!(8));
    }
}

/// T-P1.2-95: seq starts at 1 per chat; task and log records carry none; missing `meta.json` is damaged (R8, S9, S6).
#[test]
fn t95_seq_rules() {
    let mut home = Home::new("t95");
    let a = new_chat(&mut home);
    let b = new_chat(&mut home);
    let mut body = note(1);
    body.insert("seq".to_owned(), json!(99));
    body.insert("v".to_owned(), json!(7));
    assert_eq!(home.store.append_message(&a, &body).expect("a1"), 1);
    assert_eq!(home.store.append_message(&b, &note(1)).expect("b1"), 1);
    assert_eq!(home.store.append_message(&a, &note(2)).expect("a2"), 2);
    let first = &json_lines(&messages_path(home.root(), &a))[0];
    assert_eq!(first["seq"], json!(1), "caller's seq kept");
    assert_eq!(first["v"], json!(1), "caller's v kept");
    home.store
        .append_task(&a, &obj(json!({ "task": 1 })))
        .expect("task");
    home.store
        .append_log(&a, &obj(json!({ "event": 1 })))
        .expect("log");
    for f in [tasks_path(home.root(), &a), log_path(home.root(), &a)] {
        let rec = &json_lines(&f)[0];
        assert!(rec.get("seq").is_none(), "{} has a seq: {rec}", f.display());
        assert_eq!(rec["v"], json!(1));
    }
    std::fs::remove_file(meta_path(home.root(), &a)).expect("rm meta");
    home.reopen();
    let e = home.store.load_chat(&a).expect_err("meta missing");
    assert!(
        matches!(&e, StoreError::Damaged { file, .. } if file == &meta_path(home.root(), &a)),
        "{e:?}"
    );
}

/// True for a lowercase `UUIDv7`.
fn is_v7(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b[14] == b'7'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
        && s.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_digit() || ('a'..='f').contains(&c),
        })
}

/// T-P1.2-96: ids are lowercase `UUIDv7`s, the chat folder is the id, the short form is the last 8 hex digits (D1, D2).
#[test]
fn t96_id_forms() {
    let home = Home::new("t96");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..300 {
        let m = home.store.create_chat(&project(), "C:\\x").expect("create");
        let id = m.chat_id.as_str().to_owned();
        assert!(is_v7(&id), "bad chat id {id}");
        assert!(home.root().join("chats").join(&id).is_dir());
        assert_eq!(m.chat_id.short(), &id[28..]);
        assert!(seen.insert(id), "duplicate id");
    }
    let root = super::support::TempDir::new("t96-proj");
    let r = super::support::resolver(&home.store);
    for i in 0..20 {
        let d = root.dir(&format!("p{i}"));
        let svapna_store::Resolution::Project { project_id, .. } =
            r.resolve(&super::support::s(&d)).expect("resolve")
        else {
            panic!("ask for a new folder");
        };
        assert!(is_v7(project_id.as_str()), "bad project id {project_id}");
    }
}

/// T-P1.2-97: `meta.json` has every field, starts `idle`, and every state round-trips (D, D5, S22).
#[test]
fn t97_meta_fields_and_states() {
    let mut home = Home::new("t97");
    let id = new_chat(&mut home);
    let meta = json_file(&meta_path(home.root(), &id));
    for k in [
        "v",
        "chatId",
        "projectId",
        "folder",
        "createdAt",
        "state",
        "lastSeq",
    ] {
        assert!(meta.get(k).is_some(), "meta.json lacks {k}: {meta}");
    }
    assert_eq!(meta["v"], json!(1));
    assert_eq!(meta["chatId"], json!(id.as_str()));
    assert_eq!(meta["projectId"], json!(PROJECT));
    assert_eq!(meta["state"], json!("idle"));
    assert!(is_rfc3339_utc(
        meta["createdAt"].as_str().unwrap_or_default()
    ));
    for (state, wire) in [
        (ChatState::Running, "running"),
        (ChatState::Stopped, "stopped"),
        (ChatState::Interrupted, "interrupted"),
        (ChatState::Idle, "idle"),
    ] {
        home.store.set_chat_state(&id, state).expect("set state");
        assert_eq!(
            json_file(&meta_path(home.root(), &id))["state"],
            json!(wire)
        );
        home.reopen();
        assert_eq!(home.store.chat_meta(&id).expect("meta").state, state);
    }
}

/// T-P1.2-98: append-only files are only ever appended to, never rewritten or replaced (N2).
#[test]
fn t98_append_only_never_rewritten() {
    use std::os::windows::fs::MetadataExt as _;
    let mut home = Home::new("t98");
    let id = new_chat(&mut home);
    let file = messages_path(home.root(), &id);
    home.store.append_message(&id, &note(0)).expect("first");
    let created = std::fs::metadata(&file).expect("meta").creation_time();
    let mut prev = read(&file);
    for n in 1..100 {
        if n % 33 == 0 {
            home.reopen();
        }
        home.store.append_message(&id, &note(n)).expect("append");
        let now = read(&file);
        assert!(
            now.starts_with(&prev),
            "earlier bytes changed at append {n}"
        );
        assert_eq!(
            std::fs::metadata(&file).expect("meta").creation_time(),
            created,
            "file replaced at append {n}"
        );
        prev = now;
    }
}

/// T-P1.2-102: concurrent appends to one chat never interleave, and seqs are unique and contiguous (R2, S9).
#[test]
fn t102_one_writer_at_a_time() {
    let mut home = Home::new("t102");
    let id = new_chat(&mut home);
    let store = Arc::clone(&home.store);
    let threads: Vec<_> = (0..8u64)
        .map(|t| {
            let store = Arc::clone(&store);
            let id = id.clone();
            std::thread::spawn(move || {
                for i in 0..200u64 {
                    let n = usize::try_from((t * 977 + i * 131) % 65_536).unwrap_or(0);
                    let pad = "p".repeat(n);
                    store
                        .append_message(&id, &obj(json!({ "t": t, "i": i, "pad": pad })))
                        .expect("append");
                }
            })
        })
        .collect();
    for t in threads {
        t.join().expect("thread");
    }
    let lines = json_lines(&messages_path(home.root(), &id));
    assert_eq!(lines.len(), 1600);
    let mut seqs: Vec<u64> = lines
        .iter()
        .map(|l| l["seq"].as_u64().expect("seq"))
        .collect();
    seqs.sort_unstable();
    assert_eq!(seqs, (1..=1600).collect::<Vec<_>>());
}

type MetaEdit = Box<dyn Fn(&mut Value)>;

/// T-P1.2-103: a damaged `meta.json` fails that chat with a typed error naming the file, never rebuilt; other chats still list (S6).
#[test]
fn t103_damaged_meta() {
    let variants: Vec<(&str, MetaEdit)> = vec![
        ("lastSeq string", Box::new(|m| m["lastSeq"] = json!("7"))),
        ("unknown state", Box::new(|m| m["state"] = json!("paused"))),
        (
            "chatId mismatch",
            Box::new(|m| m["chatId"] = json!("019ad000-0000-7000-8000-0000000000aa")),
        ),
        ("chatId invalid", Box::new(|m| m["chatId"] = json!("..\\x"))),
        (
            "projectId invalid",
            Box::new(|m| m["projectId"] = json!("..\\..\\canary")),
        ),
        (
            "v missing",
            Box::new(|m| {
                m.as_object_mut().expect("obj").remove("v");
            }),
        ),
    ];
    for (name, edit) in &variants {
        let mut home = Home::new("t103");
        let healthy = new_chat(&mut home);
        let id = new_chat(&mut home);
        home.store.append_message(&id, &note(1)).expect("msg");
        let p = meta_path(home.root(), &id);
        let mut m = json_file(&p);
        edit(&mut m);
        let bytes = serde_json::to_vec(&m).expect("json");
        write(&p, &bytes);
        home.reopen();
        let dir = home.root().join("chats").join(id.as_str());
        let before = snapshot(&dir);
        let e = home.store.load_chat(&id).expect_err(name);
        assert!(
            matches!(&e, StoreError::Damaged { file, .. } if file == &p),
            "{name}: {e:?}"
        );
        assert!(home.store.append_message(&id, &note(2)).is_err(), "{name}");
        assert_eq!(snapshot(&dir), before, "{name}: chat folder changed");
        assert!(home.store.list_chats().expect("list").contains(&healthy));
    }
    // Not JSON, and empty.
    for content in ["{not json", ""] {
        let mut home = Home::new("t103b");
        let id = new_chat(&mut home);
        let p = meta_path(home.root(), &id);
        write(&p, content);
        home.reopen();
        let e = home.store.load_chat(&id).expect_err("damaged");
        assert!(
            matches!(&e, StoreError::Damaged { file, .. } if file == &p),
            "{e:?}"
        );
        assert_eq!(read_str(&p), content);
    }
}

/// T-P1.2-20 (meta part): a `meta.json` with a higher `v` is "newer format" and is not rewritten (R1).
#[test]
fn t20_meta_newer_format() {
    let mut home = Home::new("t20m");
    let id = new_chat(&mut home);
    let p = meta_path(home.root(), &id);
    let mut m = json_file(&p);
    m["v"] = json!(2);
    write(&p, serde_json::to_vec(&m).expect("json"));
    let before = read(&p);
    home.reopen();
    let e = home.store.load_chat(&id).expect_err("newer");
    assert!(
        matches!(e, StoreError::NewerFormat { version: 2, .. }),
        "{e:?}"
    );
    assert!(home.store.set_chat_state(&id, ChatState::Running).is_err());
    assert_eq!(read(&p), before);
}

/// T-P1.2-120: deleted chats' task records are purged at start-up after 30 days; everything else is left alone (S41, S43).
#[test]
fn t120_purge_after_30_days() {
    let mut home = Home::new("t120");
    let live = full_chat(&mut home);
    home.clock.set("2026-01-01T00:00:00Z");
    let a = full_chat(&mut home);
    home.store.delete_chat(&a).expect("delete a");
    home.clock.set("2026-01-21T00:00:00Z");
    let b = full_chat(&mut home);
    home.store.delete_chat(&b).expect("delete b");
    // A deleted folder with an unreadable delete time, and one with none.
    let c = full_chat(&mut home);
    home.store.delete_chat(&c).expect("delete c");
    write(&deleted_path(home.root(), &c), "{broken");
    let d = full_chat(&mut home);
    home.store.delete_chat(&d).expect("delete d");
    std::fs::remove_file(deleted_path(home.root(), &d)).expect("rm deleted.json");
    let usage = snapshot(&usage_dir(home.root()));
    let root = home.root().to_path_buf();
    let chat_dir = |id: &ChatId| root.join("chats").join(id.as_str());

    home.clock.set("2026-02-01T00:00:00Z"); // a + 31 days, b + 11 days
    home.reopen();
    assert_eq!(home.store.purge_expired_deleted_chats(), 1);
    assert!(!chat_dir(&a).exists(), "a not purged after 31 days");
    assert!(chat_dir(&b).is_dir(), "b purged after 11 days");

    home.clock.set("2026-02-21T00:00:00Z"); // b + 31 days
    assert_eq!(home.store.purge_expired_deleted_chats(), 1);
    assert!(!chat_dir(&b).exists(), "b not purged after 31 days");
    assert!(chat_dir(&c).is_dir(), "unreadable delete time purged");
    assert!(chat_dir(&d).is_dir(), "missing delete time purged");
    assert!(home.store.load_chat(&live).is_ok(), "live chat touched");
    assert_eq!(snapshot(&usage_dir(home.root())), usage, "meter changed");
    assert!(DELETED_TASKS_RETENTION >= Duration::from_hours(30 * 24));
}

/// Every JSON or JSONL file under `root`, except `.torn` files and `config.toml`.
fn store_files(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    snapshot(root)
        .into_iter()
        .filter(|(_, e)| !e.is_dir)
        .map(|(rel, _)| root.join(rel))
        .filter(|p| {
            let n = p.to_string_lossy();
            n.ends_with(".json") || n.ends_with(".jsonl")
        })
        .collect()
}

/// T-P1.2-21 and T-P1.2-106: everything written carries `v` = 1 (except `config.toml`), timestamps RFC 3339 UTC (R1, S7, S22).
#[test]
fn t21_t106_versions_and_timestamps() {
    let mut home = Home::new("t21");
    home.clock.set("2026-11-29T10:11:12.345Z");
    let id = full_chat(&mut home);
    home.store
        .record_user_message(&id, &[span("hi", SpanOrigin::Typed)])
        .expect("user msg");
    let repos = super::support::TempDir::new("t21-repos");
    let plain = repos.dir("plain");
    let git_repo = repos.join("repo");
    super::support::repo(&git_repo, &["one"]);
    let r = super::support::resolver(&home.store);
    r.resolve(&super::support::s(&plain)).expect("plain");
    r.resolve(&super::support::s(&git_repo)).expect("repo");
    home.store
        .set_config_value(
            "agent.layer1_retries",
            &svapna_store::ConfigValue::Integer(3),
        )
        .expect("set config");
    let other = new_chat(&mut home);
    home.store
        .append_task(&other, &obj(json!({ "task": "kept" })))
        .expect("task");
    home.store.delete_chat(&other).expect("delete");
    let files = store_files(home.root());
    assert!(files.len() >= 8, "{files:?}");
    for f in &files {
        let records = if f.extension().is_some_and(|e| e == "jsonl") {
            json_lines(f)
        } else {
            vec![json_file(f)]
        };
        for r in records {
            assert_eq!(r["v"], json!(1), "{}: {r}", f.display());
        }
    }
    assert!(
        !read_str(&home.root().join("config.toml")).contains("v ="),
        "svapna added v to config.toml"
    );
    let mut stamps: Vec<String> = Vec::new();
    stamps.push(
        json_file(&meta_path(home.root(), &id))["createdAt"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    );
    for p in home.store.list_projects().expect("projects") {
        stamps.push(p.created_at);
    }
    for row in home.store.meter_rows().expect("rows") {
        stamps.push(row.at);
    }
    stamps.push(
        json_file(&deleted_path(home.root(), &other))["deletedAt"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    );
    for s in &stamps {
        assert!(is_rfc3339_utc(s), "not RFC 3339 UTC: {s:?}");
        assert!(
            s.starts_with("2026-11-29T10:11:12"),
            "not the clock's time: {s}"
        );
    }
}

/// T-P1.2-89 (b): a `projectId` in `meta.json` holding a path is never used to build a path (D4, S6).
#[test]
fn t89b_hostile_project_id_in_meta() {
    let mut home = Home::new("t89b");
    let id = new_chat(&mut home);
    let canary_dir = home.dir.dir("canary");
    write(&canary_dir.join("canary.json"), "canary");
    let before = snapshot(&canary_dir);
    let p = meta_path(home.root(), &id);
    let mut m = json_file(&p);
    m["projectId"] = json!("..\\canary\\canary");
    write(&p, serde_json::to_vec(&m).expect("json"));
    home.reopen();
    assert!(matches!(
        home.store.load_chat(&id),
        Err(StoreError::Damaged { .. })
    ));
    assert_eq!(snapshot(&canary_dir), before);
    assert!(ProjectId::parse("..\\canary\\canary").is_err());
}

/// T-P1.2-46 (b): read sharing without delete sharing on `meta.json` blocks the rename (S8); a 1 s hold is retried through.
#[test]
fn t46b_meta_update_with_reader_holding_file() {
    let mut home = Home::new("t46b");
    let id = new_chat(&mut home);
    let p = meta_path(home.root(), &id);
    let h = hold(&p, SHARE_READ | SHARE_WRITE, Duration::from_millis(1000));
    home.store
        .set_chat_state(&id, ChatState::Running)
        .expect("retried through a 1 s reader");
    h.join().expect("lock thread");
    assert_eq!(json_file(&p)["state"], json!("running"));
}
