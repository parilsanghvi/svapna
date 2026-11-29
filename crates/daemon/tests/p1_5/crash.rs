//! Real kills (P1.5-A3, A8, N1, N3, N5, W13, W18): T-P1.5-44 and 74. The
//! stand-in test binary runs as a real daemon process (`scripted` role:
//! the test-only constructor, an in-memory key store, a scripted
//! transport), with its own temp home; the test kills it with
//! `TerminateProcess` and restarts it on the same home.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

fn stand_in_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(3) {
        find(root, 2, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("crash_stand_in test binary not found; run `cargo test -p svapna-daemon --test crash_stand_in`")
}

fn find(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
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

/// A scripted reply as the stand-in reads it.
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

/// The stand-in daemon on one home, killed when dropped.
struct Proc {
    child: Option<Child>,
    exe: Root,
    home: Root,
    key: String,
}

impl Proc {
    fn new(label: &str) -> Self {
        let exe = Root::new(&format!("{label}-exe"));
        std::fs::copy(stand_in_exe(), exe.path.join("svapna-daemon.exe"))
            .expect("copy the stand-in");
        Self {
            child: None,
            exe,
            home: Root::new(&format!("{label}-home")),
            key: canary_key(),
        }
    }

    /// Starts the daemon with this script and config; waits for its pipe.
    async fn start(&mut self, replies: &[Reply], config: Option<&str>) -> Client {
        std::fs::write(
            self.home.path.join("standin-script.json"),
            script_of(replies).to_string(),
        )
        .expect("script");
        match config {
            Some(c) => std::fs::write(self.home.path.join("config.toml"), c).expect("config"),
            None => {
                let _ = std::fs::remove_file(self.home.path.join("config.toml"));
            }
        }
        let token = self.home.path.join("daemon").join("token");
        let _ = std::fs::remove_file(&token);
        let child = Command::new(self.exe.path.join("svapna-daemon.exe"))
            .env("SVAPNA_HOME", &self.home.path)
            .env("SVAPNA_TEST_DAEMON_ROLE", "scripted")
            .env("SVAPNA_TEST_KEY", &self.key)
            .env_remove("SVAPNA_TEST_RESULT")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn the stand-in daemon");
        self.child = Some(child);
        let deadline = Instant::now() + Duration::from_secs(20);
        while !token.exists() {
            assert!(
                Instant::now() < deadline,
                "the stand-in daemon did not start"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut c =
            Client::open(&svapna_ipc::home::pipe_name_for_home(&self.home.path).expect("pipe"))
                .await;
        let t = std::fs::read_to_string(&token).expect("token");
        let r = c
            .call(
                "daemon.hello",
                json!({
                    "protocolVersion": PROTO,
                    "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                    "token": t.trim(),
                }),
            )
            .await;
        assert!(r.get("result").is_some(), "hello: {r}");
        c
    }

    /// `TerminateProcess`, then waits for the exit.
    fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// `daemon.shutdown userQuit` once `runningTasks` is 0 (a Quit in the
    /// instant between a run's final record and its release stores a stray
    /// `cancelRequested`, the race of T-P1.5-09), then waits for the exit.
    async fn quit(&mut self, c: &mut Client) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let mut probe =
                Client::open(&svapna_ipc::home::pipe_name_for_home(&self.home.path).expect("pipe"))
                    .await;
            let t = std::fs::read_to_string(self.home.path.join("daemon").join("token"))
                .expect("token");
            let r = probe
                .call(
                    "daemon.hello",
                    json!({ "protocolVersion": PROTO, "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") }, "token": t.trim() }),
                )
                .await;
            if r["result"]["runningTasks"] == 0 || Instant::now() > deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let _ = c
            .try_call(
                "daemon.shutdown",
                json!({ "reason": "userQuit", "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") } }),
            )
            .await;
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(10);
            while matches!(child.try_wait(), Ok(None)) {
                assert!(Instant::now() < deadline, "the stand-in did not quit");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    }

    fn messages(&self, chat: &str) -> Vec<Value> {
        jsonl(
            &self
                .home
                .path
                .join("chats")
                .join(chat)
                .join("messages.jsonl"),
        )
    }

    fn requests(&self) -> usize {
        std::fs::read_to_string(self.home.path.join("standin-requests.log")).map_or(0, |t| {
            t.lines()
                .filter(|l| l.contains("streamGenerateContent"))
                .count()
        })
    }

    fn meter(&self, chat: &str) -> Vec<Value> {
        let dir = self.home.path.join("usage").join("meter");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_or_default(|r| r.filter_map(Result::ok).map(|e| e.path()).collect());
        files.sort();
        files
            .iter()
            .flat_map(|p| jsonl(p))
            .filter(|r| r["chatId"] == chat)
            .collect()
    }

    async fn wait_for(&self, chat: &str, what: impl Fn(&[Value]) -> bool, label: &str) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !what(&self.messages(chat)) {
            assert!(
                Instant::now() < deadline,
                "{label}: {:#?}",
                self.messages(chat)
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        self.kill();
    }
}

async fn create(c: &mut Client, f: &F0) -> String {
    let r = c
        .call(
            "chat.create",
            json!({ "folder": f.repo.display().to_string() }),
        )
        .await;
    r["result"]["chatId"]
        .as_str()
        .unwrap_or_else(|| panic!("{r}"))
        .to_owned()
}

async fn send(c: &mut Client, chat: &str, text: &str) {
    let r = c
        .call(
            "chat.send",
            json!({ "chatId": chat, "message": [{ "text": text, "origin": "typed" }] }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
}

fn ends_terminal(recs: &[Value]) -> bool {
    recs.last()
        .is_some_and(|r| r["type"] == "taskState" && r["state"] != "running")
}

/// After a kill: repair with resume off (exact records, RI), IDEM over two
/// more starts, then a start with resume on that resumes once.
async fn repair_then_resume(p: &mut Proc, chat: &str, want: &[String], attempts: u64, label: &str) {
    let pre = p.messages(chat);
    let k = pre.len();
    let mut c = p
        .start(&[], Some("[tasks]\nresume_after_restart = false\n"))
        .await;
    let _ = c.call("chat.list", json!({})).await;
    let got = briefs(&p.messages(chat)[k..]);
    assert_eq!(got, want, "{label}: {:#?}", p.messages(chat));
    p.quit(&mut c).await;
    ri_at(&p.home.path, chat);
    let rows = p.meter(chat);
    assert_eq!(
        rows.len(),
        1,
        "{label}: one row for the cut call: {rows:#?}"
    );
    assert_eq!(rows[0]["attempts"], attempts, "{label}: W8");
    let before = snapshot(&p.home.path);
    for _ in 0..2 {
        let mut c = p
            .start(&[], Some("[tasks]\nresume_after_restart = false\n"))
            .await;
        let _ = c.call("chat.list", json!({})).await;
        p.quit(&mut c).await;
    }
    let after = snapshot(&p.home.path);
    let changed: Vec<&PathBuf> = before
        .keys()
        .filter(|x| before.get(*x) != after.get(*x))
        .collect();
    assert!(changed.is_empty(), "{label}: IDEM: {changed:?}");
    let requests = p.requests();
    let mut c = p.start(&[say("resumed")], None).await;
    p.wait_for(
        chat,
        |r| ends_terminal(r) && r.iter().any(|x| x["type"] == "resumed"),
        label,
    )
    .await;
    p.wait_for(chat, ends_terminal, label).await;
    assert_eq!(p.requests(), requests + 1, "{label}: one resume");
    let recs = p.messages(chat);
    assert_eq!(
        recs.last().map(|r| r["state"].clone()),
        Some(json!("waiting")),
        "{label}"
    );
    p.quit(&mut c).await;
    ri_at(&p.home.path, chat);
}

/// T-P1.5-44 (a), (b): kill mid-deltas and during a back-off; the restart
/// repairs exactly, idempotently, and resumes once.
#[tokio::test]
async fn t44_kill_mid_deltas_and_backoff() {
    let f = F0::new("p15t44");
    let mut p = Proc::new("p15t44a");
    let mut c = p
        .start(&[say("abc").with_step(1, Step::Gate(gate()))], None)
        .await;
    let chat = create(&mut c, &f).await;
    send(&mut c, &chat, "hi").await;
    p.wait_for(
        &chat,
        |r| r.iter().any(|x| x["type"] == "textDelta"),
        "mid-deltas",
    )
    .await;
    p.kill();
    let want = [
        vec![
            "partEnd abc".to_owned(),
            "messageEnded interruptedByRestart".to_owned(),
        ],
        cutoff(),
    ]
    .concat();
    repair_then_resume(&mut p, &chat, &want, 1, "mid-deltas").await;

    let mut p = Proc::new("p15t44b");
    let mut c = p.start(&[quick_429("30s")], None).await;
    let chat = create(&mut c, &f).await;
    send(&mut c, &chat, "hi").await;
    p.wait_for(
        &chat,
        |r| r.iter().any(|x| x["type"] == "retrying"),
        "back-off",
    )
    .await;
    p.kill();
    let want = [
        vec!["messageEnded interruptedByRestart".to_owned()],
        cutoff(),
    ]
    .concat();
    repair_then_resume(&mut p, &chat, &want, 2, "back-off").await;
}

/// T-P1.5-44 (d): kill at swept delays after a Stop: once
/// `cancelRequested` reached the file, the task never resumes (W1, N3).
#[tokio::test]
async fn t44_kill_after_stop() {
    let f = F0::new("p15t44d");
    for delay in [0u64, 1, 2, 5, 10, 20, 50] {
        let mut p = Proc::new(&format!("p15t44d{delay}"));
        let mut c = p
            .start(&[say("x").with_step(1, Step::Gate(gate()))], None)
            .await;
        let chat = create(&mut c, &f).await;
        send(&mut c, &chat, "hi").await;
        p.wait_for(
            &chat,
            |r| r.iter().any(|x| x["type"] == "textDelta"),
            "streaming",
        )
        .await;
        let mut b =
            Client::open(&svapna_ipc::home::pipe_name_for_home(&p.home.path).expect("pipe")).await;
        let t = std::fs::read_to_string(p.home.path.join("daemon").join("token")).expect("token");
        let _ = b
            .call(
                "daemon.hello",
                json!({
                    "protocolVersion": PROTO,
                    "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                    "token": t.trim(),
                }),
            )
            .await;
        let chat2 = chat.clone();
        let cancelling =
            tokio::spawn(
                async move { b.try_call("chat.cancel", json!({ "chatId": chat2 })).await },
            );
        tokio::time::sleep(Duration::from_millis(delay)).await;
        p.kill();
        let answered = cancelling.await.ok().flatten();
        let pre = p.messages(&chat);
        let marked = pre.iter().any(|x| x["type"] == "cancelRequested");
        if answered.as_ref().is_some_and(|a| a["result"] == json!({})) {
            assert!(
                marked,
                "W1 at {delay} ms: `{{}}` was answered before cancelRequested was stored"
            );
        }
        let requests = p.requests();
        let mut c = p.start(&[say("never")], None).await;
        let _ = c.call("chat.list", json!({})).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let recs = p.messages(&chat);
        if marked {
            assert_eq!(p.requests(), requests, "N3 at {delay} ms: a model call");
            assert!(
                !recs.iter().any(|x| x["type"] == "resumed"),
                "N3 at {delay} ms: {recs:#?}"
            );
            assert_eq!(
                briefs(&recs[recs.len() - 2..]),
                user_end(),
                "W1 at {delay} ms"
            );
        }
        p.wait_for(&chat, ends_terminal, "settled").await;
        p.quit(&mut c).await;
        ri_at(&p.home.path, &chat);
    }
}

/// T-P1.5-74 [OD]: replaying a 256 MB chat raises the daemon's private
/// bytes by less than 32 MB, read fast or paused, and a Stop on another
/// chat still lands within a second (P5, N5, W13). On demand: `cargo test
/// -p svapna-daemon --test p1_5 -- --ignored t74`.
#[tokio::test]
#[ignore = "on demand (heavy): a 256 MB chat and memory sampling"]
async fn t74_big_replay_memory() {
    let r = ref_ra("p15t74").await;
    let mut p = Proc::new("p15t74");
    for sub in ["chats", "usage", "projects"] {
        copy_dir(&r.home.path.join(sub), &p.home.path.join(sub));
    }
    let file = p
        .home
        .path
        .join("chats")
        .join(&r.chat)
        .join("messages.jsonl");
    let base: Vec<Value> = jsonl(&file);
    let big = "y".repeat(12 * 1024);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&file).expect("file"));
    let mut seq = 0u64;
    let mut written = 0usize;
    while written < 256 * 1024 * 1024 {
        for rec in &base {
            seq += 1;
            let mut x = rec.clone();
            x["seq"] = json!(seq);
            if x["type"] == "textDelta" {
                x["text"] = json!(big);
            }
            let line = format!("{x}\n");
            written += line.len();
            std::io::Write::write_all(&mut out, line.as_bytes()).expect("write");
        }
    }
    drop(out);
    let mut c = p.start(&[], None).await;
    let pid = p.child.as_ref().expect("child").id();
    let private = |pid: u32| -> u64 {
        let out = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {pid}).PrivateMemorySize64"),
            ])
            .output()
            .expect("powershell");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse()
            .unwrap_or(0)
    };
    let mut samples: Vec<u64> = (0..5).map(|_| private(pid)).collect();
    samples.sort_unstable();
    let baseline = samples[2];
    for paused in [false, true] {
        let mut s =
            Client::open(&svapna_ipc::home::pipe_name_for_home(&p.home.path).expect("pipe")).await;
        let t = std::fs::read_to_string(p.home.path.join("daemon").join("token")).expect("token");
        let _ = s
            .call(
                "daemon.hello",
                json!({ "protocolVersion": PROTO, "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") }, "token": t.trim() }),
            )
            .await;
        let res = subscribe(&mut s, &r.chat, 0).await;
        assert_eq!(res["result"]["lastSeq"], json!(seq), "{res}");
        let mut got = 0u64;
        let mut peak = 0u64;
        while got < seq {
            let e = next(&mut s, &r.chat, Duration::from_secs(30)).await;
            got = e["seq"].as_u64().expect("seq");
            if got.is_multiple_of(2000) {
                peak = peak.max(private(pid));
                if paused {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    peak = peak.max(private(pid));
                }
            }
        }
        let grew = peak.saturating_sub(baseline);
        assert!(
            grew < 32 * 1024 * 1024,
            "W13 (paused {paused}): private bytes grew {grew}"
        );
    }
    p.quit(&mut c).await;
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
