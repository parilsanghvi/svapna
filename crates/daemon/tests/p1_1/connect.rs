//! `connect_or_start` cases via the `ClientExe` stand-in (T-P1.1-19, 20, 22 to 26, 32 to 38, 58, 59, 64 to 66, 89, 91, 93, 94) and a crashed daemon's token (T-SR-16, 17, 21, 23).

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::fake::{Event, FakeConfig, FakeDaemon, ReplaceMode};
use super::support::{
    BUILD_ID, ClientLayout, PROTO, Raw, SEMVER, TempDir, TestDaemon, alive_started_from,
    decoy_markers, field, kill_in_dir, log_lines, log_text, next_patch, path_with_first,
    pipe_exists, pipe_for, process_path, read_token, s3_reasons, stand_in_exe, started_pids,
    this_version, wait_for, wait_for_async,
};

/// "At once" (harness timing tolerance), measured on `connect_or_start` inside the client.
const AT_ONCE: Duration = Duration::from_secs(2);
/// "Within 10 s" is 10 s + 1.5 s (harness timing tolerance), measured the same way.
const WITHIN_10_S: Duration = Duration::from_millis(11_500);

/// The daemons a layout's client started that are still alive.
fn alive_started(layout: &ClientLayout) -> Vec<u32> {
    alive_started_from(&layout.home.path, &layout.dir.join("svapna-daemon.exe"))
}

fn count_lines(layout: &ClientLayout, message: &str) -> usize {
    log_lines(&layout.home.path)
        .iter()
        .filter(|l| field(l, "message").and_then(Value::as_str) == Some(message))
        .count()
}

/// T-P1.1-19: `connect_or_start` starts the daemon, which outlives the client (A5, C1, C2, L2).
#[tokio::test]
async fn t19_start_on_demand() {
    let layout = ClientLayout::new(true);
    let run = layout.run_default();
    assert_eq!(run.status.code(), Some(0), "client failed: {}", run.result);
    assert!(run.connect() <= WITHIN_10_S, "took {:?}", run.connect());
    let ok = run.ok().expect("ok");
    assert_eq!(
        ok["daemon"],
        json!({ "protocolVersion": PROTO, "daemonVersion": this_version(), "runningTasks": 0 })
    );
    let alive = alive_started(&layout);
    assert_eq!(alive.len(), 1, "daemons alive after client exit: {alive:?}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let mut raw = Raw::open(&pipe_for(&layout.home.path)).await;
    let r = raw
        .hello(&read_token(&layout.home.path).expect("token in temp home"))
        .await;
    assert!(r.get("result").is_some(), "{r}");
}

/// T-P1.1-20 (a, b): the started daemon holds no client handles and survives the client being killed (C1, K21).
#[tokio::test]
async fn t20_detached() {
    let layout = ClientLayout::new(true);
    let mut cmd = layout.command();
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = super::support::blocking(move || cmd.output().expect("run")).await;
    assert!(out.status.success());
    assert_eq!(
        alive_started(&layout).len(),
        1,
        "daemon not alive after piped run"
    );

    let layout = ClientLayout::new(true);
    let mut cmd = layout.command();
    cmd.env("SVAPNA_TEST_CLIENT_HOLD", "1");
    let mut child = cmd.spawn().expect("spawn");
    assert!(wait_for(Duration::from_secs(15), || layout
        .dir
        .join("result.json")
        .exists()));
    child.kill().expect("kill client");
    let _ = child.wait();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        alive_started(&layout).len(),
        1,
        "daemon died with the client"
    );
    let mut raw = Raw::open(&pipe_for(&layout.home.path)).await;
    assert!(
        raw.hello(&read_token(&layout.home.path).expect("token"))
            .await
            .get("result")
            .is_some()
    );
}

/// T-P1.1-22: a running daemon of the same build is reused (C1, C3, K2, N5).
#[tokio::test]
async fn t22_reuse_same_build() {
    let layout = ClientLayout::new(true);
    let mut d = TestDaemon::start(&layout.home.path);
    for _ in 0..2 {
        let run = layout.run_default();
        assert!(run.ok().is_some(), "{}", run.result);
    }
    assert!(d.running());
    assert_eq!(started_pids(&layout.home.path), vec![d.pid()]);
    assert_eq!(count_lines(&layout, "shutdown requested"), 0);
}

/// A hang guard for one client process: far above the client's own 10 s start window, which its outcome already enforces.
const CLIENT_HANG: Duration = Duration::from_secs(60);

/// T-P1.1-23: concurrent `connect_or_start` calls leave one daemon, and none fails on a token not yet written (C1, L1, S3, H2, K20).
#[tokio::test]
async fn t23_concurrent_clients() {
    for round in 0..5 {
        let layout = ClientLayout::new(true);
        let start = Instant::now();
        let mut children: Vec<_> = (0..4)
            .map(|i| {
                let mut c = layout.command();
                c.env(
                    "SVAPNA_TEST_RESULT",
                    layout.dir.join(&format!("result{i}.json")),
                );
                c.spawn().expect("spawn")
            })
            .collect();
        for (i, c) in children.iter_mut().enumerate() {
            let status = loop {
                if let Some(status) = c.try_wait().expect("wait") {
                    break status;
                }
                if start.elapsed() > CLIENT_HANG {
                    let _ = c.kill();
                    panic!("round {round}: client {i} still running after {CLIENT_HANG:?}");
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            };
            let text = std::fs::read_to_string(layout.dir.join(&format!("result{i}.json")))
                .unwrap_or_default();
            let run = super::support::ClientRun {
                status,
                result: serde_json::from_str(&text).unwrap_or(Value::Null),
                elapsed: start.elapsed(),
            };
            assert!(
                status.success() && run.ok().is_some(),
                "round {round}: client {i} failed (K20: TokenUnreadable means it gave up on a token not yet written): {}",
                run.result
            );
        }
        assert!(
            wait_for(Duration::from_secs(5), || !started_pids(&layout.home.path)
                .is_empty()),
            "round {round}: no daemon logged its start"
        );
        let alive = alive_started(&layout);
        assert_eq!(alive.len(), 1, "round {round}: alive daemons {alive:?}");
        let mut raw = Raw::open(&pipe_for(&layout.home.path)).await;
        assert!(
            raw.hello(&read_token(&layout.home.path).expect("token"))
                .await
                .get("result")
                .is_some(),
            "round {round}: the token file doesn't hold the survivor's token"
        );
        let refused = s3_reasons(&layout.home.path);
        let starts = started_pids(&layout.home.path).len();
        assert_eq!(
            starts,
            1,
            "round {round}: more than one daemon got past S3 ({} refused)",
            refused.len()
        );
        assert!(
            refused.iter().all(|r| !r.is_empty()),
            "round {round}: an S3 refusal without a reason: {refused:?}"
        );
    }
}

/// T-P1.1-24: a stale token from a killed daemon does not break start-up (C1, K20, H2).
#[tokio::test]
async fn t24_stale_token() {
    let layout = ClientLayout::new(true);
    drop(TestDaemon::start(&layout.home.path)); // force-killed, token stays
    for i in 0..10 {
        let stale = read_token(&layout.home.path).expect("stale token");
        let pipe = pipe_for(&layout.home.path);
        assert!(wait_for(Duration::from_secs(5), || !pipe_exists(&pipe)));
        let run = layout.run_default();
        assert!(run.ok().is_some(), "cycle {i}: {}", run.result);
        assert!(
            run.connect() <= WITHIN_10_S,
            "cycle {i}: took {:?}",
            run.connect()
        );
        let fresh = read_token(&layout.home.path).expect("token");
        assert_ne!(fresh, stale, "cycle {i}: token unchanged");
        kill_in_dir(&layout.dir.path);
    }
}

/// The client's wait for a missing token (K20, 10 Dec) or after a rejected one (SR5): a run must wait at least this long.
const TOKEN_WAIT_FLOOR: Duration = Duration::from_millis(3_900);
/// A run that waited for the token gave up well before the 10 s start window: asserted on the best of the runs.
const TOKEN_WAIT_CEILING: Duration = Duration::from_secs(9);

/// T-P1.1-25, T-SR-17: token problems with an already-running daemon: an unreadable token fails at once, a wrong one (with one hello) or a missing one after about 4 s (C1, K20, SR5).
#[tokio::test]
async fn t25_token_problems_running_daemon() {
    for (variant, want) in [
        ("a", "HandshakeRejected"),
        ("b", "TokenUnreadable"),
        ("c", "TokenUnreadable"),
    ] {
        let layout = ClientLayout::new(true);
        let mut d = TestDaemon::start(&layout.home.path);
        let token = super::support::token_path(&layout.home.path);
        match variant {
            "a" => std::fs::write(&token, "cd".repeat(32)).expect("overwrite"),
            "b" => std::fs::remove_file(&token).expect("delete"),
            _ => {
                std::fs::remove_file(&token).expect("delete");
                std::fs::create_dir(&token).expect("dir");
            }
        }
        let mut times = Vec::new();
        for attempt in 0..3 {
            let hellos_before = hello_lines(&layout);
            let run = layout.run_default();
            assert_eq!(
                run.err(),
                Some(want),
                "variant {variant}, run {attempt}: {}",
                run.result
            );
            if variant == "a" {
                assert_eq!(
                    hello_lines(&layout) - hellos_before,
                    1,
                    "run {attempt}: more than one hello attempt"
                );
            }
            if variant != "c" {
                assert!(
                    run.connect() >= TOKEN_WAIT_FLOOR,
                    "variant {variant}, run {attempt}: gave up after {:?}, without waiting for the token (K20)",
                    run.connect()
                );
            }
            times.push(run.connect());
        }
        let best = times.iter().min().copied().unwrap_or_default();
        let bound = if variant == "c" {
            AT_ONCE
        } else {
            TOKEN_WAIT_CEILING
        };
        assert!(
            best < bound,
            "variant {variant}: best of {times:?} is not under {bound:?}"
        );
        assert!(d.running());
        assert_eq!(started_pids(&layout.home.path), vec![d.pid()]);
    }
}

/// How long after the client's start the token is put back: well inside the client's 4 s wait.
const PUT_BACK_AFTER: Duration = Duration::from_millis(1_500);
/// A `connect_or_start` this long can only have waited for the token: a plain connect takes tens of milliseconds.
const WAITED: Duration = Duration::from_millis(500);

/// T-P1.1-25 (d) (K20, 10 Dec): a token written back while a client waits for it lets that client in; an attempt whose client started too late to wait is repeated.
#[tokio::test]
async fn t25_token_written_while_waiting() {
    let layout = ClientLayout::new(true);
    let mut d = TestDaemon::start(&layout.home.path);
    let token = super::support::token_path(&layout.home.path);
    let value = std::fs::read(&token).expect("token");
    let mut waits = Vec::new();
    for attempt in 0..3 {
        std::fs::remove_file(&token).expect("delete");
        let _ = std::fs::remove_file(layout.dir.join("result.json"));
        let mut child = layout.command().spawn().expect("spawn client");
        tokio::time::sleep(PUT_BACK_AFTER).await;
        let temp = token.with_extension("test-tmp");
        std::fs::write(&temp, &value).expect("write temp token");
        std::fs::rename(&temp, &token).expect("put the token back");
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().expect("wait") {
                break status;
            }
            if start.elapsed() > CLIENT_HANG {
                let _ = child.kill();
                panic!("attempt {attempt}: the client still runs after {CLIENT_HANG:?}");
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let text = std::fs::read_to_string(layout.dir.join("result.json")).unwrap_or_default();
        let result: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        assert!(
            status.success() && result.get("ok").is_some(),
            "attempt {attempt}: client: {text}"
        );
        let connect = Duration::from_millis(result["connectMs"].as_u64().unwrap_or_default());
        waits.push(connect);
        if connect >= WAITED {
            break;
        }
    }
    assert!(
        waits.iter().any(|w| *w >= WAITED),
        "no attempt's client was waiting when the token came back: connect times {waits:?}"
    );
    assert!(d.running());
    assert_eq!(started_pids(&layout.home.path), vec![d.pid()]);
}

/// The token a crashed daemon left behind.
fn leave_old_token(layout: &ClientLayout) {
    let daemon = layout.home.join("daemon");
    std::fs::create_dir_all(&daemon).expect("daemon folder");
    std::fs::write(daemon.join("token"), "cd".repeat(32)).expect("old token");
}

fn rejections(layout: &ClientLayout) -> usize {
    log_lines(&layout.home.path)
        .iter()
        .filter(|l| {
            field(l, "message").and_then(Value::as_str) == Some("connection closed")
                && field(l, "reason").and_then(Value::as_str) == Some("handshake rejected")
        })
        .count()
}

/// Starts the client and waits until the daemon has answered its first hello with -32002 and closed.
async fn start_until_rejected(layout: &ClientLayout, mut cmd: Command) -> Child {
    let before = rejections(layout);
    let child = cmd.spawn().expect("spawn client");
    assert!(
        wait_for_async(CLIENT_HANG, || rejections(layout) > before).await,
        "the daemon rejected no hello"
    );
    child
}

async fn finish(layout: &ClientLayout, mut child: Child) -> super::support::ClientRun {
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if start.elapsed() > CLIENT_HANG {
            let _ = child.kill();
            panic!("the client still runs after {CLIENT_HANG:?}");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let text = std::fs::read_to_string(layout.dir.join("result.json")).unwrap_or_default();
    super::support::ClientRun {
        status,
        result: serde_json::from_str(&text).unwrap_or(Value::Null),
        elapsed: start.elapsed(),
    }
}

/// How long after its start the late-token stand-in writes its token: past a waiting client's 4 s, well inside the 10 s start window.
const LATE_TOKEN: Duration = Duration::from_secs(5);

/// A layout whose `svapna-daemon.exe` is the late-token stand-in, and its client command.
fn late_token_layout(after: Option<Duration>) -> (ClientLayout, Command) {
    let layout = ClientLayout::new(false);
    std::fs::copy(stand_in_exe(), layout.dir.join("svapna-daemon.exe")).expect("stand-in daemon");
    let mut cmd = layout.command();
    cmd.env("SVAPNA_TEST_DAEMON_ROLE", "late-token")
        .env_remove("SVAPNA_TEST_TOKEN_AFTER_MS");
    if let Some(after) = after {
        cmd.env("SVAPNA_TEST_TOKEN_AFTER_MS", after.as_millis().to_string());
    }
    (layout, cmd)
}

/// T-SR-16 (SR5, K20): a crashed daemon's token is rejected, the running daemon's own arrives: the client connects to that daemon with its second hello.
#[tokio::test]
async fn t_sr_16_new_token_after_the_rejection() {
    let layout = ClientLayout::new(true);
    let mut d = TestDaemon::start(&layout.home.path);
    let token = super::support::token_path(&layout.home.path);
    let value = std::fs::read(&token).expect("token");
    leave_old_token(&layout);
    let child = start_until_rejected(&layout, layout.command()).await;
    let temp = token.with_extension("test-tmp");
    std::fs::write(&temp, &value).expect("write temp token");
    assert!(
        wait_for_async(Duration::from_secs(5), || std::fs::rename(&temp, &token)
            .is_ok())
        .await,
        "could not put the token in place"
    );
    let run = finish(&layout, child).await;
    assert!(run.ok().is_some(), "{}", run.result);
    assert_eq!(hello_lines(&layout), 2, "hellos");
    assert_eq!(rejections(&layout), 1, "rejected hellos");
    assert!(d.running());
    assert_eq!(started_pids(&layout.home.path), vec![d.pid()]);
}

/// T-SR-21 (a) (SR5, C1): the daemon ends after the rejection: the client starts one and connects, also when the new token comes more than 4 s after the call began.
#[tokio::test]
async fn t_sr_21_daemon_ends_after_the_rejection() {
    let layout = ClientLayout::new(true);
    let d = TestDaemon::start(&layout.home.path);
    leave_old_token(&layout);
    let child = start_until_rejected(&layout, layout.command()).await;
    drop(d);
    let run = finish(&layout, child).await;
    assert!(run.ok().is_some(), "real daemon: {}", run.result);
    assert_eq!(alive_started(&layout).len(), 1);

    let (layout, cmd) = late_token_layout(Some(LATE_TOKEN));
    let d = TestDaemon::start(&layout.home.path);
    leave_old_token(&layout);
    let child = start_until_rejected(&layout, cmd).await;
    drop(d);
    let run = finish(&layout, child).await;
    assert!(run.ok().is_some(), "late token: {}", run.result);
    assert_eq!(hello_lines(&layout), 1, "hellos the ended daemon got");
    assert!(run.connect() >= LATE_TOKEN, "took {:?}", run.connect());
}

/// T-SR-23 (c) (SR5, C1): a call that started the daemon keeps its 10 s window: a token after 5 s is in time, and one that never comes is the handshake error when the window ends, with no further 4 s.
#[tokio::test]
async fn t_sr_23_start_window_unchanged() {
    let (layout, mut cmd) = late_token_layout(Some(LATE_TOKEN));
    leave_old_token(&layout);
    let run = layout.run(&mut cmd);
    assert!(run.ok().is_some(), "{}", run.result);
    assert!(run.connect() >= LATE_TOKEN, "took {:?}", run.connect());

    let mut times = Vec::new();
    for _ in 0..3 {
        let (layout, mut cmd) = late_token_layout(None);
        leave_old_token(&layout);
        let run = layout.run(&mut cmd);
        assert_eq!(run.err(), Some("HandshakeRejected"), "{}", run.result);
        assert!(
            run.connect() >= Duration::from_secs(10),
            "gave up after {:?}",
            run.connect()
        );
        times.push(run.connect());
        if run.connect() < Duration::from_secs(13) {
            return;
        }
    }
    panic!("no run ended when the start window did: {times:?}");
}

fn hello_lines(layout: &ClientLayout) -> usize {
    log_lines(&layout.home.path)
        .iter()
        .filter(|l| {
            field(l, "method").and_then(Value::as_str) == Some("daemon.hello")
                && field(l, "dir").and_then(Value::as_str) == Some("in")
        })
        .count()
}

/// T-P1.1-26: a missing binary fails at once; a dying binary within 10 s (C1, K22).
#[tokio::test]
async fn t26_binary_missing_or_dying() {
    let layout = ClientLayout::new(false);
    let run = layout.run_default();
    assert_eq!(run.err(), Some("DaemonBinaryMissing"), "{}", run.result);
    assert!(run.connect() < AT_ONCE, "took {:?}", run.connect());

    let layout = ClientLayout::new(false);
    std::fs::copy(stand_in_exe(), layout.dir.join("svapna-daemon.exe")).expect("decoy");
    let run = layout.run_default();
    assert_eq!(run.err(), Some("ConnectTimedOut"), "{}", run.result);
    assert!(run.connect() <= WITHIN_10_S, "took {:?}", run.connect());
    assert!(
        !decoy_markers(&layout.dir.path).is_empty(),
        "the binary at the fixed path never ran"
    );
}

/// Runs the layout's client against an in-process fake.
async fn run_against(
    fake_cfg: FakeConfig,
    client_version: Option<&str>,
) -> (ClientLayout, FakeDaemon, super::support::ClientRun) {
    let layout = ClientLayout::new(true);
    let fake = FakeDaemon::start(&layout.home.path, fake_cfg);
    let mut cmd = layout.command();
    if let Some(v) = client_version {
        cmd.env("SVAPNA_TEST_CLIENT_VERSION", v);
    }
    let run = layout.run_async(cmd).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    (layout, fake, run)
}

/// T-P1.1-32: newer daemon, same protocol: used, never stopped (A9, C3, N5).
#[tokio::test]
async fn t32_newer_same_protocol() {
    for semver in [next_patch(), "999.0.0".to_owned()] {
        let (layout, fake, run) = run_against(FakeConfig::ready(&semver, "fake", 0), None).await;
        let ok = run.ok().unwrap_or_else(|| panic!("{}", run.result));
        assert_eq!(ok["daemon"]["daemonVersion"]["semver"], json!(semver));
        assert_eq!(fake.shutdowns(), Vec::<Value>::new());
        assert!(
            log_text(&layout.home.path).is_empty(),
            "a daemon was spawned"
        );
    }
}

/// T-P1.1-33: newer daemon, protocol mismatch: close at once, "update the app" (A9, N5, K6, K7).
#[tokio::test]
async fn t33_newer_mismatch() {
    let (layout, fake, run) =
        run_against(FakeConfig::mismatch(PROTO + 1, "1.0.0", "fake", 0), None).await;
    assert_eq!(run.err(), Some("NewerDaemonIncompatible"), "{}", run.result);
    assert_eq!(fake.shutdowns(), Vec::<Value>::new());
    let events = fake.events();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::BytesAfterMismatch)),
        "bytes after -32003: {events:?}"
    );
    let closed = events.iter().find_map(|e| match e {
        Event::Closed(Some(t)) => Some(*t),
        _ => None,
    });
    assert!(
        closed.is_some_and(|t| t < Duration::from_secs(1)),
        "not closed at once: {events:?}"
    );
    assert!(
        log_text(&layout.home.path).is_empty(),
        "a daemon was spawned"
    );
}

/// T-P1.1-34: older idle daemon, same protocol: replaced (A9, C3, K5).
#[tokio::test]
async fn t34_older_idle_replaced() {
    let (layout, fake, run) = run_against(FakeConfig::ready("0.0.0-alpha", "fake", 0), None).await;
    let ok = run.ok().unwrap_or_else(|| panic!("{}", run.result));
    assert_eq!(ok["daemon"]["daemonVersion"], this_version());
    let shutdowns = fake.shutdowns();
    assert_eq!(shutdowns.len(), 1);
    assert_eq!(
        shutdowns[0],
        json!({ "reason": "replace", "clientVersion": this_version() })
    );
    assert_eq!(alive_started(&layout).len(), 1);
}

/// T-P1.1-35: older busy daemon: used, "older daemon busy" (A9, C3).
#[tokio::test]
async fn t35_older_busy() {
    let (layout, fake, run) = run_against(FakeConfig::ready("0.0.0-alpha", "fake", 2), None).await;
    let ok = run.ok().unwrap_or_else(|| panic!("{}", run.result));
    assert_eq!(ok["notice"], json!("OlderDaemonBusy"));
    assert_eq!(fake.shutdowns(), Vec::<Value>::new());
    assert_eq!(log_text(&layout.home.path), "", "a daemon was spawned");
}

/// T-P1.1-36: an older daemon refusing with -32005 is treated as busy (C3).
#[tokio::test]
async fn t36_refused_is_busy() {
    let mut cfg = FakeConfig::ready("0.0.0-alpha", "fake", 0);
    cfg.replace = ReplaceMode::Refuse;
    let (layout, fake, run) = run_against(cfg, None).await;
    let ok = run.ok().unwrap_or_else(|| panic!("{}", run.result));
    assert_eq!(ok["notice"], json!("OlderDaemonBusy"));
    assert_eq!(fake.shutdowns().len(), 1);
    assert_eq!(log_text(&layout.home.path), "", "a daemon was spawned");
}

/// T-P1.1-37: an old daemon that never exits: "replace timed out" at about 6 s (C3, K5); up to three runs, the fastest within 7.5 s.
#[tokio::test]
async fn t37_replace_timed_out() {
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        let mut cfg = FakeConfig::ready("0.0.0-alpha", "fake", 0);
        cfg.replace = ReplaceMode::AcceptStay;
        let (layout, _fake, run) = run_against(cfg, None).await;
        assert_eq!(run.err(), Some("ReplaceTimedOut"), "{}", run.result);
        assert!(
            run.connect() >= Duration::from_secs(6),
            "took {:?}",
            run.connect()
        );
        assert!(
            log_text(&layout.home.path).is_empty(),
            "a daemon was spawned"
        );
        fastest = fastest.min(run.connect());
        if fastest <= Duration::from_millis(7_500) {
            break;
        }
    }
    assert!(
        fastest <= Duration::from_millis(7_500),
        "the fastest of three runs took {fastest:?}"
    );
}

/// T-P1.1-38: at most one replace: "version mismatch after replace" (C3, K5).
#[tokio::test]
async fn t38_one_replace_only() {
    let layout = ClientLayout::new(false);
    std::fs::copy(stand_in_exe(), layout.dir.join("svapna-daemon.exe")).expect("fake exe");
    let fake = FakeDaemon::start(
        &layout.home.path,
        FakeConfig::ready("0.0.0-alpha", "fake", 0),
    );
    let mut cmd = layout.command();
    cmd.env("SVAPNA_TEST_DAEMON_ROLE", "fake-older");
    let run = layout.run_async(cmd).await;
    assert_eq!(
        run.err(),
        Some("VersionMismatchAfterReplace"),
        "{}",
        run.result
    );
    assert_eq!(fake.shutdowns().len(), 1);
    let second =
        std::fs::read_to_string(layout.home.join("standin-methods.log")).unwrap_or_default();
    assert!(
        second.contains("daemon.hello"),
        "the second daemon got no hello: {second}"
    );
    assert!(
        !second.contains("daemon.shutdown"),
        "the second daemon got a shutdown: {second}"
    );
}

/// T-P1.1-58: the client replaces an idle older daemon after -32003 (A15, C3, H4).
#[tokio::test]
async fn t58_mismatch_older_replaced() {
    let (layout, fake, run) = run_against(
        FakeConfig::mismatch(PROTO - 1, "0.0.0-alpha", "fake", 0),
        None,
    )
    .await;
    assert!(run.ok().is_some(), "{}", run.result);
    let msgs = fake.methods();
    assert_eq!(
        msgs,
        ["daemon.hello", "daemon.shutdown"],
        "replace not sent on the -32003 connection"
    );
    assert_eq!(fake.shutdowns()[0]["reason"], json!("replace"));
    assert_eq!(alive_started(&layout).len(), 1);
}

/// T-P1.1-59: older, busy and incompatible: typed error, not stopped (C3, K4).
#[tokio::test]
async fn t59_mismatch_older_busy() {
    let (layout, fake, run) = run_against(
        FakeConfig::mismatch(PROTO - 1, "0.0.0-alpha", "fake", 2),
        None,
    )
    .await;
    assert_eq!(
        run.err(),
        Some("OlderDaemonBusyIncompatible"),
        "{}",
        run.result
    );
    assert_eq!(fake.shutdowns(), Vec::<Value>::new());
    assert_eq!(log_text(&layout.home.path), "", "a daemon was spawned");
}

/// T-P1.1-64: the client replaces an idle daemon of the same semver but another build (A17, C3, K3).
#[tokio::test]
async fn t64_same_semver_other_build() {
    let (layout, fake, run) = run_against(FakeConfig::ready(SEMVER, "other-build", 0), None).await;
    assert!(run.ok().is_some(), "{}", run.result);
    assert_eq!(fake.shutdowns().len(), 1);
    assert_eq!(alive_started(&layout).len(), 1);
}

/// T-P1.1-89: replace waits for the old daemon's pipe to disappear (C3, K5).
#[tokio::test]
async fn t89_waits_for_pipe_to_go() {
    let mut cfg = FakeConfig::ready("0.0.0-alpha", "fake", 0);
    cfg.replace = ReplaceMode::AcceptStop(Duration::from_secs(3));
    let (layout, fake, run) = run_against(cfg, None).await;
    assert!(run.ok().is_some(), "{}", run.result);
    assert!(run.elapsed >= Duration::from_secs(3) && run.elapsed < Duration::from_secs(13));
    assert!(fake.stopped_at().is_some());
    let refused = s3_reasons(&layout.home.path).len();
    assert_eq!(
        refused,
        0,
        "a daemon was started while the old pipe still existed:
{}",
        log_text(&layout.home.path)
    );
    assert_eq!(started_pids(&layout.home.path).len(), 1);
}

/// T-P1.1-65 and 66: PATH and working-directory hijack is ignored (A18, C1, K22).
#[tokio::test]
async fn t65_t66_path_hijack() {
    for with_real in [true, false] {
        let layout = ClientLayout::new(with_real);
        let dir_p = TempDir::new("decoy-path");
        let dir_w = TempDir::new("decoy-cwd");
        for d in [&dir_p, &dir_w] {
            std::fs::copy(stand_in_exe(), d.join("svapna-daemon.exe")).expect("decoy");
        }
        let mut cmd = layout.command();
        cmd.env("PATH", path_with_first(&dir_p.path))
            .current_dir(&dir_w.path);
        let run = layout.run(&mut cmd);
        if with_real {
            assert!(run.ok().is_some(), "{}", run.result);
            let pid = *started_pids(&layout.home.path).first().expect("started");
            let path = process_path(pid).expect("path");
            assert!(
                path.eq_ignore_ascii_case(&layout.dir.join("svapna-daemon.exe").to_string_lossy()),
                "{path}"
            );
        } else {
            assert_eq!(run.err(), Some("DaemonBinaryMissing"), "{}", run.result);
            assert!(run.connect() < AT_ONCE, "took {:?}", run.connect());
        }
        assert!(
            decoy_markers(&dir_p.path).is_empty() && decoy_markers(&dir_w.path).is_empty(),
            "a decoy ran"
        );
    }
}

/// T-P1.1-91: buildId is the git commit, shared by client and daemon (K2, H5).
#[tokio::test]
async fn t91_build_id_is_git_commit() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let head = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git");
    let head = String::from_utf8_lossy(&head.stdout).trim().to_owned();
    let (hash, rest) = BUILD_ID.split_at(BUILD_ID.len().min(40));
    assert!(
        hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "buildId {BUILD_ID}"
    );
    assert!(rest.is_empty() || rest == "-dirty", "buildId {BUILD_ID}");
    assert_eq!(hash, head, "buildId is not HEAD");
    // The client stand-in (same build) and the daemon agree: a running daemon is reused.
    let layout = ClientLayout::new(true);
    let run = layout.run_default();
    let ok = run.ok().unwrap_or_else(|| panic!("{}", run.result));
    assert_eq!(ok["clientVersion"], ok["daemon"]["daemonVersion"]);
    assert_eq!(ok["daemon"]["daemonVersion"]["buildId"], json!(BUILD_ID));
}

/// T-P1.1-93: a real daemon newer than the client is used, never stopped (N5, C3, K22).
#[tokio::test]
async fn t93_real_newer_daemon() {
    let layout = ClientLayout::new(true);
    let mut d = TestDaemon::start(&layout.home.path);
    let mut cmd = layout.command();
    cmd.env("SVAPNA_TEST_CLIENT_VERSION", "0.0.0-alpha|old");
    let run = layout.run(&mut cmd);
    assert!(run.ok().is_some(), "{}", run.result);
    assert!(d.running());
    assert_eq!(count_lines(&layout, "shutdown requested"), 0);
}

/// T-P1.1-94: a real daemon older than the client: one replace, then mismatch (K5, C3, L3).
#[tokio::test]
async fn t94_real_older_daemon() {
    let layout = ClientLayout::new(true);
    let mut d = TestDaemon::start(&layout.home.path);
    let mut cmd = layout.command();
    cmd.env(
        "SVAPNA_TEST_CLIENT_VERSION",
        format!("{}|{BUILD_ID}", next_patch()),
    );
    let run = layout.run(&mut cmd);
    assert_eq!(
        run.err(),
        Some("VersionMismatchAfterReplace"),
        "{}",
        run.result
    );
    let status = d
        .wait_exit(Duration::from_secs(5))
        .expect("first daemon still running");
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        started_pids(&layout.home.path).len(),
        2,
        "no second daemon started"
    );
    assert_eq!(count_lines(&layout, "shutdown requested"), 1);
}
