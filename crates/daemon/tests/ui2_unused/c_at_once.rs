//! The delete against another call at the same moment (UC3, N2): U2-67, 68 and 73.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::u::*;

fn rounds() -> usize {
    if full() { 200 } else { 40 }
}

fn message(method: &str, chat: &str) -> (&'static str, Value) {
    if method == "chat.queue" {
        (
            "chat.queue",
            json!({ "chatId": chat, "spans": spans("hello") }),
        )
    } else {
        (
            "chat.send",
            json!({ "chatId": chat, "message": spans("hello") }),
        )
    }
}

/// Either the message went in and the chat is there with it, or the chat is gone and the message got `unknownChat`; answers whether it is gone.
async fn one_of_two(l: &L, c: &mut Client, chat: &str, sent: &Value, left: &Value) -> bool {
    let gone = left["result"]["deleted"] == true;
    let went = sent.get("result").is_some();
    assert!(gone != went, "{sent} and {left}");
    if gone {
        assert_eq!(reason(sent), Some("unknownChat"), "{sent}");
        assert!(!l.d.chat_dir(chat).exists(), "{chat} left a folder");
        assert!(!is_listed(c, chat).await);
    } else {
        assert_eq!(left["result"], stays(), "{left}");
        until(60, "the message is stored", || {
            !of(&l.d.messages(chat), "userMessage").is_empty()
        })
        .await;
        idle(c, chat).await;
        let told = of(&l.d.messages(chat), "userMessage").len();
        assert_eq!(told, 1, "{chat} lost its message");
    }
    gone
}

/// No folder, run or meter row of a chat that is gone (Q4).
fn no_trace(l: &L, gone: &BTreeSet<String>) {
    let dirs = chat_dirs(&l.d);
    assert!(dirs.iter().all(|d| !gone.contains(d)), "{dirs:?}");
    for row in l.d.meter() {
        let chat = row["chatId"].as_str().unwrap_or_default();
        assert!(!gone.contains(chat), "{row}");
    }
}

/// U2-67: on one connection a message sent first always wins; on two, exactly one of the message and the delete does, and nothing of a dead chat is left.
#[tokio::test]
async fn u67_a_message_against_the_delete() {
    let l = L::new("u67");
    l.d.tt.route(|_| Some(say("ok")));
    let mut c = l.d.client().await;
    let mut one = Raw::new(&l.d).await;
    let mut two = Raw::new(&l.d).await;
    let mut gone = BTreeSet::new();
    for method in ["chat.send", "chat.queue"] {
        for _ in 0..rounds() {
            let chat = read_only(&l, &mut c).await;
            went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
            let (name, params) = message(method, &chat);
            let calls = [(name, params), ("chat.delete", if_unused(&chat))];
            let r = one.all(&calls).await;
            let dead = one_of_two(&l, &mut c, &chat, &r[0], &r[1]).await;
            assert!(!dead, "{method}: sent first, and lost: {r:?}");

            let chat = read_only(&l, &mut c).await;
            went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
            let calls = [message(method, &chat)];
            let delete = [("chat.delete", if_unused(&chat))];
            let (sent, left) = tokio::join!(one.all(&calls), two.all(&delete));
            if one_of_two(&l, &mut c, &chat, &sent[0], &left[0]).await {
                gone.insert(chat);
            }
        }
    }
    no_trace(&l, &gone);
}

/// U2-67: the same while the copy is being made.
#[tokio::test]
async fn u67_while_it_copies() {
    let l = L::new("u67p");
    l.d.tt.route(|_| Some(say("ok")));
    let mut c = l.d.client().await;
    let mut one = Raw::new(&l.d).await;
    let mut two = Raw::new(&l.d).await;
    let mut gone = BTreeSet::new();
    for round in 0..if full() { 20 } else { 6 } {
        let hold = Hold::new(&l.w.repo, 4);
        let (chat, _) = new_chat(&mut c, &l.w.repo).await;
        went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
        let calls = [message(["chat.send", "chat.queue"][round % 2], &chat)];
        let delete = [("chat.delete", if_unused(&chat))];
        let (sent, left) = tokio::join!(
            async {
                let r = one.all(&calls).await;
                r[0].clone()
            },
            async {
                let r = two.all(&delete).await;
                r[0].clone()
            }
        );
        hold.release();
        if left["result"]["deleted"] == false {
            assert_eq!(settled(&l.d, &chat).await, "ready");
            until(60, "the message is stored", || {
                !of(&l.d.messages(&chat), "userMessage").is_empty()
            })
            .await;
        }
        if one_of_two(&l, &mut c, &chat, &sent, &left).await {
            gone.insert(chat);
        }
    }
    no_trace(&l, &gone);
}

/// U2-68: a subscribe that went in keeps the chat and one that lost gets `unknownChat`; a mode change never brings a chat back; of two deletes one says true.
#[tokio::test]
async fn u68_another_window_against_the_delete() {
    let l = L::new("u68");
    let mut c = l.d.client().await;
    let mut one = Raw::new(&l.d).await;
    let mut two = Raw::new(&l.d).await;
    for _ in 0..rounds() {
        let chat = read_only(&l, &mut c).await;
        went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
        let p = json!({ "chatId": chat, "afterSeq": 0 });
        let delete = [("chat.delete", if_unused(&chat))];
        let subscribe = [("chat.subscribe", p)];
        let (sub, left) = tokio::join!(one.all(&subscribe), two.all(&delete));
        let gone = left[0]["result"]["deleted"] == true;
        let in_it = sub[0].get("result").is_some();
        assert!(gone != in_it, "{sub:?} and {left:?}");
        assert_eq!(is_listed(&mut c, &chat).await, in_it);
        if gone {
            assert_eq!(reason(&sub[0]), Some("unknownChat"), "{sub:?}");
        } else {
            let p = json!({ "chatId": chat });
            went_well(&one.all(&[("chat.unsubscribe", p)]).await[0]);
        }

        let chat = read_only(&l, &mut c).await;
        went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
        let p = json!({ "chatId": chat, "mode": "acceptEdits" });
        let delete = [("chat.delete", if_unused(&chat))];
        let mode = [("chat.setMode", p)];
        let (set, left) = tokio::join!(one.all(&mode), two.all(&delete));
        if left[0]["result"]["deleted"] == true {
            assert!(!is_listed(&mut c, &chat).await, "{set:?} brought it back");
            assert!(!l.d.chat_dir(&chat).exists(), "{set:?} left a folder");
        } else {
            assert_eq!(left[0]["result"], stays(), "{left:?}");
            went_well(&set[0]);
            assert_eq!(info(&mut c, &chat).await["mode"], "acceptEdits");
        }

        let chat = read_only(&l, &mut c).await;
        went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
        let delete = [("chat.delete", if_unused(&chat))];
        let (a, b) = tokio::join!(one.all(&delete), two.all(&delete));
        let mut said = [&a[0]["result"], &b[0]["result"]];
        said.sort_by_key(|r| r["deleted"] == true);
        assert_eq!(*said[0], stays(), "{a:?} and {b:?}");
        assert_eq!(said[1]["deleted"], true, "{a:?} and {b:?}");
        assert!(!is_listed(&mut c, &chat).await);
    }
}

/// U2-73: fifty deletes sent together all go while another chat's answer streams on without a gap, and a new chat can be made meanwhile.
#[tokio::test]
async fn u73_many_at_once() {
    const MANY: usize = 50;
    const WORDS: usize = 40;
    let l = L::new("u73");
    let mut c = l.d.client().await;
    let mut chats = Vec::new();
    for _ in 0..MANY {
        chats.push(read_only(&l, &mut c).await);
    }
    let busy = read_only(&l, &mut c).await;
    let mut chunks: Vec<Value> = (0..WORDS)
        .map(|i| chunk(&[text(&format!("w{i} "))], None))
        .collect();
    chunks.push(chunk(&[], Some("STOP")));
    let mut answer = Reply::sse(&chunks);
    for i in 0..WORDS {
        let wait = Step::Wait(std::time::Duration::from_millis(20));
        answer = answer.with_step(2 * i + 1, wait);
    }
    l.d.tt.push(answer);
    went_well(&send(&mut c, &busy, "hello").await);
    until(30, "the answer streams", || {
        !of(&l.d.messages(&busy), "textDelta").is_empty()
    })
    .await;

    let mut many = Raw::new(&l.d).await;
    for chat in &chats {
        went_well(&on_chat(&mut c, "chat.unsubscribe", chat).await);
    }
    let calls: Vec<(&str, Value)> = chats
        .iter()
        .map(|chat| ("chat.delete", if_unused(chat)))
        .collect();
    let mut other = l.d.client().await;
    let (gone, made) = tokio::join!(many.all(&calls), new_chat(&mut other, &l.w.plain));
    for r in &gone {
        assert_eq!(r["result"]["deleted"], true, "{r}");
    }
    let ev = l.d.collect(&mut c, &busy).await;
    let seqs: Vec<u64> = ev.iter().map(|(seq, _)| *seq).collect();
    let want: Vec<u64> = (1..=seqs.len() as u64).collect();
    assert_eq!(seqs, want, "an event is missing");
    let last = of(&l.d.messages(&busy), "partEnd").pop().expect("partEnd");
    assert!(last["text"].as_str().expect("text").ends_with("w39 "));
    let left: Vec<Value> = listed(&mut c).await;
    let left: BTreeSet<&str> = left.iter().filter_map(|i| i["chatId"].as_str()).collect();
    assert_eq!(left, BTreeSet::from([busy.as_str(), made.0.as_str()]));
}
