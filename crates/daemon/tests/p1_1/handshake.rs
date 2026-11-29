//! Handshake cases: P1.1-A3, A4, A20 and H1 to H6, K8, K9, K11, K13, K34,
//! K35, R3-1 (T-P1.1-08 to 18, 78, 97).

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::support::{
    NOT_A_PROVIDER, PROTO, Read, SEMVER, TempDir, TestDaemon, code, hello_params, request,
    shutdown_params, this_version, version,
};

const MKEY: &str = "MKEY-8f2a61d0-key-marker";
const MPARAM: &str = "MPARAM-31c7e9b4-param-marker";

/// T-P1.1-08: a request other than hello first gets -32001 and is closed.
#[tokio::test]
async fn t08_request_before_hello() {
    let home = TempDir::new("t08");
    let mut d = TestDaemon::start(&home.path);
    let firsts = [
        request(
            1,
            "daemon.shutdown",
            shutdown_params("userQuit", &this_version()),
        ),
        request(
            2,
            "provider.setKey",
            json!({ "provider": NOT_A_PROVIDER, "key": MKEY }),
        ),
        request(3, "foo.bar", json!({ "x": MPARAM })),
    ];
    for first in firsts {
        let mut raw = d.raw().await;
        raw.send_json(&first).await;
        let line = match raw.read(Duration::from_secs(5)).await {
            Read::Line(l) => l,
            other => panic!("no answer to {first}: {other:?}"),
        };
        assert!(
            !line.contains(MKEY) && !line.contains(MPARAM),
            "marker echoed: {line}"
        );
        let r: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(code(&r), Some(-32001), "{first} -> {r}");
        assert_eq!(r["id"], first["id"], "id not echoed: {r}");
        assert!(
            raw.eof_within(Duration::from_secs(2)).await,
            "not closed after {first}"
        );
    }
    assert!(d.running(), "daemon stopped by a pre-handshake shutdown");
    d.ready().await;
}

/// T-P1.1-09: malformed first messages (K9, K12).
#[tokio::test]
async fn t09_malformed_first_messages() {
    let home = TempDir::new("t09");
    let mut d = TestDaemon::start(&home.path);
    let token = d.token();
    let hello = request(1, "daemon.hello", hello_params(&token, PROTO));
    let mut hello_note = hello.clone();
    hello_note.as_object_mut().expect("obj").remove("id");
    let mut oversized = vec![b'x'; super::support::MIB16 + 1];
    oversized.push(b'\n');
    let cases: Vec<(&str, Vec<u8>, Option<i64>)> = vec![
        (
            "invalid JSON",
            b"{\"jsonrpc\": \"2.0\", \n".to_vec(),
            Some(-32700),
        ),
        (
            "invalid UTF-8",
            b"{\"a\":\"\xff\xfe\"}\n".to_vec(),
            Some(-32700),
        ),
        ("oversized", oversized, Some(-32700)),
        (
            "batch with hello",
            format!("[{hello}]\n").into_bytes(),
            Some(-32001),
        ),
        ("empty object", b"{}\n".to_vec(), Some(-32001)),
        (
            "response object",
            b"{\"jsonrpc\":\"2.0\",\"id\":5,\"result\":{}}\n".to_vec(),
            Some(-32001),
        ),
        (
            "hello as notification",
            format!("{hello_note}\n").into_bytes(),
            None,
        ),
    ];
    for (what, bytes, want) in cases {
        let mut raw = d.raw().await;
        let _ = raw.send_bytes(&bytes).await;
        let first = raw.read(Duration::from_secs(4)).await;
        match want {
            Some(c) => {
                let Read::Line(line) = first else {
                    panic!("{what}: no answer ({first:?})")
                };
                let r: Value = serde_json::from_str(&line).expect("json");
                assert_eq!(code(&r), Some(c), "{what}: {r}");
                if c == -32700 {
                    assert_eq!(r["id"], Value::Null, "{what}: id not null: {r}");
                }
                assert!(
                    raw.eof_within(Duration::from_secs(2)).await,
                    "{what}: not closed"
                );
            }
            None => assert_eq!(first, Read::Eof, "{what}: expected no bytes then EOF"),
        }
    }
    assert!(d.running());
}

/// T-P1.1-10 (a to j): wrong or missing token gets -32002 with no versions.
#[tokio::test]
async fn t10_wrong_token() {
    let home = TempDir::new("t10");
    let mut d = TestDaemon::start(&home.path);
    let token = d.token();
    let mut changed = token.clone();
    let last = changed.pop().expect("char");
    changed.push(if last == '0' { '1' } else { '0' });
    let tokens: Vec<Value> = vec![
        json!("ab".repeat(32)),
        json!(""),
        Value::Null, // absent: removed below
        json!(null),
        json!(12345),
        json!(changed),
        json!(token[..token.len() - 1]),
        json!(format!("{token}0")),
        json!(format!(" {token} ")),
        json!("MTOKEN-0d9c-wrong-token-marker"),
    ];
    for (i, t) in tokens.into_iter().enumerate() {
        let mut params = hello_params("x", PROTO);
        if i == 2 {
            params.as_object_mut().expect("obj").remove("token");
        } else {
            params["token"] = t.clone();
        }
        let mut raw = d.raw().await;
        raw.send_json(&request(7, "daemon.hello", params)).await;
        let Read::Line(line) = raw.read(Duration::from_secs(5)).await else {
            panic!("variant {i}: no answer")
        };
        let r: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(code(&r), Some(-32002), "variant {i}: {r}");
        assert!(
            r["error"].get("data").is_none(),
            "variant {i}: data present: {r}"
        );
        assert_no_versions(&line, &token);
        if let Some(s) = t.as_str()
            && !s.trim().is_empty()
        {
            assert!(!line.contains(s.trim()), "variant {i}: token echoed");
        }
        assert!(
            raw.eof_within(Duration::from_secs(2)).await,
            "variant {i}: not closed"
        );
    }
    assert!(d.running());
}

fn assert_no_versions(line: &str, token: &str) {
    assert!(
        !line.contains(super::support::BUILD_ID),
        "buildId leaked: {line}"
    );
    assert!(!line.contains(token), "token leaked: {line}");
    assert!(
        !line.contains("protocolVersion") && !line.contains("daemonVersion"),
        "versions leaked: {line}"
    );
    assert!(
        !line.contains(&format!("\"{SEMVER}\"")),
        "semver leaked: {line}"
    );
}

/// T-P1.1-11: the token is checked before anything else (H3, K35).
#[tokio::test]
async fn t11_token_first() {
    let home = TempDir::new("t11");
    let d = TestDaemon::start(&home.path);
    let token = d.token();
    let mut variants = vec![hello_params("bad", PROTO + 1)];
    let mut no_proto = hello_params("bad", PROTO);
    no_proto
        .as_object_mut()
        .expect("obj")
        .remove("protocolVersion");
    variants.push(no_proto);
    let mut no_cv = hello_params("bad", PROTO);
    no_cv.as_object_mut().expect("obj").remove("clientVersion");
    variants.push(no_cv);
    for p in variants {
        let mut raw = d.raw().await;
        raw.send_json(&request(1, "daemon.hello", p.clone())).await;
        let Read::Line(line) = raw.read(Duration::from_secs(5)).await else {
            panic!("no answer")
        };
        let r: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(code(&r), Some(-32002), "{p} -> {r}");
        assert_no_versions(&line, &token);
        assert!(raw.eof_within(Duration::from_secs(2)).await);
    }
}

fn expected_info() -> Value {
    json!({ "protocolVersion": PROTO, "daemonVersion": this_version(), "runningTasks": 0 })
}

/// T-P1.1-12: protocol mismatch gets -32003 with versions; only the control
/// calls are accepted (H4, K13, R3-1).
#[tokio::test]
async fn t12_protocol_mismatch() {
    let home = TempDir::new("t12");
    let d = TestDaemon::start(&home.path);
    let token = d.token();
    for proto in [PROTO + 1, PROTO - 1, 0] {
        let mut raw = d.raw().await;
        let r = raw.call("daemon.hello", hello_params(&token, proto)).await;
        assert_eq!(code(&r), Some(-32003), "proto {proto}: {r}");
        assert_eq!(r["error"]["data"], expected_info(), "proto {proto}: data");
        let r = raw.call("foo.bar", json!({})).await;
        assert_eq!(code(&r), Some(-32003), "foo.bar on mismatch: {r}");
        let r = raw
            .call(
                "provider.setKey",
                json!({ "provider": NOT_A_PROVIDER, "key": MKEY }),
            )
            .await;
        assert_eq!(code(&r), Some(-32003), "setKey on mismatch: {r}");
        assert!(!r.to_string().contains(MKEY));
        // R3-1: hello "works" on a held-open connection and returns the
        // daemon's info. The spec leaves open whether a hello with the right
        // protocol completes the handshake there (open question in
        // p1.1-protocol-tests.md); both readings return the info.
        let r = raw.call("daemon.hello", hello_params(&token, PROTO)).await;
        let info = r
            .get("result")
            .cloned()
            .unwrap_or_else(|| r["error"]["data"].clone());
        assert!(
            matches!(code(&r), None | Some(-32003)),
            "second hello on mismatch: {r}"
        );
        assert_eq!(info, expected_info(), "second hello on mismatch: {r}");
    }
}

/// T-P1.1-13: hello field validation with a valid token (K11, K35).
#[tokio::test]
async fn t13_hello_validation() {
    let home = TempDir::new("t13");
    let d = TestDaemon::start(&home.path);
    let token = d.token();
    let base = hello_params(&token, PROTO);
    let mut bad: Vec<Value> = Vec::new();
    for pv in [json!("1"), json!(1.5), json!(-1)] {
        let mut p = base.clone();
        p["protocolVersion"] = pv;
        bad.push(p);
    }
    let mut p = base.clone();
    p.as_object_mut().expect("obj").remove("protocolVersion");
    bad.push(p);
    let mut p = base.clone();
    p.as_object_mut().expect("obj").remove("clientVersion");
    bad.push(p);
    for cv in [
        json!("0.0.0"),
        json!({ "semver": MPARAM, "buildId": "x" }),
        json!({ "semver": SEMVER }),
    ] {
        let mut p = base.clone();
        p["clientVersion"] = cv;
        bad.push(p);
    }
    // K35: shape before protocol version.
    let mut p = hello_params(&token, PROTO + 1);
    p.as_object_mut().expect("obj").remove("clientVersion");
    bad.push(p);
    let mut p = hello_params(&token, PROTO + 1);
    p["clientVersion"] = json!({ "semver": "x" });
    bad.push(p);
    for p in bad {
        let mut raw = d.raw().await;
        raw.send_json(&request(1, "daemon.hello", p.clone())).await;
        let Read::Line(line) = raw.read(Duration::from_secs(5)).await else {
            panic!("no answer to {p}")
        };
        let r: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(code(&r), Some(-32602), "{p} -> {r}");
        assert!(!line.contains(MPARAM), "param echoed: {line}");
        assert!(
            raw.eof_within(Duration::from_secs(2)).await,
            "not closed after {p}"
        );
    }
    // Params as an array: the token cannot be read, so the token check
    // fails first (K35).
    let mut raw = d.raw().await;
    raw.send_json(&request(1, "daemon.hello", json!([token])))
        .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32002), "array params: {r}");
    // Extra unknown fields are ignored.
    let mut p = base.clone();
    p["futureField"] = json!(1);
    p["clientVersion"]["extra"] = json!(true);
    let mut raw = d.raw().await;
    let r = raw.call("daemon.hello", p).await;
    assert!(r.get("result").is_some(), "extra fields not ignored: {r}");
}

/// T-P1.1-14: a silent connection is closed at 5 s.
#[tokio::test]
async fn t14_silent_closed() {
    let home = TempDir::new("t14");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.raw().await;
    let start = Instant::now();
    assert_eq!(raw.read(Duration::from_secs(8)).await, Read::Eof);
    let t = start.elapsed();
    assert!(
        t >= Duration::from_millis(4900) && t <= Duration::from_millis(6500),
        "closed after {t:?}"
    );
    assert!(d.running());
}

/// T-P1.1-15: a slow drip is closed at 5 s from connect.
#[tokio::test]
async fn t15_slow_drip() {
    let home = TempDir::new("t15");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.raw().await;
    let start = Instant::now();
    let mut closed = None;
    for b in b"{\"jsonrpc\":\"2.0\",\"method\":\"daemon.hello\""
        .iter()
        .cycle()
    {
        if raw.send_bytes(&[*b]).await.is_err() {
            closed = Some(start.elapsed());
            break;
        }
        if let Read::Eof = raw.read(Duration::from_millis(400)).await {
            closed = Some(start.elapsed());
            break;
        }
        if start.elapsed() > Duration::from_secs(9) {
            break;
        }
    }
    let t = closed.expect("slow drip never closed");
    assert!(
        t >= Duration::from_millis(4900) && t <= Duration::from_millis(6500),
        "closed after {t:?}"
    );
}

/// T-P1.1-16: a late hello succeeds; no idle timeout after the handshake.
#[tokio::test]
async fn t16_late_hello() {
    let home = TempDir::new("t16");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.raw().await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    let r = raw.hello(&d.token()).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(
        raw.read(Duration::from_secs(10)).await,
        Read::Timeout,
        "idle connection closed"
    );
    let r = raw.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
}

/// T-P1.1-17: a -32003 connection closes 5 s after the error (K8a, K34).
#[tokio::test]
async fn t17_mismatch_timer() {
    let home = TempDir::new("t17");
    let d = TestDaemon::start(&home.path);
    let token = d.token();
    // (a) idle, (c) refused replace 1 s after: both close 5 s after the -32003.
    for refuse in [false, true] {
        let mut raw = d.raw().await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let r = raw
            .call("daemon.hello", hello_params(&token, PROTO + 1))
            .await;
        let err_at = Instant::now();
        assert_eq!(code(&r), Some(-32003));
        if refuse {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let r = raw
                .call(
                    "daemon.shutdown",
                    shutdown_params("replace", &version("0.0.0-alpha", "x")),
                )
                .await;
            assert_eq!(code(&r), Some(-32005), "{r}");
        }
        assert_eq!(raw.read(Duration::from_secs(9)).await, Read::Eof);
        let t = err_at.elapsed();
        assert!(
            t >= Duration::from_millis(4800) && t <= Duration::from_millis(6500),
            "refuse={refuse}: closed {t:?} after -32003"
        );
    }
    // (b) userQuit 3 s after the -32003 is honoured.
    let home_b = TempDir::new("t17b");
    let mut d2 = TestDaemon::start(&home_b.path);
    let mut raw = d2.raw().await;
    let r = raw
        .call("daemon.hello", hello_params(&d2.token(), PROTO + 1))
        .await;
    assert_eq!(code(&r), Some(-32003));
    tokio::time::sleep(Duration::from_secs(3)).await;
    let r = raw
        .call(
            "daemon.shutdown",
            shutdown_params("userQuit", &this_version()),
        )
        .await;
    assert_eq!(r["result"], json!({}), "{r}");
    let status = d2.wait_exit(Duration::from_secs(5)).expect("did not exit");
    assert_eq!(status.code(), Some(0));
}

/// T-P1.1-18: silent connections do not block real clients.
#[tokio::test]
async fn t18_silent_do_not_block() {
    let home = TempDir::new("t18");
    let d = TestDaemon::start(&home.path);
    let mut silent = Vec::new();
    for _ in 0..10 {
        silent.push(d.raw().await);
    }
    let start = Instant::now();
    let mut real = d.raw().await;
    let r = real.hello(&d.token()).await;
    assert!(r.get("result").is_some());
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "handshake took {:?}",
        start.elapsed()
    );
    tokio::time::sleep(Duration::from_secs(6)).await;
    for s in &mut silent {
        assert_eq!(
            s.read(Duration::from_millis(500)).await,
            Read::Eof,
            "silent client not closed"
        );
    }
    let r = real.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
}

/// T-P1.1-78: a second hello after a successful handshake gets -32600 (K8b).
#[tokio::test]
async fn t78_second_hello() {
    let home = TempDir::new("t78");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let r = raw.hello(&d.token()).await;
    assert_eq!(code(&r), Some(-32600), "{r}");
    let r = raw.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
}

/// T-P1.1-97 (a to d): `daemon.stopAllTasks` (A20, R3-1).
#[tokio::test]
async fn t97_stop_all_tasks() {
    let home = TempDir::new("t97");
    let mut d = TestDaemon::start(&home.path);
    // (a) normal connection.
    let mut raw = d.ready().await;
    let r = raw.call("daemon.stopAllTasks", json!({})).await;
    assert_eq!(r["result"], json!({ "stopped": 0 }), "{r}");
    // (d) malformed params, and an extra field. Scalar params make the
    // request itself invalid in JSON-RPC 2.0 (-32600, as in T-P1.1-72).
    let r = raw.call("daemon.stopAllTasks", json!([])).await;
    assert_eq!(code(&r), Some(-32602), "[]: {r}");
    let r = raw.call("daemon.stopAllTasks", json!("x")).await;
    assert_eq!(code(&r), Some(-32600), "\"x\": {r}");
    let r = raw
        .call("daemon.stopAllTasks", json!({ "futureField": 1 }))
        .await;
    assert_eq!(r["result"], json!({ "stopped": 0 }), "{r}");
    assert!(d.running());
    // (b) on a -32003 connection.
    let mut raw = d.raw().await;
    let r = raw
        .call("daemon.hello", hello_params(&d.token(), PROTO + 1))
        .await;
    assert_eq!(code(&r), Some(-32003));
    let r = raw.call("daemon.stopAllTasks", json!({})).await;
    assert_eq!(r["result"], json!({ "stopped": 0 }), "{r}");
    let r = raw.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32003));
    // (c) as the first message.
    let mut raw = d.raw().await;
    raw.send_json(&request(4, "daemon.stopAllTasks", json!({})))
        .await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32001), "{r}");
    assert!(raw.eof_within(Duration::from_secs(2)).await);
    assert!(d.running());
}
