//! In-process client library cases: C0, C4, K18, K29, R3-1
//! (T-P1.1-06, 87, 88, 97 e).

use std::os::windows::io::BorrowedHandle;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_ipc::{
    CallError, ClientConfig, ConnectError, CurrentUserOwnerCheck, OwnerCheckError, PipeOwnerCheck,
    connect_or_start,
};
use svapna_protocol::BuildVersion;

use super::fake::{FakeConfig, FakeDaemon, OtherMode};
use super::support::{BUILD_ID, SEMVER, TempDir, TestDaemon};

fn config(home: &std::path::Path, owner: Arc<dyn PipeOwnerCheck>) -> ClientConfig {
    ClientConfig {
        client_version: BuildVersion {
            semver: SEMVER.to_owned(),
            build_id: BUILD_ID.to_owned(),
        },
        home: Some(home.to_path_buf()),
        owner_check: owner,
    }
}

/// T-P1.1-06: the owner check with a faked server user (A2, C0, K18).
#[tokio::test]
async fn t06_owner_check() {
    let checks: [Arc<dyn PipeOwnerCheck>; 2] = [
        Arc::new(|_h: BorrowedHandle<'_>| Err(OwnerCheckError::NotCurrentUser)),
        Arc::new(|_h: BorrowedHandle<'_>| {
            Err(OwnerCheckError::Lookup(std::io::Error::other(
                "process not found",
            )))
        }),
    ];
    for check in checks {
        let home = TempDir::new("t06");
        let fake = FakeDaemon::start(&home.path, FakeConfig::ready(SEMVER, BUILD_ID, 0));
        let start = Instant::now();
        let outcome = connect_or_start(config(&home.path, check)).await;
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "took {:?}",
            start.elapsed()
        );
        assert!(
            matches!(outcome, Err(ConnectError::PipeOwnerRefused(_))),
            "{outcome:?}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            fake.methods().is_empty(),
            "fake received {:?}",
            fake.methods()
        );
        assert_eq!(super::support::started_pids(&home.path), Vec::<u32>::new());
    }
}

/// T-P1.1-87: concurrent calls, out-of-order responses and the notification
/// stream (C4).
#[tokio::test]
async fn t87_concurrent_calls() {
    let home = TempDir::new("t87");
    let notes: Vec<Value> = (1..=3)
        .map(|seq| {
            json!({ "jsonrpc": "2.0", "method": "chat.event",
            "params": { "chatId": "c1", "seq": seq, "event": { "type": "textDelta" } } })
        })
        .collect();
    let mut cfg = FakeConfig::ready(SEMVER, BUILD_ID, 0);
    cfg.other = OtherMode::EchoReversed(10, notes);
    let _fake = FakeDaemon::start(&home.path, cfg);
    let mut conn = connect_or_start(config(&home.path, Arc::new(CurrentUserOwnerCheck)))
        .await
        .expect("connect");
    let mut stream = conn.client.take_notifications().expect("notifications");
    let client = Arc::new(conn.client);
    let mut calls = tokio::task::JoinSet::new();
    for n in 0..10 {
        let client = Arc::clone(&client);
        calls.spawn(async move {
            let r: Result<Value, CallError> = client.request("test.echo", &json!({ "n": n })).await;
            (n, r)
        });
    }
    let mut seen = Vec::new();
    for _ in 0..3 {
        let note = tokio::time::timeout(Duration::from_secs(5), stream.next())
            .await
            .expect("notification timeout")
            .expect("stream ended");
        assert_eq!(note.method, "chat.event");
        seen.push(note.params.expect("params")["seq"].as_u64().expect("seq"));
    }
    assert_eq!(seen, [1, 2, 3]);
    while let Some(done) = calls.join_next().await {
        let (n, r) = done.expect("task");
        let v = r.unwrap_or_else(|e| panic!("call {n} failed: {e}"));
        assert_eq!(
            v,
            json!({ "echo": { "n": n } }),
            "call {n} got another call's result"
        );
    }
}

/// T-P1.1-88: a dropped connection fails calls with "disconnected", ends the
/// stream, and the library does not reconnect (C4, K29).
#[tokio::test]
async fn t88_dropped_connection() {
    let home = TempDir::new("t88");
    let mut cfg = FakeConfig::ready(SEMVER, BUILD_ID, 0);
    cfg.other = OtherMode::Drop;
    let fake = FakeDaemon::start(&home.path, cfg);
    let mut conn = connect_or_start(config(&home.path, Arc::new(CurrentUserOwnerCheck)))
        .await
        .expect("connect");
    let mut stream = conn.client.take_notifications().expect("notifications");
    let start = Instant::now();
    let r: Result<Value, CallError> = conn.client.request("test.drop", &json!({})).await;
    assert!(matches!(r, Err(CallError::Disconnected)), "{r:?}");
    assert!(start.elapsed() < Duration::from_secs(2));
    let r: Result<Value, CallError> = conn.client.request("test.after", &json!({})).await;
    assert!(matches!(r, Err(CallError::Disconnected)), "{r:?}");
    let end = tokio::time::timeout(Duration::from_secs(2), stream.next())
        .await
        .expect("stream did not end");
    assert!(end.is_none());
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(fake.connections(), 1, "the library reconnected");
}

/// T-P1.1-97 (e), rewritten for P1.5 T4 (test fix, P1.5 test agent): the
/// client library no longer has `stop_all_tasks`, and the method answers
/// -32601 through it (T-P1.5-61).
#[tokio::test]
async fn t97e_stop_all_tasks_library() {
    let home = TempDir::new("t97e");
    let _d = TestDaemon::start(&home.path);
    let conn = connect_or_start(config(&home.path, Arc::new(CurrentUserOwnerCheck)))
        .await
        .expect("connect");
    let r: Result<Value, CallError> = conn
        .client
        .request("daemon.stopAllTasks", &json!({}))
        .await;
    assert!(
        matches!(&r, Err(CallError::Rpc(e)) if e.code == -32601),
        "{r:?}"
    );
}
