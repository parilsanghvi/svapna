//! Meter rows, task records and logs (P1.4 A5, A13, L4 to L6, T1, R5, H3, H32): T-P1.4-65 to 70, 134 to 138.

use serde_json::{Value, json};

use crate::support::{D, F0, Reply, call, chunk, of_type, quick_429, quick_503, say, text, turn};

fn is_rfc3339_utc(s: &str) -> bool {
    s.len() >= 20 && s.ends_with('Z') && s.as_bytes()[10] == b'T'
}

/// T-P1.4-65, 69, 134: one row per call with its fields; the task record carries the prompt version and model.
#[tokio::test]
async fn t65_t69_t134_rows_and_task() {
    let f = F0::new("t65");
    let d = D::start("t65");
    d.tt.push_all([
        turn(&[call("nope", &json!({}))], "STOP"),
        turn(&[call("list", &json!({}))], "STOP"),
        say("done"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    let task = ev[1].1["taskId"].as_str().unwrap_or_default().to_owned();
    let rows = d.meter();
    assert_eq!(rows.len(), 3, "the re-ask call is metered too (T-P1.4-69)");
    for r in &rows {
        assert_eq!(r["provider"], "gemini");
        assert_eq!(r["model"], "gemini-helium");
        assert_eq!(
            (r["calls"].clone(), r["attempts"].clone()),
            (json!(1), json!(1))
        );
        assert_eq!(r["tokensComplete"], true);
        assert_eq!(
            (r["inputTokens"].clone(), r["outputTokens"].clone()),
            (json!(10), json!(5))
        );
        assert_eq!(r["role"], "wake");
        assert_eq!(r["owner"], task.as_str());
        assert_eq!(r["chatId"], chat.as_str());
        assert!(is_rfc3339_utc(r["at"].as_str().unwrap_or_default()));
    }
    let tasks = d.tasks(&chat);
    assert_eq!(tasks.len(), 2, "opened, and closed by svapna (P2.5 AO2)");
    let t = &tasks[0];
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../agent/prompts/system.md"
    ))
    .expect("prompt");
    let version: u64 = source
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("version: "))
        .and_then(|v| v.parse().ok())
        .expect("version");
    assert_eq!(t["taskId"], task.as_str());
    assert_eq!(t["systemPromptVersion"], version);
    assert_eq!(t["model"], "gemini-helium");
    assert_eq!(t["requestSeq"], ev[0].0);
    assert!(is_rfc3339_utc(t["startedAt"].as_str().unwrap_or_default()));
    assert!(t["v"].is_u64());
    for k in ["endedAt", "outcome"] {
        assert!(t.get(k).is_none());
    }
}

/// T-P1.4-66, 68: attempts on retries; a cut stream's tokens are the last seen, or null.
#[tokio::test]
async fn t66_t68_attempts_and_cuts() {
    let f = F0::new("t66");
    let d = D::start("t66");
    let mut c = d.ready().await;
    let cases: Vec<(Vec<Reply>, u64, Value, Value, bool)> = vec![
        (
            (0..5).map(|_| quick_503()).collect(),
            5,
            Value::Null,
            Value::Null,
            false,
        ),
        (
            (0..5).map(|_| quick_429("0s")).collect(),
            5,
            Value::Null,
            Value::Null,
            false,
        ),
        (
            vec![Reply::fixture("synthetic-stream-cut")],
            1,
            json!(33),
            json!(2),
            false,
        ),
        (
            vec![Reply::sse(&[chunk(&[text("no usage")], None)])],
            1,
            Value::Null,
            Value::Null,
            false,
        ),
    ];
    for (i, (replies, attempts, input, output, complete)) in cases.into_iter().enumerate() {
        let chat = d.create(&mut c, &f.repo).await;
        d.tt.push_all(replies);
        let _ = d.run(&mut c, &chat, "go").await;
        let rows = d.meter();
        let r = rows.last().expect("row");
        assert_eq!(rows.len(), i + 1);
        assert_eq!(r["attempts"], attempts, "case {i}");
        assert_eq!(
            (r["inputTokens"].clone(), r["outputTokens"].clone()),
            (input, output),
            "case {i}"
        );
        assert_eq!(r["tokensComplete"], complete, "case {i}");
    }
}

/// T-P1.4-67, 135 (H3): a zero-attempt call writes no row but logs a `modelCall` with `attempts: 0`.
#[tokio::test]
async fn t67_zero_attempts() {
    let f = F0::new("t67");
    let d = D::start("t67");
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let gone = json!({ "provider": "gemini" });
    assert_eq!(
        c.call("provider.removeKey", gone).await["result"],
        json!({})
    );
    let ev = d.run(&mut c, &chat, "no key").await;
    assert_eq!(
        of_type(&ev, "messageStarted"),
        [] as [&serde_json::Value; 0]
    );
    assert_eq!(d.meter(), [] as [serde_json::Value; 0]);
    assert!(!d.home().join("usage").join("gemini.json").exists() || d.meter().is_empty());
    let log = d.log(&chat);
    let mc: Vec<&Value> = log.iter().filter(|l| l["type"] == "modelCall").collect();
    assert_eq!(mc.len(), 1);
    assert_eq!(mc[0]["attempts"], 0);
    assert_eq!(mc[0]["endedWith"], "authFailed");
}

/// T-P1.4-70: a continued task's rows keep its owner.
#[tokio::test]
async fn t70_continued_owner() {
    let f = F0::new("t70");
    let d = D::start("t70");
    d.tt.push_all([Reply::fixture("synthetic-429-per-day"), say("ok")]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "one").await;
    let _ = d.run(&mut c, &chat, "two").await;
    let rows = d.meter();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r["owner"] == ev[1].1["taskId"]));
}

/// T-P1.4-135 (L6): one `modelCall` log record per call, with ids, model version, attempts, usage and how it ended.
#[tokio::test]
async fn t135_model_call_records() {
    let f = F0::new("t135");
    let d = D::start("t135");
    let strip = |mut v: Value| {
        if let Some(o) = v.as_object_mut() {
            o.remove("modelVersion");
        }
        v
    };
    let first = strip(chunk(&[text("v")], None));
    let no_version = strip(chunk(&[], Some("STOP")));
    d.tt.push_all([
        turn(&[call("list", &json!({}))], "STOP"),
        quick_429("0s"),
        Reply::sse(&[first, no_version]),
        Reply::fixture("synthetic-429-per-day"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "one").await;
    let ev2 = d.run(&mut c, &chat, "two").await;
    let started: Vec<Value> = ev
        .iter()
        .chain(&ev2)
        .map(|(_, e)| e)
        .filter(|e| e["type"] == "messageStarted")
        .map(|e| e["messageId"].clone())
        .collect();
    let log = d.log(&chat);
    let mc: Vec<&Value> = log.iter().filter(|l| l["type"] == "modelCall").collect();
    assert_eq!(mc.len(), 3);
    let ids: Vec<Value> = mc.iter().map(|m| m["messageId"].clone()).collect();
    assert_eq!(ids, started);
    assert_eq!(mc[0]["modelVersion"], "gemini-4-hydrogen-001");
    assert_eq!(mc[0]["endedWith"], "STOP");
    assert_eq!(mc[0]["attempts"], 1);
    assert_eq!(mc[0]["usage"]["inputTokens"], 10);
    assert_eq!(mc[1]["attempts"], 2);
    assert_eq!(mc[1]["modelVersion"], Value::Null);
    assert_eq!(mc[2]["endedWith"], "quotaExhausted");
    for m in &mc {
        assert_eq!(m["model"], "gemini-helium");
        assert!(m["taskId"].is_string());
    }
}

/// T-P1.4-136 (L4, P1.3 V29): `models.wake` from config, and an invalid name falling back with a warning.
#[tokio::test]
async fn t136_wake_model() {
    let f = F0::new("t136");
    let d = D::with_config("t136", "[models]\nwake = \"gemini-test-model\"\n");
    d.tt.push(say("ok"));
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "go").await;
    assert!(
        d.tt.model_requests()[0]
            .path
            .contains("/models/gemini-test-model:")
    );
    assert_eq!(d.tasks(&chat)[0]["model"], "gemini-test-model");
    assert_eq!(d.meter()[0]["model"], "gemini-test-model");
}

/// T-P1.4-136 (L4, P1.3 G6): an empty config calls `gemini-helium`; a config naming the old default still calls hydrogen.
#[tokio::test]
async fn t136_default_and_old_wake_model() {
    let f = F0::new("t136c");
    for (config, model) in [
        ("", "gemini-helium"),
        (
            "[models]\nwake = \"gemini-4-hydrogen\"\n",
            "gemini-4-hydrogen",
        ),
    ] {
        let d = D::with_config("t136c", config);
        d.tt.push(say("ok"));
        let mut c = d.ready().await;
        assert!(
            c.notes
                .iter()
                .all(|n| n["method"] != "daemon.configWarning"),
            "{model}"
        );
        let chat = d.create(&mut c, &f.repo).await;
        let _ = d.run(&mut c, &chat, "go").await;
        let sent = d.tt.model_requests();
        assert_eq!(sent.len(), 1, "{model}");
        assert_eq!(
            sent[0].path,
            format!("/v1/models/{model}:streamGenerateContent?alt=sse")
        );
        assert_eq!(d.tasks(&chat)[0]["model"], model);
        assert_eq!(d.meter()[0]["model"], model);
    }
}

/// T-P1.4-136 (L4, P1.3 V29): an invalid `models.wake` falls back to the default with a warning naming the key.
#[tokio::test]
async fn t136_invalid_wake_model() {
    let f = F0::new("t136b");
    let d = D::with_config("t136b", "[models]\nwake = \"a/b\"\n");
    d.tt.push(say("ok"));
    let mut c = d.ready().await;
    let w = c
        .notes
        .iter()
        .find(|n| n["method"] == "daemon.configWarning")
        .cloned()
        .unwrap_or(Value::Null);
    assert!(
        w["params"]["keys"]
            .as_array()
            .is_some_and(|k| k.contains(&json!("models.wake"))),
        "{w}"
    );
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "go").await;
    assert_eq!(d.tasks(&chat)[0]["model"], "gemini-helium");
}

/// T-P1.4-137 (L4): invalid TPM overrides fall back with a warning, and no `countTokens` is made.
#[tokio::test]
async fn t137_tpm_config() {
    let f = F0::new("t137");
    for bad in ["0", "100000001", "\"x\""] {
        let d = D::with_config(
            "t137",
            &format!("[providers.gemini.input_tpm]\n\"gemini-helium\" = {bad}\n"),
        );
        d.tt.push(say("ok"));
        let mut c = d.ready().await;
        let w = c
            .notes
            .iter()
            .find(|n| n["method"] == "daemon.configWarning")
            .cloned()
            .unwrap_or(Value::Null);
        assert!(
            w["params"]["keys"].as_array().is_some_and(|k| k
                .iter()
                .any(|x| x.as_str().is_some_and(|s| s.contains("input_tpm")))),
            "{bad}: {w}"
        );
        let chat = d.create(&mut c, &f.repo).await;
        let _ = d.run(&mut c, &chat, "go").await;
        assert_eq!(d.tt.requests().len(), 1, "{bad}");
        assert!(d.tt.requests()[0].is_model_call());
    }
}

/// T-P1.4-138 (R5, H32): each tool call logs a `toolCall` with the uncapped result and timing; messages hold the model's copy.
#[tokio::test]
async fn t138_tool_log() {
    let f = F0::new("t138");
    let line = "x".repeat(1990);
    f.write(
        "wide.txt",
        (0..2000).map(|_| format!("{line}\n")).collect::<String>(),
    );
    let d = D::start("t138");
    d.tt.push_all([
        turn(
            &[
                call("read_file", &json!({ "path": "wide.txt" })),
                call("read_file", &json!({ "path": "nope.txt" })),
            ],
            "STOP",
        ),
        say("ok"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    let task = ev[1].1["taskId"].clone();
    let calls = of_type(&ev, "toolCall");
    let log = d.log(&chat);
    let tl: Vec<&Value> = log.iter().filter(|l| l["type"] == "toolCall").collect();
    assert_eq!(tl.len(), 2);
    for (l, c) in tl.iter().zip(&calls) {
        assert_eq!(l["taskId"], task);
        assert_eq!(l["callId"], c["callId"]);
        assert_eq!(l["name"], "read_file");
        assert_eq!(l["args"], c["args"]);
        assert!(
            l["durationMs"].is_u64() && is_rfc3339_utc(l["startedAt"].as_str().unwrap_or_default())
        );
    }
    assert_eq!(
        (tl[0]["outcome"].clone(), tl[1]["outcome"].clone()),
        (json!("ok"), json!("error"))
    );
    let full = tl[0]["fullResult"].as_str().unwrap_or_default();
    let copy = d
        .messages(&chat)
        .into_iter()
        .find(|r| r["type"] == "toolResult")
        .expect("r")["modelCopy"]["output"]
        .clone();
    let copy = copy.as_str().unwrap_or_default().to_owned();
    assert!(
        full.len() > copy.len() && full.len() <= 1024 * 1024 + 2000,
        "{} vs {}",
        full.len(),
        copy.len()
    );
    assert!(
        full.contains("bounded to 1 MB"),
        "a 4 MB read is bounded with a note (H32)"
    );
    assert!(copy.len().div_ceil(3) <= 20_000);
}
