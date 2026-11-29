//! Wire-format cases: P1.1-A11 and W1 to W4, K10, K12, L6, P1
//! (T-P1.1-44 to 49, 68 to 72, 74, 86).

use std::time::Duration;

use serde_json::{Value, json};

use super::support::{
    MIB16, NOT_A_PROVIDER, Read, TempDir, TestDaemon, code, powershell, request, shutdown_params,
    this_version,
};

/// A `foo.bar` request line padded with a string param to exactly `len`
/// bytes (without the `\n`).
fn padded_line(id: i64, len: usize, filler: &str) -> Vec<u8> {
    let head =
        format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"foo.bar\",\"params\":{{\"pad\":\"");
    let tail = "\"}}";
    let mut out = head.into_bytes();
    let fill = len - out.len() - tail.len();
    let f = filler.as_bytes();
    out.extend((0..fill).map(|i| f[i % f.len()]));
    out.extend_from_slice(tail.as_bytes());
    assert_eq!(out.len(), len);
    out
}

/// T-P1.1-44: a batch gets -32600 and the connection stays usable.
#[tokio::test]
async fn t44_batch() {
    let home = TempDir::new("t44");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let batches = [
        json!([{ "jsonrpc": "2.0", "id": 1, "method": "foo.bar" }]),
        json!([]),
        json!([request(
            2,
            "daemon.shutdown",
            shutdown_params("userQuit", &this_version())
        )]),
    ];
    for b in batches {
        raw.send_json(&b).await;
        let r = raw.recv().await;
        assert_eq!(code(&r), Some(-32600), "{b} -> {r}");
        assert_eq!(r["id"], Value::Null, "{r}");
        raw.send_json(&request(99, "foo.bar", json!({}))).await;
        let r = raw.recv().await;
        assert_eq!(
            (code(&r), r["id"].clone()),
            (Some(-32601), json!(99)),
            "{r}"
        );
    }
    assert!(d.running(), "a batched shutdown ran");
}

/// T-P1.1-45: an oversized line gets -32700 and the connection is closed.
#[tokio::test]
async fn t45_oversized() {
    let home = TempDir::new("t45");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let mut line = padded_line(5, MIB16 + 1, "x");
    line.push(b'\n');
    let _ = raw.send_bytes(&line).await;
    let r = raw.recv().await;
    assert_eq!(code(&r), Some(-32700), "{r}");
    assert_eq!(r["id"], Value::Null);
    assert!(raw.eof_within(Duration::from_secs(2)).await);
    assert!(d.running());
    d.ready().await;
}

/// T-P1.1-46: lines of exactly 16 MiB and 16 MiB - 1 are accepted.
#[tokio::test]
async fn t46_boundary() {
    let home = TempDir::new("t46");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    for (id, len) in [(1, MIB16), (2, MIB16 - 1)] {
        let mut line = padded_line(id, len, "y");
        line.push(b'\n');
        raw.send_bytes(&line).await.expect("write");
        let r = raw.recv().await;
        assert_eq!(
            (code(&r), r["id"].clone()),
            (Some(-32601), json!(id)),
            "len {len}: {r}"
        );
    }
}

fn private_bytes(pid: u32) -> u64 {
    powershell(&format!("(Get-Process -Id {pid}).PrivateMemorySize64"))
        .parse()
        .unwrap_or(0)
}

/// T-P1.1-47: an endless line is rejected without waiting for a newline.
#[tokio::test]
async fn t47_endless_line() {
    let home = TempDir::new("t47");
    let mut d = TestDaemon::start(&home.path);
    let base = private_bytes(d.pid());
    for after_handshake in [true, false] {
        let mut raw = if after_handshake {
            d.ready().await
        } else {
            d.raw().await
        };
        let chunk = vec![b'z'; 1024 * 1024];
        for _ in 0..16 {
            raw.send_bytes(&chunk).await.expect("write");
        }
        let _ = raw.send_bytes(b"zz").await;
        let r = match raw.read(Duration::from_secs(2)).await {
            Read::Line(l) => serde_json::from_str::<Value>(&l).expect("json"),
            other => panic!("after_handshake={after_handshake}: no -32700 within 2 s ({other:?})"),
        };
        assert_eq!(code(&r), Some(-32700), "{r}");
        assert_eq!(r["id"], Value::Null);
        assert!(raw.eof_within(Duration::from_secs(2)).await);
    }
    let now = private_bytes(d.pid());
    assert!(
        now < base + 64 * 1024 * 1024,
        "private bytes grew from {base} to {now}"
    );
    assert!(d.running());
    d.ready().await;
}

/// T-P1.1-48: invalid UTF-8 gets -32700 with a null id and is closed.
#[tokio::test]
async fn t48_invalid_utf8() {
    let home = TempDir::new("t48");
    let d = TestDaemon::start(&home.path);
    let bad: [&[u8]; 4] = [b"\xff\xfe", b"\xc0\x80", b"\xed\xa0\x80", b"\xe2\x82"];
    for (i, b) in bad.iter().enumerate() {
        let mut raw = d.ready().await;
        let mut line =
            b"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"foo.bar\",\"params\":{\"x\":\"".to_vec();
        line.extend_from_slice(b);
        if i < 3 {
            line.extend_from_slice(b"\"}}");
        }
        line.push(b'\n');
        raw.send_bytes(&line).await.expect("write");
        let r = raw.recv().await;
        assert_eq!(code(&r), Some(-32700), "variant {i}: {r}");
        assert_eq!(r["id"], Value::Null, "variant {i}: {r}");
        assert!(
            raw.eof_within(Duration::from_secs(2)).await,
            "variant {i}: not closed"
        );
    }
}

/// T-P1.1-49: one bad connection does not disturb others.
#[tokio::test]
async fn t49_bad_connection_isolated() {
    let home = TempDir::new("t49");
    let d = TestDaemon::start(&home.path);
    let mut a = d.ready().await;
    let mut b = d.ready().await;
    let r = b.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
    let mut line = padded_line(1, MIB16 + 10, "q");
    line.push(b'\n');
    let _ = a.send_bytes(&line).await;
    let r = b.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
    let r = a.recv().await;
    assert_eq!(code(&r), Some(-32700));
    assert!(a.eof_within(Duration::from_secs(2)).await);
    let r = b.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601));
}

/// T-P1.1-68: pipelined requests in one write.
#[tokio::test]
async fn t68_pipelined() {
    let home = TempDir::new("t68");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let mut bytes = Vec::new();
    for id in 1..=3 {
        bytes.extend(request(id, "foo.bar", json!({})).to_string().into_bytes());
        bytes.push(b'\n');
    }
    raw.send_bytes(&bytes).await.expect("write");
    for id in 1..=3 {
        let Read::Line(line) = raw.read(Duration::from_secs(5)).await else {
            panic!("missing response {id}")
        };
        assert!(!line.contains('\n'));
        let r: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(r["jsonrpc"], "2.0");
        assert_eq!(r["id"], json!(id));
    }
}

/// T-P1.1-69: one request split over many writes.
#[tokio::test]
async fn t69_split_writes() {
    let home = TempDir::new("t69");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let mut line = request(42, "foo.bar", json!({})).to_string().into_bytes();
    line.push(b'\n');
    for b in line {
        raw.send_bytes(&[b]).await.expect("write");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let r = raw.recv().await;
    assert_eq!(r["id"], json!(42));
    assert_eq!(
        raw.read(Duration::from_millis(500)).await,
        Read::Timeout,
        "more than one response"
    );
}

/// T-P1.1-70: exactly one response per request; nothing unsolicited.
#[tokio::test]
async fn t70_one_response_each() {
    let home = TempDir::new("t70");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let mut ids = Vec::new();
    for i in 0..20_i64 {
        let id = if i % 2 == 0 {
            json!(i)
        } else {
            json!(format!("s-{i}"))
        };
        let (method, params) = match i % 3 {
            0 => ("foo.bar", json!({})),
            1 => (
                "provider.setKey",
                json!({ "provider": NOT_A_PROVIDER, "key": "k" }),
            ),
            _ => ("daemon.shutdown", json!({ "reason": "nope" })),
        };
        raw.send_json(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        ids.push(id);
    }
    let mut got = Vec::new();
    for _ in 0..20 {
        got.push(raw.recv().await["id"].clone());
    }
    for id in &ids {
        assert_eq!(
            got.iter().filter(|g| *g == id).count(),
            1,
            "id {id} answered {got:?}"
        );
    }
    assert_eq!(
        raw.read(Duration::from_secs(10)).await,
        Read::Timeout,
        "unsolicited message"
    );
}

/// T-P1.1-71: client notifications are ignored silently (K10).
#[tokio::test]
async fn t71_notifications_ignored() {
    let home = TempDir::new("t71");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    raw.send_json(&json!({ "jsonrpc": "2.0", "method": "foo.bar" }))
        .await;
    raw.send_json(&json!({ "jsonrpc": "2.0", "method": "daemon.shutdown",
        "params": shutdown_params("userQuit", &this_version()) }))
        .await;
    raw.send_json(&request(9, "foo.bar", json!({}))).await;
    let r = raw.recv().await;
    assert_eq!(
        r["id"],
        json!(9),
        "first line was not the answer to id 9: {r}"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(d.running(), "shutdown notification was acted on");
}

/// T-P1.1-72: invalid requests and invalid JSON after the handshake (K10).
#[tokio::test]
async fn t72_invalid_after_handshake() {
    let home = TempDir::new("t72");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let cases: Vec<(String, i64)> = vec![
        (json!({ "id": 1, "method": "foo.bar" }).to_string(), -32600),
        (
            json!({ "jsonrpc": "1.0", "id": 2, "method": "foo.bar" }).to_string(),
            -32600,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": 3, "method": 5 }).to_string(),
            -32600,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": 4, "method": "foo.bar", "params": 7 }).to_string(),
            -32600,
        ),
        (json!({ "jsonrpc": "2.0", "id": 5 }).to_string(), -32600),
        ("{\"jsonrpc\": \"2.0\", \"id\": ".to_owned(), -32700),
    ];
    for (line, want) in cases {
        raw.send_line(&line).await;
        let r = raw.recv().await;
        assert_eq!(code(&r), Some(want), "{line} -> {r}");
        if want == -32700 {
            assert_eq!(r["id"], Value::Null);
        }
        raw.send_json(&request(99, "foo.bar", json!({}))).await;
        let r = raw.recv().await;
        assert_eq!(
            (code(&r), r["id"].clone()),
            (Some(-32601), json!(99)),
            "connection not usable after {line}"
        );
    }
}

/// T-P1.1-74 (revised for P1.3): `provider.setKey` now exists. A provider
/// other than `gemini` gets -32602 (P1.3 V17) before anything is stored, the
/// key is not echoed, and the connection stays usable. Storing a key is
/// tested in the P1.3 tests against the in-memory key store (D2).
#[tokio::test]
async fn t74_set_key_unknown_provider() {
    let home = TempDir::new("t74");
    let d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let r = raw
        .call(
            "provider.setKey",
            json!({ "provider": NOT_A_PROVIDER, "key": "MKEY-74" }),
        )
        .await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert!(!r.to_string().contains("MKEY-74"));
    let r = raw.call("foo.bar", json!({})).await;
    assert_eq!(code(&r), Some(-32601), "connection not usable: {r}");
}

/// T-P1.1-86: responses are routed to the right client (L6).
#[tokio::test]
async fn t86_routing() {
    let home = TempDir::new("t86");
    let d = TestDaemon::start(&home.path);
    let mut one = d.ready().await;
    let mut two = d.ready().await;
    let mut three = d.ready().await;
    for id in 1..=10 {
        one.send_json(&request(id, "foo.bar", json!({}))).await;
        two.send_json(&request(id, "daemon.shutdown", json!({ "reason": "bad" })))
            .await;
        three
            .send_json(&request(
                id,
                "provider.setKey",
                json!({ "provider": NOT_A_PROVIDER, "key": "k" }),
            ))
            .await;
    }
    for (client, want) in [(&mut one, -32601), (&mut two, -32602), (&mut three, -32602)] {
        for id in 1..=10 {
            let r = client.recv().await;
            assert_eq!((r["id"].clone(), code(&r)), (json!(id), Some(want)), "{r}");
        }
        assert_eq!(client.read(Duration::from_millis(300)).await, Read::Timeout);
    }
}
