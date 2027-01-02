//! A chat opened while its copy is being made shows the newest state of it: T-435-03 of i426-repairs-tests.md.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;
use crate::i::*;

async fn is_preparing(c: &mut Client, chat: &str) -> bool {
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"].as_array().expect("chats");
    chats
        .iter()
        .any(|one| one["chatId"] == chat && one["workspaceState"] == "preparing")
}

/// Opens the chat again and again until its copy is made, then gives the window's last state of it.
async fn opened_until_made(d: &D, c: &mut Client, chat: &str) -> Value {
    let mut window = d.client().await;
    let deadline = Instant::now() + LONG;
    while is_preparing(c, chat).await {
        assert!(Instant::now() < deadline, "it is never made");
        for _ in 0..10 {
            let params = json!({ "chatId": chat, "afterSeq": 0 });
            let r = window.call("chat.subscribe", params).await;
            assert!(r.get("result").is_some(), "{r}");
        }
    }
    last_state(&mut window, chat).await
}

/// The window's last state of the chat's copy, which is made; no older one came after a newer.
async fn last_state(window: &mut Client, chat: &str) -> Value {
    let mut states = Vec::new();
    while let Some(note) = window.next_note(Duration::from_millis(500)).await {
        if note["method"] == "chat.workspace" && note["params"]["chatId"] == chat {
            states.push(note["params"].clone());
        }
    }
    let made = states.iter().position(|one| one["state"] != "preparing");
    let made = made.unwrap_or_else(|| panic!("still preparing: {states:#?}"));
    let after = &states[made..];
    assert!(
        after.iter().all(|one| one["state"] != "preparing"),
        "an older state came last: {states:#?}"
    );
    states.pop().expect("a state")
}

/// T-435-03 a to c: a copy gets ready, can't be made, and an install ends, each with the chat being opened meanwhile.
#[tokio::test]
async fn t435_03_while_the_copy_is_made() {
    let w = world("t435");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t435", &Opts::default());
    let mut c = d.ready().await;
    let mut project = String::new();
    for _ in 0..3 {
        let (id, of) = new_chat(&mut c, &w.repo).await;
        let last = opened_until_made(&d, &mut c, &id).await;
        assert_eq!(last["state"], "ready", "{last}");
        assert!(last["path"].is_string() && last["report"].is_object());
        project = of;
    }
    let command = s.script("wait", WAIT);
    accept(&d, &mut c, &project, &installing(&[], &command)).await;
    let (id, _) = new_chat(&mut c, &w.repo).await;
    let _install = s.reached("started").await;
    s.go();
    let last = opened_until_made(&d, &mut c, &id).await;
    assert_eq!(last["state"], "ready", "{last}");
    assert_eq!(last["install"]["outcome"], "passed", "{last}");
    assert!(last.get("stage").is_none_or(Value::is_null), "{last}");
}

/// T-435-03 a and c: the copy is made between the noting of its state for the window and the sending of it.
#[tokio::test]
async fn t435_03_noted_then_made() {
    let w = world("t435n");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "t435n", &Opts::default());
    let mut c = d.ready().await;
    let before = Chat::new(&mut c, &w.repo).await;
    let command = s.script("wait", WAIT);
    accept(&d, &mut c, &before.project, &installing(&[], &command)).await;
    let (id, _) = new_chat(&mut c, &w.repo).await;
    let _install = s.reached("started").await;
    let mut window = d.client().await;
    let held = d.hold_opening();
    let change = async {
        s.go();
        let _ = notes(&mut c, &id).await;
    };
    let params = json!({ "chatId": id, "afterSeq": 0 });
    let (r, ()) = tokio::join!(window.call("chat.subscribe", params), held.during(change));
    assert!(r.get("result").is_some(), "{r}");
    let last = last_state(&mut window, &id).await;
    assert_eq!(last["state"], "ready", "{last}");
    assert_eq!(last["install"]["outcome"], "passed", "{last}");
}

/// T-435-03 b.
#[tokio::test]
async fn t435_03_a_copy_that_fails() {
    let w = world("t435f");
    let d = daemon(&w, "t435f", &Opts::default());
    let mut c = d.ready().await;
    let _ = std::fs::remove_dir_all(&w.svwt);
    std::fs::write(&w.svwt, "not a folder").expect("block the copies");
    for _ in 0..3 {
        let (id, _) = new_chat(&mut c, &w.repo).await;
        let last = opened_until_made(&d, &mut c, &id).await;
        assert_eq!(last["state"], "failed", "{last}");
    }
}

/// T-435-03 d: nothing of a deleted chat's copy comes after `chat.deleted`.
#[tokio::test]
async fn t435_03_the_chat_goes() {
    let w = world("t435d");
    let d = daemon(&w, "t435d", &Opts::default());
    let mut c = d.ready().await;
    for _ in 0..5 {
        let (id, _) = new_chat(&mut c, &w.repo).await;
        let mut window = d.client().await;
        let params = json!({ "chatId": id, "afterSeq": 0 });
        let (_, r) = tokio::join!(
            window.call("chat.subscribe", params),
            c.call("chat.delete", json!({ "chatId": id }))
        );
        assert_eq!(r["result"]["deleted"], true, "{r}");
        let mut is_gone = false;
        while let Some(note) = window.next_note(Duration::from_millis(500)).await {
            if note["params"]["chatId"] != id {
                continue;
            }
            assert!(!is_gone, "after chat.deleted: {note}");
            is_gone = note["method"] == "chat.deleted";
        }
        assert!(is_gone, "chat.deleted never came");
    }
}
