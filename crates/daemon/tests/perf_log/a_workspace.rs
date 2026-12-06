//! T-PERF-01 to 03: one `workspace timing` line per `prepare`, `commit_task` and `bring_back`, with `git_calls` equal to the git processes tried (perf Z0.1, Z0.2).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Prepared, WorkspaceEnv};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use crate::h::{Lab, Spy};
use crate::l::{self, Mark};
use crate::w;

const FIELDS: [&str; 5] = ["chat", "op", "duration_ms", "git_calls", "outcome"];

/// The one `workspace timing` line for `chat` since `mark`, with exactly Z0.2's fields and `op`.
fn one_line(mark: &Mark, chat: &ChatId, op: &str) -> Value {
    let lines: Vec<Value> = mark
        .lines(l::WORKSPACE)
        .into_iter()
        .filter(|v| v["chat"] == chat.to_string())
        .collect();
    assert_eq!(lines.len(), 1, "one {op} line: {lines:#?}");
    let line = lines.into_iter().next().unwrap_or_default();
    l::exact_keys(&line, &FIELDS);
    assert_eq!(line["op"], op, "{line}");
    line
}

/// The spy's calls so far.
fn calls(spy: &Spy) -> u64 {
    u64::try_from(spy.calls().len()).unwrap_or(u64::MAX)
}

/// Runs `prepare` with `env` and `cancel`; returns the result, its line and the wall time.
fn prepare(
    lab: &Lab,
    env: &WorkspaceEnv,
    chat: &ChatId,
    folder: &Path,
    cancel: &CancelToken,
) -> (Prepared, Value, u64) {
    let mark = Mark::now();
    let start = Instant::now();
    let out = workspace::prepare(env, &lab.store, chat, folder, 0, cancel, &mut |_| {});
    let wall = l::wall_ms(start);
    let line = one_line(&mark, chat, "prepare");
    (out, line, wall)
}

fn state(p: &Prepared) -> Option<WorkspaceState> {
    match p {
        Prepared::Done(r) => Some(r.state),
        Prepared::Cancelled => None,
    }
}

/// T-PERF-01: `prepare`'s line per outcome; `git_calls` equals the spy's count and `duration_ms` fits the wall time.
#[test]
fn perf01_prepare_line() {
    let _g = l::serial();
    let rows: [(&str, Value, Option<WorkspaceState>); 3] = [
        ("ready", json!({}), Some(WorkspaceState::Ready)),
        ("readOnly", json!({}), Some(WorkspaceState::ReadOnly)),
        (
            "failed",
            json!({ "hooks": [{ "sub": "init", "real": false, "exit": 1 }] }),
            Some(WorkspaceState::Failed),
        ),
    ];
    for (outcome, extra, want) in rows {
        let lab = Lab::new(&format!("perf01-{outcome}"));
        let _ = lab.r1();
        let spy = lab.spy(&extra);
        let env = lab.env_with_git(Some(spy.exe.clone()));
        let folder = if outcome == "readOnly" {
            let plain = lab.base().join("plain");
            std::fs::create_dir_all(&plain).expect("plain folder");
            plain
        } else {
            lab.repo.clone()
        };
        let chat = lab.chat_on(&folder);
        let (out, line, wall) = prepare(&lab, &env, &chat, &folder, &CancelToken::new());
        assert_eq!(state(&out), want, "{outcome}");
        assert_eq!(line["outcome"], outcome, "{line}");
        assert_eq!(line["chat"], chat.to_string(), "{line}");
        assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{outcome}: {line}");
        assert!(l::int(&line, "duration_ms") <= wall, "{line} vs {wall} ms");
    }
    let lab = Lab::new("perf01-cancelled");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "init" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let cancel = Arc::new(CancelToken::new());
    let pid_file = spy.dir.join("grandchild.pid");
    let canceller = {
        let cancel = Arc::clone(&cancel);
        let pid_file = pid_file.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            let deadline = start + Duration::from_secs(30);
            while !pid_file.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            cancel.cancel();
            start.elapsed()
        })
    };
    let (out, line, wall) = prepare(&lab, &env, &chat, &lab.repo, &cancel);
    let until_cancel = canceller.join().expect("canceller");
    assert!(pid_file.exists(), "the hung init never started");
    assert!(matches!(out, Prepared::Cancelled), "{out:?}");
    assert_eq!(line["outcome"], "cancelled", "{line}");
    assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{line}");
    let duration = l::int(&line, "duration_ms");
    assert!(duration <= wall, "{line} vs {wall} ms");
    assert!(
        u128::from(duration) + 1 >= until_cancel.as_millis(),
        "{line} ended before the cancel at {until_cancel:?}"
    );
}

/// T-PERF-02: `commit_task` and `bring_back` lines for a close by Done, errors, a hold and nothing to bring; `discard_task` has none.
#[test]
fn perf02_close_lines() {
    let _g = l::serial();
    let world = w::world("perf02");
    let spy = world.lab.spy(&json!({}));
    let env = world.lab.env_with_git(Some(spy.exe.clone()));
    let commit = |id: &str| {
        let before = calls(&spy);
        let mark = Mark::now();
        let start = Instant::now();
        let r = workspace::commit_task(&env, &world.lab.store, &world.chat, None, id, "task", None)
            .expect("task commit");
        let wall = l::wall_ms(start);
        let line = one_line(&mark, &world.chat, "commit_task");
        assert_eq!(line["outcome"], "ok", "{line}");
        assert_eq!(l::int(&line, "git_calls"), calls(&spy) - before, "{line}");
        assert!(l::int(&line, "duration_ms") <= wall, "{line} vs {wall} ms");
        world.finished(id, "done", r.commit.as_deref());
    };
    let bring = |trigger: BringTrigger<'_>| {
        let before = calls(&spy);
        let mark = Mark::now();
        let start = Instant::now();
        let o = world.bring_with(&env, trigger);
        let wall = l::wall_ms(start);
        let line = one_line(&mark, &world.chat, "bring_back");
        assert_eq!(line["outcome"], "ok", "{o:?}: {line}");
        assert_eq!(l::int(&line, "git_calls"), calls(&spy) - before, "{line}");
        assert!(l::int(&line, "duration_ms") <= wall, "{line} vs {wall} ms");
        o
    };
    w::put(&world.clone, "src/a.txt", "a1 changed\n");
    commit(w::T1);
    assert!(
        matches!(
            bring(BringTrigger::Closed(w::T1)),
            BringOutcome::Brought { .. }
        ),
        "T1 brought back"
    );
    assert_eq!(bring(BringTrigger::Closed(w::T3)), BringOutcome::Nothing);
    w::put(&world.clone, "src/b.txt", "b from the task\n");
    commit(w::T2);
    w::put(&world.lab.repo, "src/b.txt", "b from the user\n");
    let held = bring(BringTrigger::Closed(w::T2));
    assert!(matches!(held, BringOutcome::Held(_)), "{held:?}");
    let mark = Mark::now();
    let _ = workspace::discard_task(&env, &world.lab.store, &world.chat, None, None);
    assert!(
        mark.lines(l::WORKSPACE).is_empty(),
        "discard_task wrote a line"
    );

    let lab = Lab::new("perf02-errors");
    let _ = lab.r1();
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let mark = Mark::now();
    let r = workspace::commit_task(&env, &lab.store, &chat, None, w::T1, "task", None);
    assert!(r.is_err(), "commit with no workspace: {r:?}");
    let line = one_line(&mark, &chat, "commit_task");
    assert_eq!(line["outcome"], "error", "{line}");
    assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{line}");
    let mark = Mark::now();
    let r = workspace::bring_back(&env, &lab.store, &chat, BringTrigger::Click);
    assert!(r.is_err(), "bring back with no workspace: {r:?}");
    assert_eq!(one_line(&mark, &chat, "bring_back")["outcome"], "error");

    let world = w::world("perf02-version");
    w::put(&world.clone, "src/a.txt", "a1 changed\n");
    world.task(w::T1, "done", |_| {});
    let spy = world.lab.spy(&json!({ "version": "<fail>" }));
    let env = world.lab.env_with_git(Some(spy.exe.clone()));
    let mark = Mark::now();
    let r = workspace::bring_back(
        &env,
        &world.lab.store,
        &world.chat,
        BringTrigger::Closed(w::T1),
    );
    assert!(r.is_err(), "an unreadable git version: {r:?}");
    let line = one_line(&mark, &world.chat, "bring_back");
    assert_eq!(line["outcome"], "error", "{line}");
    assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{line}");
    assert!(calls(&spy) >= 1, "the --version call reached the spy");
}

/// T-PERF-03: `git_calls` counts failed starts, a failing `--version` and a timed-out call.
#[test]
fn perf03_git_calls_edges() {
    let _g = l::serial();
    let lab = Lab::new("perf03-missing");
    let _ = lab.r1();
    let env = lab.env_with_git(Some(lab.base().join("no-such-git.exe")));
    let chat = lab.chat();
    let (out, line, _) = prepare(&lab, &env, &chat, &lab.repo, &CancelToken::new());
    assert_eq!(state(&out), Some(WorkspaceState::ReadOnly));
    assert_eq!(line["outcome"], "readOnly", "{line}");
    let n = l::int(&line, "git_calls");
    assert!(n >= 1, "a failed start is a git call: {line}");
    println!("perf03 missing git: {n} start attempts");

    let lab = Lab::new("perf03-version");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "version": "<fail>" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let (out, line, _) = prepare(&lab, &env, &chat, &lab.repo, &CancelToken::new());
    assert_eq!(state(&out), Some(WorkspaceState::ReadOnly));
    assert!(calls(&spy) >= 1, "the --version call reached the spy");
    assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{line}");

    let lab = Lab::new("perf03-timeout");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "rev-parse" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let (out, line, _) = prepare(&lab, &env, &chat, &lab.repo, &CancelToken::new());
    assert_eq!(state(&out), Some(WorkspaceState::ReadOnly));
    assert_eq!(l::int(&line, "git_calls"), calls(&spy), "{line}");
    assert!(l::int(&line, "duration_ms") >= 10_000, "{line}");
}
