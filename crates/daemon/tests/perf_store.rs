//! Perf probe for the chat store at scale (ignored, prints, asserts nothing): build `crash_stand_in` once, then `cargo test --release -p svapna-daemon --test perf_store -- --ignored --nocapture`; env `SVAPNA_PROBE_CHATS` (50), `SVAPNA_PROBE_MB` (300) and `SVAPNA_PROBE_RUNS` (3).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "a probe turns byte and millisecond counts into floats and prints rows; one function per phase"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "each probe uses part of the harness")]
#[path = "p1_5/h.rs"]
mod h;
#[expect(dead_code, reason = "each probe uses part of the harness")]
#[path = "p1_4/support.rs"]
mod support;

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use svapna_protocol::BuildVersion;
use svapna_store::{ChatId, ProjectId, Store};

use support::{Client, PROTO, Reply, Root, Step, say};

const MB: usize = 1024 * 1024;

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

// ------------------------------------------------------------ seeding

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const WORDS: &[&str] = &[
    "fn",
    "let",
    "self",
    "store",
    "chat",
    "record",
    "pub",
    "struct",
    "impl",
    "return",
    "match",
    "Some(",
    "None",
    "Ok(())",
    "&mut",
    "String",
    "Vec<u8>",
    "the",
    "file",
    "reads",
    "and",
    "writes",
    "\"messages.jsonl\"",
    "path",
    "// check",
    "{",
    "}",
    "=>",
    "->",
    "async",
    "await",
    "result",
    "caf\u{e9}",
    "\u{2192}",
    "line",
    "error",
    "folder",
    "c:\\work\\src",
    "use",
    "mod",
    "tests",
];

/// About `n` bytes of source-like text, with newlines, tabs, quotes and non-ASCII so JSON escaping runs.
fn prose(rng: &mut Rng, n: usize) -> String {
    let mut out = String::with_capacity(n + 32);
    while out.len() < n {
        out.push_str(WORDS[rng.below(WORDS.len())]);
        match rng.below(14) {
            0 => out.push_str("\n    "),
            1 => out.push_str(";\n"),
            2 => out.push('\t'),
            _ => out.push(' '),
        }
    }
    out
}

fn id(kind: u64, n: u64) -> String {
    format!("{kind:08x}-0000-7000-8000-{n:012x}")
}

struct Files {
    messages: std::io::BufWriter<std::fs::File>,
    tasks: std::io::BufWriter<std::fs::File>,
    log: std::io::BufWriter<std::fs::File>,
    seq: u64,
    bytes: usize,
}

impl Files {
    fn open(dir: &Path) -> Self {
        let make = |name: &str| {
            std::io::BufWriter::with_capacity(
                1 << 20,
                std::fs::File::create(dir.join(name)).expect("create"),
            )
        };
        Self {
            messages: make("messages.jsonl"),
            tasks: make("tasks.jsonl"),
            log: make("log.jsonl"),
            seq: 0,
            bytes: 0,
        }
    }

    fn message(&mut self, mut record: Value) -> u64 {
        self.seq += 1;
        record["seq"] = json!(self.seq);
        record["v"] = json!(1);
        let line = format!("{record}\n");
        self.bytes += line.len();
        self.messages.write_all(line.as_bytes()).expect("write");
        self.seq
    }

    fn plain(w: &mut std::io::BufWriter<std::fs::File>, mut record: Value) {
        record["v"] = json!(1);
        writeln!(w, "{record}").expect("write");
    }
}

/// One user turn as the run loop stores it (the shapes of reference run RA): a prompt, a text part with two tool calls and their results, then a final text part.
fn turn(f: &mut Files, rng: &mut Rng, chat_n: u64, turn_n: u64) {
    let base = chat_n * 1_000_000 + turn_n * 10;
    let task = id(1, base);
    let (m1, m2) = (id(2, base), id(2, base + 1));
    let (c1, c2) = (
        format!("call_{}", id(3, base)),
        format!("call_{}", id(3, base + 1)),
    );
    let at = format!(
        "2026-12-10T10:{:02}:{:02}.000Z",
        (turn_n / 60) % 60,
        turn_n % 60
    );
    let prompt = {
        let n = 200 + rng.below(400);
        prose(rng, n)
    };
    let user_seq = f.message(json!({
        "type": "userMessage", "messageId": id(4, base), "author": "user",
        "spans": [{ "origin": "typed", "text": prompt }],
    }));
    Files::plain(
        &mut f.tasks,
        json!({ "model": "gemini-4-hydrogen", "requestSeq": user_seq, "startedAt": at, "systemPromptVersion": 4, "taskId": task }),
    );
    f.message(json!({ "type": "taskState", "state": "running", "taskId": task }));
    f.message(json!({ "type": "messageStarted", "messageId": m1, "role": "model" }));
    let mut part = String::new();
    for _ in 0..3 + rng.below(6) {
        let n = 1_000 + rng.below(500);
        let delta = prose(rng, n);
        f.message(json!({ "type": "textDelta", "messageId": m1, "partIndex": 0, "text": delta }));
        part.push_str(&delta);
    }
    f.message(json!({ "type": "partEnd", "messageId": m1, "partIndex": 0, "text": part }));
    let path = format!("src/module{}.rs", rng.below(200));
    f.message(json!({ "type": "toolCall", "messageId": m1, "partIndex": 1, "callId": c1, "name": "list", "args": {} }));
    f.message(json!({ "type": "toolCall", "messageId": m1, "partIndex": 2, "callId": c2, "name": "read_file", "args": { "path": path } }));
    f.message(json!({ "type": "messageEnded", "messageId": m1, "finishReason": "STOP" }));
    let read_size = 3_000 + rng.below(6_000);
    for (call, name, size, display) in [
        (&c1, "list", 600, "list . (40 entries)"),
        (&c2, "read_file", read_size, "read file (200 lines)"),
    ] {
        let output = prose(rng, size);
        f.message(json!({
            "type": "toolResult", "callId": call, "name": name, "outcome": "ok",
            "display": display, "modelCopy": { "type": "ok", "output": output },
        }));
        Files::plain(
            &mut f.log,
            json!({ "type": "permission", "callId": call, "taskId": task, "decision": "allow", "fullyParsed": null, "reasons": ["insideWorkspace"], "ruleIds": ["builtin:read-inside"] }),
        );
        Files::plain(
            &mut f.log,
            json!({ "type": "toolCall", "callId": call, "taskId": task, "name": name, "args": {}, "durationMs": 2, "outcome": "ok", "startedAt": at, "fullResult": output }),
        );
    }
    for m in [&m1, &m2] {
        Files::plain(
            &mut f.log,
            json!({
                "type": "modelCall", "messageId": m, "taskId": task, "model": "gemini-4-hydrogen",
                "modelVersion": "gemini-4-hydrogen-001", "attempts": 1, "endedWith": "STOP", "startedAt": at,
                "usage": { "cachedInputTokens": 0, "complete": true, "inputTokens": 900, "outputTokens": 400, "totalTokens": 1300 },
            }),
        );
    }
    f.message(json!({ "type": "messageStarted", "messageId": m2, "role": "model" }));
    let mut part = String::new();
    for _ in 0..3 + rng.below(6) {
        let n = 1_000 + rng.below(500);
        let delta = prose(rng, n);
        f.message(json!({ "type": "textDelta", "messageId": m2, "partIndex": 0, "text": delta }));
        part.push_str(&delta);
    }
    f.message(json!({ "type": "partEnd", "messageId": m2, "partIndex": 0, "text": part }));
    f.message(json!({ "type": "messageEnded", "messageId": m2, "finishReason": "STOP" }));
    f.message(json!({ "type": "taskState", "state": "waiting", "taskId": task }));
}

/// One chat's files, about `target` bytes of messages; `bring` 1 to 4 adds a brought-back or held task record (even: its event is stored too, odd: only the task record, which start-up repair completes), 0 adds none.
fn fill_chat(dir: &Path, chat_n: u64, target: usize, bring: usize) -> u64 {
    let mut f = Files::open(dir);
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (chat_n + 1).wrapping_mul(0x0100_0000_01B3));
    let mut turn_n = 0;
    let mut bring_done = bring == 0;
    while f.bytes < target || turn_n < 2 {
        turn(&mut f, &mut rng, chat_n, turn_n);
        turn_n += 1;
        if !bring_done && f.bytes >= target / 2 {
            bring_done = true;
            let ids = json!([id(1, chat_n * 1_000_000 + (turn_n - 1) * 10)]);
            let held = bring >= 3;
            let task_record = if held {
                json!({ "type": "bringBackHeld", "taskIds": ids, "reason": "changedSince", "paths": ["src/a.rs"], "at": "2026-12-10T10:30:00.000Z" })
            } else {
                json!({ "type": "broughtBack", "taskIds": ids, "branch": "main", "paths": ["src/a.rs", "src/b.rs"], "hashes": { "src/a.rs": "0a1b", "src/b.rs": null }, "at": "2026-12-10T10:30:00.000Z" })
            };
            Files::plain(&mut f.tasks, task_record);
            if bring.is_multiple_of(2) {
                f.message(if held {
                    json!({ "type": "taskBringBackHeld", "taskIds": ids, "reason": "changedSince", "paths": ["src/a.rs"] })
                } else {
                    json!({ "type": "taskBroughtBack", "taskIds": ids, "paths": ["src/a.rs", "src/b.rs"], "branch": "main" })
                });
            }
        }
    }
    for w in [&mut f.messages, &mut f.tasks, &mut f.log] {
        w.flush().expect("flush");
    }
    f.seq
}

fn copy_dir(from: &Path, to: &Path) {
    if !from.exists() {
        return;
    }
    std::fs::create_dir_all(to).expect("dir");
    for e in std::fs::read_dir(from)
        .expect("read")
        .filter_map(Result::ok)
    {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).expect("copy");
        }
    }
}

fn dir_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| {
            let p = e.path();
            if p.is_dir() {
                dir_bytes(&p)
            } else {
                e.metadata().map_or(0, |m| m.len())
            }
        })
        .sum()
}

struct Seed {
    home: Root,
    big: String,
    big_seq: u64,
    messages_bytes: u64,
    big_bytes: u64,
    home_bytes: u64,
    scan_ms: f64,
}

/// A home of `chats` chats made through the store's `create_chat`, their files written in the store's line format and read back through `scan_messages`.
fn seed_home(r: &h::Ref, chats: usize, total_mb: usize) -> Seed {
    let home = Root::new("probe-seed");
    for sub in ["usage", "projects"] {
        copy_dir(&r.home.path.join(sub), &home.path.join(sub));
    }
    let ref_meta: Value = serde_json::from_str(
        &std::fs::read_to_string(r.dir().join("meta.json")).expect("ref meta"),
    )
    .expect("ref meta json");
    let project = ProjectId::parse(ref_meta["projectId"].as_str().expect("project")).expect("id");
    let folder = ref_meta["folder"].as_str().expect("folder").to_owned();
    let store = Store::open(&home.path);
    let total = total_mb * MB;
    let big_target = if chats > 1 { total / 6 } else { total };
    let small_target = if chats > 1 {
        (total - big_target) / (chats - 1)
    } else {
        0
    };
    let mut big: Option<(ChatId, u64)> = None;
    let mut messages_bytes = 0;
    let mut big_bytes = 0;
    for n in 0..chats {
        let meta = store.create_chat(&project, &folder).expect("create chat");
        let dir = home.path.join("chats").join(meta.chat_id.as_str());
        let target = if n == 0 { big_target } else { small_target };
        let last = fill_chat(&dir, n as u64, target, n % 5);
        let mut m: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).expect("meta"))
                .expect("meta json");
        m["lastSeq"] = json!(last);
        m["title"] = json!("hi");
        m["state"] = json!("idle");
        std::fs::write(dir.join("meta.json"), m.to_string()).expect("meta");
        let len = std::fs::metadata(dir.join("messages.jsonl"))
            .expect("len")
            .len();
        messages_bytes += len;
        let mut seen = 0;
        store
            .scan_messages(&meta.chat_id, |_| {
                seen += 1;
                ControlFlow::Continue(())
            })
            .expect("a seeded record the store cannot read");
        assert_eq!(seen, last, "seeded record count");
        if n == 0 {
            big_bytes = len;
            big = Some((meta.chat_id, last));
        }
    }
    let (big_id, big_seq) = big.expect("a chat");
    let mut scans = Vec::new();
    for _ in 0..3 {
        let t = Instant::now();
        store
            .scan_messages(&big_id, |_| ControlFlow::Continue(()))
            .expect("scan");
        scans.push(ms(t.elapsed()));
    }
    Seed {
        big: big_id.as_str().to_owned(),
        big_seq,
        messages_bytes,
        big_bytes,
        home_bytes: dir_bytes(&home.path),
        scan_ms: median(&scans),
        home,
    }
}

// ------------------------------------------------------------ the stand-in daemon process

fn find(dir: &Path, depth: u32, best: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if depth > 0 {
                find(&p, depth - 1, best);
            }
        } else if name.starts_with("crash_stand_in-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

fn stand_in_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best = None;
    for root in exe.ancestors().skip(1).take(3) {
        find(root, 2, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("crash_stand_in test binary not found; run `cargo test --release -p svapna-daemon --test crash_stand_in --no-run`")
}

fn script_of(replies: &[Reply]) -> Value {
    let list: Vec<Value> = replies
        .iter()
        .map(|r| {
            let steps: Vec<Value> = r
                .steps
                .iter()
                .map(|s| match s {
                    Step::Chunk(b) => json!({ "chunk": String::from_utf8_lossy(b) }),
                    Step::Wait(d) => json!({ "waitMs": u64::try_from(d.as_millis()).unwrap_or(0) }),
                    Step::Gate(_) => json!({ "hang": true }),
                    Step::Fail => json!({ "fail": true }),
                })
                .collect();
            json!({ "status": r.status, "steps": steps })
        })
        .collect();
    Value::Array(list)
}

struct Proc {
    child: Child,
    pid: u32,
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The process's memory and CPU through PowerShell (private bytes, peak working set, peak commit = `PeakPagefileUsage`, processor time).
#[derive(Clone, Copy, Default)]
struct Mem {
    private: f64,
    peak_ws: f64,
    peak_commit: f64,
    cpu_ms: f64,
}

fn mem_of(pid: u32) -> Mem {
    let script = format!(
        "$p=Get-Process -Id {pid}; \"$($p.PrivateMemorySize64) $($p.PeakWorkingSet64) $($p.PeakPagedMemorySize64) $($p.TotalProcessorTime.TotalMilliseconds)\""
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("powershell");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let n: Vec<f64> = text
        .split_whitespace()
        .map(|t| t.replace(',', ".").parse().unwrap_or(0.0))
        .collect();
    let at = |i: usize| n.get(i).copied().unwrap_or(0.0);
    Mem {
        private: at(0) / MB as f64,
        peak_ws: at(1) / MB as f64,
        peak_commit: at(2) / MB as f64,
        cpu_ms: at(3),
    }
}

fn file_len(p: &Path) -> u64 {
    std::fs::metadata(p).map_or(0, |m| m.len())
}

/// A thread that spins on a file's length and returns the moment it passed `floor`.
fn watch(path: PathBuf, floor: u64, stop: Arc<AtomicBool>) -> JoinHandle<Option<Instant>> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            if file_len(&path) > floor {
                return Some(Instant::now());
            }
            std::thread::yield_now();
        }
        None
    })
}

async fn hello(c: &mut Client, home: &Path) -> Value {
    let token = std::fs::read_to_string(home.join("daemon").join("token")).unwrap_or_default();
    c.call(
        "daemon.hello",
        json!({
            "protocolVersion": PROTO,
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
            "token": token.trim(),
        }),
    )
    .await
}

#[derive(Default)]
struct Run {
    token_ms: f64,
    startup_ms: f64,
    list_first_ms: f64,
    list_warm_ms: f64,
    send_answer_ms: f64,
    first_record_ms: f64,
    first_request_ms: f64,
    first_type: String,
    appended: String,
    ended_ms: f64,
    replay_answer_ms: f64,
    replay_first_ms: f64,
    replay_total_ms: f64,
    replay_events: usize,
    replay_expected: u64,
    replay_cpu_ms: f64,
    mem_started: Mem,
    mem_sent: Mem,
    mem_replayed: Mem,
}

async fn one_run(seed: &Seed, exe: &Root, chats: usize) -> Run {
    let home = Root::new("probe-run");
    copy_dir(&seed.home.path, &home.path);
    std::fs::write(
        home.path.join("standin-script.json"),
        script_of(&[say("ok")]).to_string(),
    )
    .expect("script");
    let token = home.path.join("daemon").join("token");
    let t0 = Instant::now();
    let child = Command::new(exe.path.join("svapna-daemon.exe"))
        .env("SVAPNA_HOME", &home.path)
        .env("SVAPNA_TEST_DAEMON_ROLE", "scripted")
        .env("SVAPNA_TEST_KEY", support::canary_key())
        .env_remove("SVAPNA_TEST_RESULT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn the stand-in daemon");
    let pid = child.id();
    let proc = Proc { child, pid };
    let mut run = Run::default();
    while !token.exists() {
        assert!(t0.elapsed() < Duration::from_secs(120), "no token");
        std::thread::sleep(Duration::from_millis(1));
    }
    run.token_ms = ms(t0.elapsed());
    let name = svapna_ipc::home::pipe_name_for_home(&home.path).expect("pipe");
    let mut c = Client::open(&name).await;
    let mut r = hello(&mut c, &home.path).await;
    while r.get("result").is_none() && t0.elapsed() < Duration::from_secs(120) {
        c = Client::open(&name).await;
        r = hello(&mut c, &home.path).await;
    }
    assert!(r.get("result").is_some(), "hello: {r}");
    run.startup_ms = ms(t0.elapsed());
    let t = Instant::now();
    let list = c.call("chat.list", json!({})).await;
    run.list_first_ms = ms(t.elapsed());
    assert_eq!(
        list["result"]["chats"].as_array().map(Vec::len),
        Some(chats),
        "chat.list"
    );
    let warm: Vec<f64> = {
        let mut v = Vec::new();
        for _ in 0..5 {
            let t = Instant::now();
            let _ = c.call("chat.list", json!({})).await;
            v.push(ms(t.elapsed()));
        }
        v
    };
    run.list_warm_ms = median(&warm);
    run.mem_started = mem_of(proc.pid);

    let messages = home
        .path
        .join("chats")
        .join(&seed.big)
        .join("messages.jsonl");
    let floor = file_len(&messages);
    let stop = Arc::new(AtomicBool::new(false));
    let first_record = watch(messages.clone(), floor, Arc::clone(&stop));
    let first_request = watch(home.path.join("standin-requests.log"), 0, Arc::clone(&stop));
    let t_send = Instant::now();
    let sent = c
        .call(
            "chat.send",
            json!({ "chatId": seed.big, "message": [{ "text": "continue", "origin": "typed" }] }),
        )
        .await;
    run.send_answer_ms = ms(t_send.elapsed());
    assert!(sent.get("result").is_some(), "chat.send: {sent}");
    let since =
        |at: Option<Instant>| at.map_or(f64::NAN, |a| ms(a.saturating_duration_since(t_send)));
    run.first_record_ms = since(first_record.join().expect("watcher"));
    let mut first = vec![0_u8; 4096];
    let mut file = std::fs::File::open(&messages).expect("open");
    file.seek(SeekFrom::Start(floor)).expect("seek");
    let got = file.read(&mut first).unwrap_or(0);
    run.first_type = String::from_utf8_lossy(&first[..got])
        .lines()
        .next()
        .and_then(|l| serde_json::from_str::<Value>(l).ok())
        .and_then(|v| v["type"].as_str().map(str::to_owned))
        .unwrap_or_default();
    loop {
        let mut tail = Vec::new();
        let mut file = std::fs::File::open(&messages).expect("open");
        file.seek(SeekFrom::Start(floor)).expect("seek");
        file.read_to_end(&mut tail).expect("read");
        let text = String::from_utf8_lossy(&tail);
        let ends = ["waiting", "stopped", "finished"];
        if ends
            .iter()
            .any(|s| text.contains(&format!("\"state\":\"{s}\"")))
        {
            run.appended = text
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .map(|v| {
                    let kind = v["type"].as_str().unwrap_or("?").to_owned();
                    match v["state"].as_str().or(v["kind"].as_str()) {
                        Some(s) => format!("{kind} {s}"),
                        None => kind,
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            break;
        }
        assert!(
            t_send.elapsed() < Duration::from_secs(120),
            "the run did not end; appended: {}",
            text.chars().take(1500).collect::<String>()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    run.ended_ms = ms(t_send.elapsed());
    stop.store(true, Ordering::Relaxed);
    run.first_request_ms = since(first_request.join().expect("watcher"));
    run.mem_sent = mem_of(proc.pid);

    let mut config = svapna_ipc::client::ClientConfig::new(BuildVersion {
        semver: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: env!("SVAPNA_BUILD_ID").to_owned(),
    });
    config.home = Some(home.path.clone());
    let mut conn = svapna_ipc::client::connect_existing(config)
        .await
        .expect("the ipc client connects");
    let mut notes = conn.client.take_notifications().expect("notifications");
    let cpu_before = mem_of(proc.pid).cpu_ms;
    let t_sub = Instant::now();
    let answer: Value = conn
        .client
        .request(
            "chat.subscribe",
            &json!({ "chatId": seed.big, "afterSeq": 0 }),
        )
        .await
        .expect("subscribe");
    run.replay_answer_ms = ms(t_sub.elapsed());
    let last = answer["lastSeq"].as_u64().unwrap_or(0);
    run.replay_expected = last;
    let mut first_at = None;
    let mut got_last = t_sub;
    while let Ok(Some(n)) = tokio::time::timeout(Duration::from_secs(60), notes.next()).await {
        if n.method != "chat.event" {
            continue;
        }
        let seq = n
            .params
            .as_ref()
            .and_then(|p| p["seq"].as_u64())
            .unwrap_or(0);
        run.replay_events += 1;
        first_at.get_or_insert_with(Instant::now);
        got_last = Instant::now();
        if seq >= last {
            break;
        }
    }
    run.replay_first_ms = first_at.map_or(f64::NAN, |a| ms(a.saturating_duration_since(t_sub)));
    run.replay_total_ms = ms(got_last.saturating_duration_since(t_sub));
    let after = mem_of(proc.pid);
    run.replay_cpu_ms = after.cpu_ms - cpu_before;
    run.mem_replayed = after;
    drop(conn);
    drop(proc);
    run
}

fn line(label: &str, runs: &[Run], pick: impl Fn(&Run) -> f64, unit: &str) {
    let values: Vec<f64> = runs.iter().map(&pick).collect();
    let raw: Vec<String> = values.iter().map(|v| format!("{v:.0}")).collect();
    println!(
        "probe store: {label}: median {:.0} {unit} (runs: {})",
        median(&values),
        raw.join(", ")
    );
}

#[tokio::test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
async fn probe_store_at_scale() {
    let chats = env_num("SVAPNA_PROBE_CHATS", 50).max(1);
    let total_mb = env_num("SVAPNA_PROBE_MB", 300);
    let runs_wanted = env_num("SVAPNA_PROBE_RUNS", 3).max(1);
    let made = Instant::now();
    let r = h::ref_ra("probe-store").await;
    let seed = seed_home(&r, chats, total_mb);
    let seed_path = seed.home.path.clone();
    println!(
        "probe store: seeded {chats} chats in {:.0} s: messages.jsonl {:.0} MB in all, big chat {:.1} MB ({} records), whole home {:.0} MB; store scan_messages of the big chat {:.0} ms (in this process, warm)",
        made.elapsed().as_secs_f64(),
        seed.messages_bytes as f64 / MB as f64,
        seed.big_bytes as f64 / MB as f64,
        seed.big_seq,
        seed.home_bytes as f64 / MB as f64,
        seed.scan_ms,
    );
    let exe = Root::new("probe-exe");
    let stand_in = stand_in_exe();
    println!("probe store: stand-in daemon binary {}", stand_in.display());
    std::fs::copy(&stand_in, exe.path.join("svapna-daemon.exe")).expect("copy the stand-in");
    let mut runs = Vec::new();
    for _ in 0..runs_wanted {
        runs.push(one_run(&seed, &exe, chats).await);
    }
    println!(
        "probe store: {} runs, each on a fresh copy of the seeded home and a new stand-in daemon process (test-support build, scripted model)",
        runs.len()
    );
    line(
        "1a process start to token written (pipe bound)",
        &runs,
        |r| r.token_ms,
        "ms",
    );
    line(
        "1b process start to daemon.hello answered (start-up incl. repair_all and repair_bring_backs)",
        &runs,
        |r| r.startup_ms,
        "ms",
    );
    line(
        "1c first chat.list after start-up",
        &runs,
        |r| r.list_first_ms,
        "ms",
    );
    line(
        "1d chat.list again, median of 5 in the run",
        &runs,
        |r| r.list_warm_ms,
        "ms",
    );
    line(
        "2a private MB after start-up and chat.list",
        &runs,
        |r| r.mem_started.private,
        "MB",
    );
    line(
        "2b peak working set MB after start-up and chat.list",
        &runs,
        |r| r.mem_started.peak_ws,
        "MB",
    );
    line(
        "2c peak commit (PeakPagefileUsage) MB after start-up and chat.list",
        &runs,
        |r| r.mem_started.peak_commit,
        "MB",
    );
    line(
        "2d private MB after the send in the big chat",
        &runs,
        |r| r.mem_sent.private,
        "MB",
    );
    line(
        "2e peak commit MB after the send",
        &runs,
        |r| r.mem_sent.peak_commit,
        "MB",
    );
    line(
        "2f private MB after the replay",
        &runs,
        |r| r.mem_replayed.private,
        "MB",
    );
    line(
        "2g peak working set MB after the replay (whole run)",
        &runs,
        |r| r.mem_replayed.peak_ws,
        "MB",
    );
    line(
        "2h peak commit MB after the replay (whole run)",
        &runs,
        |r| r.mem_replayed.peak_commit,
        "MB",
    );
    line(
        "3a chat.send to its answer, big chat",
        &runs,
        |r| r.send_answer_ms,
        "ms",
    );
    line(
        "3b chat.send to the first stored record, big chat",
        &runs,
        |r| r.first_record_ms,
        "ms",
    );
    line(
        "3c chat.send to the first model request, big chat",
        &runs,
        |r| r.first_request_ms,
        "ms",
    );
    line(
        "3d chat.send to the run's end record, big chat",
        &runs,
        |r| r.ended_ms,
        "ms",
    );
    line(
        "4a replay: chat.subscribe answered (afterSeq 0, big chat)",
        &runs,
        |r| r.replay_answer_ms,
        "ms",
    );
    line(
        "4b replay: subscribe to first event received (ipc client)",
        &runs,
        |r| r.replay_first_ms,
        "ms",
    );
    line(
        "4c replay: subscribe to last event received (ipc client, all lines)",
        &runs,
        |r| r.replay_total_ms,
        "ms",
    );
    line(
        "4d replay: daemon process CPU time during the replay (daemon-side work; there is no in-daemon timer)",
        &runs,
        |r| r.replay_cpu_ms,
        "ms",
    );
    line(
        "4e replay: events received by the client",
        &runs,
        |r| r.replay_events as f64,
        "events",
    );
    println!(
        "probe store: records the send added: {}; first record of each run: {}; replay expected {} events up to seq {}",
        runs.first().map_or(String::new(), |r| r.appended.clone()),
        runs.iter()
            .map(|r| r.first_type.clone())
            .collect::<Vec<_>>()
            .join(", "),
        runs.first().map_or(0, |r| r.replay_expected),
        runs.first().map_or(0, |r| r.replay_expected),
    );
    drop(seed);
    drop(exe);
    println!("probe store: seeded home removed: {}", !seed_path.exists());
    drop(r);
}
