//! T-P1.6-180 to 187 (P1.6 F1, A17): with the real log installed (its own binary), every failed provider attempt is in `daemon.log` and the `modelCall` record, scrubbed, and nowhere else.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::too_many_lines,
    clippy::many_single_char_names,
    reason = "one daemon and one log for the whole binary, so the cases run in one function"
)]
#![expect(
    clippy::format_push_string,
    reason = "the shared P1.4 fixture builds its text with plain formatting"
)]

#[expect(dead_code, reason = "shared with the agent's P1.4 tests")]
#[path = "../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "shared with the p1_4 binary")]
#[path = "p1_4/support.rs"]
mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::scrub::scrub;

use support::{
    Client, D, F0, ManualClock, Reply, Setup, Step, chunk, gate, holds, jsonl, say, text,
};

const FAILURE_FIELDS: [&str; 5] = [
    "attempt",
    "httpStatus",
    "errorKind",
    "providerStatus",
    "providerMessage",
];

/// One expected failed attempt: number, status (or "network"), kind, Gemini status and message.
struct Want<'a> {
    attempt: u64,
    status: Value,
    kind: Option<&'a str>,
    provider_status: Option<&'a str>,
    provider_message: Option<String>,
}

fn want(attempt: u64, status: Value, kind: Option<&str>) -> Want<'_> {
    Want {
        attempt,
        status,
        kind,
        provider_status: None,
        provider_message: None,
    }
}

fn said<'a>(attempt: u64, status: u16, provider_status: &'a str, message: &str) -> Want<'a> {
    Want {
        attempt,
        status: json!(status),
        kind: None,
        provider_status: Some(provider_status),
        provider_message: Some(message.to_owned()),
    }
}

fn error_body(code: u16, status: &str, message: &str) -> Value {
    json!({ "error": { "code": code, "status": status, "message": message } })
}

fn fixture_message(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("provider")
        .join("tests")
        .join("fixtures")
        .join(format!("{name}.json"));
    let f: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json");
    let body: String = f["response"]["chunks"]
        .as_array()
        .expect("chunks")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let v: Value = serde_json::from_str(&body).expect("error body");
    v["error"]["message"].as_str().expect("message").to_owned()
}

/// The chat's `modelCall` records, waiting until `n` are written.
async fn model_calls(d: &D, chat: &str, n: usize) -> Vec<Value> {
    for _ in 0..500 {
        let calls: Vec<Value> = d
            .log(chat)
            .into_iter()
            .filter(|l| l["type"] == "modelCall")
            .collect();
        if calls.len() >= n {
            return calls;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!(
        "{chat}: fewer than {n} modelCall records: {:#?}",
        d.log(chat)
    );
}

/// The chat's "provider attempt failed" lines in `daemon.log`.
fn diag_failures(log: &Path, chat: &str) -> Vec<Value> {
    jsonl(log)
        .into_iter()
        .filter(|l| l["chat"] == chat && l.get("http_status").is_some())
        .collect()
}

/// Checks a call's `failures` list and its `daemon.log` lines against the wanted attempts.
fn check(case: &str, record: &Value, lines: &[Value], wants: &[Want<'_>]) {
    let failures = record
        .get("failures")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(failures.len(), wants.len(), "{case}: {record}");
    assert_eq!(lines.len(), wants.len(), "{case}: {lines:#?}");
    for ((f, l), w) in failures.iter().zip(lines).zip(wants) {
        for key in f.as_object().expect("failure").keys() {
            assert!(
                FAILURE_FIELDS.contains(&key.as_str()),
                "{case}: {key} in {f}"
            );
        }
        assert_eq!(f["attempt"], json!(w.attempt), "{case}: {f}");
        assert_eq!(f["httpStatus"], w.status, "{case}: {f}");
        assert_eq!(
            f.get("errorKind").and_then(Value::as_str),
            w.kind,
            "{case}: {f}"
        );
        assert_eq!(
            f.get("providerStatus").and_then(Value::as_str),
            w.provider_status,
            "{case}: {f}"
        );
        assert_eq!(
            f.get("providerMessage").and_then(Value::as_str),
            w.provider_message.as_deref(),
            "{case}: {f}"
        );
        assert_eq!(l["task"], record["taskId"], "{case}: {l}");
        assert_eq!(l["attempt"], json!(w.attempt), "{case}: {l}");
        let status = w.status.as_u64().map_or_else(
            || w.status.as_str().unwrap_or_default().to_owned(),
            |s| s.to_string(),
        );
        assert_eq!(l["http_status"], json!(status), "{case}: {l}");
        assert_eq!(l["error_kind"].as_str(), w.kind, "{case}: {l}");
        assert_eq!(
            l["provider_status"].as_str(),
            w.provider_status,
            "{case}: {l}"
        );
        assert_eq!(
            l["provider_message"].as_str(),
            w.provider_message.as_deref(),
            "{case}: {l}"
        );
    }
    let attempts = record["attempts"].as_u64().unwrap_or(0);
    assert!(
        wants.last().is_none_or(|w| w.attempt <= attempts),
        "{case}: attempts {attempts} {record}"
    );
}

struct Rig {
    d: D,
    c: Client,
    repo: std::path::PathBuf,
    log: std::path::PathBuf,
    _f: F0,
}

impl Rig {
    /// Creates a chat, queues the replies, sends "hi" and waits for the run to end.
    async fn case(&mut self, replies: Vec<Reply>, message: &str) -> (String, Vec<(u64, Value)>) {
        let chat = self.d.create(&mut self.c, &self.repo).await;
        self.d.tt.push_all(replies);
        let events = self.d.run(&mut self.c, &chat, message).await;
        self.d.wait_idle(&chat).await;
        (chat, events)
    }

    /// One call's record and lines, checked.
    async fn expect(&mut self, case: &str, chat: &str, wants: &[Want<'_>]) -> Value {
        let calls = model_calls(&self.d, chat, 1).await;
        assert_eq!(calls.len(), 1, "{case}: {calls:#?}");
        check(case, &calls[0], &diag_failures(&self.log, chat), wants);
        calls[0].clone()
    }
}

fn dirty_message(key: &str, sentinel: &str) -> String {
    let project = format!("{}{}", "1234", "56789012");
    format!(
        "{sentinel} Quota exceeded for consumer projects/{project} (owner a.user+x@mail.example.com) api_key:{key} and {key} again"
    )
}

fn dirty_body(code: u16, status: &str, message: &str) -> Value {
    let project = format!("{}{}", "1234", "56789012");
    json!({ "error": { "code": code, "status": status, "message": message,
        "details": [
            { "@type": "type.googleapis.com/google.rpc.QuotaFailure",
              "violations": [{ "quotaId": "GenerateRequestsPerMinutePerProjectPerModel-FreeTier" }] },
            { "@type": "type.googleapis.com/google.rpc.ErrorInfo",
              "metadata": { "consumer": format!("projects/{project}"), "project_number": project } },
            { "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "0s" }
        ] } })
}

fn assert_clean(what: &str, bytes: &[u8], key: &str) {
    let text = String::from_utf8_lossy(bytes);
    for bad in [
        key,
        &key[..12],
        "123456789012",
        "mail.example.com",
        "a.user+x",
    ] {
        assert!(!text.contains(bad), "{what} holds {bad}");
    }
    assert!(!holds(bytes, key), "{what} holds the key");
}

#[tokio::test]
async fn t180_t187_failure_detail() {
    let clock = ManualClock::default();
    let ticker = {
        let clock = clock.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(5)).await;
                clock.advance(Duration::from_secs(1));
            }
        })
    };
    let d = D::with(
        "p16log",
        Setup {
            clock: Some(Arc::new(clock.clone())),
            ..Setup::default()
        },
    );
    let log = d.home().join("logs").join("daemon.log");
    svapna_daemon_lib::log::init(&log).expect("diagnostics log");
    let f = F0::new("p16log");
    let c = d.ready().await;
    let key = d.key.clone();
    let mut r = Rig {
        repo: f.repo.clone(),
        d,
        c,
        log,
        _f: f,
    };
    let overloaded = fixture_message("synthetic-503");

    // T-P1.6-180: a 503 retried, then an answer; a clean call logs nothing.
    let (chat, _) = r
        .case(
            vec![
                Reply::fixture("synthetic-503"),
                Reply::fixture("synthetic-text-answer"),
            ],
            "hi",
        )
        .await;
    let rec = r
        .expect("180", &chat, &[said(1, 503, "UNAVAILABLE", &overloaded)])
        .await;
    assert_eq!(rec["attempts"], json!(2), "{rec}");
    let (clean, _) = r.case(vec![say("ok")], "hi").await;
    let rec = r.expect("180 control", &clean, &[]).await;
    assert!(rec.get("failures").is_none(), "{rec}");

    // T-P1.6-181: a transient failure on every attempt.
    let (chat, _) = r
        .case(
            (0..5).map(|_| Reply::fixture("synthetic-503")).collect(),
            "hi",
        )
        .await;
    let wants: Vec<Want<'_>> = (1..=5)
        .map(|n| said(n, 503, "UNAVAILABLE", &overloaded))
        .collect();
    let rec = r.expect("181", &chat, &wants).await;
    assert_eq!(rec["attempts"], json!(5), "{rec}");
    assert_eq!(rec["endedWith"], json!("transient"), "{rec}");

    // T-P1.6-182: 429 retried (7 s on the injected clock), final, and unclassifiable.
    let (chat, _) = r
        .case(
            vec![
                Reply::fixture("synthetic-429-per-minute"),
                Reply::fixture("synthetic-text-answer"),
            ],
            "hi",
        )
        .await;
    r.expect(
        "182 (a)",
        &chat,
        &[said(
            1,
            429,
            "RESOURCE_EXHAUSTED",
            &fixture_message("synthetic-429-per-minute"),
        )],
    )
    .await;
    let (chat, _) = r
        .case(vec![Reply::fixture("synthetic-429-per-day")], "hi")
        .await;
    r.expect(
        "182 (b)",
        &chat,
        &[said(
            1,
            429,
            "RESOURCE_EXHAUSTED",
            &fixture_message("synthetic-429-per-day"),
        )],
    )
    .await;
    let unclear = fixture_message("synthetic-429-unclassifiable");
    let (chat, _) = r
        .case(
            (0..5)
                .map(|_| Reply::fixture("synthetic-429-unclassifiable"))
                .collect(),
            "hi",
        )
        .await;
    let wants: Vec<Want<'_>> = (1..=5)
        .map(|n| said(n, 429, "RESOURCE_EXHAUSTED", &unclear))
        .collect();
    r.expect("182 (c)", &chat, &wants).await;

    // T-P1.6-183: no response (refused on every attempt), and a 2xx whose first byte never comes.
    let (chat, _) = r.case(vec![], "hi").await;
    let wants: Vec<Want<'_>> = (1..=5)
        .map(|n| want(n, json!("network"), Some("connect")))
        .collect();
    r.expect("183 (a)", &chat, &wants).await;
    let never = gate();
    let (chat, _) = r
        .case(
            vec![
                say("late").with_step(0, Step::Gate(never.clone())),
                say("on time"),
            ],
            "hi",
        )
        .await;
    r.expect(
        "183 (b)",
        &chat,
        &[want(1, json!(200), Some("firstByteTimeout"))],
    )
    .await;

    // T-P1.6-184: in-stream error, cut stream, a body cut by the connection, an HTML 502, an empty 500.
    let (chat, _) = r
        .case(vec![Reply::fixture("synthetic-in-stream-error")], "hi")
        .await;
    r.expect(
        "184 (a)",
        &chat,
        &[Want {
            kind: Some("streamError"),
            ..said(1, 200, "UNAVAILABLE", &overloaded)
        }],
    )
    .await;
    let (chat, _) = r
        .case(vec![Reply::fixture("synthetic-stream-cut")], "hi")
        .await;
    r.expect("184 (b)", &chat, &[want(1, json!(200), Some("streamCut"))])
        .await;
    let (chat, _) = r
        .case(
            vec![Reply::sse(&[chunk(&[text("Part")], None)]).with_step(1, Step::Fail)],
            "hi",
        )
        .await;
    r.expect("184 (b, io)", &chat, &[want(1, json!(200), Some("io"))])
        .await;
    let html = Reply {
        status: 502,
        headers: vec![("content-type".to_owned(), "text/html".to_owned())],
        steps: vec![Step::Chunk(
            b"<html><body>BODY-SENTINEL-184 Bad Gateway</body></html>".to_vec(),
        )],
    };
    let empty = Reply {
        status: 500,
        headers: vec![],
        steps: vec![],
    };
    let (chat, _) = r.case(vec![html, empty, say("fine")], "hi").await;
    r.expect(
        "184 (c, d)",
        &chat,
        &[want(1, json!(502), None), want(2, json!(500), None)],
    )
    .await;

    // T-P1.6-185: final errors that are not retried.
    for (name, status, gemini) in [
        ("synthetic-400-invalid-argument", 400, "INVALID_ARGUMENT"),
        ("synthetic-401", 401, "UNAUTHENTICATED"),
        ("synthetic-403", 403, "PERMISSION_DENIED"),
        ("synthetic-404", 404, "NOT_FOUND"),
    ] {
        let (chat, _) = r.case(vec![Reply::fixture(name)], "hi").await;
        let rec = r
            .expect(
                name,
                &chat,
                &[said(1, status, gemini, &fixture_message(name))],
            )
            .await;
        assert_eq!(rec["attempts"], json!(1), "{name}: {rec}");
    }

    // T-P1.6-184 (e), FQ4: a long message and status are cut to 1,000 characters after scrubbing.
    let long_message: String = "é".repeat(1_500);
    let long_status: String = "S".repeat(1_200);
    let (chat, _) = r
        .case(
            vec![
                Reply::error(503, &error_body(503, &long_status, &long_message)),
                say("done"),
            ],
            "hi",
        )
        .await;
    r.expect(
        "184 (e)",
        &chat,
        &[Want {
            provider_status: Some(&format!("{}…", "S".repeat(1_000))),
            provider_message: Some(format!("{}…", "é".repeat(1_000))),
            ..want(1, json!(503), None)
        }],
    )
    .await;

    // T-P1.6-186: key, project number and email are scrubbed, also split across chunks and inside the stream.
    let dirty = dirty_message(&key, "SCRUB-186");
    let clean = scrub(&dirty, &key);
    assert!(
        !clean.contains(&key) && !clean.contains("123456789012"),
        "{clean}"
    );
    let (chat, _) = r
        .case(
            vec![
                Reply::error(429, &dirty_body(429, "RESOURCE_EXHAUSTED", &dirty)),
                Reply::error(503, &dirty_body(503, "UNAVAILABLE", &dirty)),
                say("done"),
            ],
            "hi",
        )
        .await;
    r.expect(
        "186 (a, b)",
        &chat,
        &[
            said(1, 429, "RESOURCE_EXHAUSTED", &clean),
            said(2, 503, "UNAVAILABLE", &clean),
        ],
    )
    .await;
    let (chat, _) = r
        .case(
            vec![Reply::sse(&[
                chunk(&[text("Starting")], None),
                error_body(503, "UNAVAILABLE", &dirty),
            ])],
            "hi",
        )
        .await;
    r.expect(
        "186 (c)",
        &chat,
        &[Want {
            kind: Some("streamError"),
            ..said(1, 200, "UNAVAILABLE", &clean)
        }],
    )
    .await;
    let raw = dirty_body(503, "UNAVAILABLE", &dirty)
        .to_string()
        .into_bytes();
    let cut = raw
        .windows(key.len())
        .position(|w| w == key.as_bytes())
        .expect("key in body")
        + 10;
    let split = Reply {
        status: 503,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        steps: vec![
            Step::Chunk(raw[..cut].to_vec()),
            Step::Chunk(raw[cut..].to_vec()),
        ],
    };
    let (chat, _) = r.case(vec![split, say("done")], "hi").await;
    r.expect("186 (d)", &chat, &[said(1, 503, "UNAVAILABLE", &clean)])
        .await;

    // T-P1.6-187: nothing about the detail reaches the window or the model.
    let marked = dirty_message(&key, "GEMINI-MSG-187");
    let before = r.d.tt.model_requests().len();
    let (chat, events) = r
        .case(
            vec![
                Reply::error(503, &dirty_body(503, "UNAVAILABLE", &marked)),
                Reply::error(429, &dirty_body(429, "RESOURCE_EXHAUSTED", &marked)),
                say("done"),
            ],
            "hi",
        )
        .await;
    let replay = {
        let v =
            r.c.call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
                .await;
        assert!(v.get("result").is_some(), "{v}");
        r.d.collect(&mut r.c, &chat).await
    };
    let sent = r.d.tt.model_requests();
    let ours = &sent[before..];
    assert_eq!(ours.len(), 3, "three attempts of one call");
    assert!(
        ours.windows(2).all(|w| w[0].raw == w[1].raw),
        "the request after a retry equals the failed one"
    );
    let window: Vec<Value> = events
        .iter()
        .chain(&replay)
        .map(|(_, e)| e.clone())
        .chain(r.c.notes.iter().cloned())
        .collect();
    let mut retrying = 0;
    for e in &window {
        let s = e.to_string();
        for bad in [
            "UNAVAILABLE",
            "RESOURCE_EXHAUSTED",
            "providerMessage",
            "providerStatus",
            "httpStatus",
            "errorKind",
            "failures",
        ] {
            assert!(!s.contains(bad), "{bad} reached the window: {s}");
        }
        assert!(!s.contains("GEMINI-MSG-187"), "{s}");
        if e["type"] == "retrying" {
            retrying += 1;
            let keys: Vec<&String> = e.as_object().expect("event").keys().collect();
            assert_eq!(keys.len(), 4, "{e}");
            for k in ["type", "attempt", "waitSeconds", "reason"] {
                assert!(e.get(k).is_some(), "{e}");
            }
        }
        if e["type"] == "error" {
            assert_eq!(e.as_object().map(serde_json::Map::len), Some(3), "{e}");
        }
    }
    assert!(retrying >= 2, "two retries were seen");
    for req in ours {
        let body = String::from_utf8_lossy(&req.raw);
        for bad in ["GEMINI-MSG-187", "UNAVAILABLE", "RESOURCE_EXHAUSTED"] {
            assert!(!body.contains(bad), "{bad} reached the model");
        }
    }
    let messages = std::fs::read(r.d.chat_dir(&chat).join("messages.jsonl")).expect("messages");
    assert!(!String::from_utf8_lossy(&messages).contains("GEMINI-MSG-187"));
    let chat_log = std::fs::read(r.d.chat_dir(&chat).join("log.jsonl")).expect("log.jsonl");
    assert!(String::from_utf8_lossy(&chat_log).contains("GEMINI-MSG-187"));

    // The whole home: no key, project number or email anywhere, and no raw error body.
    for (path, bytes) in support::all_files(r.d.still_home()) {
        assert_clean(&path.display().to_string(), &bytes, &key);
        assert!(
            !String::from_utf8_lossy(&bytes).contains("BODY-SENTINEL-184"),
            "a raw error body is in {}",
            path.display()
        );
    }
    support::sweep(r.d.still_home(), &key, &r.d.tt.requests());
    ticker.abort();
    never.add_permits(1);
}
