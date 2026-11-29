//! The P1.5 crash harness (W18), written by the P1.5 test agent: a test
//! binary that `cargo test` runs on its own and that does nothing then. The
//! P1.5 crash tests (`tests/p1_5/crash.rs`) copy it as `svapna-daemon.exe`
//! and run it with `SVAPNA_TEST_DAEMON_ROLE=scripted`: a real daemon process
//! for `SVAPNA_HOME`, built with the test-only constructor, an in-memory key
//! store holding `SVAPNA_TEST_KEY` and a transport that replays
//! `<SVAPNA_HOME>\standin-script.json` (an array of replies, each
//! `{ status, steps: [{ chunk } | { waitMs } | { hang: true } | { fail:
//! true } | { gate: "<name>" }] }`, a gate waiting for
//! `<SVAPNA_HOME>\control\<name>`), appending each request's path to
//! `<SVAPNA_HOME>\standin-requests.log`. It never builds the real transport
//! or the Credential Manager store; the test kills it. It is its own binary
//! so the P1.1 stand-in stays small (it links the whole daemon).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

#[test]
fn crash_stand_in() {
    let exe = std::env::current_exe().expect("current exe");
    let name = exe
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().to_ascii_lowercase());
    if name == "svapna-daemon.exe"
        && std::env::var("SVAPNA_TEST_DAEMON_ROLE").as_deref() == Ok("scripted")
    {
        scripted();
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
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

use std::collections::VecDeque;

use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    GeminiOptions, HttpRequest, HttpResponse, Jitter, KeyStore as _, MemoryKeyStore, ResponseBody,
    TokioClock, Transport, TransportError,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestParts};

struct NoJitter;

impl Jitter for NoJitter {
    fn sample(&self, _max: f64) -> f64 {
        0.0
    }
}

/// Replies from the script file, in order; an empty script refuses.
struct Scripted {
    replies: Mutex<VecDeque<Value>>,
    log: PathBuf,
    control: PathBuf,
}

impl Transport for Scripted {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        append(&self.log, &request.path);
        let control = self.control.clone();
        let reply = self
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front();
        Box::pin(async move {
            let Some(reply) = reply else {
                return Err(TransportError::Connect);
            };
            let steps: VecDeque<Value> = reply["steps"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into();
            Ok(HttpResponse {
                status: u16::try_from(reply["status"].as_u64().unwrap_or(200)).unwrap_or(200),
                headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
                body: Box::new(ScriptedBody { steps, control }),
            })
        })
    }
}

struct ScriptedBody {
    steps: VecDeque<Value>,
    control: PathBuf,
}

impl ResponseBody for ScriptedBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            loop {
                let Some(step) = self.steps.pop_front() else {
                    return Ok(None);
                };
                if let Some(c) = step["chunk"].as_str() {
                    return Ok(Some(c.as_bytes().to_vec()));
                }
                if let Some(ms) = step["waitMs"].as_u64() {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                } else if let Some(gate) = step["gate"].as_str() {
                    // P1.6 e2e: a step that waits until the test writes `<SVAPNA_HOME>\control\<gate>`.
                    while !self.control.join(gate).exists() {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                } else if step["hang"] == true {
                    std::future::pending::<()>().await;
                } else if step["fail"] == true {
                    return Err(TransportError::Io);
                }
            }
        })
    }
}

fn scripted() -> ! {
    let home = PathBuf::from(std::env::var_os("SVAPNA_HOME").expect("SVAPNA_HOME"));
    let script: Vec<Value> = std::fs::read_to_string(home.join("standin-script.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let key = std::env::var("SVAPNA_TEST_KEY").unwrap_or_else(|_| "standin-test-key".to_owned());
    runtime().block_on(async move {
        let keys = MemoryKeyStore::new();
        let entry = svapna_daemon_lib::gemini_entry(&home).expect("entry");
        // P1.6 e2e: `SVAPNA_TEST_KEY=none` starts with an empty key store.
        if key != "none" {
            keys.set(&entry, &svapna_protocol::Secret::new(key))
                .expect("key");
        }
        let transport = Scripted {
            replies: Mutex::new(script.into()),
            log: home.join("standin-requests.log"),
            control: home.join("control"),
        };
        let daemon = TestDaemon::start(
            &home,
            TestParts {
                keys: Arc::new(keys),
                transport: Arc::new(transport),
                clock: Arc::new(TokioClock::new()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: None,
                tool_hook: None,
            },
        )
        .expect("start");
        while daemon.is_running() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    std::process::exit(0);
}
