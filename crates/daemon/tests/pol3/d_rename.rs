//! `chat.rename` (RN4 to RN6, RN9): T-POL3-75, 76 and 80.

use std::os::windows::fs::OpenOptionsExt as _;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::x::*;

const UNKNOWN: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

async fn title(c: &mut Client, chat: &str) -> Option<String> {
    let chat = info(c, chat).await;
    chat.get("title").map(word)
}

/// T-POL3-75 (RN3 to RN5): the cleaned name wins over the automatic title, before and after a message and a restart; an empty one, or one with nothing to see, brings that back.
#[tokio::test]
async fn t75_the_name_and_the_title() {
    let g = G::new("p75");
    let mut c = g.d.client().await;
    let chat = read_only(&g, &mut c).await;
    let r = rename(&mut c, &chat, "").await;
    assert_eq!(r["result"], json!({}), "nothing to show: {r}");
    let r = rename(&mut c, &chat, "  My\tna\u{202E}me ").await;
    assert_eq!(r["result"], json!({ "title": "My name" }), "{r}");
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some("My name"));
    g.d.tt.push(say("ok"));
    g.d.run(&mut c, &chat, "fix the bug").await;
    g.d.wait_idle(&chat).await;
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some("My name"));
    let meta = g.d.meta(&chat);
    assert_eq!(meta["title"], "fix the bug", "{meta}");
    assert_eq!(meta["name"], "My name", "{meta}");
    drop(c);

    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some("My name"));
    for empty in ["", " \u{200B}\u{200D} "] {
        rename(&mut c, &chat, "Other").await;
        let r = rename(&mut c, &chat, empty).await;
        assert_eq!(r["result"], json!({ "title": "fix the bug" }), "{r}");
        assert_eq!(title(&mut c, &chat).await.as_deref(), Some("fix the bug"));
        let meta = g.d.meta(&chat);
        assert_eq!(meta.get("name"), None::<&Value>, "{meta}");
    }
}

/// T-POL3-76 (RN6): a rename stores no record, is no activity and doesn't move the chat: the list differs by the title alone, and both windows are told.
#[tokio::test]
async fn t76_nothing_else_moves() {
    let g = G::new("p76m");
    g.d.tt.route(|_| Some(say("ok")));
    let mut c = g.d.client().await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let chat = read_only(&g, &mut c).await;
        g.d.run(&mut c, &chat, "hello").await;
        g.d.wait_idle(&chat).await;
        ids.push(chat);
    }
    let mut windows = [Watch::new(&g.d).await, Watch::new(&g.d).await];
    for chat in &ids {
        let before = (g.d.messages(chat), g.d.tasks(chat), g.d.log(chat));
        let mut want = chats(&mut c).await;
        let r = rename(&mut c, chat, "Mine").await;
        assert_eq!(r["result"], json!({ "title": "Mine" }), "{r}");
        for entry in &mut want {
            if entry["chatId"] == chat.as_str() {
                entry["title"] = json!("Mine");
            }
        }
        assert_eq!(chats(&mut c).await, want);
        let after = (g.d.messages(chat), g.d.tasks(chat), g.d.log(chat));
        assert_eq!(after, before);
        for w in &mut windows {
            let p = w.told(chat, "idle", |p| p["title"] == "Mine").await;
            assert_eq!(p["state"], "idle", "{p}");
        }
    }
}

/// T-POL3-76 (RN6): a rename while a run goes keeps the run and its state, and the name is still there when the run has ended or was stopped.
#[tokio::test]
async fn t76_while_it_runs() {
    for (end, state) in [("answered", "idle"), ("stopped", "stopped")] {
        let g = G::new(&format!("p76{end}"));
        let mut c = g.d.client().await;
        let chat = read_only(&g, &mut c).await;
        let mut windows = [Watch::new(&g.d).await, Watch::new(&g.d).await];
        let hold = gate();
        let reply = say("ok").with_step(0, Step::Gate(Arc::clone(&hold)));
        g.d.tt.push(reply);
        let r = g.d.send(&mut c, &chat, "hello").await;
        assert!(r.get("result").is_some(), "{r}");
        eventually("the request", || g.d.tt.model_requests().len() == 1).await;
        let r = rename(&mut c, &chat, NAME).await;
        assert_eq!(r["result"], json!({ "title": NAME }), "{r}");
        for w in &mut windows {
            let p = w.told(&chat, end, |p| p["title"] == NAME).await;
            assert_eq!(p["state"], "running", "{p}");
        }
        assert_eq!(info(&mut c, &chat).await["state"], "running", "{end}");
        assert_eq!(g.d.meta(&chat)["state"], "running", "{end}");
        if end == "stopped" {
            let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
            assert!(r.get("result").is_some(), "{r}");
        } else {
            hold.add_permits(1);
        }
        g.d.collect(&mut c, &chat).await;
        for w in &mut windows {
            let p = w.told(&chat, end, |p| p["state"] == state).await;
            assert_eq!(p["title"], NAME, "{p}");
        }
        g.d.wait_idle(&chat).await;
        let meta = g.d.meta(&chat);
        let kept = (&meta["name"], &meta["title"], &meta["state"]);
        assert_eq!(kept, (&json!(NAME), &json!("hello"), &json!(state)));
        let records = json!(g.d.messages(&chat)).to_string();
        assert!(!records.contains(NAME), "a record has it: {records}");
    }
}

/// T-POL3-76 (RN6): bad params, an unknown chat and a setup chat are refused, and nothing is written.
#[tokio::test]
async fn t76_refused() {
    let g = G::new("p76r");
    g.d.tt.route(|_| Some(say("ok")));
    let mut c = g.d.client().await;
    let chat = read_only(&g, &mut c).await;
    for bad in [
        json!({ "chatId": chat }),
        json!({ "chatId": chat, "name": null }),
        json!({ "chatId": chat, "name": 5 }),
        json!({ "chatId": "..\\x", "name": "Mine" }),
        json!({ "name": "Mine" }),
    ] {
        let r = c.call("chat.rename", bad.clone()).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{bad}: {r}");
    }
    let r = rename(&mut c, UNKNOWN, "Mine").await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    assert!(!g.d.chat_dir(UNKNOWN).exists(), "a folder of no chat");

    let folder = g.w.repo.display().to_string();
    let r = c
        .call("onboarding.start", json!({ "folder": folder }))
        .await;
    let setup = r["result"]["chatId"].as_str();
    let setup = setup.unwrap_or_else(|| panic!("{r}")).to_owned();
    let r = rename(&mut c, &setup, "Mine").await;
    assert_eq!(reason(&r), Some("onboardingChat"), "{r}");
    for id in [&chat, &setup] {
        let meta = g.d.meta(id);
        assert_eq!(meta.get("name"), None::<&Value>, "{meta}");
    }
}

/// T-POL3-76 (RN6): of two renames one after the other the second stays; of two at once, from two windows, one does, and the last word every window gets is the one on the disk.
#[tokio::test]
async fn t76_two_quick_ones() {
    let g = G::new("p76q");
    let mut c = g.d.client().await;
    let mut other = g.d.client().await;
    let chat = read_only(&g, &mut c).await;
    let after = read_only(&g, &mut c).await;
    let mut w = Watch::new(&g.d).await;
    rename(&mut c, &chat, "First").await;
    rename(&mut c, &chat, "Second").await;
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some("Second"));
    assert_eq!(g.d.meta(&chat)["name"], "Second");
    for round in 0..40 {
        let (one, two) = (format!("one {round}"), format!("two {round}"));
        let (ours, theirs) =
            tokio::join!(rename(&mut c, &chat, &one), rename(&mut other, &chat, &two));
        assert_eq!(ours["result"], json!({ "title": one }), "{ours}");
        assert_eq!(theirs["result"], json!({ "title": two }), "{theirs}");
        let stands = word(&g.d.meta(&chat)["name"]);
        assert!(stands == one || stands == two, "{stands}");
        assert_eq!(title(&mut c, &chat).await, Some(stands.clone()));
        // Sent after both, so everything about the first chat is in by then.
        rename(&mut c, &after, &one).await;
        w.told(&after, &one, |p| p["title"] == one.as_str()).await;
        let last = w.seen.iter().rfind(|p| p["chatId"] == chat.as_str());
        let last = last.expect("told")["title"].clone();
        assert_eq!(last, stands, "round {round}");
    }
}

/// T-POL3-75, 80 (RN8, RN9): a name that can't be written is an error that leaves the old one, and no log line, record or model request has a name, through a run, a kept unused chat, a refusal and a restart.
#[tokio::test]
async fn t80_the_name_stays_here() {
    let g = G::new("p80");
    g.d.tt.route(|_| Some(say("ok")));
    let mut c = g.d.client().await;
    let unused = read_only(&g, &mut c).await;
    rename(&mut c, &unused, &format!("{NAME} unused")).await;
    assert_eq!(leave(&mut c, &unused).await["deleted"], false);
    rename(&mut c, UNKNOWN, NAME).await;

    let chat = read_only(&g, &mut c).await;
    rename(&mut c, &chat, NAME).await;
    g.d.run(&mut c, &chat, "hello").await;
    g.d.wait_idle(&chat).await;
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(g.d.chat_dir(&chat).join("meta.json"))
        .expect("hold");
    let r = rename(&mut c, &chat, &format!("{NAME} two")).await;
    drop(held);
    assert!(r.get("error").is_some(), "{r}");
    assert!(!r.to_string().contains(NAME), "{r}");
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some(NAME));
    assert_eq!(g.d.meta(&chat)["name"], NAME);
    drop(c);

    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    g.d.run(&mut c, &chat, "again").await;
    g.d.wait_idle(&chat).await;
    assert_eq!(title(&mut c, &chat).await.as_deref(), Some(NAME));
    assert!(g.d.tt.model_requests().len() >= 2);
    for request in g.d.tt.requests() {
        let body = String::from_utf8_lossy(&request.raw);
        assert!(!body.contains(NAME), "a request has it: {body}");
    }
    let records = json!([g.d.messages(&chat), g.d.tasks(&chat), g.d.log(&chat)]);
    assert!(!records.to_string().contains(NAME), "{records}");
    let log = std::fs::read_to_string(diagnostics()).expect("log");
    let line = log.lines().find(|line| line.contains(NAME));
    assert_eq!(line, None, "RN9");
}
