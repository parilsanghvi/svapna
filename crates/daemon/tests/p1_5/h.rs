//! The P1.5 harness (p1.5-resume-tests.md, "Harness additions" and
//! "Reference runs and seeded homes"), on top of P1.4's support: daemons
//! with a pre-seeded key and the P1.5 seams (W6 resume gate, W15 tool hook),
//! restarts, the SUB checker (P2, N2), the RI repair invariants, IDEM
//! snapshots, the C3 prefix checker, reference runs and cut (seeded) homes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::run::ToolHook;
use svapna_daemon_lib::ResumeGate;
use svapna_daemon_lib::provider::{
    Clock, GeminiOptions, KeyStore as _, MemoryKeyStore, TokioClock,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestParts};

pub use crate::support::*;

/// The resume note (R3, W4).
pub const NOTE: &str = "[svapna harness note, not from the user] The previous answer was cut off by a restart. Continue from where it stopped.";
/// S2, S3, S4 and R2 copy.
pub const INTERRUPTED: &str = "interrupted by the user";
pub const NOT_RUN_USER: &str = "not run: interrupted by the user";
pub const NOT_RUN_RESTART: &str = "not run: interrupted by a restart";
pub const USER_STOPPED: &str = "You stopped this answer.";
pub const RESTART_COPY: &str = "svapna was restarted while answering.";

/// How a P1.5 daemon is started.
#[derive(Default, Clone)]
pub struct Opts {
    pub config: Option<String>,
    pub clock: Option<Arc<dyn Clock>>,
    pub gate: Option<ResumeGate>,
    pub hook: Option<ToolHook>,
}

impl Opts {
    pub fn config(cfg: &str) -> Self {
        Self {
            config: Some(cfg.to_owned()),
            ..Self::default()
        }
    }

    pub fn no_resume() -> Self {
        Self::config("[tasks]\nresume_after_restart = false\n")
    }

    pub fn gated(gate: &ResumeGate) -> Self {
        Self {
            gate: Some(gate.clone()),
            ..Self::default()
        }
    }

    pub fn clock(clock: &ManualClock) -> Self {
        Self {
            clock: Some(Arc::new(clock.clone())),
            ..Self::default()
        }
    }
}

/// Stores `key` in `keys` for `home`'s entry, so a daemon on that home can
/// call the model before any client connects (a resume at start).
pub fn preseed(keys: &MemoryKeyStore, home: &Path, key: &str) {
    let entry = svapna_daemon_lib::gemini_entry(home).expect("entry");
    keys.set(&entry, &svapna_protocol::Secret::new(key.to_owned()))
        .expect("preseed the key");
}

fn parts(tt: &Tt, keys: &MemoryKeyStore, opts: &Opts) -> TestParts {
    TestParts {
        keys: Arc::new(keys.clone()),
        transport: Arc::new(tt.clone()),
        clock: opts
            .clock
            .clone()
            .unwrap_or_else(|| Arc::new(TokioClock::new())),
        jitter: Arc::new(NoJitter),
        options: GeminiOptions::default(),
        resume_gate: opts.gate.clone(),
        tool_hook: opts.hook.clone(),
    }
}

/// A daemon on a new temp home.
pub fn start(label: &str, opts: &Opts) -> D {
    start_on(
        Root::new(&format!("{label}-home")),
        Tt::default(),
        MemoryKeyStore::new(),
        canary_key(),
        opts,
    )
}

/// A daemon on `home` (seeded or not), with the key already stored.
pub fn start_on(home: Root, tt: Tt, keys: MemoryKeyStore, key: String, opts: &Opts) -> D {
    if let Some(cfg) = &opts.config {
        std::fs::write(home.path.join("config.toml"), cfg).expect("config");
    } else {
        let _ = std::fs::remove_file(home.path.join("config.toml"));
    }
    preseed(&keys, &home.path, &key);
    let daemon = TestDaemon::start(&home.path, parts(&tt, &keys, opts)).expect("start the daemon");
    D {
        daemon,
        tt,
        keys,
        home,
        key,
    }
}

/// Stops the daemon (`userQuit`, W18) and starts a new one on the same home
/// with the same transport and key store.
pub async fn restart(d: D, opts: &Opts) -> D {
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    start_on(home, tt, keys, key, opts)
}

/// Stops the daemon and hands back its parts.
pub async fn stop(d: D) -> (Root, Tt, MemoryKeyStore, String) {
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    (home, tt, keys, key)
}

// ------------------------------------------------------------ events

/// The next event of `chat` (params), panicking after `wait`.
pub async fn next(c: &mut Client, chat: &str, wait: Duration) -> Value {
    c.chat_event(chat, wait)
        .await
        .unwrap_or_else(|| panic!("no event for {chat} within {wait:?}"))
}

/// Reads `chat`'s events until one has `seq == upto`; returns them all.
pub async fn events_upto(c: &mut Client, chat: &str, upto: u64) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if upto == 0 {
        return out;
    }
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(e) = c.chat_event(chat, left).await else {
            let seqs: Vec<u64> = out.iter().filter_map(|e| e["seq"].as_u64()).collect();
            panic!("events stopped before seq {upto}: got {seqs:?}");
        };
        let seq = e["seq"].as_u64().expect("seq");
        out.push(e);
        if seq >= upto {
            return out;
        }
    }
}

/// Waits until the event with a `type` (and a matching state, if given) is
/// stored, for up to `wait`.
pub async fn wait_record(d: &D, chat: &str, kind: &str, wait: Duration) -> Value {
    let deadline = Instant::now() + wait;
    loop {
        if let Some(r) = d.messages(chat).into_iter().find(|r| r["type"] == kind) {
            return r;
        }
        assert!(
            Instant::now() < deadline,
            "no {kind} record stored: {:#?}",
            d.messages(chat)
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits until the chat's last stored record is a terminal `taskState`, the
/// chat is not claimed (`running_tasks` 0) and `meta.json` is not
/// `running`/`interrupted`.
pub async fn settle(d: &D, chat: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let recs = d.messages(chat);
        let done = recs.last().is_some_and(|r| {
            r["type"] == "taskState" && (r["state"] == "waiting" || r["state"] == "stopped")
        });
        let state = d.meta(chat)["state"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if done && d.daemon.running_tasks() == 0 && (state == "idle" || state == "stopped") {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the chat never settled (state {state}): {recs:#?}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// SUB (P2, N2): `got` (event params in arrival order) holds every seq
/// from `after + 1` to the last stored record exactly once, in order, each
/// equal to its stored record without the stored-only fields.
#[track_caller]
pub fn check_sub(records: &[Value], got: &[Value], after: u64, label: &str) {
    let last = records.len() as u64;
    let seqs: Vec<u64> = got.iter().filter_map(|e| e["seq"].as_u64()).collect();
    let want: Vec<u64> = (after + 1..=last).collect();
    assert_eq!(seqs, want, "{label}: seqs after {after}");
    for e in got {
        let seq = e["seq"].as_u64().expect("seq");
        let rec = &records[usize::try_from(seq - 1).expect("index")];
        assert_eq!(
            e["event"],
            as_event(rec),
            "{label}: seq {seq} differs from its record"
        );
        assert!(
            !holds_stored_only(&e["event"]),
            "{label}: stored-only field sent: {e}"
        );
    }
}

fn holds_stored_only(e: &Value) -> bool {
    let t = e["type"].as_str().unwrap_or_default();
    match t {
        "partEnd" => e.get("provider").is_some() || e.get("text").is_some(),
        "toolCall" => e.get("provider").is_some(),
        "toolResult" => e.get("modelCopy").is_some(),
        "userMessage" => e.get("author").is_some(),
        _ => false,
    }
}

/// Every `chat.event` for `chat` already set aside (arrived before the last
/// answer).
pub fn early_events(c: &Client, chat: &str) -> usize {
    c.notes
        .iter()
        .filter(|v| v["method"] == "chat.event" && v["params"]["chatId"] == chat)
        .count()
}

/// Drops every set-aside notification for `chat`.
pub fn forget(c: &mut Client, chat: &str) {
    c.notes.retain(|v| v["params"]["chatId"] != chat);
}

pub async fn subscribe(c: &mut Client, chat: &str, after: u64) -> Value {
    c.call(
        "chat.subscribe",
        json!({ "chatId": chat, "afterSeq": after }),
    )
    .await
}

pub async fn cancel(c: &mut Client, chat: &str) -> Value {
    c.call("chat.cancel", json!({ "chatId": chat })).await
}

// ------------------------------------------------------------ checks

/// RI (repair invariants) over a chat's stored records and log, with
/// nothing running: (a) every `toolCall` has exactly one later
/// `toolResult`, after its `messageEnded`; (b) every `messageStarted` has a
/// `messageEnded`, and every text part with deltas has one `partEnd` whose
/// stored text is their join; (c) the last run ends with a terminal
/// `taskState`; (d) seqs run 1, 2, 3, … and `meta.lastSeq` is the last;
/// (e) at most one `toolCall` log record per call id.
#[track_caller]
pub fn ri(d: &D, chat: &str) {
    ri_at(d.home(), chat);
}

/// RI on a home's files (a killed daemon's home included).
#[track_caller]
pub fn ri_at(home: &Path, chat: &str) {
    let dir = home.join("chats").join(chat);
    let recs = jsonl(&dir.join("messages.jsonl"));
    let meta: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).expect("meta"))
            .expect("meta json");
    for (i, r) in recs.iter().enumerate() {
        assert_eq!(
            r["seq"].as_u64(),
            Some(i as u64 + 1),
            "RI(d): seq at {i}: {r}"
        );
    }
    assert_eq!(
        meta["lastSeq"].as_u64(),
        Some(recs.len() as u64),
        "RI(d): meta.lastSeq"
    );
    let mut open: Option<String> = None;
    let mut deltas: BTreeMap<(String, u64), String> = BTreeMap::new();
    let mut calls: Vec<(String, bool)> = Vec::new();
    let mut results: HashMap<String, usize> = HashMap::new();
    for r in &recs {
        let t = r["type"].as_str().unwrap_or_default();
        match t {
            "messageStarted" => {
                assert!(open.is_none(), "RI(b): nested message: {recs:#?}");
                open = r["messageId"].as_str().map(str::to_owned);
            }
            "textDelta" => {
                let k = (
                    r["messageId"].as_str().unwrap_or_default().to_owned(),
                    r["partIndex"].as_u64().unwrap_or_default(),
                );
                deltas
                    .entry(k)
                    .or_default()
                    .push_str(r["text"].as_str().unwrap_or_default());
            }
            "partEnd" => {
                let k = (
                    r["messageId"].as_str().unwrap_or_default().to_owned(),
                    r["partIndex"].as_u64().unwrap_or_default(),
                );
                if let Some(text) = deltas.remove(&k) {
                    assert_eq!(
                        r["text"].as_str(),
                        Some(text.as_str()),
                        "RI(b): partEnd text"
                    );
                }
            }
            "toolCall" => {
                calls.push((r["callId"].as_str().unwrap_or_default().to_owned(), false));
            }
            "messageEnded" => {
                assert_eq!(open.as_deref(), r["messageId"].as_str(), "RI(b): {recs:#?}");
                open = None;
                for c in &mut calls {
                    c.1 = true;
                }
            }
            "toolResult" => {
                assert!(
                    open.is_none(),
                    "RI(a): a result inside a message: {recs:#?}"
                );
                let id = r["callId"].as_str().unwrap_or_default().to_owned();
                assert!(
                    calls.iter().any(|(c, ended)| *c == id && *ended),
                    "RI(a): result {id} with no ended call before it"
                );
                *results.entry(id).or_default() += 1;
            }
            _ => {}
        }
    }
    assert!(open.is_none(), "RI(b): a message never ended: {recs:#?}");
    assert!(
        deltas.is_empty(),
        "RI(b): text parts with no partEnd: {deltas:?}"
    );
    for (c, _) in &calls {
        assert_eq!(
            results.get(c),
            Some(&1),
            "RI(a): call {c} results: {recs:#?}"
        );
    }
    let last = recs.last().expect("records");
    assert!(
        last["type"] == "taskState" && (last["state"] == "waiting" || last["state"] == "stopped"),
        "RI(c): the last run has no terminal taskState: {last}"
    );
    let mut seen = HashSet::new();
    for l in jsonl(&dir.join("log.jsonl")) {
        if l["type"] == "toolCall" {
            let id = l["callId"].as_str().unwrap_or_default().to_owned();
            assert!(seen.insert(id.clone()), "RI(e): tool call {id} ran twice");
        }
    }
}

/// Every file under `chats/` and `usage/`, for IDEM.
pub fn snapshot(home: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for sub in ["chats", "usage"] {
        for (p, bytes) in all_files(&home.join(sub)) {
            let name = p
                .file_name()
                .map_or_default(|n| n.to_string_lossy().to_string());
            if name.contains(".tmp.") {
                continue;
            }
            out.insert(p, bytes);
        }
    }
    out
}

/// IDEM (R2): two more starts change nothing under `chats/` or `usage/`.
pub async fn idem(d: D, label: &str) -> D {
    let (home, tt, keys, key) = stop(d).await;
    let before = snapshot(&home.path);
    let opts = Opts::no_resume();
    let d = start_on(home, tt, keys, key, &opts);
    let (home, tt, keys, key) = stop(d).await;
    let after = snapshot(&home.path);
    let diff: Vec<&PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|p| before.get(*p) != after.get(*p))
        .collect();
    assert!(
        diff.is_empty(),
        "{label}: IDEM: a second start changed {diff:?}"
    );
    start_on(home, tt, keys, key, &opts)
}

/// The model requests' bodies, in order.
pub fn bodies(d: &D) -> Vec<Value> {
    d.tt.model_requests().into_iter().map(|r| r.body).collect()
}

/// C3: request `b` follows request `a` of one chat: every field but
/// `contents` is identical, and `a`'s contents are an element-by-element
/// prefix of `b`'s.
#[track_caller]
pub fn c3(a: &Value, b: &Value, label: &str) {
    let (ma, mb) = (obj(a), obj(b));
    let keys: HashSet<&String> = ma.keys().chain(mb.keys()).collect();
    for k in keys {
        if k == "contents" {
            continue;
        }
        assert_eq!(
            ma.get(k).map(Value::to_string),
            mb.get(k).map(Value::to_string),
            "{label}: C3: field {k} differs"
        );
    }
    let ca = a["contents"].as_array().expect("contents");
    let cb = b["contents"].as_array().expect("contents");
    assert!(ca.len() <= cb.len(), "{label}: C3: the history shrank");
    for (i, (x, y)) in ca.iter().zip(cb).enumerate() {
        assert_eq!(
            x.to_string(),
            y.to_string(),
            "{label}: C3: contents[{i}] changed"
        );
    }
}

/// C3 over every consecutive pair.
#[track_caller]
pub fn c3_all(reqs: &[Value], label: &str) {
    for (i, w) in reqs.windows(2).enumerate() {
        c3(&w[0], &w[1], &format!("{label} pair {i}"));
    }
}

/// The last content's text of a request.
pub fn last_text(body: &Value) -> (String, String) {
    let last = body["contents"]
        .as_array()
        .and_then(|c| c.last())
        .cloned()
        .unwrap_or(Value::Null);
    (
        last["role"].as_str().unwrap_or_default().to_owned(),
        last["parts"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

/// The record types, in order.
pub fn rtypes(recs: &[Value]) -> Vec<String> {
    recs.iter()
        .map(|r| r["type"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// A one-line summary of a record (type and its key detail), for exact
/// sequence assertions.
pub fn brief(r: &Value) -> String {
    let t = r["type"].as_str().unwrap_or_default();
    match t {
        "taskState" => match r["reason"].as_str() {
            Some(reason) => format!(
                "taskState {} {reason}",
                r["state"].as_str().unwrap_or_default()
            ),
            None => format!("taskState {}", r["state"].as_str().unwrap_or_default()),
        },
        "messageEnded" => format!(
            "messageEnded {}",
            r["finishReason"].as_str().unwrap_or_default()
        ),
        "toolResult" => format!(
            "toolResult {} {}",
            r["outcome"].as_str().unwrap_or_default(),
            r["modelCopy"]["message"].as_str().unwrap_or_default()
        ),
        "error" => format!(
            "error {} {}",
            r["kind"].as_str().unwrap_or_default(),
            r["message"].as_str().unwrap_or_default()
        ),
        "textDelta" => format!("textDelta {}", r["text"].as_str().unwrap_or_default()),
        "partEnd" => format!("partEnd {}", r["text"].as_str().unwrap_or_default()),
        other => other.to_owned(),
    }
}

pub fn briefs(recs: &[Value]) -> Vec<String> {
    recs.iter().map(brief).collect()
}

/// The meter rows of one chat.
pub fn meter_of(d: &D, chat: &str) -> Vec<Value> {
    d.meter()
        .into_iter()
        .filter(|r| r["chatId"] == chat)
        .collect()
}

// ------------------------------------------------------------ reference runs

/// A finished reference run, its daemon stopped: the home to copy, the
/// fixture folder the chat points at, and the chat.
pub struct Ref {
    pub home: Root,
    pub f: F0,
    pub chat: String,
    pub key: String,
    /// The reference daemon's model request bodies, in order.
    pub reqs: Vec<Value>,
}

impl Ref {
    pub fn records(&self) -> Vec<Value> {
        jsonl(&self.dir().join("messages.jsonl"))
    }

    pub fn dir(&self) -> PathBuf {
        self.home.path.join("chats").join(&self.chat)
    }

    /// The seq of the n-th (0-based) record of a type.
    pub fn seq_of(&self, kind: &str, n: usize) -> u64 {
        self.records()
            .iter()
            .filter(|r| r["type"] == kind)
            .nth(n)
            .and_then(|r| r["seq"].as_u64())
            .unwrap_or_else(|| panic!("no {kind} #{n}"))
    }
}

/// Stops a reference run's daemon (nothing running) and keeps its home.
pub async fn finish_ref(d: D, f: F0, chat: &str) -> Ref {
    let key = d.key.clone();
    let reqs = bodies(&d);
    let (home, _, _, _) = stop(d).await;
    Ref {
        home,
        f,
        chat: chat.to_owned(),
        key,
        reqs,
    }
}

/// Whether the cut keeps the open call's usage (W8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Usage {
    Dropped,
    Kept,
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("dir");
    for e in std::fs::read_dir(from)
        .expect("read dir")
        .filter_map(Result::ok)
    {
        let p = e.path();
        let target = to.join(e.file_name());
        if p.is_dir() {
            copy_tree(&p, &target);
        } else {
            std::fs::copy(&p, &target).expect("copy");
        }
    }
}

fn write_jsonl(path: &Path, rows: &[Value]) {
    let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(path, text).expect("write jsonl");
}

/// A seeded home: the reference home with `messages.jsonl` cut after `k`
/// records (byte prefix), `meta.json` as a running daemon left it
/// (`running`, stale `lastSeq`), the log and meter rows of calls and tools
/// that had not finished by then removed (`usage` decides for the open
/// call), and the totals file removed (rebuilt from the rows, P1.2 U3).
/// `torn` appends a partial copy of record k+1.
pub fn cut(r: &Ref, k: usize, usage: Usage, torn: bool) -> Root {
    let home = Root::new("seed");
    for sub in ["chats", "usage", "projects"] {
        let from = r.home.path.join(sub);
        if from.exists() {
            copy_tree(&from, &home.path.join(sub));
        }
    }
    let dir = home.path.join("chats").join(&r.chat);
    let text = std::fs::read_to_string(dir.join("messages.jsonl")).expect("messages");
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: String = lines[..k].iter().map(|l| format!("{l}\n")).collect();
    if torn && k < lines.len() {
        let next = lines[k];
        kept.push_str(&next[..next.len() / 2]);
    }
    std::fs::write(dir.join("messages.jsonl"), kept).expect("cut");
    let recs: Vec<Value> = lines[..k]
        .iter()
        .map(|l| serde_json::from_str(l).expect("record"))
        .collect();
    let ended: HashSet<String> = recs
        .iter()
        .filter(|x| x["type"] == "messageEnded")
        .filter_map(|x| x["messageId"].as_str().map(str::to_owned))
        .collect();
    let started: HashSet<String> = recs
        .iter()
        .filter(|x| x["type"] == "messageStarted")
        .filter_map(|x| x["messageId"].as_str().map(str::to_owned))
        .collect();
    let answered: HashSet<String> = recs
        .iter()
        .filter(|x| x["type"] == "toolResult")
        .filter_map(|x| x["callId"].as_str().map(str::to_owned))
        .collect();
    let log = jsonl(&dir.join("log.jsonl"));
    let mut calls_kept = 0usize;
    let log: Vec<Value> = log
        .into_iter()
        .filter(|l| match l["type"].as_str() {
            Some("modelCall") => {
                let id = l["messageId"].as_str().unwrap_or_default();
                let keep = ended.contains(id) || (usage == Usage::Kept && started.contains(id));
                if keep {
                    calls_kept += 1;
                }
                keep
            }
            Some("toolCall") => answered.contains(l["callId"].as_str().unwrap_or_default()),
            _ => true,
        })
        .collect();
    write_jsonl(&dir.join("log.jsonl"), &log);
    let meter_dir = home.path.join("usage").join("meter");
    if let Ok(files) = std::fs::read_dir(&meter_dir) {
        let mut seen = 0usize;
        let mut files: Vec<PathBuf> = files.filter_map(Result::ok).map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if p.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let rows: Vec<Value> = jsonl(&p)
                .into_iter()
                .filter(|row| {
                    if row["chatId"] != r.chat.as_str() {
                        return true;
                    }
                    seen += 1;
                    seen <= calls_kept
                })
                .collect();
            write_jsonl(&p, &rows);
        }
    }
    let _ = std::fs::remove_file(home.path.join("usage").join("gemini.json"));
    let tasks: Vec<Value> = jsonl(&dir.join("tasks.jsonl"))
        .into_iter()
        .filter(|t| {
            t["type"] == "resumed" || t["requestSeq"].as_u64().is_none_or(|s| s <= k as u64)
        })
        .collect();
    write_jsonl(&dir.join("tasks.jsonl"), &tasks);
    let mut meta = jsonl_one(&dir.join("meta.json"));
    meta["state"] = json!("running");
    meta["lastSeq"] = json!(k.min(2));
    std::fs::write(dir.join("meta.json"), meta.to_string()).expect("meta");
    home
}

fn jsonl_one(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).expect("read")).expect("json")
}

/// Starts a daemon on a seed with a fresh transport.
pub fn start_seed(home: Root, r: &Ref, opts: &Opts) -> D {
    start_on(
        home,
        Tt::default(),
        MemoryKeyStore::new(),
        r.key.clone(),
        opts,
    )
}

/// RA (two tool calls, then text in two deltas): records 1 to 16.
pub async fn ref_ra(label: &str) -> Ref {
    let f = F0::new(&format!("{label}-ra"));
    let d = start(&format!("{label}-ra"), &Opts::default());
    d.tt.push(turn(
        &[
            text("Looking."),
            call("list", &json!({})),
            call("read_file", &json!({ "path": "README.md" })),
        ],
        "STOP",
    ));
    d.tt.push(
        Reply::sse(&[
            chunk(&[text("It says")], None),
            chunk(&[text(" hi.")], None),
            chunk(&[], Some("STOP")),
        ])
        .with_step(1, Step::Wait(Duration::from_millis(250))),
    );
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "hi").await;
    grammar(&ev);
    settle(&d, &chat).await;
    let got = briefs(&d.messages(&chat));
    let want = [
        "userMessage",
        "taskState running",
        "messageStarted",
        "textDelta Looking.",
        "partEnd Looking.",
        "toolCall",
        "toolCall",
        "messageEnded STOP",
        "toolResult ok ",
        "toolResult ok ",
        "messageStarted",
        "textDelta It says",
        "textDelta  hi.",
        "partEnd It says hi.",
        "messageEnded STOP",
        "taskState waiting",
    ];
    assert_eq!(got, want, "RA's records");
    finish_ref(d, f, &chat).await
}

/// RQ (quota stop): records 1 to 6.
pub async fn ref_rq(label: &str) -> Ref {
    let f = F0::new(&format!("{label}-rq"));
    let d = start(&format!("{label}-rq"), &Opts::default());
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    assert_eq!(
        briefs(&d.messages(&chat))[..],
        [
            "userMessage".to_owned(),
            "taskState running".to_owned(),
            "messageStarted".to_owned(),
            "messageEnded error".to_owned(),
            format!(
                "error quotaExhausted {}",
                "Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later."
            ),
            "taskState stopped quotaExhausted".to_owned(),
        ],
        "RQ's records"
    );
    finish_ref(d, f, &chat).await
}

/// RE (provider error after a tool call): records 1 to 8.
pub async fn ref_re(label: &str) -> Ref {
    let f = F0::new(&format!("{label}-re"));
    let d = start(&format!("{label}-re"), &Opts::default());
    let mut r = Reply::sse(&[chunk(&[call("list", &json!({}))], None)]);
    r.steps.push(Step::Fail);
    d.tt.push(r);
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "hi").await;
    settle(&d, &chat).await;
    let got = rtypes(&d.messages(&chat));
    assert_eq!(
        got,
        [
            "userMessage",
            "taskState",
            "messageStarted",
            "toolCall",
            "messageEnded",
            "toolResult",
            "error",
            "taskState"
        ],
        "RE's records"
    );
    finish_ref(d, f, &chat).await
}

/// A tool hook whose gate holds every tool at its first check until opened;
/// counts the checks.
#[derive(Clone)]
pub struct HookGate {
    pub hits: Arc<std::sync::atomic::AtomicUsize>,
    pub open: Arc<std::sync::atomic::AtomicBool>,
}

impl HookGate {
    pub fn new() -> Self {
        Self {
            hits: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            open: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    pub fn hook(&self) -> ToolHook {
        let hits = Arc::clone(&self.hits);
        let open = Arc::clone(&self.open);
        Arc::new(move || {
            hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            while !open.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
        })
    }

    pub fn hits(&self) -> usize {
        self.hits.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn release(&self) {
        self.open.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub async fn wait_hit(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.hits() == 0 {
            assert!(Instant::now() < deadline, "the tool never reached its hook");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

/// RS (user Stop during a search): `say("Part")`, `search`, `list`; the
/// search is held on its hook and the chat cancelled from a second
/// connection.
pub async fn ref_rs(label: &str) -> Ref {
    let f = F0::new(&format!("{label}-rs"));
    let hg = HookGate::new();
    let d = start(
        &format!("{label}-rs"),
        &Opts {
            hook: Some(hg.hook()),
            ..Opts::default()
        },
    );
    d.tt.push(turn(
        &[
            text("Part"),
            call("search", &json!({ "pattern": "line" })),
            call("list", &json!({})),
        ],
        "STOP",
    ));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = d.send(&mut c, &chat, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    hg.wait_hit().await;
    let mut b = d.client().await;
    let r = cancel(&mut b, &chat).await;
    assert_eq!(r["result"], json!({}), "{r}");
    hg.release();
    settle(&d, &chat).await;
    finish_ref(d, f, &chat).await
}

/// RT (user Stop mid-text): `say("Hel")` then a hang, the delta window
/// frozen on a manual clock; cancelled.
pub async fn ref_rt(label: &str) -> Ref {
    let f = F0::new(&format!("{label}-rt"));
    let clock = ManualClock::default();
    let d = start(&format!("{label}-rt"), &Opts::clock(&clock));
    d.tt.push(Reply::sse(&[chunk(&[text("Hel")], None)]).with_step(1, Step::Gate(gate())));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let r = d.send(&mut c, &chat, "hi").await;
    assert!(r.get("result").is_some(), "{r}");
    wait_record(&d, &chat, "messageStarted", Duration::from_secs(5)).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut b = d.client().await;
    let r = cancel(&mut b, &chat).await;
    assert_eq!(r["result"], json!({}), "{r}");
    settle(&d, &chat).await;
    finish_ref(d, f, &chat).await
}

/// A reference taken from a live daemon, as a kill would leave its files:
/// the home is copied while the run is held, then the daemon is stopped.
pub async fn snapshot_ref(d: D, f: F0, chat: &str) -> Ref {
    let home = Root::new("live-ref");
    for sub in ["chats", "usage", "projects"] {
        let from = d.home().join(sub);
        if from.exists() {
            copy_tree(&from, &home.path.join(sub));
        }
    }
    let key = d.key.clone();
    let reqs = bodies(&d);
    let _ = stop(d).await;
    Ref {
        home,
        f,
        chat: chat.to_owned(),
        key,
        reqs,
    }
}

/// Adds the chat of `r`, cut after `k` records, to the seeded home `into`
/// (several cut-off chats in one home).
pub fn add_chat(into: &Root, r: &Ref, k: usize) {
    let seed = cut(r, k, Usage::Dropped, false);
    copy_tree(
        &seed.path.join("chats").join(&r.chat),
        &into.path.join("chats").join(&r.chat),
    );
    copy_tree(&seed.path.join("projects"), &into.path.join("projects"));
}

/// "Cut off" (R2 last row, W3).
pub fn cutoff() -> Vec<String> {
    vec![
        format!("error interruptedByRestart {RESTART_COPY}"),
        "taskState stopped interruptedByRestart".to_owned(),
    ]
}

/// A user Stop's end (S4).
pub fn user_end() -> Vec<String> {
    vec![
        format!("error userStopped {USER_STOPPED}"),
        "taskState stopped userStopped".to_owned(),
    ]
}

/// Starts a daemon on `r` cut after `k` and returns it with the records it
/// appended.
pub fn seeded(r: &Ref, k: usize, usage: Usage, opts: &Opts) -> D {
    start_seed(cut(r, k, usage, false), r, opts)
}

/// Waits for the start-up repair (the pipe answers only after it, W7).
pub async fn repaired(d: &D) {
    let mut c = d.client().await;
    let r = c.call("chat.list", json!({})).await;
    assert!(r.get("result").is_some(), "{r}");
}

/// The records after the first `k`, briefly.
pub fn appended(d: &D, chat: &str, k: usize) -> Vec<String> {
    briefs(&d.messages(chat)[k..])
}
