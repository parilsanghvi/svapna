//! Mark done during a gate and around it (M1 to M4): T-O3-47 to 52 and 97.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::ProjectCheck;

use crate::g_repair::{cleanups, cut_to, end_of, stopped_by_restart, types};
use crate::h::*;

/// Large enough that hashing it holds a staging for a second or more; sparse, so making it costs nothing.
const BIG: &str = "truncate -s 300M big.bin";

/// A check that takes the clone's index lock, starts a sleeper and waits.
fn locking(g: &G) -> ProjectCheck {
    ck(
        "lock",
        &format!(
            "touch .git/index.lock; sleep 600 & {PID_OF} > {}; {}",
            g.at("sleeper"),
            g.waiting("w")
        ),
    )
}

fn again(g: &G, name: &str) {
    for end in ["started", "go"] {
        let _ = std::fs::remove_file(g.mark(&format!("{name}.{end}")));
    }
}

/// The edit, then `finish_task` with a call after it in the same turn.
fn finishing(g: &G) -> Vec<Reply> {
    vec![
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), sh(&format!("touch {}", g.at("y")))]),
    ]
}

/// T-O3-47 (M2, R1, P1, D5, Q27, O3-A16): Mark done kills the check, cancels the run, answers every call, then closes as the user's, and answers last.
#[tokio::test]
async fn t47_mark_done_during_a_check() {
    let g = G::new("t47");
    let look = Look::start();
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![locking(&g)], vec![g.mk("c")]))
        .await;
    g.begin(&mut c, &chat, finishing(&g)).await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let sleeper = g.mark("sleeper");
    assert!(look.marked(&sleeper).is_some());
    assert!(chat.clone.join(".git").join("index.lock").exists());
    let task = g.task_id(&chat);
    let start = baseline(&g.d, &chat.id);
    let last = seq_of(&g.d, &chat.id, |r| r["type"] == "gateProgress");
    let mut other = g.d.client().await;
    let r = act(&mut other, "markDone", &chat.id).await;
    assert_eq!(look.marked(&sleeper), None, "P2.3 K1");
    assert_eq!(
        types(&g, &chat, last)[..4],
        ["gateFinished", "toolResult", "toolResult", "taskFinished"],
        "answered after these are stored"
    );
    let end = fixed(&g.finished(&chat)[0]);
    assert_eq!(end["result"], "cancelled");
    assert!(end.get("failed").is_none(), "{end}");
    assert_eq!(
        end["layers"],
        json!([layer(
            "tests",
            "stopped",
            &[check_end("lock", "stopped", None)]
        )])
    );
    assert_eq!(
        g.answers(&chat),
        [("ok".to_owned(), CANCELLED.to_owned())],
        "O0-P 3b"
    );
    let trailing = results_of(&g.d, &chat.id).pop().expect("the trailing call");
    assert_eq!(
        (trailing.1.as_str(), &*trailing.2),
        ("notRun", NOT_RUN_FINISHING)
    );
    let (rec, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task,
        "user",
        "done",
        &[("src/a.txt", "modified")],
    );
    assert_eq!(r["result"], json!({ "taskId": task, "commit": commit }));
    assert_eq!(commits_after(&chat.clone, &start).len(), 1);
    assert!(!g.marked("c") && !g.marked("y"));
    assert!(!chat.clone.join(".git").join("index.lock").exists());
    assert_eq!(cleanups(&chat), 1, "R1: one diagnostics line");
    let done = g.task_finished(&chat);
    assert_eq!(done["checks"], "noneRan", "P1");
    assert!(done.get("gate").is_none(), "{done}");
    assert_eq!(rec["gate"]["failedRuns"], 0);
    assert_eq!(rec["gate"]["runs"][0]["result"], "cancelled");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(end_state(&ev)["state"], "finished");
    g.audit(&chat, &ev);

    g.d.wait_idle(&chat.id).await;
    let sent = g.d.tt.model_requests().len();
    g.d.tt.push(say("hello again"));
    g.go(&mut c, &chat).await;
    let requests = g.d.tt.model_requests();
    assert_eq!(requests.len(), sent + 1, "the closed run called no model");
    assert!(pairing(&requests[sent].body).is_ok(), "CALLS");
}

/// T-O3-47 (M2, P2.5 X5, Q10): two windows mark it done during one check, or one does while another stops the run: the first one counts and the other is refused, with the gate ended once.
#[tokio::test]
async fn t47_two_windows() {
    let g = G::new("t47w");
    let (mut a, mut b, mut third) = (g.d.client().await, g.d.client().await, g.d.client().await);
    // The milliseconds between the two requests, `markDone` second: a Stop is stored before it takes effect.
    for (other, gap) in [
        ("task.markDone", 0),
        ("chat.cancel", 0),
        ("chat.cancel", 1),
        ("chat.cancel", 2),
        ("chat.cancel", 4),
        ("chat.cancel", 8),
    ] {
        let chat = g.chat(&mut a).await;
        again(&g, "w");
        g.set(&mut a, &chat, &cfg(vec![g.wait("w")], vec![])).await;
        g.begin(&mut a, &chat, finishing(&g)).await;
        let mut ev = g.started(&mut a, &chat, "w").await;
        let start = baseline(&g.d, &chat.id);
        let (rival, mark) = tokio::join!(b.call(other, json!({ "chatId": chat.id })), async {
            tokio::time::sleep(Duration::from_millis(gap)).await;
            act(&mut third, "markDone", &chat.id).await
        });
        ev.extend(g.rest(&mut a, &chat).await);
        g.d.wait_idle(&chat.id).await;
        let row = format!("{other} {gap}: {mark} {rival}");
        assert_eq!(g.finished(&chat).len(), 1, "{row}");
        let result = word(&g.finished(&chat)[0]["result"]);
        let closes = recs(&g.d, &chat.id, "taskFinished").len();
        assert_eq!(commits_after(&chat.clone, &start).len(), closes, "{row}");
        let won = [&mark, &rival].map(|r| r.get("result").is_some());
        assert_ne!(won[0], won[1], "{row}");
        let why = reason(if won[0] { &rival } else { &mark });
        if other == "task.markDone" {
            assert_eq!(why, Some("chatBusy"), "{row}");
        } else {
            let want = if won[0] { "notRunning" } else { "chatBusy" };
            assert_eq!(why, Some(want), "Q10: {row}");
        }
        let ended = won[0] || other == "task.markDone";
        assert_eq!(closes, usize::from(ended), "{row}");
        let want = if ended { "cancelled" } else { "stopped" };
        assert_eq!(result, want, "{row}");
        g.audit(&chat, &ev);
    }
}

/// T-O3-47 (M2, P1.6 Q5): a message queued during the checks is kept when Mark done closes the task.
#[tokio::test]
async fn t47_a_queued_message_is_kept() {
    let g = G::new("t47q");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    g.begin(&mut c, &chat, finishing(&g)).await;
    g.started(&mut c, &chat, "w").await;
    let spans = json!([{ "text": "and the docs", "origin": "typed" }]);
    let r = c
        .call("chat.queue", json!({ "chatId": chat.id, "spans": spans }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    g.d.tt.route(|_| Some(say("on it")));
    let r = act(&mut c, "markDone", &chat.id).await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    let file = g.d.chat_dir(&chat.id).join("queue.json");
    eventually("the message is delivered or still queued", || {
        let queued = std::fs::read_to_string(&file).unwrap_or_default();
        let sent = recs(&g.d, &chat.id, "userMessage");
        queued.contains("and the docs")
            || sent.iter().any(|m| m.to_string().contains("and the docs"))
    })
    .await;
    assert_eq!(recs(&g.d, &chat.id, "taskFinished").len(), 1);
}

/// The run was cancelled once, and the user's close committed the edit and `file`.
#[track_caller]
fn cancelled_and_closed(g: &G, chat: &Chat, r: &Value, file: &str) {
    let commit = word(&r["result"]["commit"]);
    assert!(!commit.is_empty(), "{r}");
    let ends: Vec<String> = g
        .finished(chat)
        .iter()
        .map(|r| word(&r["result"]))
        .collect();
    assert_eq!(ends, ["cancelled"]);
    assert_eq!(g.answers(chat), [("ok".to_owned(), CANCELLED.to_owned())]);
    let done = g.task_finished(chat);
    assert_eq!(done["by"], "user");
    assert_eq!(done["closedAs"], "done");
    assert_eq!(done["checks"], "noneRan", "Z13");
    let files = gout(&chat.clone, &["ls-tree", "-r", "--name-only", &commit]);
    assert!(files.lines().any(|f| f == file), "{file}: {files}");
    let edited = gout(&chat.clone, &["show", &format!("{commit}:src/a.txt")]);
    assert!(edited.contains("A2"), "{edited}");
}

/// T-O3-48 d, 52 (M2, M4, Z28): Mark done sent as T1 has been taken either cancels the run and commits a fresh staging, or comes too late and the agent's close commits T1; never a mix.
#[tokio::test]
async fn t48_after_t1() {
    let g = G::new("t48d");
    let mut c = g.d.client().await;
    let mut other = g.d.client().await;
    for n in 0..4 {
        let chat = g.chat(&mut c).await;
        let start = baseline(&g.d, &chat.id);
        g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
        let late = chat.clone.join("late.txt");
        let reached = std::sync::Arc::new(tokio::sync::Notify::new());
        g.seams.after_t1(Some(Box::new({
            let reached = std::sync::Arc::clone(&reached);
            move || {
                std::fs::write(&late, "late\n").expect("late");
                reached.notify_one();
            }
        })));
        let params = json!({ "chatId": chat.id });
        g.d.tt.push_all(finishing(&g));
        let (ev, r) = tokio::join!(g.go(&mut c, &chat), async {
            reached.notified().await;
            other.call("task.markDone", params).await
        });
        assert_eq!(g.finished(&chat).len(), 1, "{n}: {r}");
        if r.get("result").is_some() {
            cancelled_and_closed(&g, &chat, &r, "late.txt");
        } else {
            let why = reason(&r);
            assert!(matches!(why, Some("chatBusy" | "noOpenTask")), "{n}: {r}");
            assert_eq!(g.finished(&chat)[0]["result"], "passed", "{n}");
            let done = g.task_finished(&chat);
            assert_eq!(done["by"], "agent", "{n}");
            let commit = word(&done["commit"]);
            let judged = g.seams.judged().pop().expect("T1");
            assert_eq!(tree(&chat.clone, &commit), judged.tree, "{n}");
        }
        assert_eq!(commits_after(&chat.clone, &start).len(), 1, "{n}");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
    g.seams.after_t1(None);
}

/// T-O3-48 e (M2, Z28): Mark done while T1 is staged: that staging's tree is used nowhere, and the commit holds a file written meanwhile.
#[tokio::test]
async fn t48_during_t1() {
    let g = G::new("t48e");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![ck("big", BIG)], vec![]))
        .await;
    g.begin(&mut c, &chat, finishing(&g)).await;
    let mut ev = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    while g.logged(&chat).is_empty() {
        assert!(Instant::now() < deadline, "the check never ended: {ev:#?}");
        let n = c.chat_event(&chat.id, Duration::from_millis(5)).await;
        let Some(n) = n else { continue };
        let e = n["event"].clone();
        if e["type"] == "permissionAsked" {
            answer(&mut c, &chat.id, &e, "allowOnce").await;
        }
        ev.push((n["seq"].as_u64().expect("seq"), e));
    }
    std::fs::write(chat.clone.join("during.txt"), "during\n").expect("during");
    let mut other = g.d.client().await;
    let r = act(&mut other, "markDone", &chat.id).await;
    ev.extend(g.rest(&mut c, &chat).await);
    cancelled_and_closed(&g, &chat, &r, "during.txt");
    assert_eq!(g.logged(&chat)[0]["outcome"], "passed");
    assert!(g.seams.judged().is_empty(), "no run went past T1");
    g.audit(&chat, &ev);
}

/// T-O3-49 (M2, C5, Q27): the close fails while staging or while committing: the run stays cancelled, the task open and the user told; the next Mark done closes with no gate.
#[tokio::test]
async fn t49_the_close_fails() {
    let g = G::new("t49");
    let mut c = g.d.client().await;
    for at in ["staging", "commit"] {
        let chat = g.chat(&mut c).await;
        again(&g, "w");
        g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
        g.begin(&mut c, &chat, finishing(&g)).await;
        let mut ev = g.started(&mut c, &chat, "w").await;
        let start = tip(&chat.clone);
        let last = seq_of(&g.d, &chat.id, |r| r["type"] == "gateProgress");
        let lock = if at == "staging" {
            index_lock(&g.d, &chat.id)
        } else {
            let name = format!("{}.lock", branch_ref(&chat.clone));
            chat.clone.join(".git").join(name)
        };
        if at == "staging" {
            std::fs::write(&lock, "").expect("lock");
        } else {
            // R1 clears a lock file a check left, so this one is a folder.
            std::fs::create_dir_all(lock.join("kept")).expect("lock");
        }
        let mut other = g.d.client().await;
        let r = act(&mut other, "markDone", &chat.id).await;
        assert_eq!(code(&r), Some(-32602), "{at}: {r}");
        assert_eq!(reason(&r), Some("commitFailed"), "{at}: {r}");
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(
            types(&g, &chat, last),
            [
                "gateFinished",
                "toolResult",
                "toolResult",
                "error",
                "taskState"
            ],
            "{at}"
        );
        assert_eq!(end_state(&ev)["state"], "stopped", "{at}");
        assert_eq!(end_state(&ev)["reason"], "commitFailed", "{at}");
        assert_eq!(g.finished(&chat)[0]["result"], "cancelled", "{at}");
        assert_eq!(g.answers(&chat), [("ok".to_owned(), CANCELLED.to_owned())]);
        assert_eq!(trecs(&g.d, &chat.id, "finished"), Vec::<Value>::new());
        assert_eq!(tip(&chat.clone), start, "{at}");
        g.d.wait_idle(&chat.id).await;
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true, "{at}");
        g.audit(&chat, &ev);
        let _ = std::fs::remove_file(&lock);
        let _ = std::fs::remove_dir_all(&lock);
        let gates = g.gates(&chat);
        let (r, _) = act_read(&mut c, "markDone", &chat.id).await;
        assert!(r["result"]["commit"].is_string(), "{at}: {r}");
        assert_eq!(g.gates(&chat), gates, "{at}: no gate");
        assert_eq!(commits_after(&chat.clone, &start).len(), 1, "{at}");
        assert_eq!(g.marked_text("w.started").lines().count(), 1, "{at}");
    }
}

/// T-O3-50, 56 (M2, R10, P1.5 R2): a crash at each record of a cancelled run leaves every call answered once, the task open, and Mark done able to close it.
#[tokio::test]
async fn t50_cuts_in_a_cancelled_run() {
    let g = G::with("t50", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut cuts = Vec::new();
    for stored in 0..3_u64 {
        let chat = g.chat(&mut c).await;
        again(&g, "w");
        g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
        g.begin(&mut c, &chat, finishing(&g)).await;
        g.started(&mut c, &chat, "w").await;
        let lock = index_lock(&g.d, &chat.id);
        std::fs::write(&lock, "").expect("lock");
        let r = act(&mut c, "markDone", &chat.id).await;
        assert_eq!(reason(&r), Some("commitFailed"), "{r}");
        g.rest(&mut c, &chat).await;
        g.d.wait_idle(&chat.id).await;
        std::fs::remove_file(&lock).expect("unlock");
        let end = seq_of(&g.d, &chat.id, |r| r["type"] == "gateFinished");
        cuts.push((chat, end + stored));
    }
    drop(c);
    let g = g
        .restart(|home| {
            for (chat, cut) in &cuts {
                cut_to(home, chat, *cut);
            }
        })
        .await;
    let rest = ["toolResult", "toolResult", "error", "taskState"];
    for (stored, (chat, cut)) in cuts.iter().enumerate() {
        assert_eq!(types(&g, chat, *cut), rest[stored..], "{stored}");
        assert_eq!(
            g.answers(chat),
            [("ok".to_owned(), CANCELLED.to_owned())],
            "{stored}"
        );
        assert_eq!(g.finished(chat).len(), 1, "{stored}");
        stopped_by_restart(&g, chat);
        g.audit(chat, &[]);
    }
    let before: Vec<_> = cuts.iter().map(|(chat, _)| g.records(chat)).collect();
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    for ((chat, _), before) in cuts.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "a second repair");
        let (r, _) = act_read(&mut c, "markDone", &chat.id).await;
        assert!(r["result"]["commit"].is_string(), "{r}");
        g.d.wait_idle(&chat.id).await;
        g.d.tt.push(say("hello"));
        let ev = g.go(&mut c, chat).await;
        g.audit(chat, &ev);
    }
}

/// T-O3-51 (M3, P2.5 X5): Close task and Discard wait for a Stop: refused during a check, which goes on.
#[tokio::test]
async fn t51_close_and_discard_during_a_check() {
    let g = G::new("t51");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    g.begin(&mut c, &chat, finishing(&g)).await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let before = g.records(&chat);
    let mut other = g.d.client().await;
    for method in ["close", "discard"] {
        let r = act(&mut other, method, &chat.id).await;
        assert_eq!(code(&r), Some(-32602), "{method}: {r}");
        assert_eq!(reason(&r), Some("chatBusy"), "{method}: {r}");
    }
    assert_eq!(g.records(&chat), before);
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.finished(&chat)[0]["result"], "passed");
    assert_eq!(g.task_finished(&chat)["by"], "agent");
    g.audit(&chat, &ev);
}

/// T-O3-52 (M1, M4, E9): with a card pending, each task action closes the task with no check, and the card can't be answered any more, also after a restart.
#[tokio::test]
async fn t52_task_actions_on_a_pending_card() {
    let g = G::new("t52");
    let mut c = g.d.client().await;
    let mut rows = Vec::new();
    for method in ["markDone", "close", "discard"] {
        let chat = g.chat(&mut c).await;
        g.to_card(&mut c, &chat, cfg(vec![fail("f")], vec![])).await;
        let card = word(&g.card(&chat)["cardId"]);
        let checks = g.logged(&chat).len();
        let (r, _) = act_read(&mut c, method, &chat.id).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        assert_eq!(g.logged(&chat).len(), checks, "{method}: no check");
        let end = if method == "discard" {
            "taskDiscarded"
        } else {
            "taskFinished"
        };
        assert_eq!(recs(&g.d, &chat.id, end).len(), 1, "{method}");
        g.d.wait_idle(&chat.id).await;
        let gates = g.gates(&chat);
        for answer in ["tryAgain", "markDone", "keepWorking"] {
            let r = g.answer_once(&mut c, &chat, &card, answer).await;
            assert_eq!(reason(&r), Some("unknownCard"), "{method} {answer}: {r}");
        }
        assert_eq!(g.gates(&chat), gates, "{method}");
        rows.push((method, chat, card));
    }
    g.settled(&rows[0].1).await;
    drop(c);
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    for (method, chat, card) in &rows {
        let r = g.answer_once(&mut c, chat, card, "tryAgain").await;
        assert_eq!(reason(&r), Some("unknownCard"), "{method}: {r}");
        let want = if *method == "discard" {
            "discarded"
        } else {
            "finished"
        };
        assert_eq!(end_of(&g, chat)["state"], want, "{method}");
    }
}

/// T-O3-97 (Z28a, M2, P2.5 X5, B3): while T0 is staged, before `gateStarted`, Mark done is refused and changes nothing, and the gate goes on.
#[tokio::test]
async fn t97_mark_done_during_t0() {
    let g = G::new("t97");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("x")], vec![])).await;
    let mut replies = finishing(&g);
    replies.insert(0, calls(&[sh(BIG)]));
    g.begin(&mut c, &chat, replies).await;
    let called = |r: &Value| r["type"] == "toolCall" && r["name"] == "finish_task";
    let mut ev: Vec<(u64, Value)> = Vec::new();
    while !(ev.iter().any(|(_, e)| called(e))
        && ev.last().is_some_and(|(_, e)| e["type"] == "messageEnded"))
    {
        let n = c.chat_event(&chat.id, Duration::from_secs(30)).await;
        let n = n.unwrap_or_else(|| panic!("no finish_task: {ev:#?}"));
        let e = n["event"].clone();
        if e["type"] == "permissionAsked" {
            answer(&mut c, &chat.id, &e, "allowOnce").await;
        }
        ev.push((n["seq"].as_u64().expect("seq"), e));
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (before, at) = (g.records(&chat), tip(&chat.clone));
    let mut other = g.d.client().await;
    let r = act(&mut other, "markDone", &chat.id).await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    assert_eq!(g.gates(&chat), Vec::<Value>::new(), "T0 was still staged");
    assert_eq!(g.records(&chat), before);
    assert_eq!(tip(&chat.clone), at);
    ev.extend(g.rest(&mut c, &chat).await);
    assert!(g.marked("x"));
    assert_eq!(g.finished(&chat)[0]["result"], "passed");
    assert_eq!(g.task_finished(&chat)["by"], "agent");
    g.audit(&chat, &ev);
}
