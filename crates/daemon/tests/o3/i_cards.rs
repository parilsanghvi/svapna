//! The retry allowance and the gate card (E1 to E4, E6 to E9, P4): T-O3-27, 28, 31 to 35, 91 and 94.

use serde_json::{Value, json};

use crate::h::*;

/// The counts each card of the chat holds, as (`failedRuns`, `allowance`).
fn cards(g: &G, chat: &Chat) -> Vec<(u64, u64)> {
    recs(&g.d, &chat.id, "gateCard")
        .iter()
        .map(|r| {
            (
                r["failedRuns"].as_u64().expect("failedRuns"),
                r["allowance"].as_u64().expect("allowance"),
            )
        })
        .collect()
}

fn results(g: &G, chat: &Chat) -> Vec<String> {
    g.finished(chat)
        .iter()
        .map(|r| word(&r["result"]))
        .collect()
}

fn requests(g: &G) -> usize {
    g.d.tt.model_requests().len()
}

fn names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("try {i}")).collect()
}

/// The runs Let it try again started: each one's `gateRetry` note.
fn retries(g: &G, chat: &Chat) -> usize {
    recs(&g.d, &chat.id, "harnessNote")
        .iter()
        .filter(|n| n["kind"] == "gateRetry")
        .count()
}

/// T-O3-27 (E1 to E3, O3-Q1, Q4, O3-A12): `gateRetries` failed runs go back to the agent, the next one stores the card and ends the run with no model call.
#[tokio::test]
async fn t27_the_allowance() {
    let g = G::new("t27");
    let mut c = g.d.client().await;
    for retries in [0, 2, 10_usize] {
        let chat = g.chat(&mut c).await;
        let knob = i64::try_from(retries).expect("small");
        g.set(&mut c, &chat, &allowing(knob, cfg(vec![fail("f")], vec![])))
            .await;
        let before = requests(&g);
        g.d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
        let names = names(retries + 1);
        let summaries: Vec<&str> = names.iter().map(String::as_str).collect();
        let ev = g.calls_finish(&mut c, &chat, &summaries, None).await;
        assert_eq!(requests(&g) - before, retries + 2, "{retries}");
        assert_eq!(results(&g, &chat), vec!["failed"; retries + 1], "{retries}");
        let allowed = u64::try_from(retries).expect("small");
        assert_eq!(cards(&g, &chat), [(allowed + 1, allowed)], "{retries}");
        assert_eq!(end_state(&ev)["state"], "waiting", "{retries}");
        assert!(end_state(&ev).get("reason").is_none(), "{retries}");
        g.audit(&chat, &ev);
    }
}

/// A check that waits while the mark `hold` is there, and fails either way.
fn held_fail(g: &G) -> svapna_protocol::ProjectCheck {
    ck(
        "f",
        &format!(
            "if [ -e {} ]; then {}; fi; exit 1",
            g.at("hold"),
            g.waiting("w")
        ),
    )
}

/// Arms [`held_fail`] to wait on its next run.
fn arm(g: &G) {
    let _ = std::fs::remove_file(g.mark("w.started"));
    std::fs::write(g.mark("hold"), "").expect("hold");
}

fn disarm(g: &G) {
    std::fs::remove_file(g.mark("hold")).expect("disarm");
}

/// T-O3-27 (E1, E2, E6, E8, M2, R1, R2, R5, O3-A12, O3-A15): over one task, only failed runs and Let it try again move the count, across a Stop, a crash, a restart, a Mark done that could not commit, card answers and a changed `gateRetries`.
#[tokio::test]
async fn t27_one_task_through_every_end() {
    let g = G::with("t27e", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = allowing(2, cfg(vec![held_fail(&g)], vec![]));
    g.set(&mut c, &chat, &config).await;

    g.d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
    let ev = g
        .calls_finish(&mut c, &chat, &["1"], Some("it failed"))
        .await;
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;

    arm(&g);
    g.begin(&mut c, &chat, vec![fin("2")]).await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    g.stop(&mut c, &chat).await;
    ev.extend(g.rest(&mut c, &chat).await);
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;

    arm(&g);
    g.begin(&mut c, &chat, vec![fin("3")]).await;
    g.started(&mut c, &chat, "w").await;
    drop(c);
    let g = g.crash("t27e").await;
    let mut c = g.d.client().await;

    arm(&g);
    g.begin(&mut c, &chat, vec![fin("4")]).await;
    g.started(&mut c, &chat, "w").await;
    let lock = index_lock(&g.d, &chat.id);
    std::fs::write(&lock, "").expect("lock");
    let r = act(&mut c, "markDone", &chat.id).await;
    assert_eq!(reason(&r), Some("commitFailed"), "{r}");
    std::fs::remove_file(&lock).expect("unlock");
    g.rest(&mut c, &chat).await;
    assert_eq!(
        results(&g, &chat),
        ["failed", "stopped", "cutOff", "cancelled"]
    );
    assert_eq!(cards(&g, &chat), []);
    g.d.wait_idle(&chat.id).await;
    disarm(&g);

    let ev = g.calls_finish(&mut c, &chat, &["5", "6"], None).await;
    assert_eq!(cards(&g, &chat), [(3, 2)], "run 5 went back, run 6 did not");
    g.audit(&chat, &ev);
    let live = g.seams.book().expect("book");
    drop(c);

    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    g.try_again(&mut c, &chat, vec![fin("7")]).await;
    assert_eq!(cards(&g, &chat)[1..], [(4, 3)], "an answer after a restart");
    let book = g.seams.book().expect("book");
    let runs = live.runs(&g.task_id(&chat)).len();
    assert_eq!(
        book.runs(&g.task_id(&chat))[..runs],
        *live.runs(&g.task_id(&chat)),
        "R5"
    );
    let ev = g.try_again(&mut c, &chat, vec![fin("8")]).await;
    assert_eq!(cards(&g, &chat)[2..], [(5, 4)]);
    g.audit(&chat, &ev);

    let r = g.answer_card(&mut c, &chat, "keepWorking").await;
    assert_eq!(r["result"], json!({}), "{r}");
    g.drain(&mut c, &chat).await;
    g.calls_finish(&mut c, &chat, &["9"], None).await;
    assert_eq!(
        cards(&g, &chat)[3..],
        [(6, 4)],
        "Keep working adds nothing (E8)"
    );

    g.set(&mut c, &chat, &allowing(0, config.clone())).await;
    g.calls_finish(&mut c, &chat, &["10"], None).await;
    assert_eq!(
        cards(&g, &chat)[4..],
        [(7, 2)],
        "the failing run's gateRetries (E2)"
    );
    g.set(&mut c, &chat, &allowing(6, config)).await;
    g.calls_finish(&mut c, &chat, &["11"], Some("it failed"))
        .await;
    assert_eq!(cards(&g, &chat).len(), 5, "8 of 8 goes back");
    let ev = g.calls_finish(&mut c, &chat, &["12"], None).await;
    assert_eq!(cards(&g, &chat)[5..], [(9, 8)]);
    g.audit(&chat, &ev);

    let r = g.answer_card(&mut c, &chat, "markDone").await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    g.drain(&mut c, &chat).await;
    let mirror = g.mirror(&chat);
    assert_eq!(mirror["failedRuns"], 9);
    assert_eq!(mirror["allowance"], 8);
    assert_eq!(mirror["runs"].as_array().map(Vec::len), Some(12));
    let said: Vec<String> = mirror["cardAnswers"]
        .as_array()
        .expect("cardAnswers")
        .iter()
        .map(|a| word(&a["answer"]))
        .collect();
    assert_eq!(
        said,
        [
            "tryAgain",
            "tryAgain",
            "keepWorking",
            "keepWorking",
            "keepWorking",
            "markDone"
        ]
    );

    g.set(
        &mut c,
        &chat,
        &allowing(1, cfg(vec![held_fail(&g)], vec![])),
    )
    .await;
    g.d.tt.push(calls(&[ed("src/a.txt", "a3", "A3")]));
    let ev = g.calls_finish(&mut c, &chat, &["13", "14"], None).await;
    assert_eq!(cards(&g, &chat)[6..], [(2, 1)], "a new task counts from 0");
    g.audit(&chat, &ev);
}

/// T-O3-28, 90 (E4, P4, P7, D4): the failure and the trailing calls are answered, then the card, then `waiting`.
#[tokio::test]
async fn t28_the_card() {
    let g = G::new("t28");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(0, cfg(vec![ex("f", 3)], vec![])))
        .await;
    let before = requests(&g);
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), sh(&format!("touch {}", g.at("y")))]),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(requests(&g) - before, 2);
    let end = g.finished(&chat)[0]["seq"].as_u64().expect("seq");
    assert_eq!(
        types_after(&g.d, &chat.id, end),
        ["toolResult", "toolResult", "gateCard", "taskState"]
    );
    let (outcome, text) = g.answers(&chat).pop().expect("the failure is stored");
    assert_eq!(outcome, "error");
    assert!(text.contains("\"f\" under Tests failed with exit code 3."));
    let last = results_of(&g.d, &chat.id).pop().expect("the trailing call");
    assert_eq!(last.2, NOT_RUN_FINISHING);
    assert!(!g.marked("y"));
    let card = g.card(&chat);
    let id = uuid_like(&card["cardId"]);
    assert_eq!(
        of_type(&ev, "gateCard"),
        [&json!({
            "type": "gateCard", "taskId": g.task_id(&chat), "cardId": id,
            "failedRuns": 1, "allowance": 0, "filesChanged": 1,
        })],
        "no plan under ask"
    );
    assert_eq!(end_state(&ev)["state"], "waiting");
    g.d.wait_idle(&chat.id).await;
    let mut other = g.d.client().await;
    let shown = info(&mut other, &chat.id).await;
    assert_eq!(
        (&shown["state"], &shown["openTask"]),
        (&json!("idle"), &json!(true)),
        "P7"
    );
    g.audit(&chat, &ev);
}

#[track_caller]
fn uuid_like(id: &Value) -> String {
    let id = word(id);
    assert_eq!((id.len(), id.matches('-').count()), (36, 4), "{id}");
    id
}

/// T-O3-31 (E6, R9, P6, O3-Q10, N9, Z26, O3-A12): the answer, the note and one model call that ends with it; the allowance grows by one each time, and K2 counts afresh.
#[tokio::test]
async fn t31_let_it_try_again() {
    let g = G::new("t31");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &allowing(2, cfg(vec![fail("f")], vec![])))
        .await;
    g.d.tt.push(calls(&[ed("src/a.txt", "a2", "A2")]));
    let ev = g
        .calls_finish(&mut c, &chat, &["same", "same", "same"], None)
        .await;
    assert_eq!(cards(&g, &chat), [(3, 2)], "the card, not K2's stop");
    g.audit(&chat, &ev);
    let card = word(&g.card(&chat)["cardId"]);
    let before = requests(&g);
    let seq = g.d.messages(&chat.id).len() as u64;
    let ev = g.try_again(&mut c, &chat, vec![fin("same")]).await;
    assert_eq!(
        requests(&g) - before,
        1,
        "one model call, then the card again"
    );
    assert_eq!(cards(&g, &chat), [(3, 2), (4, 3)]);
    assert_eq!(end_state(&ev)["state"], "waiting");
    let records = g.d.messages(&chat.id);
    let first: Vec<&Value> = records
        .iter()
        .filter(|r| r["seq"].as_u64() > Some(seq))
        .collect();
    assert_eq!(first[0]["type"], "gateCardAnswered");
    assert_eq!(first[0]["cardId"], card);
    assert_eq!(first[0]["answer"], "tryAgain");
    assert!(word(&first[0]["at"]).ends_with('Z'), "D5: {}", first[0]);
    assert_eq!(first[1]["type"], "harnessNote");
    assert_eq!(first[1]["kind"], "gateRetry");
    assert_eq!(first[1]["text"], RETRY);
    let sent = g.d.tt.model_requests();
    assert_eq!(last_user(&sent[before]), RETRY);
    assert_eq!(
        contents(&sent[before]).last().map(|(role, _)| role.clone()),
        Some("user".to_owned())
    );
    prefix_rule(&sent);
    let continued = trecs(&g.d, &chat.id, "continued");
    assert_eq!(
        continued.last().map(|r| &r["requestSeq"]),
        Some(&first[1]["seq"]),
        "Z26: {continued:#?}"
    );
    g.audit(&chat, &ev);

    let ev = g.try_again(&mut c, &chat, vec![fin("same")]).await;
    assert_eq!(cards(&g, &chat)[2..], [(5, 4)]);
    let stopped =
        g.d.messages(&chat.id)
            .iter()
            .any(|r| r["reason"] == "repeatedToolFailure");
    assert!(!stopped, "Z26");
    g.audit(&chat, &ev);

    g.set(&mut c, &chat, &cfg(vec![pass("f")], vec![])).await;
    let ev = g
        .try_again(
            &mut c,
            &chat,
            vec![calls(&[ed("src/a.txt", "a3", "A3")]), fin("fixed")],
        )
        .await;
    assert_eq!(end_state(&ev)["state"], "finished");
    let done = g.task_finished(&chat);
    assert_eq!(done["gate"]["last"], "passed");
    assert_eq!(done["gate"]["failedRuns"], 5);
    let answers = &g.mirror(&chat)["cardAnswers"];
    assert_eq!(answers.as_array().map(Vec::len), Some(3), "{answers}");
    g.audit(&chat, &ev);
}

/// T-O3-32 (E7, M1, S8, D5, Q6, P4, P2.5 C5): Mark done anyway runs no check, commits, and records the answer; a failed commit stores nothing and leaves the card.
#[tokio::test]
async fn t32_mark_done_anyway() {
    let g = G::new("t32");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = cfg(vec![g.mk("x"), fail("f")], vec![]);
    let mut ev = g.to_card(&mut c, &chat, config).await;
    assert_eq!(g.marked_text("order"), "x\n");
    let card = word(&g.card(&chat)["cardId"]);

    let before = g.records(&chat);
    let start = tip(&chat.clone);
    let lock = index_lock(&g.d, &chat.id);
    std::fs::write(&lock, "").expect("lock");
    for _ in 0..2 {
        let r = g.answer_card(&mut c, &chat, "markDone").await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert_eq!(reason(&r), Some("commitFailed"), "{r}");
        assert_eq!(g.records(&chat), before, "nothing is stored");
        assert_eq!(tip(&chat.clone), start);
    }
    std::fs::remove_file(&lock).expect("unlock");

    let r = g.answer_card(&mut c, &chat, "markDone").await;
    let last = before.0.last().expect("records")["seq"]
        .as_u64()
        .expect("seq");
    assert_eq!(r["result"]["taskId"], g.task_id(&chat), "{r}");
    assert_eq!(g.marked_text("order"), "x\n", "no check ran");
    let types = types_after(&g.d, &chat.id, last);
    assert_eq!(
        types[..4],
        [
            "taskFinished",
            "gateCardAnswered",
            "taskState",
            "harnessNote"
        ]
    );
    let (rec, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &g.task_id(&chat),
        "user",
        "done",
        &[("src/a.txt", "modified")],
    );
    assert_eq!(r["result"]["commit"], json!(commit));
    let done = g.task_finished(&chat);
    assert_eq!(done["checks"], "ran");
    assert_eq!(done["gate"]["last"], "failed");
    assert_eq!(done["gate"]["failedRuns"], 1);
    let want = json!([{ "cardId": card, "answer": "markDone", "at": "T" }]);
    assert_eq!(fixed(&rec["gate"]["cardAnswers"]), want);
    assert_eq!(
        fixed(&done["taskRecord"]["gate"]["cardAnswers"]),
        want,
        "Z17: the stored-only mirror"
    );
    assert_eq!(g.card_answers(&chat), [(card, "markDone".to_owned())]);
    ev.extend(g.drain(&mut c, &chat).await);
    g.audit(&chat, &ev);
}

/// T-O3-33 (E8, O3-Q10, P2.5 O1): Keep working stores the answer and nothing else; the next message continues the task, whose next failed run shows the card again.
#[tokio::test]
async fn t33_keep_working() {
    let g = G::new("t33");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut ev = g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    let (sent, tasks) = (requests(&g), g.d.tasks(&chat.id));
    let last = g.d.messages(&chat.id).len() as u64;
    let r = g.answer_card(&mut c, &chat, "keepWorking").await;
    assert_eq!(r["result"], json!({}), "{r}");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(types_after(&g.d, &chat.id, last), ["gateCardAnswered"]);
    assert_eq!(g.d.tasks(&chat.id), tasks);
    assert_eq!(requests(&g), sent, "no model call");
    assert_eq!(info(&mut c, &chat.id).await["openTask"], true);
    ev.extend(g.calls_finish(&mut c, &chat, &["y"], None).await);
    assert_eq!(cards(&g, &chat), [(1, 0), (2, 0)]);
    assert_eq!(trecs(&g.d, &chat.id, "").len(), 1, "one task");
    let answers = g.card_answers(&chat);
    assert_eq!(answers.len(), 1, "the message answers nothing: {answers:?}");
    g.audit(&chat, &ev);
}

fn spans(text: &str) -> Value {
    json!([{ "text": text, "origin": "typed" }])
}

/// T-O3-34 (E9, Z27, O3-Q10): a message to a chat with a pending card, sent or queued, answers it as Keep working before its own record, and a new run takes the place of the old card.
#[tokio::test]
async fn t34_a_message_answers_the_card() {
    let g = G::new("t34");
    let mut c = g.d.client().await;
    for method in ["chat.send", "chat.queue"] {
        let chat = g.chat(&mut c).await;
        let mut ev = g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
        let card = word(&g.card(&chat)["cardId"]);
        let last = g.d.messages(&chat.id).len() as u64;
        g.d.tt.push(fin("y"));
        let key = if method == "chat.send" {
            "message"
        } else {
            "spans"
        };
        let r = c
            .call(method, json!({ "chatId": chat.id, key: spans("try y") }))
            .await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        ev.extend(g.rest(&mut c, &chat).await);
        let types = types_after(&g.d, &chat.id, last);
        assert_eq!(types[..2], ["gateCardAnswered", "userMessage"], "{method}");
        assert_eq!(
            g.card_answers(&chat),
            [(card.clone(), "keepWorking".to_owned())],
            "{method}"
        );
        assert_eq!(cards(&g, &chat), [(1, 0), (2, 0)], "{method}");
        g.d.wait_idle(&chat.id).await;
        for answer in ["tryAgain", "markDone", "keepWorking"] {
            let r = g.answer_once(&mut c, &chat, &card, answer).await;
            assert_eq!(reason(&r), Some("unknownCard"), "{method} {answer}: {r}");
        }
        assert_eq!(g.card_answers(&chat).len(), 1, "{method}");
        g.audit(&chat, &ev);
    }
}

/// T-O3-34 (E9, Z19, P2.5 R1, P1.6 Q5): a message queued while the last allowed run fails goes in instead of the card, with no plan asked; the next failed run has its card.
#[tokio::test]
async fn t34_a_queued_message_takes_the_cards_place() {
    let g = G::new("t34q");
    let mut c = g.d.client().await;
    for show_plan in [false, true] {
        let chat = g.chat(&mut c).await;
        let config = allowing(0, cfg(vec![held_fail(&g)], vec![]));
        let config = if show_plan { planned(config) } else { config };
        g.set(&mut c, &chat, &config).await;
        arm(&g);
        let sent = requests(&g);
        g.begin(
            &mut c,
            &chat,
            vec![
                calls(&[ed("src/a.txt", "a2", "A2")]),
                fin("x"),
                say("as you say"),
            ],
        )
        .await;
        let mut ev = g.started(&mut c, &chat, "w").await;
        let r = c
            .call(
                "chat.queue",
                json!({ "chatId": chat.id, "spans": spans("leave it") }),
            )
            .await;
        assert!(r.get("result").is_some(), "{r}");
        g.release("w");
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(g.finished(&chat)[0]["result"], "failed");
        assert_eq!(cards(&g, &chat), [], "{show_plan}");
        assert_eq!(requests(&g) - sent, 3, "{show_plan}");
        let notes = recs(&g.d, &chat.id, "harnessNote");
        assert!(
            notes.iter().all(|n| n["kind"] != "planRequest"),
            "{notes:#?}"
        );
        let request = g.d.tt.model_requests().pop().expect("a request");
        assert_eq!(last_user(&request), "leave it");
        assert!(request.body.get("toolConfig").is_none(), "tools allowed");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
        disarm(&g);
        let _ = std::fs::remove_file(g.mark("w.go"));

        g.set(&mut c, &chat, &allowing(0, cfg(vec![fail("f")], vec![])))
            .await;
        let ev = g.calls_finish(&mut c, &chat, &["y"], None).await;
        assert_eq!(cards(&g, &chat), [(2, 0)], "counted as Keep working");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
}

/// T-O3-35, 91 (P4, E9, Z32): each refusal of `gate.answer`, which stores nothing.
#[tokio::test]
async fn t35_refusals() {
    let g = G::new("t35");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let made_up = "01a28f60-0000-7000-8000-000000000000";
    let refused = |r: &Value, why: &str| {
        assert_eq!(code(r), Some(-32602), "{why}: {r}");
        assert_eq!(reason(r), Some(why), "{r}");
    };
    let r = g.answer_once(&mut c, &chat, made_up, "tryAgain").await;
    refused(&r, "unknownCard");
    let first = g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    let card = word(&g.card(&chat)["cardId"]);
    let before = g.records(&chat);
    let sent = requests(&g);

    let call = |chat: &str, card: &str, answer: &str| json!({ "chatId": chat, "cardId": card, "answer": answer });
    let r = c
        .call("gate.answer", call(made_up, &card, "tryAgain"))
        .await;
    refused(&r, "unknownChat");
    for params in [
        call("..\\x", &card, "tryAgain"),
        call(&chat.id, &card, "allowOnce"),
        json!({ "chatId": chat.id, "answer": "tryAgain" }),
        json!({ "chatId": chat.id, "cardId": card }),
    ] {
        let r = c.call("gate.answer", params.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{params}: {r}");
        assert_eq!(reason(&r), None, "P1.4 H40: {params}: {r}");
    }
    for answer in ["tryAgain", "markDone", "keepWorking"] {
        let r = g.answer_once(&mut c, &chat, made_up, answer).await;
        refused(&r, "unknownCard");
    }
    let other = g.chat(&mut c).await;
    let r = g.answer_once(&mut c, &other, &card, "markDone").await;
    refused(&r, "unknownCard");
    assert_eq!(g.records(&chat), before);
    assert_eq!(requests(&g), sent);

    g.try_again(&mut c, &chat, vec![fin("y")]).await;
    g.d.wait_idle(&chat.id).await;
    let before = g.records(&chat);
    for answer in ["tryAgain", "markDone", "keepWorking"] {
        let r = g.answer_once(&mut c, &chat, &card, answer).await;
        refused(&r, "unknownCard");
    }
    assert_eq!(g.records(&chat), before, "an answered, earlier card");
    g.audit(&chat, &first);
}

/// T-O3-35 (P4, Z32): while the answer's own run goes, both the answered card and a second answer are refused and the run is left alone.
#[tokio::test]
async fn t35_an_answer_while_a_run_goes() {
    let g = G::new("t35r");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    let card = word(&g.card(&chat)["cardId"]);
    let hold = gate();
    g.d.tt
        .push(say("looking").with_step(0, Step::Gate(hold.clone())));
    // P2.5 R1 reminds a run that ends with changes and no finish_task once.
    g.d.tt.push(say("still looking"));
    let r = g.answer_card(&mut c, &chat, "tryAgain").await;
    assert_eq!(r["result"], json!({}), "{r}");
    let mut other = g.d.client().await;
    for answer in ["tryAgain", "markDone", "keepWorking"] {
        let r = g.answer_once(&mut other, &chat, &card, answer).await;
        assert_eq!(reason(&r), Some("unknownCard"), "{answer}: {r}");
    }
    let r = act(&mut other, "markDone", &chat.id).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    assert_eq!(info(&mut other, &chat.id).await["state"], "running");
    hold.add_permits(1);
    let ev = g.rest(&mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert_eq!(g.d.tt.remaining(), 0);
    assert_eq!(retries(&g, &chat), 1, "one run");
    assert_eq!(g.card_answers(&chat).len(), 1);
    assert_eq!(recs(&g.d, &chat.id, "taskFinished"), Vec::<Value>::new());
    g.audit(&chat, &ev);
}

/// T-O3-35 (P4, E9): two windows answer one card at the same moment: one answer counts, the other is refused, and the task is continued or closed once.
#[tokio::test]
async fn t35_two_windows() {
    let g = G::new("t35w");
    let (mut a, mut b) = (g.d.client().await, g.d.client().await);
    for (one, two) in [
        ("tryAgain", "tryAgain"),
        ("markDone", "markDone"),
        ("markDone", "tryAgain"),
        ("tryAgain", "keepWorking"),
        ("keepWorking", "markDone"),
    ] {
        let row = format!("{one} and {two}");
        let chat = g.chat(&mut a).await;
        g.to_card(&mut a, &chat, cfg(vec![fail("f")], vec![])).await;
        let base = baseline(&g.d, &chat.id);
        let card = word(&g.card(&chat)["cardId"]);
        let (sent, last) = (requests(&g), g.d.messages(&chat.id).len() as u64);
        g.d.tt.route(|_| Some(say("looking")));
        let (left, right) = tokio::join!(
            g.answer_once(&mut a, &chat, &card, one),
            g.answer_once(&mut b, &chat, &card, two)
        );
        let won: Vec<&str> = [(&left, one), (&right, two)]
            .into_iter()
            .filter(|(r, _)| r.get("result").is_some())
            .map(|(_, answer)| answer)
            .collect();
        assert_eq!(won.len(), 1, "{row}: {left} {right}");
        for r in [&left, &right] {
            assert!(
                matches!(reason(r), None | Some("unknownCard" | "chatBusy")),
                "{row}: {r}"
            );
        }
        assert_eq!(g.card_answers(&chat), [(card, won[0].to_owned())], "{row}");
        let retried = won[0] == "tryAgain";
        if retried {
            eventually("the run ends", || {
                let records = g.d.messages(&chat.id);
                records.last().is_some_and(|r| r["state"] == "waiting")
            })
            .await;
        }
        g.d.wait_idle(&chat.id).await;
        assert_eq!(retries(&g, &chat), usize::from(retried), "{row}");
        assert_eq!(requests(&g) > sent, retried, "{row}");
        let closes = types_after(&g.d, &chat.id, last)
            .iter()
            .filter(|t| *t == "taskFinished")
            .count();
        assert_eq!(closes, usize::from(won[0] == "markDone"), "{row}");
        assert_eq!(commits_after(&chat.clone, &base).len(), closes, "{row}");
        g.d.tt.route(|_| None);
        g.audit(&chat, &[]);
    }
}

/// T-O3-35 (P4, Z32): while the daemon shuts down, a card that isn't pending is still `unknownCard` and the pending one is `shuttingDown`.
#[tokio::test]
async fn t35_while_shutting_down() {
    let g = G::new("t35s");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    let card = word(&g.card(&chat)["cardId"]);
    let before = g.records(&chat);
    let mut other = g.d.client().await;
    let newer = json!({ "semver": "99.0.0", "buildId": "newer" });
    let r = c
        .try_call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer }),
        )
        .await;
    assert!(r.is_some_and(|r| r.get("result").is_some()));
    for (card, why) in [("x", "unknownCard"), (card.as_str(), "shuttingDown")] {
        let params = json!({ "chatId": chat.id, "cardId": card, "answer": "tryAgain" });
        if let Some(r) = other.try_call("gate.answer", params).await {
            assert_eq!(reason(&r), Some(why), "{r}");
        }
    }
    assert_eq!(g.records(&chat), before);
}

/// T-O3-94 (N9, E2, E6, S8): nothing the agent sends answers a card: the daemon refuses its shell's `gate.answer`, no tool takes one, and the words in a summary count for nothing.
#[tokio::test]
async fn t94_the_agent_cannot_answer() {
    let g = G::new("t94");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut ev = g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
    let card = word(&g.card(&chat)["cardId"]);
    let frame = json!({
        "jsonrpc": "2.0", "id": 2, "method": "gate.answer",
        "params": { "chatId": chat.id, "cardId": card, "answer": "tryAgain" },
    });
    let probe = Probe::new(&g.w, &g.d, "card", &[hello_frame(), frame]);
    g.d.tt
        .push_all([calls(&[sh(&probe.command())]), fin("tryAgain")]);
    ev.extend(g.go(&mut c, &chat).await);
    let out = probe.output();
    assert!(out.contains("CONNECTED"), "{out}");
    assert!(out.contains("-32004"), "{out}");
    assert!(!out.contains("\"id\":2,\"result\""), "{out}");
    assert_eq!(
        g.card_answers(&chat),
        [(card, "keepWorking".to_owned())],
        "only the user's message answered it"
    );
    assert_eq!(cards(&g, &chat), [(1, 0), (2, 0)]);
    let request = g.d.tt.model_requests().pop().expect("a request");
    let tools = request.body["tools"].to_string();
    for word in ["cardId", "gate.answer", "tryAgain", "markDone"] {
        assert!(!tools.contains(word), "{word}: {tools}");
    }
    g.audit(&chat, &ev);
}
