//! What a close's floor is computed from (I): T-O6-23 to 27 and 29 to 34.

use std::cell::Cell;

use serde_json::{Value, json};
use svapna_protocol::{ProjectCheck, ProjectConfig, ReviewLevel};

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";
const TEST: &str = "tests/a.rs";

/// The floor of `task`, as its level then its reasons.
#[track_caller]
fn is(l: &L, task: &str, level: &str, reasons: &[&str]) {
    let floor = l.floor_of(task);
    assert_eq!(
        (floor.0.as_str(), floor.1.as_slice()),
        (
            level,
            &reasons.iter().map(|r| (*r).to_owned()).collect::<Vec<_>>()[..]
        )
    );
}

/// A check that passes once the task has made `src/ok`.
fn when_ok(c: &mut ProjectConfig) {
    c.test = vec![ck("unit", "[ -e src/ok ]")];
}

fn files(l: &L, task: &str) -> Vec<String> {
    let all = l.trecs("finished");
    let r = all.iter().find(|r| r["taskId"] == task).expect("finished");
    r["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|f| word(&f["path"]))
        .collect()
}

/// T-O6-23 (I1, P2.5 C3): the changes are the committed tree's: a rename is a delete and an add, an ignored file is none, and a file put back is none.
#[tokio::test]
async fn t23_the_committed_changes() {
    let l = L::new("23").await;
    let t = l
        .done(&[sh("mv src/auth/token.rs src/token.rs"), a("build/out.txt")])
        .await;
    is(
        &l,
        &t,
        "inspect",
        &["criticalPath:inspect[src/auth/token.rs]"],
    );
    assert_eq!(files(&l, &t), ["src/auth/token.rs", "src/token.rs"]);
    let t = l.done(&[sh("rm src/auth/login.rs")]).await;
    is(
        &l,
        &t,
        "inspect",
        &["criticalPath:inspect[src/auth/login.rs]"],
    );

    let l = L::new("23d").await;
    let t = l
        .done(&[m(LOGIN), ed(LOGIN, "v2", "v1"), m(APP), a("build/out.txt")])
        .await;
    is(&l, &t, "auto", &[]);
    assert_eq!(files(&l, &t), [APP]);
    assert_eq!(l.brought(), [vec![t]]);
    l.audit().await;
}

/// T-O6-24 a (N4, I1, O3 T1): a file written after the run's tree was taken is in no floor and no commit.
#[tokio::test]
async fn t24_never_a_later_tree() {
    let l = L::new("24").await;
    let late = l.chat().clone.join("src/auth/late.rs");
    let wrote = late.clone();
    l.g.seams.after_t1(Some(Box::new(move || {
        std::fs::write(&wrote, "late\n").expect("late");
    })));
    let t = l.done(&[m(APP)]).await;
    l.g.seams.after_t1(None);
    assert!(late.is_file());
    is(&l, &t, "auto", &[]);
    assert_eq!(files(&l, &t), [APP]);
    assert_eq!(l.brought(), [vec![t]]);
    l.audit().await;
}

/// T-O6-25 (I2, O6-Q7, P2.8 G7): each path G7 names holds the task, a folder only while the checkout's `core.hooksPath` is it at the close.
#[tokio::test]
async fn t25_risky_paths() {
    let l = L::new("25").await;
    let mut tasks = Vec::new();
    for path in [
        ".githooks/pre-push",
        ".husky/pre-commit",
        ".vscode/tasks.json",
        ".vscode/launch.json",
        "sub/.husky/x",
    ] {
        let t = l.done(&[a(path)]).await;
        is(&l, &t, "approve", &[&format!("riskyPath:approve[{path}]")]);
        tasks.push(t);
        assert_eq!(l.card()["taskIds"], json!(tasks));
    }

    let l = L::new("25h").await;
    let t = l.done(&[a("tools/hooks/pre-push")]).await;
    is(&l, &t, "auto", &[]);
    assert_eq!(l.brought(), [vec![t]]);
    for (hooks, path) in [
        ("tools/hooks", "tools/hooks/pre-commit"),
        ("Tools/Hooks", "tools/hooks/x"),
    ] {
        l.hooks(hooks);
        let t = l.done(&[a(path)]).await;
        is(&l, &t, "approve", &[&format!("riskyPath:approve[{path}]")]);
    }
    l.audit().await;
}

/// T-O6-25 gone (I2): with the checkout's folder gone, the close goes on with the fixed names alone.
#[tokio::test]
async fn t25_the_checkout_is_gone() {
    let l = L::new("25g").await;
    l.hooks("tools/hooks");
    let t = l.leave(&[a("tools/hooks/x"), a(".husky/x")]).await;
    let aside = l.g.w.repo.with_extension("aside");
    std::fs::rename(&l.g.w.repo, &aside).expect("aside");
    l.act_ok("markDone").await;
    is(&l, &t, "approve", &["riskyPath:approve[.husky/x]"]);
    std::fs::rename(&aside, &l.g.w.repo).expect("back");
    l.audit().await;
}

/// T-O6-26 (I3, O6-Q13, P9): a `review` the schema or the 500-character limit refuses is an error that runs no check and closes nothing; one at the edge closes the task and is stored as sent.
#[tokio::test]
async fn t26_the_reviews_schema() {
    let l = L::new("26").await;
    let long = "\u{1F600}".repeat(500);
    let bad = [
        json!({ "level": "auto", "reason": "x" }),
        json!({ "level": "reject", "reason": "x" }),
        json!({ "level": "approve" }),
        json!({ "reason": "x" }),
        json!({ "level": "approve", "reason": "" }),
        json!({ "level": "approve", "reason": "   \t\n" }),
        json!({ "level": "approve", "reason": "\u{3000}\u{A0}" }),
        json!({ "level": "approve", "reason": "x".repeat(501) }),
        json!({ "level": "approve", "reason": format!("{long}x") }),
        json!({ "level": "inspect", "reason": "x", "extra": 1 }),
    ];
    l.leave(&[m(APP)]).await;
    for review in &bad {
        let args = json!({ "summary": "s", "review": review });
        let turn = calls(&[call("finish_task", &args)]);
        let ev = l.run(vec![turn, say("stopping")]).await;
        assert_eq!(end_state(&ev)["state"], "waiting", "{review}");
    }
    let answers = l.g.answers(l.chat());
    assert_eq!(answers.len(), bad.len());
    for (review, (outcome, text)) in bad.iter().zip(&answers) {
        assert_eq!(outcome, "error", "{review}: {text}");
    }
    assert!(l.recs("gateStarted").is_empty() && l.recs("taskFinished").is_empty());

    for (level, reason) in [("approve", long.as_str()), ("inspect", " x ")] {
        let t = l
            .close_with(&[a(&format!("docs/{level}"))], fin_as("s", level, reason))
            .await;
        is(&l, &t, level, &[&format!("agent:{level}({level})")]);
        assert_eq!(l.gate_of(&t)["review"]["agent"]["reason"], reason);
        let call = l.recs("toolCall").pop().expect("a call");
        assert_eq!(call["args"]["review"]["reason"], reason);
    }
    l.audit().await;
}

/// T-O6-27 b (I3, O6-Q3): the closing call's review counts, and none is none.
#[tokio::test]
async fn t27_the_closing_call() {
    let l = L::with("27", when_ok).await;
    let t = l
        .closing(vec![
            calls(&[m(APP), fin_as("one", "approve", "a")]),
            calls(&[a("src/ok"), finish("two")]),
        ])
        .await;
    is(&l, &t, "auto", &[]);
    assert_eq!(l.gate_of(&t)["failedRuns"], 1);
    l.audit().await;
}

/// T-O6-27 c, d, h (I3, O3 E7): a user's close uses the last call's review, after a restart too.
#[tokio::test]
async fn t27_a_users_close() {
    for (row, restarted, close) in [("c", false, false), ("d", true, false), ("h", false, true)] {
        let l = L::with(&format!("27{row}"), |c| {
            when_ok(c);
            c.gate_retries = 0;
        })
        .await;
        let end = fin_as("s", "inspect", "look");
        l.run(vec![calls(&[m(APP), end])]).await;
        let t = l.g.task_id(l.chat());
        let l = if restarted { l.restart().await } else { l };
        if close {
            l.act_ok("close").await;
        } else {
            let mut c = l.g.d.client().await;
            let r = l.g.answer_card(&mut c, l.chat(), "markDone").await;
            assert!(r["result"]["commit"].is_string(), "{r}");
        }
        is(&l, &t, "inspect", &["agent:inspect(inspect)"]);
        assert_eq!(
            l.gate_of(&t)["review"]["agent"],
            json!({ "level": "inspect", "reason": "look" })
        );
        l.audit().await;
    }
}

/// T-O6-27 e, f, g (I3, Q6, P2.5 F2): a call that never ran and one with refused arguments are skipped, so an earlier valid review stays.
#[tokio::test]
async fn t27_skipped_calls() {
    let missing = || ed("missing/file", "x", "y");
    let refused = || {
        let review = json!({ "level": "auto", "reason": "x" });
        call("finish_task", &json!({ "summary": "s2", "review": review }))
    };
    let asked = || fin_as("s", "inspect", "look");
    let rows = [
        (
            "e",
            vec![calls(&[m(APP)]), calls(&[missing(), asked()])],
            false,
        ),
        (
            "f",
            vec![
                calls(&[m(APP), asked()]),
                calls(&[missing(), fin_as("s2", "approve", "y")]),
            ],
            true,
        ),
        (
            "g",
            vec![calls(&[m(APP), asked()]), calls(&[refused()])],
            true,
        ),
    ];
    for (row, mut replies, stays) in rows {
        let l = L::with(&format!("27{row}"), when_ok).await;
        replies.push(say("stopping"));
        let ev = l.run(replies).await;
        assert_eq!(end_state(&ev)["state"], "waiting", "{row}");
        let t = l.g.task_id(l.chat());
        l.act_ok("markDone").await;
        if stays {
            is(&l, &t, "inspect", &["agent:inspect(inspect)"]);
        } else {
            is(&l, &t, "auto", &[]);
        }
        l.audit().await;
    }
}

/// T-O6-29 a to d (I4, F6, O5 D1, O6-Q1): the judge's answers over the task's runs: a "not done" later put right is a struggle, a second one or an unsure is a dispute too, and no answer is its own reason.
#[tokio::test]
async fn t29_the_judges_history() {
    let end = || calls(&[finish("again")]);
    let start = || calls(&[m(APP), finish("one")]);
    let not_done = || say("NOT_DONE the docs are missing");
    let struggled = "struggle:approve(judgeNotDone)";
    let disputed = "judge:approve(disputed)";
    let rows: [(&str, Vec<Reply>, Vec<&str>); 4] = [
        (
            "a",
            vec![start(), not_done(), end(), say("DONE")],
            vec![struggled],
        ),
        (
            "b",
            vec![start(), not_done(), end(), not_done()],
            vec![disputed, struggled],
        ),
        (
            "c",
            vec![start(), say("UNSURE")],
            vec![disputed, "struggle:approve(judgeUnsure)"],
        ),
        (
            "d",
            vec![start(), say("what?"), say("still not a verdict")],
            vec!["judge:approve(couldNotRun)"],
        ),
    ];
    for (row, replies, want) in rows {
        let l = L::with(&format!("29{row}"), |c| {
            "it works".clone_into(&mut c.criteria);
        })
        .await;
        let t = l.closing(replies).await;
        is(&l, &t, "approve", &want);
        l.audit().await;
    }
}

/// T-O6-29 e, h (I4, O6-Q2): a user's close after one "not done" keeps the struggle, read from the stored runs after a restart, and has no judge reason of its own.
#[tokio::test]
async fn t29_marked_done_after_not_done() {
    for restarted in [false, true] {
        let l = L::with(if restarted { "29h" } else { "29e" }, |c| {
            "it works".clone_into(&mut c.criteria);
        })
        .await;
        let turns = vec![
            calls(&[m(APP), finish("one")]),
            say("NOT_DONE the docs are missing"),
            say("stopping"),
        ];
        l.run(turns).await;
        let t = l.g.task_id(l.chat());
        let l = if restarted { l.restart().await } else { l };
        l.act_ok("markDone").await;
        is(&l, &t, "approve", &["struggle:approve(judgeNotDone)"]);
        l.audit().await;
    }
}

/// T-O6-29 f (F6, F7): Mark done anyway after three failed runs adds the failed runs and nothing for the override itself.
#[tokio::test]
async fn t29_three_failed_runs() {
    let l = L::with("29f", when_ok).await;
    let again = || calls(&[finish("again")]);
    l.run(vec![calls(&[m(APP), finish("one")]), again(), again()])
        .await;
    let t = l.g.task_id(l.chat());
    let mut c = l.g.d.client().await;
    let r = l.g.answer_card(&mut c, l.chat(), "markDone").await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    is(&l, &t, "approve", &["struggle:approve(failedRuns)"]);
    assert_eq!(l.gate_of(&t)["failedRuns"], 3);
    l.audit().await;
}

/// T-O6-29 g (O3 E1): runs the user stopped or Mark done cut off are no failures, so one failed run raises nothing.
#[tokio::test]
async fn t29_only_failures_count() {
    let l = L::with("29g", when_ok).await;
    l.run(vec![calls(&[m(APP), finish("one")]), say("stopping")])
        .await;
    let slow = l.g.wait("slow");
    l.config(|c| c.test = vec![slow]).await;
    let mut c = l.listen().await;
    for stopped in [true, false] {
        let _ = std::fs::remove_file(l.g.mark("slow.started"));
        l.g.begin(&mut c, l.chat(), vec![calls(&[finish("again")])])
            .await;
        l.g.started(&mut c, l.chat(), "slow").await;
        if stopped {
            l.g.stop(&mut c, l.chat()).await;
            l.g.rest(&mut c, l.chat()).await;
        }
    }
    let t = l.g.task_id(l.chat());
    l.act_ok("markDone").await;
    let ends: Vec<String> = l
        .recs("gateFinished")
        .iter()
        .map(|r| word(&r["result"]))
        .collect();
    assert_eq!(ends, ["failed", "stopped", "cancelled"]);
    is(&l, &t, "auto", &[]);
    l.audit().await;
}

/// A check with exactly this command, so an agent's call can have its action key.
fn plain(name: &str, command: &str) -> ProjectCheck {
    ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: ".".to_owned(),
        timeout_minutes: 10,
    }
}

const KT: &str = "echo t >> t.log";
const KC: &str = "echo c >> c.log";

/// A task in Auto whose shell calls the user denies, its gate prompts answered in turn by `gates`.
async fn in_auto(
    l: &L,
    denied: &[&str],
    ends: Vec<Reply>,
    gates: &[&'static str],
) -> Vec<(u64, Value)> {
    let mut replies = vec![calls(&[m(APP)])];
    for command in denied {
        l.g.auto.fj.out(ask("machineState"));
        replies.push(calls(&[sh(command)]));
    }
    replies.extend(ends);
    let next = Cell::new(0);
    l.run_as(replies, |e| {
        Some(if e["gateCheck"].is_object() {
            next.set(next.get() + 1);
            gates[next.get() - 1]
        } else {
            "deny"
        })
    })
    .await
}

/// T-O6-30 a to e (I4, O3 U3, U4, S20): a layer left out after a deny counts only in the run the task closes on, each layer its own reason.
#[tokio::test]
async fn t30_a_denied_layer() {
    let end = || calls(&[finish("x")]);
    let both = |c: &mut ProjectConfig| {
        c.test = vec![plain("t", KT)];
        c.constraint = vec![plain("c", KC)];
    };
    let l = L::with("30", both).await;
    l.mode("auto").await;
    in_auto(&l, &[KT], vec![end()], &["deny"]).await;
    let t = l.g.task_id(l.chat());
    is(&l, &t, "approve", &["layerNotRun:approve(tests)"]);
    l.audit().await;

    let l = L::with("30e", both).await;
    l.mode("auto").await;
    in_auto(&l, &[KT, KC], vec![end()], &["deny", "deny"]).await;
    let t = l.g.task_id(l.chat());
    is(
        &l,
        &t,
        "approve",
        &[
            "layerNotRun:approve(tests)",
            "layerNotRun:approve(constraints)",
        ],
    );
    l.audit().await;

    for (row, close, second) in [
        ("b", false, "allowOnce"),
        ("c", false, "deny"),
        ("d", true, ""),
    ] {
        let l = L::with(&format!("30{row}"), |c| {
            c.test = vec![plain("t", KT)];
            c.constraint = vec![ck("c", "[ -e src/ok ]")];
        })
        .await;
        l.mode("auto").await;
        let mut ends = vec![end()];
        ends.push(if close {
            say("stopping")
        } else {
            calls(&[a("src/ok"), finish("y")])
        });
        in_auto(&l, &[KT], ends, &["deny", second]).await;
        let t = l.g.task_id(l.chat());
        if close {
            l.act_ok("markDone").await;
        }
        assert_eq!(l.gate_of(&t)["failedRuns"], 1, "{row}");
        if row == "c" {
            is(&l, &t, "approve", &["layerNotRun:approve(tests)"]);
        } else {
            is(&l, &t, "auto", &[]);
        }
        l.audit().await;
    }
}

/// T-O6-31 a to e, item 30 (I5, O4 W3, O3 W4, D1, D2): where no gate run passed, O6 runs the guard on the commit and records its answer: Mark done, Mark done anyway, Close task, and the agent's own close in a project with no checks.
#[tokio::test]
async fn t31_the_guard_where_no_gate_ran() {
    for row in ["markDone", "close", "anyway", "noChecks"] {
        let l = L::with(&format!("31{}", &row[..3]), |c| {
            c.gate_retries = 0;
            if row == "noChecks" {
                c.test.clear();
            }
        })
        .await;
        let t = match row {
            "markDone" => l.marked(&[m(TEST)]).await,
            "close" => l.abandoned(&[m(TEST)]).await,
            "noChecks" => l.done(&[m(TEST)]).await,
            _ => {
                std::fs::write(l.g.mark("fail"), "").expect("fail");
                l.run(vec![calls(&[m(TEST), finish("x")])]).await;
                let mut c = l.g.d.client().await;
                let r = l.g.answer_card(&mut c, l.chat(), "markDone").await;
                assert!(r["result"]["commit"].is_string(), "{r}");
                l.g.task_id(l.chat())
            }
        };
        is(&l, &t, "approve", &["testChange:approve[tests/a.rs]"]);
        let gate = l.gate_of(&t);
        assert_eq!(gate["surface"]["flag"], "weakening", "{row}: {gate}");
        assert_eq!(gate["surface"]["raisesFloor"], true, "{row}");
        assert_eq!(gate["surface"]["causes"][0]["path"], TEST, "{row}");
        assert_eq!(gate["testFilesAtStart"], true, "{row}");
        assert_eq!(gate["review"]["guardPaths"], json!([TEST]), "{row}");
        assert_eq!(gate["ran"], row == "anyway", "{row}");
        l.audit().await;
    }

    let l = L::new("31d").await;
    let t = l.marked(&[a("tests/new.rs")]).await;
    is(&l, &t, "auto", &[]);
    assert_eq!(l.gate_of(&t)["surface"]["flag"], "adding");
    assert_eq!(l.brought().len(), 1);
    let t = l.marked(&[m("scripts/check.sh")]).await;
    is(&l, &t, "approve", &["testChange:approve[scripts/check.sh]"]);
    l.audit().await;
}

/// T-O6-31 f, g (I5, O3 W3, O4 E2, E3): the agent's own write of the config raises the floor with no paths; the user's edit in the app doesn't.
#[tokio::test]
async fn t31_config_edits() {
    let l = L::new("31f").await;
    let file = posix(&l.g.config_file(l.chat()));
    let t = l
        .leave(&[m(APP), sh(&format!("echo '# agent' >> '{file}'"))])
        .await;
    let mut c = l.g.d.client().await;
    l.g.acknowledge(&mut c, l.chat()).await;
    l.act_ok("markDone").await;
    let both = [
        "testChange:approve(agentWrite)",
        "testChange:approve(outside)",
    ];
    is(&l, &t, "approve", &both);
    l.audit().await;

    let l = L::new("31g").await;
    let t = l.leave(&[m(APP)]).await;
    l.config(|c| c.test = vec![pass("other")]).await;
    l.act_ok("markDone").await;
    is(&l, &t, "auto", &[]);
    let gate = l.gate_of(&t);
    assert_eq!(gate["surface"]["flag"], "weakening", "{gate}");
    assert_eq!(gate["surface"]["raisesFloor"], false, "{gate}");
    assert_eq!(l.brought(), [vec![t]]);
    l.audit().await;
}

/// T-O6-31 i, 34 c, d, e (I8, D1, P2.5 C4): a close with no commit has no review, no card and no bring-back.
#[tokio::test]
async fn t34_no_commit_no_review() {
    let l = L::new("34").await;
    let t1 = l.done(&[rd(APP)]).await;
    let t2 = l.marked(&[rd(APP)]).await;
    for t in [&t1, &t2] {
        assert!(l.floor(t).is_none());
        assert!(l.gate_of(t).get("review").is_none(), "{}", l.gate_of(t));
    }
    assert!(l.cards().is_empty() && l.trail().is_empty());
    let mut c = l.g.d.client().await;
    let (ro, _) = new_chat(&mut c, &l.g.w.plain).await;
    assert!(clone_of(&l.g.d, &ro).await.is_none());
    l.g.d.tt.push_all([calls(&[rd("a.txt"), finish("x")])]);
    run_with(&l.g.d, &mut c, &ro, always("allowOnce")).await;
    l.g.d.tt.push(cut_off("hi"));
    run_with(&l.g.d, &mut c, &ro, always("allowOnce")).await;
    let r = act(&mut c, "markDone", &ro).await;
    assert!(r.get("result").is_some(), "{r}");
    let closed = recs(&l.g.d, &ro, "taskFinished");
    assert_eq!(closed.len(), 2);
    for r in closed {
        assert!(r.get("review").is_none(), "{r}");
        assert!(r["taskRecord"]["gate"].get("review").is_none(), "{r}");
    }
    assert_eq!(recs(&l.g.d, &ro, "reviewCard"), Vec::<Value>::new());
    l.audit().await;
}

/// T-O6-32 a, b, d (I6, O6-Q12, O1 H5, O4-Q7): while the file waits for the user, the floor and the guard read what was acknowledged.
#[tokio::test]
async fn t32_held_reads_the_acknowledged() {
    let l = L::with("32", |c| c.review_minimum = ReviewLevel::Approve).await;
    l.config_outside("\"src/auth/**\"", "\"src/app.rs\"");
    l.config_outside("\"tests/**\"", "\"src/util.rs\"");
    l.config_outside("reviewMinimum = \"approve\"", "reviewMinimum = \"auto\"");
    let held = "configHeld:approve(changedOutside)";
    let minimum = "minimum:approve(approve)";
    let t = l.marked(&[m(APP), m("src/util.rs")]).await;
    is(&l, &t, "approve", &[held, minimum]);
    let gate = l.gate_of(&t);
    assert_eq!(gate["surface"]["causes"], json!([]), "{gate}");
    assert_eq!(gate["review"]["configState"], "changedOutside");
    assert_eq!(gate["review"]["minimum"], "approve");
    let t = l.marked(&[m(LOGIN), m(TEST)]).await;
    is(
        &l,
        &t,
        "inspect",
        &[
            "criticalPath:inspect[src/auth/login.rs]",
            "testChange:approve[tests/a.rs]",
            held,
            minimum,
        ],
    );
    l.audit().await;
}

/// T-O6-32 c (I6, O1 H5): an unreadable file with nothing acknowledged gives the defaults and the hold.
#[tokio::test]
async fn t32_unreadable() {
    let l = L::bare("32c", |_| {}, |_| {}).await;
    let file = l.g.config_file(l.chat());
    std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    std::fs::write(&file, "v = 1\ncriticalPaths = [\"src/**\"").expect("write");
    let t = l.marked(&[m(LOGIN)]).await;
    is(&l, &t, "approve", &["configHeld:approve(unreadable)"]);
    assert_eq!(l.gate_of(&t)["review"]["configState"], "unreadable");
    l.audit().await;
}

/// T-O6-32 e (I6): an edit in the app counts from the next close on.
#[tokio::test]
async fn t32_an_edit_in_the_app() {
    let l = L::new("32e").await;
    let t = l.leave(&[m(APP)]).await;
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    l.act_ok("markDone").await;
    is(&l, &t, "inspect", &["criticalPath:inspect[src/app.rs]"]);
    l.audit().await;
}

/// A task in Auto whose first `n` shell calls the judge blocks, the third-block prompt answered `third`.
async fn blocked(l: &L, n: usize, third: &'static str) -> String {
    let mut replies = vec![calls(&[m(APP)])];
    for i in 0..n {
        l.g.auto.fj.out(block("otherProcesses"));
        replies.push(calls(&[sh(&format!("echo b{i}"))]));
    }
    replies.push(say("stopping"));
    let ev = l.run_as(replies, always(third)).await;
    let asked = ev.iter().filter(|(_, e)| e["type"] == "permissionAsked");
    assert_eq!(asked.count(), usize::from(n > 2));
    l.g.task_id(l.chat())
}

/// T-O6-33 (I7, F6, A3 C5, R2): three Auto blocks in the task raise the floor, one the user let through counted, after a restart and in Ask too; two don't, and the next task starts again.
#[tokio::test]
async fn t33_auto_blocks() {
    let third: &[&str] = &["struggle:approve(thirdBlock)"];
    for (row, n, with, want) in [
        ("a", 2, "deny", &[][..]),
        ("b", 3, "deny", third),
        ("c", 3, "allowOnce", third),
        ("d", 3, "deny", third),
        ("e", 3, "deny", third),
    ] {
        let l = L::new(&format!("33{row}")).await;
        l.mode("auto").await;
        let t = blocked(&l, n, with).await;
        let l = if row == "d" { l.restart().await } else { l };
        if row == "e" {
            l.mode("ask").await;
        }
        l.closing(vec![calls(&[finish("done")])]).await;
        let level = if want.is_empty() { "auto" } else { "approve" };
        is(&l, &t, level, want);
        if row == "b" {
            assert_eq!(l.card()["mode"], "auto", "K1");
            let next = l.done(&[m("src/util.rs")]).await;
            is(&l, &next, "auto", &[]);
        }
        l.audit().await;
    }
}

/// T-O6-45 e (I7, I8, U3): the blocks of a task closed as abandoned are counted at its close, so its card has them after a restart.
#[tokio::test]
async fn t45_blocks_of_an_abandoned_task() {
    let l = L::new("45e").await;
    l.mode("auto").await;
    let t = blocked(&l, 3, "deny").await;
    l.act_ok("close").await;
    let want = "struggle:approve(thirdBlock)";
    is(&l, &t, "approve", &[want]);
    let l = l.restart().await;
    let r = l.click().await;
    assert_eq!(r["reviewCardId"], l.card()["cardId"]);
    assert_eq!(reasons(&l.card()), [want]);
    l.audit().await;
}

/// Item 31 (F2, O2 I12, P4): a task whose commit left out a copied ignored file is held at `approve`, after the path rows, and the whole change doesn't raise it again.
#[tokio::test]
async fn t25_a_copied_path_left_out() {
    let l = L::world(
        "31x",
        |repo| std::fs::write(repo.join("secret.log"), "s\n").expect("secret"),
        |c| c.copy_ignored = vec!["secret.log".to_owned()],
    )
    .await
    .and_chat()
    .await;
    l.at(1);
    assert!(l.chat().clone.join("secret.log").is_file());
    let t = l.done(&[ed(".gitignore", "*.log", "*.tmp"), a(HOOK)]).await;
    is(
        &l,
        &t,
        "approve",
        &[
            "riskyPath:approve[.husky/pre-commit]",
            "copiedPathLeftOut:approve",
        ],
    );
    assert_eq!(files(&l, &t), [".gitignore", HOOK]);
    assert_eq!(reasons(&l.card()), l.floor_of(&t).1);
    let next = l.done(&[m(APP)]).await;
    let card = l.card();
    assert_eq!(reasons(&card), l.floor_of(&t).1);
    assert_eq!(card["taskIds"], json!([t, next]));
    l.audit().await;
}
