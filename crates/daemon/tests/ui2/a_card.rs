//! The pending gate card (GC1): U2-01 to 05 and 30.

use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::w::*;

/// Every act that ends a card (U2-02).
const ACTS: [&str; 8] = [
    "tryAgain",
    "markDone",
    "keepWorking",
    "chat.send",
    "chat.queue",
    "task.markDone",
    "task.close",
    "task.discard",
];

const UNKNOWN: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

fn lint() -> ProjectConfig {
    cfg(vec![fail("lint")], vec![])
}

fn types_of(records: &[Value]) -> Vec<String> {
    records.iter().map(|r| word(&r["type"])).collect()
}

/// U2-01: the id is there as the card is stored and once the chat is idle, and in no place before it: not after a failure that goes back to the agent, not during the plan call.
#[tokio::test]
async fn u01_set_when_the_card_is_stored() {
    let g = G::new("u01");
    let mut c = g.d.client().await;
    let mut w = Watch::new(&g).await;

    let chat = g.chat(&mut c).await;
    shows(&mut c, &chat.id, None, "a new chat").await;
    let ev = g.to_card(&mut c, &chat, lint()).await;
    let card = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&card)).await;
    shows(&mut c, &chat.id, Some(&card), "no retry").await;
    assert_eq!(card_of(&w.listed(&chat.id).await), Some(card.clone()));
    w.catch_up().await;
    assert_eq!(w.cards(&chat.id), [None, Some(card)]);
    g.audit(&chat, &ev);

    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(1, lint())).await;
    g.task(&mut c, &chat, [say("it failed")]).await;
    idle(&mut c, &chat.id).await;
    assert_eq!(g.finished(&chat).len(), 1);
    shows(&mut c, &chat.id, None, "the first failure of two").await;
    w.catch_up().await;
    assert_eq!(w.cards(&chat.id), [None], "the first failure of two");
    let ev = g.calls_finish(&mut c, &chat, &["again"], None).await;
    let card = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&card)).await;
    idle(&mut c, &chat.id).await;
    shows(&mut c, &chat.id, Some(&card), "the second failure").await;
    g.audit(&chat, &ev);
}

/// U2-01: with `showPlan` the id waits for the plan call, whether it gives a plan or fails.
#[tokio::test]
async fn u01_not_while_a_plan_is_asked() {
    let g = G::new("u01p");
    let mut c = g.d.client().await;
    let mut w = Watch::new(&g).await;
    let error = json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": "no" } });
    for (want, plan) in [
        ("shown", say("my plan")),
        ("unavailable", Reply::error(400, &error)),
    ] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &planned(allowing(0, lint()))).await;
        let hold = gate();
        let before = g.d.tt.model_requests().len();
        g.begin(
            &mut c,
            &chat,
            vec![
                calls(&[ed("src/a.txt", "a2", "A2")]),
                fin("x"),
                plan.with_step(0, Step::Gate(hold.clone())),
            ],
        )
        .await;
        let tt = &g.d.tt;
        until_so(&mut c, &chat, "the plan call", || {
            tt.model_requests().len() == before + 3
        })
        .await;
        shows(&mut c, &chat.id, None, want).await;
        w.catch_up().await;
        assert_eq!(w.cards(&chat.id), [None], "{want}: during the call");
        hold.add_permits(1);
        g.rest(&mut c, &chat).await;
        let card = g.card(&chat);
        assert_eq!(card["plan"], want);
        let card = word(&card["cardId"]);
        w.told(&chat.id, Some(&card)).await;
        idle(&mut c, &chat.id).await;
        shows(&mut c, &chat.id, Some(&card), want).await;
        g.audit(&chat, &[]);
    }
}

/// Does one of [`ACTS`] on the chat's pending card and waits for what it starts.
async fn act_on(g: &G, c: &mut Client, w: &mut Watch, chat: &Chat, what: &str) {
    let card = word(&g.card(chat)["cardId"]);
    let runs = g.finished(chat).len();
    let r = match what {
        "tryAgain" | "markDone" | "keepWorking" => g.answer_card(c, chat, what).await,
        "chat.send" => {
            let p = json!({ "chatId": chat.id, "message": typed("leave it") });
            sent(c, what, &p).await
        }
        "chat.queue" => {
            let p = json!({ "chatId": chat.id, "spans": typed("leave it") });
            sent(c, what, &p).await
        }
        _ => sent(c, what, &json!({ "chatId": chat.id })).await,
    };
    assert!(r.get("result").is_some(), "{what}: {r}");
    let state = w.told(&chat.id, None).await;
    idle(c, &chat.id).await;
    shows(c, &chat.id, None, what).await;
    let records = g.d.messages(&chat.id);
    assert_eq!(by_records(&records), None, "{what}");
    let answers = g.card_answers(chat);
    match what {
        "chat.send" | "chat.queue" => {
            assert_eq!(answers, [(card.clone(), "keepWorking".to_owned())]);
            let at = records.iter().rposition(|r| r["type"] == "userMessage");
            let at = at.expect("the message");
            assert_eq!(records[at - 1]["type"], "gateCardAnswered", "{what}");
            assert_eq!(records[at - 1]["cardId"], card, "{what}");
        }
        "tryAgain" | "markDone" | "keepWorking" => {
            assert_eq!(answers, [(card, what.to_owned())]);
        }
        _ => {}
    }
    if what == "keepWorking" {
        assert_eq!(state["state"], "idle", "told, though the state is the same");
    }
    if what == "task.markDone" {
        assert_eq!(recs(&g.d, &chat.id, "taskFinished").len(), 1);
    }
    assert_eq!(g.finished(chat).len(), runs, "{what}: no check ran");
}

/// U2-02, 30: each act that ends the card takes the id away everywhere and tells a connection that never subscribed; `task.markDone` still closes the task, with no check run.
#[tokio::test]
async fn u02_what_clears_it() {
    let g = G::new("u02");
    let mut c = g.d.client().await;
    let mut w = Watch::new(&g).await;
    for what in ACTS {
        let chat = g.chat(&mut c).await;
        g.to_card(&mut c, &chat, lint()).await;
        by_message(&g);
        let card = word(&g.card(&chat)["cardId"]);
        w.told(&chat.id, Some(&card)).await;
        act_on(&g, &mut c, &mut w, &chat, what).await;
        w.catch_up().await;
        assert_eq!(w.cards(&chat.id), [None, Some(card), None], "{what}");
        g.audit(&chat, &[]);
        g.d.tt.route(|_| None);
    }
}

/// U2-03: a refused, failed or unrelated act leaves the id as it was, in every place.
#[tokio::test]
async fn u03_what_does_not() {
    let g = G::new("u03");
    let mut c = g.d.client().await;
    let mut w = Watch::new(&g).await;
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, lint()).await;
    let card = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&card)).await;
    let id = json!({ "chatId": chat.id });

    let r = g.answer_once(&mut c, &chat, UNKNOWN, "markDone").await;
    assert_eq!(reason(&r), Some("unknownCard"), "{r}");
    shows(&mut c, &chat.id, Some(&card), "an unknown card").await;

    let lock = index_lock(&g.d, &chat.id);
    std::fs::write(&lock, "").expect("lock");
    let r = g.answer_card(&mut c, &chat, "markDone").await;
    assert_eq!(reason(&r), Some("commitFailed"), "{r}");
    std::fs::remove_file(&lock).expect("unlock");
    shows(&mut c, &chat.id, Some(&card), "a commit that failed").await;

    for (method, key) in [("chat.send", "message"), ("chat.queue", "spans")] {
        let mut p = id.clone();
        p[key] = json!([]);
        let r = sent(&mut c, method, &p).await;
        assert!(r.get("error").is_some(), "{method} with nothing: {r}");
        shows(&mut c, &chat.id, Some(&card), method).await;
    }

    g.mode(&mut c, &chat, "acceptEdits").await;
    shows(&mut c, &chat.id, Some(&card), "chat.setMode").await;
    let _ = c.call("chat.cancel", id.clone()).await;
    shows(&mut c, &chat.id, Some(&card), "chat.cancel on an idle chat").await;

    let mut other = g.d.client().await;
    let p = json!({ "chatId": chat.id, "afterSeq": 0 });
    let r = other.call("chat.subscribe", p).await;
    assert!(r.get("result").is_some(), "{r}");
    let r = other.call("chat.unsubscribe", id).await;
    assert!(r.get("result").is_some(), "{r}");
    other.close();
    shows(&mut c, &chat.id, Some(&card), "another window's visit").await;

    w.catch_up().await;
    assert_eq!(w.cards(&chat.id), [None, Some(card.clone())]);
    assert_eq!(g.card_answers(&chat), []);
    act_on(&g, &mut c, &mut w, &chat, "keepWorking").await;
}

/// U2-04: each new card has its own id, and no older one comes back once it was cleared.
#[tokio::test]
async fn u04_the_next_cards_id() {
    let g = G::new("u04");
    let mut c = g.d.client().await;
    let mut w = Watch::new(&g).await;
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, lint()).await;
    let first = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&first)).await;
    g.answer_card(&mut c, &chat, "keepWorking").await;
    w.told(&chat.id, None).await;

    g.calls_finish(&mut c, &chat, &["again"], None).await;
    let second = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&second)).await;
    idle(&mut c, &chat.id).await;
    shows(&mut c, &chat.id, Some(&second), "the second card").await;

    g.try_again(&mut c, &chat, vec![fin("once more")]).await;
    let third = word(&g.card(&chat)["cardId"]);
    w.told(&chat.id, Some(&third)).await;
    idle(&mut c, &chat.id).await;
    shows(&mut c, &chat.id, Some(&third), "the third card").await;

    assert_ne!(first, second);
    assert_ne!(second, third);
    w.catch_up().await;
    let seen = w.cards(&chat.id);
    let want = [None, Some(first), None, Some(second), None, Some(third)];
    assert_eq!(seen, want);
    g.audit(&chat, &[]);
}

/// How a chat of U2-05 is left while the daemon is down.
enum Left {
    AsIs,
    CutAt(u64),
    /// A `gateStarted` of the card's task with no answer to the card.
    NewRun(Value),
    Aged,
}

struct Row {
    name: &'static str,
    chat: Chat,
    left: Left,
    card: bool,
    /// The act done on the rebuilt card.
    then: &'static str,
}

fn leave(home: &Path, row: &Row) {
    let id = &row.chat.id;
    match &row.left {
        Left::AsIs => {}
        Left::CutAt(seq) => cut_after(home, id, *seq),
        Left::NewRun(record) => append_message(home, id, record),
        Left::Aged => aged(home, id),
    }
}

/// The rows of U2-05 that have a card once the daemon is back.
async fn rows_with(g: &G, c: &mut Client, rows: &mut Vec<Row>) {
    for (name, then) in [
        ("card", "tryAgain"),
        ("card", "chat.queue"),
        ("card", "task.markDone"),
        ("card", "task.close"),
        ("card", "task.discard"),
        ("cut after the card", "keepWorking"),
        ("cut after the failed run", "markDone"),
        ("an older daemon's card", "chat.send"),
    ] {
        let chat = g.chat(c).await;
        g.to_card(c, &chat, lint()).await;
        let at = |kind: &str| seq_of(&g.d, &chat.id, |r| r["type"] == kind);
        let left = match name {
            "cut after the card" => Left::CutAt(at("gateCard")),
            "cut after the failed run" => Left::CutAt(at("gateFinished")),
            "an older daemon's card" => Left::Aged,
            _ => Left::AsIs,
        };
        rows.push(Row {
            name,
            chat,
            left,
            card: true,
            then,
        });
    }
}

/// The rows of U2-05 whose card is over once the daemon is back.
async fn rows_without(g: &G, c: &mut Client, rows: &mut Vec<Row>) {
    for name in [
        "tryAgain",
        "markDone",
        "keepWorking",
        "task.markDone",
        "task.discard",
        "the answer only in the mirror",
        "a new run",
    ] {
        let chat = g.chat(c).await;
        g.to_card(c, &chat, lint()).await;
        let mut left = Left::AsIs;
        match name {
            "a new run" => {
                let mut run = recs(&g.d, &chat.id, "gateStarted")[0].clone();
                run["run"] = json!(2);
                run["seq"] = json!(g.d.messages(&chat.id).len() + 1);
                left = Left::NewRun(run);
            }
            "tryAgain" => {
                g.d.tt.push_all([say("ok"), say("ok")]);
                let r = g.answer_card(c, &chat, name).await;
                assert!(r.get("result").is_some(), "{r}");
                g.rest(c, &chat).await;
                idle(c, &chat.id).await;
            }
            "task.markDone" | "task.discard" => {
                let r = sent(c, name, &json!({ "chatId": chat.id })).await;
                assert!(r.get("result").is_some(), "{r}");
            }
            _ => {
                let answer = if name == "keepWorking" {
                    name
                } else {
                    "markDone"
                };
                let r = g.answer_card(c, &chat, answer).await;
                assert!(r.get("result").is_some(), "{r}");
            }
        }
        if name == "the answer only in the mirror" {
            let at = seq_of(&g.d, &chat.id, |r| r["type"] == "taskFinished");
            left = Left::CutAt(at);
        }
        rows.push(Row {
            name,
            chat,
            left,
            card: false,
            then: "",
        });
    }
}

/// U2-05: the first `chat.list` after a start shows the card of each chat that has one pending by its records, one that repair stores and an older daemon's included, and it ends as a live one does.
#[tokio::test]
async fn u05_rebuilt_at_start() {
    let g = G::with("u05", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut rows = Vec::new();
    rows_with(&g, &mut c, &mut rows).await;
    rows_without(&g, &mut c, &mut rows).await;
    let chats: Vec<&Chat> = rows.iter().map(|row| &row.chat).collect();
    still(&g, &chats).await;
    drop(c);
    let g = g
        .restart(|home| rows.iter().for_each(|row| leave(home, row)))
        .await;

    let mut c = g.d.client().await;
    let listed = c.call("chat.list", json!({})).await;
    let listed = listed["result"]["chats"].as_array().expect("chats").clone();
    for row in &rows {
        let entry = listed.iter().find(|i| i["chatId"] == row.chat.id.as_str());
        let shown = card_of(entry.expect("listed"));
        let records = g.d.messages(&row.chat.id);
        assert_eq!(shown, by_records(&records), "{}", row.name);
        assert_eq!(shown.is_some(), row.card, "{}: {shown:?}", row.name);
        if row.card {
            let card = g.card(&row.chat);
            assert_eq!(shown, card["cardId"].as_str().map(str::to_owned));
            assert_eq!(recs(&g.d, &row.chat.id, "gateCard").len(), 1);
        }
        shows(&mut c, &row.chat.id, shown.as_deref(), row.name).await;
    }

    by_message(&g);
    let mut w = Watch::new(&g).await;
    for row in rows.iter().filter(|row| row.card) {
        let types = types_of(&g.d.messages(&row.chat.id));
        assert!(!types.contains(&"gateCardAnswered".to_owned()), "{types:?}");
        act_on(&g, &mut c, &mut w, &row.chat, row.then).await;
    }
}
