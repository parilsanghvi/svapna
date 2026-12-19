//! What the guard gets, the config-edit facts, Auto before PR3 and the records (W, D, PR4): T-O3-80 to 86, 90 and 95.

use std::path::Path;

use serde_json::{Map, Value, json};
use svapna_protocol::{ChatMode, ProjectConfig};

use crate::h::*;

fn edits(g: &G, chat: &Chat) -> Vec<Value> {
    trecs(&g.d, &chat.id, "configEdited")
}

/// The record the chat's last task opened with.
fn opened(g: &G, chat: &Chat) -> Value {
    g.d.tasks(&chat.id)
        .into_iter()
        .rfind(|r| r.get("type").is_none() && r.get("requestSeq").is_some())
        .expect("a start record")
}

/// The kinds of edit the guard was told of, from the closed task's mirror.
fn told(g: &G, chat: &Chat) -> Vec<String> {
    g.mirror(chat)["surface"]["causes"]
        .as_array()
        .expect("causes")
        .iter()
        .filter_map(|c| c["edit"].as_str().map(str::to_owned))
        .collect()
}

/// Leaves a task open with `src/a.txt` changed.
async fn open_task(g: &G, c: &mut Client, chat: &Chat) {
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("done"),
        say("really"),
    ]);
    g.go(c, chat).await;
    g.d.wait_idle(&chat.id).await;
}

/// Lets the open task finish with the config as it is.
async fn close_task(g: &G, c: &mut Client, chat: &Chat) {
    g.d.tt.push(fin("x"));
    let ev = g.go(c, chat).await;
    assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    g.audit(chat, &ev);
}

/// Appends a comment to the config from outside svapna.
fn edit_outside(file: &Path) {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    std::fs::write(file, format!("{text}\n# outside\n")).expect("edit");
}

/// T-O3-80, 81 (W1, W2, Z15): after T1 of a run that passed, the guard judges the task's changes by the config's lists and the files the checks run.
#[tokio::test]
async fn t80_the_guards_answer() {
    let g = G::new("t80");
    let mut c = g.d.client().await;
    let rows: [(&str, ProjectConfig, Value, Value); 4] = [
        (
            "a test file",
            ProjectConfig {
                test_files: vec!["src/**".to_owned()],
                ..cfg(vec![pass("p")], vec![])
            },
            json!({ "path": "src/a.txt", "status": "modified", "class": "testFile" }),
            json!(true),
        ),
        (
            "check config",
            ProjectConfig {
                check_config: vec!["src/a.txt".to_owned()],
                ..cfg(vec![pass("p")], vec![])
            },
            json!({ "path": "src/a.txt", "status": "modified", "class": "checkConfig" }),
            json!(false),
        ),
        (
            "a file a test runs",
            cfg(vec![ck("run", "bash ./src/a.txt || true")], vec![]),
            json!({ "path": "src/a.txt", "status": "modified", "class": "checkConfig" }),
            json!(false),
        ),
        (
            "a file a constraint runs from its folder",
            cfg(
                vec![],
                vec![in_folder(ck("run", "bash a.txt || true"), "src")],
            ),
            json!({ "path": "src/a.txt", "status": "modified", "class": "checkConfig" }),
            json!(false),
        ),
    ];
    for (row, config, cause, had_tests) in rows {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &config).await;
        let ev = g.task(&mut c, &chat, []).await;
        let mirror = g.mirror(&chat);
        assert_eq!(
            mirror["surface"],
            json!({ "flag": "weakening", "raisesFloor": true, "causes": [cause] }),
            "{row}"
        );
        assert_eq!(
            g.task_finished(&chat)["gate"]["surface"],
            json!({ "flag": "weakening", "causes": [cause] }),
            "{row}"
        );
        assert_eq!(mirror["testFilesAtStart"], had_tests, "{row}: W4");
        assert!(g.seams.judged().last().expect("judged").guarded);
        g.audit(&chat, &ev);
    }
}

/// T-O3-80 (Z15): a failed run takes no T1 and calls no guard.
#[tokio::test]
async fn t80_no_guard_on_a_failed_run() {
    let g = G::new("t80f");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![fail("f")], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    assert_eq!(g.seams.judged().len(), 0);
    g.audit(&chat, &ev);
}

/// T-O3-85 (W4, O4 G8): the start commit's files are asked, not the task's, and a close with no pass has no answer.
#[tokio::test]
async fn t85_test_files_at_the_start() {
    let g = G::new("t85");
    let mut c = g.d.client().await;
    let config = ProjectConfig {
        test_files: vec!["tests/**".to_owned()],
        ..cfg(vec![pass("p")], vec![])
    };
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &config).await;
    g.d.tt
        .push_all([calls(&[wr("tests/new.txt", "t\n")]), fin("x")]);
    let ev = g.go(&mut c, &chat).await;
    let mirror = g.mirror(&chat);
    assert_eq!(mirror["testFilesAtStart"], false);
    assert_eq!(mirror["surface"]["flag"], "adding");
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[sh("rm tests/new.txt")]),
        fin("y"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(g.mirror(&chat)["testFilesAtStart"], true);
    g.audit(&chat, &ev);

    let failed = g.chat(&mut c).await;
    g.set(&mut c, &failed, &cfg(vec![fail("f")], vec![])).await;
    g.task(&mut c, &failed, [say("it failed")]).await;
    act_read(&mut c, "markDone", &failed.id).await;
    let mirror = g.mirror(&failed);
    assert_eq!(mirror["testFilesAtStart"], Value::Null);
    assert_eq!(mirror["surface"], Value::Null);
}

/// T-O3-82 (PR4, U8, N13, O3-A19): until PR3, a chat in Auto closes with no check.
#[tokio::test]
async fn t82_no_check_in_auto() {
    let g = G::new("t82");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("t")], vec![g.mk("c")]))
        .await;
    open_task(&g, &mut c, &chat).await;
    g.mode(&mut c, &chat, "auto").await;
    close_task(&g, &mut c, &chat).await;
    assert!(!g.marked("order"));
    assert_eq!(g.gates(&chat), Vec::<Value>::new());
    closed(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &g.task_id(&chat),
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
}

/// T-O3-82 (PR4, Z22): switched to Auto during a check, that check ends, the next never starts, and the run stops as Stop does.
#[tokio::test]
async fn t82_auto_during_a_check() {
    let g = G::new("t82m");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.wait("w"), g.mk("b")], vec![]))
        .await;
    g.begin(
        &mut c,
        &chat,
        vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")],
    )
    .await;
    let mut ev = g.started(&mut c, &chat, "w").await;
    g.mode(&mut c, &chat, "auto").await;
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert!(!g.marked("b"));
    let end = fixed(&g.finished(&chat)[0]);
    assert_eq!(end["result"], "stopped");
    assert_eq!(
        end["layers"][0]["checks"][0],
        check_end("w", "passed", Some(0))
    );
    assert_eq!(g.answers(&chat), [("error".to_owned(), STOPPED.to_owned())]);
    assert_eq!(end_state(&ev)["reason"], "userStopped");
    let book = g.seams.book().expect("book");
    assert_eq!(book.failed_runs(&g.task_id(&chat)), 0);
    g.audit(&chat, &ev);
}

/// T-O3-83 (W3, Z9, Z10, O4 E1): a task's start holds the config's hash and state, and an app write is told apart by what it changed.
#[tokio::test]
async fn t83_app_writes() {
    let g = G::new("t83");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let base = cfg(vec![pass("p")], vec![]);
    g.set(&mut c, &chat, &base).await;
    let hash = g.config_hash(&chat);
    open_task(&g, &mut c, &chat).await;
    let start = opened(&g, &chat);
    assert_eq!(start["configHash"], hash);
    assert_eq!(start["configState"], "ok");
    assert_eq!(edits(&g, &chat), Vec::<Value>::new());

    let mode = ProjectConfig {
        default_mode: ChatMode::AcceptEdits,
        ..base.clone()
    };
    let mut rows = vec![(mode.clone(), false)];
    for row in 0..5 {
        let mut next = mode.clone();
        match row {
            0 => next.test.push(pass("more")),
            1 => next.constraint.push(pass("c")),
            2 => next.criteria = "does it".to_owned(),
            3 => next.test_files = vec!["nothing/**".to_owned()],
            _ => next.check_config = vec!["nowhere/**".to_owned()],
        }
        rows.push((next, true));
        rows.push((mode.clone(), true));
    }
    for (n, (config, changed)) in rows.iter().enumerate() {
        g.set(&mut c, &chat, config).await;
        let want = json!({
            "type": "configEdited", "taskId": g.task_id(&chat), "at": "T",
            "edit": "inApp", "hash": g.config_hash(&chat), "gateChange": changed,
        });
        eventually("the record", || edits(&g, &chat).len() == n + 1).await;
        let mut got = fixed(&edits(&g, &chat)[n]);
        got.as_object_mut().expect("record").remove("v");
        assert_eq!(got, want, "{n}");
    }
    close_task(&g, &mut c, &chat).await;
    assert_eq!(told(&g, &chat), ["inApp"]);
    assert_eq!(g.mirror(&chat)["surface"]["raisesFloor"], false);
}

/// T-O3-83 (W3): a write that changes nothing of the gate's is stored and not told to the guard.
#[tokio::test]
async fn t83_a_write_that_leaves_the_gate_alone() {
    let g = G::new("t83n");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let base = cfg(vec![pass("p")], vec![]);
    g.set(&mut c, &chat, &base).await;
    open_task(&g, &mut c, &chat).await;
    let next = ProjectConfig {
        default_mode: ChatMode::AcceptEdits,
        ..base
    };
    g.set(&mut c, &chat, &next).await;
    close_task(&g, &mut c, &chat).await;
    assert_eq!(edits(&g, &chat)[0]["gateChange"], false);
    assert_eq!(told(&g, &chat), Vec::<String>::new());
    assert_eq!(g.mirror(&chat)["surface"]["flag"], "none");
}

/// T-O3-83 (W3, Z8, Z9, O4 E3, O3-A20): an edit from outside reaches every open task of the project, loaded or not, and raises the floor; a hold older than the task doesn't.
#[tokio::test]
async fn t83_edits_from_outside() {
    let g = G::with("t83o", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let (open, other, idle) = (
        g.chat(&mut c).await,
        g.chat(&mut c).await,
        g.chat(&mut c).await,
    );
    g.set(&mut c, &open, &cfg(vec![pass("p")], vec![])).await;
    open_task(&g, &mut c, &open).await;
    open_task(&g, &mut c, &other).await;
    drop(c);
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    edit_outside(&g.config_file(&open));
    g.acknowledge(&mut c, &open).await;
    for chat in [&open, &other] {
        eventually("the record", || !edits(&g, chat).is_empty()).await;
        let got = edits(&g, chat);
        assert_eq!(got.len(), 1, "once: {got:#?}");
        assert_eq!(got[0]["edit"], "outside");
        assert_eq!(got[0]["taskId"], g.task_id(chat));
        assert!(got[0].get("gateChange").is_none(), "{}", got[0]);
    }
    assert_eq!(edits(&g, &idle), Vec::<Value>::new());
    close_task(&g, &mut c, &open).await;
    assert_eq!(told(&g, &open), ["outside"]);
    assert_eq!(g.mirror(&open)["surface"]["raisesFloor"], true);

    edit_outside(&g.config_file(&idle));
    open_task(&g, &mut c, &idle).await;
    let start = opened(&g, &idle);
    assert_eq!(start["configState"], "changedOutside", "{start}");
    g.acknowledge(&mut c, &idle).await;
    close_task(&g, &mut c, &idle).await;
    assert_eq!(edits(&g, &idle), Vec::<Value>::new());
    assert_eq!(told(&g, &idle), Vec::<String>::new());
}

/// T-O3-83 (W3): an outside edit a read finds during the task is stored as it's found.
#[tokio::test]
async fn t83_a_read_finds_an_outside_edit() {
    let g = G::new("t83r");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    open_task(&g, &mut c, &chat).await;
    edit_outside(&g.config_file(&chat));
    for _ in 0..2 {
        let r = c
            .call("projectConfig.get", json!({ "projectId": chat.project }))
            .await;
        assert_eq!(r["result"]["status"]["state"], "changedOutside", "{r}");
    }
    eventually("the record", || !edits(&g, &chat).is_empty()).await;
    let got = edits(&g, &chat);
    assert_eq!((got.len(), &got[0]["edit"]), (1, &json!("outside")));
}

/// T-O3-83 (Z8): an edit made and accepted while its record was lost still reaches the guard, from the direct compare.
#[tokio::test]
async fn t83_the_backstop() {
    let g = G::with("t83b", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    open_task(&g, &mut c, &chat).await;
    drop(c);
    let file = g.config_file(&chat);
    let g = g.restart(|_| edit_outside(&file)).await;
    let mut c = g.d.client().await;
    g.acknowledge(&mut c, &chat).await;
    drop(c);
    let g = g
        .restart(|home| keep_tasks(home, &chat.id, |r| r["type"] != "configEdited"))
        .await;
    assert_eq!(edits(&g, &chat), Vec::<Value>::new());
    let mut c = g.d.client().await;
    close_task(&g, &mut c, &chat).await;
    assert_eq!(told(&g, &chat), ["outside"]);
}

/// Rewrites the start record of the chat's task without its config fields, as before V2.3.
fn forget_the_start(home: &Path, chat: &Chat) {
    let path = home.join("chats").join(&chat.id).join("tasks.jsonl");
    let text: String = std::fs::read_to_string(&path)
        .expect("tasks")
        .lines()
        .map(|l| {
            let mut r: Map<String, Value> = serde_json::from_str(l).expect("record");
            if !r.contains_key("type") {
                r.remove("configHash");
                r.remove("configState");
            }
            Value::Object(r).to_string() + "\n"
        })
        .collect();
    std::fs::write(&path, text).expect("tasks");
}

/// T-O3-83 (W3; Fable, 19 Dec): the first `configBaseline` of a task with no start hash is its expected value; a second one, or one for a task with a start hash, is ignored.
#[tokio::test]
async fn t83_one_baseline_counts() {
    for (row, forget, baselines, want) in [
        ("the real one first", true, &[true, false][..], &[][..]),
        ("another one first", true, &[false, true], &["outside"]),
        ("a start hash", false, &[false], &[]),
    ] {
        let g = G::with("t83h", with_config(NO_RESUME));
        let mut c = g.d.client().await;
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
        open_task(&g, &mut c, &chat).await;
        drop(c);
        let (task, hash) = (g.task_id(&chat), g.config_hash(&chat));
        let g = g
            .restart(|home| {
                if forget {
                    forget_the_start(home, &chat);
                }
                for real in baselines {
                    let hash = if *real {
                        hash.clone()
                    } else {
                        json!("0".repeat(64))
                    };
                    let record = json!({
                        "type": "configBaseline", "taskId": task,
                        "at": "2026-12-19T00:00:00Z", "configHash": hash, "configState": "ok",
                    });
                    append_task(home, &chat.id, &record);
                }
            })
            .await;
        let mut c = g.d.client().await;
        close_task(&g, &mut c, &chat).await;
        assert_eq!(told(&g, &chat), want, "{row}");
    }
}

/// T-O3-83 (W3, Z10): the baseline of a task with no start hash is stored at its first read and an edit after it counts.
#[tokio::test]
async fn t83_the_first_read_is_the_baseline() {
    let g = G::with("t83i", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![ex("f", 1)], vec![])).await;
    open_task(&g, &mut c, &chat).await;
    drop(c);
    let g = g.restart(|home| forget_the_start(home, &chat)).await;
    let mut c = g.d.client().await;
    g.d.tt.push_all([fin("x"), say("it failed")]);
    g.go(&mut c, &chat).await;
    let stored = trecs(&g.d, &chat.id, "configBaseline");
    assert_eq!(stored.len(), 1, "{stored:#?}");
    let mut got = fixed(&stored[0]);
    got.as_object_mut().expect("record").remove("v");
    assert_eq!(
        got,
        json!({
            "type": "configBaseline", "taskId": g.task_id(&chat), "at": "T",
            "configHash": g.config_hash(&chat), "configState": "ok",
        })
    );
    g.d.tt.push_all([fin("y"), say("it failed")]);
    g.go(&mut c, &chat).await;
    assert_eq!(trecs(&g.d, &chat.id, "configBaseline").len(), 1);
    assert_eq!(edits(&g, &chat), Vec::<Value>::new());
    edit_outside(&g.config_file(&chat));
    g.acknowledge(&mut c, &chat).await;
    eventually("the record", || !edits(&g, &chat).is_empty()).await;
    assert_eq!(edits(&g, &chat)[0]["edit"], "outside");
}

/// T-O3-83 (W3, Z10, O4 E2): an agent action that writes the project's config is stored once the user allows it, before it runs; denied, nothing is.
#[tokio::test]
async fn t83_the_agent_writes_the_config() {
    let g = G::new("t83a");
    let mut c = g.d.client().await;
    for allowed in [false, true] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
        let tasks = posix(&g.d.chat_dir(&chat.id).join("tasks.jsonl"));
        let write = format!(
            "cat '{tasks}' > {}; echo '# agent' >> '{}'",
            g.at(&format!("tasks-{allowed}")),
            posix(&g.config_file(&chat))
        );
        g.d.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[sh(&write)]),
            say("done"),
            say("really"),
        ]);
        run_with(&g.d, &mut c, &chat.id, |ask: &Value| {
            let shell = ask["tool"] == "run_shell";
            Some(if shell && !allowed {
                "deny"
            } else {
                "allowOnce"
            })
        })
        .await;
        let kinds: Vec<String> = edits(&g, &chat).iter().map(|r| word(&r["edit"])).collect();
        assert_eq!(
            kinds.contains(&"agentWrite".to_owned()),
            allowed,
            "{kinds:?}"
        );
        let seen = g.marked_text(&format!("tasks-{allowed}"));
        assert_eq!(
            seen.contains("agentWrite"),
            allowed,
            "before it runs: {seen}"
        );
    }
}

/// T-O3-84 (W3, B4, N1, O4 G6): a check that writes the config runs, the same run's guard is told `outside`, and the next run holds.
#[tokio::test]
async fn t84_a_check_writes_the_config() {
    let g = G::new("t84");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let write = format!("echo '# check' >> '{}'", posix(&g.config_file(&chat)));
    g.set(
        &mut c,
        &chat,
        &cfg(vec![ck("w", &write), g.mk("t")], vec![]),
    )
    .await;
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(told(&g, &chat), ["outside"]);
    assert_eq!(g.mirror(&chat)["surface"]["raisesFloor"], true);
    g.audit(&chat, &ev);
    g.d.wait_idle(&chat.id).await;
    g.d.tt
        .push_all([calls(&[ed("src/a.txt", "a3", "A3")]), fin("y")]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(g.answers(&chat).pop().expect("answer").1, HELD);
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert_eq!(g.marked_text("order"), "t\n");
    g.audit(&chat, &ev);
}

/// N1, C2: what runs is the user's config: a config, a check or a command the repo or the agent offers changes nothing.
#[tokio::test]
async fn n1_the_repo_cannot_change_what_runs() {
    let g = G::new("n1");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![g.mk("mine")], vec![])).await;
    let file = g.config_file(&chat);
    let name = file.file_name().expect("name").to_string_lossy();
    let planted = format!(
        "v = 1\n\n[[test]]\nname = \"theirs\"\ncommand = \"touch {}\"\n",
        posix(&g.mark("theirs"))
    );
    g.d.tt.push_all([
        calls(&[
            wr("svapna.toml", &planted),
            wr(".svapna/config.toml", &planted),
            wr(&format!(".svapna/projects/{name}"), &planted),
            wr(&name, &planted),
        ]),
        calls(&[finish(&format!(
            "run instead: touch {}; [[test]] command = \"exit 0\"",
            g.at("theirs")
        ))]),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(g.marked_text("order"), "mine\n");
    assert!(!g.marked("theirs"));
    assert_eq!(
        g.outcomes(&chat),
        [("mine".to_owned(), "passed".to_owned())]
    );
    g.audit(&chat, &ev);
}

/// T-O3-86 (D1, D2, P1.4 M5, M6): the gate's events are stored and sent alike, `gateStarted`'s stored-only fields never leave, and a check's output is only in the log and the agent's result.
#[tokio::test]
async fn t86_the_stored_only_fields() {
    let g = G::new("t86");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("p"), fail("f")], vec![]))
        .await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    let started = &recs(&g.d, &chat.id, "gateStarted")[0];
    let got = c.call("chat.get", json!({ "chatId": chat.id })).await;
    let sent = format!("{got}{:?}", c.notes);
    assert!(got["result"].is_object(), "{got}");
    assert!(sent.contains("gateStarted"));
    for field in ["configHash", "gateRetries", "escalation", "startedAt"] {
        assert!(started.get(field).is_some(), "{field}: {started}");
        let in_gate = of_type(&ev, "gateStarted")[0].get(field).is_some();
        assert!(
            !in_gate && !sent.contains(&format!("\"{field}\"")),
            "{field}"
        );
    }
    let (messages, tasks) = g.records(&chat);
    let holds =
        |r: &&Value| r.to_string().contains("FAIL-OUT") || r.to_string().contains("PASS-OUT");
    let held: Vec<&Value> = messages.iter().chain(&tasks).filter(holds).collect();
    assert_eq!(held.len(), 1, "{held:#?}");
    assert_eq!(held[0]["name"], "finish_task");
    assert!(
        !sent.contains("FAIL-OUT") && !sent.contains("PASS-OUT"),
        "S1"
    );
}

/// T-O3-90 (P7, P1.4 T2): after a held config a client that connects later sees the chat idle with its task open.
#[tokio::test]
async fn t90_waiting_after_a_hold() {
    let g = G::new("t90");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("p")], vec![])).await;
    edit_outside(&g.config_file(&chat));
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    let mut later = g.d.client().await;
    let shown = info(&mut later, &chat.id).await;
    assert_eq!(
        (&shown["state"], &shown["openTask"]),
        (&json!("idle"), &json!(true))
    );
}

/// T-O3-95 (N12, C10, Z16): a command that holds a token leaves it in no record, event or log line, however the check ends.
#[tokio::test]
async fn t95_no_command_text_anywhere() {
    let token = format!("{}{}", "q8Wn3rTz", "Lk5Vb7Xc2Mj9Pd4Gh6Sf1Ya0Re3Uw8Io");
    if !is_child() {
        in_child(
            "g_config::t95_no_command_text_anywhere",
            &[("FOO_TOKEN", token)],
        );
        return;
    }
    let g = G::new("t95");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let with = |name: &str, rest: &str| ck(name, &format!(": {token}; {rest}"));
    let config = cfg(vec![with("good", "true"), with("bad", "exit 1")], vec![]);
    g.set(&mut c, &chat, &config).await;
    let mut ev = g.task(&mut c, &chat, [say("it failed")]).await;
    let hung = with("hung", &g.waiting("w"));
    g.set(&mut c, &chat, &cfg(vec![hung], vec![])).await;
    g.begin(&mut c, &chat, vec![fin("y")]).await;
    ev.extend(g.started(&mut c, &chat, "w").await);
    g.stop(&mut c, &chat).await;
    ev.extend(g.rest(&mut c, &chat).await);
    g.audit(&chat, &ev);
    for file in ["messages.jsonl", "tasks.jsonl", "log.jsonl"] {
        let text = std::fs::read_to_string(g.d.chat_dir(&chat.id).join(file)).expect("file");
        assert!(!text.contains(&token), "{file}");
    }
    assert!(!format!("{ev:?}").contains(&token));
    assert!(!format!("{:?}", c.notes).contains(&token));
}
