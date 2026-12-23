//! The pending gate card under many acts, races and beside a review card (GC1): U2-06 to 08.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::l::{L, m};
use crate::w::*;

fn lint() -> ProjectConfig {
    allowing(0, cfg(vec![fail("lint")], vec![]))
}

/// Sends a message whose run ends on a new card.
async fn new_card(g: &G, c: &mut Client, chat: &Chat) {
    let p = json!({ "chatId": chat.id, "message": typed("make a CARD") });
    let r = sent(c, "chat.send", &p).await;
    assert!(r.get("result").is_some(), "{r}");
    idle(c, &chat.id).await;
}

/// `chat.list`'s card for each chat.
async fn cards_listed(c: &mut Client, chats: &[Chat]) -> Vec<Option<String>> {
    let mut out = Vec::new();
    for chat in chats {
        out.push(card_of(&info(c, &chat.id).await));
    }
    out
}

fn cards_stored(g: &G, chats: &[Chat]) -> Vec<Option<String>> {
    chats
        .iter()
        .map(|chat| by_records(&g.d.messages(&chat.id)))
        .collect()
}

/// One random act; whether it fits the chat's state is the daemon's to say.
async fn act_at_random(g: &G, c: &mut Client, chat: &Chat, dice: &mut Dice) -> &'static str {
    let id = json!({ "chatId": chat.id });
    let card = by_records(&g.d.messages(&chat.id));
    if card.is_none() && dice.below(3) > 0 {
        new_card(g, c, chat).await;
        return "a new card";
    }
    let answer = |answer: &str| {
        let card = card.clone().unwrap_or_else(|| chat.id.clone());
        json!({ "chatId": chat.id, "cardId": card, "answer": answer })
    };
    let (what, method, params) = match dice.below(12) {
        0 => ("tryAgain", "gate.answer", answer("tryAgain")),
        1 => ("markDone", "gate.answer", answer("markDone")),
        2 => ("keepWorking", "gate.answer", answer("keepWorking")),
        3 => {
            let p = json!({ "chatId": chat.id, "message": typed("leave it") });
            ("a message", "chat.send", p)
        }
        4 => {
            let p = json!({ "chatId": chat.id, "spans": typed("leave it") });
            ("a queued message", "chat.queue", p)
        }
        5 => ("Mark done", "task.markDone", id),
        6 => ("Close task", "task.close", id),
        7 => ("Discard", "task.discard", id),
        8 => {
            let p = json!({ "chatId": chat.id, "cardId": chat.id, "answer": "markDone" });
            ("an unknown card", "gate.answer", p)
        }
        9 => {
            let mode = ["ask", "acceptEdits"][dice.below(2)];
            let p = json!({ "chatId": chat.id, "mode": mode });
            let r = sent(c, "chat.setMode", &p).await;
            assert!(r.get("result").is_some(), "{r}");
            let p = json!({ "chatId": chat.id, "mode": "acceptEdits" });
            ("a mode", "chat.setMode", p)
        }
        10 => {
            let p = json!({ "chatId": chat.id, "message": [] });
            ("nothing", "chat.send", p)
        }
        _ => ("a Stop", "chat.cancel", id),
    };
    let _ = sent(c, method, &params).await;
    idle(c, &chat.id).await;
    what
}

/// U2-06: over random acts on three chats, with a restart after every tenth, `chat.list` always shows what a plain reading of the records by O3 E9 gives.
#[tokio::test]
async fn u06_rebuilt_equals_live() {
    let mut g = G::with("u06", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut chats = Vec::new();
    for _ in 0..3 {
        chats.push(quiet_chat(&g, &mut c, &lint()).await);
    }
    by_message(&g);
    let mut dice = Dice::new(0x5eed_0006);
    let mut done = Vec::new();
    let mut with_card = 0;
    for step in 1..=if full() { 200 } else { 60 } {
        let n = dice.below(3);
        done.push((n, act_at_random(&g, &mut c, &chats[n], &mut dice).await));
        let listed = cards_listed(&mut c, &chats).await;
        let last = &done[done.len().saturating_sub(10)..];
        assert_eq!(listed, cards_stored(&g, &chats), "{step}: {last:?}");
        with_card += usize::from(listed.iter().any(Option::is_some));
        if step % 10 == 0 {
            still(&g, &chats.iter().collect::<Vec<_>>()).await;
            drop(c);
            g = g.restart(|_| {}).await;
            c = g.d.client().await;
            let again = cards_listed(&mut c, &chats).await;
            assert_eq!(again, listed, "{step}, restarted: {last:?}");
        }
    }
    assert!(with_card > 10, "the acts made few cards: {done:?}");
}

/// Waits until every watcher's last `chat.stateChanged`, `chat.list` and the records name the same card.
async fn agreed(g: &G, c: &mut Client, all: &mut [Watch], chat: &Chat, at: &str) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        idle(c, &chat.id).await;
        let stored = by_records(&g.d.messages(&chat.id));
        let listed = card_of(&info(c, &chat.id).await);
        let mut last = Vec::new();
        for w in all.iter_mut() {
            w.catch_up().await;
            last.push(w.cards(&chat.id).pop().flatten());
        }
        if listed == stored && last.iter().all(|l| *l == stored) {
            return;
        }
        assert!(
            Instant::now() < end,
            "{at}: stored {stored:?}, listed {listed:?}, told {last:?}"
        );
    }
}

/// Every id a watcher saw is a stored card's, and a card is answered once.
#[track_caller]
fn no_stray(g: &G, all: &[Watch], chat: &Chat, at: &str) {
    let stored: Vec<String> = recs(&g.d, &chat.id, "gateCard")
        .iter()
        .map(|r| word(&r["cardId"]))
        .collect();
    for w in all {
        for card in w.cards(&chat.id).into_iter().flatten() {
            assert!(stored.contains(&card), "{at}: {card} was never stored");
        }
    }
    let mut answered: Vec<String> = g.card_answers(chat).into_iter().map(|(c, _)| c).collect();
    let all_answers = answered.len();
    answered.sort();
    answered.dedup();
    assert_eq!(answered.len(), all_answers, "{at}: one answer a card");
}

fn rounds() -> usize {
    if full() { 50 } else { 10 }
}

/// U2-07 a and b: two connections answer the same card differently, or one answers as the other sends a message: the card gets one answer, and every connection, `chat.list` and the records agree at the end.
#[tokio::test]
async fn u07_two_at_once() {
    let g = G::new("u07");
    let mut c = g.d.client().await;
    let mut other = g.d.client().await;
    let mut all = [Watch::new(&g).await, Watch::new(&g).await];
    let chat = quiet_chat(&g, &mut c, &lint()).await;
    by_message(&g);
    for round in 0..rounds() {
        for (first, second) in [
            ("tryAgain", "keepWorking"),
            ("markDone", "tryAgain"),
            ("keepWorking", "a message"),
            ("tryAgain", "a message"),
        ] {
            let at = format!("round {round}, {first} and {second}");
            new_card(&g, &mut c, &chat).await;
            agreed(&g, &mut c, &mut all, &chat, &at).await;
            let card = by_records(&g.d.messages(&chat.id)).expect("a card");
            let answer =
                |answer: &str| json!({ "chatId": chat.id, "cardId": card, "answer": answer });
            let (method, params) = if second == "a message" {
                let p = json!({ "chatId": chat.id, "message": typed("leave it") });
                ("chat.send", p)
            } else {
                ("gate.answer", answer(second))
            };
            let (a, b) = tokio::join!(
                c.call("gate.answer", answer(first)),
                other.call(method, params)
            );
            let won = [&a, &b]
                .iter()
                .filter(|r| r.get("result").is_some())
                .count();
            assert!(won >= 1, "{at}: {a} and {b}");
            if method == "gate.answer" {
                assert_eq!(won, 1, "{at}: {a} and {b}");
            }
            agreed(&g, &mut c, &mut all, &chat, &at).await;
            no_stray(&g, &all, &chat, &at);
            let answers = g.card_answers(&chat);
            let ours: Vec<_> = answers.iter().filter(|(id, _)| *id == card).collect();
            assert_eq!(ours.len(), 1, "{at}: {answers:?}");
        }
    }
}

/// U2-07 c: a message queued as the failing run ends is delivered in place of the card, which no connection then ever sees, or it answers the card.
#[tokio::test]
async fn u07_a_message_as_the_run_ends() {
    let g = G::new("u07q");
    let mut c = g.d.client().await;
    let mut other = g.d.client().await;
    let mut all = [Watch::new(&g).await];
    let chat = quiet_chat(&g, &mut c, &lint()).await;
    by_message(&g);
    let mut dice = Dice::new(0x5eed_0007);
    for round in 0..rounds() {
        let at = format!("round {round}");
        let runs = recs(&g.d, &chat.id, "gateStarted").len();
        let p = json!({ "chatId": chat.id, "message": typed("make a CARD") });
        let r = sent(&mut c, "chat.send", &p).await;
        assert!(r.get("result").is_some(), "{at}: {r}");
        eventually("the checks start", || {
            recs(&g.d, &chat.id, "gateStarted").len() > runs
        })
        .await;
        tokio::time::sleep(Duration::from_millis(dice.below(30) as u64 * 10)).await;
        let p = json!({ "chatId": chat.id, "spans": typed("leave it") });
        let r = sent(&mut other, "chat.queue", &p).await;
        assert!(r.get("result").is_some(), "{at}: {r}");
        let delivered = || {
            let records = g.d.messages(&chat.id);
            let messages = records.iter().filter(|r| r["type"] == "userMessage");
            messages.count() == 2 * (round + 1)
        };
        eventually("the message is delivered", delivered).await;
        agreed(&g, &mut c, &mut all, &chat, &at).await;
        no_stray(&g, &all, &chat, &at);
        assert_eq!(by_records(&g.d.messages(&chat.id)), None, "{at}");
    }
}

/// U2-08: a review card of an earlier task and a gate card of the next one stand beside each other, and answering either leaves the other.
#[tokio::test]
async fn u08_beside_a_review_card() {
    let l = L::new("u08").await;
    l.config(|c| c.gate_retries = 0).await;
    l.done(&[m("src/auth/login.rs")]).await;
    let review = l.card()["cardId"].clone();
    assert!(review.is_string());
    std::fs::write(l.g.mark("fail"), "").expect("fail");
    let mut c = l.g.d.client().await;

    l.run(vec![calls(&[m("src/app.rs"), finish("x")])]).await;
    l.g.d.wait_idle(l.id()).await;
    let gate = l.g.card(l.chat())["cardId"].clone();
    let both = info(&mut c, l.id()).await;
    assert_eq!(both["pendingReviewId"], review, "{both}");
    assert_eq!(both["pendingGateCardId"], gate, "{both}");

    let r = l.g.answer_card(&mut c, l.chat(), "keepWorking").await;
    assert!(r.get("result").is_some(), "{r}");
    let one = info(&mut c, l.id()).await;
    assert_eq!(one["pendingReviewId"], review, "{one}");
    assert_eq!(card_of(&one), None);

    l.run(vec![calls(&[finish("again")])]).await;
    l.g.d.wait_idle(l.id()).await;
    let next = l.g.card(l.chat())["cardId"].clone();
    assert_ne!(next, gate);
    l.keep().await;
    let one = info(&mut c, l.id()).await;
    assert_eq!(one.get("pendingReviewId"), None::<&Value>, "{one}");
    assert_eq!(one["pendingGateCardId"], next, "{one}");
    l.audit().await;
}
