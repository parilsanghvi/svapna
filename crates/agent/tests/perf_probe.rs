//! Perf probes (perf Z0.6, T-PERF-10): ignored, print their numbers and assert nothing. Run with `cargo test --release -p svapna-agent --test perf_probe -- --ignored --nocapture`.
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture builds its text with plain formatting"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "a probe compares the job spawn with a plain one"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "p2_2/h.rs"]
mod h;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_agent::CancelToken;
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::{self, BringTrigger, Prepared, WorkspaceEnv};
use svapna_winsys::command::JobCommand;

use h::{Lab, Spy};

const RUNS: usize = 5;
const TASK: &str = "0193a1b2-0000-7000-8000-0000000000aa";

/// A checkout with `files` committed files in folders of 100.
fn repo(label: &str, files: usize) -> Lab {
    let lab = Lab::new(label);
    lab.hg(&lab.repo, &["init", "-q"]);
    for i in 0..files {
        h::put(
            &lab.repo,
            &format!("d{:03}/f{i:05}.txt", i / 100),
            format!("file {i}\n"),
        );
    }
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "base"]);
    lab
}

/// One prepare and one close (commit by Done, then bring back) of a one-file change; the times, or `None` if a step did not finish.
fn round(lab: &Lab, env: &WorkspaceEnv) -> Option<(Duration, Duration, Duration)> {
    let chat = lab.chat();
    let t = Instant::now();
    let Prepared::Done(rec) = workspace::prepare(
        env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    ) else {
        return None;
    };
    let prepare = t.elapsed();
    let clone = PathBuf::from(rec.path?);
    let start = lab.hg(&clone, &["rev-parse", "HEAD"]);
    h::put(&clone, "d000/f00000.txt", "changed\n");
    let t = Instant::now();
    let r =
        workspace::commit_task(env, &lab.store, &chat, Some(&start), TASK, "probe", None).ok()?;
    let commit = t.elapsed();
    for record in [
        json!({ "type": "task", "taskId": TASK, "startCommit": start }),
        json!({ "type": "finished", "taskId": TASK, "closedAs": "done", "by": "user", "commit": r.commit }),
    ] {
        lab.store.append_task(&chat, record.as_object()?).ok()?;
    }
    let t = Instant::now();
    workspace::bring_back(env, &lab.store, &chat, BringTrigger::Closed(TASK)).ok()?;
    let bring = t.elapsed();
    lab.hg(&lab.repo, &["checkout", "--", "."]);
    Some((prepare, commit, bring))
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The median and p90 of `times`, in ms.
fn stats(times: &mut [Duration]) -> (f64, f64) {
    times.sort();
    if times.is_empty() {
        return (0.0, 0.0);
    }
    let p90 = (times.len() * 9).div_ceil(10).saturating_sub(1);
    (ms(times[times.len() / 2]), ms(times[p90]))
}

/// (a) `prepare` and a close on a 2-file and a 5,000-file repo, median of 5 runs each, without the spy.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
fn probe_a_prepare_and_close() {
    for files in [2, 5_000] {
        let lab = repo(&format!("probe-a-{files}"), files);
        let (mut p, mut c, mut b) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..RUNS {
            if let Some((pt, ct, bt)) = round(&lab, &lab.env) {
                p.push(pt);
                c.push(ct);
                b.push(bt);
            }
        }
        let close: Vec<Duration> = c.iter().zip(&b).map(|(c, b)| *c + *b).collect();
        println!(
            "probe a: {files} files, {} runs: prepare median {:.0} ms, commit_task {:.0} ms, bring_back {:.0} ms, close {:.0} ms",
            p.len(),
            stats(&mut p).0,
            stats(&mut c).0,
            stats(&mut b).0,
            stats(&mut close.clone()).0
        );
    }
}

fn spy_count(spy: &Spy) -> usize {
    spy.calls().len()
}

/// (b) git calls per operation, counted by the P2.2 spy git (one run on the 2-file repo).
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
fn probe_b_git_calls() {
    let lab = repo("probe-b", 2);
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let before = spy_count(&spy);
    let out = workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    );
    let prepared = spy_count(&spy) - before;
    let Prepared::Done(rec) = out else {
        println!("probe b: prepare was cancelled");
        return;
    };
    let Some(clone) = rec.path.map(PathBuf::from) else {
        println!("probe b: no clone ({:?})", rec.state);
        return;
    };
    let start = lab.hg(&clone, &["rev-parse", "HEAD"]);
    h::put(&clone, "d000/f00000.txt", "changed\n");
    let before = spy_count(&spy);
    let r = workspace::commit_task(&env, &lab.store, &chat, Some(&start), TASK, "probe", None);
    let committed = spy_count(&spy) - before;
    let commit = r.ok().and_then(|r| r.commit);
    for record in [
        json!({ "type": "task", "taskId": TASK, "startCommit": start }),
        json!({ "type": "finished", "taskId": TASK, "closedAs": "done", "by": "user", "commit": commit }),
    ] {
        if let Some(o) = record.as_object() {
            let _ = lab.store.append_task(&chat, o);
        }
    }
    let before = spy_count(&spy);
    let _ = workspace::bring_back(&env, &lab.store, &chat, BringTrigger::Closed(TASK));
    let brought = spy_count(&spy) - before;
    println!(
        "probe b: git calls: prepare {prepared}, commit_task {committed}, bring_back {brought}, close {}",
        committed + brought
    );
}

/// (c) 50 spawns of `git --version` through `spawn_in_job` and through a plain spawn, median and p90.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
fn probe_c_spawns() {
    let git = h::git_exe();
    let command = |git: &Path| {
        let mut cmd = Command::new(git);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd
    };
    let mut job = Vec::new();
    let mut plain = Vec::new();
    for _ in 0..50 {
        let t = Instant::now();
        let mut cmd = JobCommand::new(&git);
        cmd.arg("--version");
        if let Ok((mut child, _job)) = svapna_winsys::job::spawn_in_job(&cmd) {
            let _ = child.wait();
            job.push(t.elapsed());
        }
        let t = Instant::now();
        if command(&git).status().is_ok() {
            plain.push(t.elapsed());
        }
    }
    let (jm, j90) = stats(&mut job);
    let (pm, p90) = stats(&mut plain);
    println!(
        "probe c: git --version x50: spawn_in_job median {jm:.1} ms p90 {j90:.1} ms ({} ok); plain median {pm:.1} ms p90 {p90:.1} ms ({} ok)",
        job.len(),
        plain.len()
    );
}

/// (d) What a look at the user's folder costs before a task: N1's checks with their walk, git's status, and hashing ten changed files.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
fn probe_d_look_at_the_folder() {
    for (files, ignored) in [(2_000, 0), (20_000, 0), (20_000, 50_000), (100_000, 0)] {
        let lab = repo(&format!("probe-d-{files}-{ignored}"), files);
        if ignored > 0 {
            h::put(&lab.repo, ".gitignore", "node_modules/\n");
            for i in 0..ignored {
                h::put(
                    &lab.repo,
                    &format!("node_modules/p{:04}/f{i:05}.js", i / 50),
                    "x\n",
                );
            }
        }
        let changed: Vec<String> = (0..10).map(|i| format!("d000/f{i:05}.txt")).collect();
        for path in &changed {
            h::put(&lab.repo, path, "changed\n");
        }
        let mut hash = vec!["hash-object", "--"];
        hash.extend(changed.iter().map(String::as_str));
        let (mut checks, mut status, mut hashes) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..=RUNS {
            let t = Instant::now();
            let ok = workspace::clone_check(&lab.env, &lab.repo).is_ok();
            checks.push(t.elapsed());
            assert!(ok, "the folder would get a clone");
            let t = Instant::now();
            lab.hg(
                &lab.repo,
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain=v2",
                    "-z",
                    "--untracked-files=all",
                    "--ignore-submodules=all",
                    "--no-renames",
                ],
            );
            status.push(t.elapsed());
            let t = Instant::now();
            lab.hg(&lab.repo, &hash);
            hashes.push(t.elapsed());
        }
        let first = ms(checks[0] + status[0] + hashes[0]);
        let (c, s, o) = (
            stats(&mut checks[1..]).0,
            stats(&mut status[1..]).0,
            stats(&mut hashes[1..]).0,
        );
        println!(
            "probe d: {files} files, {ignored} ignored: checks {c:.0} ms, status {s:.0} ms, ten hashes {o:.0} ms, together {:.0} ms (first look {first:.0} ms)",
            c + s + o
        );
    }
}

/// (e) What a whole catch-up costs before a task: with nothing changed and with ten changed files. `PROBE_FILES` picks one size.
#[test]
#[ignore = "perf probe: run on demand with --ignored --nocapture"]
fn probe_e_catch_up() {
    let only = std::env::var("PROBE_FILES")
        .ok()
        .and_then(|n| n.parse().ok());
    for files in only.map_or_else(|| vec![200, 2_000, 20_000], |n| vec![n]) {
        let lab = repo(&format!("probe-e-{files}"), files);
        let chat = lab.chat();
        lab.prepare(&chat, &lab.repo);
        let once = |env: &WorkspaceEnv| {
            let request = workspace::CatchUpRequest {
                env,
                store: &lab.store,
                chat: &chat,
                task_id: TASK,
                cancel: None,
                limits: workspace::CatchUpLimits::default(),
            };
            let t = Instant::now();
            let got = workspace::catch_up(&request, &mut |_, _| Ok(())).expect("a catch-up");
            (ms(t.elapsed()), got.events)
        };
        let nothing: Vec<f64> = (0..=RUNS)
            .map(|_| {
                let (time, events) = once(&lab.env);
                assert!(events.is_empty(), "{events:?}");
                time
            })
            .collect();
        let ten: Vec<f64> = (0..=RUNS)
            .map(|run| {
                for i in 0..10 {
                    let path = format!("d000/f{i:05}.txt");
                    h::put(&lab.repo, &path, format!("changed {run}\n"));
                }
                let (time, events) = once(&lab.env);
                assert_eq!(events.len(), 1, "{events:?}");
                time
            })
            .collect();
        println!(
            "probe e: {files} files: nothing changed {nothing:.0?} ms, ten changed {ten:.0?} ms"
        );
    }
}

#[test]
#[ignore = "a measurement, not a check"]
fn probe_f_many_new_files() {
    for new in [10, 500, 6_000, 19_000] {
        let lab = repo(&format!("probe-f-{new}"), 200);
        let chat = lab.chat();
        lab.prepare(&chat, &lab.repo);
        for i in 0..new {
            h::put(
                &lab.repo,
                &format!("new{:02}/f{i:05}.txt", i % 40),
                format!("new {i}\n"),
            );
        }
        let steps = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let t = Instant::now();
        let seen = steps.clone();
        let mut last_read = String::new();
        svapna_agent::seams::set_catch_up_hook(Some(Box::new(move |step| {
            let at = format!("{:.0}", ms(t.elapsed()));
            let mut seen = seen.lock().expect("steps");
            if let CatchUpStep::Reading(_) = step {
                if last_read.is_empty() {
                    seen.push(format!("first read {at}"));
                }
                last_read = at;
            } else {
                if *step == CatchUpStep::Looked {
                    seen.push(format!("last read {last_read}"));
                }
                seen.push(format!("{step:?} {at}"));
            }
        })));
        let request = workspace::CatchUpRequest {
            env: &lab.env,
            store: &lab.store,
            chat: &chat,
            task_id: TASK,
            cancel: None,
            limits: workspace::CatchUpLimits {
                time: std::time::Duration::from_secs(300),
                ..workspace::CatchUpLimits::default()
            },
        };
        workspace::catch_up(&request, &mut |_, _| Ok(())).expect("a catch-up");
        svapna_agent::seams::set_catch_up_hook(None);
        println!(
            "probe f: {new} new files: {:.0} ms, {:?}",
            ms(t.elapsed()),
            steps.lock().expect("steps")
        );
    }
}
