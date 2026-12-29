//! Repair at start (R): T-O6-67 to 74. A kill point is a stopped home cut back to the record it names, or its answer added to a home whose card was never answered.

use std::path::Path;

use serde_json::{Value, json};

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";

/// The records after `n`, as their types.
fn since(records: &[Value], n: usize) -> Vec<String> {
    records[n..].iter().map(|r| word(&r["type"])).collect()
}

/// D3's record of an answer to `card`, as T-O6-59 pins it.
fn answer_of(card: &Value, answer: &str) -> Value {
    json!({
        "type": "reviewAnswered", "cardId": card["cardId"], "taskIds": card["taskIds"],
        "answer": answer, "level": card["level"], "riskyPaths": card["riskyPaths"],
        "at": "2026-12-21T10:00:00.000Z",
    })
}

/// `afterReviewAnswered`.
fn answered(home: &Path, chat: &str, card: &Value, answer: &str) {
    append_task(home, chat, &answer_of(card, answer));
}

/// `afterReviewCardAnswered`, `seq` being the chat's last one.
fn answered_and_sent(home: &Path, chat: &str, card: &Value, answer: &str, seq: u64) {
    answered(home, chat, card, answer);
    let word = if answer == "kept" {
        "keep"
    } else {
        "bringBack"
    };
    append_message(
        home,
        chat,
        &json!({
            "type": "reviewCardAnswered", "cardId": card["cardId"], "answer": word, "seq": seq + 1,
        }),
    );
}

fn no_card(home: &Path, chat: &str) {
    keep_messages(home, chat, |r| r["type"] != "reviewCard");
}

/// `afterTaskFinished`, or `afterMirror`, of the last close.
fn after_close(home: &Path, chat: &str, task: &str, mirrored: bool) {
    let records = jsonl(&home.join("chats").join(chat).join("messages.jsonl"));
    let end = records
        .iter()
        .find(|r| r["type"] == "taskFinished" && r["taskId"] == task)
        .and_then(|r| r["seq"].as_u64());
    keep_messages(home, chat, |r| r["seq"].as_u64() <= end);
    if !mirrored {
        only_tasks(home, chat, |r| {
            r["type"] != "finished" || r["taskId"] != task
        });
    }
}

/// T-O6-67 (R, order): the missing mirror, the interrupted write, the answer's event, its bring-back, then the missing card; a second start adds nothing.
#[tokio::test]
async fn t67_repair_order() {
    let l = L::new("67").await;
    let t0 = l.done(&[m(APP)]).await;
    let t1 = l.done(&[a(HOOK)]).await;
    let t2 = l.done(&[m("src/util.rs")]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t1, t2]));
    let t3 = l.done(&[m(LOGIN)]).await;
    let (mut tasks, mut messages) = (0, 0);
    let l = l
        .cut(|home, chat| {
            after_close(home, chat, &t3, false);
            only_tasks(home, chat, |r| {
                r["type"] != "broughtBack" || words(&r["taskIds"]) != [t0.clone()]
            });
            answered(home, chat, &card, "broughtBack");
            let dir = home.join("chats").join(chat);
            tasks = jsonl(&dir.join("tasks.jsonl")).len();
            messages = jsonl(&dir.join("messages.jsonl")).len();
        })
        .await;
    assert_eq!(
        since(&l.tasks(), tasks),
        ["finished", "broughtBack", "bringBackStarted", "broughtBack"]
    );
    assert_eq!(l.brought(), [vec![t0], vec![t1, t2]]);
    let sent = since(&l.messages(), messages);
    let ours: Vec<&str> = sent
        .iter()
        .map(String::as_str)
        .filter(|t| matches!(*t, "reviewCardAnswered" | "taskBroughtBack" | "reviewCard"))
        .collect();
    assert_eq!(
        ours,
        ["reviewCardAnswered", "taskBroughtBack", "reviewCard"],
        "{sent:?}"
    );
    assert_eq!(l.card()["taskIds"], json!([t3]));
    assert_eq!(l.text(LOGIN).as_deref(), Some("v1\n"));
    l.audit().await;
    let before = (l.tasks(), l.messages());
    let l = l.restart().await;
    assert_eq!((l.tasks(), l.messages()), before, "a second start");
}

/// T-O6-67 (R, order): the answer's missing event comes before the event of the bring-back the crash cut off, which P2.8 W5 finishes.
#[tokio::test]
async fn t67_the_answer_before_the_missing_event() {
    let l = L::new("67e").await;
    let t1 = l.done(&[a(HOOK)]).await;
    let seq = l.last_seq();
    l.bring().await;
    let l = l
        .cut(|home, chat| {
            keep_messages(home, chat, |r| r["seq"].as_u64() <= Some(seq));
            only_tasks(home, chat, |r| r["type"] != "broughtBack");
        })
        .await;
    assert_eq!(l.brought(), [vec![t1]]);
    assert_eq!(
        types_after(&l.g.d, l.id(), seq),
        ["reviewCardAnswered"],
        "P2.8's events aside"
    );
    let last = l.messages().pop().expect("a record");
    assert_eq!(last["type"], "taskBroughtBack");
    l.audit().await;
}

/// T-O6-68 (R2): each stored answer whose event is missing gets it once, in the answers' order, and Keep starts nothing.
#[tokio::test]
async fn t68_missing_answer_events() {
    let l = L::new("68").await;
    let t1 = l.done(&[a(HOOK)]).await;
    let t2 = l.done(&[m(LOGIN)]).await;
    let cards = l.cards();
    assert_eq!(cards.len(), 2);
    let (before, seq) = (l.snap(), l.last_seq());
    let l = l
        .cut(|home, chat| {
            answered(home, chat, &cards[0], "kept");
            answered(home, chat, &cards[1], "kept");
        })
        .await;
    let sent: Vec<Value> = l
        .recs("reviewCardAnswered")
        .iter()
        .map(|r| json!([r["seq"], r["cardId"], r["answer"]]))
        .collect();
    assert_eq!(
        sent,
        [
            json!([seq + 1, cards[0]["cardId"], "keep"]),
            json!([seq + 2, cards[1]["cardId"], "keep"])
        ]
    );
    assert_eq!(l.last_seq(), seq + 2, "nothing else is stored");
    assert_eq!(l.trail(), ["answered kept", "answered kept"]);
    assert_eq!(l.snap(), before);
    let l = l.restart().await;
    assert_eq!(l.last_seq(), seq + 2, "once");
    assert_eq!(l.click().await["taskIds"], json!([t1, t2]));
    l.audit().await;
}

/// T-O6-69 a (R1, N5, S27, A3b): an answer with no bring-back is finished at start from its own record, its event first, with no card and no prompt.
#[tokio::test]
async fn t69_an_answer_is_finished() {
    for sent in [false, true] {
        let l = L::new(if sent { "69s" } else { "69" }).await;
        let t1 = l.done(&[a(HOOK), m(APP)]).await;
        let (card, seq) = (l.card(), l.last_seq());
        let l = l
            .cut(|home, chat| {
                if sent {
                    answered_and_sent(home, chat, &card, "broughtBack", seq);
                } else {
                    answered(home, chat, &card, "broughtBack");
                }
            })
            .await;
        assert_eq!(
            l.trail(),
            ["answered broughtBack", "bringBackStarted", "broughtBack"]
        );
        assert_eq!(l.brought(), [vec![t1]]);
        let after = l.messages();
        assert_eq!(
            since(&after, usize::try_from(seq).expect("seq")),
            ["reviewCardAnswered", "taskBroughtBack"]
        );
        assert_eq!(l.text(HOOK).as_deref(), Some("new\n"));
        assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
        l.audit().await;
        let l = l.restart().await;
        assert_eq!(l.messages(), after, "once");
    }
}

/// T-O6-69 b, 61 b, 62 a (R1, A3b, U7): a risky path the card didn't show is held by the repair, not consented; the next click shows it on a card.
#[tokio::test]
async fn t69_newly_risky_is_held() {
    let l = L::new("69b").await;
    let t1 = l.done(&[a(HOOK), m(APP)]).await;
    let card = l.card();
    l.hooks("src");
    let before = l.snap();
    let l = l
        .cut(|home, chat| answered(home, chat, &card, "broughtBack"))
        .await;
    assert_eq!(l.trail(), ["answered broughtBack", "held riskyPath"]);
    assert_eq!(l.trecs("bringBackHeld")[0]["paths"], json!([APP]));
    assert_eq!(l.snap(), before, "not even the path the card showed");
    assert_eq!(l.cards().len(), 1, "the repair stores no card");
    let r = l.click().await;
    let second = l.card();
    assert_eq!(
        r,
        json!({ "taskIds": [t1], "broughtBack": false, "reviewCardId": second["cardId"] })
    );
    assert_eq!(second["riskyPaths"], json!([HOOK, APP]));
    assert_eq!(l.bring().await["broughtBack"], true);
    l.audit().await;
}

/// T-O6-62 a, b (A3b, N7): the stored answer's risky paths are the consent: one left out holds the task.
#[tokio::test]
async fn t62_only_the_listed_paths() {
    for listed in [false, true] {
        let l = L::new(if listed { "62y" } else { "62" }).await;
        l.done(&[a(HOOK), a(".husky/other")]).await;
        let mut card = l.card();
        if !listed {
            card["riskyPaths"] = json!([HOOK]);
        }
        let l = l
            .cut(|home, chat| answered(home, chat, &card, "broughtBack"))
            .await;
        if listed {
            assert_eq!(l.trail().last().map(String::as_str), Some("broughtBack"));
            assert!(l.text(HOOK).is_some());
        } else {
            assert_eq!(l.trail(), ["answered broughtBack", "held riskyPath"]);
            let held = &l.trecs("bringBackHeld")[0]["paths"];
            assert_eq!(held, &json!([".husky/other"]));
            assert_eq!(l.text(HOOK), None);
        }
        l.audit().await;
    }
}

/// T-O6-69 c (R1): once a bring-back record names the answer's tasks, the answer starts nothing more; an interrupted write is P2.8 W5's.
#[tokio::test]
async fn t69_a_begun_bring_back_is_not_started_again() {
    let l = L::new("69c").await;
    let t1 = l.done(&[a(HOOK)]).await;
    l.bring().await;
    let l = l
        .cut(|home, chat| {
            only_tasks(home, chat, |r| r["type"] != "broughtBack");
            keep_messages(home, chat, |r| r["type"] != "taskBroughtBack");
        })
        .await;
    assert_eq!(
        l.trail(),
        ["answered broughtBack", "bringBackStarted", "broughtBack"]
    );
    assert_eq!(l.brought(), [vec![t1]]);
    l.done(&[a(".husky/two"), m(APP)]).await;
    l.user(APP, "mine\n");
    l.bring().await;
    let held = l.trail();
    assert_eq!(held.last().map(String::as_str), Some("held clash"));
    l.user(APP, "v1\n");
    let l = l.restart().await;
    assert_eq!(l.trail(), held, "a held answer waits for the click");
    assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
    l.audit().await;
}

/// Fable's item 32 (R1, A5, D3): a Bring back answer whose bring-back failed starts nothing once the user kept its tasks on a later card.
#[tokio::test]
async fn t69_a_later_keep_replaces_the_answer() {
    let l = L::new("69k").await;
    let t1 = l.done(&[a(HOOK)]).await;
    let broken = NoBackups::new(&l);
    let first = l.card();
    let r = l.answer(&id(&first), "bringBack", None).await;
    assert_eq!(code(&r), Some(-32603), "an I/O error: {r}");
    assert_eq!(l.trail(), ["answered broughtBack"], "the answer stands");
    let t2 = l.done(&[m(APP)]).await;
    drop(broken);
    let second = l.card();
    assert_eq!(second["taskIds"], json!([t1, t2]));
    l.keep().await;
    let before = (l.snap(), l.tasks(), l.messages());
    let l = l.restart().await;
    assert_eq!((l.snap(), l.tasks(), l.messages()), before);
    assert_eq!(l.text(HOOK), None);
    let r = l.click().await;
    assert_eq!(r["taskIds"], json!([t1, t2]), "still waiting: {r}");
    assert!(r["reviewCardId"].is_string(), "and asked again: {r}");
    l.audit().await;
}

/// Fable's item 32 (R1, D3; pol0 HF1): of two Bring back answers over a task, the start runs the later one only, with its tasks and its risky paths; failing there too it is held, and waits for a press.
#[tokio::test]
async fn t69_the_later_answer_runs() {
    for lasts in [false, true] {
        let l = L::new(if lasts { "69lb" } else { "69l" }).await;
        let t1 = l.done(&[a(HOOK)]).await;
        let mut broken = Some(NoBackups::new(&l));
        let needed = ["diff"];
        let r = l.answer(&id(&l.card()), "bringBack", Some(&needed)).await;
        assert_eq!(code(&r), Some(-32603), "{r}");
        let t2 = l.done(&[a(".husky/two")]).await;
        let r = l.answer(&id(&l.card()), "bringBack", Some(&needed)).await;
        assert_eq!(code(&r), Some(-32603), "{r}");
        if !lasts {
            broken = None;
        }
        let mut l = l.restart().await;
        drop(broken);
        let mut trail = vec!["answered broughtBack", "answered broughtBack"];
        if lasts {
            trail.push("held applyFailed");
            assert_eq!(l.trail(), trail);
            assert_eq!(l.trecs("bringBackHeld")[0]["taskIds"], json!([t1, t2]));
            l = l.restart().await;
            assert_eq!(l.trail(), trail, "it waits for a press");
            let r = l.click().await;
            assert_eq!(r, json!({ "taskIds": [t1, t2], "broughtBack": true }));
        }
        trail.extend(["bringBackStarted", "broughtBack"]);
        assert_eq!(l.trail(), trail);
        assert_eq!(l.brought(), [vec![t1, t2]]);
        assert!(l.text(HOOK).is_some() && l.text(".husky/two").is_some());
        l.audit().await;
    }
}

/// T-O6-70 (R1, pol0 HF1): a git error in one chat's repair is logged and holds its tasks, with no paths; the next chat is repaired, and the first one waits for a press.
#[tokio::test]
async fn t70_an_error_does_not_stop_the_start() {
    let l = L::new("70").await.and_chat().await;
    let mut cards = Vec::new();
    for n in 0..2 {
        l.at(n);
        let task = l.done(&[a(&format!(".husky/c{n}"))]).await;
        cards.push((l.id().to_owned(), l.card(), l.last_seq(), task));
    }
    l.at(0);
    let clone = l.chat().clone.clone();
    let mut gone = None;
    let l = l
        .cut(|home, _| {
            for (chat, card, seq, _) in &cards {
                answered_and_sent(home, chat, card, "broughtBack", *seq);
            }
            gone = Some(Aside::tree(&clone, "HEAD"));
        })
        .await;
    let trail = ["answered broughtBack", "held applyFailed"];
    assert_eq!(l.trail(), trail);
    let held = l.recs("taskBringBackHeld");
    assert_eq!(held.len(), 1);
    assert_eq!(held[0]["taskIds"], json!([cards[0].3]));
    assert_eq!(held[0]["paths"], json!([]), "git can't say them");
    assert_eq!(l.cards().len(), 1);
    assert_eq!(l.text(".husky/c0"), None);
    let said = diagnosed(l.chat());
    assert!(
        said.iter().any(|s| s.contains("could not be brought back")),
        "{said:#?}"
    );
    l.at(1);
    assert_eq!(l.trail().last().map(String::as_str), Some("broughtBack"));
    assert!(l.text(".husky/c1").is_some());
    l.at(0);
    let l = l.cut(|_, _| drop(gone)).await;
    assert_eq!(l.trail(), trail, "it waits for a press");
    let r = l.click().await;
    assert_eq!(
        r,
        json!({ "taskIds": [cards[0].3], "broughtBack": true }),
        "the answer still counts"
    );
    assert!(l.text(".husky/c0").is_some());
    l.audit().await;
}

/// T-O6-71 a, b, c, 72 a (R3, D1, D2): a card a crash kept from being stored is stored at start, nothing written, the mirror whole; a stored card isn't stored again.
#[tokio::test]
async fn t71_a_missing_card() {
    for mirrored in [false, true] {
        let l = L::new(if mirrored { "71m" } else { "71" }).await;
        let end = fin_as("did it", "inspect", "auth");
        let t1 = l.close_with(&[m(LOGIN), m("tests/a.rs")], end).await;
        let (live, gate, before) = (l.card(), l.gate_of(&t1), l.snap());
        let l = l
            .cut(|home, chat| after_close(home, chat, &t1, mirrored))
            .await;
        assert_eq!(l.gate_of(&t1), gate, "T-O6-72: every field of the mirror");
        let cards = l.cards();
        assert_eq!(cards.len(), 1);
        for key in ["taskIds", "level", "reasons", "tasks", "sections", "mode"] {
            assert_eq!(cards[0][key], live[key], "{key}");
        }
        for key in ["baseCommit", "headCommit", "riskyPaths"] {
            assert_eq!(cards[0][key], live[key], "{key}");
        }
        assert_eq!(l.trail(), Vec::<String>::new());
        assert_eq!(l.snap(), before);
        l.audit().await;
        let stored = l.messages();
        let l = l.restart().await;
        assert_eq!(l.messages(), stored, "once");
        assert_eq!(l.click().await["reviewCardId"], cards[0]["cardId"]);
    }
}

/// T-O6-71 d, e (R3): no card for a last task closed at `auto` and cut off before its bring-back, nor for one closed as abandoned.
#[tokio::test]
async fn t71_no_card() {
    let l = L::new("71d").await;
    let broken = NoBackups::new(&l);
    l.done(&[m(APP)]).await;
    drop(broken);
    assert_eq!(l.trail(), ["held applyFailed"]);
    let l = l
        .cut(|home, chat| {
            only_tasks(home, chat, |r| r["type"] != "bringBackHeld");
            keep_messages(home, chat, |r| r["type"] != "taskBringBackHeld");
        })
        .await;
    assert!(l.cards().is_empty() && l.trail().is_empty());
    l.act_ok("bringBack").await;

    l.abandoned(&[m(LOGIN)]).await;
    let before = l.messages();
    let l = l.restart().await;
    assert_eq!(l.messages(), before);
    assert_eq!(l.cards(), Vec::<Value>::new());
    l.audit().await;
}

/// T-O6-71 g (R3, A6): a done task no record names gets a card over every waiting task, a kept one included.
#[tokio::test]
async fn t71_behind_a_kept_task() {
    let l = L::new("71g").await;
    let t1 = l.done(&[a(HOOK)]).await;
    l.keep().await;
    let first = id(&l.card());
    let t2 = l.done(&[m(APP)]).await;
    let l = l
        .cut(|home, chat| {
            keep_messages(home, chat, |r| {
                r["type"] != "reviewCard" || r["cardId"] == first.as_str()
            });
        })
        .await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t1, t2]));
    assert_eq!(reasons(&card), ["riskyPath:approve[.husky/pre-commit]"]);
    assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
    l.audit().await;
}

/// T-O6-72 b, c (D1, D2, P2.5 C7): after a crash before the mirror, Mark done's and Close task's records are rebuilt whole, `surface` and `testFilesAtStart` included.
#[tokio::test]
async fn t72_the_mirror_after_a_crash() {
    for close in ["markDone", "close"] {
        let l = L::new(&format!("72{close}")).await;
        let t1 = l.leave(&[m("tests/a.rs")]).await;
        l.act_ok(close).await;
        let gate = l.gate_of(&t1);
        assert_eq!(gate["surface"]["flag"], "weakening", "{gate}");
        assert_eq!(gate["testFilesAtStart"], true, "{gate}");
        let l = l
            .cut(|home, chat| after_close(home, chat, &t1, false))
            .await;
        assert_eq!(l.gate_of(&t1), gate, "{close}");
        assert_eq!(l.cards().len(), usize::from(close == "markDone"));
        l.audit().await;
    }
}

/// T-O6-73 (R4, K1): after each step a restarted daemon has the live one's pending card, with the mode it was stored in, and never an older one.
#[tokio::test]
async fn t73_rebuilt_equals_live() {
    let l = L::new("73").await;
    l.mode("acceptEdits").await;
    l.done(&[m(LOGIN)]).await;
    let c1 = l.card();
    assert_eq!(c1["mode"], "acceptEdits");
    let live = l.pending().await;
    let l = l.restart().await;
    assert_eq!(l.pending().await, live);
    assert_eq!(l.click().await["reviewCardId"], c1["cardId"]);
    l.mode("ask").await;
    assert_eq!(
        l.click().await["reviewCardId"],
        c1["cardId"],
        "a mode change is not a new card"
    );
    l.done(&[m(APP)]).await;
    let c2 = l.card();
    assert_eq!(c2["mode"], "ask");
    let live = l.pending().await;
    let l = l.restart().await;
    assert_eq!(l.pending().await, live);
    let r = l.answer(&id(&c1), "keep", None).await;
    assert_eq!(reason(&r), Some("unknownCard"), "{r}");
    assert_eq!(l.click().await["reviewCardId"], c2["cardId"]);
    assert_eq!(l.pending().await, (c2["cardId"].clone(), json!("ask")));
    l.keep().await;
    assert_eq!(l.pending().await, (Value::Null, Value::Null));
    let live = l.pending().await;
    let l = l.restart().await;
    assert_eq!(l.pending().await, live);
    for card in [&c1, &c2] {
        let r = l.answer(&id(card), "bringBack", Some(&["diff"])).await;
        assert_eq!(reason(&r), Some("unknownCard"), "nothing is pending: {r}");
    }
    l.done(&[m("README.md")]).await;
    let c3 = l.card();
    let live = l.pending().await;
    let l = l.restart().await;
    assert_eq!(l.pending().await, live);
    assert_eq!(l.click().await["reviewCardId"], c3["cardId"]);
    assert_eq!(l.cards().len(), 3);
    l.audit().await;
}

/// T-O6-74 (N5, S27, R): cut at each point of the answer's flow, the task ends brought back once by the one answer, or held with that answer still good.
#[tokio::test]
async fn t74_every_kill_point() {
    const POINTS: [&str; 7] = [
        "taskFinished",
        "mirror",
        "card",
        "answered",
        "answeredSent",
        "started",
        "written",
    ];
    for point in POINTS {
        let l = L::new(&format!("74{}{}", &point[..2], point.len())).await;
        let t1 = l.done(&[a(HOOK), m(LOGIN)]).await;
        let (card, seq, before) = (l.card(), l.last_seq(), l.snap());
        let begun = matches!(point, "started" | "written");
        if begun {
            assert_eq!(l.bring().await["broughtBack"], true);
        }
        let repo = l.g.w.repo.clone();
        let l = l
            .cut(|home, chat| match point {
                "taskFinished" => after_close(home, chat, &t1, false),
                "mirror" => no_card(home, chat),
                "answered" => answered(home, chat, &card, "broughtBack"),
                "answeredSent" => answered_and_sent(home, chat, &card, "broughtBack", seq),
                "card" => {}
                _ => {
                    only_tasks(home, chat, |r| r["type"] != "broughtBack");
                    keep_messages(home, chat, |r| r["type"] != "taskBroughtBack");
                    if point == "started" {
                        std::fs::remove_dir_all(repo.join(".husky")).expect("husky");
                        std::fs::write(repo.join(LOGIN), "v1\n").expect("login");
                    }
                }
            })
            .await;
        match point {
            "taskFinished" | "mirror" | "card" => {
                assert_eq!(l.snap(), before, "{point}: nothing without the answer");
                assert_eq!(l.cards().len(), 1, "{point}");
                assert_eq!(l.bring().await["broughtBack"], true, "{point}");
            }
            "started" => {
                assert_eq!(l.snap(), before, "{point}");
                assert_eq!(
                    l.trail().last().map(String::as_str),
                    Some("held interrupted")
                );
                let r = l.click().await;
                assert_eq!(r, json!({ "taskIds": [t1], "broughtBack": true }));
            }
            _ => {}
        }
        assert_eq!(l.brought(), [vec![t1.clone()]], "{point}");
        assert_eq!(l.trecs("reviewAnswered").len(), 1, "{point}");
        assert_eq!(l.recs("reviewCardAnswered").len(), 1, "{point}");
        assert_eq!(l.recs("taskBroughtBack").len(), 1, "{point}");
        assert_eq!(l.cards().len(), 1, "{point}");
        assert_eq!(l.text(LOGIN).as_deref(), Some("v2\n"), "{point}");
        l.audit().await;
        let stored = (l.tasks(), l.messages());
        let l = l.restart().await;
        assert_eq!((l.tasks(), l.messages()), stored, "{point}: a second start");
    }
}
