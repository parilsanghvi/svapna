//! The done signal (F1 to F5) and what the model sees next (Q7): T-P2.5-09 to 16.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// A checkout mid-merge (P2.2 N1 `midOperation`): a read-only chat.
pub fn mid_merge(w: &World) -> std::path::PathBuf {
    let r = w.base.join("midmerge");
    std::fs::create_dir_all(&r).expect("mkdir");
    std::fs::write(r.join("f.txt"), "base\n").expect("f");
    git(&r, &["init", "-q", "-b", "main"]);
    git(&r, &["config", "core.autocrlf", "false"]);
    git(&r, &["add", "-A"]);
    git(&r, &["commit", "-q", "-m", "base"]);
    git(&r, &["checkout", "-q", "-b", "other"]);
    std::fs::write(r.join("f.txt"), "other\n").expect("f");
    git(&r, &["commit", "-q", "-am", "other"]);
    git(&r, &["checkout", "-q", "main"]);
    std::fs::write(r.join("f.txt"), "main\n").expect("f");
    git(&r, &["commit", "-q", "-am", "main"]);
    let _ = gtry(&r, &["merge", "other"]);
    assert!(r.join(".git").join("MERGE_HEAD").exists(), "mid-merge");
    r
}

/// T-P2.5-09: `finish_task` is offered with its schema; layer 1 checks its arguments; valid edges pass (F1, P2.4 T1, P1.4 V1, V2, H25).
#[tokio::test]
async fn t09_schema_and_layer1() {
    let w = world("t09");
    let d = start(&w, "p25-t09", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let bad: Vec<Value> = vec![
        json!({}),
        json!({ "summary": "" }),
        json!({ "summary": "s".repeat(2001) }),
        json!({ "summary": 5 }),
        json!({ "summary": "x", "files": [] }),
    ];
    for args in &bad {
        d.tt.push_all([one("finish_task", args), cut_off("ok")]);
        let ev = go(&d, &mut c, &chat).await;
        assert_eq!(of_type(&ev, "layer1Reask").len(), 1, "{args}");
        assert_eq!(of_type(&ev, "taskFinished").len(), 0, "{args}");
        assert_eq!(of_type(&ev, "toolResult")[0]["outcome"], "error", "{args}");
    }
    d.tt.push_all([
        calls(&[finish("x"), call("finish_task", &json!({ "summary": "" }))]),
        cut_off("ok"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(of_type(&ev, "layer1Reask").len(), 1);
    let rs = results_of(&d, &chat);
    let last2 = &rs[rs.len() - 2..];
    assert_eq!(last2[0].1, "notRun");
    assert!(
        last2[0].2.contains("another call in this turn was invalid"),
        "{last2:?}"
    );
    assert!(of_type(&ev, "taskFinished").is_empty());
    let req = &d.tt.model_requests()[0];
    let decl = req.body["tools"][0]["functionDeclarations"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == "finish_task").cloned())
        .expect("finish_task declared");
    let p = if decl["parametersJsonSchema"].is_null() {
        decl["parameters"].clone()
    } else {
        decl["parametersJsonSchema"].clone()
    };
    assert_eq!(p["required"], json!(["summary"]), "{decl}");
    assert_eq!(p["additionalProperties"], json!(false));
    assert_eq!(p["properties"]["summary"]["minLength"], json!(1));
    assert_eq!(p["properties"]["summary"]["maxLength"], json!(2000));
    let text = decl.to_string().to_lowercase();
    assert!(
        text.contains("question") && text.contains("ask"),
        "F1 description: {decl}"
    );
    let emoji = "😀".repeat(2000);
    let ascii = "a".repeat(2000);
    for s in ["x", emoji.as_str(), ascii.as_str(), "  \n \n  "] {
        d.tt.push(fin(s));
        let ev = go(&d, &mut c, &chat).await;
        assert!(of_type(&ev, "layer1Reask").is_empty(), "{}", s.len());
        assert_eq!(of_type(&ev, "taskFinished").len(), 1, "{}", s.len());
        let rec = trecs(&d, &chat, "finished").pop().expect("finished");
        assert_eq!(rec["summary"], s, "C3: the summary as given");
    }
}

/// T-P2.5-10: a clean turn closes with one commit on the baseline, the result and display, no further model call, a tool log record and no verdict (F2, F4, C1, C3, P2.5-A1, F3).
#[tokio::test]
async fn t10_clean_turn_closes() {
    let w = world("t10");
    user_changes(&w);
    let d = start(&w, "p25-t10", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let b0 = baseline(&d, &chat);
    let summary = "Edited a and added new\n\nDetails here";
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2"), wr("src/new.txt", "n\n")]),
        calls(&[rd("src/a.txt"), finish(summary)]),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    assert_eq!(end_state(&ev)["state"], "finished");
    assert_eq!(
        ev.last().expect("note").1["kind"],
        "handoff",
        "CH1: the note follows the finish"
    );
    let (rec, x) = closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "modified"), ("src/new.txt", "added")],
    );
    let x = x.expect("X");
    assert_eq!(rec["summary"], summary);
    assert_eq!(rec["startCommit"], json!(b0));
    assert_eq!(parents(&clone, &x), [b0]);
    let fr = of_type(&ev, "toolResult")
        .into_iter()
        .last()
        .expect("r")
        .clone();
    assert_eq!(fr["name"], "finish_task");
    assert_eq!(fr["outcome"], "ok");
    assert_eq!(fr["display"], "finished the task (2 files)");
    let (_, _, text) = results_of(&d, &chat).pop().expect("r");
    assert!(
        text.starts_with("Task finished.") && text.contains(&x),
        "Q9: {text}"
    );
    assert_eq!(
        d.tt.model_requests().len(),
        2,
        "F4: no model call after the close"
    );
    let rows: Vec<Value> = d
        .meter()
        .into_iter()
        .filter(|r| r["owner"] == t.as_str())
        .collect();
    assert_eq!(rows.len(), 2, "{:#?}", d.meter());
    let msg = message(&clone, &x);
    assert!(
        msg.starts_with("Edited a and added new\n\nEdited a and added new\n\nDetails here"),
        "C2: {msg:?}"
    );
    assert_eq!(
        gout(&clone, &["ls-tree", "--name-only", &x, "notes.txt"]),
        "notes.txt",
        "B0's copied-in changes are in X's tree"
    );
    let fcall = recs(&d, &chat, "toolCall")
        .into_iter()
        .find(|r| r["name"] == "finish_task")
        .expect("call");
    let id = fcall["callId"].clone();
    let log = d.log(&chat);
    assert!(
        log.iter()
            .any(|r| r["type"] == "toolCall" && r["callId"] == id && r["name"] == "finish_task"),
        "H32"
    );
    assert!(
        !log.iter()
            .any(|r| r["type"] == "permission" && r["callId"] == id),
        "F3, P2.4 L9"
    );
    let user_msg = seq_of(&d, &chat, |r| r["type"] == "userMessage");
    assert_eq!(trecs(&d, &chat, "")[0]["requestSeq"], json!(user_msg));
}

/// T-P2.5-11: a call that failed earlier in the turn blocks `finish_task` with Q26's text and the loop goes on; a later `finish_task` alone closes (F2, P2.5-A6, P2.3 R1).
#[tokio::test]
async fn t11_failed_call_blocks_finish() {
    let w = world("t11");
    let d = start(&w, "p25-t11", &Opts::default());
    let mut c = d.client().await;
    let rows: Vec<(&str, Value, &'static str)> = vec![
        ("a", ed("src/a.txt", "nomatch", "x"), "allowOnce"),
        ("b", rd("missing.txt"), "allowOnce"),
        ("c", sh("exit 1"), "allowOnce"),
        ("d", sh("grep zzz src/a.txt"), "allowOnce"),
        (
            "e",
            call(
                "run_shell",
                &json!({ "command": "sleep 5", "timeoutSeconds": 1 }),
            ),
            "allowOnce",
        ),
        ("f", wr("src/x.txt", "x"), "deny"),
        ("g", sh("cat .env"), "allowOnce"),
    ];
    for (row, first, answer) in rows {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all([calls(&[first, finish("done")]), cut_off("ok")]);
        let n0 = d.tt.model_requests().len();
        let ev = run_with(&d, &mut c, &chat, always(answer)).await;
        assert_eq!(ev.last().expect("end").1["state"], "waiting", "{row}");
        assert!(of_type(&ev, "taskFinished").is_empty(), "{row}");
        let rs = results_of(&d, &chat);
        assert_ne!(rs[0].1, "ok", "{row}: the first call failed: {rs:?}");
        assert_eq!(
            (rs[1].0.as_str(), rs[1].1.as_str(), rs[1].2.as_str()),
            ("finish_task", "notRun", NOT_RUN_EARLIER),
            "{row}"
        );
        assert_eq!(
            d.tt.model_requests().len(),
            n0 + 2,
            "{row}: the loop went on"
        );
        d.tt.push(fin("done"));
        let ev = go(&d, &mut c, &chat).await;
        assert_eq!(of_type(&ev, "taskFinished").len(), 1, "{row}");
    }
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[
            ed("src/a.txt", "a2", "A2"),
            rd("missing.txt"),
            finish("done"),
        ]),
        say("ok"),
        say("ok"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert!(of_type(&ev, "taskFinished").is_empty());
    assert_eq!(results_of(&d, &chat)[2].2, NOT_RUN_EARLIER);
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/a.txt", "a2", "A2"),
        sh("exit 0"),
        finish("done"),
    ]));
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
}

/// T-P2.5-12: calls after `finish_task` in its turn get `notRun` with no verdict and don't run (F2, F4, P2.4 L1, L3, N1).
#[tokio::test]
async fn t12_calls_after_finish_not_run() {
    let w = world("t12");
    let d = start(&w, "p25-t12", &Opts::default());
    let mut c = d.client().await;
    let (a, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/a.txt", "a2", "A2"),
        finish("x"),
        wr("src/late.txt", "late"),
    ]));
    let ev = go(&d, &mut c, &a).await;
    let t = task_of(&ev);
    assert_eq!(
        of_type(&ev, "permissionAsked").len(),
        1,
        "only the edit asked"
    );
    let rs = results_of(&d, &a);
    assert_eq!(
        (rs[2].0.as_str(), rs[2].1.as_str(), rs[2].2.as_str()),
        ("write_file", "notRun", NOT_RUN_FINISHING)
    );
    assert!(!clone.join("src").join("late.txt").exists());
    let late_id = recs(&d, &a, "toolCall")
        .into_iter()
        .find(|r| r["name"] == "write_file")
        .expect("c")["callId"]
        .clone();
    assert!(
        !d.log(&a)
            .iter()
            .any(|r| r["type"] == "permission" && r["callId"] == late_id)
    );
    closed(
        &d,
        &a,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    let (b, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[finish("x"), sh("echo hi > late.txt")]));
    let ev = go(&d, &mut c, &b).await;
    assert!(of_type(&ev, "permissionAsked").is_empty());
    assert_eq!(results_of(&d, &b)[1].2, NOT_RUN_FINISHING);
    assert!(!clone.join("late.txt").exists());
    assert!(!d.log(&b).iter().any(|r| r["type"] == "permission"));
    let (cc, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[finish("x"), finish("y")]));
    let ev = go(&d, &mut c, &cc).await;
    assert_eq!(of_type(&ev, "taskFinished").len(), 1);
    assert_eq!(trecs(&d, &cc, "finished")[0]["summary"], "x");
    assert_eq!(results_of(&d, &cc)[1].1, "notRun");
    let tf = seq_of(&d, &cc, |r| r["type"] == "taskFinished");
    assert_eq!(
        types_after(&d, &cc, tf),
        ["toolResult", "toolResult", "taskState", "harnessNote"],
        "the handoff note follows the finish (CH1)"
    );
}

/// T-P2.5-13: nothing changed: no commit and the branch back at the start, also after agent commits that net to nothing (flagged); the user's actions answer with no commit (F4, C4, M2, P2.5-A6, P2.2 K1, K6).
#[tokio::test]
async fn t13_no_change_no_commit() {
    let w = world("t13");
    let d = start(&w, "p25-t13", &Opts::default());
    let mut c = d.client().await;
    let git = "git -c user.name=t -c user.email=t@example.invalid";
    let rows: Vec<(&str, Vec<Reply>)> = vec![
        ("a", vec![fin("nothing to do")]),
        (
            "b",
            vec![
                calls(&[wr("src/t.txt", "t")]),
                calls(&[sh("rm src/t.txt")]),
                fin("cleaned up"),
            ],
        ),
        (
            "c",
            vec![
                calls(&[wr("src/t.txt", "t")]),
                calls(&[sh(&format!("{git} add -A && {git} commit -qm t"))]),
                calls(&[sh(&format!("{git} rm -q src/t.txt && {git} commit -qm u"))]),
                fin("x"),
            ],
        ),
    ];
    for (row, script) in rows {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all(script);
        let ev = go(&d, &mut c, &chat).await;
        let t = task_of(&ev);
        let (rec, x) = closed(&d, &chat, Some(&clone), &t, "agent", "done", &[]);
        assert!(x.is_none(), "{row}");
        assert_eq!(
            results_of(&d, &chat).last().expect("r").2,
            NOTHING_CHANGED,
            "{row}"
        );
        assert_eq!(
            of_type(&ev, "toolResult").last().expect("r")["display"],
            "finished the task (no changes)"
        );
        if row == "c" {
            assert!(
                rec["flags"]
                    .as_array()
                    .is_some_and(|f| f.contains(&json!("agentCommitsFolded"))),
                "K6: {rec}"
            );
        }
        d.tt.push(say("next"));
        let t2 = task_of(&go(&d, &mut c, &chat).await);
        assert_eq!(
            start_of(&d, &chat, &t2),
            Some(rec["startCommit"].clone()),
            "{row}"
        );
    }
    for (row, method, closed_as) in [("d", "markDone", "done"), ("e", "close", "abandoned")] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(cut_off("hi"));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let (r, _) = act_read(&mut c, method, &chat).await;
        assert_eq!(
            r["result"],
            json!({ "taskId": t }),
            "Q35 ({row}): no commit field"
        );
        closed(&d, &chat, Some(&clone), &t, "user", closed_as, &[]);
    }
}

/// T-P2.5-14 a, c, d: `finish_task` gets no verdict in Ask mode, in a read-only chat, and in a `notGit` chat, where it doesn't trigger the init offer (F3, P2.4 L9).
#[tokio::test]
async fn t14_not_an_action() {
    let w = world("t14");
    let d = start(&w, "p25-t14", &Opts::default());
    let mut c = d.client().await;
    let mid = mid_merge(&w);
    for folder in [w.repo.clone(), mid, w.plain.clone()] {
        let (chat, _) = new_chat(&mut c, &folder).await;
        let _ = clone_of(&d, &chat).await;
        d.tt.push(fin("x"));
        let ev = go(&d, &mut c, &chat).await;
        assert!(
            of_type(&ev, "permissionAsked").is_empty(),
            "{}",
            folder.display()
        );
        assert!(
            of_type(&ev, "initGitOffered").is_empty(),
            "{}",
            folder.display()
        );
        assert_eq!(of_type(&ev, "taskFinished").len(), 1);
        let log = d.log(&chat);
        assert!(!log.iter().any(|r| r["type"] == "permission"), "L9");
        let l = log.iter().find(|r| r["type"] == "toolCall").expect("H32");
        assert_eq!(l["name"], "finish_task");
        assert_eq!(l["args"], json!({ "summary": "x" }));
        assert_eq!(l["outcome"], "ok");
    }
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    d.tt.push(fin("x"));
    let _ = go(&d, &mut c, &chat).await;
    d.tt.push_all([calls(&[wr("a.txt", "x")]), say("ok")]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        of_type(&ev, "initGitOffered").len(),
        1,
        "the init offer is still made at the first edit"
    );
}

/// T-P2.5-15 a, b: read-only chats close with no commit and null fields; Mark done and Close task too (F5, X5, Q23).
#[tokio::test]
async fn t15_read_only_closes() {
    let w = world("t15");
    let d = start(&w, "p25-t15", &Opts::default());
    let mut c = d.client().await;
    let mid = mid_merge(&w);
    for (folder, how) in [
        (&mid, "fin"),
        (&mid, "markDone"),
        (&mid, "close"),
        (&w.plain, "finDeclined"),
    ] {
        let (chat, _) = new_chat(&mut c, folder).await;
        assert!(clone_of(&d, &chat).await.is_none());
        let t = match how {
            "fin" => {
                d.tt.push(fin("x"));
                task_of(&go(&d, &mut c, &chat).await)
            }
            "finDeclined" => {
                d.tt.push_all([calls(&[wr("a.txt", "x")]), fin("x")]);
                let ev = run_with(&d, &mut c, &chat, always("deny")).await;
                task_of(&ev)
            }
            m => {
                d.tt.push(cut_off("hi"));
                let t = task_of(&go(&d, &mut c, &chat).await);
                let (r, _) = act_read(&mut c, m, &chat).await;
                assert_eq!(r["result"], json!({ "taskId": t }), "{r}");
                t
            }
        };
        let by = if how.starts_with("fin") {
            "agent"
        } else {
            "user"
        };
        let closed_as = if how == "close" { "abandoned" } else { "done" };
        let (rec, x) = closed(&d, &chat, None, &t, by, closed_as, &[]);
        assert!(x.is_none());
        for k in ["startCommit", "commit", "patchId"] {
            assert!(rec[k].is_null(), "Q23 {k}: {rec}");
        }
        assert_eq!(rec["skipped"], json!([]));
        assert_eq!(rec["flags"], json!([]));
        if by == "agent" {
            assert_eq!(results_of(&d, &chat).last().expect("r").2, NOTHING_CHANGED);
        }
    }
}

fn last_two(req: &Req) -> Vec<String> {
    let all = contents(req);
    let n = all.len();
    all[n.saturating_sub(2)..]
        .iter()
        .map(|(role, t)| format!("{role}:{t}"))
        .collect()
}

/// T-P2.5-16: what the model sees after a close or discard: the `finish_task` result and the handoff note (task-boundary CH1), no Q7 note; after Mark done and Close task the `closed` note, after Discard the `discarded` note, each its own user content before the next message, the same text with no change or a read-only chat; C3's prefix rule holds (F4, C8, Q7, Q39, P1.5 W4, W5, C3).
#[tokio::test]
async fn t16_model_sees_after_close() {
    let w = world("t16");
    let d = start(&w, "p25-t16", &Opts::default());
    let mut c = d.client().await;
    let mut b = d.client().await;
    let mid = mid_merge(&w);
    for row in ["a", "b", "c", "d", "e", "f"] {
        let folder: &Path = if row == "f" { &mid } else { &w.repo };
        let (chat, _) = new_chat(&mut c, folder).await;
        let _ = clone_of(&d, &chat).await;
        let r = b
            .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
            .await;
        assert!(r.get("result").is_some(), "{r}");
        let n0 = d.tt.model_requests().len();
        match row {
            "a" => d.tt.push_all([calls(&[wr("one.txt", "1")]), fin("one")]),
            "e" | "f" => d.tt.push(cut_off("hi")),
            _ => {
                d.tt.push_all([calls(&[wr("one.txt", "1")]), say("wrote"), say("wrote it")]);
            }
        }
        let t1 = task_of(&go(&d, &mut c, &chat).await);
        let (method, kind, text) = match row {
            "b" | "e" | "f" => ("markDone", "closed", CLOSED_NOTE),
            "c" => ("close", "closed", CLOSED_NOTE),
            "d" => ("discard", "discarded", DISCARDED_NOTE),
            _ => ("", "", ""),
        };
        if method.is_empty() {
            assert!(
                recs(&d, &chat, "harnessNote")
                    .iter()
                    .all(|n| n["kind"] != "closed" && n["kind"] != "discarded"),
                "a: no Q7 note after the agent's close"
            );
            let notes = handoff_notes(&d, &chat, &t1);
            assert_eq!(notes.len(), 1, "a: one handoff note (CH1)");
            let state_seq = seq_of(&d, &chat, |r| {
                r["type"] == "taskState" && r["state"] == "finished"
            });
            assert_eq!(
                notes[0]["seq"],
                json!(state_seq + 1),
                "a: right after taskState finished"
            );
            assert_eq!(
                notes[0]["text"],
                handoff_text(&json!([{ "path": "one.txt", "status": "added" }]))
            );
            let bb = d
                .messages(&chat)
                .iter()
                .filter(|r| is_bring_back(r))
                .filter_map(|r| r["seq"].as_u64())
                .min();
            assert!(
                bb.is_none_or(|s| s > state_seq + 1),
                "a: before the bring-back records"
            );
        } else {
            let (r, ev) = act_read(&mut c, method, &chat).await;
            assert!(r.get("result").is_some(), "{row}: {r}");
            let note = ev.last().expect("note");
            assert_eq!(note["kind"], kind, "{row}");
            assert_eq!(note["text"], text, "{row}");
            assert_eq!(note["taskId"], t1.as_str());
            let stored: Vec<Value> = recs(&d, &chat, "harnessNote")
                .into_iter()
                .filter(|n| n["kind"] == kind)
                .collect();
            assert_eq!(stored.len(), 1, "{row}: one note");
            assert!(stored[0].get("author").is_none());
            let state_seq = seq_of(&d, &chat, |r| {
                r["type"] == "taskState" && (r["state"] == "finished" || r["state"] == "discarded")
            });
            assert_eq!(
                stored[0]["seq"],
                json!(state_seq + 1),
                "{row}: right after the terminal taskState"
            );
            let mut seen = false;
            while let Some(n) = b.chat_event(&chat, std::time::Duration::from_secs(2)).await {
                if n["event"]["type"] == "harnessNote" && n["event"]["kind"] == kind {
                    seen = true;
                    break;
                }
            }
            assert!(seen, "{row}: the note reached B");
            let got = c.call("chat.get", json!({ "chatId": chat })).await;
            assert!(
                got.to_string().contains(text),
                "{row}: chat.get returns the note"
            );
        }
        d.tt.push(say("next"));
        let r = d.send(&mut c, &chat, "message two").await;
        let t2 = r["result"]["taskId"].as_str().expect("t2").to_owned();
        let _ = d
            .collect_answering(&mut c, &chat, always("allowOnce"))
            .await;
        assert_ne!(t2, t1, "{row}: C8");
        let reqs = d.tt.model_requests()[n0..].to_vec();
        prefix_rule(&reqs);
        let last = reqs.last().expect("req");
        if method.is_empty() {
            let resp = response_text(last, "finish_task");
            assert!(
                resp.iter().any(|r| r.contains("Task finished. Commit")),
                "{resp:?}"
            );
            assert_eq!(
                last_two(last),
                [
                    format!(
                        "user:{}",
                        handoff_text(&json!([{ "path": "one.txt", "status": "added" }]))
                    ),
                    "user:message two".to_owned()
                ],
                "a: the handoff note, then the message"
            );
        } else {
            assert_eq!(
                last_two(last),
                [format!("user:{text}"), "user:message two".to_owned()],
                "{row}"
            );
        }
        for t in ["taskFinished", "taskDiscarded", "startCommit"] {
            assert!(
                !last.body.to_string().contains(t),
                "{row}: no {t} in the request"
            );
        }
    }
}
