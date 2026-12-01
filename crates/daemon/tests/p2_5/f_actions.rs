//! Stop, Mark done, Close task and Discard (X1 to X7): T-P2.5-31 to 40.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::c_close::stopped_task;
use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// T-P2.5-31: a Stop during a running command keeps P1.5's behaviour (the command's result "interrupted by the user", the task open and `stopped`, nothing committed or reset); the next message continues the task and its commit holds the work from before and after the Stop (X1, P2.5-A5, P2.3 K1, P1.5 S2 to S5, O1).
#[tokio::test]
async fn t31_stop_then_continue() {
    let w = world("t31");
    let d = start(&w, "p25-t31", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let s = tip(&clone);
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[sh("echo part > p.txt && sleep 60")]),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    let t = r["result"]["taskId"].as_str().expect("t").to_owned();
    loop {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(&mut c, &chat, &n["event"], "allowOnce").await;
        }
        if clone.join("p.txt").exists() {
            break;
        }
    }
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    loop {
        let n = c
            .chat_event(&chat, Duration::from_secs(30))
            .await
            .expect("stop");
        if n["event"]["type"] == "taskState" && n["event"]["state"] == "stopped" {
            assert_eq!(n["event"]["reason"], "userStopped");
            break;
        }
    }
    let rs = results_of(&d, &chat);
    let shr = rs.iter().find(|r| r.0 == "run_shell").expect("sh");
    assert_eq!(shr.1, "error");
    assert!(
        shr.2.contains("interrupted by the user") || shr.2.contains("stopped by the user"),
        "{shr:?}"
    );
    assert_eq!(tip(&clone), s, "X1: nothing committed");
    assert!(clone.join("p.txt").exists(), "X1: nothing reset");
    assert!(trecs(&d, &chat, "finished").is_empty());
    d.tt.push_all([calls(&[ed("src/b.txt", "b2", "B2")]), fin("both")]);
    let r = d.send(&mut c, &chat, "go on").await;
    assert_eq!(
        r["result"]["taskId"],
        t.as_str(),
        "O1: the stopped task continues"
    );
    let _ = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(trecs(&d, &chat, "continued").len(), 1);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[
            ("src/a.txt", "modified"),
            ("src/b.txt", "modified"),
            ("p.txt", "added"),
        ],
    );
}

/// T-P2.5-32: Mark done closes a waiting task, a user-stopped one and a quota-stopped one as `user`, `done`; afterwards `chat.resume` is refused (X2, P2.5-A7, X5, Q28).
#[tokio::test]
async fn t32_mark_done() {
    let w = world("t32");
    let d = start(&w, "p25-t32", &Opts::default());
    let mut c = d.client().await;
    for row in ["a", "b", "c"] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let t = match row {
            "a" => {
                d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
                task_of(&go(&d, &mut c, &chat).await)
            }
            "b" => stopped_task(&d, &mut c, &chat, &[wr("one.txt", "1")]).await,
            _ => {
                d.tt.push_all([
                    calls(&[wr("one.txt", "1")]),
                    Reply::fixture("synthetic-429-per-day"),
                ]);
                let ev = go(&d, &mut c, &chat).await;
                assert_eq!(ev.last().expect("e").1["reason"], "quotaExhausted");
                task_of(&ev)
            }
        };
        let (r, _) = act_read(&mut c, "markDone", &chat).await;
        let x = r["result"]["commit"].as_str().expect("commit").to_owned();
        assert_eq!(r["result"]["taskId"], t.as_str());
        let (_, commit) = closed(
            &d,
            &chat,
            Some(&clone),
            &t,
            "user",
            "done",
            &[("one.txt", "added")],
        );
        assert_eq!(commit, Some(x.clone()));
        assert_eq!(message(&clone, &x).lines().next(), Some("Task marked done"));
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&r), Some("notResumable"), "{row}: {r}");
    }
}

/// T-P2.5-33: Close task commits a stopped task's edits and labels it `abandoned`; also on a waiting task, with no change, and after K2 stopped the run (X3, P2.5-A3, P2.4 L6).
#[tokio::test]
async fn t33_close_task() {
    let w = world("t33");
    let d = start(&w, "p25-t33", &Opts::default());
    let mut c = d.client().await;
    for row in ["a", "b", "c", "d"] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let (t, files): (String, Vec<(&str, &str)>) = match row {
            "a" => (
                stopped_task(
                    &d,
                    &mut c,
                    &chat,
                    &[wr("one.txt", "1"), ed("src/a.txt", "a2", "A2")],
                )
                .await,
                vec![("one.txt", "added"), ("src/a.txt", "modified")],
            ),
            "b" => {
                d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
                (
                    task_of(&go(&d, &mut c, &chat).await),
                    vec![("one.txt", "added")],
                )
            }
            "c" => {
                d.tt.push(say("x"));
                (task_of(&go(&d, &mut c, &chat).await), vec![])
            }
            _ => {
                d.tt.push_all([
                    calls(&[wr("one.txt", "1")]),
                    one("read_file", &json!({ "path": "missing" })),
                    one("read_file", &json!({ "path": "missing" })),
                    one("read_file", &json!({ "path": "missing" })),
                ]);
                let ev = go(&d, &mut c, &chat).await;
                assert_eq!(ev.last().expect("e").1["reason"], "repeatedToolFailure");
                (task_of(&ev), vec![("one.txt", "added")])
            }
        };
        let (r, _) = act_read(&mut c, "close", &chat).await;
        assert_eq!(r["result"]["taskId"], t.as_str(), "{row}: {r}");
        let (_, commit) = closed(&d, &chat, Some(&clone), &t, "user", "abandoned", &files);
        assert_eq!(commit.is_some(), !files.is_empty(), "{row}");
        if let Some(x) = commit {
            assert_eq!(
                message(&clone, &x).lines().next(),
                Some("Task closed as abandoned")
            );
        }
    }
}

/// T-P2.5-34: Discard on a chat's first task restores the copied-in changes, removes the task's new files and folds away its commits, keeps ignored files, and is recorded neutrally; the chat is idle and offers no resume (X4, P2.5-A4, P2.2 D1, M4).
#[tokio::test]
async fn t34_discard_first_task() {
    let w = world("t34");
    user_changes(&w);
    let d = start(&w, "p25-t34", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let b0 = baseline(&d, &chat);
    let git = "git -c user.name=t -c user.email=t@example.invalid";
    let t = stopped_task(
        &d,
        &mut c,
        &chat,
        &[
            ed("src/a.txt", "a1-user", "a1-agent"),
            wr("src/new.txt", "n"),
            sh("rm notes.txt"),
            wr("build/cache.o", "o"),
            sh(&format!("{git} commit -qam x")),
        ],
    )
    .await;
    assert_ne!(tip(&clone), b0, "the agent committed");
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert_eq!(r["result"], json!({ "taskId": t }), "{r}");
    let rec = discarded(
        &d,
        &chat,
        &clone,
        &t,
        &[
            ("notes.txt", "deleted"),
            ("src/a.txt", "modified"),
            ("src/new.txt", "added"),
        ],
    );
    assert_eq!(rec["startCommit"], json!(b0));
    assert!(
        rec["flags"]
            .as_array()
            .is_some_and(|f| f.contains(&json!("agentCommitsFolded"))),
        "{rec}"
    );
    assert_eq!(
        std::fs::read_to_string(clone.join("src").join("a.txt")).expect("a"),
        "a1-user\na2\na3\n"
    );
    assert_eq!(
        std::fs::read_to_string(clone.join("notes.txt")).expect("notes"),
        "user notes\n"
    );
    assert!(
        !clone.join("docs").join("notes.md").exists(),
        "deleted in B0, stays deleted"
    );
    assert!(!clone.join("src").join("new.txt").exists());
    assert!(
        clone.join("build").join("cache.o").exists(),
        "ignored files stay"
    );
    assert_eq!(info(&mut c, &chat).await["openTask"], false);
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), Some("notResumable"));
    let all = format!("{:?}{:?}", d.messages(&chat), d.tasks(&chat)).to_lowercase();
    assert!(
        !all.contains("correction") && !all.contains("abandoned"),
        "M4"
    );
}

/// T-P2.5-35: Discard on a later task removes only that task's changes; earlier task commits stay; the next task starts on the last one (X4, P2.5-A4, M5).
#[tokio::test]
async fn t35_discard_later_task() {
    let w = world("t35");
    let d = start(&w, "p25-t35", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1\n"), finish("one")]));
    let _ = go(&d, &mut c, &chat).await;
    let x1 = tip(&clone);
    d.tt.push_all([
        calls(&[
            ed("one.txt", "1", "ONE"),
            wr("two.txt", "2"),
            ed("src/a.txt", "a2", "A2"),
        ]),
        say("x"),
        say("y"),
    ]);
    let t2 = task_of(&go(&d, &mut c, &chat).await);
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    discarded(
        &d,
        &chat,
        &clone,
        &t2,
        &[
            ("one.txt", "modified"),
            ("src/a.txt", "modified"),
            ("two.txt", "added"),
        ],
    );
    assert_eq!(tip(&clone), x1);
    assert_eq!(
        std::fs::read_to_string(clone.join("one.txt")).expect("one"),
        "1\n"
    );
    d.tt.push(say("next"));
    let t3 = task_of(&go(&d, &mut c, &chat).await);
    assert_eq!(start_of(&d, &chat, &t3), Some(json!(x1)));
}

/// T-P2.5-36: after a close or discard the chat is idle, `chat.resume` is refused and a restart resumes nothing (X7, M6, P2.5-A4, P1.5 W9, P1.6 I8).
#[tokio::test]
async fn t36_no_resume_after_end() {
    let w = world("t36");
    let opts = with_config(NO_RESUME);
    let d = start(&w, "p25-t36", &opts);
    let mut c = d.client().await;
    let mut chats = Vec::new();
    // a
    let (a, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(fin("x"));
    let _ = go(&d, &mut c, &a).await;
    chats.push(a);
    // c: Discard after a quota stop.
    let (cc, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[wr("one.txt", "1")]),
        Reply::fixture("synthetic-429-per-day"),
    ]);
    let _ = go(&d, &mut c, &cc).await;
    let (r, _) = act_read(&mut c, "discard", &cc).await;
    assert!(r.get("result").is_some(), "{r}");
    chats.push(cc);
    // b: Mark done on a task cut off by a restart and waiting for Enter.
    let (b, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("x"));
    let _ = go(&d, &mut c, &b).await;
    d.tt.push(say("y"));
    let _ = go(&d, &mut c, &b).await;
    let last_user = d
        .messages(&b)
        .iter()
        .rev()
        .find(|r| r["type"] == "userMessage")
        .and_then(|r| r["seq"].as_u64())
        .expect("u");
    let d = crash_at(&w, d, &opts, |home| {
        keep_messages(home, &b, |r| r["seq"].as_u64() <= Some(last_user + 1));
    })
    .await;
    let mut c = d.client().await;
    assert_eq!(d.meta(&b)["state"], "stopped");
    let (r, _) = act_read(&mut c, "markDone", &b).await;
    assert!(r.get("result").is_some(), "{r}");
    chats.push(b);
    for chat in &chats {
        assert_eq!(d.meta(chat)["state"], "idle", "{chat}");
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert_eq!(reason(&r), Some("notResumable"), "{r}");
        assert_eq!(info(&mut c, chat).await["openTask"], false);
    }
    let before: Vec<_> = chats.iter().map(|ch| d.messages(ch)).collect();
    let d = restart(&w, d, &Opts::default()).await;
    let _ = d.client().await;
    assert_eq!(d.daemon.running_tasks(), 0);
    let after: Vec<_> = chats.iter().map(|ch| d.messages(ch)).collect();
    assert_eq!(after, before, "nothing repaired or resumed");
}

/// T-P2.5-37: the task methods' errors (X5, P2.5-A7, Q21, Q14, P1.4 H33, H40, P1.5 T2).
#[tokio::test]
async fn t37_errors() {
    let w = world("t37");
    let d = start(&w, "p25-t37", &Opts::default());
    let mut c = d.client().await;
    let methods = ["markDone", "close", "discard"];
    // 1, 2
    for m in methods {
        let r = act(&mut c, m, "abc").await;
        assert_eq!(code(&r), Some(-32602), "{m}: {r}");
        assert!(reason(&r).is_none(), "1, H40: {r}");
        let r = act(&mut c, m, "01a22f00-0000-7000-8000-000000000000").await;
        assert_eq!(reason(&r), Some("unknownChat"), "2: {r}");
    }
    // 10
    let (fresh, _, _) = clone_chat(&d, &mut c, &w).await;
    for m in methods {
        assert_eq!(
            reason(&act(&mut c, m, &fresh).await),
            Some("noOpenTask"),
            "10 {m}"
        );
    }
    // 4: a run going.
    let (busy, _, _) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("held").with_step(0, Step::Gate(g.clone())));
    let r = d.send(&mut c, &busy, "go").await;
    assert!(r.get("result").is_some());
    eventually("the held call", || d.tt.model_requests().len() > n0).await;
    for m in methods {
        assert_eq!(
            reason(&act(&mut c, m, &busy).await),
            Some("chatBusy"),
            "4 {m}"
        );
    }
    g.add_permits(1);
    let _ = d.collect(&mut c, &busy).await;
    // 5: a permission prompt pending.
    let (asking, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
    let prompt = send_to_prompt(&d, &mut c, &asking, "permissionAsked").await;
    for m in methods {
        assert_eq!(
            reason(&act(&mut c, m, &asking).await),
            Some("chatBusy"),
            "5 {m}"
        );
    }
    let a = answer(&mut c, &asking, &prompt, "allowOnce").await;
    assert!(a.get("result").is_some(), "the prompt still answers: {a}");
    let _ = d
        .collect_answering(&mut c, &asking, always("allowOnce"))
        .await;
    // 11: after a close and after a discard.
    let (r, _) = act_read(&mut c, "markDone", &asking).await;
    assert!(r.get("result").is_some());
    for m in methods {
        assert_eq!(
            reason(&act(&mut c, m, &asking).await),
            Some("noOpenTask"),
            "11 {m}"
        );
    }
    d.tt.push(say("again"));
    let _ = go(&d, &mut c, &asking).await;
    let (r, _) = act_read(&mut c, "discard", &asking).await;
    assert!(r.get("result").is_some());
    for m in methods {
        assert_eq!(
            reason(&act(&mut c, m, &asking).await),
            Some("noOpenTask"),
            "11 {m}"
        );
    }
    // 17: Discard fails (D1 can't write svapna's index): discardFailed, nothing stored; then it works.
    d.tt.push_all([calls(&[wr("two.txt", "2")]), say("x"), say("y")]);
    let t = task_of(&go(&d, &mut c, &asking).await);
    let lock = index_lock(&d, &asking);
    std::fs::write(&lock, "").expect("lock");
    let before = (d.messages(&asking), d.tasks(&asking));
    let r = act(&mut c, "discard", &asking).await;
    assert_eq!(reason(&r), Some("discardFailed"), "17, Q14: {r}");
    assert!(
        r["error"]["data"]["message"]
            .as_str()
            .is_some_and(|m| !m.is_empty())
    );
    assert_eq!(
        (d.messages(&asking), d.tasks(&asking)),
        before,
        "17: nothing stored"
    );
    std::fs::remove_file(&lock).expect("unlock");
    let (r, _) = act_read(&mut c, "discard", &asking).await;
    assert_eq!(r["result"]["taskId"], t.as_str());
    // 14: Discard in a read-only and a damaged workspace.
    let mid = crate::b_finish::mid_merge(&w);
    let (ro, _) = new_chat(&mut c, &mid).await;
    let _ = clone_of(&d, &ro).await;
    d.tt.push(say("x"));
    let _ = go(&d, &mut c, &ro).await;
    assert_eq!(
        reason(&act(&mut c, "discard", &ro).await),
        Some("readOnly"),
        "14 read-only"
    );
    // 14 for a damaged workspace is t37_14_damaged_discard.
    // 16: chatBusy before readOnly.
    let g = gate();
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("held").with_step(0, Step::Gate(g.clone())));
    let r = d.send(&mut c, &ro, "go").await;
    assert!(r.get("result").is_some());
    eventually("held", || d.tt.model_requests().len() > n0).await;
    assert_eq!(
        reason(&act(&mut c, "discard", &ro).await),
        Some("chatBusy"),
        "16: chatBusy first"
    );
    g.add_permits(1);
    let _ = d.collect(&mut c, &ro).await;
    // 3 and 16: shutting down, before noOpenTask; or the pipe already closed (P1.5 T2).
    let mut others = [d.client().await, d.client().await, d.client().await];
    let r = c.call("daemon.shutdown", json!({ "reason": "replace", "clientVersion": { "semver": "999.0.0", "buildId": "p25-newer" } })).await;
    assert!(r.get("result").is_some(), "{r}");
    let [x, y, z] = &mut others;
    let (rx, ry, rz) = tokio::join!(
        x.try_call("task.markDone", json!({ "chatId": fresh })),
        y.try_call("task.close", json!({ "chatId": fresh })),
        z.try_call("task.discard", json!({ "chatId": fresh }))
    );
    for r in [rx, ry, rz].into_iter().flatten() {
        assert_eq!(reason(&r), Some("shuttingDown"), "3: {r}");
    }
}

/// T-P2.5-37 row 12 (Q17, default stands): a Phase 1 chat's old open task isn't open for the task methods before a new message: `openTask` false, `noOpenTask`.
#[tokio::test]
#[ignore = "P2.5 code bug (O3, X5, Q17 default stands): a Phase 1 chat's legacy task (no clone, systemPromptVersion below 3, no start commit) shows openTask true and task.markDone closes it, instead of noOpenTask"]
async fn t37_12_phase1_not_open() {
    let w = world("t37p");
    let opts = Opts::default();
    let d = start(&w, "p25-t37p", &opts);
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("hi"));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let d = crash_at(&w, d, &opts, |home| {
        let dir = home.join("chats").join(&chat);
        let _ = std::fs::remove_file(dir.join("workspace.json"));
        let _ = std::fs::remove_dir_all(&clone);
        std::fs::write(
            dir.join("tasks.jsonl"),
            format!("{}\n", json!({ "taskId": t, "startedAt": "2026-11-28T10:00:00Z", "requestSeq": 1, "systemPromptVersion": 1, "model": "gemini-4-hydrogen", "v": 1 })),
        )
        .expect("tasks");
    })
    .await;
    let mut c = d.client().await;
    assert_eq!(info(&mut c, &chat).await["openTask"], false);
    assert_eq!(
        reason(&act(&mut c, "markDone", &chat).await),
        Some("noOpenTask")
    );
}

/// T-P2.5-37 row 14: Discard in a `damaged` workspace answers `readOnly` (X5).
#[tokio::test]
#[ignore = "P2.5 code bug (X5): task.discard in a damaged workspace runs D1 anyway and answers discardFailed instead of readOnly (the task's start commit is found before the workspace state is checked)"]
async fn t37_14_damaged_discard() {
    let w = world("t37d");
    let d = start(&w, "p25-t37d", &Opts::default());
    let mut c = d.client().await;
    let (dmg, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("x"));
    let _ = go(&d, &mut c, &dmg).await;
    std::fs::write(clone.join(".git").join("commondir"), "../x\n").expect("plant");
    let r = act(&mut c, "markDone", &dmg).await;
    assert_eq!(
        reason(&r),
        Some("commitFailed"),
        "the close finds it damaged: {r}"
    );
    assert_eq!(ws_state(&d, &dmg), "damaged");
    assert_eq!(
        reason(&act(&mut c, "discard", &dmg).await),
        Some("readOnly")
    );
}

/// T-P2.5-37 row 13: an open task whose workspace is still `preparing` gets `workspaceBusy` (X5).
#[tokio::test]
async fn t37_13_workspace_busy() {
    let w = world("t37w");
    for i in 0..1500 {
        let p = w.repo.join("bulk").join(format!("f{i:04}.txt"));
        std::fs::create_dir_all(p.parent().expect("p")).expect("mkdir");
        std::fs::write(p, format!("{i}\n")).expect("bulk");
    }
    let d = start(&w, "p25-t37w", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    d.wait_idle(&chat).await;
    assert_eq!(
        info(&mut c, &chat).await["workspaceState"],
        "preparing",
        "the clone was still being made (else this case tested nothing)"
    );
    // The stopped run lets go of the chat once its final records are stored; give it a moment.
    let mut first = act(&mut c, "markDone", &chat).await;
    for _ in 0..30 {
        if reason(&first) != Some("chatBusy") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        first = act(&mut c, "markDone", &chat).await;
    }
    assert_eq!(
        info(&mut c, &chat).await["workspaceState"],
        "preparing",
        "still preparing when the methods answered"
    );
    assert_eq!(reason(&first), Some("workspaceBusy"), "markDone: {first}");
    for m in ["close", "discard"] {
        assert_eq!(
            reason(&act(&mut c, m, &chat).await),
            Some("workspaceBusy"),
            "{m}"
        );
    }
    let _ = clone_of(&d, &chat).await;
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert!(r.get("result").is_some(), "afterwards it works: {r}");
}

/// T-P2.5-38: a task method on a chat whose automatic resume is queued cancels the resume first, then acts; nothing resumes later (X5, P2.5-A7, P1.5 R5, P1.6 Q8); the queue part is `t38_q22`.
#[tokio::test]
async fn t38_queued_resume_cancelled() {
    queued_resume_case(false).await;
}

/// T-P2.5-38 (Q22, default stands): the cancelled resume's pending queued messages are moved to `returned`.
#[tokio::test]
#[ignore = "P2.5 code bug (X5, Q22 default stands): when a task method cancels a queued resume, the chat's pending queued messages stay pending in queue.json with no run to deliver them, instead of moving to returned"]
async fn t38_q22_queue_returned() {
    queued_resume_case(true).await;
}

async fn queued_resume_case(check_queue: bool) {
    let w = world(if check_queue { "t38q" } else { "t38" });
    let opts = Opts::default();
    for method in ["markDone", "close", "discard"] {
        let d = start(&w, &format!("p25-t38{method}{check_queue}"), &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
        let t = task_of(&go(&d, &mut c, &chat).await);
        let edit_result = seq_of(&d, &chat, |r| r["type"] == "toolResult");
        let gate = svapna_daemon_lib::ResumeGate::new();
        let n0 = d.tt.model_requests().len();
        let d = crash_gated(&w, d, &gate, |home| {
            keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(edit_result));
            std::fs::write(
                home.join("chats").join(&chat).join("queue.json"),
                json!({ "v": 1, "pending": [{ "queueId": "01a22f00-0000-7000-8000-0000000000aa", "spans": [{ "text": "m1", "origin": "typed" }] }], "returned": [] }).to_string(),
            )
            .expect("queue");
        })
        .await;
        let mut c = d.client().await;
        assert_eq!(d.daemon.running_tasks(), 1, "the resume is queued");
        assert_eq!(d.meta(&chat)["state"], "interrupted");
        let (r, _) = act_read(&mut c, method, &chat).await;
        assert_eq!(r["result"]["taskId"], t.as_str(), "{method}: {r}");
        assert_eq!(d.daemon.running_tasks(), 0);
        gate.open();
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(d.tt.model_requests().len(), n0, "{method}: no model call");
        assert!(
            recs(&d, &chat, "resumed").is_empty(),
            "{method}: never resumed"
        );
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
        if check_queue {
            let q: Value = serde_json::from_str(
                &std::fs::read_to_string(d.home().join("chats").join(&chat).join("queue.json"))
                    .expect("q"),
            )
            .expect("q");
            assert!(
                q["pending"].as_array().is_none_or(Vec::is_empty),
                "{method}: {q}"
            );
            assert_eq!(
                q["returned"].as_array().map_or(0, Vec::len),
                1,
                "Q22 {method}: {q}"
            );
        }
        let d = restart(&w, d, &opts).await;
        let _ = d.client().await;
        assert_eq!(
            d.daemon.running_tasks(),
            0,
            "{method}: nothing resumes after a restart"
        );
    }
}

fn bulk(clone: &Path, n: usize) {
    for i in 0..n {
        let p = clone.join("bulk").join(format!("b{i:05}.txt"));
        std::fs::create_dir_all(p.parent().expect("p")).expect("mkdir");
        std::fs::write(p, format!("{i}\n")).expect("w");
    }
}

/// T-P2.5-39 a, c, d, e: while a user close holds the run lock: `chat.send` and `chat.delete` get `chatBusy`, `chat.resume` is refused, a `replace` is refused (Q11, Q12, X5, P2.2 X1).
#[tokio::test]
async fn t39_lock_during_close() {
    let w = world("t39");
    let d = start(&w, "p25-t39", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(say("hi"));
    let t = task_of(&go(&d, &mut a, &chat).await);
    bulk(&clone, 1000);
    let (r, others) = tokio::join!(act(&mut a, "markDone", &chat), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let send = d.send_once(&mut b, &chat, "m").await;
        let del = b.call("chat.delete", json!({ "chatId": chat })).await;
        let resume = b.call("chat.resume", json!({ "chatId": chat })).await;
        let replace = b.call("daemon.shutdown", json!({ "reason": "replace", "clientVersion": { "semver": "999.0.0", "buildId": "p25-newer" } })).await;
        (send, del, resume, replace)
    });
    assert!(r["result"]["commit"].is_string(), "{r}");
    let (send, del, resume, replace) = others;
    assert_eq!(trecs(&d, &chat, "finished").len(), 1);
    assert_eq!(reason(&send), Some("chatBusy"), "a: {send}");
    assert_eq!(reason(&del), Some("chatBusy"), "c: {del}");
    assert!(
        matches!(reason(&resume), Some("notResumable" | "chatBusy")),
        "d: {resume}"
    );
    assert_eq!(code(&replace), Some(-32005), "e, Q12: {replace}");
    assert_eq!(trecs(&d, &chat, "")[0]["taskId"], t.as_str());
    assert!(
        recs(&d, &chat, "userMessage").len() == 1,
        "the refused send stored nothing"
    );
}

/// T-P2.5-39 b (Q11, default stands): `chat.queue` during a user close waits for the lock, then delivers at once as a new task.
#[tokio::test]
#[ignore = "P2.5 code bug (X5, Q11 default stands): chat.queue during a user close is queued as if a run were going, and the close's release moves it to `returned`, so the message never reaches the model"]
async fn t39b_queue_during_close() {
    let w = world("t39b");
    let d = start(&w, "p25-t39b", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(say("hi"));
    let t = task_of(&go(&d, &mut a, &chat).await);
    bulk(&clone, 1000);
    d.tt.push(say("new task"));
    let (r, q) = tokio::join!(act(&mut a, "markDone", &chat), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        b.call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m", "origin": "typed" }] }),
        )
        .await
    });
    assert!(r.get("result").is_some(), "{r}");
    assert!(q.get("result").is_some(), "{q}");
    eventually("a new task from the queued message", || {
        trecs(&d, &chat, "")
            .iter()
            .any(|r| r["taskId"] != t.as_str())
    })
    .await;
}

/// T-P2.5-40 a, b, c, e: deleting a chat with an open task records `ended chatDeleted` with the chat's last seq and keeps a clone with uncommitted changes; no record without an open task; a running chat is refused (X6, P2.5-A11, P2.2 X1, X2, P1.2 S41).
#[tokio::test]
async fn t40_delete_open_task() {
    let w = world("t40");
    let d = start(&w, "p25-t40", &Opts::default());
    let mut c = d.client().await;
    let tasks_of = |chat: &str| jsonl(&d.home().join("chats").join(chat).join("tasks.jsonl"));
    // a: an open task with an uncommitted edit.
    let (a, _, clone_a) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
    let ta = task_of(&go(&d, &mut c, &a).await);
    let last = d
        .messages(&a)
        .last()
        .and_then(|r| r["seq"].as_u64())
        .expect("last");
    let r = c.call("chat.delete", json!({ "chatId": a })).await;
    assert_eq!(r["result"]["cloneDeleted"], false, "{r}");
    let ended: Vec<Value> = tasks_of(&a)
        .into_iter()
        .filter(|r| r["type"] == "ended")
        .collect();
    assert_eq!(ended.len(), 1, "{ended:#?}");
    assert_eq!(ended[0]["taskId"], ta.as_str());
    assert_eq!(ended[0]["reason"], "chatDeleted");
    assert_eq!(ended[0]["lastSeq"], json!(last));
    assert!(clone_a.exists(), "P2.2 X2: kept");
    // b: an open task with no change and no task commits.
    let (b, _, clone_b) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("x"));
    let _ = go(&d, &mut c, &b).await;
    let r = c.call("chat.delete", json!({ "chatId": b })).await;
    assert_eq!(r["result"]["cloneDeleted"], true, "{r}");
    assert_eq!(
        tasks_of(&b).iter().filter(|r| r["type"] == "ended").count(),
        1
    );
    assert!(!clone_b.exists());
    // c: no open task.
    let (cc, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(fin("x"));
    let _ = go(&d, &mut c, &cc).await;
    let r = c.call("chat.delete", json!({ "chatId": cc })).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(
        tasks_of(&cc)
            .iter()
            .filter(|r| r["type"] == "ended")
            .count(),
        0
    );
    // e: a running chat.
    let (e, _, _) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    let n0 = d.tt.model_requests().len();
    d.tt.push(say("held").with_step(0, Step::Gate(g.clone())));
    let _ = d.send(&mut c, &e, "go").await;
    eventually("held", || d.tt.model_requests().len() > n0).await;
    let r = c.call("chat.delete", json!({ "chatId": e })).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    assert_eq!(
        tasks_of(&e).iter().filter(|r| r["type"] == "ended").count(),
        0
    );
    g.add_permits(1);
}
