//! Jobs, time limits and Stop (J1 to J5, T1, T2, K1, K2; A1, A4, A10, A13): T-P2.3-45 to 57.

use std::io::Read as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use svapna_agent::shell::{AgentJob, INTERRUPTED, Timeout, cut_timeout_note, timeout_message};
use svapna_policy::ShellKind;
use svapna_winsys::command::{JobCommand, Stdio};

use crate::h::{self, Lab, Opts};

/// T-P2.3-45, 51: a running command's processes are agent processes; the test process, unrelated processes and svapna's own git calls are not (J1, J2, J5, A13; the coder's reading of Q29: an exited pid is an error, which P2.4 must treat as refused).
#[test]
fn t45_t51_agent_process_check() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t45");
    let job = AgentJob::new().expect("job");
    std::thread::scope(|s| {
        let run = s.spawn(|| {
            h::run_opts(
                b,
                &lab.ws,
                "bash -c 'sleep 3' & echo $(cat /proc/$!/winpid); wait",
                &Opts {
                    job: Some(&job),
                    ..Opts::default()
                },
            )
        });
        assert!(
            h::wait_for(Duration::from_secs(10), || h::agent_pids(&job).iter().any(
                |p| svapna_winsys::launch::process_exe_names().is_ok_and(|n| n
                    .iter()
                    .any(|(q, x)| q == p && x.to_string_lossy().eq_ignore_ascii_case("sleep.exe")))
            )),
            "the command's processes never showed up in the agent job"
        );
        let pids = h::agent_pids(&job);
        let names = svapna_winsys::launch::process_exe_names().expect("snapshot");
        let has = |n: &str| {
            pids.iter().any(|p| {
                names
                    .iter()
                    .any(|(q, x)| q == p && x.to_string_lossy().eq_ignore_ascii_case(n))
            })
        };
        assert!(has("bash.exe"), "{pids:?}");
        assert!(
            has("sleep.exe"),
            "the grandchild sleep is not an agent process"
        );
        assert!(
            !job.contains(std::process::id()).expect("self"),
            "the test process counted as an agent process"
        );
        let git =
            svapna_store::locate_git(&svapna_store::GitLocatorInputs::from_system()).expect("git");
        let mut cmd = JobCommand::new(git);
        cmd.args(["hash-object", "--stdin"]).stdin(Stdio::Piped);
        let (mut child, git_job) =
            svapna_winsys::job::spawn_in_job(&cmd).expect("svapna-style git call");
        assert!(
            !job.contains(child.id()).expect("git"),
            "svapna's own git call is an agent process (J5)"
        );
        drop(child.stdin.take());
        let _ = child.wait();
        drop(git_job);
        let r = run.join().expect("run");
        assert!(r.ok, "{}", r.model_text);
        let grandchild = h::numbers(&r.log_text)[0];
        assert!(
            !matches!(job.contains(grandchild), Ok(true)),
            "an exited process still counts as an agent process (its id may since have been reused, so Ok(false) is allowed)"
        );
    });
}

/// T-P2.3-46 (real launchers): processes started through `cmd start` and `Start-Process` stay inside the job and are gone with the run (J4, A10).
#[test]
fn t46_launchers_stay_inside() {
    let lab = Lab::new("t46");
    let job = AgentJob::new().expect("job");
    let ps = h::powershell();
    let seen = AtomicBool::new(false);
    std::thread::scope(|s| {
        let run = s.spawn(|| h::run_opts(&ps, &lab.ws, "(Start-Process ping -ArgumentList '-n','4','127.0.0.1' -WindowStyle Hidden -PassThru).Id; Start-Sleep 2", &Opts { job: Some(&job), ..Opts::default() }));
        let names = || svapna_winsys::launch::process_exe_names().expect("snapshot");
        let found = h::wait_for(Duration::from_secs(10), || {
            let all = names();
            all.iter().any(|(p, n)| {
                n.to_string_lossy().eq_ignore_ascii_case("PING.EXE")
                    && job.contains(*p).unwrap_or(false)
            })
        });
        seen.store(found, Ordering::SeqCst);
        let r = run.join().expect("run");
        assert!(r.ok, "{}", r.model_text);
        let pid = h::numbers(&r.log_text)[0];
        assert!(!h::alive_named(pid, "PING.EXE"));
    });
    assert!(
        seen.load(Ordering::SeqCst),
        "Start-Process's ping was not in the agent job"
    );
}

/// T-P2.3-48: stopping or timing out one command leaves another chat's command running (J1, A10).
#[test]
fn t48_one_command_only() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t48");
    for by_timeout in [false, true] {
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            let other = s.spawn(|| h::run_in(b, &lab, "echo started; sleep 3; echo done"));
            let a = s.spawn(|| {
                let o = if by_timeout {
                    Opts {
                        timeout: h::secs(1),
                        ..Opts::default()
                    }
                } else {
                    Opts {
                        stop: Some(&stop),
                        ..Opts::default()
                    }
                };
                h::run_opts(b, &lab.ws, "sleep 30", &o)
            });
            std::thread::sleep(Duration::from_secs(1));
            stop.store(true, Ordering::SeqCst);
            let ra = a.join().expect("a");
            assert!(
                if by_timeout { ra.timed_out } else { ra.stopped },
                "{}",
                ra.model_text
            );
            let rb = other.join().expect("b");
            assert_eq!(rb.log_text, "started\ndone\n");
            assert!(rb.ok && !rb.stopped && !rb.timed_out && !rb.leftovers_stopped);
        });
    }
}

/// T-P2.3-49: every agent process dies with the daemon: killed, crashed or returning (J3, N2, A10, K2).
#[test]
fn t49_daemon_death_kills_agent_processes() {
    if h::is_child() {
        let piddir = std::path::PathBuf::from(std::env::var_os("P23_PIDS").expect("pids"));
        let mode = std::env::var("P23_MODE").unwrap_or_default();
        let lab = Lab::new("t49c");
        let mut runs: Vec<(svapna_agent::shell::Shell, String)> = Vec::new();
        let pf = piddir.join("b.txt").to_string_lossy().replace('\\', "/");
        if let Some(b) = h::bash() {
            runs.push((b.clone(), format!("sleep 300 & echo $(cat /proc/$!/winpid) >> '{pf}'; bash -c 'sleep 300' & echo $(cat /proc/$!/winpid) >> '{pf}'; wait")));
        }
        runs.push((
            h::powershell(),
            format!(
                "Set-Content -Path '{}' -Value $PID; Start-Sleep 300",
                piddir.join("p.txt").display()
            ),
        ));
        let want = if runs.len() == 2 { 3 } else { 1 };
        std::thread::scope(|s| {
            for (shell, cmd) in &runs {
                let ws = lab.ws.clone();
                s.spawn(move || {
                    h::run_opts(
                        shell,
                        &ws,
                        cmd,
                        &Opts {
                            timeout: h::secs(400),
                            ..Opts::default()
                        },
                    )
                });
            }
            assert!(h::wait_for(Duration::from_secs(30), || read_pids(&piddir)
                .len()
                >= want));
            std::fs::write(piddir.join("ready"), "").expect("ready");
            assert!(h::wait_for(Duration::from_secs(60), || piddir
                .join("go")
                .exists()));
            match mode.as_str() {
                "crash" => std::process::abort(),
                "return" => std::process::exit(0),
                _ => std::thread::sleep(Duration::from_secs(600)),
            }
        });
        return;
    }
    for mode in ["kill", "crash", "return"] {
        let lab = Lab::new("t49");
        let piddir = lab.root.join("pids");
        std::fs::create_dir_all(&piddir).expect("pid dir");
        let exe = std::env::current_exe().expect("exe");
        let child = svapna_winsys::spawn::spawn(
            std::process::Command::new(exe)
                .args([
                    "d_jobs::t49_daemon_death_kills_agent_processes",
                    "--exact",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(h::CHILD, "1")
                .env("P23_PIDS", &piddir)
                .env("P23_MODE", mode)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null()),
        )
        .expect("stand-in daemon");
        let mut child = h::KillOnDrop(child);
        assert!(
            h::wait_for(Duration::from_secs(60), || piddir.join("ready").exists()),
            "{mode}: the commands never started"
        );
        let pids = read_pids(&piddir);
        let running = |pids: &[u32]| -> Vec<(u32, String)> {
            svapna_winsys::launch::process_exe_names()
                .expect("snapshot")
                .into_iter()
                .filter(|(p, _)| pids.contains(p))
                .map(|(p, n)| (p, n.to_string_lossy().to_ascii_lowercase()))
                .collect()
        };
        let before = running(&pids);
        assert!(!before.is_empty(), "{mode}: nothing running: {pids:?}");
        if mode == "kill" {
            child.0.kill().expect("kill stand-in daemon");
        } else {
            std::fs::write(piddir.join("go"), "").expect("go");
        }
        let _ = child.0.wait();
        let gone = Instant::now();
        // C24.23: the 1 s limit holds at full strength only; a pull request run waits up to the 30 s hang guard.
        let window = Duration::from_secs(if h::full() { 1 } else { 30 });
        assert!(
            h::wait_for(window, || running(&pids)
                .iter()
                .all(|now| !before.contains(now))),
            "{mode}: agent processes outlived the daemon: {pids:?}"
        );
        if h::full() {
            assert!(gone.elapsed() <= Duration::from_millis(1100));
        }
    }
}

fn read_pids(dir: &std::path::Path) -> Vec<u32> {
    ["b.txt", "p.txt"]
        .iter()
        .flat_map(|f| h::numbers(&std::fs::read_to_string(dir.join(f)).unwrap_or_default()))
        .collect()
}

/// T-P2.3-50: command jobs don't leak handles (J3, X11); heavy, on demand.
#[test]
#[ignore = "on demand (p2_3_heavy): 1,000 runs"]
fn t50_p2_3_heavy_no_handle_leak() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t50");
    let count = || {
        let out = h::output(std::process::Command::new("powershell").args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {}).HandleCount", std::process::id()),
        ]))
        .expect("handle count");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<i64>()
            .expect("count")
    };
    let before = count();
    for _ in 0..500 {
        assert!(h::run_in(b, &lab, "true").ok);
    }
    let mid = count();
    for _ in 0..500 {
        assert!(h::run_in(b, &lab, "true").ok);
    }
    let after = count();
    assert!(
        (after - before).abs() <= 40 && after - mid <= 20,
        "{before} {mid} {after}"
    );
}

/// T-P2.3-52: a daemon that is itself inside a kill-on-close job still runs commands in nested jobs (J1, J2, J5).
#[test]
fn t52_daemon_inside_a_job() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let lab = Lab::new("t52c");
        let job = AgentJob::new().expect("agent job inside an outer job");
        let r = h::run_opts(
            b,
            &lab.ws,
            "echo ok",
            &Opts {
                job: Some(&job),
                ..Opts::default()
            },
        );
        assert_eq!(r.log_text, "ok\n", "{}", r.model_text);
        assert!(!job.contains(std::process::id()).expect("self"));
        return;
    }
    let exe = std::env::current_exe().expect("exe");
    let mut cmd = JobCommand::new(exe);
    cmd.args([
        "d_jobs::t52_daemon_inside_a_job",
        "--exact",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(h::CHILD, "1")
    .stdout(Stdio::Piped);
    let (mut child, outer) =
        svapna_winsys::job::spawn_in_job(&cmd).expect("stand-in daemon in an outer job");
    let mut text = Vec::new();
    let mut stdout = child.stdout.take().expect("a piped output");
    stdout.read_to_end(&mut text).expect("read");
    let status = child.wait().expect("child");
    drop(outer);
    let text = String::from_utf8_lossy(&text);
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

/// T-P2.3-53: the effective timeout (T1, A4; the coder's reading of Q27: a request of 0 becomes 1).
#[test]
fn t53_effective_timeout() {
    let t = |req: Option<u64>, def: u32, max: u32| {
        Timeout {
            requested_seconds: req,
            default_seconds: def,
            max_seconds: max,
        }
        .effective()
    };
    assert_eq!(t(None, 120, 600), (120, false));
    assert_eq!(t(None, 2, 600), (2, false));
    assert_eq!(t(Some(1), 120, 600), (1, false));
    assert_eq!(t(Some(3), 120, 2), (2, true));
    assert_eq!(t(Some(600), 120, 600), (600, false));
    assert_eq!(t(Some(601), 120, 600), (600, true));
    assert_eq!(t(Some(u64::MAX), 120, 600), (600, true));
    assert_eq!(t(None, 700, 600), (600, false));
    assert_eq!(t(Some(0), 120, 600), (1, false));
    assert_eq!(
        cut_timeout_note(3, 2),
        "(the requested limit of 3 s is above the maximum, so the command ran with 2 s)"
    );
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t53");
    let started = Instant::now();
    let o = Opts {
        timeout: Timeout {
            requested_seconds: Some(3),
            default_seconds: 120,
            max_seconds: 2,
        },
        ..Opts::default()
    };
    let r = h::run_opts(b, &lab.ws, "sleep 10", &o);
    let took = started.elapsed();
    assert!(r.timed_out, "{took:?}");
    if h::full() {
        assert!(took < Duration::from_millis(3500), "{took:?}");
    }
    assert!(
        r.model_text.contains(&timeout_message(2)),
        "{}",
        r.model_text
    );
    assert!(
        r.model_text.contains(&cut_timeout_note(3, 2)),
        "{}",
        r.model_text
    );
    let o = Opts {
        timeout: Timeout {
            requested_seconds: None,
            default_seconds: 1,
            max_seconds: 600,
        },
        ..Opts::default()
    };
    let r = h::run_opts(b, &lab.ws, "sleep 10", &o);
    assert!(r.timed_out && r.model_text.contains("[timed out after 1 s]"));
}

/// T-P2.3-54: a timeout stops the whole tree and says so (T2, A4, J1).
#[test]
fn t54_timeout_kills_and_reports() {
    let lab = Lab::new("t54");
    let mut rows: Vec<(svapna_agent::shell::Shell, &str)> =
        vec![(h::powershell(), "Write-Output start; Start-Sleep 10")];
    if let Some(b) = h::bash() {
        rows.push((b.clone(), "echo start; sleep 10"));
        rows.push((b.clone(), "echo start; bash -c \"sleep 10 & sleep 10\""));
    }
    for (shell, cmd) in rows {
        let job = AgentJob::new().expect("job");
        let started = Instant::now();
        let r = h::run_opts(
            &shell,
            &lab.ws,
            cmd,
            &Opts {
                timeout: h::secs(2),
                job: Some(&job),
                ..Opts::default()
            },
        );
        let took = started.elapsed();
        assert!(took >= Duration::from_secs(2), "{cmd}: {took:?}");
        if h::full() {
            assert!(took < Duration::from_millis(3500), "{cmd}: {took:?}");
        }
        assert!(
            !r.ok && r.timed_out && !r.stopped && r.exit_code.is_none(),
            "{cmd}"
        );
        let m = &r.model_text;
        let start = m.find("start").expect("output so far");
        let status = m.find("[timed out after 2 s]").expect("status line");
        assert!(start < status, "{m}");
        assert!(m.contains(&timeout_message(2)), "{m}");
        assert_eq!(r.display, format!("ran {cmd} (timed out)"));
        assert_eq!(r.log_fields()["timedOut"], true);
        assert!(r.log_fields()["exitCode"].is_null());
        assert!(
            h::agent_pids(&job).is_empty(),
            "{cmd}: processes survived the timeout"
        );
    }
}

/// T-P2.3-55: a shell that exits before its limit is not timed out, even with leftovers (T2, X11).
#[test]
fn t55_exit_before_limit() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t55");
    for cmd in ["sleep 1000 &", "(sleep 1000 &); sleep 1.2"] {
        let r = h::run_opts(
            b,
            &lab.ws,
            cmd,
            &Opts {
                timeout: h::secs(2),
                ..Opts::default()
            },
        );
        assert!(
            r.ok && !r.timed_out && r.leftovers_stopped,
            "{cmd}: {}",
            r.model_text
        );
        assert!(!r.model_text.contains("ran past"));
    }
}

/// T-P2.3-56: Stop ends a chain of shells and its background children within a second (K1, A1, D21).
#[test]
fn t56_stop_kills_tree() {
    let lab = Lab::new("t56");
    let mut rows: Vec<(svapna_agent::shell::Shell, &str, usize)> = vec![(
        h::powershell(),
        "Write-Output go; cmd /c \"powershell -NoProfile -Command Start-Sleep 300\"",
        3,
    )];
    if let Some(b) = h::bash() {
        rows.push((
            b.clone(),
            "echo go; bash -c \"bash -c 'bash -c \\\"sleep 300 & sleep 300\\\"'\"",
            5,
        ));
        rows.push((
            b.clone(),
            "echo go; cmd //c \"powershell -NoProfile -Command Start-Sleep 300\"",
            4,
        ));
    }
    for (shell, cmd, at_least) in rows {
        let job = AgentJob::new().expect("job");
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            let run = s.spawn(|| {
                h::run_opts(
                    &shell,
                    &lab.ws,
                    cmd,
                    &Opts {
                        stop: Some(&stop),
                        job: Some(&job),
                        ..Opts::default()
                    },
                )
            });
            assert!(
                h::wait_for(Duration::from_secs(20), || h::agent_pids(&job).len()
                    >= at_least),
                "{cmd}: the chain never started"
            );
            std::thread::sleep(Duration::from_millis(300));
            let pids = h::agent_pids(&job);
            let fired = Instant::now();
            stop.store(true, Ordering::SeqCst);
            let names = || svapna_winsys::launch::process_exe_names().expect("snapshot");
            let working = || {
                let all = names();
                h::agent_pids(&job)
                    .into_iter()
                    .filter(|p| {
                        all.iter().any(|(q, n)| {
                            q == p && !n.to_string_lossy().eq_ignore_ascii_case("conhost.exe")
                        })
                    })
                    .count()
            };
            assert!(
                h::wait_for(Duration::from_millis(1000), || working() == 0),
                "{cmd}: processes survived the stop by a second"
            );
            let r = run.join().expect("run");
            assert!(
                fired.elapsed() < Duration::from_secs(6),
                "{cmd}: {:?}",
                fired.elapsed()
            );
            assert!(
                h::agent_pids(&job).is_empty() && !pids.is_empty(),
                "{cmd}: survivors"
            );
            assert!(!r.ok && r.stopped && !r.timed_out && r.exit_code.is_none());
            assert!(
                r.model_text.contains("go")
                    && r.model_text.contains(INTERRUPTED)
                    && r.model_text.contains("[stopped by the user]"),
                "{}",
                r.model_text
            );
            assert!(r.display.ends_with("(stopped)"));
            assert_eq!(r.log_fields()["stopped"], true);
        });
    }
}

/// T-P2.3-57: Stop at the edges (K1; the coder's reading of Q28: a stop before launch launches nothing).
#[test]
fn t57_stop_edges() {
    let lab = Lab::new("t57");
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    let stop = AtomicBool::new(true);
    let r = h::run_opts(
        &spy,
        &lab.ws,
        "out=6f6b",
        &Opts {
            stop: Some(&stop),
            ..Opts::default()
        },
    );
    assert!(r.stopped && !r.ok && r.model_text.contains(INTERRUPTED));
    assert!(
        h::spy_reports(&dir).is_empty(),
        "launched despite an earlier stop"
    );
    let Some(b) = h::bash() else { return };
    for i in 0..10 {
        let stop = AtomicBool::new(false);
        let r = std::thread::scope(|s| {
            let run = s.spawn(|| {
                h::run_opts(
                    b,
                    &lab.ws,
                    "sleep 10",
                    &Opts {
                        stop: Some(&stop),
                        timeout: h::secs(1),
                        ..Opts::default()
                    },
                )
            });
            std::thread::sleep(Duration::from_millis(990));
            stop.store(true, Ordering::SeqCst);
            run.join().expect("run")
        });
        assert!(r.timed_out ^ r.stopped, "iteration {i}: {}", r.model_text);
        assert_eq!(r.model_text.contains(INTERRUPTED), r.stopped);
    }
}
