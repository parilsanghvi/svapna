//! P1.6 relay cases against the relay core (C26) with test parts, an in-process daemon (`TestDaemon`) and a test-owned fake daemon, written by the test agent from p1.6-app-tests.md (T-P1.6-18, 20, 22, 30, 32, 53, 89 to 95, 99, 100, 102, 104, 166, 169, 174, 177, 191, 225 to 230), and from p2.6-cards-tests.md and p2.6-rest-tests.md (T-P2.6-49, 50, 52, 61), and from b1-quick-wins-tests.md (T-B1-32 to 34, 45, 46), and from b8-pictures-tests.md (T-PC-02). Nothing touches the real home, the Credential Manager or the network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../crates/agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the cleaner's tests use the rest")]
#[path = "../../../crates/pictures/tests/b8/make.rs"]
mod make;
#[expect(dead_code, reason = "the relay tests use part of the harness")]
#[path = "../../../crates/daemon/tests/p1_4/support.rs"]
mod support;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_app_lib::relay::{
    BoxFuture, Clock, Connector, Dialogs, EventSink, Found, Opener, QuitOutcome, Relay, RelayParts,
    dropped_folder, what_dropped,
};
use svapna_daemon_lib::provider::{KeyStore as _, MemoryKeyStore, TokioClock};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{MemorySeams, MemoryStep};
use svapna_ipc::{ClientConfig, ConnectError, Connection, OwnerCheckError};
use svapna_protocol::{BuildVersion, ErrorObject, HelloResult, ProviderId, Secret};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::windows::named_pipe::ServerOptions;
use tokio::sync::watch;

use support::{D, F0, NoJitter, Root, Step, canary_key, gate, say};

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn app_version() -> BuildVersion {
    BuildVersion {
        semver: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: env!("SVAPNA_BUILD_ID").to_owned(),
    }
}

/// The connector: real ipc calls for the temp home, every call recorded; scripted errors first when given.
struct TestConnector {
    home: PathBuf,
    calls: Mutex<Vec<&'static str>>,
    start_errors: Mutex<VecDeque<ConnectError>>,
    existing_errors: Mutex<VecDeque<ConnectError>>,
    refused_breakaway: Mutex<VecDeque<bool>>,
}

impl TestConnector {
    fn new(home: &Path) -> Arc<Self> {
        Arc::new(Self {
            home: home.to_path_buf(),
            calls: Mutex::new(Vec::new()),
            start_errors: Mutex::new(VecDeque::new()),
            existing_errors: Mutex::new(VecDeque::new()),
            refused_breakaway: Mutex::new(VecDeque::new()),
        })
    }

    fn config(&self) -> ClientConfig {
        let mut c = ClientConfig::new(app_version());
        c.home = Some(self.home.clone());
        c
    }

    fn calls(&self) -> Vec<&'static str> {
        lock(&self.calls).clone()
    }
}

impl Connector for TestConnector {
    fn connect_or_start(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        lock(&self.calls).push("start");
        let scripted = lock(&self.start_errors).pop_front();
        let refused = lock(&self.refused_breakaway).pop_front();
        let config = self.config();
        Box::pin(async move {
            if let Some(e) = scripted {
                return Err(e);
            }
            let mut c = svapna_ipc::connect_or_start(config).await?;
            // T-P1.6-191: stands in for a start whose job-object breakaway was refused (P1.6 F2).
            if let Some(refused) = refused {
                c.breakaway_refused = refused;
            }
            Ok(c)
        })
    }

    fn connect_existing(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        lock(&self.calls).push("existing");
        let scripted = lock(&self.existing_errors).pop_front();
        let config = self.config();
        Box::pin(async move {
            if let Some(e) = scripted {
                return Err(e);
            }
            svapna_ipc::connect_existing(config).await
        })
    }

    fn quit_mismatched(&self) -> BoxFuture<'_, Result<HelloResult, ConnectError>> {
        lock(&self.calls).push("quit");
        let config = self.config();
        Box::pin(svapna_ipc::quit_mismatched(config))
    }
}

/// A clock that moves only when the test advances it; it keeps when each sleep began and how long it is.
#[derive(Clone)]
struct TestClock {
    time: Arc<watch::Sender<Duration>>,
    sleeps: Arc<Mutex<Vec<(Duration, Duration)>>>,
}

impl TestClock {
    fn new() -> Self {
        Self {
            time: Arc::new(watch::channel(Duration::ZERO).0),
            sleeps: Arc::default(),
        }
    }

    fn advance(&self, by: Duration) {
        self.time.send_modify(|t| *t += by);
    }

    fn sleeping(&self) -> bool {
        let last = lock(&self.sleeps).last().copied();
        last.is_some_and(|(at, long)| at + long > self.now())
    }
}

impl Clock for TestClock {
    fn now(&self) -> Duration {
        *self.time.borrow()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        let mut rx = self.time.subscribe();
        let now = *rx.borrow();
        let deadline = now + duration;
        lock(&self.sleeps).push((now, duration));
        Box::pin(async move {
            loop {
                if *rx.borrow_and_update() >= deadline {
                    return;
                }
                if rx.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
    }
}

struct RealClock(tokio::time::Instant);

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

#[derive(Default)]
struct TestDialogs {
    answers: Mutex<VecDeque<bool>>,
    asked: Mutex<Vec<(String, String)>>,
    folder: Mutex<Option<String>>,
    pictures: Mutex<Vec<PathBuf>>,
}

impl Dialogs for TestDialogs {
    fn confirm(&self, title: String, message: String) -> BoxFuture<'_, bool> {
        lock(&self.asked).push((title, message));
        let answer = lock(&self.answers).pop_front().unwrap_or(false);
        Box::pin(async move { answer })
    }

    fn pick_folder(&self) -> BoxFuture<'_, Option<String>> {
        let f = lock(&self.folder).clone();
        Box::pin(async move { f })
    }

    fn pick_pictures(&self) -> BoxFuture<'_, Vec<PathBuf>> {
        let picked = lock(&self.pictures).clone();
        Box::pin(async move { picked })
    }
}

#[derive(Default)]
struct TestOpener {
    urls: Mutex<Vec<String>>,
    paths: Mutex<Vec<PathBuf>>,
}

impl Opener for TestOpener {
    fn open_url(&self, url: &str) -> std::io::Result<()> {
        lock(&self.urls).push(url.to_owned());
        Ok(())
    }

    fn open_path(&self, path: &Path) -> std::io::Result<()> {
        lock(&self.paths).push(path.to_path_buf());
        Ok(())
    }
}

/// The window's stand-in: records batches, and acknowledges each one (C3) unless told not to.
struct Sink {
    batches: Mutex<Vec<Value>>,
    auto_ack: Mutex<bool>,
    relay: Mutex<Weak<Relay>>,
}

impl Sink {
    fn new(auto_ack: bool) -> Arc<Self> {
        Arc::new(Self {
            batches: Mutex::new(Vec::new()),
            auto_ack: Mutex::new(auto_ack),
            relay: Mutex::new(Weak::new()),
        })
    }

    fn items(&self) -> Vec<Value> {
        lock(&self.batches)
            .iter()
            .flat_map(|b| b["items"].as_array().cloned().unwrap_or_default())
            .collect()
    }

    fn states(&self) -> Vec<String> {
        self.items()
            .iter()
            .filter(|i| i["kind"] == "connection")
            .filter_map(|i| i["state"].as_str().map(str::to_owned))
            .collect()
    }

    fn notes(&self, method: &str) -> Vec<Value> {
        self.items()
            .iter()
            .filter(|i| i["kind"] == "notification" && i["method"] == method)
            .map(|i| i["params"].clone())
            .collect()
    }
}

impl EventSink for Sink {
    fn send(&self, batch: Value) -> bool {
        let id = batch["batchId"].as_u64().unwrap_or(0);
        lock(&self.batches).push(batch);
        if *lock(&self.auto_ack)
            && let Some(relay) = lock(&self.relay).upgrade()
        {
            tokio::spawn(async move { relay.ack(id) });
        }
        true
    }
}

struct Rig {
    relay: Arc<Relay>,
    connector: Arc<TestConnector>,
    dialogs: Arc<TestDialogs>,
    opener: Arc<TestOpener>,
    sink: Arc<Sink>,
}

fn rig_with(home: &Path, clock: Arc<dyn Clock>, auto_ack: bool) -> Rig {
    let connector = TestConnector::new(home);
    let dialogs = Arc::new(TestDialogs::default());
    let opener = Arc::new(TestOpener::default());
    let relay = Relay::new(RelayParts {
        connector: connector.clone(),
        clock,
        dialogs: dialogs.clone(),
        opener: opener.clone(),
        data_folder: (home.to_path_buf(), false),
        daemon_log: home.join("logs").join("daemon.log"),
    });
    let sink = Sink::new(auto_ack);
    *lock(&sink.relay) = Arc::downgrade(&relay);
    relay.attach(sink.clone());
    Rig {
        relay,
        connector,
        dialogs,
        opener,
        sink,
    }
}

fn rig(home: &Path) -> Rig {
    rig_with(home, Arc::new(RealClock(tokio::time::Instant::now())), true)
}

fn run(r: &Rig) {
    tokio::spawn(Arc::clone(&r.relay).run());
}

async fn until(what: &str, mut cond: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !cond() {
        assert!(tokio::time::Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn connected(r: &Rig) {
    until("connected", || {
        r.relay.status()["connection"]["state"] == "connected"
    })
    .await;
}

fn daemon_on(home: &Path, tt: &support::Tt, keys: &MemoryKeyStore) -> TestDaemon {
    TestDaemon::start(
        home,
        TestParts {
            keys: Arc::new(keys.clone()),
            transport: Arc::new(tt.clone()),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: svapna_daemon_lib::provider::GeminiOptions::default(),
            resume_gate: None,
            tool_hook: None,
        },
    )
    .expect("start")
}

fn preseed(d: &D) {
    let entry = svapna_daemon_lib::gemini_entry(d.home()).expect("entry");
    d.keys
        .set(&entry, &Secret::new(d.key.clone()))
        .expect("preseed");
}

async fn create(r: &Rig, folder: &Path) -> String {
    let v = r
        .relay
        .request(
            "chat.create",
            json!({ "folder": folder.display().to_string() }),
        )
        .await
        .expect("chat.create");
    v["chatId"].as_str().expect("chatId").to_owned()
}

async fn send(r: &Rig, chat: &str, text: &str) -> Value {
    r.relay
        .request(
            "chat.send",
            json!({ "chatId": chat, "message": [{ "text": text, "origin": "typed" }] }),
        )
        .await
        .expect("chat.send")
}

fn seqs(sink: &Sink, chat: &str) -> Vec<u64> {
    sink.notes("chat.event")
        .iter()
        .filter(|p| p["chatId"] == chat)
        .filter_map(|p| p["seq"].as_u64())
        .collect()
}

fn ended(sink: &Sink, chat: &str) -> bool {
    sink.notes("chat.event").iter().any(|p| {
        p["chatId"] == chat && p["event"]["type"] == "taskState" && p["event"]["state"] != "running"
    })
}

/// T-P1.6-18, 22 (A4, S9, I1): after a dropped connection the relay retries with `connect_existing` only and reconnects; a re-subscribe from the last seq gives every later seq once.
#[tokio::test]
async fn t18_reconnect_catch_up() {
    let d = D::start("p16r18");
    preseed(&d);
    let f = F0::new("p16r18");
    let g = gate();
    d.tt.push(say("a").with_step(1, Step::Gate(g.clone())));
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    assert_eq!(r.connector.calls(), ["start"]);
    assert_eq!(
        r.sink.states().first().map(String::as_str),
        Some("connecting")
    );
    let chat = create(&r, &f.repo).await;
    let _ = send(&r, &chat, "hi").await;
    until("first events", || seqs(&r.sink, &chat).len() >= 3).await;
    d.daemon.drop_all_connections();
    until("reconnected", || {
        let s = r.sink.states();
        s.iter().filter(|x| *x == "connected").count() == 2
    })
    .await;
    let states = r.sink.states();
    let at = states
        .iter()
        .position(|x| x == "reconnecting")
        .expect("reconnecting");
    assert_eq!(states[at + 1], "connected", "{states:?}");
    assert!(
        r.connector.calls()[1..].iter().all(|c| *c == "existing"),
        "{:?}",
        r.connector.calls()
    );
    let last = seqs(&r.sink, &chat).into_iter().max().unwrap_or(0);
    let v = r
        .relay
        .request(
            "chat.subscribe",
            json!({ "chatId": chat, "afterSeq": last }),
        )
        .await
        .expect("resubscribe");
    assert!(v["lastSeq"].as_u64().is_some());
    g.add_permits(1);
    until("run ended", || ended(&r.sink, &chat)).await;
    let got = seqs(&r.sink, &chat);
    let stored = d.messages(&chat).len() as u64;
    assert_eq!(got, (1..=stored).collect::<Vec<_>>(), "every seq once");
}

/// T-P1.6-22 (S9, S10, I1, A6): a vanished daemon gives a growing `connect_existing` back-off (never above 5 s), the died state only after 10 s on the relay's clock, no retries after it, and `connect_or_start` only on Restart.
#[tokio::test]
async fn t22_died_after_grace() {
    let d = D::start("p16r22");
    let clock = TestClock::new();
    let r = rig_with(d.home(), Arc::new(clock.clone()), true);
    run(&r);
    connected(&r).await;
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    until("reconnecting", || {
        r.sink.states().last().is_some_and(|s| s == "reconnecting")
    })
    .await;
    let mut elapsed = Duration::ZERO;
    while elapsed < Duration::from_millis(9_900) {
        tokio::time::sleep(Duration::from_millis(15)).await;
        clock.advance(Duration::from_millis(250));
        elapsed += Duration::from_millis(250);
        assert_ne!(
            r.relay.status()["connection"]["state"],
            "died",
            "died before 10 s, at {elapsed:?}"
        );
    }
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_millis(15)).await;
        clock.advance(Duration::from_millis(250));
    }
    until("died", || r.relay.status()["connection"]["state"] == "died").await;
    let calls = r.connector.calls();
    assert!(
        !calls[1..].contains(&"start"),
        "never connect_or_start before Restart: {calls:?}"
    );
    let tries = calls.len();
    assert!((4..=12).contains(&tries), "back-off grew: {tries} tries");
    clock.advance(Duration::from_secs(60));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(r.connector.calls().len(), tries, "retries stop once died");
    let d = D {
        daemon: daemon_on(&home.path, &tt, &keys),
        tt,
        keys,
        home,
        key,
    };
    let status = r.relay.restart();
    assert_eq!(status["connection"]["state"], "died");
    connected(&r).await;
    assert_eq!(r.connector.calls().last(), Some(&"start"));
    assert_eq!(
        r.connector
            .calls()
            .iter()
            .filter(|c| **c == "start")
            .count(),
        2
    );
    drop(d);
}

/// T-P1.6-30 (A8, A2, N2, C26): methods outside the allow-list are refused with -32601 "method not allowed" and never reach the daemon; allowed ones answer as the daemon does.
#[tokio::test]
async fn t30_allow_list() {
    let d = D::start("p16r30");
    let f = F0::new("p16r30");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let canary = canary_key();
    for m in [
        "daemon.shutdown",
        "provider.setKey",
        "chat.get",
        "daemon.hello",
        "daemon.stopAllTasks",
        "foo.bar",
        "Chat.Send",
        "chat.send ",
        "",
        "chat.send\n",
    ] {
        let e = r
            .relay
            .request(m, json!({ "reason": "userQuit", "provider": "gemini", "key": canary, "clientVersion": app_version() }))
            .await
            .expect_err(m);
        assert_eq!(
            (e.code, e.message.as_str()),
            (-32601, "method not allowed"),
            "{m:?}"
        );
        assert!(e.data.is_none(), "{m:?}");
    }
    assert!(d.daemon.is_running(), "daemon.shutdown never reached it");
    let entry = svapna_daemon_lib::gemini_entry(d.home()).expect("entry");
    assert!(
        d.keys.get(&entry).expect("get").is_none(),
        "provider.setKey never reached it"
    );
    let chat = create(&r, &f.repo).await;
    let mut raw = d.client().await;
    for (m, p) in [
        ("chat.list", json!({})),
        ("chat.resume", json!({ "chatId": chat })),
        ("chat.unqueue", json!({ "chatId": chat, "queueId": "x" })),
        ("chat.toolResult", json!({ "chatId": chat, "seq": 1 })),
        ("provider.hasKey", json!({ "provider": "gemini" })),
        ("chat.cancel", json!({ "chatId": chat })),
        (
            "project.answer",
            json!({ "askId": "nope", "choice": "new" }),
        ),
    ] {
        let via = r.relay.request(m, p.clone()).await;
        let direct = raw.call(m, p.clone()).await;
        match via {
            Ok(v) => assert_eq!(v, direct["result"], "{m}"),
            Err(e) => {
                assert_eq!(json!(e.code), direct["error"]["code"], "{m}");
                assert_eq!(e.data, direct["error"].get("data").cloned(), "{m}");
            }
        }
    }
}

/// T-P1.6-32 (A6, A8, S13, S10, C24, PQ1): Quit confirms with the running count from a fresh list, sends `userQuit` only on OK, then never reconnects; no confirmation with nothing running.
#[tokio::test]
async fn t32_quit_daemon() {
    let d = D::start("p16r32");
    preseed(&d);
    let f = F0::new("p16r32");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let g = gate();
    d.tt.push(say("x").with_step(0, Step::Gate(g.clone())));
    d.tt.push(say("y").with_step(0, Step::Gate(g.clone())));
    let c1 = create(&r, &f.repo).await;
    let c2 = create(&r, &f.repo).await;
    let _ = send(&r, &c1, "a").await;
    let _ = send(&r, &c2, "b").await;
    lock(&r.dialogs.answers).push_back(false);
    assert_eq!(r.relay.quit_daemon().await, QuitOutcome::Cancelled);
    let asked = lock(&r.dialogs.asked).clone();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].1.contains("Quitting stops 2 running answers"),
        "{asked:?}"
    );
    assert!(d.daemon.is_running());
    lock(&r.dialogs.answers).push_back(true);
    let before = r.connector.calls().len();
    assert_eq!(r.relay.quit_daemon().await, QuitOutcome::Quit);
    until("daemon gone", || !d.daemon.is_running()).await;
    until("quit state", || {
        r.sink.states().last().is_some_and(|s| s == "quit")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        r.connector.calls().len(),
        before,
        "no retry after our own Quit"
    );
    assert!(
        !r.sink
            .states()
            .iter()
            .any(|s| s == "reconnecting" || s == "died")
    );
    assert!(!r.relay.quit_available());
    assert_eq!(
        r.relay.quit_daemon().await,
        QuitOutcome::Unavailable,
        "C24: unavailable while disconnected"
    );

    let d2 = D::start("p16r32b");
    let r2 = rig(d2.home());
    run(&r2);
    connected(&r2).await;
    assert_eq!(r2.relay.quit_daemon().await, QuitOutcome::Quit);
    assert!(
        lock(&r2.dialogs.asked).is_empty(),
        "nothing running: no confirmation"
    );
}

/// T-P1.6-90 (A5, A7, N1): `open_url` refuses every non-http(s) scheme and never calls the opener for them.
#[tokio::test]
async fn t90_open_url_refusals() {
    let home = Root::new("p16r90");
    let r = rig(&home.path);
    for url in [
        "file:///C:/Windows/win.ini",
        "FILE:///C:/x",
        r"\\host\share\x",
        "//host/share",
        r"\\?\C:\x",
        "javascript:alert(1)",
        " JavaScript:alert(1)",
        "search-ms:query=x",
        "ms-settings:display",
        "ms-msdt:/id",
        "ms-word:ofe|u|https://x",
        "mailto:a@b.c",
        "data:text/html,<b>x</b>",
        "blob:https://x/1",
        "vbscript:x",
        "about:blank",
        "tauri://localhost",
        "svapna://x",
        "ftp://x",
        r"C:\Windows\notepad.exe",
        "notepad.exe",
        "",
        "not a url",
        "http//missing-colon",
    ] {
        let e = r.relay.open_url(url).expect_err(url);
        assert_eq!(e.data, Some(json!({ "relay": "refused" })), "{url:?}");
    }
    assert!(
        lock(&r.opener.urls).is_empty(),
        "{:?}",
        lock(&r.opener.urls)
    );
}

/// T-P1.6-91 (A5): http and https links reach the opener once each, parsed.
#[tokio::test]
async fn t91_open_url_accepts() {
    let home = Root::new("p16r91");
    let r = rig(&home.path);
    let long = format!("https://example.invalid/{}", "a".repeat(4_000));
    for url in [
        "https://example.invalid/a?b=c#d",
        "HTTP://EXAMPLE.INVALID/",
        "http://www.example.invalid",
        "https://user@example.invalid/",
        r"https:\\example.invalid\x",
        "https://xn--bcher-kva.example/",
        long.as_str(),
    ] {
        r.relay
            .open_url(url)
            .unwrap_or_else(|e| panic!("{url}: {e:?}"));
    }
    let urls = lock(&r.opener.urls).clone();
    assert_eq!(urls.len(), 7);
    assert!(
        urls.iter()
            .all(|u| u.starts_with("http://") || u.starts_with("https://")),
        "{urls:?}"
    );
    assert_eq!(urls[1], "http://example.invalid/");
    assert_eq!(urls[4], "https://example.invalid/x");
}

/// T-P1.6-20 (A5, S10, A2): `open_diagnostics_log` opens exactly the daemon's log.
#[tokio::test]
async fn t20_open_log() {
    let home = Root::new("p16r20");
    let r = rig(&home.path);
    r.relay.open_diagnostics_log().expect("open");
    assert_eq!(
        *lock(&r.opener.paths),
        [home.path.join("logs").join("daemon.log")]
    );
}

/// T-P1.6-92, 177 (A3, C3): notifications reach the window only through the sink, batched, in order, with one batch in flight until acknowledged.
#[tokio::test]
async fn t92_t177_batches() {
    let d = D::start("p16r92");
    preseed(&d);
    let f = F0::new("p16r92");
    let r = rig_with(
        d.home(),
        Arc::new(RealClock(tokio::time::Instant::now())),
        false,
    );
    run(&r);
    until("first batch", || !lock(&r.sink.batches).is_empty()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        lock(&r.sink.batches).len(),
        1,
        "nothing more before the ack"
    );
    r.relay.ack(999);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        lock(&r.sink.batches).len(),
        1,
        "an unknown batchId changes nothing"
    );
    let first = lock(&r.sink.batches)[0]["batchId"].as_u64().expect("id");
    *lock(&r.sink.auto_ack) = true;
    r.relay.ack(first);
    until("more batches", || {
        lock(&r.sink.batches).len() >= 2 || r.relay.status()["connection"]["state"] == "connected"
    })
    .await;
    connected(&r).await;
    // Batching without timing: no acks while the run goes, so whatever arrives meanwhile has to wait for one release.
    *lock(&r.sink.auto_ack) = false;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = lock(&r.sink.batches).len();
    let parts: Vec<Value> = (0..50)
        .map(|i| support::chunk(&[support::text(&format!("w{i} "))], None))
        .collect();
    let mut values = parts;
    values.push(support::chunk(&[], Some("STOP")));
    d.tt.push(support::Reply::sse(&values));
    let chat = create(&r, &f.repo).await;
    let _ = send(&r, &chat, "go").await;
    d.wait_idle(&chat).await;
    // A round trip after the run, then a generous wait for the relay's pump; at least two queued items are all the check needs.
    let _ = r.relay.request("chat.list", json!({})).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let held = lock(&r.sink.batches).len();
    assert!(
        (before..=before + 1).contains(&held),
        "at most one batch in flight while unacknowledged"
    );
    let last = lock(&r.sink.batches)[held - 1]["batchId"]
        .as_u64()
        .expect("id");
    *lock(&r.sink.auto_ack) = true;
    r.relay.ack(last);
    until("run ended", || ended(&r.sink, &chat)).await;
    let got = seqs(&r.sink, &chat);
    let stored = d.messages(&chat).len() as u64;
    assert_eq!(got, (1..=stored).collect::<Vec<_>>());
    let batches = lock(&r.sink.batches).clone();
    let released = batches[held]["items"].as_array().map_or(0, Vec::len);
    assert!(
        released >= 2,
        "the items queued behind an unacknowledged batch go out together: {released}"
    );
    let items: usize = batches[before..]
        .iter()
        .map(|b| b["items"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(
        batches.len() - before < items,
        "{} batches for {items} items",
        batches.len() - before
    );
    let ids: Vec<u64> = batches
        .iter()
        .filter_map(|b| b["batchId"].as_u64())
        .collect();
    assert!(ids.windows(2).all(|w| w[1] > w[0]), "{ids:?}");
}

/// T-P1.6-93, 94 (A2, C27, S12, P1.2 S42, S43): a later attach replaces the sink and its first batch carries the connection state, the latest usage and the cached config warning; `daemon_status` reports the same.
#[tokio::test]
async fn t93_t94_attach_and_status() {
    let d = D::with_config("p16r93", "[agent]\nlayer1_retries = 99\n");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    until("usage", || !r.sink.notes("usage.totals").is_empty()).await;
    let status = r.relay.status();
    assert_eq!(status["connection"]["state"], "connected");
    assert_eq!(
        status["daemon"]["daemonVersion"]["semver"],
        json!(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        status["dataFolder"]["path"],
        json!(d.home().display().to_string())
    );
    assert_eq!(status["dataFolder"]["isDefault"], json!(false));
    assert_eq!(
        status["configWarning"]["keys"],
        json!(["agent.layer1_retries"])
    );
    assert_eq!(status["usage"]["providers"][0]["provider"], json!("gemini"));
    assert_eq!(status["notices"], json!([]));
    let second = Sink::new(true);
    *lock(&second.relay) = Arc::downgrade(&r.relay);
    let before = lock(&r.sink.batches).len();
    r.relay.attach(second.clone());
    until("first batch on the new sink", || {
        !lock(&second.batches).is_empty()
    })
    .await;
    let first = lock(&second.batches)[0]["items"].clone();
    let items = first.as_array().expect("items");
    assert_eq!(items[0]["kind"], "connection");
    assert_eq!(items[0]["state"], "connected");
    assert!(
        items.iter().any(|i| i["method"] == "usage.totals"),
        "{first}"
    );
    assert!(
        items.iter().any(|i| i["method"] == "daemon.configWarning"),
        "{first}"
    );
    let _ = r.relay.request("chat.list", json!({})).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        lock(&r.sink.batches).len(),
        before,
        "the old sink gets nothing more"
    );
}

/// T-P1.6-95, 102 (A2, A8, N3, P1.3 K2, V17): `set_key` stores the key and logs only the method and outcome; invalid keys come back as the daemon's -32602; no log line holds a param, the key or event text.
#[tokio::test]
async fn t95_t102_set_key_and_logs() {
    let buf = global_log();
    let d = D::start("p16r95");
    let f = F0::new("p16r95");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let key = canary_key();
    let ok = r
        .relay
        .set_key(ProviderId::Gemini, Secret::new(key.clone()))
        .await
        .expect("set");
    assert_eq!(ok, json!({}));
    let entry = svapna_daemon_lib::gemini_entry(d.home()).expect("entry");
    assert_eq!(
        d.keys
            .get(&entry)
            .expect("get")
            .map(|s| s.expose().to_owned()),
        Some(key.clone())
    );
    assert!(serde_json::from_value::<ProviderId>(json!("openai")).is_err());
    for (p, k) in [
        (ProviderId::Gemini, "  "),
        (ProviderId::Gemini, "kéy"),
        (ProviderId::Claude, "abc"),
    ] {
        let e = r
            .relay
            .set_key(p, Secret::new(k.to_owned()))
            .await
            .expect_err(k);
        assert_eq!(e.code, -32602, "{p:?} {k}");
    }
    let marker = "CANARY-PARAM-7f3a";
    let folder = f.repo.display().to_string();
    let chat = create(&r, &f.repo).await;
    d.tt.push(say(marker));
    let _ = send(&r, &chat, marker).await;
    until("run ended", || ended(&r.sink, &chat)).await;
    let _ = r
        .relay
        .request(
            "chat.queue",
            json!({ "chatId": chat, "spans": [{ "text": marker, "origin": "typed" }] }),
        )
        .await;
    let _ = r
        .relay
        .open_url(&format!("https://example.invalid/{marker}"));
    let _ = r.relay.open_url(&format!("file:///{marker}"));
    let _ = r.relay.request("foo.bar", json!({ "x": marker })).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let text = String::from_utf8_lossy(&lock(&buf)).into_owned();
    assert!(text.contains("provider.setKey"), "{text}");
    assert!(text.contains("chat.send"), "{text}");
    assert!(!text.contains(&key), "the key is in the log");
    assert!(
        !text.contains(marker),
        "a param or event text is in the log"
    );
    assert!(!text.contains(&folder), "a folder param is in the log");
    support::sweep(d.home(), &key, &d.tt.requests());
}

struct LogWriter(Arc<Mutex<Vec<u8>>>);

/// The relay's log for the whole test binary; other tests run on other threads, so only a global subscriber sees the relay's tasks reliably.
fn global_log() -> Arc<Mutex<Vec<u8>>> {
    static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    Arc::clone(LOG.get_or_init(|| {
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let writer = {
            let buf = Arc::clone(&buf);
            move || LogWriter(Arc::clone(&buf))
        };
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(writer)
            .with_max_level(tracing::Level::TRACE)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("the only global subscriber");
        buf
    }))
}

impl std::io::Write for LogWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        lock(&self.0).extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// T-P1.6-100 (A6, C24): `daemon_restart` while connected does nothing and returns the status; the running answer goes on.
#[tokio::test]
async fn t100_restart_while_connected() {
    let d = D::start("p16r100");
    preseed(&d);
    let f = F0::new("p16r100");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let g = gate();
    d.tt.push(say("x").with_step(1, Step::Gate(g.clone())));
    let chat = create(&r, &f.repo).await;
    let _ = send(&r, &chat, "go").await;
    let status = r.relay.restart();
    assert_eq!(status["connection"]["state"], "connected");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(r.connector.calls(), ["start"]);
    assert!(d.daemon.is_running());
    g.add_permits(1);
    until("run ended", || ended(&r.sink, &chat)).await;
}

/// T-P1.6-166 (S9, S11, C1, C23): a reconnect failure outside C23's three stops retrying and shows that error's state at once; never `connect_or_start`.
#[tokio::test]
async fn t166_reconnect_errors() {
    for (i, e) in [
        ConnectError::HandshakeRejected,
        ConnectError::ReplaceNeeded {
            daemon: hello("0.0.0-alpha", 0),
        },
        ConnectError::NewerDaemonIncompatible {
            daemon: hello("99.0.0", 0),
        },
    ]
    .into_iter()
    .enumerate()
    {
        let d = D::start(&format!("p16r166-{i}"));
        let r = rig(d.home());
        run(&r);
        connected(&r).await;
        let want = match &e {
            ConnectError::HandshakeRejected => "handshakeRejected",
            ConnectError::ReplaceNeeded { .. } => "replaceNeeded",
            _ => "newerDaemonIncompatible",
        };
        lock(&r.connector.existing_errors).push_back(e);
        d.daemon.drop_all_connections();
        until("error state", || {
            r.relay.status()["connection"]["state"] == "error"
        })
        .await;
        assert_eq!(
            r.relay.status()["connection"]["detail"]["error"],
            json!(want)
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(r.connector.calls(), ["start", "existing"], "{want}");
    }
}

fn hello(semver: &str, running: u32) -> HelloResult {
    serde_json::from_value(json!({ "protocolVersion": 2, "daemonVersion": { "semver": semver, "buildId": "x" }, "runningTasks": running })).expect("hello")
}

/// Each error's name on the card; a new kind breaks the build here, so T-P1.6-229 gets its row.
fn kind(e: &ConnectError) -> &'static str {
    match e {
        ConnectError::Home(_) => "home",
        ConnectError::PipeOwnerRefused(_) => "pipeOwnerRefused",
        ConnectError::DaemonBinaryMissing(_) => "daemonBinaryMissing",
        ConnectError::SpawnFailed(_) => "spawnFailed",
        ConnectError::ConnectTimedOut => "connectTimedOut",
        ConnectError::TokenUnreadable(_) => "tokenUnreadable",
        ConnectError::HandshakeRejected => "handshakeRejected",
        ConnectError::HandshakeTimedOut => "handshakeTimedOut",
        ConnectError::NewerDaemonIncompatible { .. } => "newerDaemonIncompatible",
        ConnectError::OlderDaemonBusyIncompatible { .. } => "olderDaemonBusyIncompatible",
        ConnectError::IncompatibleDaemon { .. } => "incompatibleDaemon",
        ConnectError::ReplaceTimedOut => "replaceTimedOut",
        ConnectError::VersionMismatchAfterReplace { .. } => "versionMismatchAfterReplace",
        ConnectError::InvalidVersion => "invalidVersion",
        ConnectError::Rpc(_) => "rpc",
        ConnectError::Protocol(_) => "protocol",
        ConnectError::Disconnected => "disconnected",
        ConnectError::Io(_) => "io",
        ConnectError::NotRunning => "notRunning",
        ConnectError::ReplaceNeeded { .. } => "replaceNeeded",
        ConnectError::CallerRefused => "callerRefused",
    }
}

/// The 18 kinds that stop a reconnect at once (C23).
fn hard_errors() -> Vec<ConnectError> {
    let io = || std::io::Error::other("x");
    vec![
        ConnectError::Home(io()),
        ConnectError::PipeOwnerRefused(OwnerCheckError::NotCurrentUser),
        ConnectError::PipeOwnerRefused(OwnerCheckError::Lookup(io())),
        ConnectError::DaemonBinaryMissing(PathBuf::from("x")),
        ConnectError::SpawnFailed(io()),
        ConnectError::ConnectTimedOut,
        ConnectError::TokenUnreadable(io()),
        ConnectError::HandshakeRejected,
        ConnectError::HandshakeTimedOut,
        ConnectError::NewerDaemonIncompatible {
            daemon: hello("99.0.0", 0),
        },
        ConnectError::OlderDaemonBusyIncompatible {
            daemon: hello("0.0.0-alpha", 3),
        },
        ConnectError::IncompatibleDaemon {
            daemon: hello("0.0.0", 0),
        },
        ConnectError::ReplaceTimedOut,
        ConnectError::VersionMismatchAfterReplace {
            daemon: hello("0.0.0-alpha", 0),
        },
        ConnectError::InvalidVersion,
        ConnectError::Rpc(ErrorObject {
            code: -32603,
            message: "x".to_owned(),
            data: None,
        }),
        ConnectError::Protocol("x"),
        ConnectError::ReplaceNeeded {
            daemon: hello("0.0.0-alpha", 0),
        },
        ConnectError::CallerRefused,
    ]
}

fn pipe_error() -> ConnectError {
    ConnectError::Io(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
}

const PLAIN: [fn() -> ConnectError; 2] = [pipe_error, || ConnectError::Disconnected];

fn state(r: &Rig) -> String {
    r.relay.status()["connection"]["state"]
        .as_str()
        .expect("state")
        .to_owned()
}

/// Drops the connection with these answers scripted for the next attempts, and waits for the first one to end.
async fn drop_with(d: &D, r: &Rig, clock: &TestClock, errors: Vec<ConnectError>) {
    let before = r.sink.states().len();
    lock(&r.connector.existing_errors).extend(errors);
    d.daemon.drop_all_connections();
    until("the drop is seen", || r.sink.states().len() > before).await;
    settled(r, clock).await;
}

async fn settled(r: &Rig, clock: &TestClock) {
    until("the attempt ended", || {
        state(r) != "reconnecting" || clock.sleeping()
    })
    .await;
}

/// Moves the clock in steps of 100 ms and lets the relay finish its attempt after each.
async fn pass(r: &Rig, clock: &TestClock, millis: u64) {
    for _ in 0..millis / 100 {
        clock.advance(Duration::from_millis(100));
        settled(r, clock).await;
    }
}

async fn clocked(d: &D) -> (Rig, TestClock) {
    let clock = TestClock::new();
    let r = rig_with(d.home(), Arc::new(clock.clone()), true);
    run(&r);
    connected(&r).await;
    until("the first states", || {
        r.sink.states().last().is_some_and(|s| s == "connected")
    })
    .await;
    (r, clock)
}

fn count(r: &Rig, call: &str) -> usize {
    r.connector.calls().iter().filter(|c| **c == call).count()
}

/// The states since `from`, once the last one is `last`.
async fn states_since(r: &Rig, from: usize, last: &str) -> Vec<String> {
    until(last, || {
        let s = r.sink.states();
        s.len() > from && s.last().is_some_and(|s| s == last)
    })
    .await;
    r.sink.states()[from..].to_vec()
}

/// T-P1.6-225 (S9, C23): after a pipe error or a pipe closed in the handshake the retrying goes on and reconnects, with no state between; a second drop has its own 10 s.
#[tokio::test]
async fn t225_plain_error_then_reconnects() {
    for (i, plain) in PLAIN.into_iter().enumerate() {
        let d = D::start(&format!("p16r225-{i}"));
        let (r, clock) = clocked(&d).await;
        let from = r.sink.states().len();
        drop_with(&d, &r, &clock, vec![plain(), plain()]).await;
        assert_eq!(
            state(&r),
            "reconnecting",
            "after the first {}",
            kind(&plain())
        );
        pass(&r, &clock, 300).await;
        assert_eq!(
            states_since(&r, from, "connected").await,
            ["reconnecting", "connected"]
        );
        assert_eq!(count(&r, "existing"), 3);
        clock.advance(Duration::from_secs(60));
        let from = r.sink.states().len();
        drop_with(&d, &r, &clock, (0..7).map(|_| plain()).collect()).await;
        pass(&r, &clock, 9_000).await;
        assert_eq!(state(&r), "reconnecting", "9 s after the second drop");
        pass(&r, &clock, 3_000).await;
        assert_eq!(
            states_since(&r, from, "connected").await,
            ["reconnecting", "connected"]
        );
        assert!(lock(&r.connector.existing_errors).is_empty());
        assert_eq!(count(&r, "start"), 1, "{:?}", r.connector.calls());
    }
}

/// Drops into errors that never end: reconnecting until 10 s, then died, no attempt after it, and `connect_or_start` only on Restart.
async fn dies(root: &str, errors: Vec<ConnectError>) {
    let d = D::start(root);
    let (r, clock) = clocked(&d).await;
    let from = r.sink.states().len();
    drop_with(&d, &r, &clock, errors).await;
    pass(&r, &clock, 9_900).await;
    assert_eq!(state(&r), "reconnecting", "at 9.9 s");
    pass(&r, &clock, 2_100).await;
    assert_eq!(
        states_since(&r, from, "died").await,
        ["reconnecting", "died"]
    );
    let tries = count(&r, "existing");
    assert!((4..=12).contains(&tries), "{tries} attempts");
    let waits: Vec<Duration> = lock(&clock.sleeps).iter().map(|(_, long)| *long).collect();
    assert!(waits.is_sorted(), "the back-off grows: {waits:?}");
    assert!(waits.iter().all(|w| *w <= Duration::from_secs(5)));
    pass(&r, &clock, 30_000).await;
    assert_eq!(count(&r, "existing"), tries, "retries stop once died");
    assert_eq!(state(&r), "died");
    assert_eq!(count(&r, "start"), 1, "nothing starts before Restart");
    assert!(
        !lock(&r.connector.existing_errors).is_empty(),
        "every attempt failed"
    );
    lock(&r.connector.existing_errors).clear();
    let _ = r.relay.restart();
    connected(&r).await;
    assert_eq!(count(&r, "start"), 2);
    assert_eq!(count(&r, "existing"), tries);
}

/// T-P1.6-226 (S10, C23, A6): a plain error that keeps coming ends in the died state, never in an error state.
#[tokio::test]
async fn t226_plain_error_past_the_grace_dies() {
    for (i, plain) in PLAIN.into_iter().enumerate() {
        let errors = (0..60).map(|_| plain()).collect();
        dies(&format!("p16r226-{i}"), errors).await;
    }
}

/// T-P1.6-227 (S9, S10, C23): the three plain errors in one row reconnect or end in died as each does alone.
#[tokio::test]
async fn t227_plain_errors_mixed() {
    let row = || {
        [
            pipe_error(),
            ConnectError::Disconnected,
            ConnectError::NotRunning,
            pipe_error(),
        ]
    };
    let d = D::start("p16r227-a");
    let (r, clock) = clocked(&d).await;
    let from = r.sink.states().len();
    drop_with(&d, &r, &clock, row().into()).await;
    pass(&r, &clock, 1_500).await;
    assert_eq!(
        states_since(&r, from, "connected").await,
        ["reconnecting", "connected"]
    );
    assert_eq!(count(&r, "existing"), 5);
    assert_eq!(count(&r, "start"), 1);
    dies("p16r227-b", (0..15).flat_map(|_| row()).collect()).await;
}

/// Drops into `before` and then each hard error in turn: that error's own state at once, and no attempt after it though the daemon would answer.
async fn stops_at_once(root: &str, before: fn() -> Vec<ConnectError>) {
    let d = D::start(root);
    let (r, clock) = clocked(&d).await;
    for (i, e) in hard_errors().into_iter().enumerate() {
        let want = kind(&e);
        let from = r.sink.states().len();
        let tries = count(&r, "existing");
        let mut errors = before();
        errors.push(e);
        let attempts = errors.len();
        drop_with(&d, &r, &clock, errors).await;
        pass(&r, &clock, 1_000).await;
        assert_eq!(state(&r), "error", "{want}");
        assert_eq!(
            r.relay.status()["connection"]["detail"]["error"],
            json!(want)
        );
        pass(&r, &clock, 30_000).await;
        assert_eq!(
            states_since(&r, from, "error").await,
            ["reconnecting", "error"],
            "{want}"
        );
        assert_eq!(count(&r, "existing"), tries + attempts, "{want}");
        assert_eq!(count(&r, "start"), i + 1, "{want}: start before Try again");
        let _ = r.relay.restart();
        until("connected again", || {
            r.sink.states().last().is_some_and(|s| s == "connected")
        })
        .await;
    }
}

/// T-P1.6-228 (S11, C23): a security, token, handshake or version error after plain ones still stops the retrying at once with its own state.
#[tokio::test]
async fn t228_hard_error_after_plain_ones() {
    stops_at_once("p16r228", || vec![pipe_error(), ConnectError::Disconnected]).await;
}

/// T-P1.6-229 (S11, C23): every error kind but the three plain ones stops at the first attempt with its own state.
#[tokio::test]
async fn t229_only_three_are_plain() {
    let kinds: std::collections::BTreeSet<_> = hard_errors().iter().map(kind).collect();
    assert_eq!(kinds.len(), 18, "{kinds:?}");
    stops_at_once("p16r229", Vec::new).await;
}

/// T-P1.6-230 (S11, C23): a plain error from `connect_or_start`, at the start or on Restart, keeps its own card and is not retried.
#[tokio::test]
async fn t230_plain_error_outside_a_reconnect() {
    for (i, plain) in PLAIN.into_iter().enumerate() {
        let want = kind(&plain());
        let d = D::start(&format!("p16r230-{i}"));
        let clock = TestClock::new();
        let r = rig_with(d.home(), Arc::new(clock.clone()), true);
        lock(&r.connector.start_errors).push_back(plain());
        run(&r);
        assert_eq!(states_since(&r, 0, "error").await.last().unwrap(), "error");
        pass(&r, &clock, 30_000).await;
        assert_eq!(r.connector.calls(), ["start"], "{want} at the start");
        let _ = r.relay.restart();
        connected(&r).await;
        drop_with(&d, &r, &clock, (0..60).map(|_| plain()).collect()).await;
        pass(&r, &clock, 12_000).await;
        let from = r.sink.states().len();
        assert_eq!(state(&r), "died");
        let tries = count(&r, "existing");
        lock(&r.connector.existing_errors).clear();
        lock(&r.connector.start_errors).push_back(plain());
        let _ = r.relay.restart();
        let states = states_since(&r, from, "error").await;
        assert!(!states.contains(&"reconnecting".to_owned()), "{states:?}");
        assert_eq!(
            r.relay.status()["connection"]["detail"]["error"],
            json!(want)
        );
        pass(&r, &clock, 30_000).await;
        assert_eq!(state(&r), "error");
        assert_eq!(count(&r, "start"), 3, "{want} on Restart");
        assert_eq!(count(&r, "existing"), tries, "{want} on Restart");
    }
}

/// T-P1.6-169 (S11, A2, A3): each `ConnectError` at start-up maps to the error state with its own kind and the details the card needs.
#[tokio::test]
async fn t169_error_kinds() {
    let rows: Vec<(ConnectError, &str)> = vec![
        (
            ConnectError::NewerDaemonIncompatible {
                daemon: hello("99.0.0", 0),
            },
            "newerDaemonIncompatible",
        ),
        (
            ConnectError::OlderDaemonBusyIncompatible {
                daemon: hello("0.0.0-alpha", 3),
            },
            "olderDaemonBusyIncompatible",
        ),
        (ConnectError::HandshakeRejected, "handshakeRejected"),
        (ConnectError::HandshakeTimedOut, "handshakeTimedOut"),
        (
            ConnectError::TokenUnreadable(std::io::Error::other("x")),
            "tokenUnreadable",
        ),
        (
            ConnectError::DaemonBinaryMissing(PathBuf::from("x")),
            "daemonBinaryMissing",
        ),
        (
            ConnectError::SpawnFailed(std::io::Error::other("x")),
            "spawnFailed",
        ),
        (ConnectError::ConnectTimedOut, "connectTimedOut"),
        (ConnectError::ReplaceTimedOut, "replaceTimedOut"),
        (
            ConnectError::VersionMismatchAfterReplace {
                daemon: hello("0.0.0-alpha", 0),
            },
            "versionMismatchAfterReplace",
        ),
        (ConnectError::InvalidVersion, "invalidVersion"),
    ];
    let mut kinds = Vec::new();
    for (e, want) in rows {
        let home = Root::new("p16r169");
        let r = rig(&home.path);
        lock(&r.connector.start_errors).push_back(e);
        run(&r);
        until("error", || {
            r.relay.status()["connection"]["state"] == "error"
        })
        .await;
        let detail = r.relay.status()["connection"]["detail"].clone();
        assert_eq!(detail["error"], json!(want), "{detail}");
        assert!(detail["message"].as_str().is_some_and(|m| !m.is_empty()));
        if want == "olderDaemonBusyIncompatible" {
            assert_eq!(detail["daemon"]["runningTasks"], json!(3));
        }
        let items = r.sink.items();
        assert!(
            items
                .iter()
                .any(|i| i["kind"] == "connection" && i["state"] == "error"),
            "{items:?}"
        );
        kinds.push(want);
    }
    let mut unique = kinds.clone();
    unique.dedup();
    assert_eq!(unique.len(), kinds.len());
}

/// T-P1.6-174 (N5, S5): after chat.unsubscribe answers, the window gets no chat.event for that chat, only state changes.
#[tokio::test]
async fn t174_unsubscribed_chat_is_quiet() {
    let d = D::start("p16r174");
    preseed(&d);
    let f = F0::new("p16r174");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let chat = create(&r, &f.repo).await;
    let mut other = d.client().await;
    let _ = r
        .relay
        .request("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await
        .expect("sub");
    let _ = r
        .relay
        .request("chat.unsubscribe", json!({ "chatId": chat }))
        .await
        .expect("unsub");
    let mark = r.sink.notes("chat.event").len();
    d.tt.push(say("x"));
    let res = other
        .call(
            "chat.send",
            json!({ "chatId": chat, "message": [{ "text": "hi", "origin": "typed" }] }),
        )
        .await;
    assert!(res.get("result").is_some(), "{res}");
    until("idle state", || {
        r.sink
            .notes("chat.stateChanged")
            .iter()
            .any(|s| s["chatId"] == chat && s["state"] == "idle")
    })
    .await;
    assert_eq!(
        r.sink.notes("chat.event").len(),
        mark,
        "no chat.event after the unsubscribe"
    );
}

/// T-P1.6-53 (A13, A3, I2, C3): withholding acks overflows the relay's queue; the chat's queued events are dropped and ended with `slowConsumer`; after acks and a re-subscribe every seq arrives once; state notifications arrive latest-only.
#[tokio::test]
async fn t53_relay_overflow() {
    let d = D::start("p16r53");
    preseed(&d);
    let f = F0::new("p16r53");
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    d.tt.push(say("x"));
    let _ = d.run(&mut c, &chat, "hi").await;
    d.wait_idle(&chat).await;
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    let path = home.path.join("chats").join(&chat).join("messages.jsonl");
    let lines: Vec<Value> = std::fs::read_to_string(&path)
        .expect("messages")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json"))
        .collect();
    let delta = lines
        .iter()
        .find(|l| l["type"] == "textDelta")
        .cloned()
        .expect("delta");
    let at = lines
        .iter()
        .position(|l| l["type"] == "textDelta")
        .expect("delta");
    let mut out: Vec<Value> = lines[..at].to_vec();
    for _ in 0..5_000 {
        out.push(delta.clone());
    }
    out.extend(lines[at + 1..].iter().cloned());
    let text: String = out
        .iter_mut()
        .enumerate()
        .map(|(i, l)| {
            l["seq"] = json!(i + 1);
            format!("{l}\n")
        })
        .collect();
    std::fs::write(&path, text).expect("write");
    let total = out.len() as u64;
    let d = D {
        daemon: daemon_on(&home.path, &tt, &keys),
        tt,
        keys,
        home,
        key,
    };
    let r = rig_with(
        d.home(),
        Arc::new(RealClock(tokio::time::Instant::now())),
        false,
    );
    run(&r);
    until("first batch", || !lock(&r.sink.batches).is_empty()).await;
    let first = lock(&r.sink.batches)[0]["batchId"].as_u64().expect("id");
    r.relay.ack(first);
    until("connected", || {
        r.sink.states().iter().any(|s| s == "connected")
            || r.relay.status()["connection"]["state"] == "connected"
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let pending = lock(&r.sink.batches)
        .last()
        .and_then(|b| b["batchId"].as_u64());
    let sub = r
        .relay
        .request("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await
        .expect("sub");
    assert_eq!(sub["lastSeq"], json!(total));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    *lock(&r.sink.auto_ack) = true;
    if let Some(id) = pending {
        r.relay.ack(id);
    }
    until("synthetic end", || {
        r.sink
            .notes("chat.subscriptionEnded")
            .iter()
            .any(|p| p["chatId"] == chat)
    })
    .await;
    let ends = r.sink.notes("chat.subscriptionEnded");
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0]["reason"], json!("slowConsumer"));
    let delivered = seqs(&r.sink, &chat);
    assert!((delivered.len() as u64) < total, "events were dropped");
    let last = delivered.iter().copied().max().unwrap_or(0);
    let mark = delivered.len();
    let _ = r
        .relay
        .request(
            "chat.subscribe",
            json!({ "chatId": chat, "afterSeq": last }),
        )
        .await
        .expect("resub");
    until("all seqs", || {
        seqs(&r.sink, &chat).iter().copied().max() == Some(total)
    })
    .await;
    let after: Vec<u64> = seqs(&r.sink, &chat)[mark..].to_vec();
    assert_eq!(
        after,
        (last + 1..=total).collect::<Vec<_>>(),
        "every later seq once"
    );
}

/// A fake daemon on a home's pipe answering hello with -32003 (other protocol) and recording each message per connection.
struct OldFake {
    log: Arc<Mutex<Vec<(usize, Value, std::time::Instant)>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for OldFake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn old_fake(home: &Path, running: u32) -> OldFake {
    let pipe = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
    std::fs::create_dir_all(home.join("daemon")).expect("dir");
    std::fs::write(home.join("daemon").join("token"), "fake-token").expect("token");
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&pipe)
        .expect("pipe");
    let task_log = Arc::clone(&log);
    let stop = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn(async move {
        let mut n = 0usize;
        loop {
            let ok = tokio::select! {
                r = server.connect() => r.is_ok(),
                () = stop.notified() => false,
            };
            if !ok {
                return;
            }
            let Ok(next) = ServerOptions::new().create(&pipe) else {
                return;
            };
            let conn = std::mem::replace(&mut server, next);
            n += 1;
            let id = n;
            let log = Arc::clone(&task_log);
            let stop = Arc::clone(&stop);
            tokio::spawn(async move {
                let (read, mut write) = tokio::io::split(conn);
                let mut lines = BufReader::new(read).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    lock(&log).push((id, msg.clone(), std::time::Instant::now()));
                    let rid = msg["id"].clone();
                    let (reply, quit) = match msg["method"].as_str() {
                        Some("daemon.hello") => (
                            json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32003, "message": "protocol version mismatch", "data": { "protocolVersion": 2, "daemonVersion": { "semver": "0.0.0-alpha", "buildId": "old" }, "runningTasks": running } } }),
                            false,
                        ),
                        Some("daemon.shutdown") => {
                            (json!({ "jsonrpc": "2.0", "id": rid, "result": {} }), true)
                        }
                        _ => (
                            json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32003, "message": "protocol version mismatch" } }),
                            false,
                        ),
                    };
                    let mut bytes = reply.to_string().into_bytes();
                    bytes.push(b'\n');
                    let _ = write.write_all(&bytes).await;
                    let _ = write.flush().await;
                    if quit {
                        stop.notify_one();
                        return;
                    }
                }
            });
        }
    });
    OldFake { log, task }
}

fn methods(log: &Mutex<Vec<(usize, Value, std::time::Instant)>>) -> Vec<String> {
    lock(log)
        .iter()
        .map(|(_, m, _)| {
            format!(
                "{} {}",
                m["method"].as_str().unwrap_or_default(),
                m["params"]["reason"].as_str().unwrap_or_default()
            )
            .trim_end()
            .to_owned()
        })
        .collect()
}

/// T-P1.6-89, 99, 104 (I9, S11, A6, C24, PQ2, I3, P1.1 C3, K4): an older busy daemon on another protocol gives K4's state with its count and nothing v3; Quit old daemon confirms natively with the count, sends `userQuit` on the -32003 connection within a second, then calls `connect_or_start`; outside K4 it is refused; the hello carries the app's build.
#[tokio::test]
async fn t89_t99_older_incompatible() {
    let home = Root::new("p16r89");
    let fake = old_fake(&home.path, 3);
    let r = rig(&home.path);
    run(&r);
    until("K4 state", || {
        r.relay.status()["connection"]["state"] == "error"
    })
    .await;
    let detail = r.relay.status()["connection"]["detail"].clone();
    assert_eq!(detail["error"], json!("olderDaemonBusyIncompatible"));
    assert_eq!(detail["daemon"]["runningTasks"], json!(3));
    let hello = lock(&fake.log)[0].1.clone();
    assert_eq!(
        hello["params"]["clientVersion"],
        json!(app_version()),
        "T-104"
    );
    assert!(
        methods(&fake.log).iter().all(|m| m == "daemon.hello"),
        "{:?}",
        methods(&fake.log)
    );
    lock(&r.dialogs.answers).push_back(false);
    let _ = r.relay.quit_old_daemon().await.expect("cancelled is ok");
    assert!(
        lock(&r.dialogs.asked)[0]
            .1
            .contains("Quitting stops 3 running answers"),
        "{:?}",
        lock(&r.dialogs.asked)
    );
    assert!(
        !methods(&fake.log)
            .iter()
            .any(|m| m.starts_with("daemon.shutdown"))
    );
    lock(&r.dialogs.answers).push_back(true);
    let starts_before = r
        .connector
        .calls()
        .iter()
        .filter(|c| **c == "start")
        .count();
    let _ = r.relay.quit_old_daemon().await;
    let log = lock(&fake.log).clone();
    let shut = log
        .iter()
        .find(|(_, m, _)| m["method"] == "daemon.shutdown")
        .expect("shutdown");
    assert_eq!(shut.1["params"]["reason"], json!("userQuit"));
    let hello_same = log
        .iter()
        .rfind(|(c, m, _)| *c == shut.0 && m["method"] == "daemon.hello")
        .expect("hello on that connection");
    assert!(shut.2.duration_since(hello_same.2) < Duration::from_secs(1));
    until("connect_or_start after the quit", || {
        r.connector
            .calls()
            .iter()
            .filter(|c| **c == "start")
            .count()
            > starts_before
    })
    .await;

    let d = D::start("p16r99b");
    let r2 = rig(d.home());
    run(&r2);
    connected(&r2).await;
    let e = r2
        .relay
        .quit_old_daemon()
        .await
        .expect_err("refused while connected");
    assert_eq!(e.data, Some(json!({ "relay": "unavailable" })));
    assert!(lock(&r2.dialogs.asked).is_empty(), "no dialog outside K4");
}

/// T-P1.6-89 (a) (I9, P1.1 C3): an idle older daemon on another protocol is replaced, and the app never calls a v3 method on it.
#[tokio::test]
async fn t89_idle_older_replaced() {
    let home = Root::new("p16r89a");
    let fake = old_fake(&home.path, 0);
    let r = rig(&home.path);
    run(&r);
    until("an outcome", || {
        r.relay.status()["connection"]["state"] == "error"
    })
    .await;
    let m = methods(&fake.log);
    assert!(m.contains(&"daemon.shutdown replace".to_owned()), "{m:?}");
    assert!(
        m.iter()
            .all(|x| x.starts_with("daemon.hello") || x.starts_with("daemon.shutdown")),
        "{m:?}"
    );
}

fn closes_with_app_lines() -> usize {
    String::from_utf8_lossy(&lock(&global_log()))
        .matches("will close with the app")
        .count()
}

fn first_connection_notice(sink: &Sink) -> Value {
    lock(&sink.batches)[0]["items"]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["kind"] == "connection").cloned())
        .map_or(Value::Null, |i| i["detail"]["notice"].clone())
}

/// T-P1.6-191 (F2, P1.1 K21, A8, C27): a start whose breakaway was refused logs one line and reports `daemonClosesWithApp`, kept across a reconnect and a re-attach, cleared by a fresh start; a normal start reports nothing.
#[tokio::test]
async fn t191_breakaway_refused_notice() {
    let control = D::start("p16r191c");
    let c = rig(control.home());
    lock(&c.connector.refused_breakaway).push_back(false);
    run(&c);
    connected(&c).await;
    assert_eq!(c.relay.status()["notices"], json!([]));
    assert_eq!(first_connection_notice(&c.sink), Value::Null);
    let before = closes_with_app_lines();
    let d = D::start("p16r191");
    let clock = TestClock::new();
    let r = rig_with(d.home(), Arc::new(clock.clone()), true);
    lock(&r.connector.refused_breakaway).extend([true, false]);
    run(&r);
    connected(&r).await;
    assert_eq!(r.relay.status()["notices"], json!(["daemonClosesWithApp"]));
    let connected_items: Vec<Value> = r
        .sink
        .items()
        .into_iter()
        .filter(|i| i["kind"] == "connection" && i["state"] == "connected")
        .collect();
    assert_eq!(
        connected_items
            .last()
            .map(|i| i["detail"]["notice"].clone()),
        Some(json!("daemonClosesWithApp"))
    );
    until("the log line", || closes_with_app_lines() > before).await;
    d.daemon.drop_all_connections();
    until("reconnected", || {
        r.sink.states().iter().filter(|x| *x == "connected").count() == 2
    })
    .await;
    assert_eq!(r.connector.calls(), ["start", "existing"]);
    assert_eq!(r.relay.status()["notices"], json!(["daemonClosesWithApp"]));
    let second = Sink::new(true);
    *lock(&second.relay) = Arc::downgrade(&r.relay);
    r.relay.attach(second.clone());
    until("first batch on the new sink", || {
        !lock(&second.batches).is_empty()
    })
    .await;
    assert_eq!(
        first_connection_notice(&second),
        json!("daemonClosesWithApp")
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        closes_with_app_lines(),
        before + 1,
        "one line, not one per reconnect"
    );
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    until("reconnecting", || {
        r.relay.status()["connection"]["state"] == "reconnecting"
    })
    .await;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(15)).await;
        clock.advance(Duration::from_millis(250));
        if r.relay.status()["connection"]["state"] == "died" {
            break;
        }
    }
    until("died", || r.relay.status()["connection"]["state"] == "died").await;
    let d = D {
        daemon: daemon_on(&home.path, &tt, &keys),
        tt,
        keys,
        home,
        key,
    };
    let _ = r.relay.restart();
    until("connected after Restart", || {
        r.relay.status()["connection"]["state"] == "connected"
            && r.connector
                .calls()
                .iter()
                .filter(|x| **x == "start")
                .count()
                == 2
    })
    .await;
    assert_eq!(
        r.relay.status()["notices"],
        json!([]),
        "a fresh start clears it"
    );
    assert_eq!(closes_with_app_lines(), before + 1);
    drop(d);
    drop(control);
}

/// T-P2.6-49, 61 (P2.6 L1, N2, A13): the eight P2.6 methods reach the daemon and come back as it answers; lookalike and other names stay refused.
#[tokio::test]
async fn t_p26_49_61_l1_methods() {
    let d = D::start("p26r49");
    let f = F0::new("p26r49");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    for m in [
        "daemon.shutdown",
        "provider.setKey",
        "chat.get",
        "rules.status",
        "chat.workspace",
        "chat.deleted",
        "Permission.answer",
        "permission.answer ",
        "rules.remove
",
        "Task.markDone",
        "task.markDone ",
    ] {
        let e = r.relay.request(m, json!({})).await.expect_err(m);
        assert_eq!(
            (e.code, e.message.as_str()),
            (-32601, "method not allowed"),
            "{m:?}"
        );
    }
    let chat = create(&r, &f.repo).await;
    let list = r
        .relay
        .request("chat.list", json!({}))
        .await
        .expect("chat.list");
    let project = list["chats"]
        .as_array()
        .and_then(|c| c.iter().find(|x| x["chatId"] == chat.as_str()))
        .map(|x| x["projectId"].clone())
        .expect("projectId");
    let ask = "0193a000-0000-7000-8000-000000000001";
    let mut raw = d.client().await;
    for (m, p) in [
        (
            "permission.answer",
            json!({ "chatId": chat, "askId": ask, "answer": "allowOnce" }),
        ),
        (
            "rules.remove",
            json!({ "projectId": project, "ruleId": "0193a000-0000-7000-8000-000000000002", "chatId": chat, "askId": ask }),
        ),
        (
            "rules.acknowledge",
            json!({ "projectId": project, "hash": "00" }),
        ),
        ("task.markDone", json!({ "chatId": chat })),
        ("task.close", json!({ "chatId": chat })),
        ("task.discard", json!({ "chatId": chat })),
        (
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        ),
        (
            "chat.setModel",
            json!({ "chatId": chat, "model": "nobody-1" }),
        ),
        (
            "chat.setThinkingLevel",
            json!({ "chatId": chat, "level": "nobody-1" }),
        ),
        (
            "models.set",
            json!({ "job": "endCheck", "model": "nobody-1" }),
        ),
        ("provider.removeKey", json!({ "provider": "claude" })),
    ] {
        let via = r.relay.request(m, p.clone()).await;
        let direct = raw.call(m, p.clone()).await;
        match via {
            Ok(v) => assert_eq!(v, direct["result"], "{m}"),
            Err(e) => {
                assert_ne!(e.code, -32601, "{m} is allowed");
                assert_eq!(json!(e.code), direct["error"]["code"], "{m}");
                assert_eq!(e.data, direct["error"].get("data").cloned(), "{m}");
            }
        }
    }
    let other = create(&r, &f.repo).await;
    let p = json!({ "chatId": other });
    let via = r.relay.request("chat.delete", p.clone()).await;
    assert!(via.is_ok(), "chat.delete reaches the daemon: {via:?}");
    let again = raw.call("chat.delete", p).await;
    assert!(again.get("error").is_some() || again.get("result").is_some());
}

/// T-O1-69 (O1 P7, P2.6 L1): the relay passes the three project config methods, and the daemon answers them as it does over its own pipe.
#[tokio::test]
async fn t_o1_69_project_config_methods() {
    let d = D::start("o1r69");
    let f = F0::new("o1r69");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let chat = create(&r, &f.repo).await;
    let project = d.meta(&chat)["projectId"].clone();
    let get = json!({ "projectId": project });
    let got = r
        .relay
        .request("projectConfig.get", get.clone())
        .await
        .expect("get");
    assert_eq!(got["status"]["exists"], false);
    let set = json!({ "projectId": project, "baseHash": null, "config": got["config"] });
    let written = r
        .relay
        .request("projectConfig.set", set)
        .await
        .expect("set");
    let ack = json!({ "projectId": project, "hash": written["hash"] });
    let ack = r
        .relay
        .request("projectConfig.acknowledge", ack)
        .await
        .expect("acknowledge");
    assert_eq!(ack, json!({}));
    let raw = d
        .client()
        .await
        .call("projectConfig.get", get.clone())
        .await;
    let relayed = r
        .relay
        .request("projectConfig.get", get)
        .await
        .expect("get");
    assert_eq!(relayed, raw["result"]);
    assert_eq!(relayed["status"]["hash"], written["hash"]);
    for m in ["daemon.shutdown", "provider.setKey", "projectConfig.status"] {
        let e = r.relay.request(m, json!({})).await.expect_err(m);
        assert_eq!(e.code, -32601, "{m}");
    }
}

/// T-O7-71 (O7 P6, P2.6 L1): the relay passes `onboarding.start` to the daemon, which answers it as over its own pipe; a method off the list is still refused.
#[tokio::test]
async fn t_o7_71_onboarding_start() {
    let d = D::start("o7r71");
    let f = F0::new("o7r71");
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["commit", "-q", "-m", "c1"],
    ] {
        fixture::git(&f.repo, args);
    }
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let missing = f.repo.join("missing").display().to_string();
    let e = r
        .relay
        .request("onboarding.start", json!({ "folder": missing }))
        .await
        .expect_err("an unknown folder");
    let raw = d
        .client()
        .await
        .call("onboarding.start", json!({ "folder": missing }))
        .await;
    assert_eq!(e.code, -32602, "{e:?}");
    assert_eq!(raw["error"]["code"], -32602, "{raw}");
    assert_eq!(
        e.data.as_ref().and_then(|v| v.get("reason")),
        raw["error"]["data"].get("reason")
    );
    let started = r
        .relay
        .request(
            "onboarding.start",
            json!({ "folder": f.repo.display().to_string() }),
        )
        .await
        .expect("onboarding.start");
    let chat = started["chatId"].as_str().expect("chatId");
    assert_eq!(d.meta(chat)["kind"], "onboarding");
    assert_eq!(d.meta(chat)["projectId"], started["projectId"]);
    for m in ["daemon.shutdown", "projectConfig.status"] {
        let e = r.relay.request(m, json!({})).await.expect_err(m);
        assert_eq!(e.code, -32601, "{m}");
    }
}

type Heard = Arc<Mutex<Vec<(usize, String)>>>;

/// A daemon of this protocol that writes each method down with its connection, refuses all but hello, and drops the connection when told to.
fn fresh_fake(
    home: &Path,
    drops: Arc<tokio::sync::Notify>,
) -> (Heard, tokio::task::JoinHandle<()>) {
    let pipe = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
    std::fs::create_dir_all(home.join("daemon")).expect("dir");
    std::fs::write(home.join("daemon").join("token"), "fake-token").expect("token");
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&pipe)
        .expect("pipe");
    let seen = Arc::clone(&log);
    let task = tokio::spawn(async move {
        for n in 1.. {
            server.connect().await.expect("a client");
            let next = ServerOptions::new().create(&pipe).expect("pipe");
            let conn = std::mem::replace(&mut server, next);
            let (read, mut write) = tokio::io::split(conn);
            let mut lines = BufReader::new(read).lines();
            loop {
                let line = tokio::select! {
                    line = lines.next_line() => line,
                    () = drops.notified() => break,
                };
                let Ok(Some(line)) = line else { break };
                let msg: Value = serde_json::from_str(&line).expect("a message");
                let method = msg["method"].as_str().unwrap_or_default().to_owned();
                let mut reply = json!({ "jsonrpc": "2.0", "id": msg["id"] });
                if method == "daemon.hello" {
                    reply["result"] = json!({ "protocolVersion": svapna_protocol::PROTOCOL_VERSION, "daemonVersion": app_version(), "runningTasks": 0 });
                } else {
                    reply["error"] = json!({ "code": -32601, "message": "method not found" });
                }
                lock(&seen).push((n, method));
                let _ = write.write_all(format!("{reply}\n").as_bytes()).await;
            }
        }
    });
    (log, task)
}

/// D6 S8: the relay itself says that a window is open, once on each connection, and a refusal changes nothing.
#[tokio::test]
async fn d6_s8_each_connection_says_that_a_window_is_open() {
    assert!(!svapna_app_lib::relay::ALLOWED_METHODS.contains(&"window.open"));
    let home = Root::new("d6s8");
    let drops = Arc::new(tokio::sync::Notify::new());
    let (log, task) = fresh_fake(&home.path, Arc::clone(&drops));
    let r = rig(&home.path);
    run(&r);
    let opened = |n: usize| {
        let log = lock(&log);
        let on = log.iter().filter(|(at, _)| *at == n);
        let methods: Vec<&str> = on.map(|(_, method)| method.as_str()).collect();
        assert!(methods.first().is_none_or(|first| *first == "daemon.hello"));
        methods.iter().filter(|m| **m == "window.open").count()
    };
    for n in 1..=3 {
        until("the window", || opened(n) == 1).await;
        connected(&r).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(opened(n), 1, "connection {n}");
        assert_eq!(r.relay.status()["connection"]["state"], "connected");
        drops.notify_one();
    }
    task.abort();
}

/// T-P2.6-50, 61, T-O9-02 (P2.6 L1, N2, O9 L3): the window's allow-list and the relay's hold the same methods.
#[test]
fn t_p26_50_lists_agree() {
    let ts = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("src")
            .join("relay")
            .join("types.ts"),
    )
    .expect("types.ts");
    let start = ts.find("ALLOWED_METHODS = [").expect("window list");
    let end = start + ts[start..].find("] as const").expect("list end");
    let window: Vec<&str> = ts[start..end].split('"').skip(1).step_by(2).collect();
    let relay = svapna_app_lib::relay::ALLOWED_METHODS;
    assert_ne!(window, [""; 0]);
    for m in &window {
        assert!(relay.contains(m), "{m}");
    }
    let rust_only = relay.iter().filter(|m| !window.contains(m));
    let mut rust_only: Vec<&str> = rust_only.copied().collect();
    rust_only.sort_unstable();
    assert_eq!(rust_only, [""; 0], "only the relay lets these through");
    assert_eq!(
        window.len(),
        113,
        "P2.6 L1's 21, P2.8 A2's task.bringBack, the catch-up's chat.moveBranch, A3's autoNotice.acknowledge and permission.scriptText, O1 P7's three, O3 P8's gate.answer, O6 P8's review.answer and review.diff, O7 P6's onboarding.start, O9 RW4's rules.list and rules.add, M4 WT5's 28 memory methods, V2.5 D10b's 26 for the dream screens, V2.6 MCP1's seven and MCP5's two for the tool servers, pol6 RN6's chat.rename, B2 CB1's four, and Claude C3 and C4's provider.removeKey, chat.setModel and models.set, b4's two, b7's plan.accept, b5's chat.setThinkingLevel, and b8's four for pictures"
    );
    for m in [
        "permission.answer",
        "rules.list",
        "rules.add",
        "rules.remove",
        "chat.delete",
        "chat.setMode",
        "chat.rename",
        "chat.find",
        "chat.search",
        "chat.stopSearch",
        "chat.files",
        "chat.setModel",
        "chat.setThinkingLevel",
        "models.set",
        "provider.removeKey",
        "chat.moveBranch",
        "rules.acknowledge",
        "task.markDone",
        "task.close",
        "task.discard",
        "projectConfig.get",
        "projectConfig.set",
        "projectConfig.acknowledge",
        "gate.answer",
        "plan.accept",
        "onboarding.start",
        "review.answer",
        "review.diff",
    ] {
        assert!(relay.contains(&m), "{m}");
    }
}

/// T-P2.6-52 (P2.6 L4, A13): while disconnected both card methods answer -32603 at once and nothing is held to send after the connection comes back.
#[tokio::test]
async fn t_p26_52_nothing_held_while_disconnected() {
    let d = D::start("p26r52");
    let f = F0::new("p26r52");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let chat = create(&r, &f.repo).await;
    let down = rig(d.home());
    for m in ["permission.answer", "rules.remove"] {
        let e = down
            .relay
            .request(m, json!({ "chatId": chat, "askId": "x", "answer": "allowOnce", "projectId": "p", "ruleId": "r" }))
            .await
            .expect_err(m);
        assert_eq!(
            (e.code, e.data),
            (-32603, Some(json!({ "relay": "disconnected" }))),
            "{m}"
        );
    }
    run(&down);
    connected(&down).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        d.messages(&chat).iter().all(|m| {
            let t = m["event"]["type"]
                .as_str()
                .or_else(|| m["type"].as_str())
                .unwrap_or("");
            !t.starts_with("permission")
        }),
        "nothing reached the daemon after the reconnect"
    );
}

/// T-M4-22 (M4 WT5, P2.6 L1): the relay passes memory's 28 methods and answers as the daemon does; the push itself and a misspelt one are refused.
#[tokio::test]
async fn t_m4_22_memory_methods() {
    let d = D::start("m4r22");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let mut raw = d.client().await;
    let user = json!({ "scope": { "kind": "user" } });
    let node = json!({ "scope": { "kind": "user" }, "id": "q1w2e3r4" });
    let mut version = node.clone();
    version["commit"] = json!("ab".repeat(32));
    let live = json!({ "kind": "absent" });
    let base = loop {
        let status = raw.call("memory.getStatus", json!({})).await;
        if status["result"]["state"] != "starting" {
            break status["result"]["commit"].clone();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(base.is_string(), "memory started");
    let draft = json!({
        "title": "Small commits", "kind": "userPreference", "summary": "s", "openWhen": "w", "links": [],
        "codeRefs": [], "pinned": false, "body": "",
    });
    let with = |params: &Value, more: &Value| {
        let mut params = params.clone();
        for (key, value) in more.as_object().expect("an object") {
            params[key] = value.clone();
        }
        params
    };
    let mut item = node.clone();
    item["links"] = json!([]);
    let relink = json!({ "base": base, "changes": [item] });
    let group = json!({
        "base": base, "scope": { "kind": "user" }, "from": "root", "title": "t", "summary": "s", "openWhen": "w",
        "entries": ["q1w2e3r4"],
    });
    let create = with(
        &user,
        &json!({ "base": base, "parent": "root", "draft": draft }),
    );
    for (m, p, answers) in [
        ("getStatus", json!({}), true),
        ("scopes", json!({}), true),
        ("graph", user.clone(), true),
        ("node", node.clone(), false),
        ("history", node.clone(), false),
        ("version", version, false),
        ("deleted", user.clone(), true),
        ("counts", user, true),
        ("outsideChange", json!({}), false),
        ("outsideFile", json!({ "live": live, "path": "x" }), false),
        (
            "checkOutside",
            json!({ "live": live, "checkId": "c" }),
            false,
        ),
        (
            "edit",
            with(&node, &json!({ "base": base, "draft": draft })),
            false,
        ),
        (
            "pin",
            with(&node, &json!({ "base": base, "pinned": true })),
            false,
        ),
        ("relink", relink, false),
        ("group", group, false),
        ("deletePreview", node.clone(), false),
        ("delete", with(&node, &json!({ "base": base })), false),
        ("restorePreview", node.clone(), false),
        (
            "restore",
            with(
                &node,
                &json!({ "base": base, "from": base, "draft": draft }),
            ),
            false,
        ),
        ("acknowledge", json!({ "live": live }), false),
        ("revert", json!({ "live": live }), false),
        ("startFresh", json!({ "seen": { "state": "ok" } }), false),
        ("recheck", json!({}), true),
        ("cancelCheck", json!({ "checkId": "c" }), true),
        ("create", create.clone(), true),
    ] {
        let m = format!("memory.{m}");
        let via = r.relay.request(&m, p.clone()).await;
        if m == "memory.create" {
            let made = via.expect("a new memory");
            let node = json!({ "scope": { "kind": "user" }, "id": made["id"] });
            let read = raw.call("memory.node", node).await;
            assert_eq!(read["result"]["commit"], made["commit"], "{read}");
            assert_eq!(read["result"]["node"]["title"], "Small commits", "{read}");
            continue;
        }
        let direct = raw.call(&m, p).await;
        assert_eq!(via.is_ok(), answers, "{m}: {direct}");
        match via {
            Ok(v) => assert_eq!(v, direct["result"], "{m}"),
            Err(e) => {
                assert_eq!(
                    (e.code, e.message.as_str()),
                    (-32011, "Memory refused"),
                    "{m}"
                );
                assert_eq!(e.data, direct["error"].get("data").cloned(), "{m}");
            }
        }
    }
    for m in ["status", "gc", "write", "Graph", "graph ", ""] {
        let m = format!("memory.{m}");
        let e = r.relay.request(&m, json!({})).await.expect_err(&m);
        assert_eq!(
            (e.code, e.message.as_str()),
            (-32601, "method not allowed"),
            "{m:?}"
        );
    }
    let unknown = json!({ "projectId": "d6e7f8a9-3b4c-4d5e-9f0a-1b2c3d4e5f6a", "checkId": "c" });
    for m in ["memory.checkCodeRefs", "memory.head"] {
        let e = r.relay.request(m, unknown.clone()).await.expect_err(m);
        assert_eq!(e.code, -32602, "{m}");
        assert_eq!(e.data, Some(json!({ "reason": "unknownProject" })), "{m}");
    }
    let m = "memory.chatNotices";
    let f = F0::new("m4r22");
    let chat = self::create(&r, &f.repo).await;
    let answer = r.relay.request(m, json!({ "chatId": chat })).await;
    assert_eq!(answer.expect(m), json!({ "notices": [], "more": 0 }));
    let nobody = json!({ "chatId": "d6e7f8a9-3b4c-4d5e-9f0a-1b2c3d4e5f6a" });
    let e = r.relay.request(m, nobody).await.expect_err(m);
    assert_eq!(e.code, -32602, "{m}");
    assert_eq!(e.data, Some(json!({ "reason": "unknownChat" })), "{m}");
    let listed = svapna_app_lib::relay::ALLOWED_METHODS;
    let memory = listed.iter().filter(|m| m.starts_with("memory."));
    assert_eq!(memory.count(), 28);
}

/// T-M4-23 (M4 SV2, M4-A6): while a memory method is held, the relay and the daemon answer everything else.
#[tokio::test(flavor = "multi_thread")]
async fn t_m4_23_a_held_method_holds_up_nothing() {
    let home = Root::new("m4r23-home");
    let free = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let hold = Arc::clone(&free);
    let (called, on_call) = std::sync::mpsc::channel();
    let seams = MemorySeams {
        on_step: Some(Arc::new(move |step| {
            if matches!(step, MemoryStep::Called("memory.graph")) {
                let _ = called.send(());
                let mut open = lock(&hold.0);
                while !*open {
                    open = hold.1.wait(open).unwrap_or_else(PoisonError::into_inner);
                }
            }
        })),
        ..MemorySeams::default()
    };
    let parts = TestParts {
        keys: Arc::new(MemoryKeyStore::new()),
        transport: Arc::new(support::Tt::default()),
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(NoJitter),
        options: svapna_daemon_lib::provider::GeminiOptions::default(),
        resume_gate: None,
        tool_hook: None,
    };
    let gates = svapna_agent::gate::GateSeams::default();
    let daemon =
        TestDaemon::start_with_memory(&home.path, parts, TestOptions::default(), gates, seams)
            .expect("start");
    let r = rig(&home.path);
    run(&r);
    connected(&r).await;
    let relay = Arc::clone(&r.relay);
    let user = json!({ "scope": { "kind": "user" } });
    let graph = tokio::spawn(async move { relay.request("memory.graph", user).await });
    tokio::task::spawn_blocking(move || on_call.recv_timeout(Duration::from_secs(15)))
        .await
        .expect("join")
        .expect("the graph is held");
    for (m, p) in [
        ("chat.list", json!({})),
        ("memory.scopes", json!({})),
        ("memory.getStatus", json!({})),
        ("provider.hasKey", json!({ "provider": "gemini" })),
    ] {
        let got = tokio::time::timeout(Duration::from_secs(15), r.relay.request(m, p)).await;
        got.expect(m).expect(m);
    }
    assert!(!graph.is_finished(), "still held");
    *lock(&free.0) = true;
    free.1.notify_all();
    let graph = graph.await.expect("join").expect("graph");
    assert_eq!(graph["items"], json!([]));
    drop(daemon);
}

/// T-M4-39 (M4 WT5, A3): a window that isn't reading has one `memory.status` waiting, the newest; a new window gets the latest at once, and none when there has been none.
#[tokio::test]
async fn t_m4_39_the_latest_memory_status() {
    let d = D::start("m4r39");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    until("memory", || {
        let told = r.sink.notes("memory.status");
        told.last().is_some_and(|status| status["state"] == "ok")
    })
    .await;
    let mut raw = d.client().await;
    let ok = raw.call("memory.getStatus", json!({})).await["result"].clone();
    assert_eq!(ok["state"], "ok");
    until("ok", || r.sink.notes("memory.status").last() == Some(&ok)).await;
    *lock(&r.sink.auto_ack) = false;
    let _ = r.relay.request("memory.getStatus", json!({})).await;
    let before = lock(&r.sink.batches).len();
    let live = d
        .home()
        .join("memory.git")
        .join("refs")
        .join("heads")
        .join("live");
    let good = std::fs::read(&live).expect("live");
    for _ in 0..25 {
        std::fs::remove_file(&live).expect("remove");
        let held = raw.call("memory.getStatus", json!({})).await;
        assert_eq!(held["result"]["state"], "held", "{held}");
        std::fs::write(&live, &good).expect("restore");
        let back = raw.call("memory.getStatus", json!({})).await;
        assert_eq!(back["result"], ok);
    }
    std::fs::remove_file(&live).expect("remove");
    let held = raw.call("memory.getStatus", json!({})).await["result"].clone();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let sent = lock(&r.sink.batches).len();
    assert!(
        (before..=before + 1).contains(&sent),
        "one batch waits for its answer"
    );
    let last = lock(&r.sink.batches)[sent - 1]["batchId"]
        .as_u64()
        .expect("id");
    *lock(&r.sink.auto_ack) = true;
    r.relay.ack(last);
    until("the newest", || {
        r.sink.notes("memory.status").last() == Some(&held)
    })
    .await;
    let released: Vec<Value> = lock(&r.sink.batches)[sent..]
        .iter()
        .flat_map(|b| b["items"].as_array().cloned().unwrap_or_default())
        .filter(|i| i["method"] == "memory.status")
        .collect();
    assert_eq!(released.len(), 1, "{released:#?}");
    let second = Sink::new(true);
    *lock(&second.relay) = Arc::downgrade(&r.relay);
    r.relay.attach(second.clone());
    until("a first batch", || !lock(&second.batches).is_empty()).await;
    let first = lock(&second.batches)[0]["items"].clone();
    let statuses: Vec<&Value> = first
        .as_array()
        .expect("items")
        .iter()
        .filter(|i| i["method"] == "memory.status")
        .collect();
    assert_eq!(statuses.len(), 1, "{first}");
    assert_eq!(statuses[0]["params"], held);
    let never = rig(d.home());
    until("a first batch", || !lock(&never.sink.batches).is_empty()).await;
    assert_eq!(never.sink.notes("memory.status"), Vec::<Value>::new());
}

/// What the window hears about drags and drops, in order.
fn drops(sink: &Sink) -> Vec<Value> {
    let about = |i: &Value| i["kind"] == "folderDrag" || i["kind"] == "folderDropped";
    sink.items().into_iter().filter(about).collect()
}

fn dropped(path: Option<&str>, slow: bool) -> Value {
    json!({ "kind": "folderDropped", "path": path, "slow": slow })
}

fn over(over: bool) -> Value {
    json!({ "kind": "folderDrag", "over": over })
}

/// T-B1-32 (B1 DR5, DR1): one folder passes the check, its path as Windows gave it.
#[test]
fn t_b1_32_one_folder_passes() {
    let mut root = Root::new("b1r32");
    let deep = vec!["d".repeat(60); 6].join("\\");
    let mut paths: Vec<PathBuf> = [
        "plain",
        "with space",
        "é \u{1F600}",
        "a&b 'c' %41 #1",
        "notes.txt",
        &deep,
    ]
    .iter()
    .map(|name| root.dir(name))
    .collect();
    assert!(paths[5].as_os_str().len() > 260);
    let target = paths[0].display().to_string();
    paths.push(root.junction("link", &target));
    let drive = paths[0].ancestors().last().expect("a drive");
    paths.push(drive.to_path_buf());
    for path in paths {
        let text = path.to_str().expect("text").to_owned();
        assert_eq!(dropped_folder(&[path]), Some(text));
    }
    // A share counts as the dialog counts it: when it can be opened. A PC without the share has nothing to compare.
    let share = PathBuf::from(r"\\localhost\C$\Windows");
    assert_eq!(
        dropped_folder(std::slice::from_ref(&share)).is_some(),
        share.is_dir()
    );
}

/// T-B1-33 (B1 DR2, DR5, N2): anything but one folder gives no path.
#[test]
fn t_b1_33_everything_else_gives_no_path() {
    use std::os::windows::ffi::OsStringExt as _;
    let mut root = Root::new("b1r33");
    let folder = root.dir("one");
    let other = root.dir("two");
    let file = root.write("file.txt", "x");
    let gone = root.dir("gone");
    let target = gone.display().to_string();
    let dangling = root.junction("dangling", &target);
    std::fs::remove_dir(&gone).expect("remove");
    let mut broken: Vec<u16> = r"C:\b".encode_utf16().collect();
    broken.push(0xD800);
    let text = folder.to_str().expect("text");
    let mut rows: Vec<(&str, Vec<PathBuf>)> = vec![
        ("nothing", vec![]),
        ("a file", vec![file.clone()]),
        ("no ending", vec![root.write("file", "x")]),
        ("a zip file", vec![root.write("a.zip", "PK")]),
        ("a shortcut", vec![root.write("one.lnk", "L")]),
        ("two folders", vec![folder.clone(), other]),
        ("a folder and a file", vec![folder.clone(), file.clone()]),
        ("a file and a folder", vec![file, folder.clone()]),
        ("the same twice", vec![folder.clone(), folder.clone()]),
        ("a thousand", vec![folder.clone(); 1000]),
        ("deleted", vec![gone]),
        ("a link to nothing", vec![dangling]),
        (
            "not text",
            vec![PathBuf::from(std::ffi::OsString::from_wide(&broken))],
        ),
        ("empty", vec![PathBuf::new()]),
        ("relative", vec![PathBuf::from("src")]),
        ("a drive's own folder", vec![PathBuf::from("C:")]),
        ("no drive", vec![PathBuf::from(r"\Windows")]),
    ];
    for start in [r"\\.\", r"\\?\", "//./", "//?/", r"\/.\", r"/\?/"] {
        rows.push((start, vec![PathBuf::from(format!("{start}{text}"))]));
    }
    for (what, paths) in rows {
        assert_eq!(dropped_folder(&paths), None, "{what}");
    }
}

/// T-B1-34 (B1 DR3, DR5): the drag is told as it is, with no path; a drop's folder or nothing follows, and what waits is told once, the newest.
#[tokio::test]
async fn t_b1_34_the_drags_events() {
    let root = Root::new("b1r34");
    let r = rig(&root.path);
    r.relay.folder_drag(true);
    until("over", || drops(&r.sink) == [over(true)]).await;
    r.relay.folder_drag(false);
    until("left", || drops(&r.sink).len() == 2).await;
    r.relay
        .folder_dropped(|| Found::Folder(r"C:\work".to_owned()))
        .await;
    until("a folder", || drops(&r.sink).len() == 3).await;
    r.relay.folder_dropped(|| Found::Other).await;
    until("no folder", || drops(&r.sink).len() == 4).await;
    let told = [
        over(true),
        over(false),
        dropped(Some(r"C:\work"), false),
        dropped(None, false),
    ];
    assert_eq!(drops(&r.sink), told);

    let held = rig_with(&root.path, Arc::new(TestClock::new()), false);
    until("a first batch", || !lock(&held.sink.batches).is_empty()).await;
    for on in [true, false, true, false] {
        held.relay.folder_drag(on);
    }
    held.relay.folder_dropped(|| Found::Other).await;
    held.relay
        .folder_dropped(|| Found::Folder("C:\\b".to_owned()))
        .await;
    assert_eq!(drops(&held.sink), Vec::<Value>::new());
    let first = lock(&held.sink.batches)[0]["batchId"].as_u64().expect("id");
    held.relay.ack(first);
    assert_eq!(
        drops(&held.sink),
        [over(false), dropped(Some("C:\\b"), false)]
    );
}

fn asked(sink: &Sink) -> Vec<Value> {
    let about = |i: &Value| i["kind"] == "closeHeld";
    sink.items().into_iter().filter(about).collect()
}

/// T-B4-78 (B4 NT4): the page is told once that the window was asked to close, also when it reads late.
#[tokio::test]
async fn t_b4_78_the_page_hears_of_a_held_close() {
    let item = json!({ "kind": "closeHeld" });
    let root = Root::new("b4r78");
    let r = rig(&root.path);
    r.relay.close_held();
    until("asked", || asked(&r.sink).len() == 1).await;
    r.relay.folder_drag(true);
    until("the next batch", || !drops(&r.sink).is_empty()).await;
    assert_eq!(asked(&r.sink), std::slice::from_ref(&item), "said once");
    r.relay.close_held();
    until("asked again", || asked(&r.sink).len() == 2).await;

    let late = rig_with(&root.path, Arc::new(TestClock::new()), false);
    until("a first batch", || !lock(&late.sink.batches).is_empty()).await;
    late.relay.close_held();
    late.relay.close_held();
    assert_eq!(asked(&late.sink), Vec::<Value>::new());
    let first = lock(&late.sink.batches)[0]["batchId"].as_u64().expect("id");
    late.relay.ack(first);
    assert_eq!(asked(&late.sink), [item]);
}

/// T-B1-45 (B1 DR2, DR5): a folder has 3 seconds to answer; the drag is told meanwhile, and an answer that comes later says nothing.
#[tokio::test]
async fn t_b1_45_a_folder_that_does_not_answer() {
    let root = Root::new("b1r45");
    let clock = TestClock::new();
    let r = rig_with(&root.path, Arc::new(clock.clone()), true);
    let (answer, wait) = std::sync::mpsc::channel::<()>();
    let relay = Arc::clone(&r.relay);
    let check = tokio::spawn(async move {
        let late = move || {
            let _ = wait.recv();
            Found::Folder(r"\\silent\share".to_owned())
        };
        relay.folder_dropped(late).await;
    });
    until("the check runs", || clock.sleeping()).await;
    r.relay.folder_drag(true);
    r.relay.folder_drag(false);
    until("the drag", || drops(&r.sink).last() == Some(&over(false))).await;
    clock.advance(Duration::from_millis(2_999));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!check.is_finished(), "not before 3 seconds");
    clock.advance(Duration::from_millis(1));
    check.await.expect("the check ends");
    until("slow", || {
        drops(&r.sink).last() == Some(&dropped(None, true))
    })
    .await;
    let before = drops(&r.sink).len();
    answer.send(()).expect("the check still waits");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(drops(&r.sink).len(), before, "a late answer says nothing");
}

/// T-B1-46 (B1 DR5): only the latest drop counts, whether the earlier check answers later or never.
#[tokio::test]
async fn t_b1_46_only_the_latest_drop_counts() {
    for never in [false, true] {
        let root = Root::new("b1r46");
        let clock = TestClock::new();
        let r = rig_with(&root.path, Arc::new(clock.clone()), true);
        let (answer, wait) = std::sync::mpsc::channel::<()>();
        let relay = Arc::clone(&r.relay);
        let first = tokio::spawn(async move {
            let late = move || {
                let _ = wait.recv();
                Found::Folder(r"C:\first".to_owned())
            };
            relay.folder_dropped(late).await;
        });
        until("the first check runs", || clock.sleeping()).await;
        r.relay
            .folder_dropped(|| Found::Folder(r"C:\second".to_owned()))
            .await;
        let second = [dropped(Some(r"C:\second"), false)];
        until("the second", || drops(&r.sink) == second).await;
        if never {
            clock.advance(Duration::from_secs(3));
            first.await.expect("the first check ends");
            let _ = answer.send(());
        } else {
            answer.send(()).expect("the first check still waits");
            first.await.expect("the first check ends");
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(drops(&r.sink), second, "never: {never}");
    }
}

/// T-B2-79 (R1): the four methods reach the daemon under their exact names; names that only look like them are refused by the relay.
#[tokio::test]
async fn t_b2_79_only_the_exact_names() {
    let d = D::start("b2r79");
    let f = F0::new("b2r79");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    let chat = create(&r, &f.repo).await;
    for (method, params) in [
        ("chat.find", json!({ "chatId": chat, "query": "a" })),
        ("chat.search", json!({ "query": "a" })),
        ("chat.stopSearch", json!({})),
        ("chat.files", json!({ "chatId": chat, "query": "" })),
    ] {
        let answer = r.relay.request(method, params.clone()).await;
        assert!(answer.is_ok(), "{method}: {answer:?}");
        let (first, rest) = method.rsplit_once('.').expect("two parts");
        let capital = format!("{first}.{}{}", rest[..1].to_uppercase(), &rest[1..]);
        for near in [capital, format!("{method} "), format!("{method}.x")] {
            let refused = r.relay.request(&near, params.clone()).await;
            assert_eq!(refused.expect_err("refused").code, -32601, "{near}");
        }
    }
}

/// T-PC-02 (b8 IN3, B1 DR2, DR5): files alone are pictures to look at, one folder is a folder, and everything else is nothing, a device path unread.
#[test]
fn t_pc_02_what_a_drop_is() {
    let root = Root::new("b8r02");
    let folder = root.path.join("folder");
    std::fs::create_dir(&folder).expect("a folder");
    let file = |name: &str| {
        let path = root.path.join(name);
        std::fs::write(&path, "x").expect("a file");
        path
    };
    let (one, two, three) = (file("one.png"), file("two.jpg"), file("three"));
    let all = vec![one.clone(), two, three];
    assert_eq!(
        what_dropped(vec![one.clone()]),
        Found::Files(vec![one.clone()])
    );
    assert_eq!(what_dropped(all.clone()), Found::Files(all.clone()));
    let text = folder.display().to_string();
    assert_eq!(what_dropped(vec![folder.clone()]), Found::Folder(text));
    let device = |start: &str| PathBuf::from(format!("{start}{}", one.display()));
    let mut rows = vec![
        ("a folder and a picture", vec![folder.clone(), one.clone()]),
        ("a picture and a folder", vec![one.clone(), folder.clone()]),
        ("two folders", vec![folder.clone(), folder]),
        ("nothing", vec![]),
        ("deleted", vec![root.path.join("gone.png")]),
        (
            "one of two is deleted",
            vec![one.clone(), root.path.join("gone.png")],
        ),
        ("relative", vec![PathBuf::from("one.png")]),
    ];
    for start in [r"\\?\", r"\\.\", "//?/"] {
        rows.push((start, vec![device(start)]));
        rows.push((start, vec![one.clone(), device(start)]));
    }
    for (what, paths) in rows {
        assert_eq!(what_dropped(paths), Found::Other, "{what}");
    }
}

fn small_png(seed: u64) -> Vec<u8> {
    let noise = make::Dice::new(seed).bytes(8 * 8 * 3);
    let at = |x: u32, y: u32| {
        let from = usize::try_from((y * 8 + x) * 3).expect("a place");
        [noise[from], noise[from + 1], noise[from + 2], 255]
    };
    make::Png::of((8, 8), (2, 8), at).file()
}

/// What the window is told of pictures: a token and how many, with no path and no bytes.
async fn told_of(r: &Rig, count: usize) -> u64 {
    let about = |i: &Value| i["kind"] == "picturesDropped";
    let sets = || -> Vec<Value> { r.sink.items().into_iter().filter(about).collect() };
    until("the pictures", || !sets().is_empty()).await;
    let set = sets().pop().expect("a set");
    let token = set["set"]["token"].as_u64().expect("a token");
    let whole = json!({ "kind": "picturesDropped", "set": { "token": token, "count": count } });
    assert_eq!(set, whole);
    token
}

fn why(answer: Result<Value, svapna_app_lib::relay::RelayError>) -> Value {
    let error = answer.expect_err("refused");
    error.data.expect("its data")
}

/// T-PC-02 (b8 IN3, WA1): a token gives each of its files to the daemon once; a second, a made-up and a homeless use bring nothing, and each other kind of file has its reason.
#[tokio::test]
async fn t_pc_02_a_token_gives_each_file_once() {
    let d = D::start("b8r02t");
    let f = F0::new("b8r02t");
    let files = Root::new("b8r02f");
    let r = rig(d.home());
    let write = |name: &str, bytes: &[u8]| {
        let path = files.path.join(name);
        std::fs::write(&path, bytes).expect("a file");
        path
    };
    let too_long = vec![0; 10 * 1024 * 1024 + 1];
    let paths = vec![
        write("my diagnosis.png", &small_png(1)),
        write("named.txt", &small_png(2)),
        write("text.png", b"words"),
        write("link.lnk", b"L\0\0\0\x01\x14\x02\0"),
        write("long.png", &too_long),
        write("gone.png", &small_png(3)),
        write("homeless.png", &small_png(4)),
        write("left.png", &small_png(5)),
    ];
    let (gone, count) = (paths[5].clone(), paths.len());
    r.relay.folder_dropped(move || what_dropped(paths)).await;
    let token = told_of(&r, count).await;
    let add = |token: u64, index: usize, chat: String| {
        let relay = Arc::clone(&r.relay);
        async move { relay.add_dropped_picture(token, index, &chat).await }
    };

    let early = add(token, 0, "c".to_owned()).await;
    assert_eq!(why(early), json!({ "relay": "disconnected" }));
    run(&r);
    connected(&r).await;
    let chat = create(&r, &f.repo).await;
    let other = create(&r, &f.repo).await;
    for index in [0, 1] {
        let added = add(token, index, chat.clone()).await.expect("added");
        assert_eq!(added["picture"]["type"], "image/png");
        assert!(!added.to_string().contains("diagnosis"));
    }
    std::fs::remove_file(gone).expect("gone");
    for (index, reason) in [
        (2, "notAPicture"),
        (3, "notAPicture"),
        (4, "pictureTooManyBytes"),
        (5, "pictureUnreadable"),
    ] {
        let refused = why(add(token, index, chat.clone()).await);
        assert_eq!(refused, json!({ "reason": reason }), "{index}");
    }
    for (token, index) in [
        (token, 0),
        (token, 2),
        (token, count),
        (token + 1, 0),
        (0, 0),
    ] {
        let refused = why(add(token, index, chat.clone()).await);
        assert_eq!(refused["relay"], "noPicture", "{token} {index}: {refused}");
    }
    let pictures = |chat: &str| {
        let dir = d.home().join("chats").join(chat).join("pictures");
        std::fs::read_dir(dir).map_or(0, Iterator::count)
    };
    assert_eq!(pictures(&chat), 2);
    let params = json!({ "chatId": other });
    r.relay
        .request("chat.delete", params)
        .await
        .expect("deleted");
    assert!(add(token, 6, other.clone()).await.is_err());
    assert_eq!(pictures(&other), 0);
    let told = Value::from(r.sink.items()).to_string();
    for word in ["diagnosis", "b8r02f", "homeless"] {
        assert!(!told.contains(word), "{word}");
    }
}

/// T-PC-02 (b8 IN1): the dialog's files come as a drop's do; cancelled, nothing comes; only the last four sets are kept.
#[tokio::test]
async fn t_pc_02_the_dialog() {
    let d = D::start("b8r02d");
    let f = F0::new("b8r02d");
    let files = Root::new("b8r02p");
    let r = rig(d.home());
    run(&r);
    connected(&r).await;
    assert_eq!(r.relay.pick_pictures().await, None);
    let paths = [1, 2].map(|n| {
        let path = files.path.join(format!("{n}.png"));
        std::fs::write(&path, small_png(n)).expect("a file");
        path
    });
    *lock(&r.dialogs.pictures) = paths.to_vec();
    let set = r.relay.pick_pictures().await.expect("two files");
    let token = set["token"].as_u64().expect("a token");
    assert_eq!(set, json!({ "token": token, "count": 2 }));
    let chat = create(&r, &f.repo).await;
    for index in 0..2 {
        let added = r.relay.add_dropped_picture(token, index, &chat).await;
        let number = added.expect("added")["picture"]["number"].clone();
        assert_eq!(number, index + 1);
    }
    let oldest = r.relay.pick_pictures().await.expect("a set");
    for _ in 0..4 {
        r.relay.pick_pictures().await.expect("a later set");
    }
    let oldest = oldest["token"].as_u64().expect("a token");
    let forgotten = r.relay.add_dropped_picture(oldest, 0, &chat).await;
    assert_eq!(why(forgotten)["relay"], "noPicture");
}

/// T-PC-02 (B1 DR5): pictures on a share that doesn't answer are told of as slow after 3 seconds, and a late answer brings no token.
#[tokio::test]
async fn t_pc_02_a_slow_share() {
    let root = Root::new("b8r02s");
    let clock = TestClock::new();
    let r = rig_with(&root.path, Arc::new(clock.clone()), true);
    let (answer, wait) = std::sync::mpsc::channel::<()>();
    let relay = Arc::clone(&r.relay);
    let check = tokio::spawn(async move {
        let late = move || {
            let _ = wait.recv();
            Found::Files(vec![PathBuf::from(r"\\silent\share\one.png")])
        };
        relay.folder_dropped(late).await;
    });
    until("the check runs", || clock.sleeping()).await;
    clock.advance(Duration::from_secs(3));
    check.await.expect("the check ends");
    until("slow", || {
        drops(&r.sink).last() == Some(&dropped(None, true))
    })
    .await;
    answer.send(()).expect("the check still waits");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let items = r.sink.items();
    assert!(items.iter().all(|i| i["kind"] != "picturesDropped"));
}
