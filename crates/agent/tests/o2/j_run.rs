//! Running the install: when, where, with what, its outcomes and what is recorded: T-O2-27 to 34, 57, 58, 61, 62, library half (J, D4, U1).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::shell::{MAX_COMMAND_LINE, Shell, ShellLocatorInputs};
use svapna_agent::{ProjectConfigView, seams};
use svapna_policy::ShellKind;
use svapna_protocol::{
    ChatMode, InstallOutcome, InstallReason, ProjectConfigState, Secret, WorkspaceStage,
    WorkspaceState,
};

use crate::r::*;
use crate::w::*;

const READY: WorkspaceState = WorkspaceState::Ready;

/// T-O2-27, 61: the install starts once, last, with the record on disk saying `installing` with the baseline, the copy report and the config's hash; afterwards the stage and hash are gone (J1, D1, D2).
#[test]
fn t27_last_step() {
    let w = W::new("t27");
    let rig = Rig::new();
    w.lab.put("src/app.js", "changed by the user\n");
    let copy = w.lab.base().join("seen.json");
    let chat = w.lab.chat();
    let command = w.script(
        "look",
        &format!(
            "cp '{}' '{}'\ngit log --format=%s -1 > \"$SIG/log\"\ncat .env > \"$SIG/env\"",
            posix(&w.record_file(&chat)),
            posix(&copy)
        ),
    );
    let view = installing(&[".env"], &command);
    let made = rig.prepare(&w, &w.lab.env, &chat, 0, &view);
    let svapna_agent::workspace::Prepared::Done(rec) = made else {
        panic!("cancelled");
    };
    let done = Done { chat, rec: *rec };
    done.ended(READY, InstallOutcome::Passed);
    let during: Value = serde_json::from_slice(&read(&copy)).expect("json");
    assert_eq!(
        (&during["v"], &during["state"]),
        (&json!(2), &json!("preparing"))
    );
    assert_eq!(during["stage"], "installing");
    assert_eq!(during["configHash"], json!(view.hash));
    assert_eq!(during["baselineCommit"], json!(done.rec.baseline_commit));
    assert_ne!(done.rec.baseline_commit, done.rec.base_commit);
    assert_eq!(during["report"]["ignored"]["copied"], 2);
    assert!(during.get("install").is_none());
    assert_eq!(read(&w.sig().join("env")), ENV.as_bytes());
    let seen = rig.seen.borrow();
    assert_eq!(seen.len(), 2);
    let stages: Vec<_> = seen.iter().map(|r| r.stage).collect();
    assert_eq!(stages, [None, Some(WorkspaceStage::Installing)]);
    assert_eq!(*rig.asked.borrow(), ["config", "shell", "keys", "mode"]);
    let after = w.file(&done.chat);
    assert_eq!(after["v"], 2);
    for name in ["stage", "configHash", "installCommit"] {
        assert!(after.get(name).is_none(), "{name}: {after}");
    }
    assert_eq!(w.starts(), ["look"]);
}

/// T-O2-28, 29: the text reaches the shell as written, at the clone's root though the chat is on a subfolder, with no input, in the agent job; what it leaves running is stopped (J2, J3, J7).
#[test]
fn t29_runner() {
    let w = W::new("t29");
    let rig = Rig::new();
    let out = posix(&w.sig());
    std::fs::create_dir_all(w.sig()).expect("sig");
    let text = format!(
        "printf '%s' \"a \\\"b\\\" $((6*7)) é 'c'\" > {out}/text; pwd > {out}/pwd; wc -c > {out}/stdin; sleep 600 & cat /proc/$!/winpid > {out}/left; echo err >&2; echo out"
    );
    let view = installing(&[], &text);
    let chat = w.lab.chat_on(&w.lab.repo.join("src"));
    let request_folder = w.lab.repo.join("src");
    let done = {
        let sub = W {
            lab: Lab {
                repo: request_folder,
                ..w.lab
            },
        };
        let made = rig.prepare(&sub, &sub.lab.env, &chat, 0, &view);
        let svapna_agent::workspace::Prepared::Done(rec) = made else {
            panic!("cancelled");
        };
        (sub, Done { chat, rec: *rec })
    };
    let (w, done) = done;
    done.ended(READY, InstallOutcome::Passed);
    assert_eq!(done.rec.start_folder.as_deref(), Some("src"));
    let got = |name: &str| String::from_utf8(read(&w.sig().join(name))).expect("utf-8");
    assert_eq!(got("text"), "a \"b\" 42 é 'c'");
    let pwd = got("pwd");
    assert!(pwd.trim().ends_with(done.chat.short()), "{pwd}");
    assert_eq!(got("stdin").trim(), "0");
    let left: u32 = got("left").trim().parse().expect("a process id");
    assert!(rig.gone(left), "the sleeper is still there");
    let log = w.install_log(&done.chat);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["leftoversStopped"], true);
    assert_eq!(log[0]["output"], "err\nout\n");
}

/// T-O2-29: with no Git Bash the install runs in Windows PowerShell (J3).
#[test]
fn t29_powershell() {
    let w = W::new("t29p");
    let mut rig = Rig::new();
    rig.shell = Arc::new(Shell::locate(&ShellLocatorInputs {
        machine_install_path: None,
        user_install_path: None,
        git_exec_path: None,
        ..ShellLocatorInputs::from_system()
    }));
    assert_eq!(rig.shell.kind, ShellKind::Powershell);
    let view = installing(&[], "Write-Output $PSVersionTable.PSVersion.Major; exit 4");
    let done = rig.run(&w, &view);
    let result = done.ended(READY, InstallOutcome::Failed);
    assert_eq!(result.exit_code, Some(4));
    let log = w.install_log(&done.chat);
    assert_eq!(log[0]["shell"], "powershell");
    assert!(log[0]["output"].as_str().expect("output").starts_with('5'));
}

/// The log record of an install that never started or whose end nobody saw (D4, SQ9).
fn bare_record(outcome: &str, reason: &str, view: &ProjectConfigView) -> Value {
    json!({
        "type": "install", "outcome": outcome, "reason": reason, "exitCode": null,
        "timedOut": false, "stopped": false, "leftoversStopped": false, "configHash": view.hash,
    })
}

/// The stored record with the fields the store adds to each line taken off.
fn trimmed(record: &Value) -> Value {
    let mut record = record.clone();
    let fields = record.as_object_mut().expect("object");
    for name in ["v", "seq", "storedAt", "at", "time", "ts"] {
        fields.remove(name);
    }
    record
}

/// T-O2-33, 62: exit codes, the time limit and a Stop, each with its result and log record; every one leaves the clone ready (J5, J8, J10, D4).
#[test]
fn t33_outcomes() {
    let w = W::new("t33");
    let rig = Rig::new();
    let waiting = w.script("wait", "touch \"$SIG/started\"\nsleep 600");
    for (body, outcome, code, name) in [
        ("exit 0", InstallOutcome::Passed, 0, "passed"),
        ("exit 3", InstallOutcome::Failed, 3, "failed"),
        ("exit 255", InstallOutcome::Failed, 255, "failed"),
    ] {
        let view = installing(&[], &w.script("exit", body));
        let done = rig.run(&w, &view);
        let result = done.ended(READY, outcome);
        assert_eq!((result.exit_code, result.reason), (Some(code), None));
        let log = w.install_log(&done.chat);
        assert_eq!(log.len(), 1);
        assert_eq!(
            (&log[0]["outcome"], &log[0]["exitCode"]),
            (&json!(name), &json!(code))
        );
        assert_eq!(log[0]["configHash"], json!(view.hash));
        assert_eq!(log[0]["shell"], "bash");
        assert_eq!(log[0]["durationMs"], json!(result.duration_ms));
        assert!(log[0].get("reason").is_none());
    }
    let view = installing(&[], &waiting);
    seams::set_install_limit(Some(2));
    let done = rig.run(&w, &view);
    seams::set_install_limit(None);
    let result = done.ended(READY, InstallOutcome::TimedOut);
    assert_eq!(result.exit_code, None);
    assert!(result.duration_ms.is_some_and(|ms| ms >= 2_000));
    let log = &w.install_log(&done.chat)[0];
    assert_eq!(
        (&log["timedOut"], &log["exitCode"]),
        (&json!(true), &Value::Null)
    );
    assert!(rig.gone(w.pid()));
    std::fs::remove_file(w.sig().join("started")).expect("signal");
    let (job, stop) = (&rig.job, &rig.stop);
    let (done, live) = std::thread::scope(|s| {
        let live = s.spawn(|| {
            wait_for(&w.sig().join("started"));
            let live = job.contains_live(w.pid());
            stop.cancel();
            live
        });
        let chat = w.lab.chat();
        let made = rig_stop(&w, &rig, &chat, &view);
        (Done { chat, rec: made }, live.join().expect("the watcher"))
    });
    assert!(matches!(live, Ok(true)), "before the Stop: {live:?}");
    assert!(
        rig.gone(std::process::id()),
        "a live process outside the job"
    );
    let result = done.ended(READY, InstallOutcome::Stopped);
    assert_eq!(result.exit_code, None);
    let log = &w.install_log(&done.chat)[0];
    assert_eq!(
        (&log["stopped"], &log["outcome"]),
        (&json!(true), &json!("stopped"))
    );
    assert!(rig.gone(w.pid()));
    w.no_command_stored();
}

fn rig_stop(
    w: &W,
    rig: &Rig,
    chat: &svapna_store::ChatId,
    view: &ProjectConfigView,
) -> svapna_store::WorkspaceRecord {
    match rig.prepare(w, &w.lab.env, chat, 0, view) {
        svapna_agent::workspace::Prepared::Done(rec) => *rec,
        svapna_agent::workspace::Prepared::Cancelled => panic!("cancelled"),
    }
}

/// T-O2-30, 33, 62: an install that can't start says why, is logged with nothing it can't know, and leaves the clone ready (J4, J8, D4, SQ9).
#[test]
fn t33_could_not_start() {
    let w = W::new("t33c");
    let command = w.script("never", "");
    let long = format!("{command} {}", "x".repeat(MAX_COMMAND_LINE));
    let mut not_a_program = Shell::detect();
    not_a_program.path = put(w.lab.base(), "not-a-program.exe", "text\n");
    let mut missing = Shell::detect();
    missing.path = w.lab.base().join("missing.exe");
    let rows = [
        (
            None,
            None,
            &long,
            InstallReason::CommandTooLong,
            "commandTooLong",
        ),
        (
            Some(not_a_program),
            None,
            &command,
            InstallReason::LaunchFailed,
            "launchFailed",
        ),
        (
            Some(missing),
            None,
            &command,
            InstallReason::NoShell,
            "noShell",
        ),
        (
            None,
            Some(()),
            &command,
            InstallReason::KeysUnreadable,
            "keysUnreadable",
        ),
    ];
    for (shell, unreadable, command, reason, name) in rows {
        let mut rig = Rig::new();
        if let Some(shell) = shell {
            rig.shell = Arc::new(shell);
        }
        if unreadable.is_some() {
            rig.keys = None;
        }
        let view = installing(&[".env"], command);
        let done = rig.run(&w, &view);
        let result = done.ended(READY, InstallOutcome::CouldNotStart);
        assert_eq!(result.reason, Some(reason));
        assert_eq!((result.exit_code, result.duration_ms), (None, None));
        assert_eq!((result.reset.len(), result.changed.len()), (0, 0));
        let records = w.install_log(&done.chat);
        assert_eq!(records.len(), 1, "{name}");
        assert_eq!(
            trimmed(&records[0]),
            bare_record("couldNotStart", name, &view)
        );
        assert_eq!(done.items(), [".env", "config/.env"]);
        let base = done.rec.baseline_commit.clone().expect("baseline");
        settled_at(&w, &done.clone(), &done.chat, &base);
    }
    assert_eq!(w.starts().len(), 0);
    w.no_command_stored();
}

/// T-O2-05, 57: nothing runs and nothing is logged while the config is unaccepted, in Auto as in Ask (F2, U4).
#[test]
fn t57_held_config() {
    let w = W::new("t57");
    let command = w.script("never", "");
    let ok = installing(&[], &command);
    let changed = ProjectConfigView {
        state: ProjectConfigState::ChangedOutside,
        ..ok.clone()
    };
    let unreadable = ProjectConfigView {
        state: ProjectConfigState::Unreadable,
        current: None,
        ..ok.clone()
    };
    for (view, mode) in [
        (&changed, ChatMode::Ask),
        (&changed, ChatMode::Auto),
        (&unreadable, ChatMode::Ask),
        (&unreadable, ChatMode::Auto),
    ] {
        let rig = Rig::new();
        rig.mode.set(mode);
        let done = rig.run(&w, view);
        let result = done.ended(READY, InstallOutcome::NotRun);
        assert_eq!(result.reason, Some(InstallReason::ConfigHeld));
        assert_eq!(w.install_log(&done.chat).len(), 0);
        assert_eq!(w.file(&done.chat)["v"], 2);
        assert_eq!(rig.seen.borrow().len(), 1, "no installing stage");
    }
    assert_eq!(w.starts().len(), 0);
}

/// T-O2-57, 58: in Auto the install gets G1's three variables and in Ask none; the mode that counts is the one just before the launch, whatever it was when the clone was started (U1).
#[test]
fn t58_mode_read_last() {
    let w = W::new("t58m");
    let command = w.script(
        "ran",
        "env | grep -E '^GIT_CONFIG_(COUNT|KEY|VALUE)' | sort > \"$SIG/login\"\ntrue",
    );
    let off = "GIT_CONFIG_COUNT=1\nGIT_CONFIG_KEY_0=credential.helper\nGIT_CONFIG_VALUE_0=\n";
    for (before, after, login) in [
        (ChatMode::Ask, ChatMode::Auto, off),
        (ChatMode::Auto, ChatMode::Ask, ""),
    ] {
        let rig = std::rc::Rc::new(Rig::new());
        rig.mode.set(before);
        let hook = std::rc::Rc::clone(&rig);
        seams::set_ignored_copy_fault(Some(Box::new(move |_: &Path| {
            hook.mode.set(after);
            None
        })));
        let done = rig.run(&w, &installing(&[".env"], &command));
        seams::set_ignored_copy_fault(None);
        done.ended(READY, InstallOutcome::Passed);
        let seen = read(&w.sig().join("login"));
        assert_eq!(String::from_utf8_lossy(&seen), login, "{after:?}");
        let asked = rig.asked.borrow();
        assert_eq!(asked.iter().filter(|a| **a == "mode").count(), 1);
        assert_eq!(asked.last(), Some(&"mode"));
    }
    assert_eq!(w.starts(), ["ran", "ran"]);
}

/// T-O2-52: a Stop ends the install's processes within a second; best of three (R1, P2.3 K1).
#[test]
fn t52_stop_is_quick() {
    let w = W::new("t52");
    let command = w.script("wait", "touch \"$SIG/started\"\nsleep 600 &\nsleep 600");
    let view = installing(&[], &command);
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let rig = Rig::new();
        let job = &rig.job;
        let stop = rig.stop.clone();
        let took = std::thread::scope(|s| {
            let watch = s.spawn(|| {
                wait_for(&w.sig().join("started"));
                let pid = w.pid();
                let from = Instant::now();
                stop.cancel();
                while job.contains_live(pid).is_ok() {
                    assert!(from.elapsed() < Duration::from_secs(30), "never stopped");
                    std::thread::sleep(Duration::from_millis(5));
                }
                from.elapsed()
            });
            let chat = w.lab.chat();
            let rec = rig_stop(&w, &rig, &chat, &view);
            assert_eq!(
                rec.install.expect("install").outcome,
                InstallOutcome::Stopped
            );
            watch.join().expect("the watcher")
        });
        best = best.min(took);
        std::fs::remove_file(w.sig().join("started")).expect("signal");
        if best < Duration::from_secs(1) {
            break;
        }
    }
    assert!(best < Duration::from_secs(1), "{best:?}");
}

const CHILD: &str = "SVAPNA_O2_ENV_CHILD";
const KEY: &str = "held-key-value-77c1d2e3f4";

/// T-O2-30, 34: run in a process with its own environment: svapna's and git's variables and held keys are out, the user's stay, the output is cut to the log's size and a token in it is redacted (J4, J9, D4).
#[test]
fn t30_environment_and_output() {
    let exe = std::env::current_exe().expect("exe");
    let out = std::process::Command::new(exe)
        .args(["--exact", "j_run::o2_env_child", "--ignored", "--nocapture"])
        .env(CHILD, "1")
        .env("SVAPNA_HOME", r"C:\elsewhere")
        .env("GIT_DIR", r"C:\elsewhere")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.pager")
        .env("GIT_CONFIG_VALUE_0", "x")
        .env("BASH_ENV", r"C:\elsewhere\x")
        .env("MY_VAR", "keep")
        .env("MY_TOKEN", "tok-abcdefgh-123")
        .env("PROVIDER_URL", format!("https://h/?k={KEY}"))
        .output()
        .expect("the child");
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}\n{err}");
    assert!(text.contains("O2-ENV-CHILD-RAN"), "{text}");
}

/// The process [`t30_environment_and_output`] starts.
#[test]
#[ignore = "started by t30_environment_and_output"]
fn o2_env_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let w = W::new("t30");
    let mut rig = Rig::new();
    rig.keys = Some(vec![Secret::new(KEY.to_owned())]);
    let command = w.script(
        "env",
        "env > \"$SIG/env\"\necho OUT-CANARY-91d2\nhead -c 3000000 /dev/zero | tr '\\0' 'x'\necho\necho OUT-TAIL-91d2\necho \"$MY_TOKEN\"",
    );
    let done = rig.run(&w, &installing(&[], &command));
    done.ended(READY, InstallOutcome::Passed);
    let env = String::from_utf8_lossy(&read(&w.sig().join("env"))).into_owned();
    let var = |name: &str| {
        let line = env
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name}=")));
        line.map(str::to_owned)
    };
    for name in [
        "SVAPNA_HOME",
        "GIT_DIR",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "BASH_ENV",
        "PROVIDER_URL",
    ] {
        assert_eq!(var(name), None, "{name}");
    }
    assert!(!env.contains(KEY));
    for (name, value) in [
        ("MY_VAR", "keep"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GCM_INTERACTIVE", "never"),
        ("GIT_ASKPASS", ""),
        ("SSH_ASKPASS_REQUIRE", "never"),
    ] {
        assert_eq!(var(name).as_deref(), Some(value), "{name}");
    }
    let log = w.install_log(&done.chat);
    assert_eq!(log.len(), 1);
    let output = log[0]["output"].as_str().expect("output");
    assert!(output.starts_with("OUT-CANARY-91d2\nxxx"));
    assert!(output.ends_with("OUT-TAIL-91d2\n[redacted:MY_TOKEN]\n"));
    assert!(
        output.len() > 1_000_000 && output.len() < 1_100_000,
        "{}",
        output.len()
    );
    for (path, bytes) in files(&w.lab.home) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("tok-abcdefgh-123"), "{path}");
        let holds = text.contains("OUT-CANARY-91d2");
        assert_eq!(holds, path.ends_with("log.jsonl"), "{path}");
    }
    w.no_command_stored();
    println!("O2-ENV-CHILD-RAN");
}

const LOGIN_CHILD: &str = "SVAPNA_O2_LOGIN_CHILD";

/// A local server that answers every request 401 with a Basic challenge.
fn asks_for_login() -> u16 {
    use std::io::{BufRead as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("address").port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let head = std::io::BufReader::new(stream.try_clone().expect("stream"));
            let _ = head
                .lines()
                .find(|l| l.as_ref().map_or(true, String::is_empty));
            let _ = stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"o2\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    port
}

/// T-O2-58: git asks the user's credential helper for an install in Ask and never for one in Auto; run in a process whose git config names a stand-in helper (U1, A3 G1).
#[test]
fn t58_git_login() {
    let root = crate::fixture::Root::new("o2-t58-git");
    let calls = root.path.join("helper.log");
    let helper = format!("\"!f() {{ echo called >> '{}'; }}; f\"", posix(&calls));
    let config = |name: &str, helper: &str| {
        let text = format!("[credential]\n\thelper = {helper}\n");
        put(&root.path, name, text)
    };
    let exe = std::env::current_exe().expect("exe");
    let out = std::process::Command::new(exe)
        .args([
            "--exact",
            "j_run::o2_login_child",
            "--ignored",
            "--nocapture",
        ])
        .env(LOGIN_CHILD, &calls)
        .env("GIT_CONFIG_SYSTEM", config("system.gitconfig", ""))
        .env("GIT_CONFIG_GLOBAL", config("global.gitconfig", &helper))
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .output()
        .expect("the child");
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}\n{err}");
    assert!(text.contains("O2-LOGIN-CHILD-RAN"), "{text}");
}

/// The process [`t58_git_login`] starts.
#[test]
#[ignore = "started by t58_git_login"]
fn o2_login_child() {
    let Some(calls) = std::env::var_os(LOGIN_CHILD) else {
        return;
    };
    let w = W::new("t58");
    let url = format!("http://127.0.0.1:{}/r", asks_for_login());
    let command = w.script(
        "login",
        &format!("echo half > half.txt\ngit ls-remote {url}"),
    );
    for (mode, asked) in [(ChatMode::Auto, 0), (ChatMode::Ask, 1)] {
        let rig = Rig::new();
        rig.mode.set(mode);
        let done = rig.run(&w, &installing(&[], &command));
        let result = done.ended(READY, InstallOutcome::Failed);
        assert_eq!(Done::listed(&result.reset), ["half.txt added"]);
        let log = w.install_log(&done.chat);
        let output = log[0]["output"].as_str().expect("output");
        assert!(output.contains("could not read Username"), "{output}");
        let text = std::fs::read_to_string(&calls).unwrap_or_default();
        assert_eq!(text.lines().count(), asked, "{mode:?}");
    }
    println!("O2-LOGIN-CHILD-RAN");
}
