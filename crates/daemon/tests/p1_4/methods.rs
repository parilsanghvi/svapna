//! The chat methods (P1.4 A10, M1 to M4, R7, S23, H33, H34, H38, H40): T-P1.4-113 to 121, 141, 155.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::fixture::git;
use crate::support::{D, F0, Root, Step, code, gate, quick_429, reason, say};

fn snapshot(dir: &std::path::Path) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = crate::support::all_files(dir)
        .into_iter()
        .map(|(p, b)| (p.display().to_string(), b.len() as u64))
        .collect();
    out.sort();
    out
}

/// T-P1.4-113, 121 (H34): `chat.create` on a plain folder writes nothing there; `chat.list`'s fields.
#[tokio::test]
async fn t113_t121_create_and_list() {
    let f = F0::new("t113");
    let before = snapshot(&f.repo);
    let d = D::start("t113");
    let mut c = d.client().await;
    let r = c
        .call(
            "chat.create",
            json!({ "folder": f.repo.display().to_string() }),
        )
        .await;
    let chat = r["result"]["chatId"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        chat.len() == 36 && chat.as_bytes()[14] == b'7' && chat == chat.to_lowercase(),
        "{r}"
    );
    let resolved = c
        .call(
            "project.resolve",
            json!({ "folder": f.repo.display().to_string() }),
        )
        .await;
    assert_eq!(r["result"]["projectId"], resolved["result"]["projectId"]);
    let meta = d.meta(&chat);
    assert_eq!(meta["state"], "idle");
    assert_eq!(meta["lastSeq"], 0);
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(chats.len(), 1);
    let mut keys: Vec<&String> = chats[0].as_object().map_or_default(|o| o.keys().collect());
    keys.sort();
    assert_eq!(
        keys,
        [
            "autoDegraded",
            "autoNoticeVersion",
            "chatId",
            "createdAt",
            "folder",
            "kind",
            "lastActivityAt",
            "lastSeq",
            "mode",
            "model",
            "openTask",
            "pendingAsk",
            "projectId",
            "projectPath",
            "provider",
            "state",
            "workspaceState"
        ],
        "P1.6 sidebar: no title before a user message; O7 P2: every chat says its kind"
    );
    assert_eq!(chats[0]["projectPath"], f.repo.display().to_string());
    assert_eq!(chats[0]["lastActivityAt"], chats[0]["createdAt"]);
    assert_eq!(chats[0]["mode"], "ask", "P2.4 M1");
    assert_eq!(chats[0]["pendingAsk"], false, "P2.4 A2");
    assert_eq!(chats[0]["openTask"], false, "P2.5 PR1: no message yet");
    assert_eq!(chats[0]["lastSeq"], 0);
    assert_eq!(chats[0]["folder"], f.repo.display().to_string());
    assert!(
        chats[0]["createdAt"]
            .as_str()
            .is_some_and(|s| s.ends_with('Z'))
    );
    assert_eq!(snapshot(&f.repo), before, "P1.2 N1");
}

/// T-P1.4-114 (M1): a folder with a pending ask creates nothing.
#[tokio::test]
async fn t114_pending_ask() {
    let root = Root::new("t114");
    let repo = root.dir("repo");
    root.write("repo/a.txt", "a");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "one"]);
    let d = D::start("t114");
    let mut c = d.client().await;
    let first = c
        .call(
            "chat.create",
            json!({ "folder": repo.display().to_string() }),
        )
        .await;
    assert!(first["result"]["chatId"].is_string(), "{first}");
    std::fs::remove_dir_all(repo.join(".git")).expect("rm .git");
    root.write("repo/b.txt", "b");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "replaced"]);
    let r = c
        .call(
            "chat.create",
            json!({ "folder": repo.display().to_string() }),
        )
        .await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some("projectAskPending"));
    let ask = r["error"]["data"]["askId"].clone();
    assert!(ask.is_string());
    let resolved = c
        .call(
            "project.resolve",
            json!({ "folder": repo.display().to_string() }),
        )
        .await;
    assert_eq!(
        resolved["result"]["askId"], ask,
        "the same pending ask (P1.2 S17)"
    );
    let chats = std::fs::read_dir(d.home().join("chats")).map_or(0, Iterator::count);
    assert_eq!(chats, 1);
}

/// T-P1.4-115: missing folders and files.
#[tokio::test]
async fn t115_bad_folders() {
    let f = F0::new("t115");
    let d = D::start("t115");
    let mut c = d.client().await;
    for (folder, want) in [
        (
            f.root.path.join("nope").display().to_string(),
            "folderNotFound",
        ),
        (f.at("README.md").display().to_string(), "notAFolder"),
    ] {
        let r = c.call("chat.create", json!({ "folder": folder })).await;
        assert_eq!(reason(&r), Some(want), "{r}");
    }
    assert!(
        !d.home().join("chats").exists()
            || std::fs::read_dir(d.home().join("chats")).map_or(0, Iterator::count) == 0
    );
}

/// T-P1.4-116 (R7, S23): the daemon stamps `author`, ignoring client-sent authors; spans are stored exactly.
#[tokio::test]
async fn t116_stamping() {
    let f = F0::new("t116");
    let d = D::start("t116");
    d.tt.push(say("ok"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let spans = json!([
        { "text": "look at ", "origin": "typed" },
        { "text": "fn main(){}\r\n", "origin": "pasted" },
        { "text": " please", "origin": "typed", "author": "model" }
    ]);
    let r = c
        .call(
            "chat.send",
            json!({ "chatId": chat, "message": spans, "author": "system" }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let ev = d.collect(&mut c, &chat).await;
    let want = json!([
        { "text": "look at ", "origin": "typed" },
        { "text": "fn main(){}\r\n", "origin": "pasted" },
        { "text": " please", "origin": "typed" }
    ]);
    assert_eq!(ev[0].1["spans"], want);
    let stored = &d.messages(&chat)[0];
    assert_eq!(stored["author"], "user");
    assert_eq!(stored["spans"], want);
}

/// T-P1.4-117: invalid messages store nothing and open no task.
#[tokio::test]
async fn t117_invalid_messages() {
    let f = F0::new("t117");
    let d = D::start("t117");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    for (i, m) in [
        json!([]),
        json!([{ "text": "", "origin": "typed" }]),
        json!([{ "text": "x", "origin": "dictated" }]),
        json!([{ "text": "x" }]),
        Value::Null,
        json!("hi"),
        json!([{ "text": 5, "origin": "typed" }]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut params = json!({ "chatId": chat });
        if !m.is_null() {
            params["message"] = m.clone();
        }
        let r = c.call("chat.send", params).await;
        assert_eq!(code(&r), Some(-32602), "{i}: {r}");
        assert_eq!(reason(&r), Some("invalidMessage"), "{i}: {r}");
        assert!(
            !r.to_string().contains("dictated"),
            "the error echoes params"
        );
    }
    assert_eq!(d.messages(&chat), [] as [serde_json::Value; 0]);
    assert_eq!(d.tasks(&chat), [] as [serde_json::Value; 0]);
    assert!(d.tt.requests().is_empty());
    assert_eq!(d.meta(&chat)["lastSeq"], 0);
}

/// T-P1.4-118, 155 (H33, H38): unknown and malformed chat ids; an unknown chat is reported before an invalid message.
#[tokio::test]
async fn t118_t155_chat_ids() {
    let d = D::start("t118");
    let mut c = d.ready().await;
    let unknown = "0190abcd-0000-7000-8000-0000000000ef";
    let msg = json!([{ "text": "hi", "origin": "typed" }]);
    let r = c
        .call("chat.send", json!({ "chatId": unknown, "message": msg }))
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    let r = c
        .call("chat.send", json!({ "chatId": unknown, "message": [] }))
        .await;
    assert_eq!(reason(&r), Some("unknownChat"), "H38: {r}");
    let r = c.call("chat.get", json!({ "chatId": unknown })).await;
    assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    for bad in [
        json!("../x"),
        json!(unknown.to_uppercase()),
        json!(""),
        json!(5),
    ] {
        for method in ["chat.send", "chat.get"] {
            let r = c
                .call(method, json!({ "chatId": bad, "message": msg }))
                .await;
            assert_eq!(code(&r), Some(-32602), "{method} {bad}: {r}");
            assert!(
                r["error"].get("data").is_none_or(Value::is_null),
                "H40: a plain -32602 with no data: {method} {bad}: {r}"
            );
        }
    }
    assert!(
        !d.home().join("chats").exists()
            || std::fs::read_dir(d.home().join("chats")).map_or(0, Iterator::count) == 0
    );
}

/// T-P1.4-119: `chatBusy` while a run is going, back-off included; other chats are free, and this one after.
#[tokio::test]
async fn t119_busy() {
    let f = F0::new("t119");
    let d = D::start("t119");
    let g = gate();
    d.tt.push(say("held").with_step(1, Step::Gate(Arc::clone(&g))));
    let mut c = d.ready().await;
    let a = d.create(&mut c, &f.repo).await;
    let b = d.create(&mut c, &f.repo).await;
    let _ = d.send(&mut c, &a, "one").await;
    // P2.2 W1: a run start waits for the workspace check, so b's reply is queued only once a's run has taken the held one.
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !d.messages(&a).iter().any(|m| m["type"] == "messageStarted") {
        assert!(
            std::time::Instant::now() < deadline,
            "a's run never started"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    d.tt.push(say("other"));
    let r = d.send_once(&mut c, &a, "two").await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    let evb = d.run(&mut c, &b, "b").await;
    assert_eq!(
        evb.last().map(|e| e.1["state"].clone()),
        Some(json!("finished"))
    );
    g.add_permits(1);
    let eva = d.collect(&mut c, &a).await;
    assert_eq!(
        eva.iter()
            .filter(|(_, e)| e["type"] == "userMessage")
            .count(),
        1
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    d.tt.push_all([quick_429("0.8s"), say("after")]);
    let _ = d.send(&mut c, &a, "three").await;
    loop {
        let e = c
            .chat_event(&a, Duration::from_secs(10))
            .await
            .expect("event");
        if e["event"]["type"] == "retrying" {
            break;
        }
    }
    let r = d.send_once(&mut c, &a, "four").await;
    assert_eq!(reason(&r), Some("chatBusy"), "during a back-off: {r}");
    let _ = d.collect(&mut c, &a).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    d.tt.push(say("free"));
    let ok = d.send(&mut c, &a, "five").await;
    assert!(ok.get("result").is_some(), "{ok}");
}

/// T-P1.4-141 (M4): only the sender gets the chat's events.
#[tokio::test]
async fn t141_subscription() {
    let f = F0::new("t141");
    let d = D::start("t141");
    d.tt.push_all([say("one"), say("two")]);
    let mut a = d.ready().await;
    let mut b = d.client().await;
    let chat = d.create(&mut a, &f.repo).await;
    let _ = d.run(&mut a, &chat, "from a").await;
    assert!(
        b.quiet(&chat, Duration::from_millis(500)).await,
        "B got A's events"
    );
    let ev = d.run(&mut b, &chat, "from b").await;
    assert_eq!(ev[0].1["type"], "userMessage");
}

/// T-P1.4-156 (M2, T2): once `taskState waiting` arrives the chat is idle, so an immediate `chat.send` is accepted.
#[tokio::test]
async fn t156_free_after_last_event() {
    let f = F0::new("t156");
    let d = D::start("t156");
    for _ in 0..41 {
        d.tt.push(say("ok"));
    }
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "first").await;
    let mut busy = 0;
    let mut running = 0;
    for i in 0..20 {
        if d.meta(&chat)["state"] != "idle" {
            running += 1;
        }
        let r = d.send_once(&mut c, &chat, &format!("next {i}")).await;
        if reason(&r) == Some("chatBusy") {
            busy += 1;
            let _ = d.send(&mut c, &chat, &format!("retry {i}")).await;
        }
        let _ = d.collect(&mut c, &chat).await;
    }
    assert_eq!(
        (busy, running),
        (0, 0),
        "of 20 sends made right after the last event: (refused as chatBusy, meta.json still running)"
    );
}
