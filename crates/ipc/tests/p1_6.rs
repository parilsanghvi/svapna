//! P1.6 ipc cases (I1 `connect_existing`, I2 the bounded notification queue, I3 `quit_mismatched`), written by the test agent from p1.6-app-tests.md (T-P1.6-65 to 73), P2.6's (T-P2.6-62, 63 from p2.6-rest-tests.md) and O1's T-O1-66. A test-owned fake daemon serves each temp home's pipe; nothing touches the real home.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_ipc::{
    ClientConfig, ConnectError, ConnectNotice, NOTIFICATION_BOUND, NotificationQueue,
    OwnerCheckError, connect_existing, quit_mismatched,
};
use svapna_protocol::{BuildVersion, JsonRpcVersion, Notification, PROTOCOL_VERSION};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::windows::named_pipe::ServerOptions;

fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

struct Temp(PathBuf);

impl Temp {
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let p = std::env::temp_dir().join(format!(
            "svapna-ipc-p16-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(p.join("daemon")).expect("temp home");
        Self(p)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn client_version() -> BuildVersion {
    BuildVersion {
        semver: "1.0.0".to_owned(),
        build_id: "client".to_owned(),
    }
}

fn config(home: &Path) -> ClientConfig {
    let mut c = ClientConfig::new(client_version());
    c.home = Some(home.to_path_buf());
    c
}

#[derive(Clone)]
enum Hello {
    Ready(&'static str, &'static str, u32),
    Mismatch(&'static str, &'static str, u32),
    Reject,
    Refused(bool),
    Silent,
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<(usize, String, Instant)>>>);

impl Log {
    fn push(&self, conn: usize, method: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push((
            conn,
            method.to_owned(),
            Instant::now(),
        ));
    }

    fn all(&self) -> Vec<(usize, String, Instant)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn methods(&self) -> Vec<String> {
        self.all().into_iter().map(|(_, m, _)| m).collect()
    }
}

struct Fake {
    log: Log,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn version(semver: &str, build: &str) -> Value {
    json!({ "semver": semver, "buildId": build })
}

/// A fake daemon on the home's pipe: answers hello per `mode`, `daemon.shutdown` with `{}` (then stops serving), pushes `pushes` after a successful hello.
fn fake(home: &Path, mode: Hello, pushes: Vec<Value>) -> Fake {
    let pipe = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
    std::fs::write(home.join("daemon").join("token"), "fake-token").expect("token");
    let log = Log::default();
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&pipe)
        .expect("create the fake pipe");
    let task_log = log.clone();
    let stop = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn(async move {
        let mut conn_id = 0usize;
        loop {
            let accepted = tokio::select! {
                r = server.connect() => r,
                () = stop.notified() => return,
            };
            if accepted.is_err() {
                return;
            }
            let Ok(next) = ServerOptions::new().create(&pipe) else {
                return;
            };
            let conn = std::mem::replace(&mut server, next);
            conn_id += 1;
            let id = conn_id;
            let log = task_log.clone();
            let mode = mode.clone();
            let pushes = pushes.clone();
            let stop = Arc::clone(&stop);
            tokio::spawn(async move {
                let (read, mut write) = tokio::io::split(conn);
                let mut lines = BufReader::new(read).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    let method = msg["method"].as_str().unwrap_or_default().to_owned();
                    log.push(
                        id,
                        format!(
                            "{method} {}",
                            msg["params"]["reason"].as_str().unwrap_or("")
                        )
                        .trim_end(),
                    );
                    let rid = msg["id"].clone();
                    let mut out = Vec::new();
                    let mut quit = false;
                    match method.as_str() {
                        "daemon.hello" => match &mode {
                            Hello::Ready(s, b, n) => {
                                out.push(json!({ "jsonrpc": "2.0", "id": rid, "result": { "protocolVersion": PROTOCOL_VERSION, "daemonVersion": version(s, b), "runningTasks": n } }));
                                out.extend(pushes.iter().cloned());
                            }
                            Hello::Mismatch(s, b, n) => out.push(json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32003, "message": "protocol version mismatch", "data": { "protocolVersion": PROTOCOL_VERSION + 7, "daemonVersion": version(s, b), "runningTasks": n } } })),
                            Hello::Reject => out.push(json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32002, "message": "handshake rejected" } })),
                            Hello::Refused(null_id) => {
                                let id = if *null_id { Value::Null } else { rid.clone() };
                                out.push(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32004, "message": "caller refused" } }));
                                quit = true;
                            }
                            Hello::Silent => {}
                        },
                        "daemon.shutdown" => {
                            out.push(json!({ "jsonrpc": "2.0", "id": rid, "result": {} }));
                            quit = true;
                        }
                        _ => out.push(json!({ "jsonrpc": "2.0", "id": rid, "result": {} })),
                    }
                    for v in out {
                        let mut bytes = v.to_string().into_bytes();
                        bytes.push(b'\n');
                        if write.write_all(&bytes).await.is_err() {
                            return;
                        }
                    }
                    let _ = write.flush().await;
                    if quit {
                        stop.notify_one();
                        return;
                    }
                }
            });
        }
    });
    Fake { log, task }
}

fn pipe_exists(home: &Path) -> bool {
    let pipe = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
    match tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe) {
        Ok(_) => true,
        Err(e) => e.raw_os_error() != Some(2),
    }
}

/// T-P1.6-65 (I1, S9): with no pipe, `connect_existing` answers `NotRunning` at once and starts nothing.
#[tokio::test]
async fn t65_not_running() {
    let home = Temp::new("t65");
    let t0 = Instant::now();
    let r = connect_existing(config(&home.0)).await;
    assert!(matches!(r, Err(ConnectError::NotRunning)), "{:?}", r.err());
    assert!(t0.elapsed() < Duration::from_secs(1));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!pipe_exists(&home.0), "nothing was started");
}

/// T-P1.6-66 (I1, P1.1 C2): a daemon of the same build is used, with its hello result.
#[tokio::test]
async fn t66_same_build() {
    let home = Temp::new("t66");
    let f = fake(&home.0, Hello::Ready("1.0.0", "client", 2), vec![]);
    let c = connect_existing(config(&home.0)).await.expect("connect");
    assert_eq!(c.daemon.running_tasks, 2);
    assert_eq!(c.daemon.daemon_version.semver, "1.0.0");
    assert!(c.notice.is_none());
    let _: Value = c
        .client
        .request("chat.list", &json!({}))
        .await
        .expect("call");
    assert_eq!(f.log.methods(), ["daemon.hello", "chat.list"]);
}

/// T-P1.6-67 (I1, C1, P1.1 C3, K4, K7, N5): each version row; never a shutdown, never a start.
#[tokio::test]
async fn t67_version_rows() {
    let rows: Vec<(Hello, &str)> = vec![
        (
            Hello::Ready("0.9.0", "old", 1),
            "older busy, same protocol: used with the notice",
        ),
        (
            Hello::Ready("2.0.0", "new", 0),
            "newer, same protocol: used",
        ),
        (Hello::Ready("0.9.0", "old", 0), "older idle: ReplaceNeeded"),
        (
            Hello::Ready("1.0.0", "other", 0),
            "same semver other build, idle: ReplaceNeeded",
        ),
        (
            Hello::Mismatch("0.9.0", "old", 0),
            "other protocol, older idle",
        ),
        (
            Hello::Mismatch("0.9.0", "old", 3),
            "other protocol, older busy",
        ),
        (Hello::Mismatch("2.0.0", "new", 0), "other protocol, newer"),
    ];
    for (i, (mode, label)) in rows.into_iter().enumerate() {
        let home = Temp::new(&format!("t67-{i}"));
        let f = fake(&home.0, mode, vec![]);
        let r = connect_existing(config(&home.0)).await;
        match i {
            0 => {
                let c = r.unwrap_or_else(|e| panic!("{label}: {e:?}"));
                assert_eq!(c.notice, Some(ConnectNotice::OlderDaemonBusy), "{label}");
            }
            1 => {
                let c = r.unwrap_or_else(|e| panic!("{label}: {e:?}"));
                assert!(c.notice.is_none(), "{label}");
            }
            2 | 3 => assert!(
                matches!(r, Err(ConnectError::ReplaceNeeded { .. })),
                "{label}: {:?}",
                r.err()
            ),
            4 => assert!(
                matches!(
                    r,
                    Err(ConnectError::ReplaceNeeded { .. }
                        | ConnectError::IncompatibleDaemon { .. })
                ),
                "{label}: {:?}",
                r.err()
            ),
            5 => assert!(
                matches!(r, Err(ConnectError::OlderDaemonBusyIncompatible { ref daemon }) if daemon.running_tasks == 3),
                "{label}: {:?}",
                r.err()
            ),
            _ => assert!(
                matches!(r, Err(ConnectError::NewerDaemonIncompatible { .. })),
                "{label}: {:?}",
                r.err()
            ),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            !f.log
                .methods()
                .iter()
                .any(|m| m.starts_with("daemon.shutdown")),
            "{label}: {:?}",
            f.log.methods()
        );
    }
}

/// T-P1.6-68 (I1, P1.1 C0, H3, K18, K20): handshake and owner errors are `connect_or_start`'s variants, with one attempt each.
#[tokio::test]
async fn t68_handshake_errors() {
    let home = Temp::new("t68a");
    let f = fake(&home.0, Hello::Reject, vec![]);
    let r = connect_existing(config(&home.0)).await;
    assert!(
        matches!(r, Err(ConnectError::HandshakeRejected)),
        "{:?}",
        r.err()
    );
    assert_eq!(f.log.methods().len(), 1);

    let home = Temp::new("t68b");
    let f = fake(&home.0, Hello::Ready("1.0.0", "client", 0), vec![]);
    let mut cfg = config(&home.0);
    cfg.owner_check = Arc::new(|_: std::os::windows::io::BorrowedHandle<'_>| {
        Err(OwnerCheckError::NotCurrentUser)
    });
    let r = connect_existing(cfg).await;
    assert!(
        matches!(r, Err(ConnectError::PipeOwnerRefused(_))),
        "{:?}",
        r.err()
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(f.log.methods().is_empty(), "no token sent");

    let home = Temp::new("t68d");
    let _f = fake(&home.0, Hello::Ready("1.0.0", "client", 0), vec![]);
    std::fs::remove_file(home.0.join("daemon").join("token")).expect("rm token");
    let r = connect_existing(config(&home.0)).await;
    assert!(
        matches!(r, Err(ConnectError::TokenUnreadable(_))),
        "{:?}",
        r.err()
    );
}

/// T-P1.6-68 (c) (I1): a daemon that never answers hello gives `HandshakeTimedOut` (the client's 10 s handshake timeout).
#[tokio::test]
async fn t68c_handshake_timeout() {
    let home = Temp::new("t68c");
    let _f = fake(&home.0, Hello::Silent, vec![]);
    let t0 = Instant::now();
    let r = connect_existing(config(&home.0)).await;
    assert!(
        matches!(r, Err(ConnectError::HandshakeTimedOut)),
        "{:?}",
        r.err()
    );
    assert!(t0.elapsed() < Duration::from_secs(15));
}

fn note(method: &str, params: Value) -> Notification {
    Notification {
        jsonrpc: JsonRpcVersion::V2,
        method: method.to_owned(),
        params: Some(params),
    }
}

fn event(chat: &str, seq: u64) -> Notification {
    note(
        "chat.event",
        json!({ "chatId": chat, "seq": seq, "event": { "type": "taskState", "taskId": "t", "state": "running" } }),
    )
}

fn drain(q: &mut NotificationQueue) -> Vec<Notification> {
    std::iter::from_fn(|| q.pop()).collect()
}

/// T-P1.6-69, 70 (I2, C2, C30): at the bound, the arriving chat's queued events are dropped and one `slowConsumer` is queued; that chat stays dropped until it re-subscribes; other chats keep theirs.
#[test]
fn t69_t70_queue_overflow() {
    assert_eq!(NOTIFICATION_BOUND, 4_096);
    let mut q = NotificationQueue::new(10);
    for s in 1..=6 {
        q.push(event("x", s));
    }
    for s in 1..=4 {
        q.push(event("y", s));
    }
    q.push(event("x", 7));
    q.push(event("x", 8));
    q.push(event("y", 5));
    let out = drain(&mut q);
    let xs: Vec<&Notification> = out
        .iter()
        .filter(|n| n.params.as_ref().is_some_and(|p| p["chatId"] == "x"))
        .collect();
    assert_eq!(xs.len(), 1, "only the synthetic end is left for x");
    assert_eq!(xs[0].method, "chat.subscriptionEnded");
    assert_eq!(
        xs[0].params.as_ref().expect("p")["reason"],
        json!("slowConsumer")
    );
    let ys: Vec<u64> = out
        .iter()
        .filter(|n| {
            n.method == "chat.event" && n.params.as_ref().is_some_and(|p| p["chatId"] == "y")
        })
        .filter_map(|n| n.params.as_ref().and_then(|p| p["seq"].as_u64()))
        .collect();
    assert_eq!(ys, [1, 2, 3, 4, 5], "y kept every event");
    q.push(event("x", 9));
    assert!(drain(&mut q).is_empty(), "x stays dropped");
    q.resubscribed("x");
    q.push(event("x", 1));
    let out = drain(&mut q);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].method, "chat.event");
}

/// T-P1.6-69 (C2 edges): never-dropped notifications are queued past the bound; a chat with nothing queued is itself dropped with one `slowConsumer`; at most one per chat.
#[test]
fn t69_queue_edges() {
    let mut q = NotificationQueue::new(3);
    for s in 1..=3 {
        q.push(event("x", s));
    }
    q.push(note(
        "project.ask",
        json!({ "askId": "k", "folder": "f", "candidates": [] }),
    ));
    q.push(note(
        "daemon.configWarning",
        json!({ "keys": [], "unreadable": true }),
    ));
    q.push(event("z", 1));
    q.push(event("z", 2));
    let out = drain(&mut q);
    let methods: Vec<&str> = out.iter().map(|n| n.method.as_str()).collect();
    assert_eq!(methods.iter().filter(|m| **m == "project.ask").count(), 1);
    assert_eq!(
        methods
            .iter()
            .filter(|m| **m == "daemon.configWarning")
            .count(),
        1
    );
    let ends: Vec<&Notification> = out
        .iter()
        .filter(|n| n.method == "chat.subscriptionEnded")
        .collect();
    assert_eq!(ends.len(), 1, "{methods:?}");
    assert_eq!(ends[0].params.as_ref().expect("p")["chatId"], json!("z"));
    assert_eq!(
        out.iter().filter(|n| n.method == "chat.event").count(),
        3,
        "x kept its 3"
    );
}

/// T-P1.6-71 (I2, C3): usage.totals, `chat.stateChanged` and `chat.queueChanged` are latest-only per key, never dropped, and a replaced one goes to the end.
#[test]
fn t71_latest_only() {
    let mut q = NotificationQueue::new(2);
    q.push(note(
        "usage.totals",
        json!({ "day": "d", "providers": [{ "calls": 1 }] }),
    ));
    for (chat, state, seq) in [("a", "running", 1), ("b", "running", 1), ("a", "idle", 5)] {
        q.push(note(
            "chat.stateChanged",
            json!({ "chatId": chat, "state": state, "lastSeq": seq }),
        ));
    }
    q.push(note(
        "chat.queueChanged",
        json!({ "chatId": "a", "pending": [1], "returned": [] }),
    ));
    q.push(event("x", 1));
    q.push(event("x", 2));
    q.push(event("x", 3));
    q.push(note(
        "chat.queueChanged",
        json!({ "chatId": "a", "pending": [], "returned": [] }),
    ));
    q.push(note(
        "usage.totals",
        json!({ "day": "d", "providers": [{ "calls": 9 }] }),
    ));
    let out = drain(&mut q);
    let usage: Vec<&Notification> = out.iter().filter(|n| n.method == "usage.totals").collect();
    assert_eq!(usage.len(), 1);
    assert_eq!(
        usage[0].params.as_ref().expect("p")["providers"][0]["calls"],
        json!(9)
    );
    assert_eq!(
        out.last().expect("last").method,
        "usage.totals",
        "a replaced item goes to the end"
    );
    let states: Vec<&Value> = out
        .iter()
        .filter(|n| n.method == "chat.stateChanged")
        .filter_map(|n| n.params.as_ref())
        .collect();
    assert_eq!(states.len(), 2);
    let a = states.iter().find(|p| p["chatId"] == "a").expect("a");
    assert_eq!(a["state"], json!("idle"));
    let qs: Vec<&Value> = out
        .iter()
        .filter(|n| n.method == "chat.queueChanged")
        .filter_map(|n| n.params.as_ref())
        .collect();
    assert_eq!(qs.len(), 1);
    assert_eq!(qs[0]["pending"], json!([]));
    assert!(
        out.iter().any(|n| n.method == "chat.subscriptionEnded"),
        "x overflowed past 2"
    );
}

/// T-P1.6-69 through a Client (I2): a client that does not read keeps at most the bound of one chat's events, ends it with `slowConsumer`, and keeps other chats' events.
#[tokio::test]
async fn t69_client_bounded() {
    let home = Temp::new("t69c");
    let mut pushes: Vec<Value> = (1..=5_000)
        .map(|s| json!({ "jsonrpc": "2.0", "method": "chat.event", "params": { "chatId": "x", "seq": s, "event": { "type": "taskState", "taskId": "t", "state": "running" } } }))
        .collect();
    pushes.extend((1..=3).map(|s| json!({ "jsonrpc": "2.0", "method": "chat.event", "params": { "chatId": "y", "seq": s, "event": { "type": "taskState", "taskId": "t", "state": "running" } } })));
    pushes.push(json!({ "jsonrpc": "2.0", "method": "usage.totals", "params": { "day": "d", "providers": [] } }));
    let _f = fake(&home.0, Hello::Ready("1.0.0", "client", 0), pushes);
    let mut c = connect_existing(config(&home.0)).await.expect("connect");
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let mut notes = c.client.take_notifications().expect("stream");
    let mut got = Vec::new();
    while let Some(n) = notes.try_next() {
        got.push(n);
    }
    assert!(got.len() <= NOTIFICATION_BOUND + 4, "{}", got.len());
    let x_events = got
        .iter()
        .filter(|n| {
            n.method == "chat.event" && n.params.as_ref().is_some_and(|p| p["chatId"] == "x")
        })
        .count();
    let x_end = got
        .iter()
        .filter(|n| n.method == "chat.subscriptionEnded")
        .count();
    assert_eq!((x_events, x_end), (0, 1), "x dropped and ended once");
    let y = got
        .iter()
        .filter(|n| {
            n.method == "chat.event" && n.params.as_ref().is_some_and(|p| p["chatId"] == "y")
        })
        .count();
    assert_eq!(y, 3);
    assert!(got.iter().any(|n| n.method == "usage.totals"));
}

/// T-P1.6-72 (I3, P1.1 H4, K8a, K6, C24): `userQuit` goes on the same connection right after -32003, well before 5 s; the call returns once the pipe is gone.
#[tokio::test]
async fn t72_quit_mismatched() {
    let home = Temp::new("t72");
    let f = fake(&home.0, Hello::Mismatch("0.9.0", "old", 2), vec![]);
    let r = quit_mismatched(config(&home.0)).await;
    let daemon = r.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(daemon.running_tasks, 2);
    let log = f.log.all();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(
        (log[0].1.as_str(), log[1].1.as_str()),
        ("daemon.hello", "daemon.shutdown userQuit")
    );
    assert_eq!(log[0].0, log[1].0, "the same connection");
    if full() {
        assert!(log[1].2.duration_since(log[0].2) < Duration::from_secs(1));
    }
    assert!(!pipe_exists(&home.0), "returned after the pipe went");
}

/// T-P1.6-73 (I3, N5): a matching daemon is never quit; no daemon is `NotRunning`.
#[tokio::test]
async fn t73_quit_mismatched_other_states() {
    let home = Temp::new("t73a");
    let f = fake(&home.0, Hello::Ready("1.0.0", "client", 1), vec![]);
    let r = quit_mismatched(config(&home.0)).await;
    assert!(r.is_err(), "a matching protocol is not quit");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        !f.log
            .methods()
            .iter()
            .any(|m| m.starts_with("daemon.shutdown")),
        "{:?}",
        f.log.methods()
    );
    assert!(pipe_exists(&home.0));

    let home = Temp::new("t73c");
    let r = quit_mismatched(config(&home.0)).await;
    assert!(matches!(r, Err(ConnectError::NotRunning)), "{:?}", r.err());
}

/// T-O1-66 (O1 P4, P7, P1.6 I2): `projectConfig.status` is latest-only per project, the newest kept, and it drops no chat's events.
#[test]
fn t_o1_66_project_config_latest_only() {
    let mut q = NotificationQueue::new(4);
    for s in 1..=4 {
        q.push(event("x", s));
    }
    for (project, hash) in [("p", 1), ("p2", 1), ("p", 2), ("p2", 2), ("p", 3)] {
        q.push(note(
            "projectConfig.status",
            json!({ "projectId": project, "state": "ok", "hash": hash }),
        ));
    }
    let out = drain(&mut q);
    let last: Vec<(&Value, &Value)> = out
        .iter()
        .filter(|n| n.method == "projectConfig.status")
        .filter_map(|n| n.params.as_ref())
        .map(|p| (&p["projectId"], &p["hash"]))
        .collect();
    assert_eq!(last, [(&json!("p2"), &json!(2)), (&json!("p"), &json!(3))]);
    let events = out.iter().filter(|n| n.method == "chat.event").count();
    assert_eq!(events, 4);
    assert_eq!(out.len(), 6);
}

/// T-D9-45 (V2.5 D9, P1.6 I2): `pending.changed` is kept once per project, and it drops no chat's events.
#[test]
fn t_d9_45_pending_changed_latest_only() {
    let mut q = NotificationQueue::new(4);
    for s in 1..=4 {
        q.push(event("x", s));
    }
    for project in ["p", "p2", "p", "p"] {
        q.push(note("pending.changed", json!({ "projectId": project })));
    }
    let out = drain(&mut q);
    let told: Vec<&Value> = out
        .iter()
        .filter(|n| n.method == "pending.changed")
        .filter_map(|n| n.params.as_ref())
        .map(|p| &p["projectId"])
        .collect();
    assert_eq!(told, [&json!("p2"), &json!("p")]);
    assert_eq!(out.len(), 6);
}

/// T-M4-39 (M4 WT5, P1.6 I2): `memory.status` is latest-only: fifty of them keep one, the newest, and no other note is dropped or moved.
#[test]
fn t_m4_39_memory_status_latest_only() {
    let mut q = NotificationQueue::new(60);
    for s in 1..=50 {
        q.push(note(
            "memory.status",
            json!({ "state": "held", "commit": format!("{s:064}") }),
        ));
        q.push(event("x", s));
        assert_eq!(q.len(), usize::try_from(s).expect("small") + 1);
    }
    q.push(note("memory.status", json!({ "state": "ok" })));
    q.push(event("y", 1));
    let out = drain(&mut q);
    let methods: Vec<&str> = out.iter().map(|n| n.method.as_str()).collect();
    assert_eq!(out.len(), 52);
    assert_eq!(methods[50], "memory.status");
    assert_eq!(out[50].params, Some(json!({ "state": "ok" })));
    let seqs: Vec<&Value> = out
        .iter()
        .filter(|n| n.method == "chat.event")
        .filter_map(|n| n.params.as_ref())
        .filter(|p| p["chatId"] == "x")
        .collect();
    let want: Vec<Value> = (1..=50).filter_map(|s| event("x", s).params).collect();
    assert_eq!(seqs, want.iter().collect::<Vec<_>>());
}

/// T-P2.6-62 (P2.6 L2, P2.2 S2, P2.4 R7): `chat.workspace` per chat and `rules.status` per project are latest-only, the newest moved to the end, and never dropped at the bound.
#[test]
fn t_p26_62_workspace_and_rules_latest_only() {
    let mut q = NotificationQueue::new(4);
    for i in 0..200_u64 {
        q.push(note(
            "chat.workspace",
            json!({ "chatId": "x", "state": "ready", "n": i }),
        ));
        q.push(note(
            "chat.workspace",
            json!({ "chatId": "y", "state": "ready", "n": i }),
        ));
        q.push(note(
            "rules.status",
            json!({ "projectId": "p", "state": "changedOutside", "n": i }),
        ));
        q.push(note(
            "rules.status",
            json!({ "projectId": "q", "state": "unreadable", "n": i }),
        ));
        if i == 100 {
            q.push(event("x", 1));
        }
    }
    for s in 2..20 {
        q.push(event("z", s));
    }
    let got = drain(&mut q);
    let latest: Vec<(String, Value)> = got
        .iter()
        .filter(|n| n.method == "chat.workspace" || n.method == "rules.status")
        .map(|n| {
            let p = n.params.clone().unwrap_or(Value::Null);
            let key = p
                .get("chatId")
                .or_else(|| p.get("projectId"))
                .cloned()
                .unwrap_or(Value::Null);
            (format!("{} {key}", n.method), p["n"].clone())
        })
        .collect();
    assert_eq!(
        latest,
        vec![
            ("chat.workspace \"x\"".to_owned(), json!(199)),
            ("chat.workspace \"y\"".to_owned(), json!(199)),
            ("rules.status \"p\"".to_owned(), json!(199)),
            ("rules.status \"q\"".to_owned(), json!(199)),
        ],
        "one of each, the newest, after the event that came before it"
    );
    let first_event = got
        .iter()
        .position(|n| n.method == "chat.event")
        .expect("event");
    let first_latest = got
        .iter()
        .position(|n| n.method != "chat.event")
        .expect("latest");
    assert!(
        first_event < first_latest,
        "a replaced item moves to the end"
    );
}

/// T-P2.6-63 (P2.6 L3, P2.4 C1): -32004 from the daemon is `CallerRefused` for `connect_existing` and `connect_or_start`, with one connection, no shutdown and no retry.
#[tokio::test]
async fn t_p26_63_caller_refused() {
    for (label, null_id) in [("a", true), ("b", false)] {
        let home = Temp::new(&format!("p26-63{label}"));
        let f = fake(&home.0, Hello::Refused(null_id), vec![]);
        let r = connect_existing(config(&home.0)).await;
        assert!(
            matches!(r, Err(ConnectError::CallerRefused)),
            "{label}: {:?}",
            r.err()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            f.log.methods(),
            vec!["daemon.hello".to_owned()],
            "{label}: one hello, no shutdown, no retry"
        );
    }
    let home = Temp::new("p26-63c");
    let f = fake(&home.0, Hello::Refused(true), vec![]);
    let r = svapna_ipc::connect_or_start(config(&home.0)).await;
    assert!(
        matches!(r, Err(ConnectError::CallerRefused)),
        "{:?}",
        r.err()
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        f.log.methods(),
        vec!["daemon.hello".to_owned()],
        "never replaces or retries"
    );
}
