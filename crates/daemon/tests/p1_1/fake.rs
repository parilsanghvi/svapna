//! `FakeDaemon`: a test-owned pipe server on the computed pipe name of a temp
//! home (K24). It answers `daemon.hello` and `daemon.shutdown` as configured
//! and records everything it receives.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::support::{PROTO, pipe_for, version};

/// How the fake answers `daemon.hello`.
#[derive(Clone)]
pub enum HelloMode {
    /// Success with this protocol version, daemon version and task count.
    Ready(u32, Value, u32),
    /// -32003 with this data (protocolVersion, daemonVersion, runningTasks).
    Mismatch(u32, Value, u32),
}

/// How the fake answers `daemon.shutdown` with `replace`.
#[derive(Clone, Copy)]
pub enum ReplaceMode {
    /// `{}`, then stop serving after the delay.
    AcceptStop(Duration),
    /// -32005.
    Refuse,
    /// `{}` but keep serving.
    AcceptStay,
}

/// What the fake does with other requests after the handshake.
#[derive(Clone)]
pub enum OtherMode {
    /// -32601.
    NotFound,
    /// Collect this many requests, push the notifications, then answer them
    /// in reverse order with `{"echo": <params>}` (T-P1.1-87).
    EchoReversed(usize, Vec<Value>),
    /// Close the connection on the first such request (T-P1.1-88).
    Drop,
}

#[derive(Clone)]
pub struct FakeConfig {
    pub hello: HelloMode,
    pub replace: ReplaceMode,
    pub other: OtherMode,
}

impl FakeConfig {
    pub fn ready(semver: &str, build: &str, tasks: u32) -> Self {
        Self {
            hello: HelloMode::Ready(PROTO, version(semver, build), tasks),
            replace: ReplaceMode::AcceptStop(Duration::ZERO),
            other: OtherMode::NotFound,
        }
    }

    pub fn mismatch(proto: u32, semver: &str, build: &str, tasks: u32) -> Self {
        Self {
            hello: HelloMode::Mismatch(proto, version(semver, build), tasks),
            replace: ReplaceMode::AcceptStop(Duration::ZERO),
            other: OtherMode::NotFound,
        }
    }
}

/// One thing the fake saw.
#[derive(Debug, Clone)]
pub enum Event {
    Connected,
    /// A request or notification: method, params.
    Message(String, Value),
    /// Bytes arrived after a -32003 reply on that connection.
    BytesAfterMismatch,
    /// The client closed; time since the -32003 reply, if there was one.
    Closed(Option<Duration>),
    Stopped(Instant),
}

pub struct FakeDaemon {
    pub events: Arc<Mutex<Vec<Event>>>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl FakeDaemon {
    /// Starts serving the pipe of `home` and writes a token file.
    pub fn start(home: &Path, config: FakeConfig) -> Self {
        let pipe = pipe_for(home);
        std::fs::create_dir_all(home.join("daemon")).expect("daemon dir");
        std::fs::write(home.join("daemon").join("token"), "fake-token").expect("token");
        let first = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&pipe)
            .expect("fake pipe");
        let events = Arc::new(Mutex::new(Vec::new()));
        let (stop, stopped) = watch::channel(false);
        let task = tokio::spawn(serve(
            first,
            pipe,
            config,
            Arc::clone(&events),
            stop.clone(),
            stopped,
            home.join("daemon").join("token"),
        ));
        Self { events, stop, task }
    }

    pub fn events(&self) -> Vec<Event> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Methods received, in order.
    pub fn methods(&self) -> Vec<String> {
        self.events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Message(m, _) => Some(m),
                _ => None,
            })
            .collect()
    }

    /// Params of every `daemon.shutdown` received.
    pub fn shutdowns(&self) -> Vec<Value> {
        self.events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Message(m, p) if m == "daemon.shutdown" => Some(p),
                _ => None,
            })
            .collect()
    }

    pub fn connections(&self) -> usize {
        self.events()
            .iter()
            .filter(|e| matches!(e, Event::Connected))
            .count()
    }

    pub fn stopped_at(&self) -> Option<Instant> {
        self.events().into_iter().find_map(|e| match e {
            Event::Stopped(t) => Some(t),
            _ => None,
        })
    }
}

impl Drop for FakeDaemon {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        self.task.abort();
    }
}

fn push(events: &Arc<Mutex<Vec<Event>>>, e: Event) {
    events
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(e);
}

async fn serve(
    mut listening: NamedPipeServer,
    pipe: String,
    config: FakeConfig,
    events: Arc<Mutex<Vec<Event>>>,
    stop: watch::Sender<bool>,
    mut stopped: watch::Receiver<bool>,
    token: std::path::PathBuf,
) {
    let mut conns = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            r = listening.connect() => {
                if r.is_err() { break; }
                let Ok(next) = ServerOptions::new().create(&pipe) else { break };
                let conn = std::mem::replace(&mut listening, next);
                push(&events, Event::Connected);
                conns.spawn(connection(conn, config.clone(), Arc::clone(&events), stop.clone()));
            }
            _ = stopped.changed() => break,
        }
    }
    drop(listening);
    conns.abort_all();
    while conns.join_next().await.is_some() {}
    let _ = std::fs::remove_file(token);
    push(&events, Event::Stopped(Instant::now()));
}

async fn send(w: &mut WriteHalf<NamedPipeServer>, v: &Value) {
    let mut b = v.to_string().into_bytes();
    b.push(b'\n');
    let _ = w.write_all(&b).await;
    let _ = w.flush().await;
}

async fn next_line(r: &mut ReadHalf<NamedPipeServer>, buf: &mut Vec<u8>) -> Result<String, usize> {
    loop {
        if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            return Ok(String::from_utf8_lossy(&line[..line.len() - 1]).to_string());
        }
        let mut chunk = vec![0u8; 64 * 1024];
        match r.read(&mut chunk).await {
            Ok(0) | Err(_) => return Err(buf.len()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

async fn connection(
    conn: NamedPipeServer,
    config: FakeConfig,
    events: Arc<Mutex<Vec<Event>>>,
    stop: watch::Sender<bool>,
) {
    let (mut reader, mut w) = tokio::io::split(conn);
    let mut buf = Vec::new();
    let mut mismatch_at: Option<Instant> = None;
    let mut collected: Vec<(Value, Value)> = Vec::new();
    loop {
        let line = match next_line(&mut reader, &mut buf).await {
            Ok(line) => line,
            Err(left) => {
                if mismatch_at.is_some() && left > 0 {
                    push(&events, Event::BytesAfterMismatch);
                }
                push(&events, Event::Closed(mismatch_at.map(|t| t.elapsed())));
                return;
            }
        };
        if mismatch_at.is_some() {
            push(&events, Event::BytesAfterMismatch);
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let method = msg["method"].as_str().unwrap_or("").to_owned();
        push(
            &events,
            Event::Message(method.clone(), msg["params"].clone()),
        );
        let id = msg["id"].clone();
        match method.as_str() {
            "daemon.hello" => match &config.hello {
                HelloMode::Ready(proto, ver, tasks) => {
                    send(
                        &mut w,
                        &json!({ "jsonrpc": "2.0", "id": id, "result": {
                        "protocolVersion": proto, "daemonVersion": ver, "runningTasks": tasks } }),
                    )
                    .await;
                }
                HelloMode::Mismatch(proto, ver, tasks) => {
                    send(&mut w, &json!({ "jsonrpc": "2.0", "id": id, "error": {
                        "code": -32003, "message": "Protocol version mismatch",
                        "data": { "protocolVersion": proto, "daemonVersion": ver, "runningTasks": tasks } } })).await;
                    mismatch_at = Some(Instant::now());
                }
            },
            "daemon.shutdown" => match config.replace {
                ReplaceMode::AcceptStop(delay) => {
                    send(&mut w, &json!({ "jsonrpc": "2.0", "id": id, "result": {} })).await;
                    let stop = stop.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(delay).await;
                        let _ = stop.send(true);
                    });
                }
                ReplaceMode::AcceptStay => {
                    send(&mut w, &json!({ "jsonrpc": "2.0", "id": id, "result": {} })).await;
                }
                ReplaceMode::Refuse => {
                    send(
                        &mut w,
                        &json!({ "jsonrpc": "2.0", "id": id, "error": {
                        "code": -32005, "message": "Replace refused" } }),
                    )
                    .await;
                }
            },
            _ => match &config.other {
                OtherMode::NotFound => {
                    send(
                        &mut w,
                        &json!({ "jsonrpc": "2.0", "id": id, "error": {
                        "code": -32601, "message": "Method not found" } }),
                    )
                    .await;
                }
                OtherMode::Drop => return,
                OtherMode::EchoReversed(n, notes) => {
                    collected.push((id, msg["params"].clone()));
                    if collected.len() == *n {
                        for (i, (id, params)) in collected.drain(..).rev().enumerate() {
                            if let Some(note) = notes.get(i) {
                                send(&mut w, note).await;
                            }
                            send(&mut w, &json!({ "jsonrpc": "2.0", "id": id, "result": { "echo": params } })).await;
                        }
                    }
                }
            },
        }
    }
}
