//! How the lifecycle meets P2.4's prompts, the init offer, Stop and the modes: T-P2.5-41 to 45.

use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// T-P2.5-41 a to d: `finish_task` in a turn whose edit asks: allow once and always allow close with the edit; deny blocks the close; a Stop while the prompt waits ends both calls with "interrupted by the user" and Close task then closes with no change; `finish_task` never gets a verdict (F2, F3, P2.4 A3, A4, L9).
#[tokio::test]
async fn t41_finish_with_prompts() {
    let w = world("t41");
    let d = start(&w, "p25-t41", &Opts::default());
    let mut c = d.client().await;
    for answer_with in ["allowOnce", "deny", "alwaysAllow"] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(calls(&[ed("src/a.txt", "a2", "A2"), finish("x")]));
        if answer_with == "deny" {
            d.tt.push(cut_off("ok"));
        }
        let ev = run_with(&d, &mut c, &chat, always(answer_with)).await;
        let t = task_of(&ev);
        if answer_with == "deny" {
            assert!(of_type(&ev, "taskFinished").is_empty());
            let rs = results_of(&d, &chat);
            assert_eq!(rs[0].2, "The user denied this action.");
            assert_eq!(rs[1].2, NOT_RUN_EARLIER);
        } else {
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
        let fin_id = recs(&d, &chat, "toolCall")
            .into_iter()
            .find(|r| r["name"] == "finish_task")
            .expect("c")["callId"]
            .clone();
        assert!(
            !d.log(&chat)
                .iter()
                .any(|r| r["type"] == "permission" && r["callId"] == fin_id),
            "L9"
        );
    }
    // d: a Stop while the edit's prompt waits.
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[ed("src/b.txt", "b2", "B2"), finish("x")]));
    let prompt = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let _ = prompt;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some());
    loop {
        let n = c
            .chat_event(&chat, Duration::from_secs(30))
            .await
            .expect("stop");
        if n["event"]["type"] == "taskState" && n["event"]["state"] == "stopped" {
            break;
        }
    }
    assert_eq!(recs(&d, &chat, "permissionCancelled").len(), 1);
    let rs = results_of(&d, &chat);
    assert!(
        rs.iter()
            .all(|r| r.1 == "notRun" && r.2 == "not run: interrupted by the user"),
        "{rs:?}"
    );
    let t = recs(&d, &chat, "taskState")[0]["taskId"]
        .as_str()
        .expect("t")
        .to_owned();
    let (r, _) = act_read(&mut c, "close", &chat).await;
    assert_eq!(r["result"], json!({ "taskId": t }), "{r}");
    closed(&d, &chat, Some(&clone), &t, "user", "abandoned", &[]);
}

/// T-P2.5-42: a kill while the edit's prompt waits: repair cancels the prompt and gives both calls "interrupted by a restart"; the task resumes, asks again, and its `finish_task` closes with one commit and no folding flag (C7, P2.4 A5, P1.5 R2).
#[tokio::test]
async fn t42_restart_with_prompt_pending() {
    let w = world("t42");
    let opts = Opts::default();
    let d = start(&w, "p25-t42", &opts);
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[ed("src/a.txt", "a2", "A2"), finish("x")]));
    let ask = send_to_prompt(&d, &mut c, &chat, "permissionAsked").await;
    let asked = seq_of(&d, &chat, |r| r["type"] == "permissionAsked");
    let _ = ask;
    let gate = svapna_daemon_lib::ResumeGate::new();
    let d = crash_gated(&w, d, &gate, |home| {
        keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(asked));
    })
    .await;
    let mut c = d.client().await;
    let last = d.meta(&chat)["lastSeq"].clone();
    let r = c
        .call(
            "chat.subscribe",
            json!({ "chatId": chat, "afterSeq": last }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(recs(&d, &chat, "permissionCancelled").len(), 1, "P2.4 A5");
    let rs = results_of(&d, &chat);
    assert_eq!(rs.len(), 2);
    assert!(
        rs.iter()
            .all(|r| r.2 == "not run: interrupted by a restart"),
        "{rs:?}"
    );
    d.tt.push(calls(&[ed("src/a.txt", "a2", "A2"), finish("x")]));
    gate.open();
    let ev = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(of_type(&ev, "permissionAsked").len(), 1, "asked again");
    let t = recs(&d, &chat, "taskState")[0]["taskId"]
        .as_str()
        .expect("t")
        .to_owned();
    let (rec, _) = closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    assert!(
        !rec["flags"]
            .as_array()
            .is_some_and(|f| f.contains(&json!("agentCommitsFolded")))
    );
    assert_eq!(recs(&d, &chat, "resumed").len(), 1);
    let note = recs(&d, &chat, "harnessNote")
        .into_iter()
        .find(|n| {
            n["text"]
                .as_str()
                .is_some_and(|t| t.contains("cut off by a restart"))
        })
        .expect("resume note");
    assert!(
        note.get("kind").is_none(),
        "PR1: P1.5's resume notes have no kind: {note}"
    );
}

/// T-P2.5-43 b, c: in a `notGit` chat, a declined init offer blocks `finish_task` in its turn and a later `finish_task` closes with no commit; a Stop while the offer waits ends both calls, Mark done closes with no commit, and the next edit is offered init again (F2, F5, P2.4 N2).
#[tokio::test]
async fn t43_init_offer_and_finish() {
    let w = world("t43");
    let d = start(&w, "p25-t43", &Opts::default());
    let mut c = d.client().await;
    // b
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    d.tt.push_all([calls(&[wr("n.txt", "n"), finish("x")]), fin("x")]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    let t = task_of(&ev);
    let rs = results_of(&d, &chat);
    assert!(rs[0].2.contains("can only read"), "{rs:?}");
    assert_eq!(rs[1].2, NOT_RUN_EARLIER);
    closed(&d, &chat, None, &t, "agent", "done", &[]);
    assert_eq!(trecs(&d, &chat, "finished")[0]["commit"], Value::Null);
    // c
    let plain2 = w.base.join("plain2");
    std::fs::create_dir_all(&plain2).expect("p2");
    std::fs::write(plain2.join("a.txt"), "a").expect("a");
    let (chat, _) = new_chat(&mut c, &plain2).await;
    d.tt.push(calls(&[wr("n.txt", "n"), finish("x")]));
    let _ = send_to_prompt(&d, &mut c, &chat, "initGitOffered").await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some());
    loop {
        let n = c
            .chat_event(&chat, Duration::from_secs(30))
            .await
            .expect("stop");
        if n["event"]["type"] == "taskState" && n["event"]["state"] == "stopped" {
            break;
        }
    }
    let rs = results_of(&d, &chat);
    assert!(
        rs.iter().all(|r| r.2 == "not run: interrupted by the user"),
        "{rs:?}"
    );
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    let t = r["result"]["taskId"].as_str().expect("t").to_owned();
    assert!(r["result"].get("commit").is_none());
    closed(&d, &chat, None, &t, "user", "done", &[]);
    d.tt.push_all([calls(&[wr("n.txt", "n")]), say("ok")]);
    let ev = run_with(&d, &mut c, &chat, always("deny")).await;
    assert_eq!(
        of_type(&ev, "initGitOffered").len(),
        1,
        "offered again (P2.4 N2, Q33)"
    );
    assert!(!plain2.join(".git").exists());
}

/// T-P2.5-44 b, c: what commands leave is what the task's commit holds: a command stopped while running (here by Quit) and one that timed out, each after writing a file, then Close task or `finish_task` (M1, M5, C3, P2.3 K1, T2).
#[tokio::test]
async fn t44_commands_leave_files() {
    let w = world("t44");
    let opts = Opts::default();
    let d = start(&w, "p25-t44", &opts);
    let mut c = d.client().await;
    // c: a timeout after writing.
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[call(
            "run_shell",
            &json!({ "command": "echo t > t.txt && sleep 30", "timeoutSeconds": 1 }),
        )]),
        fin("timed out but wrote"),
    ]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("t.txt", "added")],
    );
    // b: Quit while a command runs, then Close task after the restart.
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[sh("echo half > half.txt && sleep 60")]));
    let r = d.send(&mut c, &chat, "go").await;
    let t = r["result"]["taskId"].as_str().expect("t").to_owned();
    loop {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(&mut c, &chat, &n["event"], "allowOnce").await;
        }
        if clone.join("half.txt").exists() {
            break;
        }
    }
    let d = restart(&w, d, &opts).await;
    let mut c = d.client().await;
    assert_eq!(d.daemon.running_tasks(), 0, "Quit's stop never resumes");
    let (r, _) = act_read(&mut c, "close", &chat).await;
    assert_eq!(r["result"]["taskId"], t.as_str(), "{r}");
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "user",
        "abandoned",
        &[("half.txt", "added")],
    );
}

/// T-P2.5-45: the mode doesn't change the close: in `acceptEdits`, and after a switch back to Ask mid-task (F3, P2.4 M).
#[tokio::test]
async fn t45_modes() {
    let w = world("t45");
    let d = start(&w, "p25-t45", &Opts::default());
    let mut c = d.client().await;
    for switch in [false, true] {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let r = c
            .call(
                "chat.setMode",
                json!({ "chatId": chat, "mode": "acceptEdits" }),
            )
            .await;
        assert!(r.get("result").is_some());
        d.tt.push_all([calls(&[ed("src/a.txt", "a2", "A2")]), say("x"), say("y")]);
        let ev = go(&d, &mut c, &chat).await;
        assert!(of_type(&ev, "permissionAsked").is_empty());
        let t = task_of(&ev);
        if switch {
            let r = c
                .call("chat.setMode", json!({ "chatId": chat, "mode": "ask" }))
                .await;
            assert!(r.get("result").is_some());
        }
        d.tt.push(fin("done"));
        let ev = go(&d, &mut c, &chat).await;
        assert!(
            of_type(&ev, "permissionAsked").is_empty(),
            "finish_task never asks"
        );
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
}
