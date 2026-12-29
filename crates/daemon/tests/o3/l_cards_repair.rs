//! Cards, plans and retries cut by a crash (R5, R7 to R9): T-O3-60 to 62.

use serde_json::{Value, json};

use crate::g_repair::{cut_to, end_of, stopped_by_restart, types};
use crate::h::*;

struct Cut {
    name: &'static str,
    chat: Chat,
    at: u64,
    want: &'static [&'static str],
    plan: Option<&'static str>,
}

const CARD: &[&str] = &["gateCard", "taskState"];
const STATE: &[&str] = &["taskState"];
const ALL: &[&str] = &["toolResult", "toolResult", "gateCard", "taskState"];

/// Under `ask`: the records kept after `gateFinished`, and what repair adds.
const ASK: [(&str, u64, &[&str]); 4] = [
    ("ask: no result", 0, ALL),
    (
        "ask: no notRun",
        1,
        &["toolResult", "gateCard", "taskState"],
    ),
    ("a. ask: no card", 2, CARD),
    ("f. ask: no state", 3, STATE),
];

/// Under `showPlan`, the same, and the card's `plan`.
const PLANNED: [(&str, u64, &[&str], &str); 7] = [
    ("plan: no result", 0, ALL, "unavailable"),
    ("d2. no note", 2, CARD, "unavailable"),
    ("d. the note only", 3, CARD, "unavailable"),
    ("c. messageStarted", 4, CARD, "unavailable"),
    ("c. textDelta", 5, CARD, "unavailable"),
    ("b. messageEnded", 7, CARD, "shown"),
    ("f. plan: no state", 8, STATE, "shown"),
];

fn end(g: &G, chat: &Chat) -> u64 {
    seq_of(&g.d, &chat.id, |r| r["type"] == "gateFinished")
}

/// The edit, then a `finish_task` that fails with a call after it.
fn failing_turns() -> [Reply; 2] {
    [
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), rd("src/b.txt")]),
    ]
}

async fn escalated(g: &G, c: &mut Client) -> Vec<Cut> {
    let config = cfg(vec![ex("f", 3)], vec![]);
    let mut cuts = Vec::new();
    for (name, after, want) in ASK {
        let chat = g.chat(c).await;
        g.set(c, &chat, &allowing(0, config.clone())).await;
        g.d.tt.push_all(failing_turns());
        g.go(c, &chat).await;
        g.d.wait_idle(&chat.id).await;
        let at = end(g, &chat) + after;
        cuts.push(Cut {
            name,
            chat,
            at,
            want,
            plan: None,
        });
    }
    for (name, after, want, plan) in PLANNED {
        let chat = g.chat(c).await;
        g.set(c, &chat, &planned(allowing(0, config.clone()))).await;
        g.d.tt.push_all(failing_turns());
        g.d.tt.push(say("my plan"));
        g.go(c, &chat).await;
        g.d.wait_idle(&chat.id).await;
        let from = end(g, &chat);
        assert_eq!(
            types(g, &chat, from),
            [
                "toolResult",
                "toolResult",
                "harnessNote",
                "messageStarted",
                "textDelta",
                "partEnd",
                "messageEnded",
                "gateCard",
                "taskState"
            ],
            "{name}: the trailing call is answered before the note"
        );
        cuts.push(Cut {
            name,
            chat,
            at: from + after,
            want,
            plan: Some(plan),
        });
    }
    g.set(c, &cuts[0].chat, &allowing(9, config)).await;
    cuts
}

/// T-O3-60 a to d2, f and h (R7, R10, D2, E2, E5, Z11, Z19, Z29): whatever record of an escalation is the last one stored, the repaired chat waits on one card, no model is called, and the allowance is the run's own.
#[tokio::test]
async fn t60_every_cut_of_an_escalation() {
    let g = G::new("t60c");
    let mut c = g.d.client().await;
    let cuts = escalated(&g, &mut c).await;
    drop(c);
    let sent = g.d.tt.model_requests().len();
    let g = g
        .restart(|home| {
            for cut in &cuts {
                cut_to(home, &cut.chat, cut.at);
            }
        })
        .await;
    for cut in &cuts {
        let (name, chat) = (cut.name, &cut.chat);
        let stored = types(&g, chat, cut.at);
        let tail = stored.len().saturating_sub(cut.want.len());
        assert_eq!(stored[tail..], *cut.want, "{name}");
        assert!(tail == 0 || name.starts_with("c."), "{name}: {stored:?}");
        let state = end_of(&g, chat);
        assert_eq!(state["state"], "waiting", "{name}");
        assert!(state.get("reason").is_none(), "{name}: {state}");
        let all = recs(&g.d, &chat.id, "gateCard");
        assert_eq!(all.len(), 1, "{name}");
        let counts = (&all[0]["failedRuns"], &all[0]["allowance"]);
        assert_eq!(counts, (&json!(1), &json!(0)), "h. {name}");
        let plan = all[0].get("plan").and_then(Value::as_str);
        assert_eq!(plan, cut.plan, "{name}");
        g.audit(chat, &[]);
    }
    let before: Vec<_> = cuts.iter().map(|cut| g.records(&cut.chat)).collect();
    let g = g.restart(|_| {}).await;
    for (cut, before) in cuts.iter().zip(&before) {
        assert_eq!(&g.records(&cut.chat), before, "{}: again", cut.name);
    }
    assert_eq!(g.d.tt.model_requests().len(), sent, "repair calls no model");

    let mut c = g.d.client().await;
    for (n, cut) in cuts.iter().enumerate() {
        let (name, chat) = (cut.name, &cut.chat);
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true, "{name}");
        let sent = g.d.tt.model_requests().len();
        let last = if n % 2 == 0 {
            g.try_again(&mut c, chat, vec![say("ok"), say("ok")]).await;
            RETRY
        } else {
            g.d.tt.push_all([say("ok"), say("ok")]);
            g.go(&mut c, chat).await;
            "go"
        };
        let requests = g.d.tt.model_requests();
        // The second answers P2.5 R1's reminder.
        assert_eq!(requests.len(), sent + 2, "{name}");
        assert_eq!(last_user(&requests[sent]), last, "{name}");
        assert!(requests[sent].body.get("toolConfig").is_none(), "{name}");
        g.audit(chat, &[]);
    }
}

/// T-O3-27, 60 (E1 to E3, R2, R5, R7): a task cut off and resumed keeps its count: a failure within the allowance resumes with no card, cut-off runs count nothing, a task cut off twice waits for the user (P1.5 R4), and the card comes at the same failure as with no restart.
#[tokio::test]
async fn t60_resumes_keep_the_count() {
    let g = G::new("t60r");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = allowing(2, cfg(vec![ex("f", 3)], vec![]));
    g.set(&mut c, &chat, &config).await;
    g.d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
    g.calls_finish(&mut c, &chat, &["1"], Some("it failed"))
        .await;
    g.d.wait_idle(&chat.id).await;
    let result = end(&g, &chat) + 1;
    drop(c);
    g.d.tt.push_all([fin("2"), say("failed again")]);
    let g = g.restart(|home| cut_to(home, &chat, result)).await;
    eventually_within(60, "the resumed run ends", || {
        g.d.tt.remaining() == 0 && end_of(&g, &chat)["state"] == "waiting"
    })
    .await;
    g.d.wait_idle(&chat.id).await;
    assert_eq!(g.finished(&chat).len(), 2);
    assert!(recs(&g.d, &chat.id, "gateCard").is_empty(), "2 of 2");

    let second = recs(&g.d, &chat.id, "gateStarted")[1]["seq"]
        .as_u64()
        .expect("seq");
    let g = g.restart(|home| cut_to(home, &chat, second)).await;
    stopped_by_restart(&g, &chat);
    let mut c = g.d.client().await;
    g.calls_finish(&mut c, &chat, &["3", "4"], None).await;
    let ends: Vec<String> = g
        .finished(&chat)
        .iter()
        .map(|r| word(&r["result"]))
        .collect();
    assert_eq!(ends, ["failed", "cutOff", "failed", "failed"]);
    let card = g.card(&chat);
    assert_eq!(card["failedRuns"], 3);
    assert_eq!(card["allowance"], 2);
    assert_eq!(g.d.tt.remaining(), 0);
    g.audit(&chat, &[]);
}

/// T-O3-61 (R8, E7, Z17, P2.5 C7): a crash inside Mark done anyway, after `taskFinished`, completes the same close with its answer once.
#[tokio::test]
async fn t61_cuts_in_mark_done_anyway() {
    let g = G::new("t61");
    let mut c = g.d.client().await;
    let mut rows = Vec::new();
    for mirrored in [false, true] {
        let chat = g.chat(&mut c).await;
        let start = baseline(&g.d, &chat.id);
        g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
        let r = g.answer_card(&mut c, &chat, "markDone").await;
        assert!(r["result"]["commit"].is_string(), "{r}");
        g.settled(&chat).await;
        let live = (
            g.card_answers(&chat),
            g.mirror(&chat),
            g.task_finished(&chat),
        );
        rows.push((mirrored, chat, start, live));
    }
    drop(c);
    let g = g
        .restart(|home| {
            for (mirrored, chat, _, (_, _, done)) in &rows {
                let seq = done["seq"].as_u64();
                keep_messages(home, &chat.id, |r| r["seq"].as_u64() <= seq);
                if !mirrored {
                    keep_tasks(home, &chat.id, |r| r["type"] != "finished");
                }
            }
        })
        .await;
    for (mirrored, chat, start, (answers, mirror, done)) in &rows {
        assert_eq!(&g.card_answers(chat), answers, "{mirrored}: once");
        let stored = &recs(&g.d, &chat.id, "gateCardAnswered")[0];
        assert_eq!(stored["at"], mirror["cardAnswers"][0]["at"], "{mirrored}");
        assert_eq!(g.mirror(chat)["cardAnswers"], mirror["cardAnswers"]);
        assert_eq!(&g.task_finished(chat), done, "{mirrored}");
        assert_eq!(trecs(&g.d, &chat.id, "finished").len(), 1, "{mirrored}");
        assert_eq!(end_of(&g, chat)["state"], "finished", "{mirrored}");
        assert_eq!(commits_after(&chat.clone, start).len(), 1, "{mirrored}");
        g.audit(chat, &[]);
    }
    let before: Vec<_> = rows.iter().map(|row| g.records(&row.1)).collect();
    let g = g.restart(|_| {}).await;
    for ((mirrored, chat, ..), before) in rows.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "{mirrored}: a second repair");
    }
}

/// T-O3-62 (R9, E6, Z11, P1.5 R2): a retry cut after its answer gets its note once and is repaired as a sent message is; its try still counts afterwards.
#[tokio::test]
async fn t62_cuts_in_a_retry() {
    let g = G::with("t62", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut rows = Vec::new();
    for (cut, like) in [
        ("gateCardAnswered", "userMessage"),
        ("harnessNote", "userMessage"),
        ("textDelta", "textDelta"),
    ] {
        let chat = g.chat(&mut c).await;
        g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
        g.try_again(&mut c, &chat, vec![say("looking"), say("looking")])
            .await;
        g.d.wait_idle(&chat.id).await;
        let answered = seq_of(&g.d, &chat.id, |r| r["type"] == "gateCardAnswered");
        let at =
            g.d.messages(&chat.id)
                .iter()
                .filter(|r| r["type"] == cut)
                .filter_map(|r| r["seq"].as_u64())
                .find(|seq| *seq >= answered)
                .expect("the cut");
        let plain = g.chat(&mut c).await;
        g.d.tt.push(say("looking"));
        g.go(&mut c, &plain).await;
        g.d.wait_idle(&plain.id).await;
        let plain_at = seq_of(&g.d, &plain.id, |r| r["type"] == like);
        rows.push((cut, (plain, plain_at), chat, at));
    }
    drop(c);
    let sent = g.d.tt.model_requests().len();
    let g = g
        .restart(|home| {
            for (_, (plain, plain_at), chat, at) in &rows {
                cut_to(home, chat, *at);
                cut_to(home, plain, *plain_at);
            }
        })
        .await;
    for (cut, (plain, plain_at), chat, at) in &rows {
        let mut want = types(&g, plain, *plain_at);
        if *cut == "gateCardAnswered" {
            want.insert(0, "harnessNote".to_owned());
        }
        assert_eq!(types(&g, chat, *at), want, "{cut}: as a sent message's run");
        stopped_by_restart(&g, chat);
        let notes = recs(&g.d, &chat.id, "harnessNote");
        let retries: Vec<&Value> = notes.iter().filter(|n| n["kind"] == "gateRetry").collect();
        assert_eq!(retries.len(), 1, "{cut}: {notes:#?}");
        assert_eq!(retries[0]["text"], RETRY, "{cut}");
        g.audit(chat, &[]);
    }
    let before: Vec<_> = rows.iter().map(|row| g.records(&row.2)).collect();
    let g = g.restart(|_| {}).await;
    assert_eq!(g.d.tt.model_requests().len(), sent);
    let mut c = g.d.client().await;
    for ((cut, _, chat, _), before) in rows.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "{cut}: a second repair");
        let ev = g.calls_finish(&mut c, chat, &["y"], None).await;
        let card = g.card(chat);
        assert_eq!(card["failedRuns"], 2, "{cut}");
        assert_eq!(card["allowance"], 1, "{cut}");
        g.audit(chat, &ev);
    }
}

/// T-O3-62 a (R9, P1.5 R3): a retry cut before its note resumes by itself, and its failed run shows the next card.
#[tokio::test]
async fn t62_a_cut_retry_resumes() {
    let g = G::new("t62r");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    g.try_again(&mut c, &chat, vec![say("looking"), say("looking")])
        .await;
    g.d.wait_idle(&chat.id).await;
    let at = seq_of(&g.d, &chat.id, |r| r["type"] == "gateCardAnswered");
    drop(c);
    g.d.tt.push(fin("y"));
    let g = g.restart(|home| cut_to(home, &chat, at)).await;
    eventually_within(60, "the next card", || {
        recs(&g.d, &chat.id, "gateCard").len() == 2
    })
    .await;
    g.d.wait_idle(&chat.id).await;
    let card = g.card(&chat);
    assert_eq!(card["failedRuns"], 2);
    assert_eq!(card["allowance"], 1);
    assert_eq!(g.card_answers(&chat).len(), 1);
    g.audit(&chat, &[]);
}
