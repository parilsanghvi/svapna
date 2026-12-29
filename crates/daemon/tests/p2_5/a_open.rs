//! Opening and continuing (O1 to O3, Open 1 as A): T-P2.5-01 to 08.

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// T-P2.5-01: a waiting task is continued by the next message, with or without changes, across a restart; one open record, a `continued` record per message (O1, P2.5-A8, P1.4 H7, PR1 `openTask`).
#[tokio::test]
async fn t01_waiting_task_continued() {
    let w = world("t01");
    let opts = Opts::default();
    let d = start(&w, "p25-t01", &opts);
    let mut c = d.client().await;
    // a: no changes in either message.
    let (a, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(cut_off("which file?"));
    let ev = go(&d, &mut c, &a).await;
    let t = task_of(&ev);
    assert_eq!(ev.last().expect("end").1["state"], "waiting");
    assert_eq!(info(&mut c, &a).await["openTask"], true, "PR1");
    d.tt.push(cut_off("ok"));
    let r = d.send(&mut c, &a, "src/a.txt").await;
    assert_eq!(r["result"]["taskId"], t.as_str(), "O1: {r}");
    let _ = d.collect_answering(&mut c, &a, always("allowOnce")).await;
    assert_eq!(trecs(&d, &a, "").len(), 1, "one open record");
    let cont = trecs(&d, &a, "continued");
    assert_eq!(cont.len(), 1);
    assert_eq!(cont[0]["taskId"], t.as_str());
    let run_start = d
        .messages(&a)
        .iter()
        .rev()
        .find(|r| r["type"] == "userMessage")
        .and_then(|r| r["seq"].as_u64())
        .expect("second message");
    assert_eq!(cont[0]["requestSeq"], json!(run_start), "H7 requestSeq");
    assert_eq!(info(&mut c, &a).await["openTask"], true);
    // b and c: an edit, then a waiting turn; the next message (c: after a restart) edits again and finishes.
    for restart_between in [false, true] {
        let mut d2 = start(&w, &format!("p25-t01b{restart_between}"), &opts);
        let mut c2 = d2.client().await;
        let (b, _, clone) = clone_chat(&d2, &mut c2, &w).await;
        d2.tt.push_all([
            calls(&[ed("src/a.txt", "a2", "A2")]),
            say("done editing"),
            say("still here"),
        ]);
        let ev = go(&d2, &mut c2, &b).await;
        let t = task_of(&ev);
        assert_eq!(ev.last().expect("end").1["state"], "waiting");
        if restart_between {
            d2 = restart(&w, d2, &opts).await;
            c2 = d2.client().await;
        }
        d2.tt
            .push_all([calls(&[ed("src/b.txt", "b2", "B2")]), fin("edited a and b")]);
        let r = d2.send(&mut c2, &b, "and b").await;
        assert_eq!(
            r["result"]["taskId"],
            t.as_str(),
            "O1 across a restart: {restart_between}"
        );
        let _ = d2.collect_answering(&mut c2, &b, always("allowOnce")).await;
        let (rec, x) = closed(
            &d2,
            &b,
            Some(&clone),
            &t,
            "agent",
            "done",
            &[("src/a.txt", "modified"), ("src/b.txt", "modified")],
        );
        assert!(x.is_some());
        assert_eq!(trecs(&d2, &b, "continued").len(), 1);
        assert_eq!(trecs(&d2, &b, "").len(), 1);
        let open = &trecs(&d2, &b, "")[0];
        assert!(open["requestSeq"].as_u64() < rec["lastSeq"].as_u64());
    }
    // d: three messages, the last one finishing.
    let (dd, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(cut_off("one"));
    let t = task_of(&go(&d, &mut c, &dd).await);
    d.tt.push(cut_off("two"));
    let _ = go(&d, &mut c, &dd).await;
    d.tt.push(fin("three"));
    let _ = go(&d, &mut c, &dd).await;
    assert_eq!(trecs(&d, &dd, "continued").len(), 2);
    let (rec, _) = closed(&d, &dd, None, &t, "agent", "done", &[]);
    let open = &trecs(&d, &dd, "")[0];
    let first_user = seq_of(&d, &dd, |r| r["type"] == "userMessage");
    assert_eq!(
        open["requestSeq"],
        json!(first_user),
        "spike (c): first message"
    );
    assert_eq!(
        rec["lastSeq"],
        json!(seq_of(&d, &dd, |r| r["type"] == "taskFinished")),
        "spike (c): last"
    );
}

/// T-P2.5-02 a, c: a message queued to a waiting task (delivered at once) and one queued during a turn that ends with no call continue the same task (O1, C8, P1.6 Q1, Q5, C7).
#[tokio::test]
async fn t02_queue_continues() {
    let w = world("t02");
    let d = start(&w, "p25-t02", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    d.tt.push(cut_off("hello"));
    let t = task_of(&go(&d, &mut c, &chat).await);
    // a: delivered at once.
    d.tt.push(cut_off("again"));
    let r = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m0", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(r["result"]["delivered"], true, "{r}");
    let ev = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(task_of(&ev), t, "O1: a queued message continues");
    assert_eq!(trecs(&d, &chat, "continued").len(), 1);
    // c: queued during a turn that ends with changes and no call: no reminder, waiting, then the message continues T.
    let g = gate();
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("done").with_step(0, Step::Gate(g.clone())),
        say("ok"),
        say("ok again"),
    ]);
    let r = d.send(&mut c, &chat, "edit").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the second model call", || d.tt.model_requests().len() >= 4).await;
    let r = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m1", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(r["result"]["delivered"], false, "{r}");
    g.add_permits(1);
    let first = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(first.last().expect("end").1["state"], "waiting");
    assert!(
        !first.iter().any(|(_, e)| e["type"] == "harnessNote"),
        "R1: no reminder while a message waits"
    );
    let second = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    assert_eq!(task_of(&second), t, "the queued message continues T");
    assert_eq!(
        trecs(&d, &chat, "continued").len(),
        3,
        "the at-once delivery, the send and the queued message each continue T"
    );
    assert_eq!(trecs(&d, &chat, "").len(), 1);
}

/// T-P2.5-03: each continue restarts K2's count (O1, P1.4 K2, H7, H8).
#[tokio::test]
async fn t03_k2_restarts_on_continue() {
    let w = world("t03");
    let d = start(&w, "p25-t03", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        one("read_file", &json!({ "path": "missing.txt" })),
        one("read_file", &json!({ "path": "missing.txt" })),
        cut_off("hm"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(ev.last().expect("end").1["state"], "waiting");
    d.tt.push_all([
        one("read_file", &json!({ "path": "missing.txt" })),
        cut_off("still missing"),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    assert_eq!(
        ev.last().expect("end").1["state"],
        "waiting",
        "the count restarted at the continue"
    );
    // Control: three in one run stop it.
    d.tt.push_all([
        one("read_file", &json!({ "path": "missing.txt" })),
        one("read_file", &json!({ "path": "missing.txt" })),
        one("read_file", &json!({ "path": "missing.txt" })),
    ]);
    let ev = go(&d, &mut c, &chat).await;
    let end = &ev.last().expect("end").1;
    assert_eq!(
        (end["state"].as_str(), end["reason"].as_str()),
        (Some("stopped"), Some("repeatedToolFailure"))
    );
}

/// T-P2.5-04: the start commit chain from the records (O2, P2.2 T6, B2, R3-2).
#[tokio::test]
async fn t04_start_commit_chain() {
    let w = world("t04");
    user_changes(&w);
    let d = start(&w, "p25-t04", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let b0 = baseline(&d, &chat);
    assert_ne!(
        b0,
        gout(&w.repo, &["rev-parse", "HEAD"]),
        "R+U has a baseline commit"
    );
    d.tt.push_all([calls(&[wr("new1.txt", "1\n")]), fin("one")]);
    let t1 = task_of(&go(&d, &mut c, &chat).await);
    let (_, x1) = closed(
        &d,
        &chat,
        Some(&clone),
        &t1,
        "agent",
        "done",
        &[("new1.txt", "added")],
    );
    let x1 = x1.expect("X1");
    d.tt.push(cut_off("hello"));
    let t2 = task_of(&go(&d, &mut c, &chat).await);
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert_eq!(r["result"]["taskId"], t2.as_str(), "{r}");
    d.tt.push_all([
        calls(&[wr("new3.txt", "3\n")]),
        say("wrote"),
        say("wrote it"),
    ]);
    let t3 = task_of(&go(&d, &mut c, &chat).await);
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert_eq!(r["result"]["taskId"], t3.as_str(), "{r}");
    d.tt.push_all([calls(&[wr("new4.txt", "4\n")]), fin("four")]);
    let t4 = task_of(&go(&d, &mut c, &chat).await);
    let (_, x4) = closed(
        &d,
        &chat,
        Some(&clone),
        &t4,
        "agent",
        "done",
        &[("new4.txt", "added")],
    );
    let x4 = x4.expect("X4");
    d.tt.push(say("q"));
    let t5 = task_of(&go(&d, &mut c, &chat).await);
    for (t, s) in [(&t1, &b0), (&t2, &x1), (&t3, &x1), (&t4, &x1), (&t5, &x4)] {
        assert_eq!(start_of(&d, &chat, t), Some(json!(s)), "T6 for {t}");
        let open: Vec<Value> = trecs(&d, &chat, "")
            .into_iter()
            .filter(|r| r["taskId"] == t.as_str())
            .collect();
        assert_eq!(open[0]["startCommit"], json!(s), "O2: in the open record");
    }
    assert!(
        trecs(&d, &chat, "startCommit").is_empty(),
        "no late startCommit records"
    );
    assert_eq!(parents(&clone, &x4), std::slice::from_ref(&x1));
    assert_eq!(commits_after(&clone, &b0), [x1, x4]);
}

/// T-P2.5-05 a: a first message sent while the clone is still `preparing` gets its start commit when the clone is ready, before its first tool call, and the close builds on the baseline (O2, P2.5-A11, P2.2 W1).
#[tokio::test]
async fn t05a_start_commit_after_preparing() {
    let w = world("t05a");
    user_changes(&w);
    for i in 0..1500 {
        let p = w.repo.join("bulk").join(format!("f{i:04}.txt"));
        std::fs::create_dir_all(p.parent().expect("p")).expect("mkdir");
        std::fs::write(p, format!("{i}\n")).expect("bulk");
    }
    let d = start(&w, "p25-t05a", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    d.tt.push_all([calls(&[wr("x.txt", "x\n")]), fin("x")]);
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    // The run waits silently while the clone is made, so wait for it before collecting.
    let clone = clone_of(&d, &chat).await.expect("clone");
    let ev = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    let t = task_of(&ev);
    let open = &trecs(&d, &chat, "")[0];
    assert!(
        open.get("startCommit").is_none(),
        "the clone was still preparing at the send (else this case tested nothing): {open}"
    );
    let late = trecs(&d, &chat, "startCommit");
    assert_eq!(late.len(), 1, "O2: one startCommit record");
    assert_eq!(late[0]["taskId"], t.as_str());
    assert_eq!(late[0]["startCommit"], json!(baseline(&d, &chat)));
    // Before the task's first tool call ran in the clone: its tool log records come after.
    let tasks = d.tasks(&chat);
    let pos = tasks
        .iter()
        .position(|r| r["type"] == "startCommit")
        .expect("pos");
    assert!(tasks[..pos].iter().all(|r| r["type"] != "finished"));
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("x.txt", "added")],
    );
}

/// T-P2.5-05 b: a chat from before P2.2 (no workspace record) gets its clone at the run start and its task's start commit then (O2, P2.2 W1).
#[tokio::test]
async fn t05b_pre_p22_chat() {
    let w = world("t05b");
    let opts = Opts::default();
    let d = start(&w, "p25-t05b", &opts);
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let d = crash_at(&w, d, &opts, |home| {
        std::fs::remove_file(home.join("chats").join(&chat).join("workspace.json")).expect("ws");
        std::fs::remove_dir_all(&clone).expect("clone");
    })
    .await;
    let mut c = d.client().await;
    d.tt.push_all([calls(&[wr("x.txt", "x\n")]), fin("x")]);
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    let clone = clone_of(&d, &chat).await.expect("a clone at the run start");
    assert!(trecs(&d, &chat, "")[0].get("startCommit").is_none());
    assert_eq!(trecs(&d, &chat, "startCommit").len(), 1);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("x.txt", "added")],
    );
}

/// T-P2.5-05 d: in a `notGit` chat, the init offer's yes makes the clone mid-task, the start commit is recorded before the write runs there, and `finish_task` commits on N3's baseline (O2, P2.4 N2, P2.2 N3).
#[tokio::test]
async fn t05d_init_mid_task() {
    let w = world("t05d");
    let d = start(&w, "p25-t05d", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    assert!(clone_of(&d, &chat).await.is_none());
    d.tt.push_all([calls(&[wr("n.txt", "n\n")]), fin("n")]);
    let ev = go(&d, &mut c, &chat).await;
    let t = task_of(&ev);
    assert!(
        of_type(&ev, "initGitOffered").len() == 1,
        "the offer was made"
    );
    let clone = clone_of(&d, &chat).await.expect("clone");
    let late = trecs(&d, &chat, "startCommit");
    assert_eq!(late.len(), 1, "{:#?}", d.tasks(&chat));
    assert_eq!(late[0]["startCommit"], json!(baseline(&d, &chat)));
    let started = d
        .log(&chat)
        .iter()
        .position(|r| r["type"] == "started")
        .expect("the write's started marker");
    assert!(started > 0);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("n.txt", "added")],
    );
}

/// T-P2.5-06: the latest start commit record wins for Mark done and Discard (O2).
#[tokio::test]
async fn t06_latest_start_commit_wins() {
    let w = world("t06");
    let opts = Opts::default();
    for discard in [false, true] {
        let d = start(&w, &format!("p25-t06{discard}"), &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(cut_off("hi"));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let b0 = baseline(&d, &chat);
        // K: a commit after B0 that the branch doesn't point at.
        std::fs::write(clone.join("k.txt"), "k\n").expect("k");
        gout(&clone, &["add", "k.txt"]);
        let tree_k = gout(&clone, &["write-tree"]);
        let k = gout(&clone, &["commit-tree", &tree_k, "-p", &b0, "-m", "k"]);
        gout(&clone, &["reset", "-q", &b0]);
        std::fs::remove_file(clone.join("k.txt")).expect("rm k");
        let d = crash_at(&w, d, &opts, |home| {
            append_task(
                home,
                &chat,
                &json!({ "type": "startCommit", "taskId": t, "startCommit": k }),
            );
        })
        .await;
        let mut c = d.client().await;
        std::fs::write(clone.join("y.txt"), "y\n").expect("y");
        if discard {
            let r = act(&mut c, "discard", &chat).await;
            assert!(r.get("result").is_some(), "{r}");
            assert_eq!(tip(&clone), k, "O2: discard used the latest start commit");
            assert!(clone.join("k.txt").exists() && !clone.join("y.txt").exists());
        } else {
            let r = act(&mut c, "markDone", &chat).await;
            let x = r["result"]["commit"]
                .as_str()
                .unwrap_or_else(|| panic!("{r}"))
                .to_owned();
            assert_eq!(
                parents(&clone, &x),
                std::slice::from_ref(&k),
                "O2: close built on the latest"
            );
            let rec = &trecs(&d, &chat, "finished")[0];
            assert_eq!(rec["startCommit"], json!(k));
        }
    }
}

/// Makes a chat look as Phase 1 left it: no workspace record or clone, open task records with `systemPromptVersion` 1 and no start commit, one per message.
fn phase1(
    home: &std::path::Path,
    chat: &str,
    clone: &std::path::Path,
    last_stopped: bool,
) -> Vec<String> {
    let dir = home.join("chats").join(chat);
    let _ = std::fs::remove_file(dir.join("workspace.json"));
    let _ = std::fs::remove_dir_all(clone);
    let tasks = jsonl(&dir.join("tasks.jsonl"));
    let first = tasks[0]["taskId"].as_str().expect("t").to_owned();
    let mut ids = Vec::new();
    let mut out = Vec::new();
    for (i, r) in tasks.iter().enumerate() {
        let id = if i == 0 {
            first.clone()
        } else {
            format!("{}f00{i}", &first[..first.len() - 4])
        };
        ids.push((r["requestSeq"].as_u64().expect("rs"), id.clone()));
        out.push(json!({ "taskId": id, "startedAt": r.get("startedAt").cloned().unwrap_or_else(|| r["at"].clone()), "requestSeq": r["requestSeq"], "systemPromptVersion": 1, "model": "gemini-4-hydrogen", "v": 1 }));
    }
    std::fs::write(
        dir.join("tasks.jsonl"),
        out.iter().map(|r| format!("{r}\n")).collect::<String>(),
    )
    .expect("tasks");
    let msgs = jsonl(&dir.join("messages.jsonl"));
    let n = msgs.len();
    let mut new = Vec::new();
    for (i, mut m) in msgs.into_iter().enumerate() {
        let seq = m["seq"].as_u64().unwrap_or(0);
        let id = ids
            .iter()
            .rev()
            .find(|(s, _)| *s <= seq)
            .map(|(_, id)| id.clone());
        if let Some(id) = id
            && m.get("taskId").is_some()
        {
            m["taskId"] = json!(id);
        }
        if last_stopped && i == n - 1 && m["type"] == "taskState" {
            m["state"] = json!("stopped");
            m["reason"] = json!("userStopped");
        }
        new.push(m);
    }
    std::fs::write(
        dir.join("messages.jsonl"),
        new.iter().map(|r| format!("{r}\n")).collect::<String>(),
    )
    .expect("messages");
    ids.into_iter().map(|(_, id)| id).collect()
}

/// T-P2.5-07 a to d: Phase 1 open tasks in a chat with no clone end `legacy` at the first message, once each, with `lastSeq` per Q18, and the message opens a new task (O3, P2.5-A11, Q16).
#[tokio::test]
async fn t07_phase1_legacy() {
    let w = world("t07");
    let opts = Opts::default();
    for (row, messages, last_stopped, pre_ended) in
        [("a", 1, false, 0), ("b", 3, true, 0), ("d", 3, true, 2)]
    {
        let d = start(&w, &format!("p25-t07{row}"), &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        for i in 0..messages {
            d.tt.push(cut_off(&format!("m{i}")));
            let _ = go(&d, &mut c, &chat).await;
        }
        let mut ids = Vec::new();
        let mut last_seqs = Vec::new();
        let d = crash_at(&w, d, &opts, |home| {
            ids = phase1(home, &chat, &clone, last_stopped);
            let tasks = jsonl(&home.join("chats").join(&chat).join("tasks.jsonl"));
            let msgs = jsonl(&home.join("chats").join(&chat).join("messages.jsonl"));
            let chat_last = msgs.last().and_then(|m| m["seq"].as_u64()).expect("last");
            for (i, _) in ids.iter().enumerate() {
                last_seqs.push(
                    tasks
                        .get(i + 1)
                        .and_then(|n| n["requestSeq"].as_u64())
                        .map_or(chat_last, |s| s - 1),
                );
            }
            for (i, id) in ids.iter().enumerate().take(pre_ended) {
                append_task(
                    home,
                    &chat,
                    &json!({ "type": "ended", "taskId": id, "at": "2026-12-01T00:00:00Z", "reason": "legacy", "lastSeq": last_seqs[i] }),
                );
            }
        })
        .await;
        let mut c = d.client().await;
        // Q17 (`openTask` false, `noOpenTask`) is T-P2.5-37 row 12.
        d.tt.push(cut_off("hi"));
        let r = d.send(&mut c, &chat, "new").await;
        let new_task = r["result"]["taskId"].as_str().expect("task").to_owned();
        let _ = d
            .collect_answering(&mut c, &chat, always("allowOnce"))
            .await;
        assert!(!ids.contains(&new_task), "O3: a new task ({row})");
        assert!(trecs(&d, &chat, "continued").is_empty(), "({row})");
        let ended = trecs(&d, &chat, "ended");
        assert_eq!(ended.len(), ids.len(), "once each ({row}): {ended:#?}");
        for (i, id) in ids.iter().enumerate() {
            let e: Vec<&Value> = ended
                .iter()
                .filter(|e| e["taskId"] == id.as_str())
                .collect();
            assert_eq!(e.len(), 1, "({row}) {id}");
            assert_eq!(e[0]["reason"], "legacy");
            assert_eq!(e[0]["lastSeq"], json!(last_seqs[i]), "Q18 ({row}) task {i}");
        }
        let ended_at = d
            .tasks(&chat)
            .iter()
            .rposition(|r| r["type"] == "ended")
            .expect("e");
        let opened = d
            .tasks(&chat)
            .iter()
            .position(|r| r["taskId"] == new_task.as_str())
            .expect("open");
        assert!(
            ended_at < opened,
            "ended before the new open record ({row})"
        );
        assert!(
            clone_of(&d, &chat).await.is_some(),
            "the run start made a clone"
        );
        assert_eq!(
            start_of(&d, &chat, &new_task),
            Some(json!(baseline(&d, &chat)))
        );
        assert!(
            trecs(&d, &chat, "finished").is_empty(),
            "no commit for a legacy task"
        );
    }
}

/// T-P2.5-07 c: a Phase 1 chat with no task records gets no `ended` record (O3).
#[tokio::test]
async fn t07c_no_tasks() {
    let w = world("t07c");
    let opts = Opts::default();
    let d = start(&w, "p25-t07c", &opts);
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let d = crash_at(&w, d, &opts, |home| {
        let _ = std::fs::remove_file(home.join("chats").join(&chat).join("workspace.json"));
        let _ = std::fs::remove_dir_all(&clone);
    })
    .await;
    let mut c = d.client().await;
    d.tt.push(say("hi"));
    let _ = go(&d, &mut c, &chat).await;
    assert!(trecs(&d, &chat, "ended").is_empty());
    assert_eq!(trecs(&d, &chat, "").len(), 1);
}

/// T-P2.5-07 e, f: an open task with no start commit in a chat whose clone is ready (a task from before P2.5) gets a `startCommit` by T6 and stays open, so its own edits go into its own commit (O3 as amended for Q16, Q19; M5).
#[tokio::test]
async fn t07ef_ready_clone_gets_start_commit() {
    let w = world("t07e");
    let opts = Opts::default();
    for row in ["e", "f"] {
        let d = start(&w, &format!("p25-t07{row}"), &opts);
        let mut c = d.client().await;
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        let mut expected_start = baseline(&d, &chat);
        if row == "f" {
            d.tt.push_all([calls(&[wr("zero.txt", "0\n")]), fin("zero")]);
            let _ = go(&d, &mut c, &chat).await;
            expected_start = trecs(&d, &chat, "finished")[0]["commit"]
                .as_str()
                .expect("X")
                .to_owned();
        }
        d.tt.push(cut_off("hi"));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let d = crash_at(&w, d, &opts, |home| {
            let p = home.join("chats").join(&chat).join("tasks.jsonl");
            let recs: Vec<Value> = jsonl(&p)
                .into_iter()
                .map(|mut r| {
                    if r["taskId"] == t.as_str() && r.get("type").is_none() {
                        let o = r.as_object_mut().expect("o");
                        o.remove("startCommit");
                        o.insert("systemPromptVersion".to_owned(), json!(2));
                    }
                    r
                })
                .collect();
            std::fs::write(
                &p,
                recs.iter().map(|r| format!("{r}\n")).collect::<String>(),
            )
            .expect("tasks");
        })
        .await;
        std::fs::write(clone.join("src").join("a.txt"), "a1\nEDITED\na3\n").expect("edit");
        let mut c = d.client().await;
        assert_eq!(
            info(&mut c, &chat).await["openTask"],
            true,
            "Q16: still open ({row})"
        );
        if row == "e" {
            d.tt.push(fin("finish it"));
            let r = d.send(&mut c, &chat, "continue").await;
            assert_eq!(
                r["result"]["taskId"],
                t.as_str(),
                "Q16: it stays open and continues"
            );
            let _ = d
                .collect_answering(&mut c, &chat, always("allowOnce"))
                .await;
        } else {
            let r = act(&mut c, "markDone", &chat).await;
            assert_eq!(r["result"]["taskId"], t.as_str(), "{r}");
        }
        let late = trecs(&d, &chat, "startCommit");
        assert_eq!(late.len(), 1, "({row}) {:#?}", d.tasks(&chat));
        assert_eq!(late[0]["startCommit"], json!(expected_start), "T6 ({row})");
        assert!(
            trecs(&d, &chat, "ended").is_empty(),
            "no legacy end ({row})"
        );
        let by = if row == "e" { "agent" } else { "user" };
        let (rec, _) = closed(
            &d,
            &chat,
            Some(&clone),
            &t,
            by,
            "done",
            &[("src/a.txt", "modified")],
        );
        assert_eq!(rec["startCommit"], json!(expected_start));
    }
}

/// T-P2.5-08: question-only exchanges are a task each, closed by svapna (AO1); a `finish_task` after an answer closes with no commit; a clarifying question after an edit doesn't split the task (O1, Open 1 as A, F1).
#[tokio::test]
async fn t08_questions() {
    let w = world("t08");
    let d = start(&w, "p25-t08", &Opts::default());
    let mut c = d.client().await;
    // a
    let (a, _, _) = clone_chat(&d, &mut c, &w).await;
    let mut ids = Vec::new();
    for m in ["It's in src/a.txt", "Yes, line 3", "ok"] {
        d.tt.push(say(m));
        ids.push(task_of(&go(&d, &mut c, &a).await));
    }
    ids.dedup();
    assert_eq!(ids.len(), 3);
    assert_eq!(trecs(&d, &a, "continued").len(), 0);
    let closes = recs(&d, &a, "taskFinished");
    let by: Vec<&Value> = closes.iter().map(|r| &r["by"]).collect();
    assert_eq!(by, ["harness"; 3]);
    // b
    let (b, _, clone_b) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        turn(&[text("answer"), rd("src/a.txt")], "STOP"),
        fin("answered where X lives"),
    ]);
    let ev = go(&d, &mut c, &b).await;
    let t = task_of(&ev);
    let res = of_type(&ev, "toolResult");
    assert_eq!(res[1]["display"], "finished the task (no changes)");
    closed(&d, &b, Some(&clone_b), &t, "agent", "done", &[]);
    assert_eq!(results_of(&d, &b).last().expect("r").2, NOTHING_CHANGED);
    d.tt.push(say("next"));
    let t2 = task_of(&go(&d, &mut c, &b).await);
    assert_ne!(t2, t);
    assert_eq!(start_of(&d, &b, &t2), start_of(&d, &b, &t));
    // c
    let (cc, _, clone_c) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        say("A or B?"),
        say("A or B?"),
    ]);
    let t = task_of(&go(&d, &mut c, &cc).await);
    d.tt.push_all([calls(&[ed("src/b.txt", "b2", "B2")]), fin("done")]);
    let ev = go(&d, &mut c, &cc).await;
    assert_eq!(task_of(&ev), t);
    closed(
        &d,
        &cc,
        Some(&clone_c),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "modified"), ("src/b.txt", "modified")],
    );
}
