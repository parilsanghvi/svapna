//! `waitsFor` `bringBack` (CE5): T-POL3-25, 27 and 28.

use std::path::Path;

use serde_json::json;

use crate::x::*;

/// T-POL3-25, 27: a clash waits, through a restart, a new message and a press that clashes again, until the changes are in the folder.
#[tokio::test]
async fn t25_a_clash() {
    let l = L::new("p25c").await;
    let mut w = Watch::new(&l.g.d).await;
    assert_eq!(listed(&l).await, None);
    l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    assert_eq!(l.trail(), ["held clash"]);
    w.says(&l, 0, BRING, "held").await;
    drop(w);
    let l = stays(l, BRING, "held").await;

    let mut w = Watch::new(&l.g.d).await;
    let from = l.last_seq();
    l.run(vec![say("hello")]).await;
    w.says(&l, from, BRING, "after a message").await;
    drop(w);
    let l = stays(l, BRING, "after a message").await;
    assert_eq!(l.click().await["reason"], "clash");
    let l = stays(l, BRING, "pressed").await;

    l.user(APP, "v1\n");
    let mut w = Watch::new(&l.g.d).await;
    let from = l.last_seq();
    assert_eq!(l.click().await["broughtBack"], true);
    w.says(&l, from, None, "in the folder").await;
    drop(w);
    let l = stays(l, None, "in the folder").await;
    l.audit().await;
}

/// T-POL3-25, 27: another reason waits as a clash does, and a task held behind it (`earlierNotBroughtBack`) changes nothing.
#[tokio::test]
async fn t25_another_reason_and_a_task_behind_it() {
    let l = L::new("p25o").await;
    let mut w = Watch::new(&l.g.d).await;
    let block = NoBackups::new(&l);
    l.done(&[m(APP)]).await;
    assert_eq!(l.trail(), ["held applyFailed"]);
    w.says(&l, 0, BRING, "held").await;
    drop(w);
    let l = stays(l, BRING, "held").await;
    l.done(&[m(README)]).await;
    let trail = ["held applyFailed", "held earlierNotBroughtBack"];
    assert_eq!(l.trail(), trail);
    let l = stays(l, BRING, "one behind it").await;

    drop(block);
    let mut w = Watch::new(&l.g.d).await;
    let from = l.last_seq();
    assert_eq!(l.click().await["broughtBack"], true);
    w.says(&l, from, None, "both in the folder").await;
    drop(w);
    let l = stays(l, None, "both in the folder").await;
    l.audit().await;
}

/// Makes the stored holds of a chat read as held behind an earlier task.
fn behind_another(home: &Path, chat: &str) {
    for name in ["tasks.jsonl", "messages.jsonl"] {
        let path = home.join("chats").join(chat).join(name);
        let mut text = String::new();
        for mut r in jsonl(&path) {
            if r["reason"] == "applyFailed" {
                r["reason"] = json!("earlierNotBroughtBack");
            }
            text.push_str(&format!("{r}\n"));
        }
        std::fs::write(&path, text).expect("records");
    }
}

/// T-POL3-25 (CE5): a hold for `earlierNotBroughtBack` alone isn't one the chat waits for.
#[tokio::test]
async fn t25_behind_another_alone() {
    let l = L::new("p25e").await;
    let block = NoBackups::new(&l);
    l.done(&[m(APP)]).await;
    assert_eq!(listed(&l).await.as_deref(), BRING);
    let l = l.cut(behind_another).await;
    assert_eq!(l.recs("taskBringBackHeld").len(), 1);
    assert_eq!(listed(&l).await, None);
    drop(block);
}

/// T-POL3-28 (CE5): with held changes and a failed check, `bringBack` comes first, and it is what is left once the open task is discarded.
#[tokio::test]
async fn t28_both() {
    let l = L::new("p28b").await;
    let block = NoBackups::new(&l);
    l.done(&[m(APP)]).await;
    fails(&l, &[m(README)]).await;
    let l = stays(l, BRING, "both").await;
    drop(block);
    l.act_ok("discard").await;
    let l = stays(l, BRING, "the held one").await;
    assert_eq!(l.click().await["broughtBack"], true);
    let l = stays(l, None, "neither").await;
    l.audit().await;
}
