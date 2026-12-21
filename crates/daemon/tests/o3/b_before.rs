//! Before the checks (B): T-O3-03 to 10.

use serde_json::{Value, json};
use svapna_protocol::{Escalation, ProjectConfig};

use crate::h::*;

/// git with an identity for the agent's own commits.
const AS_AGENT: &str = "git -c user.name=t -c user.email=t@example.invalid";

/// T-O3-03 (B1, C8): `finish_task` has no result and the chat stays `running` while a check runs; the check is named by then.
#[tokio::test]
async fn t03_the_gate_is_inside_the_call() {
    let g = G::new("t03");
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
    assert_eq!(info(&mut c, &chat.id).await["state"], "running");
    assert_eq!(g.answers(&chat), []);
    let records = g.d.messages(&chat.id);
    let last = records.last().expect("records");
    assert_eq!(last["type"], "gateProgress", "nothing after it: {last}");
    for (key, value) in [("layer", json!("tests")), ("name", json!("w"))] {
        assert_eq!(last[key], value);
    }
    assert_eq!((&last["index"], &last["count"]), (&json!(1), &json!(1)));
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.task_finished(&chat)["checks"], "ran");
    g.audit(&chat, &ev);
}

/// T-O3-03 (B1, P2.5 F2): a call that failed earlier in the turn keeps `finish_task`, and so the gate, from running.
#[tokio::test]
async fn t03_an_unclean_turn_runs_no_gate() {
    let g = G::new("t03b");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![])).await;
    g.d.tt.push_all([
        calls(&[
            wr("src/new.txt", "n\n"),
            ed("src/gone.txt", "x", "y"),
            finish("x"),
        ]),
        say("sorry"),
        say("still sorry"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(
        g.answers(&chat),
        [("notRun".to_owned(), NOT_RUN_EARLIER.to_owned())]
    );
    assert_eq!(g.gates(&chat), Vec::<Value>::new());
    assert!(!g.marked("t"));
    g.audit(&chat, &ev);
}

/// T-O3-04 (B2, O3-A2): a chat whose clone isn't ready closes with no commit and runs no check.
#[tokio::test]
async fn t04_no_ready_clone_runs_no_gate() {
    let g = G::new("t04");
    let mut c = g.d.client().await;
    let mut chats = Vec::new();
    for state in ["readOnly", "failed", "damaged"] {
        chats.push((state, g.chat(&mut c).await));
    }
    g.set(&mut c, &chats[0].1, &cfg(vec![g.mk("t")], vec![g.mk("c")]))
        .await;
    drop(c);
    let ids: Vec<(&str, String)> = chats.iter().map(|(s, c)| (*s, c.id.clone())).collect();
    let g = g
        .restart(|home| {
            for (state, id) in &ids {
                let path = home.join("chats").join(id).join("workspace.json");
                let text = std::fs::read_to_string(&path).expect("workspace");
                let mut record: Value = serde_json::from_str(&text).expect("json");
                record["state"] = json!(state);
                if *state == "readOnly" {
                    record["reason"] = json!("notGit");
                }
                std::fs::write(&path, record.to_string()).expect("write");
            }
        })
        .await;
    let mut c = g.d.client().await;
    for (state, chat) in &chats {
        assert_eq!(ws_state(&g.d, &chat.id), *state);
        g.d.tt.push(fin("x"));
        let ev = g.go(&mut c, chat).await;
        let (_, commit) = closed(&g.d, &chat.id, None, &task_of(&ev), "agent", "done", &[]);
        assert_eq!(commit, None);
        assert_eq!(g.gates(chat), Vec::<Value>::new(), "{state}");
        g.audit(chat, &ev);
    }
    assert!(!g.marked("order"), "{}", g.marked_text("order"));
}

/// T-O3-05 (B3, O3-A1): no change against the start commit, no gate; a change undone, or committed and reverted, counts as none.
#[tokio::test]
async fn t05_no_changes_no_gate() {
    let g = G::new("t05");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![g.mk("c")]))
        .await;
    let rows: [(&str, Vec<Reply>); 4] = [
        ("nothing done", vec![]),
        (
            "undone",
            vec![
                calls(&[ed("src/a.txt", "a2", "A2")]),
                calls(&[ed("src/a.txt", "A2", "a2")]),
            ],
        ),
        (
            "committed and reverted",
            vec![
                calls(&[sh(&format!(
                    "echo x >> src/a.txt; {AS_AGENT} commit -qam one"
                ))]),
                calls(&[sh(&format!("{AS_AGENT} revert --no-edit HEAD"))]),
            ],
        ),
        ("ignored", vec![calls(&[wr("build/out.o", "o\n")])]),
    ];
    for (row, replies) in rows {
        g.d.tt.push_all(replies);
        g.d.tt.push(fin("x"));
        let ev = g.go(&mut c, &chat).await;
        assert_eq!(g.gates(&chat), Vec::<Value>::new(), "{row}");
        let (_, commit) = closed(
            &g.d,
            &chat.id,
            Some(&chat.clone),
            &task_of(&ev),
            "agent",
            "done",
            &[],
        );
        assert_eq!(commit, None, "{row}");
        let last = g.answers(&chat).pop().expect("a result");
        assert_eq!(last, ("ok".to_owned(), NOTHING_CHANGED.to_owned()), "{row}");
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
    assert!(!g.marked("order"));
}

/// T-O3-06 (B3, Z4, P2.2 Q36): an edit that keeps a file's size and time still starts the gate and is committed, and the gate leaves the clone's own index alone.
#[tokio::test]
async fn t06_a_same_size_edit_is_seen() {
    let g = G::new("t06");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w")], vec![])).await;
    let keep = g.at("keep");
    g.begin(
        &mut c,
        &chat,
        vec![
            calls(&[sh(&format!(
                "cp -p src/a.txt {keep}; printf 'a1\\nA2\\na3\\n' > src/a.txt; touch -r {keep} src/a.txt"
            ))]),
            fin("x"),
        ],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let index = chat.clone.join(".git").join("index");
    let before = std::fs::read(&index).expect("index");
    let after = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    g.seams.after_t1(Some(Box::new({
        let (index, after) = (index.clone(), std::sync::Arc::clone(&after));
        move || *after.lock().expect("lock") = std::fs::read(&index).expect("index")
    })));
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(*after.lock().expect("lock"), before, "the clone's index");
    let (_, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &g.task_id(&chat),
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    let commit = commit.expect("commit");
    assert_eq!(
        gout(&chat.clone, &["show", &format!("{commit}:src/a.txt")]),
        "a1\nA2\na3"
    );
    g.audit(&chat, &ev);
}

/// T-O3-07 (B3, Z22, P2.5 C5): when T0 can't be staged no gate starts, the run stops `commitFailed` and nothing is counted.
#[tokio::test]
async fn t07_t0_fails() {
    let g = G::new("t07");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("t"), fail("f")], vec![]))
        .await;
    let held = index_lock(&g.d, &chat.id);
    std::fs::write(&held, "").expect("lock");
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(end_state(&ev)["state"], "stopped");
    assert_eq!(end_state(&ev)["reason"], "commitFailed");
    assert_eq!(of_type(&ev, "error")[0]["kind"], "commitFailed");
    assert_eq!(g.gates(&chat), Vec::<Value>::new());
    assert_eq!(g.answers(&chat).len(), 1);
    assert_eq!(g.answers(&chat)[0].0, "error");
    assert!(!g.marked("t"));
    assert_eq!(recs(&g.d, &chat.id, "taskFinished"), Vec::<Value>::new());
    g.audit(&chat, &ev);
    std::fs::remove_file(&held).expect("unlock");
    g.d.tt.push_all([fin("y"), say("it failed")]);
    let ev = g.go(&mut c, &chat).await;
    let started = recs(&g.d, &chat.id, "gateStarted");
    assert_eq!((started.len(), &started[0]["run"]), (1, &json!(1)));
    let book = g.seams.book().expect("book");
    assert_eq!(book.failed_runs(&g.task_id(&chat)), 1);
    g.audit(&chat, &ev);
}

/// How the config is changed from outside while a task runs.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Out {
    Edited,
    Broken,
    Deleted,
}

/// T-O3-08 (B4, N1, R7, P7, O3-A3): a config changed outside, unreadable or deleted runs no check; the run ends `waiting` with the trailing call answered first.
#[tokio::test]
async fn t08_a_held_config() {
    for out in [Out::Edited, Out::Broken, Out::Deleted] {
        let g = G::new(&format!("t08-{out:?}"));
        let mut c = g.d.client().await;
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![g.mk("old")], vec![])).await;
        let first = std::fs::read_to_string(g.config_file(&chat)).expect("config");
        g.begin(
            &mut c,
            &chat,
            vec![
                calls(&[ed("src/a.txt", "a2", "A2"), sh(&g.waiting("hold"))]),
                calls(&[finish("x"), sh("echo after")]),
            ],
        )
        .await;
        let mut ev = g.started(&mut c, &chat, "hold").await;
        let file = g.config_file(&chat);
        match out {
            Out::Edited => {
                std::fs::write(&file, first.replace("old", "new")).expect("edit");
            }
            Out::Broken => std::fs::write(&file, "v = [").expect("break"),
            Out::Deleted => std::fs::remove_file(&file).expect("delete"),
        }
        g.release("hold");
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(g.d.tt.remaining(), 0);
        assert!(!g.marked("order"), "{out:?}");
        assert_eq!(g.gates(&chat), Vec::<Value>::new(), "{out:?}");
        assert_eq!(g.answers(&chat), [("error".to_owned(), HELD.to_owned())]);
        let records = g.d.messages(&chat.id);
        let tail: Vec<&Value> = records.iter().rev().take(3).collect();
        assert_eq!(tail[0]["type"], "taskState");
        assert_eq!(tail[0]["state"], "waiting");
        assert!(tail[0].get("reason").is_none(), "{}", tail[0]);
        assert_eq!(tail[1]["name"], "run_shell");
        assert_eq!(tail[1]["modelCopy"]["message"], NOT_RUN_FINISHING);
        assert_eq!(tail[2]["gate"], "held", "R7's mark");
        assert_eq!(
            tail[2]["display"],
            "checks waiting: project settings need attention"
        );
        let got = c.call("chat.get", json!({ "chatId": chat.id })).await;
        assert!(got.get("result").is_some(), "{got}");
        assert!(
            !got.to_string().contains("\"gate\":\"held\""),
            "stored only"
        );
        let state = if out == Out::Broken {
            "unreadable"
        } else {
            "changedOutside"
        };
        let told = c
            .notes
            .iter()
            .any(|n| n["method"] == "projectConfig.status" && n["params"]["state"] == state);
        assert!(told, "O1 P4: {:#?}", c.notes);
        let shown = info(&mut c, &chat.id).await;
        assert_eq!(shown["openTask"], true, "{shown}");
        g.audit(&chat, &ev);

        if out == Out::Broken {
            std::fs::write(&file, first.replace("old", "new")).expect("mend");
        }
        g.acknowledge(&mut c, &chat).await;
        g.d.tt.push(fin("again"));
        let ev = g.go(&mut c, &chat).await;
        assert_eq!(end_state(&ev)["state"], "finished");
        assert!(!g.marked("old"), "{out:?}");
        assert_eq!(g.marked("new"), out != Out::Deleted, "{out:?}");
        if out == Out::Deleted {
            let mut gate = g.mirror(&chat);
            for key in ["review", "surface", "testFilesAtStart"] {
                let had = gate.as_object_mut().and_then(|m| m.remove(key));
                assert!(had.is_some(), "O6 D2, I5: {key}");
            }
            assert_eq!(gate, json!({ "ran": false }));
        } else {
            assert_eq!(g.mirror(&chat)["failedRuns"], 0);
        }
        g.audit(&chat, &ev);
    }
}

/// T-O3-08 (B4, M1, O3-A3): Mark done while the config is held closes the task and runs no check.
#[tokio::test]
async fn t08_mark_done_while_held() {
    let g = G::new("t08m");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("old")], vec![])).await;
    std::fs::write(g.config_file(&chat), "v = [").expect("break");
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    g.audit(&chat, &ev);
    let (r, _) = act_read(&mut c, "markDone", &chat.id).await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    closed(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &g.task_id(&chat),
        "user",
        "done",
        &[("src/a.txt", "modified")],
    );
    assert!(!g.marked("order"));
}

/// T-O3-09 (B5, H1, O3-A4, O5 G2): no check and no criteria means no gate run; criteria alone, or a constraint alone, run alone.
#[tokio::test]
async fn t09_nothing_to_run() {
    let g = G::new("t09");
    let mut c = g.d.client().await;
    for (row, config) in [("no file", None), ("no checks", Some(cfg(vec![], vec![])))] {
        let chat = g.chat(&mut c).await;
        if let Some(config) = &config {
            g.set(&mut c, &chat, config).await;
        }
        let ev = g.task(&mut c, &chat, []).await;
        assert_eq!(g.gates(&chat), Vec::<Value>::new(), "{row}");
        closed(
            &g.d,
            &chat.id,
            Some(&chat.clone),
            &task_of(&ev),
            "agent",
            "done",
            &[("src/a.txt", "modified")],
        );
        g.audit(&chat, &ev);
    }
    let chat = g.chat(&mut c).await;
    let criteria = ProjectConfig {
        criteria: "does it".to_owned(),
        ..ProjectConfig::default()
    };
    g.set(&mut c, &chat, &criteria).await;
    let ev = g.task(&mut c, &chat, [say("DONE")]).await;
    let layers = &g.finished(&chat)[0]["layers"];
    assert_eq!(layers.as_array().map(Vec::len), Some(1), "{layers}");
    assert_eq!(layers[0]["layer"], "completion", "{layers}");
    assert_eq!(layers[0]["state"], "passed", "{layers}");
    assert_eq!(g.task_finished(&chat)["checks"], "ran");
    g.audit(&chat, &ev);
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![], vec![g.mk("c")])).await;
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(
        fixed(&g.finished(&chat)[0]["layers"]),
        json!([layer(
            "constraints",
            "passed",
            &[check_end("c", "passed", Some(0))]
        )])
    );
    assert!(g.marked("c"));
    g.audit(&chat, &ev);
}

/// T-O3-09 (B5, O3-Q5, P1, Z18): a task with an earlier failed run that then has nothing to run closes with `ran` and that failed run.
#[tokio::test]
async fn t09_nothing_to_run_after_a_failure() {
    let g = G::new("t09f");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![ex("f", 4)], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    let ev = g.retry(&mut c, &chat, &cfg(vec![], vec![]), false).await;
    assert_eq!(recs(&g.d, &chat.id, "gateStarted").len(), 1);
    let done = g.task_finished(&chat);
    assert_eq!(done["checks"], "ran");
    assert_eq!(
        fixed(&done["gate"]),
        json!({
            "runs": 1, "failedRuns": 1, "last": "failed",
            "layers": [layer("tests", "failed", &[check_end("f", "failed", Some(4))])],
            "changedByChecks": [], "surface": null,
        })
    );
    g.audit(&chat, &ev);
}

/// T-O3-10 (B6, D2, Z12): a run keeps the config it started with; the next one takes the change.
#[tokio::test]
async fn t10_one_snapshot_per_run() {
    let g = G::new("t10");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), g.mk("b")], vec![]))
        .await;
    let first = g.config_hash(&chat);
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    let next = ProjectConfig {
        gate_retries: 0,
        escalation: Escalation::ShowPlan,
        ..cfg(vec![g.mk("z")], vec![])
    };
    g.set(&mut c, &chat, &next).await;
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.marked_text("order"), "b\n");
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;
    g.d.tt
        .push_all([calls(&[ed("src/a.txt", "a3", "A3")]), fin("y")]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(g.marked_text("order"), "b\nz\n");
    let started = recs(&g.d, &chat.id, "gateStarted");
    assert_eq!(started[0]["configHash"], first);
    assert_eq!(started[0]["gateRetries"], 2);
    assert_eq!(started[1]["configHash"], g.config_hash(&chat));
    assert_eq!(started[1]["gateRetries"], 0);
    assert_eq!(started[1]["escalation"], "showPlan");
    g.audit(&chat, &ev);
}

/// T-O3-10 (B6, B4): an edit from outside during a run lets the run finish and holds the next one.
#[tokio::test]
async fn t10_an_outside_edit_holds_the_next_run() {
    let g = G::new("t10o");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), ex("f", 1)], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x"), fin("y")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    std::fs::write(g.config_file(&chat), "v = 1\n").expect("edit");
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    let answers = g.answers(&chat);
    assert_eq!(answers.len(), 2);
    assert!(answers[0].1.contains("exit code 1"), "{answers:?}");
    assert_eq!(answers[1].1, HELD);
    assert_eq!(g.finished(&chat).len(), 1);
    g.audit(&chat, &ev);
}
