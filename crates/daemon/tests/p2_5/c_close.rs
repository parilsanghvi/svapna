//! Closing (C1 to C6, C8): T-P2.5-17 to 21 and 25.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

async fn go(d: &D, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    run_with(d, c, chat, always("allowOnce")).await
}

/// Runs `edits` then a turn that streams until the test stops it: the task ends `stopped userStopped` with its edits in the clone.
pub async fn stopped_task(d: &D, c: &mut Client, chat: &str, edits: &[Value]) -> String {
    let g = gate();
    let mut script = Vec::new();
    if !edits.is_empty() {
        script.push(calls(edits));
    }
    script.push(say("working").with_step(0, Step::Gate(g)));
    let before = d.tt.model_requests().len();
    d.tt.push_all(script);
    let r = d.send(c, chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    let want = before + usize::from(!edits.is_empty()) + 1;
    let mut ev = Vec::new();
    // Answer the edits' prompts until the gated call is made.
    while d.tt.model_requests().len() < want {
        if let Some(n) = c.chat_event(chat, Duration::from_millis(50)).await {
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                let a = answer(c, chat, &e, "allowOnce").await;
                assert!(a.get("result").is_some(), "{a}");
            }
            ev.push(e);
        }
    }
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    loop {
        let n = c
            .chat_event(chat, Duration::from_secs(30))
            .await
            .expect("the stop");
        let e = n["event"].clone();
        let end = e["type"] == "taskState" && e["state"] != "running";
        ev.push(e.clone());
        if end {
            assert_eq!(e["state"], "stopped");
            assert_eq!(e["reason"], "userStopped");
            return e["taskId"].as_str().expect("task").to_owned();
        }
    }
}

/// Lines of `method` for `chat` that reached `c` within `wait`, set-aside ones first.
async fn notes_of(c: &mut Client, method: &str, chat: &str, wait: Duration) -> Vec<Value> {
    let mut out = Vec::new();
    let deadline = std::time::Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let Some(v) = c.next_note(left).await else {
            return out;
        };
        if v["method"] == method && v["params"]["chatId"] == chat {
            out.push(v["params"].clone());
        }
    }
}

/// T-P2.5-17: the close order for each closer; the events reach two subscribers before the method's answer; `chat.stateChanged` only when the state changed (C1, X2, X3, X5, Q27, Q12, P1.5 M1, P1.6 I7).
#[tokio::test]
async fn t17_close_order() {
    let w = world("t17");
    let d = start(&w, "p25-t17", &Opts::default());
    let mut a = d.client().await;
    // a: finish_task.
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(calls(&[wr("one.txt", "1"), finish("one")]));
    let ev = go(&d, &mut a, &chat).await;
    let t = task_of(&ev);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("one.txt", "added")],
    );
    // b: Mark done on a waiting task, c: Close task on a stopped one; a second subscriber B.
    for (method, closed_as) in [("markDone", "done"), ("close", "abandoned")] {
        let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
        let mut b = d.client().await;
        let t = if method == "markDone" {
            d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
            task_of(&go(&d, &mut a, &chat).await)
        } else {
            stopped_task(&d, &mut a, &chat, &[wr("one.txt", "1")]).await
        };
        let r = b
            .call(
                "chat.subscribe",
                json!({ "chatId": chat, "afterSeq": d.meta(&chat)["lastSeq"] }),
            )
            .await;
        assert!(r.get("result").is_some(), "{r}");
        a.notes.clear();
        let r = act(&mut a, method, &chat).await;
        let x = r["result"]["commit"].as_str().expect("commit").to_owned();
        assert_eq!(r["result"]["taskId"], t.as_str());
        // The records are stored before the answer (Q27's wire order is t17_q27).
        let stored: Vec<String> = types_after(
            &d,
            &chat,
            seq_of(&d, &chat, |r| r["type"] == "taskFinished") - 1,
        );
        assert_eq!(
            stored,
            ["taskFinished", "taskState", "harnessNote"],
            "{method}"
        );
        let mut got = Vec::new();
        while let Some(n) = a.chat_event(&chat, Duration::from_secs(2)).await {
            got.push(n["event"]["type"].clone());
        }
        assert_eq!(
            got,
            [
                json!("taskFinished"),
                json!("taskState"),
                json!("harnessNote")
            ],
            "{method}"
        );
        let mut lines: Vec<Value> = a.notes.drain(..).collect();
        lines.extend(
            notes_of(
                &mut a,
                "chat.stateChanged",
                &chat,
                Duration::from_millis(300),
            )
            .await
            .into_iter()
            .map(|p| json!({ "method": "chat.stateChanged", "params": p })),
        );
        let state_notes: Vec<Value> = lines
            .iter()
            .filter(|v| {
                v["method"] == "chat.stateChanged" && v["params"]["chatId"] == chat.as_str()
            })
            .map(|v| v["params"]["state"].clone())
            .collect();
        if method == "close" {
            assert_eq!(
                state_notes.last(),
                Some(&json!("idle")),
                "stopped → idle: {state_notes:?}"
            );
            assert!(
                state_notes.iter().all(|s| s != "running"),
                "Q12: {state_notes:?}"
            );
        } else {
            assert!(
                state_notes.iter().all(|s| s == "idle"),
                "never running: {state_notes:?}"
            );
        }
        let mut seen = Vec::new();
        while let Some(n) = b.chat_event(&chat, Duration::from_secs(2)).await {
            seen.push(n["event"]["type"].clone());
        }
        assert_eq!(
            seen,
            [
                json!("taskFinished"),
                json!("taskState"),
                json!("harnessNote")
            ],
            "B"
        );
        let (_, commit) = closed(
            &d,
            &chat,
            Some(&clone),
            &t,
            "user",
            closed_as,
            &[("one.txt", "added")],
        );
        assert_eq!(commit.as_deref(), Some(x.as_str()));
    }
}

/// T-P2.5-17 (Q27, default stands): a task method answers after its events are sent, so the events arrive before the answer.
#[tokio::test]
#[ignore = "P2.5 code bug (X5, Q27 default stands): task.markDone's answer reaches the caller before the taskFinished, taskState and harnessNote events it stored"]
async fn t17_q27_events_before_answer() {
    let w = world("t17q");
    let d = start(&w, "p25-t17q", &Opts::default());
    let mut a = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut a, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("x"), say("y")]);
    let _ = go(&d, &mut a, &chat).await;
    a.notes.clear();
    let r = act(&mut a, "markDone", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    let got: Vec<Value> = a
        .notes
        .iter()
        .filter(|v| v["method"] == "chat.event" && v["params"]["chatId"] == chat.as_str())
        .map(|v| v["params"]["event"]["type"].clone())
        .collect();
    assert_eq!(
        got,
        [
            json!("taskFinished"),
            json!("taskState"),
            json!("harnessNote")
        ]
    );
}

/// One commit per row: the agent writes `f<i>.txt` and finishes with `summary`; answers the commit's message.
async fn commit_with(
    d: &D,
    c: &mut Client,
    chat: &str,
    clone: &Path,
    i: usize,
    summary: &str,
) -> (String, String) {
    d.tt.push(calls(&[wr(&format!("f{i}.txt"), "x"), finish(summary)]));
    let ev = go(d, c, chat).await;
    let t = task_of(&ev);
    let x = trecs(d, chat, "finished")
        .into_iter()
        .find(|r| r["taskId"] == t.as_str())
        .and_then(|r| r["commit"].as_str().map(str::to_owned))
        .expect("commit");
    (message(clone, &x), t)
}

fn first_line(m: &str) -> &str {
    m.lines().next().unwrap_or_default()
}

/// T-P2.5-18 a, c, d, f, i, j, k, l: the commit message: the first non-blank line cut to 72 scalar values, the summary as the body, forged trailers removed in any case and after leading whitespace (Q37), NULs removed (Q36), the user actions' fixed titles, and exactly the two real trailers (C2, P2.2 K1).
#[tokio::test]
async fn t18_commit_message() {
    let w = world("t18");
    let d = start(&w, "p25-t18", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let chat_trailer = format!("svapna-chat: {chat}");
    let check_trailers = |x: &str, t: &str| {
        let m = message(&clone, x);
        let tail: Vec<&str> = m.trim_end().lines().rev().take(3).collect();
        assert_eq!(tail[0], chat_trailer, "{m:?}");
        assert_eq!(tail[1], format!("svapna-task: {t}"), "{m:?}");
        assert_eq!(
            tail[2], "",
            "the trailers in their own last paragraph: {m:?}"
        );
    };
    let rows: Vec<(&str, String, String)> = vec![
        (
            "a",
            "Fix the parser".to_owned(),
            "Fix the parser".to_owned(),
        ),
        ("c", "x".repeat(100), "x".repeat(72)),
        ("d", "😀".repeat(80), "😀".repeat(72)),
        ("e", "e\u{301}".repeat(40), "e\u{301}".repeat(36)),
        (
            "f",
            "Done\nsvapna-task: 00000000-0000-7000-8000-000000000000\nsvapna-chat: x".to_owned(),
            "Done".to_owned(),
        ),
        ("k", "Title\r\nbody".to_owned(), "Title".to_owned()),
    ];
    for (i, (row, summary, title)) in rows.into_iter().enumerate() {
        let (m, t) = commit_with(&d, &mut c, &chat, &clone, i, &summary).await;
        assert_eq!(first_line(&m), title, "{row}: {m:?}");
        let x = tip(&clone);
        let tr = trailers(&clone, &x);
        assert_eq!(
            tr,
            [format!("svapna-task: {t}"), chat_trailer.clone()],
            "{row}"
        );
        check_trailers(&x, &t);
        if row == "a" {
            assert_eq!(
                m,
                format!("Fix the parser\n\nFix the parser\n\nsvapna-task: {t}\n{chat_trailer}"),
                "a: {m:?}"
            );
        }
        if row == "f" {
            assert!(
                !m.contains("00000000-0000-7000"),
                "f: forged lines gone: {m:?}"
            );
        }
    }
    // i (Q37).
    let summary = "Title\nSvapna-Task: forged\n  svapna-chat: forged\n\tSVAPNA-TASK : forged\nsvapna-x-y:z\nsvapna-task forged\nsvapna-: x\nmy svapna-task: x\nsvapna-task/x: y";
    let (m, t) = commit_with(&d, &mut c, &chat, &clone, 100, summary).await;
    for gone in [
        "Svapna-Task: forged",
        "svapna-chat: forged",
        "SVAPNA-TASK : forged",
        "svapna-x-y:z",
    ] {
        assert!(!m.contains(gone), "Q37 removed {gone:?}: {m:?}");
    }
    for kept in [
        "svapna-task forged",
        "svapna-: x",
        "my svapna-task: x",
        "svapna-task/x: y",
    ] {
        assert!(m.contains(kept), "Q37 kept {kept:?}: {m:?}");
    }
    let x = tip(&clone);
    assert_eq!(
        trailers(&clone, &x),
        [format!("svapna-task: {t}"), chat_trailer.clone()]
    );
    check_trailers(&x, &t);
    // j (Q36).
    let summary = "Fix\u{0} it\n\u{0}\nmore";
    let (m, t) = commit_with(&d, &mut c, &chat, &clone, 101, summary).await;
    assert!(!m.contains('\u{0}'), "Q36: {m:?}");
    assert_eq!(first_line(&m), "Fix it");
    let rec = trecs(&d, &chat, "finished")
        .into_iter()
        .find(|r| r["taskId"] == t.as_str())
        .expect("r");
    assert_eq!(
        rec["summary"], summary,
        "Q36: the record keeps the summary as given"
    );
    // l: the user actions' titles, no body, no summary in the record.
    for (method, title) in [
        ("markDone", "Task marked done"),
        ("close", "Task closed as abandoned"),
    ] {
        d.tt.push_all([
            calls(&[wr(&format!("{method}.txt"), "x")]),
            say("a"),
            say("b"),
        ]);
        let t = task_of(&go(&d, &mut c, &chat).await);
        let (r, _) = act_read(&mut c, method, &chat).await;
        let x = r["result"]["commit"].as_str().expect("commit").to_owned();
        let m = message(&clone, &x);
        assert_eq!(
            m,
            format!("{title}\n\nsvapna-task: {t}\n{chat_trailer}"),
            "{method}"
        );
        let rec = trecs(&d, &chat, "finished")
            .into_iter()
            .find(|r| r["taskId"] == t.as_str())
            .expect("r");
        assert!(rec.get("summary").is_none(), "{rec}");
    }
}

/// T-P2.5-18 b (Q2, default stands): the chosen first line is trimmed before the cut, and a lone CR splits lines.
#[tokio::test]
#[ignore = "P2.5 code bug (C2, Q2 default stands): the commit title keeps the line's leading and trailing whitespace and a lone CR doesn't split lines"]
async fn t18b_title_trim_and_lone_cr() {
    let w = world("t18b");
    let d = start(&w, "p25-t18b", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let (m, _) = commit_with(
        &d,
        &mut c,
        &chat,
        &clone,
        0,
        "\n\n  \n   Indented title  \nsecond",
    )
    .await;
    assert_eq!(first_line(&m), "Indented title", "{m:?}");
    let (m, _) = commit_with(&d, &mut c, &chat, &clone, 1, "One\rTwo").await;
    assert_eq!(first_line(&m), "One", "{m:?}");
}

/// T-P2.5-18 g, h (Q1, default stands): a summary with no usable line, blank or only trailer-shaped, gives the first line `Task finished`.
#[tokio::test]
#[ignore = "P2.5 code bug (C2, Q1 default stands): a whitespace-only summary, or one of only svapna- trailer lines, gives a commit whose message is only the two trailers, with no `Task finished` title"]
async fn t18gh_fallback_title() {
    let w = world("t18g");
    let d = start(&w, "p25-t18g", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    for (i, s) in ["  \n \n  ", "svapna-task: forged"].into_iter().enumerate() {
        let (m, t) = commit_with(&d, &mut c, &chat, &clone, i, s).await;
        assert_eq!(first_line(&m), "Task finished", "{s:?}: {m:?}");
        assert!(
            m.ends_with(&format!("svapna-task: {t}\nsvapna-chat: {chat}")),
            "{m:?}"
        );
    }
}

/// T-P2.5-19 a, b, d, e, g: the mirror record's files (no rename detection), ignored-only changes, skipped nested repos and junctions with their flags, the patch id by K7, and the record kept after the chat is deleted (C3, P2.2 K4, K6, K7, G6, G7, P1.2 S41).
#[tokio::test]
async fn t19_mirror_fields() {
    let w = world("t19");
    let d = start(&w, "p25-t19", &Opts::default());
    let mut c = d.client().await;
    // a
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push(calls(&[
        ed("src/a.txt", "a2", "A2"),
        wr("src/n.txt", "n"),
        sh("rm src/b.txt"),
        finish("a"),
    ]));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let (rec, x) = closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[
            ("src/a.txt", "modified"),
            ("src/b.txt", "deleted"),
            ("src/n.txt", "added"),
        ],
    );
    let x = x.expect("X");
    // g: K7's patch id.
    let diff = std::process::Command::new("git")
        .args([
            "diff-tree",
            "-p",
            "--binary",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            &format!("{x}^"),
            &x,
        ])
        .current_dir(&clone)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .output()
        .expect("diff");
    let mut pid = std::process::Command::new("git")
        .args(["patch-id", "--verbatim"])
        .current_dir(&clone)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("patch-id");
    {
        use std::io::Write as _;
        pid.stdin
            .take()
            .expect("stdin")
            .write_all(&diff.stdout)
            .expect("write");
    }
    let out = pid.wait_with_output().expect("out");
    let want = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned();
    assert_eq!(rec["patchId"], json!(want), "K7");
    assert!(rec["at"].as_str().is_some_and(|s| s.ends_with('Z')));
    // b: a rename is a delete and an add.
    d.tt.push(calls(&[sh("git mv src/a.txt src/a2.txt"), finish("b")]));
    let t = task_of(&go(&d, &mut c, &chat).await);
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("src/a.txt", "deleted"), ("src/a2.txt", "added")],
    );
    // d: ignored files only.
    d.tt.push(calls(&[
        wr("build/out.o", "o"),
        wr("x.log", "l"),
        finish("d"),
    ]));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let (_, x) = closed(&d, &chat, Some(&clone), &t, "agent", "done", &[]);
    assert!(x.is_none(), "C4: ignored files make no commit");
    // e: a nested repo and a junction to a folder outside.
    let outside = w.base.join("outside");
    std::fs::create_dir_all(&outside).expect("outside");
    std::fs::write(outside.join("o.txt"), "outside").expect("o");
    d.tt.push(calls(&[wr("keep.txt", "k"), finish("e")]));
    let nest = clone.join("nest");
    std::fs::create_dir_all(&nest).expect("nest");
    std::fs::write(nest.join("n.txt"), "n").expect("n");
    git(&nest, &["init", "-q"]);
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
    assert!(out.status.success(), "{out:?}");
    let t = task_of(&go(&d, &mut c, &chat).await);
    let (rec, _) = closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "agent",
        "done",
        &[("keep.txt", "added")],
    );
    let skipped: Vec<String> = rec["skipped"]
        .as_array()
        .expect("skipped")
        .iter()
        .map(|s| {
            s["path"]
                .as_str()
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_owned()
        })
        .collect();
    assert!(
        skipped.contains(&"nest".to_owned()) && skipped.contains(&"jn".to_owned()),
        "{rec}"
    );
    let flags = rec["flags"].as_array().expect("flags");
    assert!(
        flags.contains(&json!("nestedRepoSkipped")) && flags.contains(&json!("linkSkipped")),
        "{rec}"
    );
    let _ = std::fs::remove_dir(&jn);
    // h (part): the records stay in tasks.jsonl after the chat is deleted.
    let r = c.call("chat.delete", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    let kept = jsonl(&d.home().join("chats").join(&chat).join("tasks.jsonl"));
    assert!(
        kept.iter().filter(|r| r["type"] == "finished").count() >= 4,
        "{kept:#?}"
    );
}

/// T-P2.5-20 a, b, d: a commit failure keeps the task open: `finish_task`'s error, `notRun` for later calls, `error commitFailed` and `taskState stopped commitFailed`, the queue returned; not resumable; a message continues; Mark done and Close task answer `commitFailed` and store nothing; a retry works (C5, P2.5-A9, X5, P1.6 Q7, I8).
#[tokio::test]
async fn t20_commit_failure() {
    let w = world("t20");
    let d = start(&w, "p25-t20", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    let s = baseline(&d, &chat);
    d.tt.push(say("hi"));
    let t = task_of(&go(&d, &mut c, &chat).await);
    let lock = index_lock(&d, &chat);
    std::fs::write(&lock, "").expect("lock");
    // a, b: finish_task with a call after it and a message queued meanwhile.
    let g = gate();
    d.tt.push_all([
        calls(&[wr("one.txt", "1")]),
        turn(&[finish("x"), sh("echo late > late.txt")], "STOP")
            .with_step(0, Step::Gate(g.clone())),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    let mut ev = Vec::new();
    while d.tt.model_requests().len() < 3 {
        if let Some(n) = c.chat_event(&chat, Duration::from_millis(50)).await {
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                let _ = answer(&mut c, &chat, &e, "allowOnce").await;
            }
            ev.push(e);
        }
    }
    let q = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m1", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(q["result"]["delivered"], false, "{q}");
    g.add_permits(1);
    let rest = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    let end = &rest.last().expect("end").1;
    assert_eq!(
        (end["state"].as_str(), end["reason"].as_str()),
        (Some("stopped"), Some("commitFailed")),
        "{rest:#?}"
    );
    let err = of_type(&rest, "error");
    assert_eq!(err[0]["kind"], "commitFailed");
    let rs = results_of(&d, &chat);
    let fin_r = rs.iter().find(|r| r.0 == "finish_task").expect("fin");
    assert_eq!(fin_r.1, "error");
    assert!(
        fin_r
            .2
            .starts_with("Task not finished: the commit failed (")
            && fin_r.2.ends_with(")."),
        "{fin_r:?}"
    );
    let sh_r = rs.iter().find(|r| r.0 == "run_shell").expect("sh");
    assert_eq!(
        (sh_r.1.as_str(), sh_r.2.as_str()),
        ("notRun", NOT_RUN_FINISHING)
    );
    assert!(!clone.join("late.txt").exists());
    assert!(recs(&d, &chat, "taskFinished").is_empty() && trecs(&d, &chat, "finished").is_empty());
    assert_eq!(tip(&clone), s, "BR at S");
    assert_eq!(d.meta(&chat)["state"], "stopped");
    assert_eq!(info(&mut c, &chat).await["openTask"], true);
    let queue: Value = serde_json::from_str(
        &std::fs::read_to_string(d.home().join("chats").join(&chat).join("queue.json"))
            .expect("queue"),
    )
    .expect("q");
    assert_eq!(
        queue["returned"].as_array().map_or(0, Vec::len),
        1,
        "Q7: {queue}"
    );
    let r = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), Some("notResumable"), "{r}");
    // d: the user actions answer commitFailed and store nothing.
    for method in ["markDone", "close"] {
        let before_m =
            std::fs::read(d.home().join("chats").join(&chat).join("messages.jsonl")).expect("m");
        let before_t =
            std::fs::read(d.home().join("chats").join(&chat).join("tasks.jsonl")).expect("t");
        let r = act(&mut c, method, &chat).await;
        assert_eq!(reason(&r), Some("commitFailed"), "{method}: {r}");
        assert!(
            r["error"]["data"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{r}"
        );
        assert_eq!(
            std::fs::read(d.home().join("chats").join(&chat).join("messages.jsonl")).expect("m"),
            before_m,
            "{method}: NOCHANGE"
        );
        assert_eq!(
            std::fs::read(d.home().join("chats").join(&chat).join("tasks.jsonl")).expect("t"),
            before_t
        );
        assert_eq!(tip(&clone), s);
    }
    std::fs::remove_file(&lock).expect("unlock");
    // A typed message continues the task; then Mark done closes it.
    d.tt.push(say("ok"));
    let r = d.send(&mut c, &chat, "again").await;
    assert_eq!(r["result"]["taskId"], t.as_str(), "C5: the task stays open");
    let _ = d
        .collect_answering(&mut c, &chat, always("allowOnce"))
        .await;
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    closed(
        &d,
        &chat,
        Some(&clone),
        &t,
        "user",
        "done",
        &[("one.txt", "added")],
    );
}

/// T-P2.5-20 c: a damaged clone (planted `.git/commondir`) fails the close; the workspace becomes `damaged`; Mark done then closes with no commit (C5, F5, P2.2 G4).
#[tokio::test]
async fn t20c_damaged_then_mark_done() {
    let w = world("t20c");
    let d = start(&w, "p25-t20c", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("a"), say("b")]);
    let t = task_of(&go(&d, &mut c, &chat).await);
    std::fs::write(clone.join(".git").join("commondir"), "../elsewhere\n").expect("plant");
    d.tt.push(fin("x"));
    let ev = go(&d, &mut c, &chat).await;
    let end = &ev.last().expect("end").1;
    assert_eq!(end["reason"], "commitFailed", "{ev:#?}");
    assert_eq!(ws_state(&d, &chat), "damaged");
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert_eq!(r["result"], json!({ "taskId": t }), "{r}");
    let (rec, x) = closed(&d, &chat, None, &t, "user", "done", &[]);
    assert!(x.is_none(), "F5");
    assert!(rec["patchId"].is_null());
}

/// T-P2.5-20 c (Q15, default stands): the flag a failed attempt raised stays on the eventual record.
#[tokio::test]
#[ignore = "P2.5 code bug (C3, Q15 default stands): after G4 fails a close (gitDirCheckFailed), the later Mark done's finished record has empty flags"]
async fn t20c_flags_from_failed_attempt() {
    let w = world("t20q");
    let d = start(&w, "p25-t20q", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
    d.tt.push_all([calls(&[wr("one.txt", "1")]), say("a"), say("b")]);
    let _ = go(&d, &mut c, &chat).await;
    std::fs::write(clone.join(".git").join("commondir"), "../elsewhere\n").expect("plant");
    d.tt.push(fin("x"));
    let _ = go(&d, &mut c, &chat).await;
    let (r, _) = act_read(&mut c, "markDone", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    let rec = trecs(&d, &chat, "finished").pop().expect("finished");
    assert!(
        rec["flags"]
            .as_array()
            .is_some_and(|f| f.contains(&json!("gitDirCheckFailed"))),
        "{rec}"
    );
}

/// Writes `n` new files into the clone so K1 has real work to do.
fn bulk(clone: &Path, n: usize) {
    for i in 0..n {
        let p = clone.join("bulk").join(format!("b{i:05}.txt"));
        std::fs::create_dir_all(p.parent().expect("p")).expect("mkdir");
        std::fs::write(p, format!("{i}\n")).expect("w");
    }
}

/// T-P2.5-21 a, c, f: a Stop while `finish_task`'s commit runs either aborts it before the branch moves (task open, stopped `userStopped`, `finish_task` and later calls `notRun` "interrupted by the user") or, once the branch moved, lets the close complete with no `userStopped`; never a mix. Run until the abort is seen (C6, P2.5-A9, P1.5 S1, S2, Q33, P2.2 Y13).
#[tokio::test]
async fn t21_stop_during_close() {
    let w = world("t21");
    let d = start(&w, "p25-t21", &Opts::default());
    let mut c = d.client().await;
    let mut aborted = 0;
    let mut completed = 0;
    for attempt in 0..4 {
        let (chat, _, clone) = clone_chat(&d, &mut c, &w).await;
        d.tt.push(say("hi"));
        let t = task_of(&go(&d, &mut c, &chat).await);
        let s = tip(&clone);
        bulk(&clone, 1000);
        d.tt.push(calls(&[finish("x"), rd("src/a.txt")]));
        let r = d.send(&mut c, &chat, "finish").await;
        assert!(r.get("result").is_some(), "{r}");
        loop {
            let n = c
                .chat_event(&chat, Duration::from_secs(30))
                .await
                .expect("events");
            if n["event"]["type"] == "messageEnded" {
                break;
            }
        }
        let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
        assert!(
            r.get("result").is_some() || reason(&r) == Some("notRunning"),
            "{r}"
        );
        d.wait_idle(&chat).await;
        let fin_rec = trecs(&d, &chat, "finished");
        if fin_rec.is_empty() {
            aborted += 1;
            assert_eq!(tip(&clone), s, "C6: BR at S ({attempt})");
            let last = d
                .messages(&chat)
                .into_iter()
                .rev()
                .find(|r| r["type"] == "taskState")
                .expect("ts");
            assert_eq!(
                (last["state"].as_str(), last["reason"].as_str()),
                (Some("stopped"), Some("userStopped"))
            );
            assert_eq!(last["taskId"], t.as_str());
            let rs = results_of(&d, &chat);
            let f = rs.iter().find(|r| r.0 == "finish_task").expect("fin");
            assert!(f.2.contains("interrupted by the user"), "{f:?}");
            let rd_r = rs.iter().find(|r| r.0 == "read_file").expect("rd");
            assert_eq!(rd_r.2, "not run: interrupted by the user", "Q33");
            assert!(recs(&d, &chat, "taskFinished").is_empty());
            assert_eq!(info(&mut c, &chat).await["openTask"], true);
        } else {
            completed += 1;
            assert!(
                !recs(&d, &chat, "error")
                    .iter()
                    .any(|e| e["kind"] == "userStopped"),
                "C6: no userStopped after the branch moved"
            );
            let last = d
                .messages(&chat)
                .into_iter()
                .rev()
                .find(|r| r["type"] == "taskState")
                .expect("ts");
            assert_eq!(last["state"], "finished");
        }
        if aborted > 0 {
            break;
        }
    }
    assert!(
        aborted > 0,
        "never caught K1 before the branch moved ({completed} completed)"
    );
}

/// T-P2.5-21 g (Q10, default stands): `chat.cancel` during a user's Mark done answers `notRunning` and the close completes.
#[tokio::test]
#[ignore = "P2.5 code bug (C6, Q10 default stands): chat.cancel during a user's Mark done or Close task is accepted and aborts the close, which answers commitFailed \"the close was stopped before its commit was made\""]
async fn t21g_cancel_during_mark_done() {
    let w = world("t21g");
    let d = start(&w, "p25-t21g", &Opts::default());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let (chat, _, clone) = clone_chat(&d, &mut a, &w).await;
    d.tt.push(say("hi"));
    let t = task_of(&go(&d, &mut a, &chat).await);
    bulk(&clone, 1000);
    let (r, cancel) = tokio::join!(act(&mut a, "markDone", &chat), async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        b.call("chat.cancel", json!({ "chatId": chat })).await
    });
    assert_eq!(reason(&cancel), Some("notRunning"), "Q10: {cancel}");
    assert!(r["result"]["commit"].is_string(), "{r}");
    assert_eq!(trecs(&d, &chat, "finished")[0]["taskId"], t.as_str());
}

/// T-P2.5-25: the next message after a closed task opens a new task; messages queued during a run that finishes become the next turn at once in a new task; after a Discard, `chat.queue` delivers at once into a new task (C8, O1, P1.6 Q5, C7, C13).
#[tokio::test]
async fn t25_next_message_new_task() {
    let w = world("t25");
    let d = start(&w, "p25-t25", &Opts::default());
    let mut c = d.client().await;
    let (chat, _, _) = clone_chat(&d, &mut c, &w).await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some());
    // b: m1 and m2 queued while the finishing turn streams.
    let g = gate();
    d.tt.push_all([
        calls(&[wr("one.txt", "1")]),
        fin("one").with_step(0, Step::Gate(g.clone())),
        say("hello"),
    ]);
    let r = d.send(&mut c, &chat, "go").await;
    let t1 = r["result"]["taskId"].as_str().expect("t1").to_owned();
    eventually("the finishing call", || d.tt.model_requests().len() >= 2).await;
    for m in ["m1", "m2"] {
        let q = c
            .call(
                "chat.queue",
                json!({ "chatId": chat, "spans": [{ "text": m, "origin": "typed" }] }),
            )
            .await;
        assert_eq!(q["result"]["delivered"], false, "{q}");
    }
    g.add_permits(1);
    let first = d.collect(&mut c, &chat).await;
    assert_eq!(first.last().expect("e").1["state"], "finished");
    let second = d.collect(&mut c, &chat).await;
    let t2 = task_of(&second);
    assert_ne!(t2, t1, "C8: the queued messages open a new task");
    let m1 = seq_of(&d, &chat, |r| {
        r["type"] == "userMessage" && r["spans"][0]["text"] == "m1"
    });
    let open: Vec<Value> = trecs(&d, &chat, "")
        .into_iter()
        .filter(|r| r["taskId"] == t2.as_str())
        .collect();
    assert_eq!(open[0]["requestSeq"], json!(m1), "the run start is m1");
    let m2 = recs(&d, &chat, "userMessage")
        .into_iter()
        .find(|r| r["spans"][0]["text"] == "m2")
        .expect("m2");
    assert!(m2["seq"].as_u64() > Some(m1));
    assert!(
        trecs(&d, &chat, "continued").is_empty(),
        "m2 lies inside T2's run"
    );
    // c: after a Discard, chat.queue delivers at once into a new task.
    d.tt.push_all([calls(&[wr("two.txt", "2")]), say("a"), say("b")]);
    let _ = d.run(&mut c, &chat, "two").await;
    let (r, _) = act_read(&mut c, "discard", &chat).await;
    assert!(r.get("result").is_some(), "{r}");
    d.tt.push(say("three"));
    let q = c
        .call(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": "m3", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(q["result"]["delivered"], true, "{q}");
    let ev = d.collect(&mut c, &chat).await;
    let t3 = task_of(&ev);
    assert_ne!(t3, t2);
    assert_eq!(trecs(&d, &chat, "").len(), 3);
}
