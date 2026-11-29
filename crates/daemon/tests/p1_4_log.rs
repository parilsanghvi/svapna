//! T-P1.4-135 (diagnostics half), 139 and 140 (P1.4 L6, A13, A14, N5, P1.1
//! L5): with the daemon's real diagnostics log installed (a process-wide
//! subscriber, so this test has its own binary), each model call has one
//! diagnostics line with its ids and model version; no file under svapna
//! home, no event and no request holds the key; the diagnostics log holds
//! no chat content.

#![expect(
    clippy::format_push_string,
    reason = "test fixtures build their text with plain formatting"
)]

#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "shared with the p1_4 binary")]
#[path = "p1_4/support.rs"]
mod support;

use serde_json::{Value, json};

use support::{D, F0, Reply, call, holds, jsonl, quick_429, say, text, turn};

#[tokio::test]
async fn t135_t139_t140_diagnostics_and_canary() {
    let f = F0::new("t139");
    f.write("notes.txt", "FILE-SENTINEL-139\n");
    let d = D::start("t139");
    let log_path = d.home().join("logs").join("daemon.log");
    svapna_daemon_lib::log::init(&log_path).expect("diagnostics log");
    let bad = || {
        turn(
            &[call("read_file", &json!({ "path": "missing.txt" }))],
            "STOP",
        )
    };
    d.tt.push_all([
        turn(&[text("MODEL-SENTINEL-139 "), call("read_file", &json!({ "path": "notes.txt" }))], "STOP"),
        turn(&[call("nope", &json!({}))], "STOP"),
        quick_429("0s"),
        say("done"),
        Reply::error(400, &json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": format!("key {} leaked", d.key) } })),
        bad(),
        bad(),
        bad(),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let mut all = d.run(&mut c, &chat, "USER-SENTINEL-139 please").await;
    all.extend(d.run(&mut c, &chat, "again").await);
    all.extend(d.run(&mut c, &chat, "and again").await);
    let _ = c.call("chat.get", json!({ "chatId": chat })).await;
    let _ = c.call("chat.list", json!({})).await;
    // The key: nowhere under home (daemon.log included), in no event or
    // answer, in no request body.
    d.check_all(&chat, &[]);
    for n in &c.notes {
        assert!(
            !holds(n.to_string().as_bytes(), &d.key),
            "the key is in a notification"
        );
    }
    // Chat content never reaches the diagnostics log (P1.1 L5, P1.2 R3-1).
    let diag = std::fs::read_to_string(&log_path).expect("daemon.log");
    for s in [
        "USER-SENTINEL-139",
        "MODEL-SENTINEL-139",
        "FILE-SENTINEL-139",
    ] {
        assert!(!diag.contains(s), "{s} is in daemon.log");
        assert!(
            serde_json::to_string(&d.messages(&chat))
                .unwrap_or_default()
                .contains(s)
                || s.starts_with("FILE"),
            "{s} not stored"
        );
    }
    // One diagnostics line per model call, with the same ids and version.
    let lines = jsonl(&log_path);
    let model_calls: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|l| l["type"] == "modelCall")
        .collect();
    let diag_calls: Vec<&Value> = lines
        .iter()
        .filter(|l| {
            l["chat"] == chat.as_str() && l.get("task").is_some() && l.get("attempts").is_some()
        })
        .collect();
    assert_eq!(diag_calls.len(), model_calls.len(), "{diag_calls:#?}");
    for (dl, mc) in diag_calls.iter().zip(&model_calls) {
        assert_eq!(dl["task"], mc["taskId"]);
        assert_eq!(dl["attempts"], mc["attempts"]);
        if let Some(v) = mc["modelVersion"].as_str() {
            assert_eq!(dl["model_version"], v, "{dl}");
        }
        if let Some(id) = mc["messageId"].as_str() {
            let line = dl.to_string();
            assert!(
                line.contains(id),
                "L6: the diagnostics line lacks the message id {id}: {line}"
            );
        }
    }
    let _ = all;
}
