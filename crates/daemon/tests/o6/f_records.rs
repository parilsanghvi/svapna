//! The records and what is read back from them (D, R4): T-O6-73's rule, 77 to 80, and items 33 and 35.

use serde_json::{Map, Value, json};
use svapna_agent::workspace::review::ReviewBook;

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";
const TEST: &str = "tests/a.rs";

fn keys(v: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = v
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// T-O6-77, 78 (D1, D2, P1, I8): each close with a commit sends its level and reasons, and stores the rest beside them and in the `finished` record.
#[tokio::test]
async fn t77_t78_what_a_close_records() {
    for row in ["pass", "markDone", "anyway", "close"] {
        let l = L::with(&format!("77{}", &row[..2]), |c| c.gate_retries = 0).await;
        let end = fin_as("s", "approve", "look");
        let parts = [m(TEST), m(LOGIN)];
        let task = match row {
            "pass" => l.close_with(&parts, end).await,
            "markDone" => l.marked(&parts).await,
            "close" => l.abandoned(&parts).await,
            _ => {
                std::fs::write(l.g.mark("fail"), "").expect("fail");
                l.run(vec![calls(&[m(TEST), m(LOGIN), end])]).await;
                let mut c = l.g.d.client().await;
                let r = l.g.answer_card(&mut c, l.chat(), "markDone").await;
                assert!(r["result"]["commit"].is_string(), "{r}");
                l.g.task_id(l.chat())
            }
        };
        let asked = matches!(row, "pass" | "anyway");
        let mut reasons = vec![
            json!({ "row": "criticalPath", "level": "inspect", "paths": [LOGIN], "omitted": 0 }),
            json!({ "row": "testChange", "level": "approve", "paths": [TEST], "omitted": 0 }),
        ];
        if asked {
            reasons.push(json!({ "row": "agent", "level": "approve", "detail": "approve" }));
        }
        let review = json!({ "level": "inspect", "reasons": reasons });
        let finished = l.finished(&task);
        assert_eq!(finished["review"], review, "{row}");

        let mut stored = review;
        if asked {
            stored["agent"] = json!({ "level": "approve", "reason": "look" });
        }
        stored["minimum"] = json!("auto");
        stored["configState"] = json!("ok");
        stored["guardPaths"] = json!([TEST]);
        stored["guardPathsOmitted"] = json!(0);
        let gate = l.gate_of(&task);
        assert_eq!(gate["review"], stored, "{row}");
        assert_eq!(gate["surface"]["flag"], "weakening", "{row}: {gate}");
        assert_eq!(gate["testFilesAtStart"], true, "{row}: {gate}");
        assert_eq!(gate["ran"], asked, "{row}: {gate}");
        assert_eq!(finished["taskRecord"]["gate"], gate, "D1: {row}");
        l.audit().await;
    }
}

/// T-O6-79 (D3): an answer's record holds these fields and no label of what it means.
#[tokio::test]
async fn t79_the_answers_record() {
    let l = L::new("79").await;
    let t1 = l.done(&[a(HOOK)]).await;
    l.keep().await;
    let t2 = l.done(&[m(LOGIN)]).await;
    l.bring().await;
    let stored = l.trecs("reviewAnswered");
    let want = [
        ("kept", "approve", json!([t1])),
        ("broughtBack", "inspect", json!([t1, t2])),
    ];
    assert_eq!(stored.len(), want.len());
    for ((record, card), (answer, at, tasks)) in stored.iter().zip(l.cards()).zip(want) {
        let own: Vec<&str> = keys(record).into_iter().filter(|k| *k != "v").collect();
        assert_eq!(
            own,
            [
                "answer",
                "at",
                "cardId",
                "level",
                "riskyPaths",
                "taskIds",
                "type"
            ]
        );
        assert_eq!(record["cardId"], card["cardId"]);
        assert_eq!(record["answer"], answer);
        assert_eq!(record["level"], at);
        assert_eq!(record["taskIds"], tasks);
        assert_eq!(record["riskyPaths"], json!([HOOK]));
    }
    l.audit().await;
}

fn record(v: &Value) -> Map<String, Value> {
    v.as_object().expect("an object").clone()
}

fn card(id: &str, tasks: &[&str]) -> Map<String, Value> {
    record(&json!({
        "v": 1, "seq": 1, "type": "reviewCard", "cardId": id, "taskIds": tasks,
        "headCommit": "h", "mode": "ask", "level": "approve", "reasons": [], "tasks": [],
        "sections": [], "riskyPaths": [],
    }))
}

fn answered(id: &str, answer: &str) -> Map<String, Value> {
    record(&json!({
        "type": "reviewAnswered", "cardId": id, "taskIds": ["t"], "answer": answer,
        "level": "approve", "riskyPaths": [], "at": "2026-12-21T10:00:00.000Z",
    }))
}

/// T-O6-73 (R4, U1): the pending card is the newest one unless answered; an older unanswered card is never it.
#[test]
fn t73_the_pending_card() {
    let pending = |records: &[Map<String, Value>]| {
        let mut book = ReviewBook::default();
        for r in records {
            book.apply(r);
        }
        book.pending().map(|c| c.card_id.clone())
    };
    let (c1, c2) = (|| card("c1", &["t"]), || card("c2", &["t"]));
    assert_eq!(pending(&[]), None);
    assert_eq!(pending(&[c1()]).as_deref(), Some("c1"));
    assert_eq!(pending(&[c1(), c2()]).as_deref(), Some("c2"));
    for answer in ["broughtBack", "kept"] {
        assert_eq!(pending(&[c1(), c2(), answered("c2", answer)]), None);
        assert_eq!(
            pending(&[answered("c2", answer), c1(), c2()]),
            None,
            "tasks.jsonl is read first"
        );
        assert_eq!(
            pending(&[c1(), answered("c1", answer), c2()]).as_deref(),
            Some("c2")
        );
    }
}

/// The home as a daemon from before O6 left it: no review in any record.
fn before_reviews(home: &std::path::Path, chat: &str) {
    let dir = home.join("chats").join(chat);
    for name in ["messages.jsonl", "tasks.jsonl"] {
        let path = dir.join(name);
        let mut out = String::new();
        for mut r in jsonl(&path) {
            if r["type"] == "reviewCard" {
                continue;
            }
            if let Some(o) = r.as_object_mut() {
                o.remove("review");
            }
            for gate in ["/taskRecord/gate", "/gate"] {
                if let Some(o) = r.pointer_mut(gate).and_then(Value::as_object_mut) {
                    for key in ["review", "surface", "testFilesAtStart"] {
                        o.remove(key);
                    }
                }
            }
            out.push_str(&format!("{r}\n"));
        }
        std::fs::write(&path, out).expect("write");
    }
}

/// T-O6-80 (D5, U2): a task closed before O6 has no floor of its own; the whole change's rows alone decide on the click.
#[tokio::test]
async fn t80_a_task_from_before() {
    for (path, held) in [(LOGIN, true), (APP, false)] {
        let l = L::new(if held { "80" } else { "80a" }).await;
        let t1 = l.leave(&[m(path)]).await;
        l.user(path, "mine\n");
        l.act_ok("close").await;
        let l = l.cut(before_reviews).await;
        assert!(l.floor(&t1).is_none());
        l.user(path, "v1\n");
        let r = l.click().await;
        if held {
            let card = l.card();
            assert_eq!(r["reviewCardId"], card["cardId"], "{r}");
            assert_eq!(reasons(&card), ["criticalPath:inspect[src/auth/login.rs]"]);
            assert_eq!(card["tasks"], json!([{ "taskId": t1, "level": "auto" }]));
            assert_eq!(l.text(path).as_deref(), Some("v1\n"));
        } else {
            assert_eq!(r, json!({ "taskIds": [t1], "broughtBack": true }));
            assert_eq!(l.cards(), Vec::<Value>::new());
        }
    }
}

/// T-O6-80 (D4, P2): the card and its answer each take their own `seq` and are replayed in order.
#[tokio::test]
async fn t80_events_in_order() {
    let l = L::new("80s").await;
    l.done(&[a(HOOK)]).await;
    l.bring().await;
    let mut c = l.listen_after(0).await;
    let last = l.last_seq();
    let mut seen = Vec::new();
    for want in 1..=last {
        let next = c
            .chat_event(l.id(), std::time::Duration::from_secs(10))
            .await;
        let next = next.expect("an event");
        assert_eq!(next["seq"], want);
        seen.push(word(&next["event"]["type"]));
    }
    let at = |t: &str| seen.iter().position(|s| s == t).expect("stored");
    assert!(at("taskFinished") < at("reviewCard"));
    assert!(at("reviewCard") < at("reviewCardAnswered"));
    assert!(at("reviewCardAnswered") < at("taskBroughtBack"));
    l.audit().await;
}

/// Item 33 (K1, U4): in a private copy that began with no commit a card has no `baseCommit`; the next one after its bring-back has.
#[tokio::test]
async fn t49_a_copy_that_began_empty() {
    let l = L::with("33", |c| c.test.clear()).await;
    let repo = l.g.w.repo.clone();
    gout(&repo, &["checkout", "-q", "--orphan", "empty"]);
    gout(&repo, &["rm", "-rfq", "."]);
    for e in std::fs::read_dir(&repo).expect("repo").flatten() {
        assert_eq!(e.file_name(), ".git", "nothing left for a baseline");
    }
    let l = l.and_chat().await;
    l.at(1);
    let t1 = l.done(&[wr(LOGIN, "v1\n")]).await;
    let first = l.card();
    assert!(first.get("baseCommit").is_none(), "{first}");
    assert_eq!(first["headCommit"], json!(tip(&l.chat().clone)));
    assert_eq!(sections(&first), ["criticalPaths*[src/auth/login.rs]"]);
    let r = l.bring().await;
    assert_eq!(r, json!({ "taskIds": [t1], "broughtBack": true }));
    l.done(&[m(LOGIN)]).await;
    assert_eq!(l.card()["baseCommit"], first["headCommit"]);
}

/// Item 35 (S4, U5): the review step run again for one close keeps the equal pending card.
#[tokio::test]
async fn t38_the_step_twice() {
    let l = L::new("35x").await;
    let t1 = l.done(&[a(HOOK), m(LOGIN)]).await;
    let stored = l.messages();
    for _ in 0..2 {
        assert_eq!(l.click().await["reviewCardId"], l.cards()[0]["cardId"]);
    }
    let l = l.restart().await;
    assert_eq!(l.click().await["taskIds"], json!([t1]));
    assert_eq!(l.messages(), stored);
    l.audit().await;
}
