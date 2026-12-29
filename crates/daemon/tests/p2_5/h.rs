//! The P2.5 harness: the P2.4 world with a `.gitignore`, the user's uncommitted changes (R+U), call builders, git reads in a clone, the CLOSED and DISCARDED checks, and crash points made by stopping a daemon and cutting its records back.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::MemoryKeyStore;
use svapna_store::ChatId;

pub use crate::h24::*;

/// git in `dir` with the test's own settings (HG); stdout trimmed, or `None` when git failed.
pub fn gtry(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .expect("git");
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// As [`gtry`], failing the case when git fails.
pub fn gout(dir: &Path, args: &[&str]) -> String {
    gtry(dir, args).unwrap_or_else(|| panic!("git {args:?} in {}", dir.display()))
}

/// The P2.4 world R with `.gitignore` (`build/`, `*.log`) committed as `c2`; `core.hooksPath` is the checkout's top, so O6 holds every task on a card as `riskyPath` and the checkout stays as these cases expect.
pub fn world(label: &str) -> World {
    let w = World::new(&format!("p25-{label}"));
    std::fs::write(w.repo.join(".gitignore"), "build/\n*.log\n").expect("gitignore");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "c2"]);
    git(&w.repo, &["config", "core.hooksPath", "."]);
    w
}

/// P2.8's chat events and O6's card, which follow a close in their own time and are left out of P2.5's order checks.
pub fn is_bring_back(r: &Value) -> bool {
    matches!(
        r["type"].as_str(),
        Some("taskBroughtBack" | "taskBringBackHeld" | "reviewCard")
    )
}

/// R+U: Paril's uncommitted changes in the checkout, which the clone copies in as its baseline.
pub fn user_changes(w: &World) {
    std::fs::write(w.repo.join("src").join("a.txt"), "a1-user\na2\na3\n").expect("a");
    std::fs::write(w.repo.join("notes.txt"), "user notes\n").expect("notes");
    std::fs::remove_file(w.repo.join("docs").join("notes.md")).expect("rm notes");
}

/// A config that leaves cut-off tasks for the user (P1.5 R3).
pub const NO_RESUME: &str = "[tasks]\nresume_after_restart = false\n";

/// Daemon options with `config`.
pub fn with_config(config: &str) -> Opts {
    Opts {
        config: Some(config.to_owned()),
        ..Opts::default()
    }
}

pub fn ed(path: &str, old: &str, new: &str) -> Value {
    call(
        "edit_file",
        &json!({ "path": path, "oldString": old, "newString": new }),
    )
}

pub fn wr(path: &str, text: &str) -> Value {
    call("write_file", &json!({ "path": path, "content": text }))
}

pub fn sh(cmd: &str) -> Value {
    call("run_shell", &json!({ "command": cmd }))
}

pub fn rd(path: &str) -> Value {
    call("read_file", &json!({ "path": path }))
}

pub fn finish(summary: &str) -> Value {
    call("finish_task", &json!({ "summary": summary }))
}

/// A turn that calls only `finish_task`.
pub fn fin(summary: &str) -> Reply {
    turn(&[finish(summary)], "STOP")
}

/// One turn with these calls, in order.
pub fn calls(parts: &[Value]) -> Reply {
    turn(parts, "STOP")
}

/// The clone's one `svapna/<short>` ref.
pub fn branch_ref(clone: &Path) -> String {
    gout(
        clone,
        &["for-each-ref", "--format=%(refname)", "refs/heads/svapna/"],
    )
}

/// BR's commit.
pub fn tip(clone: &Path) -> String {
    gout(clone, &["rev-parse", &branch_ref(clone)])
}

/// A commit's only parent, `None` for a root.
pub fn parents(clone: &Path, c: &str) -> Vec<String> {
    gout(clone, &["rev-list", "--parents", "-n", "1", c])
        .split_whitespace()
        .skip(1)
        .map(str::to_owned)
        .collect()
}

/// A commit's whole message, as git stores it (trailing newlines aside).
pub fn message(clone: &Path, c: &str) -> String {
    let out = Command::new("git")
        .args(["cat-file", "commit", c])
        .current_dir(clone)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .output()
        .expect("git");
    assert!(out.status.success(), "cat-file {c}");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let body = text.split_once("\n\n").map_or("", |(_, b)| b);
    body.trim_end_matches('\n').to_owned()
}

/// The trailers git reads from a commit's message.
pub fn trailers(clone: &Path, c: &str) -> Vec<String> {
    gout(clone, &["log", "-1", "--format=%(trailers:only,unfold)", c])
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// A commit's changed paths against its parent, as (path, status) with svapna's status words; `-z` keeps paths verbatim, unquoted.
pub fn changed(clone: &Path, c: &str) -> BTreeSet<(String, String)> {
    let out = gout(
        clone,
        &[
            "diff-tree",
            "-z",
            "--no-commit-id",
            "-r",
            "--root",
            "--no-renames",
            "--name-status",
            c,
        ],
    );
    let fields: Vec<&str> = out.split('\0').filter(|f| !f.is_empty()).collect();
    fields
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[status, path]| {
            let st = match *status {
                "A" => "added",
                "D" => "deleted",
                "T" => "typeChanged",
                _ => "modified",
            };
            ((*path).to_owned(), st.to_owned())
        })
        .collect()
}

/// A revision's tree.
pub fn tree(clone: &Path, rev: &str) -> String {
    gout(clone, &["rev-parse", &format!("{rev}^{{tree}}")])
}

/// The commits on BR after `base`, oldest first.
pub fn commits_after(clone: &Path, base: &str) -> Vec<String> {
    let out = gout(
        clone,
        &[
            "rev-list",
            "--reverse",
            &format!("{base}..{}", branch_ref(clone)),
        ],
    );
    out.lines().map(str::to_owned).collect()
}

/// The chat's workspace record's baseline commit.
pub fn baseline(d: &D, chat: &str) -> String {
    d.daemon
        .store()
        .read_workspace(&ChatId::parse(chat).expect("id"))
        .expect("read")
        .expect("record")
        .baseline_commit
        .expect("baseline")
}

/// The chat's workspace state, as its wire word.
pub fn ws_state(d: &D, chat: &str) -> String {
    d.daemon
        .store()
        .read_workspace(&ChatId::parse(chat).expect("id"))
        .expect("read")
        .map_or_default(|r| {
            serde_json::to_value(r.state)
                .expect("state")
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
}

/// The stored records of `kind` in `messages.jsonl`.
pub fn recs(d: &D, chat: &str, kind: &str) -> Vec<Value> {
    d.messages(chat)
        .into_iter()
        .filter(|r| r["type"] == kind)
        .collect()
}

/// The `tasks.jsonl` records of `kind`; `""` for open records, which have no type.
pub fn trecs(d: &D, chat: &str, kind: &str) -> Vec<Value> {
    d.tasks(chat)
        .into_iter()
        .filter(|r| {
            if kind.is_empty() {
                r.get("type").is_none()
            } else {
                r["type"] == kind
            }
        })
        .collect()
}

/// The start commit recorded for `task` (O2): the latest of its open record's and its `startCommit` records'.
pub fn start_of(d: &D, chat: &str, task: &str) -> Option<Value> {
    d.tasks(chat)
        .into_iter()
        .filter(|r| r["taskId"] == task)
        .filter_map(|r| r.get("startCommit").cloned())
        .next_back()
}

/// `task.<method>` for `chat`.
pub async fn act(c: &mut Client, method: &str, chat: &str) -> Value {
    c.call(&format!("task.{method}"), json!({ "chatId": chat }))
        .await
}

/// `task.<method>` for `chat`, then the action's events read off `c` up to its Q7 note, so a later collect starts at the next run; answers the method's answer and those events.
pub async fn act_read(c: &mut Client, method: &str, chat: &str) -> (Value, Vec<Value>) {
    let r = act(c, method, chat).await;
    let mut ev = Vec::new();
    if r.get("result").is_some() {
        // A connection that isn't subscribed to the chat gets nothing.
        while let Some(n) = c.chat_event(chat, Duration::from_secs(3)).await {
            let e = n["event"].clone();
            let done = e["type"] == "harnessNote"
                && matches!(e["kind"].as_str(), Some("closed" | "discarded"));
            ev.push(e);
            if done {
                break;
            }
        }
    }
    (r, ev)
}

/// The task id of a run's `taskState running`.
pub fn task_of(ev: &[(u64, Value)]) -> String {
    ev.iter()
        .find(|(_, e)| e["type"] == "taskState" && e["state"] == "running")
        .and_then(|(_, e)| e["taskId"].as_str())
        .expect("taskState running")
        .to_owned()
}

/// A run's last `taskState` event (a `finish_task` close is followed by its handoff note, CH1).
pub fn end_state(ev: &[(u64, Value)]) -> &Value {
    ev.iter()
        .rev()
        .map(|(_, e)| e)
        .find(|e| e["type"] == "taskState")
        .expect("taskState")
}

/// `chat.list`'s entry for `chat`.
pub async fn info(c: &mut Client, chat: &str) -> Value {
    let r = c.call("chat.list", json!({})).await;
    r["result"]["chats"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["chatId"] == chat).cloned())
        .unwrap_or_else(|| panic!("no {chat} in {r}"))
}

/// The lock file that makes every harness git write to svapna's index fail (a commit failure with no damage, C5).
pub fn index_lock(d: &D, chat: &str) -> PathBuf {
    let mut p =
        svapna_store::layout::workspace_index_path(d.home(), &ChatId::parse(chat).expect("id"))
            .into_os_string();
    p.push(".lock");
    PathBuf::from(p)
}

/// The set of a record's `files` as (path, status).
pub fn file_set(rec: &Value) -> BTreeSet<(String, String)> {
    rec["files"].as_array().map_or_default(|a| {
        a.iter()
            .map(|f| {
                (
                    f["path"].as_str().unwrap_or_default().to_owned(),
                    f["status"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    })
}

/// (path, status) pairs from literals.
pub fn set(rows: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    rows.iter()
        .map(|(p, s)| ((*p).to_owned(), (*s).to_owned()))
        .collect()
}

/// The record types after `seq`, in order.
pub fn types_after(d: &D, chat: &str, seq: u64) -> Vec<String> {
    d.messages(chat)
        .iter()
        .filter(|r| r["seq"].as_u64().is_some_and(|s| s > seq) && !is_bring_back(r))
        .map(|r| r["type"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// CLOSED(t, by, closedAs, files) (the C1 bundle) for a chat with a clone and no gate run; answers the `finished` record and the task commit, if any.
pub fn closed(
    d: &D,
    chat: &str,
    clone: Option<&Path>,
    task: &str,
    by: &str,
    closed_as: &str,
    files: &[(&str, &str)],
) -> (Value, Option<String>) {
    let (rec, commit) = closed_on(d, chat, clone, task, by, closed_as, files);
    let mut gate = rec["gate"].clone();
    for key in ["review", "surface", "testFilesAtStart"] {
        let had = gate.as_object_mut().and_then(|g| g.remove(key));
        assert_eq!(had.is_some(), commit.is_some(), "O6 D2, I5: {key}: {rec}");
    }
    assert_eq!(gate, json!({ "ran": false }), "O3 D5: no gate run");
    let tf = recs(d, chat, "taskFinished")
        .into_iter()
        .find(|r| r["taskId"] == task)
        .expect("taskFinished");
    assert_eq!(tf["checks"], "noneRan");
    assert!(tf.get("gate").is_none(), "O3 P1: {tf}");
    (rec, commit)
}

/// [`closed`] without its checks on the gate's fields.
pub fn closed_on(
    d: &D,
    chat: &str,
    clone: Option<&Path>,
    task: &str,
    by: &str,
    closed_as: &str,
    files: &[(&str, &str)],
) -> (Value, Option<String>) {
    let msgs = d.messages(chat);
    let tf: Vec<&Value> = msgs
        .iter()
        .filter(|r| r["type"] == "taskFinished" && r["taskId"] == task)
        .collect();
    assert_eq!(tf.len(), 1, "one taskFinished for {task}: {msgs:#?}");
    let tf = tf[0];
    let seq = tf["seq"].as_u64().expect("seq");
    let fins: Vec<Value> = trecs(d, chat, "finished")
        .into_iter()
        .filter(|r| r["taskId"] == task)
        .collect();
    assert_eq!(
        fins.len(),
        1,
        "C3: one finished record: {:#?}",
        d.tasks(chat)
    );
    let rec = fins[0].clone();
    assert_eq!(rec["seq"], json!(seq), "C3 seq");
    assert_eq!(rec["lastSeq"], json!(seq), "C3 lastSeq");
    assert_eq!(rec["by"], by);
    assert_eq!(rec["closedAs"], closed_as);
    for k in ["outcome", "label", "review", "accepted"] {
        assert!(rec.get(k).is_none(), "spike (d): no {k}: {rec}");
    }
    assert_eq!(tf["by"], by);
    assert_eq!(tf["closedAs"], closed_as);
    assert_eq!(tf["flags"], rec["flags"]);
    assert_eq!(
        tf["filesChanged"],
        json!(rec["files"].as_array().map_or(0, Vec::len))
    );
    assert_eq!(file_set(&rec), set(files), "C3 files");
    // C1's order after the commit point.
    let after = types_after(d, chat, seq);
    let state_at = after
        .iter()
        .position(|t| t == "taskState")
        .unwrap_or_else(|| panic!("no taskState after taskFinished: {after:?}"));
    let terminal = msgs
        .iter()
        .find(|r| r["type"] == "taskState" && r["seq"].as_u64().is_some_and(|s| s > seq))
        .expect("terminal");
    assert_eq!(terminal["state"], "finished");
    assert_eq!(terminal["taskId"], task);
    assert!(terminal.get("reason").is_none(), "{terminal}");
    let before_state = &after[..state_at];
    let state_seq = terminal["seq"].as_u64().expect("seq");
    let handoffs = handoff_notes(d, chat, task);
    if by == "agent" {
        assert!(
            !before_state.is_empty() && before_state.iter().all(|t| t == "toolResult"),
            "C1 step 4: {after:?}"
        );
        if opened_with_handoff(d, chat, task) {
            assert_eq!(handoffs.len(), 1, "CH1: one handoff note: {after:?}");
            let note = &handoffs[0];
            assert_eq!(
                note["seq"],
                json!(state_seq + 1),
                "CH1: right after taskState finished"
            );
            assert_eq!(note["text"], handoff_text(&rec["files"]), "CH1 text");
            assert!(
                note.get("author").is_none() && note.get("spans").is_none(),
                "{note}"
            );
        }
    } else {
        assert!(
            handoffs.is_empty(),
            "CH2: no handoff note for a user close: {handoffs:?}"
        );
        // O3 E7: Mark done anyway stores its answer right after taskFinished.
        let answered = usize::from(after[0] == "gateCardAnswered");
        assert!(
            before_state[answered..].is_empty(),
            "C1, user close: {after:?}"
        );
        assert_eq!(
            after.get(state_at + 1).map(String::as_str),
            Some("harnessNote"),
            "Q7 note after taskState finished: {after:?}"
        );
    }
    let commit = rec["commit"].as_str().map(str::to_owned);
    assert_eq!(tf.get("commit").and_then(Value::as_str), commit.as_deref());
    if let Some(clone) = clone {
        let start = rec["startCommit"].as_str().expect("startCommit").to_owned();
        if let Some(x) = &commit {
            assert_eq!(
                parents(clone, x),
                std::slice::from_ref(&start),
                "K1: parent is S"
            );
            assert_eq!(&tip(clone), x, "BR at the task commit");
            assert_eq!(
                gout(clone, &["symbolic-ref", "HEAD"]),
                branch_ref(clone),
                "HEAD on BR"
            );
            assert_eq!(changed(clone, x), set(files), "the commit's paths");
            let tr = trailers(clone, x);
            assert_eq!(
                tr,
                [
                    format!("svapna-task: {task}"),
                    format!("svapna-chat: {chat}")
                ],
                "two trailers"
            );
            let pid = rec["patchId"].as_str().expect("patchId");
            assert_eq!(pid.len(), 40, "{pid}");
        } else {
            assert_eq!(tip(clone), start, "C4: BR back at S");
            assert!(rec["patchId"].is_null());
        }
    }
    assert!(
        matches!(d.meta(chat)["state"].as_str(), Some("idle")),
        "{}",
        d.meta(chat)
    );
    (rec, commit)
}

/// The handoff note's text for a task record's `files` (task-boundary CH1, HANDOFF(paths)).
pub fn handoff_text(files: &Value) -> String {
    let all: Vec<String> = files.as_array().map_or_default(|a| {
        a.iter()
            .map(|f| {
                let quoted =
                    serde_json::to_string(f["path"].as_str().unwrap_or_default()).expect("path");
                if f["status"] == "deleted" {
                    format!("{quoted} (deleted)")
                } else {
                    quoted
                }
            })
            .collect()
    });
    let mut paths = if all.is_empty() {
        "none".to_owned()
    } else {
        all.iter().take(50).cloned().collect::<Vec<_>>().join(", ")
    };
    if all.len() > 50 {
        paths.push_str(&format!(", and {} more", all.len() - 50));
    }
    format!(
        "[svapna harness note, not from the user] The previous task is finished. Its summary is in your finish_task call above. Files it changed: {paths}. File contents and long results from earlier tasks are shortened in this history; read a file again before you rely on it."
    )
}

/// The stored `handoff` notes of `task`.
pub fn handoff_notes(d: &D, chat: &str, task: &str) -> Vec<Value> {
    recs(d, chat, "harnessNote")
        .into_iter()
        .filter(|n| n["kind"] == "handoff" && n["taskId"] == task)
        .collect()
}

/// Whether `task`'s open record has a prompt version that stores the handoff note on repair (CH3: 4 and later).
pub fn opened_with_handoff(d: &D, chat: &str, task: &str) -> bool {
    trecs(d, chat, "")
        .iter()
        .find(|r| r["taskId"] == task)
        .and_then(|r| r["systemPromptVersion"].as_u64())
        .is_some_and(|v| v >= 4)
}

/// DISCARDED(t, files): answers the `discarded` record.
pub fn discarded(d: &D, chat: &str, clone: &Path, task: &str, files: &[(&str, &str)]) -> Value {
    let msgs = d.messages(chat);
    let td: Vec<&Value> = msgs
        .iter()
        .filter(|r| r["type"] == "taskDiscarded" && r["taskId"] == task)
        .collect();
    assert_eq!(td.len(), 1, "one taskDiscarded");
    let seq = td[0]["seq"].as_u64().expect("seq");
    let recs: Vec<Value> = trecs(d, chat, "discarded")
        .into_iter()
        .filter(|r| r["taskId"] == task)
        .collect();
    assert_eq!(recs.len(), 1, "X4: one discarded record");
    let rec = recs[0].clone();
    assert_eq!(rec["seq"], json!(seq));
    assert_eq!(rec["lastSeq"], json!(seq));
    assert_eq!(rec["by"], "user");
    for k in [
        "closedAs",
        "summary",
        "outcome",
        "label",
        "reason",
        "correction",
    ] {
        assert!(rec.get(k).is_none(), "M4: no {k}: {rec}");
        assert!(td[0].get(k).is_none(), "M4: no {k}: {}", td[0]);
    }
    assert_eq!(file_set(&rec), set(files), "X4 files");
    assert_eq!(
        td[0]["filesDiscarded"],
        json!(rec["files"].as_array().map_or(0, Vec::len))
    );
    assert_eq!(td[0]["flags"], rec["flags"]);
    assert_eq!(
        types_after(d, chat, seq)[..2],
        ["taskState".to_owned(), "harnessNote".to_owned()],
        "X4 then Q7"
    );
    let terminal = msgs
        .iter()
        .find(|r| r["type"] == "taskState" && r["seq"].as_u64() == Some(seq + 1))
        .expect("terminal");
    assert_eq!(terminal["state"], "discarded");
    assert!(terminal.get("reason").is_none());
    let start = rec["startCommit"].as_str().expect("startCommit");
    assert_eq!(tip(clone), start, "D1: BR at S");
    assert_eq!(tree(clone, "HEAD"), tree(clone, start));
    assert_eq!(
        gout(clone, &["status", "--porcelain", "--untracked-files=all"]),
        "",
        "the work tree is S's tree (ignored files aside)"
    );
    assert_eq!(d.meta(chat)["state"], "idle");
    rec
}

/// The closed and discarded notes' texts (Q7).
pub const CLOSED_NOTE: &str = "[svapna harness note, not from the user] The user closed the previous task; its changes were kept and committed.";
pub const DISCARDED_NOTE: &str = "[svapna harness note, not from the user] The user discarded the previous task's changes; the files are back as they were when that task started. Read before you edit.";
pub const REMINDER: &str = "[svapna harness note, not from the user] You changed files but haven't called finish_task. If the request is done, call finish_task with a short summary; if not, carry on or ask the user.";
pub const NOT_RUN_EARLIER: &str = "not run: an earlier call in this turn failed. Deal with that first, then call finish_task again.";
pub const NOT_RUN_FINISHING: &str = "not run: the task was being finished";
pub const NOTHING_CHANGED: &str = "Task finished; nothing had changed, so there is no commit.";

/// Waits up to 30 s for `f` to hold.
pub async fn eventually(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !f() {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Stops the daemon (`userQuit`), lets `cut` change its home as a crash at some point would have left it, and starts another daemon on that home with the same transport.
pub async fn crash_at(w: &World, d: D, opts: &Opts, cut: impl FnOnce(&Path)) -> D {
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let path = daemon.home().to_path_buf();
    let _ = daemon.stop().await.expect("stop");
    cut(&path);
    let d = restart_keys(w, home, tt, keys, key, opts);
    // The pipe listens only once start-up repair is done (P1.5 W7), so a handshake waits for it.
    let _ = d.client().await;
    d
}

fn restart_keys(
    w: &World,
    home: Root,
    tt: Tt,
    keys: MemoryKeyStore,
    key: String,
    opts: &Opts,
) -> D {
    start_on(w, home, tt, keys, key, opts)
}

/// As [`crash_at`], the new daemon holding queued resumes behind `gate` (P1.5 W6).
pub async fn crash_gated(
    w: &World,
    d: D,
    gate: &svapna_daemon_lib::ResumeGate,
    cut: impl FnOnce(&Path),
) -> D {
    use std::sync::Arc;

    use svapna_daemon_lib::provider::{GeminiOptions, KeyStore as _, TokioClock};
    use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let path = daemon.home().to_path_buf();
    let _ = daemon.stop().await.expect("stop");
    cut(&path);
    let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
    keys.set(&entry, &svapna_protocol::Secret::new(key.clone()))
        .expect("key");
    let daemon = TestDaemon::start_with_options(
        &home.path,
        TestParts {
            keys: Arc::new(keys.clone()),
            transport: Arc::new(tt.clone()),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
            resume_gate: Some(gate.clone()),
            tool_hook: None,
        },
        TestOptions {
            global_excludes: None,
            clones_root: Some(w.svwt.clone()),
            shell: None,
            auto: None,
        },
    )
    .expect("start");
    let d = D {
        daemon,
        tt,
        keys,
        home,
        key,
    };
    let _ = d.client().await;
    d
}

/// Rewrites a chat's `messages.jsonl` keeping only records for which `keep` holds, and `meta.json`'s cached `lastSeq` to match, as a crash before those records would have left it (P1.5 M3: the cache never runs ahead of the records).
pub fn keep_messages(home: &Path, chat: &str, keep: impl Fn(&Value) -> bool) {
    let p = home.join("chats").join(chat).join("messages.jsonl");
    let kept: Vec<Value> = jsonl(&p).into_iter().filter(|r| keep(r)).collect();
    std::fs::write(
        &p,
        kept.iter().map(|l| format!("{l}\n")).collect::<String>(),
    )
    .expect("messages");
    let last = kept.last().and_then(|r| r["seq"].as_u64()).unwrap_or(0);
    set_meta_last_seq(home, chat, last);
}

/// Sets `meta.json`'s cached `lastSeq`.
pub fn set_meta_last_seq(home: &Path, chat: &str, last: u64) {
    let m = home.join("chats").join(chat).join("meta.json");
    let mut meta: Value =
        serde_json::from_str(&std::fs::read_to_string(&m).expect("meta")).expect("meta json");
    meta["lastSeq"] = json!(last);
    std::fs::write(&m, meta.to_string()).expect("meta");
}

/// Appends a record to a chat's `messages.jsonl`.
pub fn append_message(home: &Path, chat: &str, record: &Value) {
    use std::io::Write as _;
    if let Some(seq) = record["seq"].as_u64() {
        set_meta_last_seq(home, chat, seq);
    }
    let p = home.join("chats").join(chat).join("messages.jsonl");
    let mut record = record.clone();
    if record.get("v").is_none() {
        record["v"] = json!(1);
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&p)
        .expect("open");
    writeln!(f, "{record}").expect("append");
}

/// Rewrites a chat's `tasks.jsonl` keeping only records for which `keep` holds.
pub fn keep_tasks(home: &Path, chat: &str, keep: impl Fn(&Value) -> bool) {
    let p = home.join("chats").join(chat).join("tasks.jsonl");
    let all = jsonl(&p);
    // A crash image before a close is before that close's P2.8 records too.
    let cut_close = all.iter().any(|r| r["type"] == "finished" && !keep(r));
    let kept: Vec<String> = all
        .into_iter()
        .filter(|r| {
            keep(r)
                && !(cut_close
                    && matches!(
                        r["type"].as_str(),
                        Some("bringBackStarted" | "broughtBack" | "bringBackHeld")
                    ))
        })
        .map(|r| r.to_string())
        .collect();
    std::fs::write(
        &p,
        kept.iter().map(|l| format!("{l}\n")).collect::<String>(),
    )
    .expect("tasks");
}

/// Appends a record to a chat's `tasks.jsonl`.
pub fn append_task(home: &Path, chat: &str, record: &Value) {
    use std::io::Write as _;
    let p = home.join("chats").join(chat).join("tasks.jsonl");
    let mut record = record.clone();
    if record.get("v").is_none() {
        record["v"] = json!(1);
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
        .expect("open");
    writeln!(f, "{record}").expect("append");
}

/// The seq of the first record of `kind` (and `pred`).
pub fn seq_of(d: &D, chat: &str, pred: impl Fn(&Value) -> bool) -> u64 {
    d.messages(chat)
        .iter()
        .find(|r| pred(r))
        .and_then(|r| r["seq"].as_u64())
        .expect("record")
}

/// The model copy text of each stored result, in order: (name, outcome, text).
pub fn results_of(d: &D, chat: &str) -> Vec<(String, String, String)> {
    d.messages(chat)
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .map(|r| {
            let copy = &r["modelCopy"];
            (
                r["name"].as_str().unwrap_or_default().to_owned(),
                r["outcome"].as_str().unwrap_or_default().to_owned(),
                copy["message"]
                    .as_str()
                    .or_else(|| copy["output"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
        .collect()
}

/// The text of the last user-role content of a request.
pub fn last_user(req: &Req) -> String {
    req.body["contents"]
        .as_array()
        .and_then(|a| a.iter().rev().find(|c| c["role"] == "user"))
        .and_then(|c| c["parts"][0]["text"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// Each content of a request as (role, first text part or function name).
pub fn contents(req: &Req) -> Vec<(String, String)> {
    req.body["contents"].as_array().map_or_default(|a| {
        a.iter()
            .map(|c| {
                let p = &c["parts"][0];
                let what = p["text"]
                    .as_str()
                    .map(str::to_owned)
                    .or_else(|| p["functionCall"]["name"].as_str().map(str::to_owned))
                    .or_else(|| {
                        p["functionResponse"]["name"]
                            .as_str()
                            .map(|n| format!("response:{n}"))
                    })
                    .unwrap_or_default();
                (c["role"].as_str().unwrap_or_default().to_owned(), what)
            })
            .collect()
    })
}

/// P1.5 C3 between consecutive requests, as C3+ across a task boundary (task-boundary CB6).
pub fn prefix_rule(reqs: &[Req]) {
    for (i, pair) in reqs.windows(2).enumerate() {
        c3_plus(&pair[0].body, &pair[1].body, &format!("pair {i}"));
    }
}

/// The text inside a function response for `name` in a request, if any.
pub fn response_text(req: &Req, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for c in req.body["contents"].as_array().into_iter().flatten() {
        for p in c["parts"].as_array().into_iter().flatten() {
            if p["functionResponse"]["name"] == name {
                out.push(p["functionResponse"]["response"].to_string());
            }
        }
    }
    out
}
