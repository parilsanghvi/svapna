//! Log cases: P1.1-A10 and L5, C4, N2, K13, K25 (T-P1.1-40, 41, 42, 92).

use std::io::Write as _;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_ipc::{ClientConfig, CurrentUserOwnerCheck, connect_or_start};
use svapna_protocol::BuildVersion;

use super::support::{
    BUILD_ID, MIB16, NOT_A_PROVIDER, PROTO, Read, SEMVER, TempDir, TestDaemon, field, hello_params,
    log_lines, log_text, request, shutdown_params, this_version,
};

const MKEY: &str = "MKEY-40a1-secret-key-marker";
const MPARAM: &str = "MPARAM-40b2-param-marker";
const MTOKEN: &str = "MTOKEN-40c3-wrong-token-marker";
const MRAW: &str = "MRAW-40d4-raw-line-marker";

/// Runs the T-40 session against `d` and returns every response line.
async fn leaky_session(d: &TestDaemon) -> Vec<String> {
    let mut lines = Vec::new();
    let mut raw = d.ready().await;
    for (method, params) in [
        (
            "provider.setKey",
            json!({ "provider": NOT_A_PROVIDER, "key": MKEY }),
        ),
        ("foo.bar", json!({ "x": MPARAM })),
        (
            "daemon.shutdown",
            json!({ "reason": format!("{MPARAM}-r"), "clientVersion": this_version() }),
        ),
    ] {
        lines.push(raw.call(method, params).await.to_string());
    }
    let mut wrong = d.raw().await;
    lines.push(
        wrong
            .call("daemon.hello", hello_params(MTOKEN, PROTO))
            .await
            .to_string(),
    );
    let mut bad_cv = d.raw().await;
    let mut p = hello_params(&d.token(), PROTO);
    p["clientVersion"] = json!(format!("{MPARAM}-cv"));
    lines.push(bad_cv.call("daemon.hello", p).await.to_string());
    let fragment = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"provider.setKey\",\"params\":{{\"provider\":\"{NOT_A_PROVIDER}\",\"key\":\"{MKEY} {MRAW}"
    );
    let utf8 = {
        let mut b = format!("{{\"x\":\"{MRAW}").into_bytes();
        b.extend_from_slice(b"\xff\"}\n");
        b
    };
    let oversized = {
        let mut b = format!("{{\"x\":\"{MRAW}").into_bytes();
        b.resize(MIB16 + 100, b'm');
        b.push(b'\n');
        b
    };
    for bytes in [format!("{fragment}\n").into_bytes(), utf8, oversized] {
        let mut ready = d.ready().await;
        let _ = ready.send_bytes(&bytes).await;
        if let Read::Line(l) = ready.read(Duration::from_secs(5)).await {
            lines.push(l);
        }
    }
    lines
}

/// T-P1.1-40: key, token and params never reach the log, error messages or error data (A10, L5, N2, W4, K13).
#[tokio::test]
async fn t40_no_secrets_in_log() {
    let home = TempDir::new("t40");
    let mut d = TestDaemon::start(&home.path);
    let token = d.token();
    let responses = leaky_session(&d).await;
    let mut raw = d.ready().await;
    let _ = raw
        .call(
            "daemon.shutdown",
            shutdown_params("userQuit", &this_version()),
        )
        .await;
    assert!(d.wait_exit(Duration::from_secs(5)).is_some());
    let mut all_logs = String::new();
    for e in std::fs::read_dir(home.join("logs"))
        .expect("logs")
        .filter_map(Result::ok)
    {
        all_logs.push_str(&String::from_utf8_lossy(
            &std::fs::read(e.path()).expect("read log"),
        ));
    }
    for m in [token.as_str(), MKEY, MPARAM, MTOKEN, MRAW] {
        assert!(!all_logs.contains(m), "log contains {m}");
    }
    let lines = log_lines(&home.path);
    for method in ["provider.setKey", "foo.bar"] {
        assert!(
            lines
                .iter()
                .any(|l| field(l, "method").and_then(Value::as_str) == Some(method)),
            "no IPC line for {method}"
        );
    }
    for r in responses {
        for m in [MKEY, MPARAM, MTOKEN, MRAW] {
            assert!(!r.contains(m), "response contains {m}: {r}");
        }
    }
}

/// T-P1.1-41: IPC log lines hold only the allowed fields (L5, K25).
#[tokio::test]
async fn t41_ipc_line_fields() {
    let home = TempDir::new("t41");
    let d = TestDaemon::start(&home.path);
    let _ = leaky_session(&d).await;
    drop(d);
    let text = log_text(&home.path);
    let allowed = [
        "timestamp",
        "level",
        "target",
        "message",
        "conn",
        "pid",
        "dir",
        "method",
        "id",
        "fields",
    ];
    let mut ipc = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value =
            serde_json::from_str(line).unwrap_or_else(|_| panic!("not a JSON line: {line}"));
        if field(&v, "dir").is_none() {
            continue;
        }
        ipc += 1;
        let flat: Vec<String> = v
            .as_object()
            .expect("object")
            .iter()
            .flat_map(|(k, val)| {
                if k == "fields" {
                    val.as_object()
                        .map_or_else(Vec::new, |o| o.keys().cloned().collect())
                } else {
                    vec![k.clone()]
                }
            })
            .collect();
        for k in &flat {
            assert!(
                allowed.contains(&k.as_str()),
                "IPC line has field {k}: {line}"
            );
        }
        for need in ["conn", "pid", "dir", "method", "id"] {
            assert!(
                flat.iter().any(|k| k == need),
                "IPC line lacks {need}: {line}"
            );
        }
        if let Some(m) = field(&v, "message").and_then(Value::as_str) {
            assert!(!m.contains("MKEY") && !m.contains("MPARAM"), "{line}");
        }
    }
    assert!(ipc > 10, "only {ipc} IPC lines");
}

/// T-P1.1-92: the log is flushed within a second while running (K25).
#[tokio::test]
async fn t92_log_flush() {
    let home = TempDir::new("t92");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    raw.send_json(&request(0, "foo.bar", json!({}))).await;
    raw.send_json(&json!({ "jsonrpc": "2.0", "id": "flush-1", "method": "foo.bar" }))
        .await;
    let _ = raw.recv().await;
    let _ = raw.recv().await;
    let found = super::support::wait_for_async(Duration::from_secs(2), || {
        log_lines(&home.path).iter().any(|l| {
            field(l, "method").and_then(Value::as_str) == Some("foo.bar")
                && field(l, "id").and_then(Value::as_str) == Some("flush-1")
        })
    })
    .await;
    assert!(found, "log line not written within 2 s");
}

#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// While there is only one subscriber, a line first reached on a thread without one is switched off for all; this one hears nothing (#359).
static SECOND: LazyLock<tracing::Dispatch> =
    LazyLock::new(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));

/// T-P1.1-42: the client library logs no params, results or token (C4, N2).
#[tokio::test]
async fn t42_client_library_logs() {
    let home = TempDir::new("t42");
    let d = TestDaemon::start(&home.path);
    let buf = Arc::new(Mutex::new(Vec::new()));
    let writer = Capture(Arc::clone(&buf));
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::TRACE)
        .finish();
    LazyLock::force(&SECOND);
    let guard = tracing::subscriber::set_default(subscriber);
    let config = ClientConfig {
        client_version: BuildVersion {
            semver: SEMVER.to_owned(),
            build_id: BUILD_ID.to_owned(),
        },
        home: Some(home.path.clone()),
        owner_check: Arc::new(CurrentUserOwnerCheck),
    };
    let conn = connect_or_start(config).await.expect("connect");
    let r: Result<Value, _> = conn
        .client
        .request(
            "provider.setKey",
            &json!({ "provider": NOT_A_PROVIDER, "key": MKEY }),
        )
        .await;
    assert!(r.is_err());
    let r: Result<Value, _> = conn
        .client
        .request("foo.bar", &json!({ "x": MPARAM }))
        .await;
    assert!(r.is_err());
    drop(guard);
    let mut text = buf.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let _ = text.flush();
    let text = String::from_utf8_lossy(&text).to_string();
    assert!(
        text.contains("ipc"),
        "nothing captured; the test would pass vacuously:\n{text}"
    );
    for m in [MKEY, MPARAM, d.token().as_str()] {
        assert!(!text.contains(m), "client log contains {m}:\n{text}");
    }
}
