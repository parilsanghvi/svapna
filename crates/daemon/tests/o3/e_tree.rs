//! A pass, its one tree and the commit (T), and the ends with no gate (M1): T-O3-36, 38, 39, 41 to 43, 45, 46 and 93.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::h::*;

const AS_AGENT: &str = "git -c user.name=t -c user.email=t@example.invalid";

fn changes(rows: &[(&str, &str)]) -> Value {
    rows.iter()
        .map(|(path, status)| json!({ "path": path, "status": status }))
        .collect()
}

/// T-O3-36 (T1, T3, T5, O3-A11): what the checks wrote, renamed and deleted is in the commit and listed, statuses from T0 to T1.
#[tokio::test]
async fn t36_files_the_checks_change() {
    let g = G::new("t36");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let config = cfg(
        vec![
            ck("snap", "mkdir -p snap; echo s > snap/out.snap"),
            ck("fmt", "printf 'a1\\nA2 formatted\\na3\\n' > src/a.txt"),
            ck("ren", "mv src/b.txt src/b2.txt"),
            ck("touch", "touch docs/notes.md"),
        ],
        vec![ck("del", "rm src/new.txt")],
    );
    g.set(&mut c, &chat, &config).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2"), wr("src/new.txt", "new\n")]),
        fin("x"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    let (rec, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task_of(&ev),
        "agent",
        "done",
        &[
            ("snap/out.snap", "added"),
            ("src/a.txt", "modified"),
            ("src/b.txt", "deleted"),
            ("src/b2.txt", "added"),
        ],
    );
    let commit = commit.expect("commit");
    assert_eq!(tree(&chat.clone, &commit), g.seams.judged()[0].tree);
    assert_eq!(
        gout(&chat.clone, &["show", &format!("{commit}:src/a.txt")]),
        "a1\nA2 formatted\na3"
    );
    let want = changes(&[
        ("snap/out.snap", "added"),
        ("src/a.txt", "modified"),
        ("src/b.txt", "deleted"),
        ("src/b2.txt", "added"),
        ("src/new.txt", "deleted"),
    ]);
    assert_eq!(g.task_finished(&chat)["gate"]["changedByChecks"], want);
    assert_eq!(rec["gate"]["changedByChecks"], want);
    g.audit(&chat, &ev);
}

/// T-O3-38 (T2, N6, H1): a write after T1 is in neither the commit nor the record, and is the next task's.
#[tokio::test]
async fn t38_one_tree_for_everything() {
    let g = G::new("t38");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let start = baseline(&g.d, &chat.id);
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    g.seams.after_t1(Some(Box::new({
        let src = chat.clone.join("src");
        move || {
            std::fs::write(src.join("late.txt"), "late\n").expect("late");
            std::fs::write(src.join("b.txt"), "changed late\n").expect("b");
        }
    })));
    let ev = g.task(&mut c, &chat, []).await;
    g.seams.after_t1(None);
    let (_, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task_of(&ev),
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    let commit = commit.expect("commit");
    let judged = g.seams.judged()[0].clone();
    assert_eq!(judged.tree, tree(&chat.clone, &commit));
    assert_eq!(judged.start, Some(start));
    assert!(judged.guarded);
    assert_eq!(
        fixed(&judged.layers),
        json!([layer(
            "tests",
            "passed",
            &[check_end("p", "passed", Some(0))]
        )])
    );
    assert_eq!(g.task_finished(&chat)["gate"]["changedByChecks"], json!([]));
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;
    g.d.tt.push(fin("n"));
    let ev = g.go(&mut c, &chat).await;
    closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task_of(&ev),
        "agent",
        "done",
        &[("src/b.txt", "modified"), ("src/late.txt", "added")],
    );
    g.audit(&chat, &ev);
}

/// T-O3-39 (T1, D3, Z22): when T1 can't be staged the run is `cutOff` with no layers, nothing is counted and the next call starts run 2.
#[tokio::test]
async fn t39_t1_fails() {
    let g = G::new("t39");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let held = index_lock(&g.d, &chat.id);
    let lock = ck("lock", &format!("touch '{}'", posix(&held)));
    g.set(&mut c, &chat, &cfg(vec![lock], vec![])).await;
    let before = tip(&chat.clone);
    let ev = g.task(&mut c, &chat, []).await;
    let end = &g.finished(&chat)[0];
    assert_eq!(end["result"], "cutOff");
    assert_eq!(end["layers"], json!([]));
    assert!(end.get("failed").is_none(), "{end}");
    assert_eq!(g.seams.judged().len(), 0, "no guard and no hook");
    let said = g.answers(&chat);
    assert_eq!((said.len(), said[0].0.as_str()), (1, "error"));
    assert_eq!(end_state(&ev)["reason"], "commitFailed");
    assert_eq!(tip(&chat.clone), before);
    let told = diagnosed(&chat)
        .into_iter()
        .filter(|l| l.contains("cut off"))
        .count();
    assert_eq!(told, 1, "T1's one diagnostics line");
    g.audit(&chat, &ev);
    std::fs::remove_file(&held).expect("unlock");
    let ev = g
        .retry(&mut c, &chat, &cfg(vec![pass("p")], vec![]), false)
        .await;
    let gate = g.mirror(&chat);
    assert_eq!(gate["failedRuns"], 0);
    let runs: Vec<Value> = gate["runs"]
        .as_array()
        .expect("runs")
        .iter()
        .map(|r| json!([r["run"], r["result"]]))
        .collect();
    assert_eq!(runs, [json!([1, "cutOff"]), json!([2, "passed"])]);
    assert_eq!(g.task_finished(&chat)["gate"]["runs"], 1);
    g.audit(&chat, &ev);
}

/// T-O3-41 (T5, P2.2 K1, K2, K6): the agent's own commits fold into the one commit after a pass.
#[tokio::test]
async fn t41_the_agents_commits_fold() {
    let g = G::new("t41f");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    let commit = |text: &str| {
        calls(&[sh(&format!(
            "echo {text} >> src/a.txt; {AS_AGENT} commit -qam {text}"
        ))])
    };
    g.d.tt
        .push_all([commit("one"), commit("two"), fin("my summary")]);
    let start = baseline(&g.d, &chat.id);
    let ev = g.go(&mut c, &chat).await;
    let (rec, x) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task_of(&ev),
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    let x = x.expect("commit");
    assert_eq!(commits_after(&chat.clone, &start), std::slice::from_ref(&x));
    assert!(message(&chat.clone, &x).starts_with("my summary\n"));
    assert_eq!(rec["flags"], json!(["agentCommitsFolded"]));
    assert_eq!(tree(&chat.clone, &x), g.seams.judged()[0].tree);
    g.audit(&chat, &ev);
}

/// T-O3-41 (T5, P2.5 C4): checks that undo every change leave no commit, and the close still reports the pass.
#[tokio::test]
async fn t41_checks_that_undo_everything() {
    let g = G::new("t41u");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let undo = ck("undo", "printf 'a1\\na2\\na3\\n' > src/a.txt");
    g.set(&mut c, &chat, &cfg(vec![undo], vec![])).await;
    let ev = g.task(&mut c, &chat, []).await;
    let (_, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task_of(&ev),
        "agent",
        "done",
        &[],
    );
    assert_eq!(commit, None);
    assert_eq!(
        g.answers(&chat),
        [("ok".to_owned(), NOTHING_CHANGED.to_owned())]
    );
    let done = g.task_finished(&chat);
    assert_eq!(done["checks"], "ran");
    assert_eq!(done["gate"]["last"], "passed");
    assert_eq!(
        done["gate"]["changedByChecks"],
        changes(&[("src/a.txt", "modified")])
    );
    g.audit(&chat, &ev);
}

/// T-O3-42, 87 (T6, P1, P2, D5, O3-A10): fail, fix, pass: one commit, two runs.
#[tokio::test]
async fn t42_the_loop() {
    let g = G::new("t42");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let start = baseline(&g.d, &chat.id);
    let check = ck("check", "grep -q fixed src/a.txt");
    g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
    let fix = [calls(&[ed("src/a.txt", "a3", "fixed")]), fin("y")];
    let ev = g.task(&mut c, &chat, fix).await;
    let failed = layer("tests", "failed", &[check_end("check", "failed", Some(1))]);
    let passed = layer("tests", "passed", &[check_end("check", "passed", Some(0))]);
    assert_eq!(
        fixed(&g.task_finished(&chat)["gate"]),
        json!({
            "runs": 2, "failedRuns": 1, "last": "passed", "layers": [passed],
            "changedByChecks": [], "surface": { "flag": "none", "causes": [] },
        })
    );
    let gate = fixed(&g.mirror(&chat));
    assert_eq!(
        gate["runs"],
        json!([
            {
                "run": 1, "result": "failed", "startedAt": "T", "layers": [failed],
                "failed": { "layer": "tests", "name": "check" },
            },
            { "run": 2, "result": "passed", "startedAt": "T", "layers": [passed] },
        ])
    );
    for (key, value) in [
        ("ran", json!(true)),
        ("failedRuns", json!(1)),
        ("allowance", json!(2)),
        ("cardAnswers", json!([])),
    ] {
        assert_eq!(gate[key], value, "{key}");
    }
    assert_eq!(commits_after(&chat.clone, &start).len(), 1);
    g.audit(&chat, &ev);
}

/// Makes the close after a pass fail: a lock on the clone's branch, placed after the stale-lock cleanup; answers the lock's path.
fn fail_the_commit(g: &G, chat: &Chat) -> PathBuf {
    let lock = chat
        .clone
        .join(".git")
        .join(format!("{}.lock", branch_ref(&chat.clone)));
    let at = lock.clone();
    let place = move || std::fs::write(&at, "").expect("lock");
    g.seams.after_t1(Some(Box::new(place)));
    lock
}

/// T-O3-43, 93 (T7, N4, P2.5 C5, Z13): a commit failure after a pass counts nothing, and the next run commits once.
#[tokio::test]
async fn t43_the_commit_fails_after_a_pass() {
    let g = G::new("t43");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let start = baseline(&g.d, &chat.id);
    g.set(&mut c, &chat, &cfg(vec![ex("f", 1)], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    let lock = fail_the_commit(&g, &chat);
    let good = cfg(vec![pass("p")], vec![]);
    let ev = g.retry(&mut c, &chat, &good, false).await;
    assert_eq!(g.finished(&chat)[1]["result"], "passed");
    assert_eq!(end_state(&ev)["reason"], "commitFailed");
    let said = g.answers(&chat).pop().expect("answer");
    assert_eq!(said.0, "error");
    assert!(
        said.1.starts_with("Task not finished: the commit failed ("),
        "{said:?}"
    );
    assert_eq!(tip(&chat.clone), start);
    g.audit(&chat, &ev);
    g.seams.after_t1(None);
    let _ = std::fs::remove_file(&lock);
    let ev = g.retry(&mut c, &chat, &good, false).await;
    assert_eq!(commits_after(&chat.clone, &start).len(), 1);
    let gate = &g.task_finished(&chat)["gate"];
    assert_eq!(gate["runs"], 2);
    assert_eq!(gate["last"], "passed");
    let mirror = g.mirror(&chat);
    assert_eq!(mirror["failedRuns"], 1);
    assert_eq!(mirror["runs"].as_array().map(Vec::len), Some(3));
    g.audit(&chat, &ev);
}

/// T-O3-43 (Z13, P2, O3-A20): Mark done after a passed run that couldn't commit shows no pass: nothing, or the earlier failed run.
#[tokio::test]
async fn t43_mark_done_shows_no_pass() {
    let g = G::new("t43m");
    let mut c = g.d.client().await;
    for failed_first in [false, true] {
        let chat = g.chat(&mut c).await;
        let snap = cfg(vec![ck("p", "echo s > snap.txt")], vec![]);
        let ev = if failed_first {
            g.set(&mut c, &chat, &cfg(vec![ex("f", 1)], vec![])).await;
            let ev = g.task(&mut c, &chat, [say("it failed")]).await;
            g.audit(&chat, &ev);
            fail_the_commit(&g, &chat);
            g.retry(&mut c, &chat, &snap, false).await
        } else {
            g.set(&mut c, &chat, &snap).await;
            fail_the_commit(&g, &chat);
            g.task(&mut c, &chat, []).await
        };
        assert_eq!(end_state(&ev)["reason"], "commitFailed");
        g.audit(&chat, &ev);
        g.seams.after_t1(None);
        let lock = format!("{}.lock", branch_ref(&chat.clone));
        let _ = std::fs::remove_file(chat.clone.join(".git").join(lock));
        let (r, _) = act_read(&mut c, "markDone", &chat.id).await;
        assert!(r["result"]["commit"].is_string(), "{r}");
        let done = g.task_finished(&chat);
        if failed_first {
            assert_eq!(done["checks"], "ran");
            assert_eq!(
                fixed(&done["gate"]),
                json!({
                    "runs": 1, "failedRuns": 1, "last": "failed",
                    "layers": [layer("tests", "failed", &[check_end("f", "failed", Some(1))])],
                    "changedByChecks": [], "surface": null,
                })
            );
        } else {
            assert_eq!(done["checks"], "noneRan");
            assert!(done.get("gate").is_none(), "{done}");
        }
        let gate = g.mirror(&chat);
        let last = gate["runs"].as_array().and_then(|r| r.last()).cloned();
        assert_eq!(last.expect("runs")["result"], "passed");
        assert_eq!(gate["changedByChecks"], json!([]));
        g.audit(&chat, &[]);
    }
}

/// T-O3-45 (T8): after a gate pass P2.8 brings the task back with the records it stores with no gate.
#[tokio::test]
async fn t45_brought_back_as_before() {
    let g = G::new("t45");
    let mut c = g.d.client().await;
    let plain = g.chat(&mut c).await;
    let ev = g.task(&mut c, &plain, []).await;
    g.audit(&plain, &ev);
    let gated = g.chat(&mut c).await;
    g.set(&mut c, &gated, &cfg(vec![pass("p")], vec![])).await;
    let ev = g.task(&mut c, &gated, []).await;
    g.audit(&gated, &ev);
    eventually("both brought back or held", || {
        [&plain, &gated]
            .iter()
            .all(|chat| g.d.messages(&chat.id).iter().any(is_bring_back))
    })
    .await;
    let after = |chat: &Chat| -> Vec<Value> {
        let records = g.d.messages(&chat.id);
        let at = records
            .iter()
            .position(|r| r["type"] == "taskFinished")
            .expect("taskFinished");
        records[at + 1..]
            .iter()
            .map(|r| json!([r["type"], r["reason"], r["reasons"], r["state"], r["kind"]]))
            .collect()
    };
    assert_eq!(after(&gated), after(&plain));
}

/// T-O3-46 (M1, N8, Q6): Mark done, Close task and Discard run no check.
#[tokio::test]
async fn t46_the_users_ends_run_no_gate() {
    let g = G::new("t46");
    let mut c = g.d.client().await;
    for how in ["markDone", "close", "discard"] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![g.mk("c")]))
            .await;
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            say("done"),
            say("really"),
        ]);
        let ev = g.go(&mut c, &chat).await;
        g.audit(&chat, &ev);
        let (r, _) = act_read(&mut c, how, &chat.id).await;
        assert!(r.get("result").is_some(), "{how}: {r}");
        assert_eq!(g.gates(&chat), Vec::<Value>::new(), "{how}");
        assert!(!g.marked("order"), "{how}");
        let files = [("src/a.txt", "modified")];
        let task = g.task_id(&chat);
        if how == "discard" {
            discarded(&g.d, &chat.id, &chat.clone, &task, &files);
        } else {
            let closed_as = if how == "close" { "abandoned" } else { "done" };
            closed(
                &g.d,
                &chat.id,
                Some(&chat.clone),
                &task,
                "user",
                closed_as,
                &files,
            );
        }
    }
}
