//! The reminder (R1 to R3): T-P2.5-26 to 30.

use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

fn reminders(d: &D, chat: &str) -> Vec<Value> {
    recs(d, chat, "harnessNote")
        .into_iter()
        .filter(|n| n["kind"] == "reminder")
        .collect()
}

/// T-P2.5-26: changed files and no `finish_task` give one reminder in the same run, with no `waiting` before it and no state change; the model gets it as its own user content; the next turn with no call ends `waiting` (R1, P2.5-A2, P1.5 W4, W5, C3, P1.6 I7).
#[tokio::test]
async fn t26_one_reminder() {
    let w = world("t26");
    let d = start(&w, "p25-t26", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("I changed it"),
        say("Sure, all done"),
    ]);
    c.notes.clear();
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    let ty = types(&ev);
    let note_at = ty
        .iter()
        .position(|x| x == "harnessNote")
        .expect("a reminder");
    assert_eq!(ty[note_at - 1], "messageEnded");
    assert_eq!(ty[note_at + 1], "messageStarted", "R1: the loop goes on");
    assert!(
        !ty[..note_at].iter().any(|x| x == "taskState")
            || ty[..note_at].iter().filter(|x| *x == "taskState").count() == 1,
        "R1: no waiting before the reminder: {ty:?}"
    );
    let note = &ev[note_at].1;
    assert_eq!(note["kind"], "reminder");
    assert_eq!(note["text"], REMINDER);
    assert_eq!(note["taskId"], t.as_str());
    assert_eq!(ev.last().expect("end").1["state"], "waiting");
    assert_eq!(reminders(&d, &chat).len(), 1);
    let states: Vec<Value> = c
        .notes
        .iter()
        .filter(|v| v["method"] == "chat.stateChanged" && v["params"]["chatId"] == chat.as_str())
        .map(|v| v["params"]["state"].clone())
        .collect();
    assert!(
        states.iter().filter(|s| **s == "idle").count() <= 1,
        "no idle at the reminder: {states:?}"
    );
    let reqs = d.tt.model_requests();
    assert_eq!(reqs.len(), 3);
    prefix_rule(&reqs);
    assert_eq!(last_user(&reqs[2]), REMINDER, "R1: sent as a user content");
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    assert!(
        got.to_string().contains("\"kind\":\"reminder\""),
        "chat.get"
    );
}

/// One case of 27: a chat on `folder`, a script, and whether a reminder is expected.
async fn row(d: &D, c: &mut Client, chat: &str, script: Vec<Reply>, want: bool, what: &str) {
    d.tt.push_all(script);
    let ev = go(d, c, chat).await;
    let got = reminders(d, chat).len();
    assert_eq!(got, usize::from(want), "{what}: {ev:#?}");
    let _ = ev;
}

/// T-P2.5-27: when the reminder is given and when it isn't (R1 as amended by Q4: stat data only; Q3, Q5).
#[tokio::test]
async fn t27_reminder_conditions() {
    let w = world("t27");
    let d = start(&w, "p25-t27", &Opts::default());
    let mut c = d.client().await;
    let git = "git -c user.name=t -c user.email=t@example.invalid";
    // b: reads only.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![calls(&[rd("src/a.txt")]), say("read")],
        false,
        "b",
    )
    .await;
    // c: written and removed again.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![
            calls(&[wr("t.txt", "t")]),
            calls(&[sh("rm t.txt")]),
            say("x"),
        ],
        false,
        "c",
    )
    .await;
    // c (R1 stat-only): content back but rewritten; the index's stat data no longer match, and nothing re-reads it.
    // Two edits can land in one timestamp tick, and git re-reads a file whose time is as new as its index, so the
    // test holds the turn after the edit-back and gives the file an old last-write time: its stat data surely differ,
    // and nothing makes the file look racily clean.
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    let n0 = d.tt.model_requests().len();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[ed("src/a.txt", "A2", "a2")]),
        say("x").with_step(0, Step::Gate(g.clone())),
        say("y"),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    while d.tt.model_requests().len() < n0 + 3 {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(&mut c, &chat, &n["event"], "allowOnce").await;
        }
    }
    let a = clone.join("src").join("a.txt");
    assert_eq!(
        std::fs::read_to_string(&a).expect("a"),
        "a1\na2\na3\n",
        "content back"
    );
    let days_to_2001: u64 = 11_323;
    let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(days_to_2001 * 86_400);
    std::fs::File::options()
        .write(true)
        .open(&a)
        .expect("open")
        .set_modified(old)
        .expect("set mtime");
    g.add_permits(1);
    let _ = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(reminders(&d, &chat).len(), 1, "c (stat only)");
    // d: ignored files only.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![calls(&[wr("build/o", "o"), wr("x.log", "l")]), say("x")],
        false,
        "d",
    )
    .await;
    // e: an agent commit after an edit.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![
            calls(&[ed("src/a.txt", "a2", "A2")]),
            calls(&[sh(&format!("{git} commit -qam x"))]),
            say("x"),
            say("y"),
        ],
        true,
        "e",
    )
    .await;
    // g: a read-only chat.
    let mid = crate::b_finish::mid_merge(&w);
    let (chat, _) = new_chat(&mut c, &mid).await;
    let _ = clone_of(&d, &chat).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![calls(&[rd("f.txt")]), say("x")],
        false,
        "g",
    )
    .await;
    // h: an earlier finish_task got notRun; then an edit (Q3).
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    row(
        &d,
        &mut c,
        &chat,
        vec![
            calls(&[rd("missing"), finish("x")]),
            calls(&[ed("src/a.txt", "a2", "A2")]),
            say("x"),
            say("y"),
        ],
        true,
        "h",
    )
    .await;
    // i: the first task on R+U with no edits of its own.
    let wu = world("t27u");
    user_changes(&wu);
    let (chat, _, _) = clone_chat(&d, &mut c, &wu).await;
    row(&d, &mut c, &chat, vec![say("hi")], false, "i").await;
    // k: MAX_TOKENS and OTHER after an edit (Q5).
    for finish_reason in ["MAX_TOKENS", "OTHER"] {
        let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
        row(
            &d,
            &mut c,
            &chat,
            vec![
                calls(&[ed("src/a.txt", "a2", "A2")]),
                turn(&[text("x")], finish_reason),
                say("y"),
            ],
            true,
            finish_reason,
        )
        .await;
    }
    // l: a provider error after an edit stops the run: no reminder.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        Reply::fixture("synthetic-400-api-key-invalid"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["state"], "stopped");
    assert!(reminders(&d, &chat).is_empty(), "l");
    // n: K2's third identical failure after an edit.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        one("read_file", &json!({ "path": "missing" })),
        one("read_file", &json!({ "path": "missing" })),
        one("read_file", &json!({ "path": "missing" })),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["reason"], "repeatedToolFailure");
    assert!(reminders(&d, &chat).is_empty(), "n");
    // o is not automated: putting a file's NTFS change time back needs a native call the tests don't have, and git's stat data include it.
}

/// T-P2.5-27 j (Q4, default stands): changes only inside a nested repo or behind a junction don't count.
#[tokio::test]
async fn t27j_nested_and_links_dont_count() {
    let w = world("t27j");
    let d = start(&w, "p25-t27j", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(say("first"));
    let _ = go(&d, &mut c, &chat).await;
    let nest = clone.join("nest");
    std::fs::create_dir_all(&nest).expect("nest");
    std::fs::write(nest.join("n.txt"), "n").expect("n");
    git(&nest, &["init", "-q"]);
    row(
        &d,
        &mut c,
        &chat,
        vec![say("x"), say("y")],
        false,
        "j nested",
    )
    .await;
    let outside = w.base.join("outside");
    std::fs::create_dir_all(&outside).expect("o");
    std::fs::write(outside.join("o.txt"), "o").expect("o");
    let _ = std::fs::remove_dir_all(&nest);
    let jn = clone.join("jn");
    let out = std::process::Command::new("cmd")
        .args([
            "/c",
            "mklink",
            "/J",
            &jn.display().to_string(),
            &outside.display().to_string(),
        ])
        .output()
        .expect("mklink");
    assert!(out.status.success());
    row(
        &d,
        &mut c,
        &chat,
        vec![say("x"), say("y")],
        false,
        "j junction",
    )
    .await;
    let _ = std::fs::remove_dir(&jn);
}

/// T-P2.5-27 m (Q6): the change check fails (G4): no reminder, the run ends `waiting`.
#[tokio::test]
async fn t27m_check_fails() {
    let w = world("t27m");
    let d = start(&w, "p25-t27m", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("x").with_step(0, Step::Gate(g.clone())),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some());
    loop {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(&mut c, &chat, &n["event"], "allowOnce").await;
        }
        if d.tt.model_requests().len() >= 2 {
            break;
        }
    }
    std::fs::write(clone.join(".git").join("commondir"), "../elsewhere\n").expect("plant");
    g.add_permits(1);
    let ev = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(ev.last().expect("e").1["state"], "waiting");
    assert!(reminders(&d, &chat).is_empty());
}

/// T-P2.5-28 a to d, f, g: one reminder per task across turns, continues, a restart and a crash right after it; a Stop during the reminder's call uses it up; another task gets its own (R2, M3, P2.5-A2).
#[tokio::test]
async fn t28_one_per_task() {
    let w = world("t28");
    let opts = Opts::default();
    let d = start(&w, "p25-t28", &opts);
    let mut c = d.client().await;
    // a, b
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("x"),
        calls(&[ed("src/b.txt", "b2", "B2")]),
        say("y"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["state"], "waiting");
    assert_eq!(reminders(&d, &chat).len(), 1, "a");
    d.tt.push_all([calls(&[ed("src/a.txt", "a1", "A1")]), say("z")]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["state"], "waiting", "b");
    assert_eq!(reminders(&d, &chat).len(), 1, "b");
    // c: a restart between.
    let d = restart(&w, d, &opts).await;
    let mut c = d.client().await;
    d.tt.push_all([calls(&[ed("src/b.txt", "b1", "B1")]), say("w")]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["state"], "waiting", "c");
    assert_eq!(reminders(&d, &chat).len(), 1, "c");
    // g: the next task gets its own.
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    d.tt.push_all([calls(&[ed("src/a.txt", "A1", "a1")]), say("v"), say("u")]);
    let t2 = task_of(&go(&d, &mut c, &chat).await);
    let rs = reminders(&d, &chat);
    assert_eq!(rs.len(), 2, "g");
    assert_eq!(rs[1]["taskId"], t2.as_str());
    // d: a crash right after the reminder is stored; the resumed task gets no second one.
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(
        r.get("result").is_some(),
        "the resumed run's edit needs no prompt"
    );
    d.tt.push_all([calls(&[ed("src/a.txt", "a2", "A2")]), say("x"), say("y")]);
    let _ = go(&d, &mut c, &chat).await;
    let note = seq_of(&d, &chat, |r| {
        r["type"] == "harnessNote" && r["kind"] == "reminder"
    });
    let d = crash_at(&w, d, &opts, |home| {
        keep_messages(home, &chat, |r| r["seq"].as_u64() <= Some(note));
    })
    .await;
    d.tt.push_all([
        calls(&[ed("src/b.txt", "b2", "B2")]),
        say("after the resume"),
    ]);
    eventually("the resumed run ends", || {
        d.messages(&chat)
            .last()
            .is_some_and(|r| r["type"] == "taskState" && r["state"] == "waiting")
    })
    .await;
    assert_eq!(
        reminders(&d, &chat).len(),
        1,
        "d: no second reminder after the crash"
    );
    assert!(recs(&d, &chat, "resumed").len() == 1, "d: it resumed");
    // f: a Stop during the reminder's model call uses it up (Q30).
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let g = gate();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("x"),
        say("held").with_step(0, Step::Gate(g)),
    ]);
    let n0 = d.tt.model_requests().len();
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some());
    loop {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await {
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                let _ = answer(&mut c, &chat, &e, "allowOnce").await;
            }
            if e["type"] == "harnessNote" {
                break;
            }
        }
    }
    eventually("the reminder's call", || {
        d.tt.model_requests().len() >= n0 + 3
    })
    .await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    loop {
        let n = c
            .chat_event(&chat, Duration::from_secs(30))
            .await
            .expect("the stop");
        if n["event"]["type"] == "taskState" && n["event"]["state"] == "stopped" {
            break;
        }
    }
    d.tt.push_all([calls(&[ed("src/b.txt", "b2", "B2")]), say("z")]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("e").1["state"], "waiting", "f");
    assert_eq!(
        reminders(&d, &chat).len(),
        1,
        "f: used up by the stopped call"
    );
}

/// T-P2.5-29: the reminder's model call is metered and logged like any other (R3, P1.4 L5, L6).
#[tokio::test]
async fn t29_reminder_metered() {
    let w = world("t29");
    let d = start(&w, "p25-t29", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[ed("src/a.txt", "a2", "A2")]), say("x"), say("y")]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    let rows: Vec<Value> = d
        .meter()
        .into_iter()
        .filter(|r| r["owner"] == t.as_str())
        .collect();
    assert_eq!(rows.len(), 3, "{:#?}", d.meter());
    let calls_logged = d
        .log(&chat)
        .into_iter()
        .filter(|r| r["type"] == "modelCall" && r["taskId"] == t.as_str())
        .count();
    assert_eq!(calls_logged, 3);
}

/// T-P2.5-30: a message queued during the turn is delivered in place of the reminder; the run ends `waiting`; the queued message continues the task, and its run gets the reminder then (R1, P1.6 Q5, P2.5-A2).
#[tokio::test]
async fn t30_queue_instead_of_reminder() {
    let w = world("t30");
    let d = start(&w, "p25-t30", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    let g = gate();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("done").with_step(0, Step::Gate(g.clone())),
        say("ok"),
        say("ok again"),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    let t = r["result"]["taskId"].as_str().expect("t").to_owned();
    eventually("the second call", || d.tt.model_requests().len() >= 2).await;
    let q = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m1", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(q["result"]["delivered"], false);
    g.add_permits(1);
    let first = d.collect(&mut c, &chat).await;
    assert_eq!(first.last().expect("e").1["state"], "waiting");
    assert!(
        reminders(&d, &chat).is_empty(),
        "the queued message instead"
    );
    let second = d.collect(&mut c, &chat).await;
    assert_eq!(task_of(&second), t, "CONT");
    let rs = reminders(&d, &chat);
    assert_eq!(rs.len(), 1, "the reminder in the queued message's run");
    assert_eq!(second.last().expect("e").1["state"], "waiting");
}
