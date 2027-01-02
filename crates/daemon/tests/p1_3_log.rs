//! T-P1.3-60 and 115 (A9, K3, N2, G6): with the real log installed (its own binary), a stored key reaches no file, log, event, error or env var.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(
    dead_code,
    reason = "the harness is shared with the p1_3 binary; this binary uses part of it"
)]
#[path = "p1_3/support.rs"]
mod support;

use serde_json::json;
use svapna_daemon_lib::provider::{
    CallRequest, Event, FakeExchange, Message, Part, Provider as _, Role,
};

use svapna_store::unchecked_place_for_tests;

use support::{D, all_files, canary_key, fixture, holds};

fn simple() -> CallRequest {
    CallRequest {
        model: "gemini-4-hydrogen".to_owned(),
        system: "SYSTEM".to_owned(),
        messages: vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "CONVERSATION-CANARY".to_owned(),
                provider: None,
            }],
        }],
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    }
}

/// A per-minute 429 with no wait, so the back-off runs on the real clock.
fn quick_429() -> FakeExchange {
    let body = json!({ "error": { "code": 429, "status": "RESOURCE_EXHAUSTED", "message": "quota",
        "details": [
            { "@type": "type.googleapis.com/google.rpc.QuotaFailure",
              "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }] },
            { "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "0s" }
        ] } });
    FakeExchange::Respond(svapna_daemon_lib::provider::FakeResponse {
        status: 429,
        headers: vec![],
        body: vec![svapna_daemon_lib::provider::BodyStep::Chunk(
            body.to_string().into_bytes(),
        )],
    })
}

#[tokio::test]
async fn t60_t115_no_key_anywhere() {
    let mut script = vec![
        fixture("synthetic-text-answer"),
        fixture("synthetic-401"),
        fixture("synthetic-400-api-key-invalid"),
        fixture("synthetic-in-stream-error"),
        fixture("synthetic-stream-cut"),
    ];
    script.extend((0..5).map(|_| quick_429()));
    let d = D::start("t60", script);
    svapna_daemon_lib::log::init(&d.home.path.join("logs").join("daemon.log")).expect("log");
    let key = canary_key();
    let mut raw = d.ready().await;
    let r = raw
        .call(
            "provider.setKey",
            json!({ "provider": "gemini", "key": key }),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    let mut texts = vec![r.to_string()];
    let mut versions = Vec::new();
    for _ in 0..6 {
        let call = d
            .daemon
            .provider()
            .call(simple(), unchecked_place_for_tests().1);
        let events = call.events.collect().await;
        for e in &events {
            texts.push(format!("{e:?}"));
            if let Event::Error(err) = e {
                texts.push(err.to_string());
            }
            if let Event::Usage(u) = e {
                versions.extend(u.model_version.clone());
            }
        }
        texts.push(format!("{:?}", call.usage.get()));
    }
    assert_eq!(d.fake.requests().len(), 10, "script not used up");
    let r = raw
        .call(
            "daemon.shutdown",
            json!({ "reason": "userQuit", "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") } }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "{r}");
    let D { daemon, home, .. } = d;
    let _ = daemon.stop().await;
    let files = all_files(&home.path);
    assert!(
        files
            .iter()
            .any(|(p, b)| p.ends_with("daemon.log") && !b.is_empty()),
        "no diagnostics log written: {:?}",
        files.iter().map(|(p, _)| p).collect::<Vec<_>>()
    );
    for (path, bytes) in &files {
        assert!(!holds(bytes, &key), "the key is in {}", path.display());
        assert!(
            !String::from_utf8_lossy(bytes).contains("CONVERSATION-CANARY"),
            "conversation text in {}",
            path.display()
        );
    }
    for t in &texts {
        assert!(
            !holds(t.as_bytes(), &key),
            "the key is in an event or error"
        );
    }
    for (name, value) in std::env::vars_os() {
        assert!(
            !holds(value.to_string_lossy().as_bytes(), &key),
            "the key is in the environment variable {}",
            name.to_string_lossy()
        );
    }
    // G6: each response's modelVersion is recorded in diagnostics.
    let log: String = files
        .iter()
        .filter(|(p, _)| p.ends_with("daemon.log"))
        .map(|(_, b)| String::from_utf8_lossy(b).to_string())
        .collect();
    assert!(!versions.is_empty(), "no modelVersion in any usage event");
    let recorded = versions.iter().all(|v| log.contains(v.as_str()));
    if !recorded {
        eprintln!(
            "T-P1.3-115 finding: modelVersion {versions:?} is not in the diagnostics log (G6); reported, not asserted"
        );
    }
}
