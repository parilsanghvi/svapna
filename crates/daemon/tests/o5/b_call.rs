//! The call from inside the gate: Stop and Mark done during it, its failures, rows, log records and usage (K7 to K9, V6, H4, U1 to U3, D3): T-O5-22, 23, 27 to 30, 67, 76 to 78 and 81.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::gate::CompletionAnswer;
use svapna_daemon_lib::provider::KeyStore as _;
use svapna_protocol::CompletionCause;

use crate::j::*;

/// The judge's answer with its own usage (input, cached, output), or none, and model version `v1`.
fn metered(answer: &str, usage: Option<(u64, u64, u64)>) -> Reply {
    let mut chunk = json!({
        "modelVersion": "v1",
        "candidates": [{ "index": 0, "finishReason": "STOP",
            "content": { "role": "model", "parts": [{ "text": answer }] } }],
    });
    if let Some((input, cached, output)) = usage {
        chunk["usageMetadata"] = json!({ "promptTokenCount": input, "cachedContentTokenCount": cached,
            "candidatesTokenCount": output, "totalTokenCount": input + output });
    }
    Reply::sse(&[chunk])
}

#[track_caller]
fn cut_row(row: &Value) {
    assert_eq!(row["attempts"], 1, "{row}");
    assert_eq!(row["tokensComplete"], false, "{row}");
    for key in ["inputTokens", "outputTokens", "cachedInputTokens"] {
        assert!(row[key].is_null(), "{row}");
    }
}

fn stopped_layer() -> Value {
    json!({ "layer": "completion", "state": "stopped", "checks": [] })
}

/// T-O5-27, 70, 71, 76, 79 (K7, H7, H8, U1, D1, D3, O3 R1): Stop during the call, its re-ask or its retry wait cancels it: no verdict, no record for the cut call, its row without tokens; the next `NOT_DONE` is the first.
#[tokio::test]
async fn t27_stop_during_the_call() {
    let w = J::new("t27");
    let mut c = w.d.client().await;
    for (row, script, asked, complete) in [
        ("call", vec![silent()], 1, 0),
        ("re-ask", vec![say("done"), silent()], 2, 1),
        ("retry wait", vec![quick_429("30s")], 1, 0),
    ] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        let before = w.asked().len();
        w.judge(script);
        w.begin(&mut c, &chat, vec![edit(), fin("x")]).await;
        let mut ev = w.until_asked(&mut c, &chat, before + asked).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        w.stop(&mut c, &chat).await;
        ev.extend(w.rest(&mut c, &chat).await);
        assert_eq!(end_state(&ev)["reason"], "userStopped", "{row}");
        assert_eq!(w.ends(&chat), ["stopped"], "{row}");
        assert_eq!(w.completion(&chat), [stopped_layer()], "{row}");
        assert_eq!(w.answers(&chat), [("error".to_owned(), STOPPED.to_owned())]);
        assert_eq!(w.asked().len(), before + asked, "{row}");
        let rows = w.rows(&chat);
        assert_eq!(rows.len(), asked, "{row}: {rows:#?}");
        cut_row(rows.last().expect("a row"));
        assert_eq!(w.calls_logged(&chat).len(), complete, "{row}");
        assert_eq!(w.failed_runs(&chat), 0, "{row}");
        assert_eq!(w.floor(&chat), [], "{row}");
        assert_eq!(info(&mut c, &chat.id).await["openTask"], true, "{row}");
        w.audit(&chat, &ev);
        w.d.wait_idle(&chat.id).await;

        w.says(&["NOT_DONE x"]);
        w.d.tt.push_all([fin("y"), say("it failed")]);
        let ev = w.go(&mut c, &chat).await;
        assert_eq!(w.completion(&chat)[1], not_done("failed", "x"), "{row}");
        assert_eq!(w.failed_runs(&chat), 1, "{row}");
        w.audit(&chat, &ev);
        w.d.wait_idle(&chat.id).await;
    }
}

/// T-O5-27, 14, 70, 72 (K7, G6, U1, O3 M2): Mark done during the call cancels it and closes the task as the user's, with no further request.
#[tokio::test]
async fn t27_mark_done_during_the_call() {
    let w = J::new("t27m");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.says(&["NOT_DONE a"]);
    w.judge([silent()]);
    w.begin(&mut c, &chat, vec![edit(), fin("x"), fin("y")])
        .await;
    let mut ev = w.until_asked(&mut c, &chat, 2).await;
    let mut other = w.d.client().await;
    let r = act(&mut other, "markDone", &chat.id).await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    ev.extend(w.rest(&mut c, &chat).await);
    assert_eq!(w.ends(&chat), ["failed", "cancelled"]);
    assert_eq!(w.completion(&chat)[1], stopped_layer());
    assert_eq!(w.answers(&chat)[1], ("ok".to_owned(), CANCELLED.to_owned()));
    assert_eq!(w.task_finished(&chat)["by"], "user");
    let rows = w.rows(&chat);
    assert_eq!(rows.len(), 2);
    cut_row(&rows[1]);
    assert_eq!(w.calls_logged(&chat).len(), 1);
    assert_eq!(w.asked().len(), 2);
    w.audit(&chat, &ev);
}

/// T-O5-27, 76 (K7, U1): Stop while the input is still being gathered: no request, no row, no record.
#[tokio::test]
async fn t27_stop_while_the_input_is_built() {
    let w = J::new("t27b");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let reached = Arc::new(AtomicBool::new(false));
    let (go, wait) = mpsc::channel::<()>();
    let mut arm = Some((wait, Arc::clone(&reached)));
    w.seams.after_t1(Some(Box::new({
        let keys = w.keys.clone();
        move || {
            if let Some((wait, reached)) = arm.take() {
                before_next(&keys, move || {
                    reached.store(true, Ordering::SeqCst);
                    let _ = wait.recv_timeout(Duration::from_mins(1));
                });
            }
        }
    })));
    w.begin(&mut c, &chat, vec![edit(), fin("x")]).await;
    let mut ev = w
        .until(&mut c, &chat, || reached.load(Ordering::SeqCst))
        .await;
    w.stop(&mut c, &chat).await;
    go.send(()).expect("go");
    ev.extend(w.rest(&mut c, &chat).await);
    assert_eq!(w.ends(&chat), ["stopped"]);
    assert_eq!(w.completion(&chat), [stopped_layer()]);
    assert_eq!((w.asked().len(), w.rows(&chat).len()), (0, 0));
    assert_eq!(w.calls_logged(&chat).len(), 0);
    w.audit(&chat, &ev);
}

/// T-O5-28, 53 (K8, A2 N6, I12): the agent's requests hold only the result's text, and no agent record or replayed history has the call.
#[tokio::test]
async fn t28_not_an_agent_call() {
    let w = J::new("t28");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let reasons = "add a test for empty input";
    w.says(&["done", &format!("NOT_DONE {reasons}"), "DONE"]);
    let again = calls(&[ed("src/a.txt", "a3", "A3")]);
    let ev = w.task(&mut c, &chat, [again, fin("y")]).await;
    assert_eq!(w.ends(&chat), ["failed", "passed"]);
    let requests = w.agent_asked();
    let history = c.call("chat.get", json!({ "chatId": chat.id })).await;
    let mut logged = w.d.log(&chat.id);
    logged.retain(|r| r["type"] == "modelCall");
    assert_eq!(logged.len(), requests.len(), "one L6 record per agent call");
    let mut texts: Vec<String> = requests.iter().map(|r| r.body.to_string()).collect();
    texts.push(history.to_string());
    texts.extend(logged.iter().map(Value::to_string));
    for text in &texts {
        for held in ["completion_input", REASK, "testsAndCheckConfig"] {
            assert!(!text.contains(held), "{held}: {text}");
        }
    }
    let told = response_text(&requests[2], "finish_task");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(reasons), "{told:?}");
    w.audit(&chat, &ev);
}

/// T-O5-22, 23, 25, 67, 79 (V6, H4, D1, D3, U1, O5-A9): each failure of the call is recorded with its cause, the task commits, the run goes on, and the floor is told.
#[tokio::test]
async fn t67_a_judge_that_could_not_run() {
    use CompletionCause as Cause;
    let w = J::new("t67");
    let mut c = w.d.client().await;
    let safety = Reply::sse(&[chunk(&[text("DONE")], Some("SAFETY"))]);
    let cut = Reply::sse(&[chunk(&[text("DONE")], None)]);
    let tool = turn(&[call("read_file", &json!({ "path": "x" }))], "STOP");
    for (script, cause, logged) in [
        (
            vec![error(503, "UNAVAILABLE")],
            Cause::Transient,
            "transient",
        ),
        (vec![per_day()], Cause::QuotaExhausted, "quotaExhausted"),
        (
            vec![error(404, "NOT_FOUND")],
            Cause::ModelNotFound,
            "modelNotFound",
        ),
        (
            vec![error(403, "PERMISSION_DENIED")],
            Cause::AuthFailed,
            "authFailed",
        ),
        (
            vec![error(400, "INVALID_ARGUMENT")],
            Cause::InvalidRequest,
            "invalidRequest",
        ),
        (vec![safety], Cause::Blocked, "blocked"),
        (vec![cut], Cause::Transient, "transient"),
        (vec![tool], Cause::MalformedVerdict, "malformedVerdict"),
        (
            vec![say("done"), say("DONE.")],
            Cause::MalformedVerdict,
            "DONE.",
        ),
    ] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        let (asked, before) = (script.len(), w.asked().len());
        w.judge(script);
        let ev = w.task(&mut c, &chat, []).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{logged}");
        assert_eq!(w.asked().len(), before + asked, "{logged}");
        w.closes(&chat);
        let layer = &w.completion(&chat)[0];
        assert_eq!(layer["state"], "couldNotRun", "{logged}: {layer}");
        let verdict = &layer["verdict"];
        assert_eq!(verdict["result"], "couldNotRun", "{logged}: {verdict}");
        assert_eq!(verdict["cause"], json!(cause), "{logged}: {verdict}");
        assert_eq!(verdict["model"], MODEL, "{logged}: {verdict}");
        for key in ["reasons", "source"] {
            assert_eq!(verdict.get(key), None, "{logged}: {verdict}");
        }
        assert_eq!(w.floor(&chat), [CompletionAnswer::CouldNotRun { cause }]);
        assert_eq!(w.rows(&chat).len(), asked, "{logged}");
        let logs = w.calls_logged(&chat);
        assert_eq!(logs.len(), asked, "{logged}");
        assert_eq!(logs[asked - 1]["result"], logged);
        assert_eq!(w.failed_runs(&chat), 0, "{logged}");
        w.audit(&chat, &ev);
        w.settled(&chat).await;
    }
}

/// T-O5-22, 67, 79, 81 (K2, V6, H4, D1, D3): no response in 60 s is a timeout, asked once, and an earlier `notDone` still reaches the floor.
#[tokio::test]
async fn t67_a_timeout_after_a_not_done() {
    let clock = ManualClock::default();
    let opts = Opts {
        clock: Some(Arc::new(clock.clone())),
        ..Opts::default()
    };
    let w = J::with("t67t", opts);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.says(&["NOT_DONE a"]);
    w.judge([silent()]);
    w.begin(&mut c, &chat, vec![edit(), fin("x"), fin("y")])
        .await;
    let mut ev = w.until_asked(&mut c, &chat, 2).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    clock.advance(Duration::from_secs(59));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(w.finished(&chat).len(), 1, "59 s is not a timeout");
    clock.advance(Duration::from_secs(1));
    ev.extend(w.rest(&mut c, &chat).await);
    assert_eq!(w.asked().len(), 2, "no retry");
    assert_eq!(w.completion(&chat)[1], could_not_run("timeout"));
    let log = &w.calls_logged(&chat)[1];
    assert_eq!(log["result"], "timeout", "{log}");
    assert_eq!(log["latencyMs"], 60_000, "{log}");
    w.closes(&chat);
    let first = CompletionAnswer::NotDone {
        reasons: "a".to_owned(),
    };
    let cause = CompletionCause::Timeout;
    assert_eq!(
        w.floor(&chat),
        [first, CompletionAnswer::CouldNotRun { cause }]
    );
    w.audit(&chat, &ev);
}

/// T-O5-23, 76 (V6, U1, P1.3 I8; SQ12): a key gone by the time of the call: no request, no row, and the task commits.
#[tokio::test]
async fn t23_no_key() {
    let w = J::new("t23");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let entry = svapna_daemon_lib::gemini_entry(w.d.home()).expect("entry");
    w.seams.after_t1(Some(Box::new({
        let (keys, stored) = (w.keys.clone(), w.d.keys.clone());
        move || {
            let (next, stored, entry) = (keys.clone(), stored.clone(), entry.clone());
            before_next(&keys, move || {
                before_next(&next, move || stored.delete(&entry).expect("delete"));
            });
        }
    })));
    let ev = w.task(&mut c, &chat, []).await;
    assert_eq!(w.completion(&chat), [could_not_run("authFailed")]);
    assert_eq!((w.asked().len(), w.rows(&chat).len()), (0, 0));
    w.closes(&chat);
    w.audit(&chat, &ev);
}

/// T-O5-76, 77 (U1, U4, P1.2 U1, S40): a row for each call, its owner the task: one for a call and its retry, two with a re-ask, null for tokens never reported; the day's totals the quota stop reads count them under their own role.
#[tokio::test]
async fn t76_rows() {
    let w = J::new("t76");
    let mut c = w.d.client().await;
    let full = |answer: &str| metered(answer, Some((1000, 100, 50)));
    let good = json!([1, true, 1000, 100, 50]);
    for (script, want) in [
        (vec![full("DONE")], json!([good])),
        (
            vec![quick_429("0s"), full("DONE")],
            json!([[2, true, 1000, 100, 50]]),
        ),
        (vec![full("done"), full("DONE")], json!([good, good])),
        (
            vec![metered("DONE", None)],
            json!([[1, true, null, null, null]]),
        ),
    ] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        w.judge(script);
        let ev = w.task(&mut c, &chat, []).await;
        let rows = w.rows(&chat);
        let got: Value = rows
            .iter()
            .map(|r| {
                json!([
                    r["attempts"],
                    r["tokensComplete"],
                    r["inputTokens"],
                    r["cachedInputTokens"],
                    r["outputTokens"]
                ])
            })
            .collect();
        assert_eq!(got, want);
        for r in &rows {
            assert_eq!(r["owner"], task_of(&ev), "{r}");
            assert_eq!(r["model"], MODEL, "{r}");
        }
        w.audit(&chat, &ev);
        w.settled(&chat).await;
    }
    let totals =
        w.d.daemon
            .store()
            .usage_totals(svapna_store::Provider::Gemini)
            .expect("totals");
    let calls = |role: &str| -> u64 {
        let days = totals.days.values();
        days.filter_map(|roles| roles.get(role))
            .map(|t| t.calls)
            .sum()
    };
    assert_eq!((calls(ROLE), calls("wake")), (5, 8), "T-O5-77: {totals:?}");
}

/// T-O5-77, 78 (U2, U3, U4, P3, A3 U2, UI-2 US2): the task's third bucket sums its completion calls, which are in neither other bucket; a call without counts is counted apart.
#[tokio::test]
async fn t78_the_third_bucket() {
    let w = J::new("t78");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.judge([
        metered("done", Some((1000, 0, 50))),
        metered("DONE", Some((1200, 100, 40))),
    ]);
    let ev = w.task(&mut c, &chat, []).await;
    let usage = &w.task_finished(&chat)["usage"];
    assert_eq!(
        usage["completionJudge"],
        json!({ "calls": 2, "inputTokens": 2200, "cachedInputTokens": 100, "outputTokens": 90 })
    );
    assert_eq!(usage["agent"]["calls"], 2, "{usage}");
    assert_eq!(usage["agent"]["inputTokens"], 20, "{usage}");
    assert_eq!(usage["judge"]["calls"], 0, "{usage}");
    assert_eq!(usage["judge"]["escalations"], 0, "{usage}");
    w.audit(&chat, &ev);

    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.judge([metered("done", Some((1000, 0, 50))), metered("DONE", None)]);
    w.task(&mut c, &chat, []).await;
    assert_eq!(
        w.task_finished(&chat)["usage"]["completionJudge"],
        json!({ "calls": 2, "inputTokens": 1000, "cachedInputTokens": 0, "outputTokens": 50, "unknownCalls": 1 })
    );

    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.says(&["NOT_DONE a"]);
    w.task(&mut c, &chat, [say("it failed")]).await;
    w.d.wait_idle(&chat.id).await;
    let r = act(&mut c, "discard", &chat.id).await;
    assert!(r.get("result").is_some(), "{r}");
    let gone = recs(&w.d, &chat.id, "taskDiscarded")
        .pop()
        .expect("taskDiscarded");
    assert_eq!(gone["usage"]["completionJudge"]["calls"], 1, "{gone}");

    let chat = w.chat_with(&mut c, &cfg(vec![pass("p")], vec![])).await;
    w.task(&mut c, &chat, []).await;
    assert_eq!(
        w.task_finished(&chat)["usage"]["completionJudge"],
        json!({ "calls": 0, "inputTokens": 0, "cachedInputTokens": 0, "outputTokens": 0 })
    );
}

/// T-O5-81 (D3, A3 U4, O5-A19): a record for each call that returned, with the input's hash and size and never its text.
#[tokio::test]
async fn t81_the_call_log() {
    let w = J::new("t81");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.judge([
        metered("done", Some((7, 1, 2))),
        metered("DONE", Some((8, 0, 1))),
    ]);
    let ev = w.task(&mut c, &chat, []).await;
    let body = &w.asked()[0].body;
    let content = body["contents"][0]["parts"][0]["text"]
        .as_str()
        .expect("text");
    let logs = w.calls_logged(&chat);
    assert_eq!(logs.len(), 2);
    for (log, (re_ask, result)) in logs.iter().zip([(false, "done"), (true, "DONE")]) {
        for (key, value) in json!({
            "taskId": task_of(&ev), "run": 1, "reAsk": re_ask, "model": MODEL,
            "modelVersion": "v1", "attempts": 1, "result": result,
            "inputSha256": svapna_agent::rules::sha256_hex(content.as_bytes()),
            "inputBytes": content.len(),
        })
        .as_object()
        .expect("fields")
        {
            assert_eq!(&log[key], value, "{key}: {log}");
        }
        assert!(log["latencyMs"].is_u64(), "{log}");
    }
    assert_eq!(logs[0]["usage"]["inputTokens"], 7, "{}", logs[0]);
    assert_eq!(logs[1]["usage"]["outputTokens"], 1, "{}", logs[1]);
    w.audit(&chat, &ev);

    let thought = json!({ "text": "DONE", "thought": true, "thoughtSignature": "c2ln" });
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    w.judge([turn(&[thought], "STOP"), say("DONE")]);
    let ev = w.task(&mut c, &chat, []).await;
    assert_eq!(w.calls_logged(&chat)[0]["result"], "", "SQ6");
    assert_eq!(w.completion(&chat)[0]["state"], "passed");
    w.audit(&chat, &ev);
}

/// T-O5-29, 30 (K9, N4, O5-A23): an input over the ceiling is never sent: a long file list stops it before any blob is read, a rendering just over it after; the task commits.
#[tokio::test]
async fn t29_a_request_that_cannot_fit() {
    let w = J::new("t29");
    let mut c = w.d.client().await;
    for (files, early) in [(3000, true), (1900, false)] {
        let chat = w.chat_with(&mut c, &only_criteria()).await;
        for n in 0..files {
            put(&chat, &[(&format!("many/{n:0>95}"), b"x\n")]);
        }
        let _ = svapna_agent::seams::take_object_reads(&chat.clone);
        w.d.tt.push(fin("x"));
        let ev = w.go(&mut c, &chat).await;
        let reads = svapna_agent::seams::take_object_reads(&chat.clone);
        assert_eq!(w.completion(&chat), [could_not_run("requestTooLarge")]);
        assert_eq!(reads.diffs, u64::from(!early), "{files}");
        assert_eq!(reads.sized.is_empty(), early, "{files}");
        assert_eq!(reads.read.is_empty(), early, "{files}");
        assert_eq!((w.asked().len(), w.rows(&chat).len()), (0, 0), "{files}");
        assert_eq!(w.calls_logged(&chat).len(), 0, "{files}");
        let cause = CompletionCause::RequestTooLarge;
        assert_eq!(w.floor(&chat), [CompletionAnswer::CouldNotRun { cause }]);
        w.closes(&chat);
        w.audit(&chat, &ev);
        w.settled(&chat).await;
    }
}
