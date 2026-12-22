//! Crash repair around closes and discards (C7, X4, Q13, Q7, Q39): T-P2.5-22 to 24. Each crash point is made by stopping the daemon after the action and cutting its records back to the point (and, before the branch moved, the branch back to S), then starting a daemon on that home.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// Points the clone's branch at `rev` (git, with the daemon stopped).
fn branch_to(clone: &Path, rev: &str) {
    gout(clone, &["update-ref", &branch_ref(clone), rev]);
}

/// A chat whose task edited `src/a.txt` and then ran `finish_task` with a `read_file` after it, to the end; answers (chat, clone, task, S, X, taskFinished's seq).
async fn finished_run(
    d: &D,
    c: &mut Client,
    w: &World,
) -> (String, PathBuf, String, String, String, u64) {
    let (chat, _, clone) = clone_chat(d, c, w).await;
    let s = baseline(d, &chat);
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), rd("src/b.txt")]),
    ]);
    let t = task_of(&go(d, c, &chat).await);
    let records = d.messages(&chat);
    let edit = records
        .iter()
        .find(|r| r["type"] == "toolResult" && r["name"] == "edit_file");
    assert!(
        edit.is_some_and(|r| r["outcome"] == "ok"),
        "the scripted edit didn't succeed, so finish_task has nothing to commit\nedit result: {edit:#?}\nchat records: {records:#?}\ntask records: {:#?}",
        d.tasks(&chat)
    );
    let finished = trecs(d, &chat, "finished");
    let x = finished
        .first()
        .and_then(|r| r["commit"].as_str())
        .unwrap_or_else(|| {
            panic!(
                "no commit in the finished record after a successful edit\nfinished: {finished:#?}\nchat records: {records:#?}"
            )
        })
        .to_owned();
    let tf = seq_of(d, &chat, |r| r["type"] == "taskFinished");
    (chat, clone, t, s, x, tf)
}

fn snapshot(d: &D, chat: &str) -> (Vec<Value>, Vec<Value>) {
    (d.messages(chat), d.tasks(chat))
}

/// T-P2.5-22 a, b: a kill before `taskFinished` leaves the task open: R2 repairs the cut-off run, `finish_task` and the call after it get "interrupted by a restart", nothing is recorded as finished, and BR stays where the kill left it (C7, P2.5-A9, P1.5 R2).
#[tokio::test]
async fn t22ab_kill_before_commit_point() {
    let w = world("t22a");
    let opts = with_config(NO_RESUME);
    for row in ["a", "b"] {
        let d = start(&w, &format!("p25-t22{row}"), &opts);
        let mut c = d.client().await;
        let (chat, clone, t, s, x, tf) = finished_run(&d, &mut c, &w).await;
        let d = crash_at(&w, d, &opts, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(tf));
            keep_tasks(home, &chat, |r| r["type"] != "finished");
            if row == "a" {
                branch_to(&clone, &s);
            }
        })
        .await;
        let after = types_after(&d, &chat, tf - 1);
        assert_eq!(
            after,
            ["toolResult", "toolResult", "error", "taskState"],
            "{row}"
        );
        let rs = results_of(&d, &chat);
        let n = rs.len();
        assert_eq!(
            rs[n - 2],
            (
                "finish_task".to_owned(),
                "notRun".to_owned(),
                "not run: interrupted by a restart".to_owned()
            )
        );
        assert_eq!(rs[n - 1].2, "not run: interrupted by a restart");
        let last = d.messages(&chat).pop().expect("last");
        assert_eq!(
            (last["state"].as_str(), last["reason"].as_str()),
            (Some("stopped"), Some("interruptedByRestart"))
        );
        assert_eq!(last["taskId"], t.as_str());
        assert!(trecs(&d, &chat, "finished").is_empty());
        assert_eq!(
            tip(&clone),
            if row == "a" { s.clone() } else { x.clone() },
            "{row}"
        );
        let mut c = d.client().await;
        assert_eq!(info(&mut c, &chat).await["openTask"], true);
    }
}

/// T-P2.5-22 c to g: a kill after `taskFinished` is repaired to a finished task: the mirror once, `finish_task`'s result, `notRun` "the task was being finished" for the call after it, `taskState finished`; no resume, no error, a stored `cancelRequested` doesn't change that, and a second restart adds nothing (C7, P2.5-A9, M6).
#[tokio::test]
async fn t22cg_kill_after_commit_point() {
    let w = world("t22c");
    let opts = Opts::default();
    for row in ["c", "d", "e", "f", "g"] {
        let d = start(&w, &format!("p25-t22{row}"), &opts);
        let mut c = d.client().await;
        let (chat, clone, t, _, x, tf) = finished_run(&d, &mut c, &w).await;
        let d = crash_at(&w, d, &opts, |home| {
            let upto = match row {
                "e" => tf + 1,
                "f" => tf + 2,
                _ => tf,
            };
            keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(upto));
            if matches!(row, "c" | "g") {
                keep_tasks(home, &chat, |r| r["type"] != "finished");
            }
            if row == "g" {
                append_message(
                    home,
                    &chat,
                    &json!({ "type": "cancelRequested", "taskId": t, "seq": tf + 1 }),
                );
            }
        })
        .await;
        let mut c = d.client().await;
        let fins = trecs(&d, &chat, "finished");
        assert_eq!(fins.len(), 1, "{row}: the mirror once: {fins:#?}");
        assert_eq!(fins[0]["seq"], json!(tf));
        assert_eq!(fins[0]["commit"], json!(x));
        let rs = results_of(&d, &chat);
        let f = rs.iter().find(|r| r.0 == "finish_task").expect("fin");
        assert_eq!(f.1, "ok", "{row}");
        assert_eq!(f.2, format!("Task finished. Commit {x}."), "{row}");
        let r = rs.iter().find(|r| r.0 == "read_file").expect("rd");
        assert_eq!(
            (r.1.as_str(), r.2.as_str()),
            ("notRun", NOT_RUN_FINISHING),
            "{row}"
        );
        let mut msgs = d.messages(&chat);
        msgs.retain(|r| !is_bring_back(r));
        let last = &msgs[msgs.len() - 2];
        assert_eq!(last["type"], "taskState", "{row}");
        assert_eq!(last["state"], "finished", "{row}");
        let note = msgs.last().expect("last");
        assert_eq!(
            note["type"], "harnessNote",
            "{row}: CH3: repair adds the handoff note"
        );
        assert_eq!(note["kind"], "handoff", "{row}");
        assert_eq!(note["taskId"], t.as_str(), "{row}");
        assert_eq!(note["text"], handoff_text(&fins[0]["files"]), "{row}");
        assert!(
            !msgs
                .iter()
                .any(|m| m["type"] == "error" || m["type"] == "resumed"),
            "{row}: no stop, no resume"
        );
        assert_eq!(
            recs(&d, &chat, "harnessNote").len(),
            1,
            "{row}: no Q7 note for the agent's close, one handoff note"
        );
        assert_eq!(d.meta(&chat)["state"], "idle");
        assert_eq!(d.daemon.running_tasks(), 0, "{row}");
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&r), Some("notResumable"), "{row}: {r}");
        assert_eq!(tip(&clone), x);
        let before = snapshot(&d, &chat);
        let d = restart(&w, d, &opts).await;
        assert_eq!(snapshot(&d, &chat), before, "{row}: idempotent");
        let _ = t;
    }
}

/// A chat with a task that edited `one.txt` and ended `waiting`, then the user's `method`; answers (chat, clone, task, S, the commit point's seq).
async fn user_closed(
    d: &D,
    c: &mut Client,
    w: &World,
    method: &str,
) -> (String, PathBuf, String, String, u64) {
    let (chat, _, clone) = clone_chat(d, c, w).await;
    let s = baseline(d, &chat);
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("a"), say("b")]);
    let t = task_of(&go(d, c, &chat).await);
    let (r, _) = act_read(c, method, &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    let point = seq_of(d, &chat, |r| {
        r["type"] == "taskFinished" || r["type"] == "taskDiscarded"
    });
    (chat, clone, t, s, point)
}

/// T-P2.5-23 a: Mark done killed before the branch moved: nothing recorded, the chat as it was, nothing resumes; Mark done again closes with one commit.
#[tokio::test]
async fn t23a_mark_done_before_branch_moved() {
    let w = world("t23a");
    let opts = Opts::default();
    let d = start(&w, "p25-t23a", &opts);
    let mut c = d.client().await;
    let (chat, clone, t, s, point) = user_closed(&d, &mut c, &w, "markDone").await;
    let d = crash_at(&w, d, &opts, |home| {
        keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(point));
        keep_tasks(home, &chat, |r| r["type"] != "finished");
        branch_to(&clone, &s);
    })
    .await;
    let mut c = d.client().await;
    assert_eq!(
        d.messages(&chat).pop().expect("l")["state"],
        "waiting",
        "no repair record"
    );
    assert_eq!(d.daemon.running_tasks(), 0);
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "user",
        "done",
        &[("one.txt", "added")],
    );
    assert_eq!(
        commits_after(&clone, &s).len(),
        1,
        "one commit for the task"
    );
}

/// T-P2.5-23 b, c, f, g, h: kills after the commit point of Mark done, Close task and Discard: repair adds what is missing of the mirror, the terminal `taskState` and the Q7 note, once each; a second restart adds nothing (C7, Q13, Q7, Q39).
#[tokio::test]
async fn t23_repair_user_actions() {
    let w = world("t23");
    let opts = Opts::default();
    // (row, method, keep messages up to point + n, keep the mirror)
    let rows: [(&str, &str, u64, bool); 7] = [
        ("b", "markDone", 0, false),
        ("c", "close", 0, true),
        ("f", "discard", 0, false),
        ("g", "discard", 0, true),
        ("h1", "markDone", 1, true),
        ("h2", "close", 1, true),
        ("h3", "discard", 1, true),
    ];
    for (row, method, extra, keep_mirror) in rows {
        let d = start(&w, &format!("p25-t23{row}"), &opts);
        let mut c = d.client().await;
        let (chat, clone, t, _, point) = user_closed(&d, &mut c, &w, method).await;
        let d = crash_at(&w, d, &opts, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(point + extra));
            if !keep_mirror {
                keep_tasks(home, &chat, |r| {
                    r["type"] != "finished" && r["type"] != "discarded"
                });
            }
        })
        .await;
        let after = types_after(&d, &chat, point - 1);
        let state = if method == "discard" {
            "discarded"
        } else {
            "finished"
        };
        let (kind, text) = if method == "discard" {
            ("discarded", DISCARDED_NOTE)
        } else {
            ("closed", CLOSED_NOTE)
        };
        let point_kind = if method == "discard" {
            "taskDiscarded"
        } else {
            "taskFinished"
        };
        assert_eq!(after, [point_kind, "taskState", "harnessNote"], "{row}");
        let msgs = d.messages(&chat);
        let ts = msgs
            .iter()
            .find(|r| r["seq"] == json!(point + 1))
            .expect("ts");
        assert_eq!(ts["state"], state, "{row}");
        let note = msgs.iter().rev().find(|r| !is_bring_back(r)).expect("note");
        assert_eq!(
            (note["kind"].as_str(), note["text"].as_str()),
            (Some(kind), Some(text)),
            "{row}"
        );
        let mirrors: Vec<Value> = d
            .tasks(&chat)
            .into_iter()
            .filter(|r| r["type"] == state)
            .collect();
        assert_eq!(mirrors.len(), 1, "{row}: {mirrors:#?}");
        assert_eq!(mirrors[0]["seq"], json!(point));
        assert_eq!(mirrors[0]["lastSeq"], json!(point));
        assert_eq!(mirrors[0]["taskId"], t.as_str());
        if method == "discard" {
            discarded(&d, &chat, &clone, &t, &[("one.txt", "added")]);
        } else {
            let closed_as = if method == "close" {
                "abandoned"
            } else {
                "done"
            };
            closed(
                &d,
                &chat,
                Some(&clone),
                &t,
                "user",
                closed_as,
                &[("one.txt", "added")],
            );
        }
        assert_eq!(d.meta(&chat)["state"], "idle");
        let before = snapshot(&d, &chat);
        let d = restart(&w, d, &opts).await;
        assert_eq!(snapshot(&d, &chat), before, "{row}: idempotent");
    }
}

/// T-P2.5-23 e: a kill after D1 reset the clone but before `taskDiscarded`: the task is open; Discard again records the discard (with nothing left to put back, Q24) (X4, D2).
#[tokio::test]
async fn t23e_discard_again() {
    let w = world("t23e");
    let opts = Opts::default();
    let d = start(&w, "p25-t23e", &opts);
    let mut c = d.client().await;
    let (chat, clone, t, s, point) = user_closed(&d, &mut c, &w, "discard").await;
    let d = crash_at(&w, d, &opts, |home| {
        keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(point));
        keep_tasks(home, &chat, |r| r["type"] != "discarded");
    })
    .await;
    let mut c = d.client().await;
    assert_eq!(info(&mut c, &chat).await["openTask"], true);
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert_eq!(r["result"], json!({ "taskId": t }), "{r}");
    let rec = discarded(&d, &chat, &clone, &t, &[]);
    assert_eq!(rec["startCommit"], json!(s));
}

/// T-P2.5-24 a, b: closing again after a kill that left svapna's own commit on BR (22 b) gives one commit on S and no folding flag; a resumed `finish_task` and a Mark done alike (C7, P2.5-A9, M1, P2.2 Y11, Q20).
#[tokio::test]
async fn t24ab_close_again_no_flag() {
    let w = world("t24");
    let opts = with_config(NO_RESUME);
    for row in ["a", "b"] {
        let d = start(&w, &format!("p25-t24{row}"), &opts);
        let mut c = d.client().await;
        let (chat, clone, t, s, x, tf) = finished_run(&d, &mut c, &w).await;
        let d = crash_at(&w, d, &opts, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(tf));
            keep_tasks(home, &chat, |r| r["type"] != "finished");
        })
        .await;
        assert_eq!(tip(&clone), x, "BR at svapna's commit for T");
        let mut c = d.client().await;
        if row == "a" {
            let last = d.meta(&chat)["lastSeq"].clone();
            let r = c
                .call(
                    "chat.subscribe",
                    json!({ "chatId": chat, "afterSeq": last }),
                )
                .await;
            assert!(r.get("result").is_some(), "{r}");
            d.tt.push(fin("x"));
            let r = c.call("chat.resume", json!({ "chatId": chat })).await;
            assert_eq!(r["result"]["taskId"], t.as_str(), "{r}");
            let _ = d
                .collect_answering(&mut c, &chat, always("allowOnce"))
                .await;
        } else {
            let (r, _) = act_read(&mut c, "markDone", &chat).await;
            assert!(r.get("result").is_some(), "{r}");
        }
        let by = if row == "a" { "agent" } else { "user" };
        let (rec, x2) = closed(
            &d,
            &chat,
            Some(&clone),
            &t,
            by,
            "done",
            &[("src/a.txt", "modified")],
        );
        let x2 = x2.expect("commit");
        assert_eq!(
            commits_after(&clone, &s),
            std::slice::from_ref(&x2),
            "{row}: one commit for T"
        );
        assert_eq!(tree(&clone, &x2), tree(&clone, &x));
        assert!(
            !rec["flags"]
                .as_array()
                .is_some_and(|f| f.contains(&json!("agentCommitsFolded"))),
            "{row}: Y11: {rec}"
        );
    }
}

/// T-P2.5-24 c, d: the resumed task changed more files (Y11 wins, Q20: the flag is raised), and an agent's own commit on S is folded and flagged.
#[tokio::test]
async fn t24cd_flag_when_trees_differ() {
    let w = world("t24c");
    let opts = with_config(NO_RESUME);
    for row in ["c", "d"] {
        let d = start(&w, &format!("p25-t24{row}"), &opts);
        let mut c = d.client().await;
        let (chat, clone, t, s, _, tf) = finished_run(&d, &mut c, &w).await;
        let d = crash_at(&w, d, &opts, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(tf));
            keep_tasks(home, &chat, |r| r["type"] != "finished");
            if row == "d" {
                branch_to(&clone, &s);
                gout(&clone, &["add", "-A"]);
                let tr = gout(&clone, &["write-tree"]);
                let own = gout(&clone, &["commit-tree", &tr, "-p", &s, "-m", "agent's own"]);
                branch_to(&clone, &own);
            }
        })
        .await;
        let mut c = d.client().await;
        let last = d.meta(&chat)["lastSeq"].clone();
        let _ = c
            .call(
                "chat.subscribe",
                json!({ "chatId": chat, "afterSeq": last }),
            )
            .await;
        if row == "c" {
            d.tt.push_all([calls(&[ed("src/b.txt", "b2", "B2")]), fin("x")]);
        } else {
            d.tt.push(fin("x"));
        }
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(r["result"]["taskId"], t.as_str(), "{r}");
        let _ = d
            .collect_answering(&mut c, &chat, always("allowOnce"))
            .await;
        let files: &[(&str, &str)] = if row == "c" {
            &[("src/a.txt", "modified"), ("src/b.txt", "modified")]
        } else {
            &[("src/a.txt", "modified")]
        };
        let (rec, x2) = closed(&d, &chat, Some(&clone), &t, "agent", "done", files);
        assert_eq!(
            commits_after(&clone, &s),
            [x2.expect("x2")],
            "{row}: one commit"
        );
        assert!(
            rec["flags"]
                .as_array()
                .is_some_and(|f| f.contains(&json!("agentCommitsFolded"))),
            "{row}: {rec}"
        );
    }
}
