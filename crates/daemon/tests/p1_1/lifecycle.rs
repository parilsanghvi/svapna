//! Daemon lifecycle, pipe and token cases: P1.1-A1, A6 to A8, A12, A14, A16
//! and S1 to S4, L1 to L5, H2, H5, K14, K15, K17, K23, N3
//! (T-P1.1-01, 02, 27 to 31, 39, 50, 54 to 57, 60 to 63, 77, 79 to 81, 83,
//! 84, 90).

use std::os::windows::io::AsHandle as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_winsys::security::{read_access_list, read_access_list_of_path};
use tokio::net::windows::named_pipe::ServerOptions;

use super::support::{
    BUILD_ID, DAEMON_EXE, PROTO, Raw, Read, SEMVER, TempDir, TestDaemon, code, field, hello_params,
    log_lines, log_text, make_junction, pe_subsystem, pipe_exists, pipe_for, pipe_independent,
    powershell, read_token, shutdown_params, spawn_daemon, svapna_pipes, this_version, token_path,
    version, wait_for, whoami_sid,
};

/// T-P1.1-01 and 02: the pipe's DACL grants the current user only, on the
/// first and on later instances (A1, S2, K17).
#[tokio::test]
async fn t01_t02_pipe_dacl() {
    let home = TempDir::new("t01");
    let d = TestDaemon::start(&home.path);
    let sid = whoami_sid();
    let raw = d.raw().await;
    let acl = read_access_list(raw.pipe.as_handle()).expect("read pipe DACL");
    assert!(
        acl.is_owner_only(&sid),
        "pipe DACL is not owner-only: {acl:?}"
    );
    let mut held = Vec::new();
    for _ in 0..3 {
        held.push(d.ready().await);
    }
    let later = d.raw().await;
    let acl = read_access_list(later.pipe.as_handle()).expect("read pipe DACL");
    assert!(acl.is_owner_only(&sid), "later instance DACL: {acl:?}");
}

/// T-P1.1-27: a second daemon for the same home exits non-zero; the first
/// and its token are untouched; the log is appended to (A6, L1, S3, H2, K25).
#[tokio::test]
async fn t27_second_daemon() {
    let home = TempDir::new("t27");
    let mut d1 = TestDaemon::start(&home.path);
    let t1 = d1.token();
    let mtime = std::fs::metadata(token_path(&home.path))
        .and_then(|m| m.modified())
        .expect("mtime");
    let before = log_text(&home.path);
    let mut d2 = spawn_daemon(&home.path);
    let start = Instant::now();
    let status = loop {
        if let Some(s) = d2.try_wait().expect("try_wait") {
            break s;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "second daemon still running"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_ne!(status.code(), Some(0), "second daemon exited 0");
    assert_eq!(status.code(), Some(2), "exit code for a held pipe name");
    assert_eq!(read_token(&home.path).as_deref(), Some(t1.as_str()));
    let mtime2 = std::fs::metadata(token_path(&home.path))
        .and_then(|m| m.modified())
        .expect("mtime");
    assert_eq!(mtime, mtime2, "token file rewritten");
    assert!(d1.running());
    let mut raw = d1.raw().await;
    assert!(raw.hello(&t1).await.get("result").is_some());
    assert_eq!(code(&raw.call("foo.bar", json!({})).await), Some(-32601));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let after = log_text(&home.path);
    assert!(after.starts_with(&before), "log was truncated or rewritten");
    let new: Vec<Value> = after[before.len()..]
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let reason_at = new.iter().position(|l| {
        field(l, "message").and_then(Value::as_str) == Some("daemon not started")
            && field(l, "reason")
                .and_then(Value::as_str)
                .is_some_and(|r| !r.is_empty())
    });
    let reason_at = reason_at.expect("no S3 reason line from the second daemon");
    assert!(
        new[reason_at..]
            .iter()
            .any(|l| field(l, "message").and_then(Value::as_str) == Some("connection accepted")),
        "first daemon did not log the later connection"
    );
}

/// T-P1.1-28: spellings of the same home path map to one pipe (S1, K14).
#[tokio::test]
async fn t28_path_spellings() {
    let root = TempDir::new("t28");
    let home = root.join("Home Dir");
    std::fs::create_dir_all(&home).expect("home");
    let mut d1 = TestDaemon::start(&home);
    let h = home.to_string_lossy().to_string();
    let mut variants = vec![
        format!("{h}\\"),
        h.to_uppercase(),
        h.replace('\\', "/"),
        format!("{}\\x\\..\\Home Dir", root.path.display()),
        format!(r"\\?\{h}"),
    ];
    let junction = root.join("junction");
    make_junction(&junction, &home);
    variants.push(junction.to_string_lossy().to_string());
    let short = powershell(&format!(
        "(New-Object -ComObject Scripting.FileSystemObject).GetFolder('{h}').ShortPath"
    ));
    if !short.is_empty() && !short.eq_ignore_ascii_case(&h) {
        variants.push(short);
    }
    for v in &variants {
        let status = std::process::Command::new(DAEMON_EXE)
            .env("SVAPNA_HOME", v)
            .status()
            .expect("run");
        assert_eq!(
            status.code(),
            Some(2),
            "variant {v} did not hit the same pipe"
        );
    }
    // Relative path: run from the parent folder.
    let status = std::process::Command::new(DAEMON_EXE)
        .env("SVAPNA_HOME", "Home Dir")
        .current_dir(&root.path)
        .status()
        .expect("run");
    assert_eq!(
        status.code(),
        Some(2),
        "relative path did not hit the same pipe"
    );
    assert!(d1.running());
    d1.ready().await;
    let _ = std::fs::remove_dir(&junction);
}

/// T-P1.1-29: a pre-created pipe stops the daemon; the reason is logged and
/// the token file is untouched (A7, S3, H2, K25).
#[tokio::test]
async fn t29_squatter() {
    for (variant, plant) in [("i", true), ("ii", false)] {
        let home = TempDir::new("t29");
        let pipe = pipe_for(&home.path);
        let _squatter = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&pipe)
            .expect("squat");
        let token = token_path(&home.path);
        if plant {
            std::fs::create_dir_all(token.parent().expect("dir")).expect("dir");
            std::fs::write(&token, "STALE").expect("plant");
        }
        let mtime = std::fs::metadata(&token).and_then(|m| m.modified()).ok();
        let mut child = spawn_daemon(&home.path);
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().expect("try_wait") {
                break s;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "daemon still running ({variant})"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        assert_eq!(status.code(), Some(2), "variant {variant}");
        let reasons = super::support::s3_reasons(&home.path);
        assert!(
            reasons.iter().any(|r| !r.is_empty()),
            "no reason line: {}",
            log_text(&home.path)
        );
        if plant {
            assert_eq!(std::fs::read_to_string(&token).expect("token"), "STALE");
            assert_eq!(
                std::fs::metadata(&token).and_then(|m| m.modified()).ok(),
                mtime
            );
        } else {
            assert!(!token.exists(), "token written by a daemon that failed S3");
        }
    }
}

async fn shutdown_and_check(d: &mut TestDaemon, raw: &mut Raw, reason: &str, cv: &Value) {
    let r = raw
        .call("daemon.shutdown", shutdown_params(reason, cv))
        .await;
    assert_eq!(r["result"], json!({}), "{reason} {cv}: {r}");
    let status = d
        .wait_exit(Duration::from_secs(5))
        .expect("did not exit within 5 s");
    assert_eq!(status.code(), Some(0));
    assert!(!token_path(&d.home).exists(), "token file not removed");
    assert!(!pipe_exists(&d.pipe), "pipe still exists");
}

/// T-P1.1-30: `userQuit` returns `{}`, exits 0 within 5 s and removes the token (A8, L3).
#[tokio::test]
async fn t30_user_quit() {
    let home = TempDir::new("t30");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    shutdown_and_check(&mut d, &mut raw, "userQuit", &this_version()).await;
    assert!(Raw::try_open(&d.pipe).await.is_err(), "pipe still opens");
    assert!(log_text(&home.path).contains("shutdown requested"));
}

/// T-P1.1-31: shutdown closes other connections and accepts no new ones (L3).
#[tokio::test]
async fn t31_shutdown_closes_others() {
    let home = TempDir::new("t31");
    let mut d = TestDaemon::start(&home.path);
    let mut first = d.ready().await;
    let mut second = d.ready().await;
    let mut silent = d.raw().await;
    let r = first
        .call(
            "daemon.shutdown",
            shutdown_params("userQuit", &this_version()),
        )
        .await;
    assert_eq!(r["result"], json!({}));
    let mut late_ok = false;
    let start = Instant::now();
    while d.running() && start.elapsed() < Duration::from_secs(6) {
        if let Ok(mut late) = Raw::try_open(&d.pipe).await {
            let hello = super::support::request(
                1,
                "daemon.hello",
                hello_params(&read_token(&d.home).unwrap_or_default(), PROTO),
            );
            // The daemon may already have closed this late connection.
            let _ = late
                .send_bytes(
                    format!(
                        "{hello}
"
                    )
                    .as_bytes(),
                )
                .await;
            if let Read::Line(l) = late.read(Duration::from_millis(500)).await {
                late_ok |= l.contains("\"result\"");
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        d.wait_exit(Duration::from_secs(5)).is_some(),
        "did not exit"
    );
    assert!(
        !late_ok,
        "a connection after the {{}} completed a handshake"
    );
    assert_eq!(second.read(Duration::from_secs(1)).await, Read::Eof);
    assert_eq!(silent.read(Duration::from_secs(1)).await, Read::Eof);
}

/// T-P1.1-39: the real daemon refuses `replace` from an older client (A9, N5).
#[tokio::test]
async fn t39_replace_from_older_refused() {
    let home = TempDir::new("t39");
    let mut d = TestDaemon::start(&home.path);
    let token = d.token();
    let mut raw = d.ready().await;
    let r = raw
        .call(
            "daemon.shutdown",
            shutdown_params("replace", &version("0.0.0-alpha", BUILD_ID)),
        )
        .await;
    assert_eq!(code(&r), Some(-32005), "{r}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.running());
    assert_eq!(d.token(), token);
    d.ready().await;
}

/// T-P1.1-50 (and T-10 l): two daemons with different homes side by side (A12, S1, H3).
#[tokio::test]
async fn t50_two_homes() {
    let ha = TempDir::new("t50a");
    let hb = TempDir::new("t50b");
    let mut da = TestDaemon::start(&ha.path);
    let mut db = TestDaemon::start(&hb.path);
    assert_ne!(da.pipe, db.pipe);
    assert!(da.pipe.eq_ignore_ascii_case(&pipe_independent(&ha.path)));
    assert!(db.pipe.eq_ignore_ascii_case(&pipe_independent(&hb.path)));
    for (d, other) in [(&da, db.token()), (&db, da.token())] {
        let mut raw = d.raw().await;
        let r = raw.hello(&other).await;
        assert_eq!(code(&r), Some(-32002), "cross token accepted: {r}");
    }
    let mut raw = da.ready().await;
    db.ready().await;
    shutdown_and_check(&mut da, &mut raw, "userQuit", &this_version()).await;
    assert!(db.running());
    db.ready().await;
}

/// T-P1.1-54: token file ACL, format and no leftovers (A14, H2, K17).
#[tokio::test]
async fn t54_token_file() {
    let home = TempDir::new("t54");
    let d = TestDaemon::start(&home.path);
    let acl = read_access_list_of_path(&token_path(&home.path)).expect("token DACL");
    assert!(acl.is_owner_only(&whoami_sid()), "token DACL: {acl:?}");
    let raw = std::fs::read_to_string(token_path(&home.path)).expect("token");
    let t = raw.strip_suffix('\n').unwrap_or(&raw);
    assert!(
        t.len() >= 64 && t.bytes().all(|b| b.is_ascii_hexdigit()),
        "token format: {raw:?}"
    );
    let names: Vec<String> = std::fs::read_dir(home.join("daemon"))
        .expect("dir")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, vec!["token".to_owned()]);
    drop(d);
}

/// T-P1.1-55 and 56: every start writes a different token; a stale one is rejected.
#[tokio::test]
async fn t55_t56_tokens() {
    let home = TempDir::new("t55");
    let mut seen = Vec::new();
    for _ in 0..5 {
        let mut d = TestDaemon::start(&home.path);
        seen.push(d.token());
        let mut raw = d.ready().await;
        shutdown_and_check(&mut d, &mut raw, "userQuit", &this_version()).await;
    }
    let d = TestDaemon::start(&home.path);
    seen.push(d.token());
    let mut raw = d.raw().await;
    let r = raw.hello(&seen[3]).await;
    assert_eq!(code(&r), Some(-32002), "stale token accepted: {r}");
    drop(d); // force-kill
    let other = TempDir::new("t55b");
    let d2 = TestDaemon::start(&home.path);
    let d3 = TestDaemon::start(&other.path);
    seen.push(d2.token());
    seen.push(d3.token());
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), seen.len(), "repeated token");
}

/// T-P1.1-57: pipe before token; token never partial; temp file restricted (H2, K17).
#[tokio::test]
async fn t57_token_order() {
    let sid = whoami_sid();
    for _ in 0..10 {
        let home = TempDir::new("t57");
        let pipe = pipe_for(&home.path);
        let mut child = spawn_daemon(&home.path);
        let dir = home.join("daemon");
        let start = Instant::now();
        let mut final_token = None;
        let mut reads = Vec::new();
        while start.elapsed() < Duration::from_secs(10) && final_token.is_none() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.filter_map(Result::ok) {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name == "token" {
                        if let Ok(t) = std::fs::read_to_string(e.path()) {
                            reads.push(t.clone());
                            if !t.is_empty() {
                                assert!(pipe_exists(&pipe), "token visible before the pipe");
                                final_token = Some(t);
                            }
                        }
                    } else if let Ok(acl) = read_access_list_of_path(&e.path()) {
                        assert!(acl.is_owner_only(&sid), "temp file {name} DACL: {acl:?}");
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let final_token = final_token.expect("no token");
        assert!(
            reads.iter().all(|r| r.is_empty() || *r == final_token),
            "partial token seen: {reads:?}"
        );
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// T-P1.1-60: the real daemon and `replace` on a mismatched connection (A15, H4, L3).
#[tokio::test]
async fn t60_replace_on_mismatch() {
    let home = TempDir::new("t60");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.raw().await;
    assert_eq!(
        code(
            &raw.call("daemon.hello", hello_params(&d.token(), PROTO + 1))
                .await
        ),
        Some(-32003)
    );
    let r = raw
        .call(
            "daemon.shutdown",
            shutdown_params("replace", &version("0.0.0-alpha", "x")),
        )
        .await;
    assert_eq!(code(&r), Some(-32005), "{r}");
    assert!(d.running());
    shutdown_and_check(&mut d, &mut raw, "replace", &version("999.0.0", "x")).await;
}

/// T-P1.1-61: the `replace` matrix on the real daemon (A16, L3, K1, K3).
#[tokio::test]
async fn t61_replace_matrix() {
    let refused = [
        version(SEMVER, BUILD_ID),
        version("0.0.0-alpha", BUILD_ID),
        version("0.0.0-alpha", "other"),
        version(&format!("{SEMVER}-alpha"), "other"),
    ];
    let home = TempDir::new("t61");
    let mut d = TestDaemon::start(&home.path);
    let token = d.token();
    let mut raw = d.ready().await;
    for cv in &refused {
        let r = raw
            .call("daemon.shutdown", shutdown_params("replace", cv))
            .await;
        assert_eq!(code(&r), Some(-32005), "{cv}: {r}");
        assert!(d.running());
        assert_eq!(d.token(), token);
    }
    let mut honoured = vec![version("0.0.1", BUILD_ID), version(SEMVER, "other")];
    if !BUILD_ID.ends_with("-dirty") {
        honoured.push(version(SEMVER, &format!("{BUILD_ID}-dirty")));
    }
    for cv in honoured {
        let home = TempDir::new("t61h");
        let mut d = TestDaemon::start(&home.path);
        let mut raw = d.ready().await;
        shutdown_and_check(&mut d, &mut raw, "replace", &cv).await;
    }
}

/// T-P1.1-62: `userQuit` is always honoured (A16, L3, K6).
#[tokio::test]
async fn t62_user_quit_always() {
    for variant in 0..3 {
        let home = TempDir::new("t62");
        let mut d = TestDaemon::start(&home.path);
        let mut raw = match variant {
            0 => d.ready().await,
            1 => {
                let mut r = d.raw().await;
                assert_eq!(
                    code(
                        &r.call("daemon.hello", hello_params(&d.token(), PROTO + 1))
                            .await
                    ),
                    Some(-32003)
                );
                r
            }
            _ => {
                let _a = d.ready().await;
                let b = d.ready().await;
                let _c = d.ready().await;
                b
            }
        };
        shutdown_and_check(&mut d, &mut raw, "userQuit", &version("0.0.0-alpha", "old")).await;
    }
}

/// T-P1.1-63: shutdown param validation (L3, W4, K11).
#[tokio::test]
async fn t63_shutdown_validation() {
    let home = TempDir::new("t63");
    let mut d = TestDaemon::start(&home.path);
    let mut raw = d.ready().await;
    let marker = "MPARAM-63-shutdown";
    let bad = [
        json!({ "reason": "foo", "clientVersion": this_version() }),
        json!({ "reason": "UserQuit", "clientVersion": this_version() }),
        json!({ "clientVersion": this_version() }),
        json!({ "reason": "userQuit" }),
        json!({ "reason": "userQuit", "clientVersion": "1.0.0" }),
        json!({ "reason": "replace", "clientVersion": { "semver": marker, "buildId": "x" } }),
        json!({ "reason": "userQuit", "clientVersion": { "semver": SEMVER } }),
        json!([]),
    ];
    for p in bad {
        let r = raw.call("daemon.shutdown", p.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{p}: {r}");
        assert!(!r.to_string().contains(marker));
    }
    let mut p = shutdown_params("replace", &version("0.0.0-alpha", "x"));
    p["futureField"] = json!(1);
    let r = raw.call("daemon.shutdown", p).await;
    assert_eq!(code(&r), Some(-32005), "extra field not ignored: {r}");
    assert!(d.running());
}

/// T-P1.1-77: the success response content and a stable buildId (H5, C2).
#[tokio::test]
async fn t77_hello_result() {
    let home = TempDir::new("t77");
    let mut ids = Vec::new();
    for _ in 0..2 {
        let mut d = TestDaemon::start(&home.path);
        let mut raw = d.raw().await;
        let r = raw.hello(&d.token()).await;
        let result = r["result"].as_object().expect("result").clone();
        let mut keys: Vec<&String> = result.keys().collect();
        keys.sort();
        assert_eq!(keys, ["daemonVersion", "protocolVersion", "runningTasks"]);
        assert_eq!(result["protocolVersion"], json!(PROTO));
        assert_eq!(result["daemonVersion"]["semver"], json!(SEMVER));
        assert_eq!(result["runningTasks"], json!(0));
        let dv = result["daemonVersion"].as_object().expect("dv");
        assert_eq!(dv.len(), 2);
        ids.push(dv["buildId"].as_str().expect("buildId").to_owned());
        shutdown_and_check(&mut d, &mut raw, "userQuit", &this_version()).await;
    }
    assert_eq!(ids[0], ids[1]);
    assert_eq!(ids[0], BUILD_ID);
}

/// T-P1.1-79: the pipe name computed independently by the K14 recipe (S1, K30).
#[tokio::test]
async fn t79_pipe_name() {
    let root = TempDir::new("t79");
    let target = root.join("Target");
    std::fs::create_dir_all(&target).expect("target");
    let junction = root.join("Link");
    make_junction(&junction, &target);
    let homes = [
        root.join("plain"),
        root.join("with spaces"),
        root.join("Caf\u{e9} \u{c9}t\u{e9} \u{416}\u{436} Stra\u{df}e"),
        junction.clone(),
        root.join("missing").join("deeper"),
    ];
    for h in &homes {
        let created = !h.exists();
        let d = TestDaemon::start(h);
        let want = pipe_independent(h);
        assert!(
            d.pipe.eq_ignore_ascii_case(&want),
            "{}: product {} vs independent {want}",
            h.display(),
            d.pipe
        );
        let short = want.trim_start_matches(r"\\.\pipe\").to_ascii_lowercase();
        let matching: Vec<String> = svapna_pipes()
            .into_iter()
            .filter(|p| p.to_ascii_lowercase() == short)
            .collect();
        assert_eq!(matching.len(), 1, "pipe {short} not listed once");
        if created {
            assert!(h.is_dir(), "home not created");
        }
        drop(d);
    }
    assert!(pipe_independent(&junction).eq_ignore_ascii_case(&pipe_independent(&target)));
    let _ = std::fs::remove_dir(&junction);
}

/// T-P1.1-80 (a): a missing home is created with inherited folders; only the
/// token is restricted (K15).
#[tokio::test]
async fn t80_created_folders() {
    let root = TempDir::new("t80");
    let home = root.join("new-home");
    let d = TestDaemon::start(&home);
    let sid = whoami_sid();
    for dir in [home.clone(), home.join("daemon"), home.join("logs")] {
        let acl = read_access_list_of_path(&dir).expect("dir DACL");
        assert!(
            !acl.is_owner_only(&sid) && !acl.protected,
            "{} is restricted: {acl:?}",
            dir.display()
        );
    }
    let acl = read_access_list_of_path(&token_path(&home)).expect("token DACL");
    assert!(acl.is_owner_only(&sid));
    drop(d);
}

/// T-P1.1-81: each connection's client PID is logged with its connection id (S4, K25).
#[tokio::test]
async fn t81_pid_logged() {
    let home = TempDir::new("t81");
    let d = TestDaemon::start(&home.path);
    let _a = d.ready().await;
    // A child process connects too: PowerShell opens the pipe and waits.
    let pipe = d.pipe.trim_start_matches(r"\\.\pipe\").to_owned();
    let mut child = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!(
            "$p = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{pipe}', 'InOut'); $p.Connect(5000); Start-Sleep -Milliseconds 1500; $p.Dispose()"
        )])
        .spawn()
        .expect("powershell");
    let child_pid = child.id();
    let _ = child.wait();
    let me = std::process::id();
    let lines = log_lines(&home.path);
    let accepted: Vec<(u64, u64)> = lines
        .iter()
        .filter(|l| field(l, "message").and_then(Value::as_str) == Some("connection accepted"))
        .filter_map(|l| Some((field(l, "conn")?.as_u64()?, field(l, "pid")?.as_u64()?)))
        .collect();
    for pid in [u64::from(me), u64::from(child_pid)] {
        let conn = accepted.iter().find(|(_, p)| *p == pid).map(|(c, _)| *c);
        let conn = conn.unwrap_or_else(|| panic!("pid {pid} not logged: {accepted:?}"));
        if pid == u64::from(me) {
            assert!(
                lines.iter().any(|l| field(l, "dir").is_some()
                    && field(l, "conn").and_then(Value::as_u64) == Some(conn)
                    && field(l, "pid").and_then(Value::as_u64) == Some(pid)),
                "conn {conn} has no IPC lines with its pid"
            );
        }
    }
    let mut conns: Vec<u64> = accepted.iter().map(|(c, _)| *c).collect();
    let n = conns.len();
    conns.sort_unstable();
    conns.dedup();
    assert_eq!(conns.len(), n, "connection ids repeat");
}

/// T-P1.1-83: the daemon survives all clients leaving (L2).
#[tokio::test]
async fn t83_survives_disconnects() {
    let home = TempDir::new("t83");
    let mut d = TestDaemon::start(&home.path);
    let a = d.ready().await;
    let pipe = d.pipe.trim_start_matches(r"\\.\pipe\").to_owned();
    let token = d.token();
    // A process that connects, sends a hello and a half request, then is killed.
    let mut child = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!(
            "$p = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{pipe}', 'InOut'); $p.Connect(5000); $w = New-Object System.IO.StreamWriter($p); $w.Write('{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"daemon.hello\",\"params\":{{\"protocolVersion\":{PROTO},\"clientVersion\":{{\"semver\":\"{SEMVER}\",\"buildId\":\"x\"}},\"token\":\"{token}\"}}}}' + [char]10 + '{{\"jsonrpc\":\"2.0\",\"id\":2,'); $w.Flush(); Start-Sleep -Seconds 30"
        )])
        .spawn()
        .expect("powershell");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let _ = child.kill();
    let _ = child.wait();
    drop(a);
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert!(d.running());
    d.ready().await;
}

/// T-P1.1-84: the daemon is a GUI-subsystem binary and shows no window or
/// console, started by hand or by the client (L4, K23).
#[tokio::test]
async fn t84_no_window() {
    assert_eq!(
        pe_subsystem(Path::new(DAEMON_EXE)),
        2,
        "not IMAGE_SUBSYSTEM_WINDOWS_GUI"
    );
    let home = TempDir::new("t84");
    // Started from a console-attached test process with inherited stdio.
    let mut child = std::process::Command::new(DAEMON_EXE)
        .env("SVAPNA_HOME", &home.path)
        .spawn()
        .expect("spawn");
    assert!(wait_for(Duration::from_secs(10), || read_token(&home.path).is_some()));
    let pid = child.id();
    let info = powershell(&format!(
        "$p = Get-Process -Id {pid}; $c = @(Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}' | Where-Object {{ $_.Name -eq 'conhost.exe' }}).Count; \"$($p.MainWindowHandle)|$c\""
    ));
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(info, "0|0", "MainWindowHandle|conhost children");
}

/// T-P1.1-90 (a): the daemon opens no TCP or UDP endpoint (N3).
#[tokio::test]
async fn t90_no_network() {
    let home = TempDir::new("t90");
    let d = TestDaemon::start(&home.path);
    let _raw = d.ready().await;
    let pid = d.pid();
    let out = powershell(&format!(
        "$t = @(Get-NetTCPConnection -OwningProcess {pid} -ErrorAction SilentlyContinue).Count; $u = @(Get-NetUDPEndpoint -OwningProcess {pid} -ErrorAction SilentlyContinue).Count; \"$t|$u\""
    ));
    assert_eq!(out, "0|0", "TCP|UDP endpoints owned by the daemon");
}
