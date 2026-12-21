//! A real daemon process killed outright during an install, and the next one on its home: T-O2-54, 56, process half (R2, R4, O2-A14).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::rules::sha256_hex;

use crate::h::*;
use crate::i::*;
use crate::support::{PROTO, Step, canary_key, jsonl};

/// The newest build of the stand-in daemon beside this test's own.
fn stand_in() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let roots = exe.ancestors().skip(1).take(3);
    let found = roots.flat_map(|root| stand_ins(root, 2));
    found
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
        .expect("no crash_stand_in: run `cargo test -p svapna-daemon --test crash_stand_in`")
}

fn stand_ins(dir: &Path, depth: u32) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (e.path(), e.file_name());
        if path.is_dir() {
            if depth > 0 {
                out.extend(stand_ins(&path, depth - 1));
            }
        } else if name.to_string_lossy().starts_with("crash_stand_in-")
            && path.extension().is_some_and(|x| x == "exe")
        {
            out.push(path);
        }
    }
    out
}

struct Daemon {
    child: Child,
    exe: PathBuf,
    home: PathBuf,
}

impl Daemon {
    /// Starts the stand-in on `home` with one scripted answer, and connects.
    async fn start(exe: &Path, home: &Path) -> (Self, Client) {
        let steps = say("ok").steps.into_iter().filter_map(|s| match s {
            Step::Chunk(b) => Some(json!({ "chunk": String::from_utf8_lossy(&b) })),
            _ => None,
        });
        let steps: Vec<Value> = steps.collect();
        let script = json!([{ "status": 200, "steps": steps }]);
        put(home, "standin-script.json", script.to_string());
        let token = home.join("daemon/token");
        let _ = std::fs::remove_file(&token);
        let child = Command::new(exe)
            .env("SVAPNA_HOME", home)
            .env("SVAPNA_TEST_DAEMON_ROLE", "scripted")
            .env("SVAPNA_TEST_KEY", canary_key())
            .env_remove("SVAPNA_TEST_RESULT")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the stand-in daemon");
        let daemon = Self {
            child,
            exe: exe.to_path_buf(),
            home: home.to_path_buf(),
        };
        let end = Instant::now() + Duration::from_secs(30);
        while !token.exists() {
            assert!(Instant::now() < end, "the stand-in never started");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        let pipe = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
        let mut c = Client::open(&pipe).await;
        let token = std::fs::read_to_string(&token).expect("token");
        let version = json!({
            "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID"),
        });
        let hello = json!({
            "protocolVersion": PROTO, "clientVersion": version, "token": token.trim(),
        });
        let r = c.call("daemon.hello", hello).await;
        assert!(r.get("result").is_some(), "{r}");
        (daemon, c)
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn chat_file(&self, chat: &str, name: &str) -> PathBuf {
        self.home.join("chats").join(chat).join(name)
    }

    fn record(&self, chat: &str) -> Value {
        let bytes = std::fs::read(self.chat_file(chat, "workspace.json")).expect("record");
        serde_json::from_slice(&bytes).expect("json")
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.kill();
    }
}

/// T-O2-54, 56: the install's processes die with the daemon; the next start puts the clone back, records `cutOff` once, doesn't count the attempt or run the install again, and the chat goes on (R2, R4, D4, J3).
#[tokio::test]
async fn t54_daemon_killed_outright() {
    let w = world("t54");
    let s = Scripts::new(&w.base);
    let exe = w.base.join("exe/svapna-daemon.exe");
    put(
        &w.base,
        "exe/svapna-daemon.exe",
        std::fs::read(stand_in()).expect("exe"),
    );
    let home = w.base.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let (mut daemon, mut c) = Daemon::start(&exe, &home).await;
    let first = Chat::new(&mut c, &w.repo).await;
    let body = format!(
        "echo half > src/app.js\necho notes > install-notes.txt\necho > .git/index.lock\ngit config core.fsmonitor /c/nowhere.sh\nsleep 600 &\ncat /proc/$!/winpid > \"$SIG/child\"\n{WAIT}"
    );
    let config = installing(&[".env"], &s.script("wait", &body));
    let file = format!("projects/{}.config.toml", first.project);
    put(&home, &file, &config);
    let hash = sha256_hex(config.as_bytes());
    let params = json!({ "projectId": first.project, "hash": hash });
    let r = c.call("projectConfig.acknowledge", params).await;
    assert_eq!(r["result"], json!({}), "{r}");

    let (chat, _) = new_chat(&mut c, &w.repo).await;
    let pid = s.reached("started").await;
    let child = std::fs::read_to_string(s.sig("child")).expect("child");
    let child: u32 = child.trim().parse().expect("a process id");
    assert!(alive(pid) && alive(child));
    daemon.kill();
    drop(c);
    gone(pid).await;
    gone(child).await;
    let cut = daemon.record(&chat);
    assert_eq!(
        (&cut["state"], &cut["stage"]),
        (&json!("preparing"), &json!("installing"))
    );
    let clone = PathBuf::from(cut["path"].as_str().expect("path"));
    let app = || std::fs::read_to_string(clone.join("src/app.js")).expect("app");
    assert_eq!(app(), "half\n");

    let exe = daemon.exe.clone();
    for start in 0..2 {
        let (next, mut c) = Daemon::start(&exe, &home).await;
        daemon = next;
        let r = c
            .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
            .await;
        assert!(r.get("result").is_some(), "{r}");
        let note = notes(&mut c, &chat).await.pop().expect("a note");
        assert_eq!((&note["state"], note.get("stage")), (&json!("ready"), None));
        let install = &note["install"];
        assert_eq!(install["outcome"], "cutOff");
        assert!(install.get("exitCode").is_none());
        let reset: Vec<_> = install["reset"].as_array().expect("reset").iter().collect();
        let paths: Vec<_> = reset.iter().map(|r| r["path"].as_str()).collect();
        assert_eq!(paths, [Some("install-notes.txt"), Some("src/app.js")]);
        assert_eq!(install["flags"], json!(["configRestored"]));
        let record = daemon.record(&chat);
        assert_eq!(record["attempts"], 0);
        assert!(record.get("configHash").is_none() && record.get("installCommit").is_none());
        assert_eq!(record["copiedItems"], json!([".env", "config/.env"]));
        assert_eq!(app(), "line 1\nline 2\n");
        assert!(clone.join("config/.env").is_file());
        assert!(!clone.join(".git/index.lock").exists());
        assert_eq!(crate::h25::gout(&clone, &["status", "--porcelain"]), "");
        let log = install_log(&jsonl(&daemon.chat_file(&chat, "log.jsonl")));
        assert_eq!(log.len(), 1);
        assert_eq!(
            (&log[0]["outcome"], &log[0]["exitCode"]),
            (&json!("cutOff"), &Value::Null)
        );
        assert_eq!(log[0]["configHash"], json!(hash));
        assert!(log[0].get("shell").is_none() && log[0].get("output").is_none());
        let message = json!([{ "text": "hi", "origin": "typed" }]);
        let params = json!({ "chatId": chat, "message": message });
        let r = c.call("chat.send", params).await;
        assert!(r.get("result").is_some(), "{r}");
        let end = Instant::now() + Duration::from_secs(60);
        let answers = || {
            let records = jsonl(&daemon.chat_file(&chat, "messages.jsonl"));
            let waiting = |r: &&Value| r["type"] == "taskState" && r["state"] == "waiting";
            records.iter().filter(waiting).count()
        };
        while answers() <= start {
            assert!(Instant::now() < end, "the chat never went on");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        daemon.kill();
    }
    assert_eq!(s.starts(), ["wait"]);
    let left = clones_in(&home.join("svwt"));
    assert!(left.iter().any(|n| n == short(&chat)), "{left:?}");
}

fn clones_in(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).expect("clones").flatten();
    entries
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}
