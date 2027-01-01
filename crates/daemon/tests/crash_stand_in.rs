//! The P1.5 crash harness (W18): `tests/p1_5/crash.rs` runs a copy as a scripted real daemon process; alone it does nothing.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use svapna_store::{Clock as _, SystemClock};

#[path = "a3/book.rs"]
mod book;
#[path = "../../agent/tests/look/fingerprint.rs"]
mod fingerprint;
#[expect(
    dead_code,
    reason = "the limits are read by the live sender's own tests"
)]
#[path = "look/live.rs"]
mod live;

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

use svapna_agent::auto::{AutoBook, AutoSeams};
use svapna_daemon_lib::AutoSetup;
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::gemini::ENDPOINT;
use svapna_daemon_lib::provider::{
    GeminiOptions, HttpRequest, HttpResponse, Jitter, KeyStore as _, MemoryKeyStore,
    ReqwestTransport, ResponseBody, TokioClock, Transport, TransportError,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_store::seams::{Fault, FileStep, Hooked, on_file_steps};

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
        // A3 kills: a reply that names its request's path answers no other request.
        let path = reply.as_ref().and_then(|r| r["path"].as_str());
        let fits = path.is_none_or(|p| p == request.path);
        if !fits {
            append(&self.log, &format!("WRONG {}", request.path));
        }
        Box::pin(async move {
            let Some(reply) = reply.filter(|_| fits) else {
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

/// The run's folders by their marks, from the file `SVAPNA_TEST_MARKS` names.
fn marks() -> live::Marks {
    let file = std::env::var_os("SVAPNA_TEST_MARKS")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let pairs = file.iter().filter_map(Value::as_object).flatten();
    live::Marks::new(
        pairs
            .filter_map(|(mark, folder)| Some((mark.clone(), folder.as_str()?.to_owned())))
            .collect(),
    )
}

/// This PC's time, since the $2 count for its calendar month (EL14).
fn local_time() -> String {
    let now = std::time::SystemTime::now();
    let offset = i64::from(SystemClock.local_offset_seconds(now));
    let shift = Duration::from_secs(offset.unsigned_abs());
    let (sign, here) = if offset < 0 {
        ('-', now - shift)
    } else {
        ('+', now + shift)
    };
    let minutes = offset.unsigned_abs() / 60;
    format!(
        "{}{sign}{:02}:{:02}",
        svapna_store::rfc3339_utc(here).trim_end_matches('Z'),
        minutes / 60,
        minutes % 60
    )
}

/// EL12: the live sender and its key, only when `SVAPNA_TEST_LIVE` names a task's file; the key comes over the standard input, so no environment holds it.
fn live_parts(home: &Path) -> Result<Option<(live::Live<ReqwestTransport>, String)>, String> {
    let Some(file) = std::env::var_os("SVAPNA_TEST_LIVE") else {
        return Ok(None);
    };
    if std::env::var_os("CI").is_some() {
        return Err("the live mode never runs with CI set".to_owned());
    }
    let mut key = String::new();
    std::io::stdin()
        .read_line(&mut key)
        .map_err(|_| "no key on the standard input".to_owned())?;
    let key = key.trim().to_owned();
    if key.is_empty() {
        return Err("no key on the standard input".to_owned());
    }
    let task: Value = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("the task's file can't be read")?;
    let text = |name: &str| {
        task[name]
            .as_str()
            .map(str::to_owned)
            .ok_or(format!("the task's file has no '{name}'"))
    };
    let ledger = live::Ledger::open(
        Path::new(&text("list")?),
        &text("run")?,
        &text("task")?,
        Box::new(local_time),
    )?;
    let of = |name: &str| std::env::var(name).unwrap_or_default();
    let task = live::Task {
        ledger,
        marks: marks(),
        saved: home.join("live-answers.json"),
        fingerprint: fingerprint::todays(),
        secrets: vec![
            ("the key", key.clone()),
            ("the user's name", of("USERNAME")),
            ("the computer's name", of("COMPUTERNAME")),
        ],
    };
    Ok(Some((
        live::Live::new(ReqwestTransport::new(ENDPOINT), task),
        key,
    )))
}

/// A3 kills: with `SVAPNA_TEST_STOP_AT` as `before <type>` or `after <type>`, stops for good at that record of a chat's messages and says so.
fn stop_at(home: &Path) -> Option<Hooked> {
    let at = std::env::var("SVAPNA_TEST_STOP_AT").ok()?;
    let (when, kind) = at.split_once(' ').expect("before or after a type");
    let (after, kind) = (when == "after", kind.to_owned());
    let hook = move |file: &Path, step: FileStep<'_>| -> Option<Fault> {
        let line = match step {
            FileStep::Write(line) if !after => line,
            FileStep::Written(line) if after => line,
            _ => return None,
        };
        let record: Value = serde_json::from_slice(line).unwrap_or_default();
        if file.ends_with("messages.jsonl") && record["type"] == kind.as_str() {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "stopped {at}");
            let _ = out.flush();
            loop {
                std::thread::park();
            }
        }
        None
    };
    Some(on_file_steps(home, Box::new(hook)))
}

/// A3 kills: once `control\book` is there, writes the live task book to `standin-book.json`.
fn give_book(home: &Path, live: &Mutex<Option<AutoBook>>) {
    let asked = home.join("control").join("book");
    if !asked.exists() {
        return;
    }
    let live = live
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(live) = live.as_ref() {
        let whole = home.join("standin-book.json");
        let part = home.join("standin-book.part");
        let _ = std::fs::write(&part, book::fields(live).to_string());
        let _ = std::fs::rename(&part, &whole);
        let _ = std::fs::remove_file(&asked);
    }
}

fn scripted() -> ! {
    let home = PathBuf::from(std::env::var_os("SVAPNA_HOME").expect("SVAPNA_HOME"));
    let marks = marks();
    let script: Vec<Value> = std::fs::read_to_string(home.join("standin-script.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .map_or_else(Vec::new, |script| live::replayed(script, &marks));
    let mut key =
        std::env::var("SVAPNA_TEST_KEY").unwrap_or_else(|_| "standin-test-key".to_owned());
    let live = live_parts(&home).unwrap_or_else(|why| {
        let _ = std::fs::write(home.join("live-stop.txt"), &why);
        eprintln!("{why}");
        std::process::exit(3)
    });
    if let Some((_, real)) = &live {
        key.clone_from(real);
    }
    runtime().block_on(async move {
        let keys = MemoryKeyStore::new();
        let entry = svapna_daemon_lib::gemini_entry(&home).expect("entry");
        // P1.6 e2e: `SVAPNA_TEST_KEY=none` starts with an empty key store.
        if key != "none" {
            keys.set(&entry, &svapna_protocol::Secret::new(key))
                .expect("key");
        }
        let transport: Arc<dyn Transport> = match live {
            Some((live, _)) => Arc::new(live),
            None => Arc::new(Scripted {
                replies: Mutex::new(script.into()),
                log: home.join("standin-requests.log"),
                control: home.join("control"),
            }),
        };
        // End look EL4: copies outside the data folder, as in the real app, or the read tools refuse them.
        let clones =
            std::env::var_os("SVAPNA_TEST_CLONES").map_or_else(|| home.join("svwt"), PathBuf::from);
        let _stop = stop_at(&home);
        let live_book: Arc<Mutex<Option<AutoBook>>> = Arc::default();
        let daemon = TestDaemon::start_with_options(
            &home,
            TestParts {
                keys: Arc::new(keys),
                transport,
                clock: Arc::new(TokioClock::new()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: None,
                tool_hook: None,
            },
            TestOptions {
                clones_root: Some(clones),
                auto: Some(AutoSetup {
                    elevated: Some(false),
                    seams: AutoSeams {
                        live_book: Some(Arc::clone(&live_book)),
                        ..AutoSeams::default()
                    },
                    ..AutoSetup::default()
                }),
                ..TestOptions::default()
            },
        )
        .expect("start");
        while daemon.is_running() {
            give_book(&home, &live_book);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    std::process::exit(0);
}
