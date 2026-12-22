//! Stop, delete and restart around the ignored copy: T-O2-53, 23, daemon half.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::h::*;

/// Opens a file so no one else can read it: the copy retries it for 2 seconds, then skips it (P2.2 C3).
pub fn lock(path: &Path) -> std::fs::File {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).share_mode(0).open(path).expect("lock")
}

/// Waits until the chat's staging folder holds a file or the clone its first copied file, so the copy has started.
pub async fn copying_now(w: &World, chat: &str) {
    let first = w.svwt.join(short(chat)).join("t-a/1");
    let end = Instant::now() + Duration::from_secs(60);
    while !first.exists() {
        assert!(Instant::now() < end, "the copy never started");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// T-O2-53: with no run, `chat.cancel` during the ignored copy is `notRunning` and the copy goes on; `chat.delete` then stops it and takes the clone and staging folders with it (R1, SQ7, X1).
#[tokio::test]
async fn t53_cancel_and_delete() {
    let w = world("t53");
    put(&w.repo, "t-a/1", "1\n");
    put(&w.repo, "t-a/2", "2\n");
    put(&w.repo, "t-a/3", "3\n");
    put(&w.repo, "t-b/1", "1\n");
    let d = daemon(&w, "t53", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    accept(&d, &mut c, &first.project, &copying(&["t-a/", "t-b/"])).await;
    let held = [lock(&w.repo.join("t-a/2")), lock(&w.repo.join("t-a/3"))];

    let (stopped, _) = new_chat(&mut c, &w.repo).await;
    copying_now(&w, &stopped).await;
    let r = c.call("chat.cancel", json!({ "chatId": stopped })).await;
    assert_eq!(reason(&r), Some("notRunning"), "{r}");
    let note = notes(&mut c, &stopped).await.pop().expect("a note");
    assert_eq!(note["state"], "ready", "{note}");
    let skips = json!([
        { "path": "t-a/2", "reason": "locked" },
        { "path": "t-a/3", "reason": "locked" },
    ]);
    assert_eq!(note["report"]["ignored"]["skipped"], skips);
    let r = c.call("chat.cancel", json!({ "chatId": stopped })).await;
    assert_eq!(reason(&r), Some("notRunning"), "{r}");

    let (deleted, _) = new_chat(&mut c, &w.repo).await;
    copying_now(&w, &deleted).await;
    let r = c.call("chat.delete", json!({ "chatId": deleted })).await;
    assert!(r.get("result").is_some(), "{r}");
    drop(held);
    let mut left = [short(&first.id), short(&stopped)];
    left.sort_unstable();
    assert!(clones(&w).iter().eq(left), "{:?}", clones(&w));
    assert!(!d.chat_dir(&deleted).exists());
}

/// T-O2-21, 23: a home as a kill during the copy leaves it: the next start fails the attempt and deletes both folders, and the next message copies again with the config of then (L2, Y9).
#[tokio::test]
async fn t21_start_after_a_kill() {
    let w = world("t21");
    put(&w.repo, "t-a/1", "1\n");
    put(&w.repo, "t-a/2", "2\n");
    let d = daemon(&w, "t21", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    accept(&d, &mut c, &first.project, &copying(&["t-a/"])).await;
    let held = lock(&w.repo.join("t-a/2"));
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    copying_now(&w, &chat).await;
    let image = crate::h24::crash_image(&d, "o2-t21");
    let note = notes(&mut c, &chat).await.pop().expect("a note");
    assert_eq!(note["state"], "ready", "{note}");
    drop(held);
    let staging = w.svwt.join(format!("{}.copy", short(&chat)));
    put(&staging, "half.tmp", "half\n");
    let d2 = crate::h24::start_image(&w, image, &d, &Opts::default());
    let mut c2 = d2.ready().await;
    let record = || {
        let bytes = std::fs::read(d2.chat_dir(&chat).join("workspace.json")).expect("record");
        serde_json::from_slice::<serde_json::Value>(&bytes).expect("json")
    };
    let failed = record();
    assert_eq!(
        (&failed["state"], &failed["attempts"]),
        (&json!("failed"), &json!(1))
    );
    let end = Instant::now() + Duration::from_secs(30);
    while clones(&w).len() > 1 {
        assert!(Instant::now() < end, "left: {:?}", clones(&w));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(clones(&w).contains(short(&first.id)));
    d2.tt.push(say("ok"));
    d2.run(&mut c2, &chat, "hi").await;
    assert_eq!(record()["state"], "ready");
    assert_eq!(record()["copiedItems"], json!(["t-a"]));
    assert!(w.svwt.join(short(&chat)).join("t-a/2").is_file());
}
