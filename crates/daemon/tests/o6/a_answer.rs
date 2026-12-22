//! `review.answer` (A): T-O6-58 to 65.

use serde_json::{Value, json};

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";

/// The answer of a call that must store, send and write nothing.
#[track_caller]
fn refused(r: &Value, why: &str) {
    assert_eq!(code(r), Some(-32602), "{r}");
    assert_eq!(reason(r), Some(why), "{r}");
}

/// T-O6-58 (A1, A2): `unknownChat`, `unknownCard`, `chatBusy`, then `sectionsNotOpened`, each storing and writing nothing; a card of another chat, an answered one and a superseded one are unknown.
#[tokio::test]
async fn t58_checks_in_order() {
    let l = L::new("58").await.and_chat().await;
    l.done(&[a(HOOK)]).await;
    let c1 = id(&l.card());
    l.at(1);
    l.done(&[m(LOGIN)]).await;
    let d = id(&l.card());
    let all = |l: &L| (l.snap(), l.messages(), l.tasks());
    let before = all(&l);

    let mut c = l.g.d.client().await;
    let unknown = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";
    let params = json!({ "chatId": unknown, "cardId": "x", "answer": "bringBack" });
    refused(&c.call("review.answer", params).await, "unknownChat");
    for card in [c1.as_str(), unknown, "", "x"] {
        for answer in ["bringBack", "keep"] {
            refused(&l.answer(card, answer, None).await, "unknownCard");
        }
    }
    refused(&l.answer(&d, "bringBack", None).await, "sectionsNotOpened");
    for bad in [
        json!({ "chatId": l.id(), "cardId": d, "answer": "reject" }),
        json!({ "chatId": l.id(), "cardId": d }),
        json!({ "chatId": l.id(), "answer": "keep" }),
        json!({ "chatId": "not-an-id", "cardId": d, "answer": "keep" }),
    ] {
        let r = l.call("review.answer", bad).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{r}");
    }
    assert_eq!(all(&l), before, "nothing stored, sent or written");

    let hold = gate();
    let mut run = l.listen().await;
    let sent = l.g.d.tt.model_requests().len();
    l.g.d
        .tt
        .push(say("held").with_step(0, Step::Gate(hold.clone())));
    let r = l.g.d.send(&mut run, l.id(), "go").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    let tasks = l.tasks();
    for (card, why) in [("x", "unknownCard"), (d.as_str(), "chatBusy")] {
        for answer in ["bringBack", "keep"] {
            let params = l.answer_params(card, answer, None);
            refused(&c.call("review.answer", params).await, why);
        }
    }
    assert_eq!(l.tasks(), tasks);
    hold.add_permits(1);
    l.g.d.collect(&mut run, l.id()).await;

    let r = l.answer(&d, "keep", None).await;
    assert_eq!(r["result"], json!({}), "Keep needs nothing opened: {r}");
    refused(&l.answer(&d, "keep", None).await, "unknownCard");
    l.at(0);
    l.done(&[m("src/util.rs")]).await;
    refused(&l.answer(&c1, "keep", None).await, "unknownCard");
    let r = l
        .answer(&id(&l.card()), "bringBack", Some(&["nonsense", "diff"]))
        .await;
    assert_eq!(r["result"]["broughtBack"], true, "ignored at approve: {r}");
    l.audit().await;
}

/// T-O6-58 (A2, Q9): while the daemon shuts down, a card that isn't pending is still `unknownCard`, and the pending one is `shuttingDown` before its sections are looked at.
#[tokio::test]
async fn t58_while_shutting_down() {
    let l = L::new("58s").await;
    l.done(&[m(LOGIN)]).await;
    let card = id(&l.card());
    let before = (l.snap(), l.messages(), l.tasks());
    let (mut c, mut other) = (l.g.d.client().await, l.g.d.client().await);
    let newer = json!({ "semver": "99.0.0", "buildId": "newer" });
    let r = c
        .try_call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer }),
        )
        .await;
    assert!(r.is_some_and(|r| r.get("result").is_some()));
    for (card, why) in [("x", "unknownCard"), (card.as_str(), "shuttingDown")] {
        let params = l.answer_params(card, "bringBack", None);
        // P1.5 T2: or the pipe is closed already.
        if let Some(r) = other.try_call("review.answer", params).await {
            refused(&r, why);
        }
    }
    assert_eq!((l.snap(), l.messages(), l.tasks()), before);
}

/// T-O6-59 (A3, D3, D4, S27, U7): Bring back stores the answer, sends its event, then writes exactly the card's tasks, its risky path consented.
#[tokio::test]
async fn t59_stored_first_then_written() {
    let l = L::new("59").await;
    let t1 = l.done(&[a(HOOK)]).await;
    let t2 = l.done(&[m(APP)]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t1, t2]));
    assert_eq!(card["riskyPaths"], json!([HOOK]));
    let before = l.snap();
    let mut c = l.listen().await;
    let r = l.answer(&id(&card), "bringBack", None).await;
    assert_eq!(
        r["result"],
        json!({ "taskIds": [t1, t2], "broughtBack": true })
    );
    assert_eq!(
        l.trail(),
        ["answered broughtBack", "bringBackStarted", "broughtBack"]
    );
    let answered = fixed(&l.trecs("reviewAnswered")[0]);
    assert_eq!(
        answered,
        json!({
            "v": 1, "type": "reviewAnswered", "cardId": card["cardId"], "taskIds": [t1, t2],
            "answer": "broughtBack", "level": "approve", "riskyPaths": [HOOK], "at": "T",
        })
    );
    let mut sent = Vec::new();
    while sent.len() < 2 {
        let n = c
            .chat_event(l.id(), std::time::Duration::from_secs(10))
            .await;
        sent.push(n.expect("an event")["event"].clone());
    }
    assert_eq!(
        sent[0],
        json!({ "type": "reviewCardAnswered", "cardId": card["cardId"], "answer": "bringBack" })
    );
    assert_eq!(sent[1]["type"], "taskBroughtBack", "{sent:#?}");
    assert_eq!(sent[1]["paths"], json!([HOOK, APP]));
    assert_eq!(l.text(HOOK).as_deref(), Some("new\n"));
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    let mut after = l.snap().2;
    after.remove(HOOK);
    after.insert(APP.to_owned(), b"v1\n".to_vec());
    assert_eq!(after, before.2, "nothing else is written");
    l.audit().await;
}

/// T-O6-59 p28 (A4): a P2.8 hold after the answer is P2.8's own, and the answer stands.
#[tokio::test]
async fn t59_held_after_the_answer() {
    let l = L::new("59h").await;
    let t1 = l.done(&[a(HOOK)]).await;
    let t2 = l.done(&[m(APP)]).await;
    l.user(APP, "mine\n");
    let before = l.snap();
    let r = l.bring().await;
    assert_eq!(
        r,
        json!({ "taskIds": [t1, t2], "broughtBack": false, "reason": "changedSince" })
    );
    assert_eq!(l.trail(), ["answered broughtBack", "held changedSince"]);
    assert_eq!(l.trecs("bringBackHeld")[0]["paths"], json!([APP]));
    assert_eq!(l.cards().len(), 2, "no new card");
    assert_eq!(l.snap(), before);
    l.audit().await;
}

/// T-O6-60 a, c (A2, K3): at `inspect` every flagged section's id must be sent, exactly; Keep needs none.
#[tokio::test]
async fn t60_flagged_sections() {
    let l = L::new("60").await;
    l.done(&[m(LOGIN), m("tests/a.rs")]).await;
    let card = l.card();
    assert_eq!(
        sections(&card),
        [
            "criticalPaths*[src/auth/login.rs]",
            "weakenedTests*[tests/a.rs]",
            "testsAndCheckConfig[tests/a.rs]"
        ]
    );
    let before = (l.snap(), l.messages(), l.tasks());
    let short: [Option<&[&str]>; 7] = [
        None,
        Some(&[]),
        Some(&["criticalPaths"]),
        Some(&["weakenedTests"]),
        Some(&["diff"]),
        Some(&["CRITICALPATHS", "weakenedtests"]),
        Some(&["criticalPaths ", "weakenedTests"]),
    ];
    for opened in short {
        let r = l.answer(&id(&card), "bringBack", opened).await;
        refused(&r, "sectionsNotOpened");
    }
    assert_eq!((l.snap(), l.messages(), l.tasks()), before);
    let every: [&str; 4] = ["weakenedTests", "criticalPaths", "rest", "x"];
    let r = l.answer(&id(&card), "bringBack", Some(&every)).await;
    assert_eq!(r["result"]["broughtBack"], true, "{r}");
    l.audit().await;
}

/// T-O6-60 b, 52 c (K3, Q8): an `inspect` card with nothing flagged needs `diff`.
#[tokio::test]
async fn t60_the_whole_diff() {
    let l = L::with("60d", |c| {
        c.review_minimum = svapna_protocol::ReviewLevel::Inspect;
    })
    .await;
    l.done(&[m(APP)]).await;
    let card = l.card();
    assert_eq!(level(&card), "inspect");
    assert_eq!(reasons(&card), ["minimum:inspect(inspect)"]);
    assert_eq!(sections(&card), ["rest[src/app.rs]"]);
    for opened in [&[][..], &["rest"], &["criticalPaths", "weakenedTests"]] {
        let r = l.answer(&id(&card), "bringBack", Some(opened)).await;
        refused(&r, "sectionsNotOpened");
    }
    let r = l.answer(&id(&card), "bringBack", Some(&["diff"])).await;
    assert_eq!(r["result"]["broughtBack"], true, "{r}");
    l.audit().await;
}

/// T-O6-61 a, c (A3a, U7): a path that turned risky after the card was shown stops the press, and a new card shows it.
#[tokio::test]
async fn t61_risky_since_the_card() {
    const PUSH: &str = "tools/hooks/pre-push";
    for keep in [false, true] {
        let l = L::new(if keep { "61k" } else { "61" }).await;
        let t1 = l.done(&[a(HOOK), a(PUSH)]).await;
        let first = l.card();
        assert_eq!(first["riskyPaths"], json!([HOOK]));
        l.hooks("tools/hooks");
        let before = l.snap();
        if keep {
            l.keep().await;
            assert_eq!(l.trail(), ["answered kept"], "no recheck for Keep");
            assert_eq!(l.snap(), before);
            continue;
        }
        let r = l.answer(&id(&first), "bringBack", None).await;
        let second = l.card();
        assert_ne!(first["cardId"], second["cardId"]);
        assert_eq!(
            r["result"],
            json!({ "taskIds": [t1], "broughtBack": false, "reviewCardId": second["cardId"] })
        );
        assert!(l.trail().is_empty(), "no answer stored: {:?}", l.trail());
        assert_eq!(l.recs("reviewCardAnswered"), Vec::<Value>::new());
        assert_eq!(l.snap(), before);
        assert_eq!(second["taskIds"], json!([t1]));
        assert_eq!(second["riskyPaths"], json!([HOOK, PUSH]));
        refused(
            &l.answer(&id(&first), "bringBack", None).await,
            "unknownCard",
        );
        assert_eq!(l.bring().await["broughtBack"], true);
        assert!(l.text(HOOK).is_some() && l.text(PUSH).is_some());
        l.audit().await;
    }
}

/// T-O6-63 (A5, U5): an answer covers its own tasks only; a set with a later task waits on a new card, which a click keeps.
#[tokio::test]
async fn t63_one_answer_per_set() {
    let l = L::new("63").await;
    let t1 = l.done(&[a(HOOK), m("src/util.rs")]).await;
    l.user("src/util.rs", "mine\n");
    assert_eq!(l.bring().await["reason"], "changedSince");
    let held = l.snap();
    let t2 = l.done(&[m(APP)]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t1, t2]));
    assert_eq!(level(&card), "approve");
    assert_eq!(l.snap(), held);
    l.user("src/util.rs", "v1\n");
    let fixed = l.snap();
    assert_eq!(
        l.click().await,
        json!({ "taskIds": [t1, t2], "broughtBack": false, "reviewCardId": card["cardId"] })
    );
    assert_eq!(l.cards().len(), 2, "the pending card is kept");
    assert_eq!(l.snap(), fixed);
    l.audit().await;
}

/// T-O6-64 (A6, D3, U6): Keep writes nothing and resets nothing; the tasks wait, and a later close or click shows a card over them.
#[tokio::test]
async fn t64_keep() {
    let l = L::new("64").await;
    let clone = l.chat().clone.clone();
    let git = || {
        (
            gout(&clone, &["rev-parse", "HEAD"]),
            gout(&clone, &["log", "--all", "--format=%H"]),
            gout(&clone, &["status", "--porcelain"]),
        )
    };
    let t1 = l.done(&[m(LOGIN)]).await;
    let card = l.card();
    let before = (l.snap(), git());
    let r = l.answer(&id(&card), "keep", None).await;
    assert_eq!(r["result"], json!({}));
    assert_eq!(l.trail(), ["answered kept"]);
    assert_eq!(
        as_event(&l.messages().pop().expect("the event")),
        json!({ "type": "reviewCardAnswered", "cardId": card["cardId"], "answer": "keep" })
    );
    assert_eq!((l.snap(), git()), before);

    let clicked = l.click().await;
    let second = l.card();
    assert_ne!(second["cardId"], card["cardId"]);
    assert_eq!(
        clicked,
        json!({ "taskIds": [t1], "broughtBack": false, "reviewCardId": second["cardId"] })
    );
    l.keep().await;
    let t2 = l.done(&[m(APP)]).await;
    let third = l.card();
    assert_eq!(third["taskIds"], json!([t1, t2]));
    assert_eq!(level(&third), "inspect");
    assert_eq!(l.snap(), before.0);
    l.audit().await;
}

/// T-O6-65 (A1, U1, N5, N7): of two answers sent at once, one is stored and the checkout matches it.
#[tokio::test]
async fn t65_two_answers_race() {
    let l = L::new("65").await;
    for round in 0..6 {
        let path = format!(".husky/h{round}");
        l.done(&[a(&path)]).await;
        let card = id(&l.card());
        let before = l.trail().len();
        let (mut x, mut y) = (l.g.d.client().await, l.g.d.client().await);
        let (bring, keep) = (
            l.answer_params(&card, "bringBack", None),
            l.answer_params(&card, "keep", None),
        );
        let (r1, r2) = tokio::join!(
            x.call("review.answer", bring),
            y.call("review.answer", keep)
        );
        let named: Vec<Value> = l
            .trecs("reviewAnswered")
            .into_iter()
            .filter(|r| r["cardId"] == card.as_str())
            .collect();
        assert_eq!(named.len(), 1, "{named:#?}");
        let brought = named[0]["answer"] == "broughtBack";
        let (won, lost) = if brought { (&r1, &r2) } else { (&r2, &r1) };
        assert!(won.get("result").is_some(), "{won}");
        assert!(
            matches!(reason(lost), Some("unknownCard" | "chatBusy")),
            "{lost}"
        );
        assert_eq!(l.text(&path).is_some(), brought);
        assert_eq!(l.trail().len(), before + if brought { 3 } else { 1 });
        if !brought {
            l.click().await;
            l.bring().await;
        }
    }
    l.audit().await;
}
