//! EL-T29, the Rust half: the stand-in as a process of its own, started from this binary so it is always this tree's.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::fixture::git;
use crate::h::*;
use crate::support::{Client, PROTO, holds};

/// The stand-in on a home of its own, killed when dropped.
struct StandIn {
    root: Root,
    child: Child,
}

impl StandIn {
    fn home(&self) -> PathBuf {
        self.root.path.join("home")
    }

    fn list(&self) -> PathBuf {
        self.root.path.join("spend.jsonl")
    }

    /// Its exit code and what it printed, or `None` when it still ran after `secs`.
    fn exit(&mut self, secs: u64) -> Option<i32> {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            if let Ok(Some(status)) = self.child.try_wait() {
                return status.code();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn started(&self) -> bool {
        self.home().join("daemon").join("token").exists()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn task_file(root: &Path) -> PathBuf {
    let file = root.join("live-task.json");
    let task = json!({ "list": root.join("spend.jsonl"), "run": "r1", "task": "explain-1" });
    std::fs::write(&file, task.to_string()).expect("task file");
    file
}

/// Starts the stand-in with these variables and this standard input, its output going to files in its root.
fn start(root: Root, env: &[(&str, &str)], stdin: Option<&str>) -> StandIn {
    let exe = root.path.join("svapna-daemon.exe");
    std::fs::copy(std::env::current_exe().expect("exe"), &exe).expect("copy");
    let home = root.path.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let out = |name: &str| std::fs::File::create(root.path.join(name)).expect("output file");
    let mut child = Command::new(exe)
        .args(["--exact", "stand_in::crash_stand_in", "--nocapture"])
        .env_remove("CI")
        .env_remove("SVAPNA_TEST_LIVE")
        .env_remove("SVAPNA_TEST_MARKS")
        .env_remove("SVAPNA_TEST_KEY")
        .env("SVAPNA_HOME", &home)
        .env("SVAPNA_TEST_CLONES", root.path.join("svwt"))
        .env("SVAPNA_TEST_DAEMON_ROLE", "scripted")
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(out("stdout.txt"))
        .stderr(out("stderr.txt"))
        .spawn()
        .expect("spawn");
    let mut pipe = child.stdin.take().expect("stdin");
    if let Some(line) = stdin {
        let _ = pipe.write_all(line.as_bytes());
    }
    drop(pipe);
    StandIn { root, child }
}

/// The key is in no file the stand-in left.
fn key_in(root: &Path) -> Vec<String> {
    let files = crate::support::all_files(root).into_iter();
    files
        .filter(|(path, bytes)| path.extension().is_none_or(|e| e != "exe") && holds(bytes, CANARY))
        .map(|(path, _)| path.display().to_string())
        .collect()
}

/// EL-T29: with the switch, `CI` set, no key, no task's file or a list in use refuses before a daemon runs, and writes no line. No row may get past the refusal, so no request can go out.
#[test]
fn t29_a_refused_before_anything_starts() {
    let with_key = format!("{CANARY}\n");
    let rows: [(&str, bool, Option<&str>, &str); 6] = [
        ("CI set, with a key", true, Some(&with_key), "CI"),
        ("CI set, no key", true, None, "CI"),
        ("nothing on the standard input", false, None, "no key"),
        ("an empty line", false, Some("\n"), "no key"),
        ("only spaces", false, Some("   \r\n"), "no key"),
        (
            "another run holds the list",
            false,
            Some(&with_key),
            "another run",
        ),
    ];
    let mut bad = Vec::new();
    for (what, ci, stdin, why) in rows {
        let root = temp("t29a");
        let file = task_file(&root.path).display().to_string();
        let held = (why == "another run").then(|| {
            let own = Box::new(|| "2026-12-25T10:00:00Z".to_owned());
            crate::live::Ledger::open(&root.path.join("spend.jsonl"), "r0", "t", own).expect("held")
        });
        let mut env = vec![
            ("SVAPNA_TEST_LIVE", file.as_str()),
            ("GEMINI_API_KEY", CANARY),
        ];
        if ci {
            env.push(("CI", "true"));
        }
        let mut s = start(root, &env, stdin);
        let code = s.exit(20);
        drop(held);
        if code != Some(3) {
            bad.push(format!("{what}: exit code {code:?}, expected 3"));
        }
        let said = std::fs::read_to_string(s.home().join("live-stop.txt")).unwrap_or_default();
        if !said.contains(why) {
            bad.push(format!("{what}: it said '{said}', expected '{why}'"));
        }
        if s.started() {
            bad.push(format!("{what}: a daemon started"));
        }
        if s.list().exists() {
            bad.push(format!("{what}: the list was written"));
        }
        for file in key_in(&s.root.path) {
            bad.push(format!("{what}: the key is in {file}"));
        }
    }
    none(&bad);
}

/// EL-T29 and T30: with a key, a task's file that can't be read and a list with a torn line refuse too, and the list stays as it was.
#[test]
fn t29_b_a_bad_file_or_list_refuses() {
    let key = format!("{CANARY}\n");
    let torn = "{\"at\":\"2026-12-25T10:00:00Z\",\"run\":\"r0\",\"ta";
    let mut bad = Vec::new();
    for (what, task, list) in [
        ("a torn task's file", Some("{\"list\":"), None),
        (
            "a task's file without a list",
            Some("{\"run\":\"r\"}"),
            None,
        ),
        ("a torn list", None, Some(torn)),
    ] {
        let root = temp("t29b");
        let file = task_file(&root.path);
        if let Some(text) = task {
            std::fs::write(&file, text).expect("task file");
        }
        if let Some(text) = list {
            std::fs::write(root.path.join("spend.jsonl"), text).expect("list");
        }
        let file = file.display().to_string();
        let mut s = start(root, &[("SVAPNA_TEST_LIVE", &file)], Some(&key));
        let code = s.exit(20);
        if code != Some(3) || s.started() {
            bad.push(format!("{what}: {code:?}, started {}", s.started()));
        }
        if std::fs::read_to_string(s.list()).ok().as_deref() != list {
            bad.push(format!("{what}: the list changed"));
        }
        for file in key_in(&s.root.path) {
            bad.push(format!("{what}: the key is in {file}"));
        }
    }
    none(&bad);
}

/// EL-T29: without the switch a key in the environment, and one on the standard input, change nothing: the scripted sender answers, no list is made, and the key is in no file.
#[tokio::test]
async fn t29_c_off_without_the_switch() {
    let root = temp("t29c");
    let repo = root.dir("hello-app");
    root.write("hello-app/greeting.txt", "hello\n");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    let events = [chunk(&[text("scripted")], None), last(&usage(10, 0, 5, 0))];
    let steps: Vec<Value> = events
        .iter()
        .map(|e| json!({ "chunk": format!("data: {e}\r\n\r\n") }))
        .collect();
    let script = json!([{ "status": 200, "steps": steps }]);
    root.write("home/standin-script.json", script.to_string());
    let line = format!("{CANARY}\n");
    let s = start(root, &[("GEMINI_API_KEY", CANARY)], Some(&line));
    let end = Instant::now() + Duration::from_secs(30);
    while !s.started() {
        assert!(Instant::now() < end, "the stand-in did not start");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let home = s.home();
    let token = std::fs::read_to_string(home.join("daemon").join("token")).expect("token");
    let pipe = svapna_ipc::home::pipe_name_for_home(&home).expect("pipe");
    let mut c = Client::open(&pipe).await;
    let version =
        json!({ "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") });
    let hello =
        json!({ "protocolVersion": PROTO, "clientVersion": version, "token": token.trim() });
    let r = c.call("daemon.hello", hello).await;
    assert!(r.get("result").is_some(), "{r}");
    let (chat, _) = crate::h24::new_chat(&mut c, &repo).await;
    let message = json!({ "chatId": chat, "message": [{ "text": "hi", "origin": "typed" }] });
    let r = c.call("chat.send", message).await;
    assert!(r.get("result").is_some(), "{r}");
    let log = home.join("standin-requests.log");
    let end = Instant::now() + Duration::from_secs(60);
    while !std::fs::read_to_string(&log).is_ok_and(|t| t.contains("streamGenerateContent")) {
        assert!(
            Instant::now() < end,
            "the scripted sender was never asked: {:?}",
            std::fs::read_to_string(&log)
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!s.list().exists(), "a list was made");
    assert!(!home.join("live-stop.txt").exists());
    assert!(!home.join("live-answers.json").exists());
    let root = s.root.path.clone();
    let hits = key_in(&root);
    assert!(hits.is_empty(), "the key is in {hits:?}");
}
