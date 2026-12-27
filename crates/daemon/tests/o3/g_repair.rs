//! Stop, stale git locks, crashes and restarts (R): T-O3-53 to 56 and 58 to 60. A crash image is the home as it is on disk at that point, or a stopped home cut back to it.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::h::*;

const INTERRUPTED_RUN: [&str; 2] = ["error", "taskState"];
const NOT_SHOWN: &str =
    "svapna restarted before it could pass on the check's output, so it is not shown here.";

/// Cuts the chat back to the record `seq`, as a crash right after it would have left it, its close undone.
pub fn cut_to(home: &Path, chat: &Chat, seq: u64) {
    keep_messages(home, &chat.id, |r| r["seq"].as_u64() <= Some(seq));
    keep_tasks(home, &chat.id, |r| r["type"] != "finished");
}

/// The `type`s of the records after `seq`.
pub fn types(g: &G, chat: &Chat, seq: u64) -> Vec<String> {
    types_after(&g.d, &chat.id, seq)
}

#[track_caller]
pub fn stopped_by_restart(g: &G, chat: &Chat) {
    let last = g.d.messages(&chat.id).pop().expect("last");
    assert_eq!(last["type"], "taskState");
    assert_eq!(last["state"], "stopped", "{last}");
    assert_eq!(last["reason"], "interruptedByRestart", "{last}");
}

/// T-O3-53 (R1, N5, P2.3 K1, P1.5 S2, O3-A14): Stop ends the check and all it started, stores `stopped` and leaves the task open.
#[tokio::test]
async fn t53_stop_during_a_check() {
    let mut gone = Vec::new();
    let g = G::new("t53");
    let look = Look::start();
    let mut c = g.d.client().await;
    for n in 0..5 {
        let _ = std::fs::remove_file(g.mark("sleeper"));
        let chat = g.chat(&mut c).await;
        let before = tip(&chat.clone);
        let slow = ck(
            "slow",
            &format!("sleep 600 & {PID_OF} > {}; wait", g.at("sleeper")),
        );
        g.set(
            &mut c,
            &chat,
            &cfg(vec![pass("pass"), slow], vec![g.mk("c")]),
        )
        .await;
        g.begin(
            &mut c,
            &chat,
            vec![
                calls(&[sh("echo x >> src/a.txt")]),
                calls(&[finish("x"), sh(&format!("touch {}", g.at("later")))]),
            ],
        )
        .await;
        let mut ev = Vec::new();
        let deadline = Instant::now() + Duration::from_mins(1);
        while g.marked_text("sleeper").trim().is_empty() {
            assert!(Instant::now() < deadline, "the check never ran: {ev:#?}");
            if let Some(n) = c.chat_event(&chat.id, Duration::from_millis(50)).await {
                let e = n["event"].clone();
                if e["type"] == "permissionAsked" {
                    answer(&mut c, &chat.id, &e, "allowOnce").await;
                }
                ev.push((n["seq"].as_u64().expect("seq"), e));
            }
        }
        let sleeper = g.mark("sleeper");
        assert!(look.marked(&sleeper).is_some(), "the sleeper runs");
        let asked = Instant::now();
        g.stop(&mut c, &chat).await;
        while look.marked(&sleeper).is_some() {
            assert!(asked.elapsed() < Duration::from_secs(5), "run {n}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        gone.push(asked.elapsed());
        ev.extend(g.rest(&mut c, &chat).await);
        let end = fixed(&g.finished(&chat)[0]);
        assert_eq!(end["result"], "stopped");
        assert!(end.get("failed").is_none(), "{end}");
        assert_eq!(
            end["layers"],
            json!([layer(
                "tests",
                "stopped",
                &[
                    check_end("pass", "passed", Some(0)),
                    check_end("slow", "stopped", None)
                ]
            )])
        );
        assert_eq!(g.answers(&chat), [("error".to_owned(), STOPPED.to_owned())]);
        assert_eq!(end_state(&ev)["state"], "stopped");
        assert_eq!(end_state(&ev)["reason"], "userStopped");
        let trailing = results_of(&g.d, &chat.id).pop().expect("the trailing call");
        assert_eq!(trailing.1, "notRun", "{trailing:?}");
        assert!(!g.marked("c") && !g.marked("later"));
        assert_eq!(g.logged(&chat)[1]["stopped"], true);
        assert_eq!(tip(&chat.clone), before);
        assert_eq!(
            std::fs::read_to_string(chat.clone.join("src").join("a.txt")).expect("a"),
            "a1\na2\na3\nx\n"
        );
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true);
        let book = g.seams.book().expect("book");
        assert_eq!(book.failed_runs(&g.task_id(&chat)), 0);
        g.audit(&chat, &ev);
        let (r, _) = act_read(&mut c, "markDone", &chat.id).await;
        assert!(r["result"]["commit"].is_string(), "{r}");
        let done = g.task_finished(&chat);
        assert_eq!(done["checks"], "noneRan", "Z13");
        assert!(done.get("gate").is_none(), "{done}");
        let mirror = g.mirror(&chat);
        assert_eq!(mirror["ran"], false, "D5");
        assert_eq!(mirror["runs"][0]["result"], "stopped");
    }
    let best = gone.iter().min().expect("runs");
    assert!(*best <= Duration::from_secs(1), "{gone:?}");
}

/// The lock files G4 clears after a check (K2's list), and ones it must leave.
const LOCKS: [&str; 5] = [
    "index.lock",
    "HEAD.lock",
    "config.lock",
    "packed-refs.lock",
    "refs/tags/a/b.lock",
];
const KEPT: [&str; 3] = ["shallow.lock", "logs/HEAD.lock", "objects/info/x.lock"];

pub fn cleanups(chat: &Chat) -> usize {
    diagnosed(chat)
        .iter()
        .filter(|l| l.contains("stale git locks"))
        .count()
}

/// T-O3-54 (R1, Z5, K2, N4): the git locks a stopped check leaves are gone before the next run, which commits; others stay.
#[tokio::test]
async fn t54_locks_a_stopped_check_leaves() {
    let g = G::new("t54");
    let mut c = g.d.client().await;
    for lock in LOCKS {
        let chat = g.chat(&mut c).await;
        let name = lock.replace('/', "-");
        let others = KEPT.map(|k| format!("touch .git/{k}")).join("; ");
        let check = ck(
            "lock",
            &format!(
                "mkdir -p .git/refs/tags/a .git/logs .git/objects/info; touch .git/{lock}; {others}; {}",
                g.waiting(&name)
            ),
        );
        g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
        g.begin(
            &mut c,
            &chat,
            vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
        )
        .await;
        let mut ev = g.started(&mut c, &chat, &name).await;
        let git = chat.clone.join(".git");
        assert!(git.join(lock).exists(), "{lock}");
        g.stop(&mut c, &chat).await;
        ev.extend(g.rest(&mut c, &chat).await);
        g.audit(&chat, &ev);
        assert!(!git.join(lock).exists(), "{lock} is cleared");
        for kept in KEPT {
            assert!(git.join(kept).exists(), "{lock}: {kept} stays");
        }
        assert_eq!(cleanups(&chat), 1, "{lock}: one diagnostics line");
        let ev = g
            .retry(&mut c, &chat, &cfg(vec![pass("p")], vec![]), false)
            .await;
        assert!(g.task_finished(&chat)["commit"].is_string(), "{lock}");
        assert_eq!(cleanups(&chat), 1, "{lock}: nothing more to clear");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
}

/// T-O3-54 (Z24): locks a passing check leaves are cleared once, before T1; none, no line; after a failed run they stay.
#[tokio::test]
async fn t54_locks_before_t1() {
    let g = G::new("t54t");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let own = ck("own", "touch .git/HEAD.lock");
    let child = ck(
        "child",
        "bash -c 'touch .git/refs/heads/y.lock; sleep 600' & until [ -e .git/refs/heads/y.lock ]; do sleep 0.05; done",
    );
    g.set(&mut c, &chat, &cfg(vec![own.clone(), child], vec![]))
        .await;
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    g.seams.after_t1(Some(Box::new({
        let (git, seen) = (chat.clone.join(".git"), std::sync::Arc::clone(&seen));
        move || {
            let left = ["HEAD.lock", "refs/heads/y.lock"].map(|l| git.join(l).exists());
            seen.lock().expect("lock").push(left);
        }
    })));
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(*seen.lock().expect("lock"), [[false, false]]);
    assert_eq!(cleanups(&chat), 1);
    assert!(g.task_finished(&chat)["commit"].is_string());
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;

    let clean = g.chat(&mut c).await;
    g.set(&mut c, &clean, &cfg(vec![pass("p")], vec![])).await;
    let ev = g.task(&mut c, &clean, []).await;
    assert_eq!(cleanups(&clean), 0);
    g.audit(&clean, &ev);

    let failed = g.chat(&mut c).await;
    g.set(&mut c, &failed, &cfg(vec![own, fail("f")], vec![]))
        .await;
    let ev = g.task(&mut c, &failed, [say("it failed")]).await;
    assert!(failed.clone.join(".git").join("HEAD.lock").exists());
    assert_eq!(cleanups(&failed), 0);
    g.audit(&failed, &ev);
}

/// T-O3-54 (P2.2 G4, K2): a lock that is a symbolic link is never followed, and the run doesn't pass silently.
#[tokio::test]
async fn t54_a_linked_lock() {
    let g = G::new("t54l");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let target = g.w.victim.join("v.txt");
    let link = chat.clone.join(".git/refs/heads/z.lock");
    let linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    if !linked {
        println!("SKIPPED: this machine can't make a symbolic link");
        return;
    }
    assert!(target.exists(), "never followed");
    assert_eq!(end_state(&ev)["reason"], "commitFailed");
    assert_eq!(g.finished(&chat)[0]["result"], "cutOff");
    assert_eq!(recs(&g.d, &chat.id, "taskFinished"), Vec::<Value>::new());
    g.audit(&chat, &ev);
}

/// T-O3-55, 59 (R2, R6, N11, P2.3 J3, O3-A15): a crash during a check is repaired to `cutOff` with no check run again, and the resumed task starts run 2.
#[tokio::test]
async fn t55_a_crash_during_a_check() {
    let g = G::with("t55", with_config(NO_RESUME));
    let look = Look::start();
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let stay = ck(
        "w",
        &format!(
            "sleep 600 & {PID_OF} > {}; {}",
            g.at("sleeper"),
            g.waiting("w")
        ),
    );
    g.set(&mut c, &chat, &cfg(vec![stay, g.mk("b")], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[finish("x"), sh("echo after")]),
        ],
    )
    .await;
    g.started(&mut c, &chat, "w").await;
    let sleeper = g.mark("sleeper");
    let cut = seq_of(&g.d, &chat.id, |r| r["type"] == "gateProgress");
    drop(c);
    let g = g.crash("t55").await;
    assert_eq!(look.marked(&sleeper), None, "J3: died with the agent job");
    let want = [
        &["gateFinished", "toolResult", "toolResult"][..],
        &INTERRUPTED_RUN,
    ]
    .concat();
    assert_eq!(types(&g, &chat, cut), want);
    let end = &g.finished(&chat)[0];
    assert_eq!(end["result"], "cutOff");
    assert_eq!((&end["run"], &end["layers"]), (&json!(1), &json!([])));
    assert_eq!(g.answers(&chat), [("error".to_owned(), CUT_OFF.to_owned())]);
    stopped_by_restart(&g, &chat);
    g.audit(&chat, &[]);
    let before = g.records(&chat);
    let g = g.restart(|_| {}).await;
    assert_eq!(g.records(&chat), before, "a second repair adds nothing");
    assert!(!g.marked("b"));
    assert_eq!(g.marked_text("w.started").lines().count(), 1);

    let mut c = g.d.client().await;
    g.begin(&mut c, &chat, vec![fin("again")]).await;
    eventually_within(60, "run 2 starts", || {
        g.marked_text("w.started").lines().count() == 2
    })
    .await;
    g.release("w");
    let ev = g.rest(&mut c, &chat).await;
    let mirror = g.mirror(&chat);
    let runs: Vec<Value> = mirror["runs"]
        .as_array()
        .expect("runs")
        .iter()
        .map(|r| json!([r["run"], r["result"]]))
        .collect();
    assert_eq!(runs, [json!([1, "cutOff"]), json!([2, "passed"])]);
    assert_eq!(mirror["failedRuns"], 0);
    assert_eq!(g.marked_text("order"), "b\n");
    g.audit(&chat, &ev);
}

/// T-O3-56 (R2, R3, R10, Z11, O3-A15): a crash before the pass is in `gateFinished` cuts the run off; one after it leaves the task open for a later run, which commits once.
#[tokio::test]
async fn t56_cuts_in_a_passing_run() {
    let g = G::with("t56p", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut cuts = Vec::new();
    for at in [
        "gateStarted",
        "gateProgress",
        "before gateFinished",
        "gateFinished",
    ] {
        let chat = g.chat(&mut c).await;
        let start = baseline(&g.d, &chat.id);
        g.set(&mut c, &chat, &cfg(vec![g.mk("p")], vec![])).await;
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[finish("x"), rd("src/b.txt")]),
        ]);
        g.go(&mut c, &chat).await;
        g.settled(&chat).await;
        let end = seq_of(&g.d, &chat.id, |r| r["type"] == "gateFinished");
        let seq = match at {
            "before gateFinished" => end - 1,
            "gateFinished" => end,
            _ => seq_of(&g.d, &chat.id, |r| r["type"] == at),
        };
        cuts.push((at, chat, start, seq));
    }
    drop(c);
    let ran = g.marked_text("order");
    let g = g
        .restart(|home| {
            for (_, chat, start, seq) in &cuts {
                cut_to(home, chat, *seq);
                let branch = branch_ref(&chat.clone);
                gout(&chat.clone, &["update-ref", &branch, start]);
            }
        })
        .await;
    for (at, chat, _, seq) in &cuts {
        let finished = *at == "gateFinished";
        let mut want = vec!["toolResult", "toolResult", "error", "taskState"];
        if !finished {
            want.insert(0, "gateFinished");
        }
        assert_eq!(types(&g, chat, *seq), want, "{at}");
        let result = if finished { "passed" } else { "cutOff" };
        assert_eq!(g.finished(chat)[0]["result"], result, "{at}");
        let cut_off = [("error".to_owned(), CUT_OFF.to_owned())];
        assert_eq!(g.answers(chat), cut_off, "{at}");
        stopped_by_restart(&g, chat);
        g.audit(chat, &[]);
    }
    let before: Vec<_> = cuts.iter().map(|cut| g.records(&cut.1)).collect();
    let g = g.restart(|_| {}).await;
    assert_eq!(g.marked_text("order"), ran, "no check ran");
    let mut c = g.d.client().await;
    for ((at, chat, start, _), before) in cuts.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "{at}: a second repair");
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true, "{at}");
        g.d.tt.push(fin("later"));
        let ev = g.go(&mut c, chat).await;
        assert_eq!(commits_after(&chat.clone, start).len(), 1, "{at}");
        assert_eq!(g.task_finished(chat)["gate"]["runs"], 1, "{at}");
        g.audit(chat, &ev);
    }
}

/// T-O3-56 (R10; ruled 19 Dec): a failed run cut before its result gets the result rebuilt with no output, whatever the fault; the run counts.
#[tokio::test]
async fn t56_cuts_after_a_failed_run() {
    let rows: [(&str, Value, &str); 5] = [
        (
            "exit",
            json!({ "result": "failed", "exitCode": 7, "durationMs": 5 }),
            "failed with exit code 7",
        ),
        (
            "timeout",
            json!({ "result": "timedOut", "durationMs": 149_000 }),
            "was stopped at its time limit of 2 minutes",
        ),
        (
            "rounded up",
            json!({ "result": "timedOut", "durationMs": 150_100 }),
            "was stopped at its time limit of 3 minutes",
        ),
        (
            "at least one",
            json!({ "result": "timedOut", "durationMs": 900 }),
            "was stopped at its time limit of 1 minutes",
        ),
        (
            "start",
            json!({ "result": "couldNotStart", "durationMs": 0 }),
            "could not start",
        ),
    ];
    let g = G::with("t56f", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let mut cuts = Vec::new();
    for (row, end, outcome) in rows {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![ex("f", 7)], vec![])).await;
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[finish("x"), rd("src/b.txt")]),
            say("it failed"),
        ]);
        g.go(&mut c, &chat).await;
        let live = results_of(&g.d, &chat.id);
        g.d.wait_idle(&chat.id).await;
        let mut at = g.finished(&chat)[0].clone();
        let mut check = end;
        check["name"] = json!("f");
        at["layers"][0]["checks"] = json!([check]);
        cuts.push((row, outcome, chat, at, live));
    }
    drop(c);
    let seq_at = |at: &Value| at["seq"].as_u64().expect("seq");
    let g = g
        .restart(|home| {
            for (_, _, chat, at, _) in &cuts {
                cut_to(home, chat, seq_at(at) - 1);
                append_message(home, &chat.id, at);
            }
        })
        .await;
    for (row, outcome, chat, at, live) in &cuts {
        assert_eq!(
            types(&g, chat, seq_at(at)),
            ["toolResult", "toolResult", "error", "taskState"],
            "{row}"
        );
        let said = g.answers(chat).pop().expect("answer");
        assert_eq!(said.0, "error");
        let want = format!(
            "Task not finished: the check \"f\" under Tests {outcome}. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user. {NOT_SHOWN}"
        );
        assert_eq!(said.1, want, "{row}");
        assert!(!said.1.contains("Output:"), "{row}");
        let now = results_of(&g.d, &chat.id);
        assert_eq!(now.last(), live.last(), "{row}: the trailing call");
        stopped_by_restart(&g, chat);
        g.audit(chat, &[]);
    }
    let before: Vec<_> = cuts.iter().map(|cut| g.records(&cut.2)).collect();
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    for ((row, _, chat, ..), before) in cuts.iter().zip(&before) {
        assert_eq!(&g.records(chat), before, "{row}: a second repair");
        g.d.tt.push(say("still failing"));
        g.go(&mut c, chat).await;
        let book = g.seams.book().expect("book");
        assert_eq!(book.failed_runs(&g.task_id(chat)), 1, "{row}");
    }
}

/// T-O3-56 (R10): a stopped run cut before its result gets P1.5 S2's result.
#[tokio::test]
async fn t56_a_cut_after_a_stopped_run() {
    let g = G::with("t56s", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    g.started(&mut c, &chat, "w").await;
    g.stop(&mut c, &chat).await;
    g.rest(&mut c, &chat).await;
    let seq = seq_of(&g.d, &chat.id, |r| r["type"] == "gateFinished");
    drop(c);
    let g = g.restart(|home| cut_to(home, &chat, seq)).await;
    assert_eq!(g.answers(&chat), [("error".to_owned(), STOPPED.to_owned())]);
    assert_eq!(g.finished(&chat).len(), 1);
    assert_eq!(end_of(&g, &chat)["state"], "stopped");
    g.audit(&chat, &[]);
}

pub fn end_of(g: &G, chat: &Chat) -> Value {
    recs(&g.d, &chat.id, "taskState").pop().expect("taskState")
}

/// T-O3-56 (R3, P2.5 C7): a crash after `taskFinished`, with or without its mirror, is repaired to the same close, its gate included.
#[tokio::test]
async fn t56_cuts_after_the_close() {
    for mirrored in [false, true] {
        let g = G::with("t56c", with_config(NO_RESUME));
        let mut c = g.d.client().await;
        let chat = g.chat(&mut c).await;
        let start = baseline(&g.d, &chat.id);
        g.set(&mut c, &chat, &cfg(vec![ex("f", 2)], vec![])).await;
        g.task(&mut c, &chat, [say("it failed")]).await;
        let snap = ck("p", "echo s > snap.txt");
        g.retry(&mut c, &chat, &cfg(vec![snap], vec![]), false)
            .await;
        g.settled(&chat).await;
        let (live, done) = (g.mirror(&chat), g.task_finished(&chat));
        let seq = done["seq"].as_u64().expect("seq");
        drop(c);
        let g = g
            .restart(|home| {
                keep_messages(home, &chat.id, |r| r["seq"].as_u64() <= Some(seq));
                if !mirrored {
                    keep_tasks(home, &chat.id, |r| r["type"] != "finished");
                }
            })
            .await;
        assert_eq!(trecs(&g.d, &chat.id, "finished").len(), 1);
        let now = g.mirror(&chat);
        for key in ["ran", "runs", "failedRuns", "allowance", "cardAnswers"] {
            assert_eq!(now[key], live[key], "{mirrored}: {key}");
        }
        assert_eq!(now["changedByChecks"], live["changedByChecks"]);
        assert_eq!(g.task_finished(&chat), done);
        assert_eq!(end_of(&g, &chat)["state"], "finished");
        assert_eq!(commits_after(&chat.clone, &start).len(), 1);
        g.audit(&chat, &[]);
        let before = g.records(&chat);
        let g = g.restart(|_| {}).await;
        assert_eq!(g.records(&chat).0, before.0, "{mirrored}: a second repair");
    }
}

/// T-O3-58 (R5, D2, W3): the state rebuilt after a restart equals the live one, and its allowance is the run's, not the config's.
#[tokio::test]
async fn t58_rebuilt_equals_live() {
    let g = G::with("t58", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![ex("f", 1)], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    g.begin(&mut c, &chat, vec![fin("y")]).await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    g.stop(&mut c, &chat).await;
    ev.extend(g.rest(&mut c, &chat).await);
    g.audit(&chat, &ev);
    let third = ProjectConfig {
        gate_retries: 4,
        ..cfg(vec![ex("f", 3)], vec![])
    };
    g.set(&mut c, &chat, &third).await;
    g.calls_finish(&mut c, &chat, &["z"], Some("it failed"))
        .await;
    let task = g.task_id(&chat);
    let mut live = g.seams.book().expect("live");
    assert_eq!(live.failed_runs(&task), 2);
    assert_eq!(live.allowance(&task), Some(4));
    let later = ProjectConfig {
        gate_retries: 9,
        ..third
    };
    g.set(&mut c, &chat, &later).await;
    drop(c);
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    g.d.tt.push(say("nothing new"));
    g.go(&mut c, &chat).await;
    let said = recs(&g.d, &chat.id, "userMessage").pop().expect("message");
    live.apply(said.as_object().expect("a record"));
    assert_eq!(g.seams.book(), Some(live));
}

/// T-O3-60 g (R7, B4, Z11): a held config's run cut before its end is repaired to `waiting`, whatever follows the marker in its turn.
#[tokio::test]
async fn t60_a_held_run_waits() {
    for trailing in [false, true] {
        let g = G::with("t60", with_config(NO_RESUME));
        let mut c = g.d.client().await;
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![])).await;
        std::fs::write(g.config_file(&chat), "v = [").expect("break");
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[finish("x"), rd("src/b.txt")]),
        ]);
        g.go(&mut c, &chat).await;
        let held = seq_of(&g.d, &chat.id, |r| r["gate"] == "held");
        let cut = held + u64::from(trailing);
        drop(c);
        let g = g.restart(|home| cut_to(home, &chat, cut)).await;
        let want: &[&str] = if trailing {
            &["taskState"]
        } else {
            &["toolResult", "taskState"]
        };
        assert_eq!(types(&g, &chat, cut), want, "{trailing}");
        assert_eq!(end_of(&g, &chat)["state"], "waiting", "{trailing}");
        assert!(!g.marked("order"));
        g.audit(&chat, &[]);
        let before = g.records(&chat);
        let g = g.restart(|_| {}).await;
        assert_eq!(g.records(&chat), before, "{trailing}: a second repair");
        let mut c = g.d.client().await;
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true);
    }
}
