//! A failed run and what the agent gets (F): T-O3-22 to 26, and F7 (O0-P).

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::h::*;

/// T-O3-22, 25 (F1, F2, F4, N12): the layer, the name, the exit code and the output, in O0-P's words; the tool line names the check, cut to 60 characters.
#[tokio::test]
async fn t22_what_the_agent_gets() {
    let g = G::new("t22");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let three = ck("three", "echo out; echo err >&2; exit 3");
    g.set(&mut c, &chat, &cfg(vec![three], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    let text = "Task not finished: the check \"three\" under Tests failed with exit code 3. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.\nOutput:\nout\nerr";
    let said = g.answers(&chat);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].0, "error");
    assert_eq!(said[0].1.trim_end_matches('\n'), text);
    let shown = of_type(&ev, "toolResult")
        .into_iter()
        .find(|e| e["name"] == "finish_task")
        .expect("result");
    assert_eq!(shown["display"], "checks failed: three");
    let told = response_text(&g.d.tt.model_requests()[2], "finish_task");
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("failed with exit code 3"), "{told:?}");
    g.audit(&chat, &ev);

    let long = format!("{}\"q\"{}", "n".repeat(50), "m".repeat(27));
    let config = cfg(vec![], vec![ex(&long, 1)]);
    let ev = g.retry(&mut c, &chat, &config, true).await;
    let shown = of_type(&ev, "toolResult")[0].clone();
    let cut: String = long.chars().take(60).collect();
    assert_eq!(shown["display"], format!("checks failed: {cut}…"));
    let text = format!(
        "Task not finished: the check \"{}…\" under Constraints failed with exit code 1. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.\nOutput:\n(no output)",
        cut.replace('"', "'")
    );
    assert_eq!(g.answers(&chat).pop(), Some(("error".to_owned(), text)));
    let failed = &g.finished(&chat)[1]["failed"];
    assert_eq!(failed, &json!({ "layer": "constraints", "name": long }));
    g.audit(&chat, &ev);
}

/// T-O3-23 (F2, S11, N7, O3-A7): a megabyte of coloured output reaches the agent as 4,000 and 4,000 cleaned characters; the log keeps the raw copy.
#[tokio::test]
async fn t23_the_output_is_cut() {
    let g = G::new("t23");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let line = |n: usize| format!("{n:06} the quick brown fox");
    let raw: String = (0..28_000)
        .map(|n| format!("\u{1b}[31m{}\u{1b}[0m\n", line(n)))
        .chain(["10%\r50%\r100%".to_owned()])
        .collect();
    let clean: String = (0..28_000)
        .map(|n| line(n) + "\n")
        .chain(["100%".to_owned()])
        .collect();
    assert!(raw.len() > 1_000_000 && raw.len() < 1_048_576);
    std::fs::write(g.mark("raw"), &raw).expect("raw");
    let big = ck("big", &format!("cat {}; exit 1", g.at("raw")));
    g.set(&mut c, &chat, &cfg(vec![big], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    let said = g.answers(&chat)[0].1.clone();
    let output = said.split_once("\nOutput:\n").expect("output").1;
    let total = clean.chars().count();
    let head: String = clean.chars().take(4_000).collect();
    let tail: String = clean.chars().skip(total - 4_000).collect();
    let middle = output
        .strip_prefix(&head)
        .and_then(|rest| rest.strip_suffix(&tail))
        .unwrap_or_else(|| panic!("{output}"));
    let left = svapna_agent::shell::cut_marker(total - 8_000);
    assert_eq!(middle.trim_matches('\n'), left);
    assert_eq!(g.logged(&chat)[0]["output"], raw, "the log's raw copy");
    g.audit(&chat, &ev);
}

/// T-O3-23 (F2, N7, P2.3 E3, O4, O3-A7): a token from the daemon's environment is hidden in the result and the log, also when a colour code splits it.
#[tokio::test]
async fn t23_a_token_is_redacted() {
    let token = format!("{}{}", "v7Kq2mXw", "Zr4Tn8Bc1Yd5Hf9Lg3Ps6Jk0Va2Ue4Qi");
    if !is_child() {
        in_child(
            "d_failure::t23_a_token_is_redacted",
            &[("FOO_TOKEN", token)],
        );
        return;
    }
    assert_eq!(token.len(), 40);
    let g = G::new("t23t");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let leak = ck(
        "leak",
        "echo \"a $FOO_TOKEN b\"; printf '%s\\033[31m%s' \"${FOO_TOKEN:0:20}\" \"${FOO_TOKEN:20}\"; exit 1",
    );
    g.set(&mut c, &chat, &cfg(vec![leak], vec![])).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    let said = g.answers(&chat)[0].1.clone();
    assert!(
        said.ends_with("\nOutput:\na [redacted:FOO_TOKEN] b\n[redacted:FOO_TOKEN]"),
        "{said}"
    );
    let log = word(&g.logged(&chat)[0]["output"]);
    assert!(log.starts_with("a [redacted:FOO_TOKEN] b\n"), "{log}");
    assert!(!said.contains(&token) && !log.contains(&token));
    g.audit(&chat, &ev);
}

/// T-O3-24 (F3, S1, N4): a failed run commits and resets nothing, its result follows `gateFinished`, the calls after it never run and the loop goes on.
#[tokio::test]
async fn t24_the_task_stays_open() {
    let g = G::new("t24");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let before = tip(&chat.clone);
    let head = gout(&chat.clone, &["rev-parse", "HEAD"]);
    let fmt = ck("fmt", "printf 'formatted\\n' >> src/a.txt");
    g.set(&mut c, &chat, &cfg(vec![fmt, fail("f")], vec![]))
        .await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[finish("x"), sh(&format!("touch {}", g.at("later")))]),
        say("it failed"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(tip(&chat.clone), before);
    assert_eq!(gout(&chat.clone, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        std::fs::read_to_string(chat.clone.join("src").join("a.txt")).expect("a.txt"),
        "a1\nA2\na3\nformatted\n"
    );
    let records = g.d.messages(&chat.id);
    let at = records
        .iter()
        .position(|r| r["type"] == "gateFinished")
        .expect("gateFinished");
    let next: Vec<Value> = records[at + 1..at + 3]
        .iter()
        .map(|r| json!([r["type"], r["name"], r["outcome"]]))
        .collect();
    assert_eq!(
        next,
        [
            json!(["toolResult", "finish_task", "error"]),
            json!(["toolResult", "run_shell", "notRun"]),
        ]
    );
    assert_eq!(records[at + 2]["modelCopy"]["message"], NOT_RUN_FINISHING);
    assert!(!g.marked("later"));
    assert_eq!(recs(&g.d, &chat.id, "taskFinished"), Vec::<Value>::new());
    assert_eq!(g.d.tt.model_requests().len(), 3);
    assert_eq!(info(&mut c, &chat.id).await["openTask"], true);
    g.audit(&chat, &ev);
}

/// T-O3-26 (F5, F6, P1.4 K2): three identical failures in a row stop the run; a changed summary or an `ok` call between them doesn't.
#[tokio::test]
async fn t26_the_breaker() {
    let g = G::new("t26");
    let mut c = g.d.client().await;
    let config = ProjectConfig {
        gate_retries: 5,
        ..cfg(vec![fail("f")], vec![])
    };
    let same = g.chat(&mut c).await;
    g.set(&mut c, &same, &config).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        fin("same"),
        fin("same"),
        fin("same"),
    ]);
    let ev = g.go(&mut c, &same).await;
    assert_eq!(end_state(&ev)["state"], "stopped");
    assert_eq!(end_state(&ev)["reason"], "repeatedToolFailure");
    let book = g.seams.book().expect("book");
    assert_eq!(book.failed_runs(&g.task_id(&same)), 3);
    assert_eq!(recs(&g.d, &same.id, "taskFinished"), Vec::<Value>::new());
    g.audit(&same, &ev);

    let varied = g.chat(&mut c).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        fin("s1"),
        fin("s2"),
        fin("s3"),
        say("it fails"),
    ]);
    let ev = g.go(&mut c, &varied).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    g.audit(&varied, &ev);

    let edited = g.chat(&mut c).await;
    for n in 1..5 {
        let edit = if n == 1 {
            wr("src/n.txt", "b1\n")
        } else {
            ed("src/n.txt", &format!("b{}", n - 1), &format!("b{n}"))
        };
        g.d.tt.push_all([calls(&[edit]), fin("same")]);
    }
    g.d.tt.push(say("it fails"));
    let ev = g.go(&mut c, &edited).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert_eq!(g.finished(&edited).len(), 4);
    g.audit(&edited, &ev);
}

/// F7 (O0-P 3b; ruled 19 Dec): no reminder follows a gate failure; a later run of the same task still gets its one reminder.
#[tokio::test]
async fn f7_no_reminder_after_a_failure() {
    let g = G::new("f7");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![fail("f")], vec![])).await;
    let reminders = || {
        recs(&g.d, &chat.id, "harnessNote")
            .into_iter()
            .filter(|n| n["kind"] == "reminder")
            .count()
    };
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        fin("x"),
        calls(&[ed("src/a.txt", "a3", "A3")]),
        say("the check is broken, not the code"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    assert_eq!((reminders(), g.d.tt.remaining()), (0, 0));
    g.audit(&chat, &ev);
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a1", "A1")]),
        say("done"),
        say("really done"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!((reminders(), g.d.tt.remaining()), (1, 0));
    g.audit(&chat, &ev);
}

/// T-AO-15 (P2.5 AO1): a task whose last `finish_task` the checks failed isn't closed silently, even with its change undone; its next `finish_task` closes it.
#[tokio::test]
async fn ao15_failed_finish_stays_open() {
    let g = G::new("ao15");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![fail("unit")], vec![])).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        fin("x"),
        calls(&[ed("src/a.txt", "A2", "a2")]),
        say("I put it back; what now?"),
    ]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting");
    let t = task_of(&ev);
    assert_eq!(recs(&g.d, &chat.id, "taskFinished"), Vec::<Value>::new());
    let still = || say("Still waiting for you.");
    g.d.tt.push_all([still(), still()]);
    let ev = g.go(&mut c, &chat).await;
    assert_eq!(
        (task_of(&ev), &end_state(&ev)["state"]),
        (t, &json!("waiting")),
        "{ev:#?}"
    );
    g.d.tt.push(fin("Nothing to change."));
    let _ = g.go(&mut c, &chat).await;
    assert_eq!(g.task_finished(&chat)["by"], "agent");
}
