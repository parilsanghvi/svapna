//! The queue while a message waits for memory (PN4 with P1.6 Q1, Q2, Q5 and Q7).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::c::C;
use crate::fix::{mem, mem_in_pa};
use crate::support::{Step, gate, say};
use crate::w::*;

pub fn said(w: &W, chat: &str) -> Vec<String> {
    let records = w.d().messages(chat);
    let users = records.iter().filter(|r| r["type"] == "userMessage");
    users
        .map(|r| r["spans"][0]["text"].as_str().expect("text").to_owned())
        .collect()
}

/// The texts in `queue.json`, pending and returned.
fn kept(w: &W, chat: &str) -> Vec<String> {
    let file = w.d().chat_dir(chat).join("queue.json");
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let queue: Value = serde_json::from_str(&text).expect("json");
    texts(&queue)
}

pub fn texts(queue: &Value) -> Vec<String> {
    ["pending", "returned"]
        .iter()
        .flat_map(|list| queue[*list].as_array().cloned().unwrap_or_default())
        .map(|entry| entry["spans"][0]["text"].as_str().expect("text").to_owned())
        .collect()
}

fn set(texts: impl IntoIterator<Item = String>) -> BTreeSet<String> {
    texts.into_iter().collect()
}

/// Queued messages behind a task that has finished, whose next turn waits at memory's check.
pub async fn next_turn(label: &str, queued: &[&str]) -> (W, C, String) {
    let w = W::holding(label, &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    let mut c = w.c().await;
    let open = gate();
    w.tt.push(fin("done").with_step(0, Step::Gate(std::sync::Arc::clone(&open))));
    let sent = c.say(&chat, "first").await;
    c.answer(sent).await;
    until("the first call", || w.tt.model_requests().len() == 1).await;
    for text in queued {
        let queued = c.line_up(&chat, text).await;
        let answer = c.answer(queued).await;
        assert_eq!(answer["result"]["delivered"], json!(false), "{answer}");
    }
    w.steps.hold("check");
    open.add_permits(1);
    w.steps.held("check").await;
    let records = w.d().tasks(&chat);
    let closed = records.iter().any(|r| r["type"] == "finished");
    assert!(closed && w.starts(&chat).len() == 1, "{records:?}");
    assert_eq!(
        said(&w, &chat),
        ["first"],
        "nothing stored before the answer"
    );
    (w, c, chat)
}

/// Q1, PN4: a message queued while the first one waits is queued, and follows it into the same task.
#[tokio::test(flavor = "multi_thread")]
async fn queued_while_a_send_waits() {
    let w = W::holding("send-queue", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    let mut c = w.c().await;
    w.steps.hold("check");
    let sent = c.say(&chat, "first").await;
    w.steps.held("check").await;
    let queued = c.line_up(&chat, "second").await;
    let answer = c.answer(queued).await;
    assert_eq!(answer["result"]["delivered"], json!(false), "{answer}");
    assert_eq!(kept(&w, &chat), ["second"]);
    let after = w.crashed(&Opts::default()).await;
    assert_eq!(kept(&after, &chat), ["second"], "cut off here");
    after.stop().await;
    w.tt.push_all([say("ok"), say("ok")]);
    w.steps.release();
    let answer = c.answer(sent).await;
    assert!(answer.get("result").is_some(), "{answer}");
    until("both runs", || said(&w, &chat).len() == 2).await;
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first", "second"]);
    assert_eq!(kept(&w, &chat), Vec::<String>::new());
    assert_eq!(w.starts(&chat).len(), 1);
    assert_eq!(w.steps.count("check"), 1);
    w.stop().await;
}

/// Q1, PN4: a `chat.queue` in an idle chat opens a task as a send does: it waits, then is answered as delivered.
#[tokio::test(flavor = "multi_thread")]
async fn a_queue_that_opens_a_task() {
    let w = W::holding("queue-opens", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    let mut c = w.c().await;
    w.steps.hold("check");
    let queued = c.line_up(&chat, "first").await;
    w.steps.held("check").await;
    assert_eq!(c.has(queued), None);
    assert_eq!(w.d().messages(&chat), Vec::<Value>::new());
    w.tt.push(say("ok"));
    w.steps.release();
    let answer = c.answer(queued).await;
    assert_eq!(answer["result"]["delivered"], json!(true), "{answer}");
    w.quiet().await;
    assert_eq!(slot(&w.tt.model_requests()[0]), Some(mem_in_pa()));
    assert_eq!(w.sm(&chat)["state"], "ok");
    w.stop().await;
}

/// Q5, PN1: a queued next turn that opens a task has its memory, and its message is still in the queue file while it waits.
#[tokio::test(flavor = "multi_thread")]
async fn a_queued_next_turn_opens_a_task() {
    let (w, _c, chat) = next_turn("next", &["next"]).await;
    let after = w.crashed(&Opts::default()).await;
    assert_eq!(kept(&after, &chat), ["next"], "cut off here");
    after.stop().await;
    w.tt.push(say("ok"));
    w.steps.release();
    until("the next turn", || w.tt.model_requests().len() == 2).await;
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first", "next"]);
    assert_eq!(kept(&w, &chat), Vec::<String>::new());
    assert_eq!(w.starts(&chat).len(), 2);
    assert_eq!(slot(&w.tt.model_requests()[1]), Some(mem_in_pa()));
    w.stop().await;
}

/// Q2, PN4: another message queued while a queued next turn waits doesn't take the first out of the queue, on the wire or on disk, before it is stored.
#[tokio::test(flavor = "multi_thread")]
async fn queued_while_a_queued_turn_waits() {
    let (w, mut c, chat) = next_turn("next-queue", &["next"]).await;
    let queued = c.line_up(&chat, "later").await;
    let answer = c.answer(queued).await;
    assert_eq!(answer["result"]["delivered"], json!(false), "{answer}");
    let after = w.crashed(&Opts::default()).await;
    let whole = set(["first", "next", "later"].map(str::to_owned));
    let survived = set(said(&after, &chat).into_iter().chain(kept(&after, &chat)));
    after.stop().await;
    let told = c.got().into_iter().rev().find(|line| {
        line["method"] == "chat.queueChanged" && line["params"]["chatId"] == chat.as_str()
    });
    w.tt.push_all([say("ok"), say("ok")]);
    w.steps.release();
    until("both messages", || said(&w, &chat).len() == 3).await;
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first", "next", "later"]);
    w.stop().await;
    assert_eq!(survived, whole, "an accepted message was lost");
    let told = told.expect("a queue notice");
    assert_eq!(texts(&told["params"]), ["next", "later"], "{told}");
}

/// Q7, PN4: a Stop while a queued next turn waits calls no model, stores nothing and keeps the message in the queue.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_while_a_queued_turn_waits() {
    let (w, mut c, chat) = next_turn("next-stop", &["next"]).await;
    let stopped = c.on("chat.cancel", &chat).await;
    assert_eq!(stopped["result"], json!({}), "{stopped}");
    w.quiet().await;
    w.steps.release();
    assert_eq!(w.tt.model_requests().len(), 1, "no model call");
    assert_eq!(said(&w, &chat), ["first"]);
    until("the returned message", || kept(&w, &chat) == ["next"]).await;
    assert_eq!(w.starts(&chat).len(), 1);
    w.stop().await;
}
