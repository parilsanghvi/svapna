//! The daemon side of P2.8: T-P2.8-01 b, 03, 05, 07, 29 (start-up repair and missing events), 33 (chat.delete) and 36; T-P1.6-224 (the repair is not activity).

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

pub async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

pub fn ids(v: &Value) -> Vec<String> {
    v["taskIds"].as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    })
}

/// The chat's stored bring-back events, as (type, taskIds).
pub fn bb_events(d: &D, chat: &str) -> Vec<(String, Vec<String>)> {
    d.messages(chat)
        .into_iter()
        .filter(|r| {
            matches!(
                r["type"].as_str(),
                Some("taskBroughtBack" | "taskBringBackHeld")
            )
        })
        .map(|r| (r["type"].as_str().unwrap_or_default().to_owned(), ids(&r)))
        .collect()
}

pub fn file(w: &World, rel: &str) -> Option<String> {
    std::fs::read_to_string(w.repo.join(rel)).ok()
}

/// A turn that writes `rel` and ends without `finish_task`, leaving the task waiting; answers its task id.
async fn waiting_task(d: &D, c: &mut Client, chat: &str, rel: &str, text: &str) -> String {
    drain(c, chat).await;
    d.tt.push_all([calls(&[wr(rel, text)]), say("done editing")]);
    let ev = go(d, c, chat).await;
    task_of(&ev)
}

/// A turn that makes one edit and leaves its task open, since the user's edits before a task are in its copy.
pub async fn open_edit(d: &D, c: &mut Client, chat: &str, edit: Value) -> String {
    drain(c, chat).await;
    d.tt.push_all([calls(&[edit]), say("done editing")]);
    let ev = go(d, c, chat).await;
    task_of(&ev)
}

/// T-P2.8-01 a, b, 03, 07 a, W3: `finish_task` and Mark done bring the task back on their own; Close task waits for `task.bringBack`, whose answer and events follow H3; a second click has nothing to do.
#[tokio::test]
async fn t01_daemon_close_paths() {
    let w = world8("p28-d01");
    let d = start(&w, "p28-d01", &Opts::default());
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let branch = gout(&w.repo, &["symbolic-ref", "--short", "HEAD"]);
    // a: finish_task.
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let ev = go(&d, &mut a, &chat).await;
    let t1 = task_of(&ev);
    eventually("finish_task's bring-back", || {
        bb_events(&d, &chat)
            .iter()
            .any(|(_, i)| i == std::slice::from_ref(&t1))
    })
    .await;
    assert_eq!(file(&w, "one.txt").as_deref(), Some("1"));
    let rec = recs(&d, &chat, "taskBroughtBack").pop().expect("event");
    assert!(
        rec["seq"].as_u64().is_some(),
        "W3: the event has a seq: {rec}"
    );
    assert_eq!(rec["paths"], json!(["one.txt"]));
    assert_eq!(rec["branch"], json!(branch));
    let st = gout(&w.repo, &["status", "--porcelain"]);
    assert!(st.contains("?? one.txt"), "A-1: {st}");
    // b: Mark done, brought back before the answer.
    let t2 = waiting_task(&d, &mut a, &chat, "two.txt", "2").await;
    let r = act(&mut a, "markDone", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(
        file(&w, "two.txt").as_deref(),
        Some("2"),
        "Mark done brought the task back before answering"
    );
    assert_eq!(
        bb_events(&d, &chat).last().map(|e| e.1.clone()),
        Some(vec![t2])
    );
    // c: Close task brings nothing; the click does.
    let t3 = waiting_task(&d, &mut a, &chat, "three.txt", "3").await;
    let r = act(&mut a, "close", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    assert!(
        file(&w, "three.txt").is_none(),
        "A-4: nothing before the click"
    );
    let r = act(&mut a, "bringBack", &chat).await;
    assert_eq!(r["result"]["taskIds"], json!([t3]), "{r}");
    assert_eq!(r["result"]["broughtBack"], json!(true), "{r}");
    assert_eq!(file(&w, "three.txt").as_deref(), Some("3"));
    let r = act(&mut a, "bringBack", &chat).await;
    assert_eq!(reason(&r), Some("noTaskToBringBack"), "{r}");
    // A held task's click answers broughtBack false with the reason.
    let t4 = open_edit(&d, &mut a, &chat, ed("src/a.txt", "a2", "A2")).await;
    std::fs::write(w.repo.join("src").join("a.txt"), "user\n").expect("user edit");
    d.tt.push(calls(&[finish("a")]));
    let _ = go(&d, &mut a, &chat).await;
    eventually("the hold", || {
        bb_events(&d, &chat)
            .iter()
            .any(|(k, i)| k == "taskBringBackHeld" && i == std::slice::from_ref(&t4))
    })
    .await;
    let held = recs(&d, &chat, "taskBringBackHeld").pop().expect("held");
    assert_eq!(held["reason"], json!("clash"));
    assert_eq!(held["paths"], json!(["src/a.txt"]));
    let r = act(&mut a, "bringBack", &chat).await;
    assert_eq!(r["result"]["broughtBack"], json!(false), "{r}");
    assert_eq!(r["result"]["reason"], json!("clash"), "{r}");
    assert_eq!(file(&w, "src/a.txt").as_deref(), Some("user\n"));
}

/// T-P2.8-05, 07: `task.bringBack`'s errors: read-only chat, unknown chat, malformed id, a run going (H3).
#[tokio::test]
async fn t07_bring_back_errors() {
    let w = world8("p28-d07");
    let d = start(&w, "p28-d07", &Opts::default());
    let mut c = d.client().await;
    let (ro, _) = new_chat(&mut c, &w.plain).await;
    assert!(clone_of(&d, &ro).await.is_none());
    assert_eq!(
        reason(&act(&mut c, "bringBack", &ro).await),
        Some("readOnly")
    );
    let unknown = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";
    assert_eq!(
        reason(&act(&mut c, "bringBack", unknown).await),
        Some("unknownChat")
    );
    let r = c
        .call("task.bringBack", json!({ "chatId": "not-an-id" }))
        .await;
    assert!(r.get("error").is_some(), "{r}");
    let (busy, _, _) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("held").with_step(0, Step::Gate(g.clone())));
    let r = d.send(&mut c, &busy, "go").await;
    assert!(r.get("result").is_some());
    eventually("the held call", || d.tt.model_requests().len() > n0).await;
    assert_eq!(
        reason(&act(&mut c, "bringBack", &busy).await),
        Some("chatBusy")
    );
    g.add_permits(1);
    let _ = d.collect(&mut c, &busy).await;
}

/// T-P2.8-29 c (daemon), W5, Q11: a crash after the write and before `broughtBack` is finished at the next start, and its event is stored once.
#[tokio::test]
async fn t29_start_up_repair() {
    let w = world8("p28-d29");
    let opts = Opts::default();
    let d = start(&w, "p28-d29", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let ev = go(&d, &mut a, &chat).await;
    let t1 = task_of(&ev);
    eventually("the bring-back", || {
        !recs(&d, &chat, "taskBroughtBack").is_empty()
    })
    .await;
    drop(a);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        keep_tasks(home, &id, |r| r["type"] != "broughtBack");
        keep_messages(home, &id, |r| r["type"] != "taskBroughtBack");
    })
    .await;
    let brought = trecs(&d, &chat, "broughtBack");
    assert_eq!(brought.len(), 1, "repair stored broughtBack");
    assert_eq!(ids(&brought[0]), vec![t1.clone()]);
    assert_eq!(
        bb_events(&d, &chat),
        vec![("taskBroughtBack".to_owned(), vec![t1])]
    );
    assert_eq!(file(&w, "one.txt").as_deref(), Some("1"));
    let d = restart(&w, d, &opts).await;
    assert_eq!(trecs(&d, &chat, "broughtBack").len(), 1, "repair runs once");
    assert_eq!(recs(&d, &chat, "taskBroughtBack").len(), 1);
}

/// T-P1.6-224 (sidebar T2; PR 144 review), W5: the start-up bring-back repair stores `taskBroughtBack` but leaves `lastActivityAt` as it was.
#[tokio::test]
async fn t29_bring_back_repair_keeps_last_activity() {
    let w = world8("p28-d29la");
    let opts = Opts::default();
    let d = start(&w, "p28-d29la", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let _ = go(&d, &mut a, &chat).await;
    eventually("the bring-back", || {
        !recs(&d, &chat, "taskBroughtBack").is_empty()
    })
    .await;
    drop(a);
    let id = chat.clone();
    let old = "2026-01-02T03:04:05.000Z";
    let d = crash_at(&w, d, &opts, |home: &Path| {
        keep_tasks(home, &id, |r| r["type"] != "broughtBack");
        keep_messages(home, &id, |r| r["type"] != "taskBroughtBack");
        let m = home.join("chats").join(&id).join("meta.json");
        let mut meta: Value =
            serde_json::from_str(&std::fs::read_to_string(&m).expect("meta")).expect("json");
        meta["lastActivityAt"] = json!(old);
        std::fs::write(&m, meta.to_string()).expect("meta");
    })
    .await;
    assert_eq!(recs(&d, &chat, "taskBroughtBack").len(), 1, "repaired");
    let mut c = d.client().await;
    let list = c.call("chat.list", json!({})).await;
    let info = list["result"]["chats"]
        .as_array()
        .and_then(|l| l.iter().find(|x| x["chatId"] == chat))
        .cloned()
        .unwrap_or_else(|| panic!("{list}"));
    assert_eq!(info["lastActivityAt"], old, "{info}");
    let meta: Value = serde_json::from_str(
        &std::fs::read_to_string(d.home().join("chats").join(&chat).join("meta.json"))
            .expect("meta"),
    )
    .expect("json");
    assert_eq!(meta["lastActivityAt"], old, "{meta}");
}

/// T-P2.8-33 a (daemon), X1, A-8: deleting a chat whose tasks were all brought back deletes its clone; a held task keeps it.
#[tokio::test]
async fn t33_delete_after_bring_back() {
    let w = world8("p28-d33");
    let d = start(&w, "p28-d33", &Opts::default());
    let mut a = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let _ = go(&d, &mut a, &chat).await;
    eventually("the bring-back", || {
        !recs(&d, &chat, "taskBroughtBack").is_empty()
    })
    .await;
    let r = a.call("chat.delete", json!({ "chatId": chat })).await;
    assert_eq!(r["result"]["cloneDeleted"], json!(true), "{r}");
    assert!(!clone.exists());

    let (kept, _, kept_clone) = clone_chat(&d, &mut a, &w).await;
    open_edit(&d, &mut a, &kept, ed("src/b.txt", "b2", "B2")).await;
    std::fs::write(w.repo.join("src").join("b.txt"), "user\n").expect("user edit");
    d.tt.push(calls(&[finish("b")]));
    let _ = go(&d, &mut a, &kept).await;
    eventually("the hold", || {
        !recs(&d, &kept, "taskBringBackHeld").is_empty()
    })
    .await;
    let r = a.call("chat.delete", json!({ "chatId": kept })).await;
    assert_eq!(r["result"]["cloneDeleted"], json!(false), "{r}");
    assert!(kept_clone.exists());
}

/// T-P2.8-36: a task held for its risky path stays held through a later task's close and a restart; the click asks for its card, and only the answer brings both (N3, B2; O6 S4, S5, U5).
#[tokio::test]
async fn t36_only_the_answer() {
    let w = world8("p28-d36");
    let opts = Opts::default();
    let d = start(&w, "p28-d36", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let mut tasks = Vec::new();
    for (path, text) in [(".husky/pre-commit", "x"), ("two.txt", "2")] {
        d.tt.push(calls(&[wr(path, text), finish("did it")]));
        let ev = go(&d, &mut a, &chat).await;
        tasks.push(task_of(&ev));
        eventually("the card", || {
            recs(&d, &chat, "reviewCard").len() == tasks.len()
        })
        .await;
    }
    assert!(recs(&d, &chat, "taskBringBackHeld").is_empty(), "O6 S5");
    let card = recs(&d, &chat, "reviewCard")[1].clone();
    assert_eq!(card["taskIds"], json!(tasks));
    drop(a);
    let d = restart(&w, d, &opts).await;
    let mut b = d.client().await;
    let r = act(&mut b, "bringBack", &chat).await;
    assert_eq!(
        r["result"],
        json!({ "taskIds": tasks, "broughtBack": false, "reviewCardId": card["cardId"] })
    );
    assert!(file(&w, ".husky/pre-commit").is_none() && file(&w, "two.txt").is_none());
    let answer = json!({ "chatId": chat, "cardId": card["cardId"], "answer": "bringBack" });
    let r = b.call("review.answer", answer).await;
    assert_eq!(
        r["result"],
        json!({ "taskIds": tasks, "broughtBack": true })
    );
    assert_eq!(file(&w, ".husky/pre-commit").as_deref(), Some("x"));
    assert_eq!(file(&w, "two.txt").as_deref(), Some("2"));
}

/// P2.5's world without its `core.hooksPath`, so tasks come back.
pub fn world8(label: &str) -> World {
    let w = world(label);
    gout(&w.repo, &["config", "--unset", "core.hooksPath"]);
    w
}

/// Reads off the events still queued for `chat`, such as a bring-back's that follows a run.
pub async fn drain(c: &mut Client, chat: &str) {
    while c
        .chat_event(chat, std::time::Duration::from_millis(300))
        .await
        .is_some()
    {}
}
