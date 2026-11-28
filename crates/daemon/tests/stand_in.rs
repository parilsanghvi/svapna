//! A stand-in process for the P1.1 integration tests (`tests/p1_1`). Run by
//! `cargo test` on its own it does nothing. The P1.1 tests copy this binary
//! and run it in one of these roles:
//!
//! - as `client.exe` (any name but `svapna-daemon.exe`), with
//!   `SVAPNA_TEST_RESULT` set: the `ClientExe` of the test cases. It calls
//!   `ipc::connect_or_start` with the client version from
//!   `SVAPNA_TEST_CLIENT_VERSION` (`semver|buildId`, default: this build) and
//!   writes the outcome as JSON to the `SVAPNA_TEST_RESULT` file;
//! - as `svapna-daemon.exe` with `SVAPNA_TEST_DAEMON_ROLE=fake-older`: a fake
//!   daemon reporting an older idle build, recording every method it gets in
//!   `<SVAPNA_HOME>\standin-methods.log`;
//! - as `svapna-daemon.exe` otherwise: the Decoy. It writes a marker file
//!   next to itself and exits 1.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_ipc::{ClientConfig, ConnectNotice, CurrentUserOwnerCheck, connect_or_start};
use svapna_protocol::BuildVersion;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::windows::named_pipe::ServerOptions;

#[test]
fn stand_in() {
    let exe = std::env::current_exe().expect("current exe");
    let name = exe
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().to_ascii_lowercase());
    if name == "svapna-daemon.exe" {
        match std::env::var("SVAPNA_TEST_DAEMON_ROLE").as_deref() {
            Ok("fake-older") => fake_older(),
            _ => decoy(&exe),
        }
    }
    if let Some(result) = std::env::var_os("SVAPNA_TEST_RESULT") {
        client(&PathBuf::from(result));
    }
}

fn decoy(exe: &Path) -> ! {
    let dir = exe.parent().expect("exe dir");
    let marker = dir.join(format!("decoy-ran.{}.marker", std::process::id()));
    let _ = std::fs::write(marker, b"decoy");
    std::process::exit(1);
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

fn client(result_file: &Path) -> ! {
    let version = std::env::var("SVAPNA_TEST_CLIENT_VERSION")
        .ok()
        .map_or_else(
            || BuildVersion {
                semver: env!("CARGO_PKG_VERSION").to_owned(),
                build_id: env!("SVAPNA_BUILD_ID").to_owned(),
            },
            |v| {
                let (semver, build) = v.split_once('|').unwrap_or((v.as_str(), ""));
                BuildVersion {
                    semver: semver.to_owned(),
                    build_id: build.to_owned(),
                }
            },
        );
    if let Some(trace) = std::env::var_os("SVAPNA_TEST_TRACE_FILE") {
        let file = std::fs::File::create(trace).expect("trace file");
        let _ = tracing_subscriber::fmt()
            .with_writer(Mutex::new(file))
            .with_max_level(tracing::Level::TRACE)
            .try_init();
    }
    let mut config = ClientConfig::new(version.clone());
    config.owner_check = Arc::new(CurrentUserOwnerCheck);
    let outcome = runtime().block_on(connect_or_start(config));
    let (value, code) = match outcome {
        Ok(conn) => (
            json!({ "ok": {
                "daemon": serde_json::to_value(&conn.daemon).unwrap_or(Value::Null),
                "notice": conn.notice.map(|n| match n { ConnectNotice::OlderDaemonBusy => "OlderDaemonBusy" }),
                "clientVersion": serde_json::to_value(&version).unwrap_or(Value::Null),
            }}),
            0,
        ),
        Err(e) => {
            let debug = format!("{e:?}");
            let variant: String = debug
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            (json!({ "err": variant, "display": e.to_string() }), 3)
        }
    };
    let _ = std::fs::write(result_file, value.to_string());
    let _ = std::io::stdout().flush();
    if std::env::var_os("SVAPNA_TEST_CLIENT_HOLD").is_some() {
        std::thread::sleep(Duration::from_secs(60));
    }
    std::process::exit(code);
}

/// A fake daemon that reports an older, idle build (T-P1.1-38).
fn fake_older() -> ! {
    let home = PathBuf::from(std::env::var_os("SVAPNA_HOME").expect("SVAPNA_HOME"));
    let pipe = svapna_ipc::home::pipe_name_for_home(&home).expect("pipe name");
    let record = home.join("standin-methods.log");
    let code = runtime().block_on(async move {
        let Ok(mut server) = ServerOptions::new().first_pipe_instance(true).create(&pipe) else {
            return 2;
        };
        let _ = std::fs::create_dir_all(home.join("daemon"));
        let _ = std::fs::write(home.join("daemon").join("token"), "standin-token");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        loop {
            let accepted = tokio::time::timeout_at(deadline, server.connect()).await;
            if !matches!(accepted, Ok(Ok(()))) {
                return 0;
            }
            let Ok(next) = ServerOptions::new().create(&pipe) else {
                return 1;
            };
            let conn = std::mem::replace(&mut server, next);
            let (read, mut write) = tokio::io::split(conn);
            let mut lines = BufReader::new(read).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let method = msg["method"].as_str().unwrap_or("").to_owned();
                append(&record, &format!("{method} {}", msg["params"]["reason"]));
                let id = msg["id"].clone();
                let (reply, exit) = match method.as_str() {
                    "daemon.hello" => (
                        json!({ "jsonrpc": "2.0", "id": id, "result": {
                            "protocolVersion": svapna_protocol::PROTOCOL_VERSION,
                            "daemonVersion": { "semver": "0.0.0-alpha", "buildId": "standin" },
                            "runningTasks": 0 } }),
                        false,
                    ),
                    "daemon.shutdown" => (json!({ "jsonrpc": "2.0", "id": id, "result": {} }), true),
                    _ => (
                        json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Method not found" } }),
                        false,
                    ),
                };
                let mut bytes = reply.to_string().into_bytes();
                bytes.push(b'\n');
                let _ = write.write_all(&bytes).await;
                let _ = write.flush().await;
                if exit {
                    let _ = std::fs::remove_file(home.join("daemon").join("token"));
                    return 0;
                }
            }
        }
    });
    std::process::exit(code);
}

fn append(path: &Path, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}
