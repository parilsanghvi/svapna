//! A refusal that repeats the last one sends no event, and start-up repair emits only events a later record doesn't cover: T-P2.8-41, 46, 49 to 53 over the pipe (R1.1 to R1.4).

use std::cell::Cell;
use std::path::Path;

use serde_json::{Value, json};

use crate::a_daemon::{bb_events, drain, file, go, ids, open_edit, world8};
use crate::h::*;

fn user_a(w: &World, text: &str) {
    std::fs::write(w.repo.join("src").join("a.txt"), text).expect("user edit");
}

fn original_a(w: &World) -> String {
    let text = gout(&w.repo, &["show", "HEAD:src/a.txt"]);
    format!("{}\n", text.trim_end())
}

/// REF-CS over the pipe: a task edits `src/a.txt`, the user changes it, then the task finishes; the automatic bring-back is refused.
async fn ref_cs(d: &D, a: &mut Client, w: &World, chat: &str) -> String {
    let t = open_edit(d, a, chat, ed("src/a.txt", "a2", "A2")).await;
    user_a(w, "user\n");
    d.tt.push(calls(&[finish("a")]));
    let _ = go(d, a, chat).await;
    eventually("the first refusal", || {
        recs(d, chat, "taskBringBackHeld")
            .iter()
            .any(|r| ids(r) == [t.clone()])
    })
    .await;
    t
}

async fn click(a: &mut Client, chat: &str) -> Value {
    act(a, "bringBack", chat).await
}

fn counts(d: &D, chat: &str) -> (usize, usize, usize) {
    (
        d.tasks(chat).len(),
        d.messages(chat).len(),
        bb_events(d, chat).len(),
    )
}

/// T-P2.8-41, 49: a click that repeats the stored refusal answers it, stores nothing and sends nothing.
#[tokio::test]
async fn t49_suppressed_click_answers_and_is_silent() {
    let w = world8("p28-r49");
    let d = start(&w, "p28-r49", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    drain(&mut a, &chat).await;
    let sub = b
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(sub.get("result").is_some(), "{sub}");
    drain(&mut b, &chat).await;
    let before = counts(&d, &chat);
    for who in [0, 1, 0] {
        let client = if who == 0 { &mut a } else { &mut b };
        let r = click(client, &chat).await;
        assert_eq!(r["result"]["taskIds"], json!([t1]), "{r}");
        assert_eq!(r["result"]["broughtBack"], json!(false), "{r}");
        assert_eq!(r["result"]["reason"], json!("clash"), "{r}");
    }
    assert_eq!(counts(&d, &chat), before, "nothing stored");
    assert!(
        a.chat_event(&chat, std::time::Duration::from_millis(500))
            .await
            .is_none()
    );
    assert!(
        b.chat_event(&chat, std::time::Duration::from_millis(500))
            .await
            .is_none()
    );
    assert_eq!(recs(&d, &chat, "taskBringBackHeld").len(), 1);
    assert_eq!(file(&w, "src/a.txt").as_deref(), Some("user\n"));
    user_a(&w, &original_a(&w));
    let r = click(&mut a, &chat).await;
    assert_eq!(r["result"]["broughtBack"], json!(true), "{r}");
    let mut seen = Vec::new();
    while let Some(n) = b.chat_event(&chat, std::time::Duration::from_secs(3)).await {
        seen.push(n["event"]["type"].as_str().unwrap_or_default().to_owned());
        if n["event"]["type"] == "taskBroughtBack" {
            break;
        }
    }
    assert_eq!(
        seen.last().map(String::as_str),
        Some("taskBroughtBack"),
        "b is subscribed: it got the final event {seen:?}"
    );
}

/// T-P2.8-46: a task waiting behind the held one stores its own refusal; the click for the set is stored once.
#[tokio::test]
async fn t46_different_set_over_the_pipe() {
    let w = world8("p28-r46");
    let d = start(&w, "p28-r46", &Opts::default());
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    d.tt.push(calls(&[wr("two.txt", "2"), finish("two")]));
    let ev = go(&d, &mut a, &chat).await;
    let t2 = task_of(&ev);
    eventually("the second refusal", || {
        recs(&d, &chat, "taskBringBackHeld").len() == 2
    })
    .await;
    drain(&mut a, &chat).await;
    let r = click(&mut a, &chat).await;
    assert_eq!(r["result"]["taskIds"], json!([t1, t2]), "{r}");
    assert_eq!(recs(&d, &chat, "taskBringBackHeld").len(), 3);
    let again = click(&mut a, &chat).await;
    assert_eq!(again["result"], r["result"]);
    assert_eq!(recs(&d, &chat, "taskBringBackHeld").len(), 3);
}

fn rewrite_messages(home: &Path, chat: &str, f: impl Fn(Vec<Value>) -> Vec<Value>) {
    let p = home.join("chats").join(chat).join("messages.jsonl");
    let rows = f(crate::support::jsonl(&p));
    let last = rows.last().and_then(|r| r["seq"].as_u64()).unwrap_or(0);
    std::fs::write(
        &p,
        rows.iter().map(|l| format!("{l}\n")).collect::<String>(),
    )
    .expect("messages");
    set_meta_last_seq(home, chat, last);
}

fn is_bb(r: &Value) -> bool {
    matches!(
        r["type"].as_str(),
        Some("taskBroughtBack" | "taskBringBackHeld")
    )
}

/// T-P2.8-50 a, 52 a: a held record whose event was lost is emitted at start, once; a matching event emits nothing.
#[tokio::test]
async fn t50_lost_held_event_replays_once() {
    let w = world8("p28-r50");
    let opts = Opts::default();
    let d = start(&w, "p28-r50", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    drop(a);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        keep_messages(home, &id, |r| !is_bb(r));
    })
    .await;
    assert_eq!(
        bb_events(&d, &chat),
        vec![("taskBringBackHeld".to_owned(), vec![t1.clone()])]
    );
    let ev = recs(&d, &chat, "taskBringBackHeld").pop().expect("event");
    assert_eq!(ev["reason"], json!("clash"));
    assert_eq!(ev["paths"], json!(["src/a.txt"]));
    assert_eq!((&ev["total"], &ev["others"]), (&json!(1), &json!(0)));
    assert_eq!(ev["clashes"][0]["path"], json!("src/a.txt"));
    assert_eq!(ev["clashes"][0]["kind"], json!("changed"));
    assert!(ev["clashes"][0]["mine"].is_string() && ev["clashes"][0]["theirs"].is_string());
    let n = counts(&d, &chat);
    let d = restart(&w, d, &opts).await;
    assert_eq!(counts(&d, &chat), n, "52 a: a second restart emits nothing");
}

/// T-P2.8-51 (R1.3): events missing for two sets come back in `tasks.jsonl` order; a lost [T1] held event never replays once [T1, T2] was brought back.
#[tokio::test]
async fn t51_order_and_superseded_events() {
    let w = world8("p28-r51");
    let opts = Opts::default();
    let d = start(&w, "p28-r51", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    d.tt.push(calls(&[wr("two.txt", "2"), finish("two")]));
    let ev = go(&d, &mut a, &chat).await;
    let t2 = task_of(&ev);
    eventually("the second refusal", || {
        recs(&d, &chat, "taskBringBackHeld").len() == 2
    })
    .await;
    drop(a);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        keep_messages(home, &id, |r| !is_bb(r));
    })
    .await;
    assert_eq!(
        bb_events(&d, &chat),
        vec![
            ("taskBringBackHeld".to_owned(), vec![t1.clone()]),
            ("taskBringBackHeld".to_owned(), vec![t2.clone()]),
        ],
        "tasks.jsonl order"
    );
    user_a(&w, &original_a(&w));
    let mut a = d.client().await;
    let r = click(&mut a, &chat).await;
    assert_eq!(r["result"]["broughtBack"], json!(true), "{r}");
    drop(a);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        keep_messages(home, &id, |r| !is_bb(r));
    })
    .await;
    assert_eq!(
        bb_events(&d, &chat),
        vec![("taskBroughtBack".to_owned(), vec![t1, t2])],
        "the lost held events of [T1] and [T2] never replay"
    );
}

/// T-P2.8-52 e: an event that differs from the record in one field is emitted again, equal to the record.
#[tokio::test]
async fn t52_differing_event_is_emitted() {
    let w = world8("p28-r52");
    let opts = Opts::default();
    let d = start(&w, "p28-r52", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    drop(a);
    let id = chat.clone();
    let seen = Cell::new(0);
    let d = crash_at(&w, d, &opts, |home: &Path| {
        rewrite_messages(home, &id, |rows| {
            rows.into_iter()
                .map(|mut r| {
                    if r["type"] == "taskBringBackHeld" {
                        r["paths"] = json!(["src/other.txt"]);
                        seen.set(seen.get() + 1);
                    }
                    r
                })
                .collect()
        });
    })
    .await;
    assert_eq!(seen.get(), 1);
    let held = recs(&d, &chat, "taskBringBackHeld");
    assert_eq!(held.len(), 2, "one more event");
    assert_eq!(held[1]["paths"], json!(["src/a.txt"]));
    assert_eq!(ids(&held[1]), vec![t1]);
}

/// T-P2.8-53 (R1.4): duplicate records and events already stored stay, a restart adds nothing, and a click that repeats is silent.
#[tokio::test]
async fn t53_duplicates_stay() {
    let w = world8("p28-r53");
    let opts = Opts::default();
    let d = start(&w, "p28-r53", &opts);
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    let t1 = ref_cs(&d, &mut a, &w, &chat).await;
    drop(a);
    let id = chat.clone();
    let d = crash_at(&w, d, &opts, |home: &Path| {
        let tasks = home.join("chats").join(&id).join("tasks.jsonl");
        let rows = crate::support::jsonl(&tasks);
        let held = rows
            .iter()
            .rfind(|r| r["type"] == "bringBackHeld")
            .cloned()
            .expect("held record");
        let mut text = std::fs::read_to_string(&tasks).expect("tasks");
        for _ in 0..2 {
            text.push_str(&format!("{held}\n"));
        }
        std::fs::write(&tasks, text).expect("tasks");
        rewrite_messages(home, &id, |mut rows| {
            let last = rows.iter().rfind(|r| r["type"] == "taskBringBackHeld");
            let mut dup = last.cloned().expect("held event");
            for _ in 0..2 {
                let seq = rows.last().and_then(|r| r["seq"].as_u64()).unwrap_or(0) + 1;
                dup["seq"] = json!(seq);
                rows.push(dup.clone());
            }
            rows
        });
    })
    .await;
    assert_eq!(trecs(&d, &chat, "bringBackHeld").len(), 3);
    assert_eq!(recs(&d, &chat, "taskBringBackHeld").len(), 3);
    let mut a = d.client().await;
    let n = counts(&d, &chat);
    let r = click(&mut a, &chat).await;
    assert_eq!(r["result"]["taskIds"], json!([t1]), "{r}");
    assert_eq!(r["result"]["broughtBack"], json!(false), "{r}");
    assert_eq!(counts(&d, &chat), n, "a click that repeats stores nothing");
}
