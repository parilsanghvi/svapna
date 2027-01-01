//! How the first mode is stored and when the chat appears (F1, F5 to F8, R1, R3, N6, N10): T-O8-20, 21, 23 to 26, 28.

use serde_json::{Value, json};

use crate::h::*;

/// Every run of digits and hex letters as one `x`, so ids and times compare equal.
fn masked(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        let id = ch.is_ascii_digit() || ('a'..='f').contains(&ch);
        let ch = if id { 'x' } else { ch };
        if ch != 'x' || !out.ends_with('x') {
            out.push(ch);
        }
    }
    out
}

fn meta_keys(a: &A, chat: &str) -> Vec<String> {
    let meta = a.meta(chat);
    meta.as_object().expect("meta").keys().cloned().collect()
}

/// The chat's events in a replay to a new connection, which must be `want` long.
async fn replay(a: &A, chat: &str, want: usize) -> Vec<Value> {
    let mut c = a.client().await;
    let r = c
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert_eq!(r["result"]["lastSeq"], want, "{r}");
    let mut out = Vec::new();
    for _ in 0..want {
        out.push(c.chat_event(chat, WAIT).await.expect("a replayed event"));
    }
    let more = notes_now(&mut c).await;
    let extra = more.iter().any(|n| n["method"] == "chat.event");
    assert!(!extra, "{more:?}");
    out
}

/// T-O8-20, 21, 25 (F5, F6, R1, R3, N6): Accept edits and Auto store one record like `chat.setMode`'s, replayed first; Ask stores nothing and its records are as before; no meta changes.
#[tokio::test]
async fn t20_records() {
    let w = world("t20");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t20", &Opts::default());
    let mut c = a.ready().await;
    let (no_default, p) = new_chat(&mut c, &folder).await;
    let keys = meta_keys(&a, &no_default);
    let names_mode = |k: &String| k.to_lowercase().replace("model", "").contains("mode");
    assert!(!keys.iter().any(names_mode), "{keys:?}");
    ack_current(&mut c, &p).await;
    for mode in ["acceptEdits", "auto"] {
        let (by_hand, _) = new_chat(&mut c, &folder).await;
        let r = set_mode(&mut c, &by_hand, mode).await;
        assert_eq!(r["result"], json!({}), "{r}");
        set_default(&a, &mut c, &p, mode).await;
        let (chat, _) = new_chat(&mut c, &folder).await;
        let line = raw(&a, &chat).expect("the record, by the answer");
        let set = raw(&a, &by_hand).expect("setMode's record");
        assert_eq!(masked(&line), masked(&set));
        started_in(&a, &mut c, &chat, mode, mode).await;
        let events = replay(&a, &chat, 1).await;
        assert_eq!(events[0]["seq"], 1);
        let event = json!({ "type": "modeChanged", "mode": mode });
        assert_eq!(events[0]["event"], event);
        assert_eq!(meta_keys(&a, &chat), keys);
        let r = set_mode(&mut c, &chat, "ask").await;
        assert_eq!(r["result"], json!({}), "{r}");
        assert_eq!(info(&mut c, &chat).await.0["mode"], "ask");
        let changes = stored(&a, &chat, "modeChanged");
        let seqs: Vec<Value> = changes.iter().map(|r| r["seq"].clone()).collect();
        assert_eq!(seqs, [1, 2]);
        a.tt.push(say("hello"));
        let _ = a.run(&mut c, &chat, "hi").await;
        assert_eq!(a.messages(&chat)[2]["type"], "userMessage");
        no_config(&a, &mut c, &p).await;
    }
    a.tt.push(say("hello"));
    let _ = a.run(&mut c, &no_default, "hi").await;
    let want = masked(&raw(&a, &no_default).expect("records"));
    set_default(&a, &mut c, &p, "ask").await;
    let from_ask = starts(&a, &mut c, &folder, "ask", None, "ask").await;
    out_edit(&a, &p, "auto");
    let why = Some(("ask", "configHeld"));
    let from_held = starts(&a, &mut c, &folder, "ask", why, "held").await;
    for chat in [from_ask, from_held] {
        let _ = replay(&a, &chat, 0).await;
        assert_eq!(meta_keys(&a, &chat), keys);
        a.tt.push(say("hello"));
        let _ = a.run(&mut c, &chat, "hi").await;
        assert_eq!(masked(&raw(&a, &chat).expect("records")), want);
    }
}

/// Every method that takes a chat id.
fn calls(chat: &str) -> Vec<(&'static str, Value)> {
    let span = json!([{ "text": "hi", "origin": "typed" }]);
    let id = "0193a1b2-c3d4-7e5f-8a9b-00000000abcd";
    vec![
        ("chat.get", json!({ "chatId": chat })),
        ("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 })),
        ("chat.unsubscribe", json!({ "chatId": chat })),
        ("chat.send", json!({ "chatId": chat, "message": span })),
        ("chat.queue", json!({ "chatId": chat, "spans": span })),
        ("chat.unqueue", json!({ "chatId": chat, "queueId": id })),
        ("chat.toolResult", json!({ "chatId": chat, "seq": 1 })),
        ("chat.cancel", json!({ "chatId": chat })),
        ("chat.resume", json!({ "chatId": chat })),
        ("chat.delete", json!({ "chatId": chat })),
        ("chat.setMode", json!({ "chatId": chat, "mode": "ask" })),
        ("chat.setMode", json!({ "chatId": chat, "mode": "auto" })),
        (
            "permission.answer",
            json!({ "chatId": chat, "askId": id, "answer": "deny" }),
        ),
        (
            "permission.scriptText",
            json!({ "chatId": chat, "askId": id, "path": "a.sh" }),
        ),
        ("task.markDone", json!({ "chatId": chat, "taskId": id })),
        ("task.close", json!({ "chatId": chat, "taskId": id })),
        ("task.discard", json!({ "chatId": chat, "taskId": id })),
        ("task.bringBack", json!({ "chatId": chat })),
    ]
}

/// T-O8-23, 24 (F1, F6, N10): until its first mode is set, a chat is in no list, no note names it and every method answers as for a chat that never was.
#[tokio::test]
async fn t23_hidden_while_created() {
    let w = world("t23");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t23", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let mut b = a.client().await;
    let mut hold = Hold::on(&a);
    let made = creating(c, &folder);
    let chat = hold.held().await;
    assert!(a.chat_dir(&chat).join("meta.json").exists());
    let never_was = "0193a1b2-c3d4-7e5f-8a9b-0000000000ff";
    for ((method, ours), (_, other)) in calls(&chat).into_iter().zip(calls(never_was)) {
        let want = b.call(method, other).await;
        assert_eq!(reason(&want), Some("unknownChat"), "{method}: {want}");
        let got = b.call(method, ours).await;
        assert_eq!(got["error"], want["error"], "{method}");
    }
    ack_current(&mut b, &p).await;
    let mut late = a.client().await;
    for client in [&mut b, &mut late] {
        let r = client.call("chat.list", json!({})).await;
        assert!(!r.to_string().contains(&chat), "{r}");
        let notes = notes_now(client).await;
        let named = notes.iter().any(|n| n.to_string().contains(&chat));
        assert!(!named, "{notes:?}");
    }
    assert_eq!(raw(&a, &chat), None);
    hold.let_go(&chat);
    let (c, created) = made.await.expect("chat.create");
    assert_eq!(created, chat);
    let early = c.notes.iter().any(|n| n.to_string().contains(&chat));
    assert!(!early, "{:?}", c.notes);
    started_in(&a, &mut b, &chat, "auto", "let go").await;
}

/// T-O8-24 (F1, F6, N10): two chats created at once each get their own first record, and nobody else takes seq 1.
#[tokio::test]
async fn t24_two_at_once() {
    let w = world("t24");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t24", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    set_default(&a, &mut c, &p, "acceptEdits").await;
    ack_current(&mut c, &p).await;
    let b = a.client().await;
    let mut third = a.client().await;
    let mut hold = Hold::on(&a);
    let first = creating(c, &folder);
    let one = hold.held().await;
    let second = creating(b, &folder);
    let two = hold.held().await;
    hold.let_go(&two);
    let (mut b, made) = second.await.expect("the second");
    assert_eq!(made, two);
    let list = b.call("chat.list", json!({})).await.to_string();
    assert!(list.contains(&two) && !list.contains(&one));
    let r = set_mode(&mut third, &one, "auto").await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    hold.let_go(&one);
    let (_, made) = first.await.expect("the first");
    assert_eq!(made, one);
    for chat in [&one, &two] {
        started_in(&a, &mut b, chat, "acceptEdits", chat).await;
        let r = set_mode(&mut third, chat, "ask").await;
        assert_eq!(r["result"], json!({}), "{r}");
        let records = a.messages(chat);
        let modes: Vec<Value> = records.iter().map(|r| r["mode"].clone()).collect();
        assert_eq!(modes, ["acceptEdits", "ask"]);
    }
}

/// T-O8-26 (F7, R2, O8-A4): when the first record can't be written the chat is in Ask, nothing is published, the answer succeeds and the log says why; the chat then works.
#[tokio::test]
async fn t26_write_failure() {
    for default in ["auto", "acceptEdits"] {
        let w = world("t26");
        let folder = plain(&w);
        let a = A::start(&w, "o8-t26", &Opts::default());
        let mut c = a.ready().await;
        let (_, p) = new_chat(&mut c, &folder).await;
        set_default(&a, &mut c, &p, default).await;
        ack_current(&mut c, &p).await;
        let mut b = a.client().await;
        break_records(&a);
        let (chat, _) = new_chat(&mut c, &folder).await;
        std::fs::remove_dir(a.chat_dir(&chat).join("messages.jsonl")).expect("still the fault");
        let lines = logged(&chat);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let got = ["default", "mode", "reason"].map(|k| lines[0][k].clone());
        assert_eq!(got, [default, "ask", "writeFailed"]);
        started_in(&a, &mut b, &chat, "ask", default).await;
        let _ = replay(&a, &chat, 0).await;
        for client in [&mut c, &mut b] {
            let notes = notes_now(client).await;
            let told = notes.iter().any(|n| n.to_string().contains("modeChanged"));
            assert!(!told, "{notes:?}");
        }
        a.tt.push(say("hello"));
        let _ = a.run(&mut c, &chat, "hi").await;
        assert_eq!(a.messages(&chat)[0]["type"], "userMessage");
        assert_eq!(a.messages(&chat)[0]["seq"], 1);
        drop((c, b));
        let a = a.restart(&w, &Opts::default()).await;
        let mut c = a.client().await;
        assert_eq!(info(&mut c, &chat).await.0["mode"], "ask");
        let r = set_mode(&mut c, &chat, "auto").await;
        assert_eq!(r["result"], json!({}), "{r}");
        assert_eq!(info(&mut c, &chat).await.0["mode"], "auto");
    }
}

/// T-O8-28 (F8, F1): a daemon killed between the chat's meta and its record, within the record, or after it, leaves a chat in the mode its records give.
#[tokio::test]
async fn t28_crash_points() {
    let w = world("t28");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t28", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let mut hold = Hold::on(&a);
    let made = creating(c, &folder);
    let chat = hold.held().await;
    let before = image(&a, "before");
    let within = image(&a, "within");
    hold.let_go(&chat);
    let _ = made.await.expect("chat.create");
    let after = image(&a, "after");
    let record = raw(&a, &chat).expect("record");
    let file = within.path.join("chats").join(&chat).join("messages.jsonl");
    std::fs::write(file, &record[..record.len() / 2]).expect("half a record");
    for (label, image, mode) in [
        ("before", before, "ask"),
        ("within", within, "ask"),
        ("after", after, "auto"),
    ] {
        let a = A::on(&w, image, Tt::default(), Fj::new(), &Opts::default());
        let mut c = a.ready().await;
        assert_eq!(info(&mut c, &chat).await.0["mode"], mode, "{label}");
        a.tt.push(say("hello"));
        let _ = a.run(&mut c, &chat, "hi").await;
        let modes = stored(&a, &chat, "modeChanged").len();
        assert_eq!(modes, usize::from(mode == "auto"), "{label}");
        assert_eq!(a.messages(&chat)[modes]["type"], "userMessage", "{label}");
        assert_eq!(info(&mut c, &chat).await.0["mode"], mode, "{label}");
    }
    assert_eq!(logged(&chat), Vec::<Value>::new());
}

/// The home as it is on disk now, as a daemon killed at this point would leave it.
fn image(a: &A, label: &str) -> Root {
    let image = Root::new(&format!("o8-{label}-image"));
    copy(a.still_home(), &image.path);
    let _ = std::fs::remove_dir_all(image.path.join("daemon"));
    image
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read").flatten() {
        let target = to.join(e.file_name());
        if e.file_type().expect("type").is_dir() {
            copy(&e.path(), &target);
        } else {
            let _ = std::fs::copy(e.path(), &target);
        }
    }
}
