//! An install cut off by the end of its process, and the next start: T-O2-46, 54 to 56, recovery half (R2, C3, C5, C6).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::seams;
use svapna_agent::workspace::{Prepared, WorkspaceEnv, recover_at_start, sweep_pending_deletes};
use svapna_protocol::{InstallOutcome, TaskFlag, WorkspaceStage, WorkspaceState};
use svapna_store::{ChatId, Store};

use crate::r::*;
use crate::w::*;

const CHILD_LAB: &str = "SVAPNA_O2_INSTALL_LAB";
const READY: WorkspaceState = WorkspaceState::Ready;
const HALF: &str = "mkdir -p node_modules/pkg1\necho half > node_modules/pkg1/a.js\necho notes > install-notes.txt\nprintf half > package-lock.json";
const PARK: &str = "touch \"$SIG/at\"\nsleep 600";

/// Runs an install in a child process on the lab, with `.env` copied; `stop_at` is a file whose appearance stops the install.
fn spawn(w: &W, chat: &ChatId, command: &str, git: &Path, stop_at: Option<&Path>) -> Child {
    let order = json!({
        "chat": chat.as_str(), "command": command, "git": git, "stopAt": stop_at,
    });
    put(w.lab.base(), "child.json", order.to_string());
    let child = ["--exact", "l_recover::o2_install_child", "--ignored"];
    Command::new(std::env::current_exe().expect("exe"))
        .args(child)
        .env(CHILD_LAB, w.lab.base())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the child")
}

/// The process these tests kill.
#[test]
#[ignore = "started by the tests of l_recover"]
fn o2_install_child() {
    let Some(base) = std::env::var_os(CHILD_LAB).map(PathBuf::from) else {
        return;
    };
    let order: Value = serde_json::from_slice(&read(&base.join("child.json"))).expect("json");
    let text = |name: &str| order[name].as_str().map(str::to_owned);
    let mut lab = Lab::new("o2-child");
    lab.repo = base.join("repo");
    lab.home = base.join("home");
    lab.svwt = base.join("svwt");
    lab.store = Store::open(&lab.home);
    lab.env = WorkspaceEnv {
        git: text("git").map(PathBuf::from),
        home: lab.home.clone(),
        clones_root: lab.svwt.clone(),
        global_excludes: Some(base.join("global-ignore")),
    };
    let w = W { lab };
    let chat = ChatId::parse(&text("chat").expect("chat")).expect("chat");
    let rig = Rig::new();
    std::thread::scope(|s| {
        if let Some(stop_at) = text("stopAt") {
            let stop = rig.stop.clone();
            s.spawn(move || {
                wait_for(Path::new(&stop_at));
                stop.cancel();
            });
        }
        let view = installing(&[".env"], &text("command").expect("command"));
        let _ = rig.prepare(&w, &w.lab.env, &chat, 0, &view);
    });
}

fn end(mut child: Child) {
    child.kill().expect("kill");
    child.wait().expect("wait");
}

/// The next start after a cut-off install: its process is gone, and its end is logged once with nothing nobody saw (R2, D4, SQ9).
fn next_start(w: &W, chat: &ChatId) -> Done {
    let before = w.lab.record(chat);
    assert_eq!(before.state, WorkspaceState::Preparing);
    assert_eq!(before.stage, Some(WorkspaceStage::Installing));
    let hash = before.config_hash.clone().expect("the config's hash");
    let rig = Rig::new();
    let pid = w.pid();
    let limit = Instant::now() + Duration::from_secs(10);
    while !rig.exited(pid) {
        assert!(Instant::now() < limit, "the install outlived its process");
        std::thread::sleep(Duration::from_millis(20));
    }
    recover_at_start(&w.lab.env, &w.lab.store);
    sweep_pending_deletes(&w.lab.env, &w.lab.store);
    let log = w.install_log(chat);
    let log: Vec<&Value> = log.iter().filter(|r| r["outcome"] == "cutOff").collect();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["configHash"], json!(hash));
    for name in ["shell", "durationMs", "output", "reason"] {
        assert!(log[0].get(name).is_none(), "{name}: {}", log[0]);
    }
    for name in ["timedOut", "stopped", "leftoversStopped"] {
        assert_eq!(log[0][name], false, "{name}");
    }
    assert!(log[0]["exitCode"].is_null());
    Done {
        chat: chat.clone(),
        rec: w.lab.record(chat),
    }
}

/// The clone is back at its baseline with its copied files, the attempt isn't counted, and neither a second start nor anything else runs the install again (R2, R4).
#[track_caller]
fn put_back(w: &W, done: &Done) {
    let result = done.ended(READY, InstallOutcome::CutOff);
    assert_eq!((result.exit_code, result.duration_ms), (None, None));
    assert_eq!(done.rec.attempts, 0);
    assert!(done.rec.install_commit.is_none());
    assert_eq!(done.items(), [".env", "config/.env"]);
    let clone = done.clone();
    let base = done.rec.baseline_commit.clone().expect("baseline");
    settled_at(w, &clone, &done.chat, &base);
    assert!(locks(&clone).is_empty(), "{:?}", locks(&clone));
    assert!(!clone.join("install-notes.txt").exists());
    let lock = read(&w.lab.repo.join("package-lock.json"));
    assert_eq!(read(&clone.join("package-lock.json")), lock);
    assert_eq!(read(&clone.join(".env")), ENV.as_bytes());
    w.no_command_stored();
    assert_eq!(recover_at_start(&w.lab.env, &w.lab.store), 0);
    assert_eq!(w.lab.record(&done.chat), done.rec, "a second start");
    assert_eq!(w.starts().len(), 1, "the install ran again");
}

/// A lab, a chat, and the state its killed install left.
fn killed_at(label: &str, body: &str) -> (W, ChatId) {
    let w = W::new(label);
    let chat = w.lab.chat();
    let child = spawn(&w, &chat, &w.script("run", body), &git_exe(), None);
    wait_for(&w.sig().join("at"));
    end(child);
    (w, chat)
}

/// T-O2-54: a kill with files half written and git locks left (R2, C3, C6).
#[test]
fn t54_killed_in_the_install() {
    let body = format!("{HALF}\necho > .git/index.lock\necho > .git/HEAD.lock\n{PARK}");
    let (w, chat) = killed_at("t54", &body);
    let done = next_start(&w, &chat);
    let reset = Done::listed(&done.install().reset);
    assert_eq!(reset.len(), 2, "{reset:?}");
    assert!(done.clone().join("node_modules/pkg1/a.js").is_file());
    put_back(&w, &done);
}

/// T-O2-54: a kill while the install's own git holds the index (R2, C6, K2-3).
#[test]
fn t54_killed_in_its_git_add() {
    let w = W::new("t54a");
    let chat = w.lab.chat();
    let body = format!(
        "{HALF}\nmkdir .cache\nfor i in $(seq 1500); do echo $i > .cache/$i; done\ntouch \"$SIG/at\"\nwhile :; do git add -f .cache; git rm -rq --cached .cache; done"
    );
    let child = spawn(&w, &chat, &w.script("run", &body), &git_exe(), None);
    wait_for(&w.sig().join("at"));
    let lock = w.lab.svwt.join(chat.short()).join(".git/index.lock");
    let limit = Instant::now() + Duration::from_secs(60);
    while !lock.exists() {
        assert!(Instant::now() < limit, "git never took the index");
    }
    end(child);
    put_back(&w, &next_start(&w, &chat));
}

/// A kill while svapna's own git is at `hang`, after the install ended.
fn killed_in_svapnas_git(label: &str, body: &str, hang: &str, stop: bool) -> (W, ChatId) {
    let w = W::new(label);
    let chat = w.lab.chat();
    let spy = w.lab.spy(&json!({}));
    let config = spy.dir.join("spy.json");
    let text = String::from_utf8(read(&config)).expect("utf-8");
    let text = text.replacen('{', &format!("{{\"hang\":\"{hang}\","), 1);
    let next = put(w.lab.base(), "spy-next.json", text);
    let (next, config) = (posix(&next), posix(&config));
    let wait = if stop { PARK } else { "" };
    let body = format!("{body}\ncp '{next}' '{config}'\n{wait}");
    let at = w.sig().join("at");
    let stop_at = stop.then_some(at.as_path());
    let child = spawn(&w, &chat, &w.script("run", &body), &spy.exe, stop_at);
    wait_for(&spy.dir.join("grandchild.pid"));
    end(child);
    (w, chat)
}

/// T-O2-54: a kill after the install's commit is written but before anything names it (R2, SQ8).
#[test]
fn t54_killed_after_its_commit() {
    let body = "echo LOCK2 > package-lock.json\necho g > install-notes.txt";
    let (w, chat) = killed_in_svapnas_git("t54c", body, "update-ref", false);
    let log = w.install_log(&chat);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["outcome"], "passed");
    put_back(&w, &next_start(&w, &chat));
}

/// T-O2-54: a kill in the reset after a Stop ends as `cutOff`, the reset finished (R2).
#[test]
fn t54_killed_in_the_reset() {
    let (w, chat) = killed_in_svapnas_git("t54r", HALF, "read-tree", true);
    put_back(&w, &next_start(&w, &chat));
}

/// T-O2-46, 54: recovery checks `.git` before its reset: a tampered config is put back and flagged (R2, AGY 11).
#[test]
fn t54_tampered_config() {
    let w = W::new("t54t");
    put(w.lab.base(), "mark.sh", w.lab.marker_script("planted"));
    let mark = posix(&w.lab.base().join("mark.sh"));
    let chat = w.lab.chat();
    let body = format!("{HALF}\ngit config core.fsmonitor '{mark}'\n{PARK}");
    let child = spawn(&w, &chat, &w.script("run", &body), &git_exe(), None);
    wait_for(&w.sig().join("at"));
    end(child);
    let done = next_start(&w, &chat);
    assert_eq!(done.install().flags, [TaskFlag::ConfigRestored]);
    w.lab.no_marker();
    put_back(&w, &done);
}

/// T-O2-46, 54: recovery of a clone with other object folders makes it `damaged`, its attempt not counted and nothing put back (R2, G4).
#[test]
fn t54_damaged() {
    let body = format!("{HALF}\necho /c/elsewhere > .git/objects/info/alternates\n{PARK}");
    let (w, chat) = killed_at("t54d", &body);
    let done = next_start(&w, &chat);
    done.ended(WorkspaceState::Damaged, InstallOutcome::CutOff);
    assert_eq!(done.rec.attempts, 0);
    assert_eq!(read(&done.clone().join("package-lock.json")), b"half");
}

/// T-O2-54: a reset that can't finish at the next start fails the attempt and takes the folder (R2, C5).
#[test]
fn t54_recovery_fails() {
    let (w, chat) = killed_at("t54f", &format!("{HALF}\n{PARK}"));
    seams::set_install_reset_fails(true);
    let done = next_start(&w, &chat);
    seams::set_install_reset_fails(false);
    let state = (done.rec.state, done.rec.attempts);
    assert_eq!(state, (WorkspaceState::Failed, 1));
    assert!(done.rec.stage.is_none() && done.rec.path.is_none());
    assert!(w.clones().is_empty(), "{:?}", w.clones());
}

/// T-O2-54: Quit during the install leaves the clone as it stands for the next start, which ends it the same way (R2).
#[test]
fn t54_quit() {
    let w = W::new("t54q");
    let rig = Rig::new();
    let chat = w.lab.chat();
    let view = installing(&[".env"], &w.script("run", &format!("{HALF}\n{PARK}")));
    let (at, quit) = (w.sig().join("at"), Arc::clone(&rig.quit));
    let made = std::thread::scope(|s| {
        s.spawn(move || {
            wait_for(&at);
            quit.store(true, Ordering::SeqCst);
        });
        rig.prepare(&w, &w.lab.env, &chat, 0, &view)
    });
    assert!(matches!(made, Prepared::Cancelled));
    assert_eq!(w.install_log(&chat).len(), 0);
    put_back(&w, &next_start(&w, &chat));
}

/// T-O2-55: a delete during the install ends its processes and leaves no clone (R3, X1).
#[test]
fn t55_deleted_in_the_install() {
    let w = W::new("t55");
    let rig = Rig::new();
    let chat = w.lab.chat();
    let view = installing(&[".env"], &w.script("run", PARK));
    let (at, cancel) = (w.sig().join("at"), rig.cancel.clone());
    let made = std::thread::scope(|s| {
        s.spawn(move || {
            wait_for(&at);
            cancel.cancel();
        });
        rig.prepare(&w, &w.lab.env, &chat, 0, &view)
    });
    assert!(matches!(made, Prepared::Cancelled));
    assert!(rig.gone(w.pid()));
    assert!(w.clones().is_empty(), "{:?}", w.clones());
}
