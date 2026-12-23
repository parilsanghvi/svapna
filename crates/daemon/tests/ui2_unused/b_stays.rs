//! What stays (UC3, N2): U2-66.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::u::*;

/// The delete answers false and changes nothing: the chat's files, its copy and the list of pending deletes are as they were, and no connection hears of it.
pub async fn stay_put(l: &L, c: &mut Client, chat: &str, at: &str) {
    let (chats, copies) = (l.d.home().join("chats"), l.w.svwt.clone());
    let mut other = l.d.client().await;
    for conn in [&mut *c, &mut other] {
        let _ = heard(conn, chat).await;
    }
    let (was, copy, list) = (snap(&chats), snap(&copies), pending(&l.d));
    assert_eq!(leave(c, chat).await, stays(), "{at}");
    assert_eq!(heard(c, chat).await, [] as [String; 0], "{at}");
    assert_eq!(heard(&mut other, chat).await, [] as [String; 0], "{at}");
    same(&was, &chats, at);
    same(&copy, &copies, at);
    assert_eq!(pending(&l.d), list, "{at}");
}

/// Waits out the look that a run's start takes at a read-only chat's folder, which a Stop doesn't end.
async fn looked_again(c: &mut Client, chat: &str) {
    let end = Instant::now() + Duration::from_secs(60);
    while info(c, chat).await["workspaceState"] == "preparing" {
        assert!(Instant::now() < end, "the folder is still being looked at");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// U2-66: a chat with a message in it stays, whether it was answered, stopped, queued, titleless, sent while the copy was made, or waits for a permission.
#[tokio::test]
async fn u66_a_message_in_it() {
    let l = L::new("u66");
    let mut c = l.d.client().await;

    l.d.tt.push(say("ok"));
    let (chat, _) = copied(&l, &mut c).await;
    went_well(&send(&mut c, &chat, "hello").await);
    idle(&mut c, &chat).await;
    stay_put(&l, &mut c, &chat, "one message").await;

    let (chat, _) = copied(&l, &mut c).await;
    l.d.tt.push(one(
        "run_shell",
        &json!({ "command": "echo x", "description": "Says x" }),
    ));
    went_well(&send(&mut c, &chat, "run it").await);
    until(60, "the prompt", || {
        !of(&l.d.messages(&chat), "permissionAsked").is_empty()
    })
    .await;
    stay_put(&l, &mut c, &chat, "a permission waits").await;

    let hold = gate();
    l.d.tt.push(held(say("never"), &hold));
    let chat = read_only(&l, &mut c).await;
    went_well(&send(&mut c, &chat, "hello").await);
    went_well(&on_chat(&mut c, "chat.cancel", &chat).await);
    idle(&mut c, &chat).await;
    looked_again(&mut c, &chat).await;
    stay_put(&l, &mut c, &chat, "stopped at once").await;
    open(&hold);

    let chat = read_only(&l, &mut c).await;
    l.d.tt.push(say("ok"));
    let r = send(&mut c, &chat, "\u{202e}\u{202d}\u{2066}").await;
    if r.get("result").is_some() {
        idle(&mut c, &chat).await;
        stay_put(&l, &mut c, &chat, "only bidi characters").await;
    }
}

/// U2-66: a message sent or queued while the copy is made keeps the chat, and the copy goes on to `ready`.
#[tokio::test]
async fn u66_a_message_while_it_copies() {
    let l = L::new("u66p");
    let mut c = l.d.client().await;
    for queued in [false, true] {
        let hold = Hold::new(&l.w.repo, 30);
        let (chat, _) = new_chat(&mut c, &l.w.repo).await;
        l.d.tt.push(say("ok"));
        let r = if queued {
            queue(&mut c, &chat, "hello").await
        } else {
            send(&mut c, &chat, "hello").await
        };
        went_well(&r);
        assert_eq!(leave(&mut c, &chat).await, stays(), "queued: {queued}");
        let preparing = || ws(&l.d, &chat).as_deref() == Some("preparing");
        until(10, "the copy is still being made", preparing).await;
        hold.release();
        assert_eq!(settled(&l.d, &chat).await, "ready", "queued: {queued}");
        until(60, "the answer", || {
            !of(&l.d.messages(&chat), "messageEnded").is_empty()
        })
        .await;
        idle(&mut c, &chat).await;
        assert!(is_listed(&mut c, &chat).await);
    }
}

/// U2-66: another window that has the chat open keeps it, also while its copy is made, which goes on.
#[tokio::test]
async fn u66_another_window_has_it() {
    let l = L::new("u66o");
    let mut c = l.d.client().await;
    let mut other = l.d.client().await;
    let (chat, _) = copied(&l, &mut c).await;
    went_well(&subscribe(&mut other, &chat).await);
    stay_put(&l, &mut c, &chat, "another window").await;

    let hold = Hold::new(&l.w.repo, 30);
    let (chat, _) = new_chat(&mut c, &l.w.repo).await;
    went_well(&subscribe(&mut other, &chat).await);
    assert_eq!(leave(&mut c, &chat).await, stays());
    hold.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");
}

/// U2-66: a chat that isn't there answers the same false, and a malformed id is still an error.
#[tokio::test]
async fn u66_no_such_chat() {
    let l = L::new("u66n");
    let mut c = l.d.client().await;
    assert_eq!(leave(&mut c, UNKNOWN).await, stays());
    let chat = read_only(&l, &mut c).await;
    assert_eq!(leave(&mut c, &chat).await["deleted"], true);
    assert_eq!(leave(&mut c, &chat).await, stays(), "already gone");
    for bad in ["", "NOT-A-UUID", "..\\x"] {
        let r = c.call("chat.delete", if_unused(bad)).await;
        assert_eq!(code(&r), Some(-32602), "{bad:?}: {r}");
        assert_eq!(reason(&r), None, "{bad:?}: {r}");
    }
}

/// U2-66 (Q3): with its meta, a line of its records or its queue unreadable, or with a queue that holds a message, the chat stays and the file is neither repaired nor moved.
#[tokio::test]
async fn u66_files_that_cannot_be_read() {
    let l = L::new("u66f");
    let mut c = l.d.client().await;
    let waits = json!({
        "v": 1,
        "pending": [],
        "returned": [{ "queueId": UNKNOWN, "spans": spans("later") }],
    });
    let good = "{\"v\":1,\"seq\":1,\"type\":\"modeChanged\",\"mode\":\"ask\",\"by\":\"user\"}";
    let broken = format!("{good}\n{{\"v\":1,\"seq\":2,\"ty\n{good}\n");
    for (name, file, text) in [
        ("meta damaged", "meta.json", "{\"v\":1,".to_owned()),
        ("a broken line", "messages.jsonl", broken),
        (
            "a queue that isn't JSON",
            "queue.json",
            "not json".to_owned(),
        ),
        (
            "a newer queue",
            "queue.json",
            "{\"v\":2,\"pending\":[],\"returned\":[]}".to_owned(),
        ),
        ("a returned message", "queue.json", waits.to_string()),
    ] {
        let (chat, _) = copied(&l, &mut c).await;
        std::fs::write(l.d.chat_dir(&chat).join(file), text).expect(name);
        stay_put(&l, &mut c, &chat, name).await;
    }

    let (chat, _) = copied(&l, &mut c).await;
    let file = l.d.chat_dir(&chat).join("queue.json");
    std::fs::write(&file, "{\"v\":1,\"pending\":[],\"returned\":[]}").expect("a queue");
    let held = lock(&file);
    assert_eq!(leave(&mut c, &chat).await, stays(), "a held queue");
    drop(held);
    assert!(file.exists());
    assert!(is_listed(&mut c, &chat).await);
}

/// Opens a file so that no other program can.
pub fn lock(file: &Path) -> std::fs::File {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(file)
        .expect("lock")
}
