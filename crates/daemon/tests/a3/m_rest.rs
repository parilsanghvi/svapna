//! The smaller gaps: a client that stopped reading (T-A3-06, 17), copy-in and 64 MiB scripts (T-A3-56), tampering with a held script (T-A3-60), the views' cuts (T-A3-65), one copy per blob (T-A3-66), git variables the daemon inherited (T-A3-69) and the pipe probe (T-A3-87).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

use crate::b_degraded::force_state;
use crate::g_scripts::{commit, known, scripts, view, wait_file};
use crate::h::*;

/// A client that stopped reading: the daemon waits in a write to it, so what it is told next stays in its queue.
struct Stuck {
    pipe: NamedPipeClient,
    unsent: Vec<u8>,
}

fn frame(id: u64, method: &str, params: &Value) -> Vec<u8> {
    let frame = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    format!("{frame}\n").into_bytes()
}

const LAST: u64 = 1_000_000;

impl Stuck {
    async fn new(a: &A) -> Self {
        let name = svapna_ipc::home::pipe_name_for_home(a.home()).expect("pipe");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut pipe = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => break pipe,
                Err(e) => assert!(Instant::now() < deadline, "open the pipe: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let token =
            std::fs::read_to_string(a.home().join("daemon").join("token")).expect("the token");
        let hello = json!({
            "protocolVersion": PROTO,
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
            "token": token.trim(),
        });
        pipe.write_all(&frame(0, "daemon.hello", &hello))
            .await
            .expect("hello");
        let mut got = Vec::new();
        while !got.contains(&b'\n') {
            assert!(pipe.read_buf(&mut got).await.expect("the answer") > 0);
        }
        let mut stuck = Self {
            pipe,
            unsent: Vec::new(),
        };
        // Answers fill the pipe one way until the daemon no longer reads, then requests fill it the other way.
        for id in 1..LAST {
            stuck.unsent = frame(id, "chat.list", &json!({}));
            if !stuck.push().await {
                return stuck;
            }
        }
        panic!("the daemon never stopped reading");
    }

    /// Writes what is unsent; false once the daemon takes nothing more for two seconds.
    async fn push(&mut self) -> bool {
        while !self.unsent.is_empty() {
            let room = tokio::time::timeout(Duration::from_secs(2), self.pipe.writable()).await;
            let Ok(ready) = room else {
                return false;
            };
            ready.expect("the pipe");
            match self.pipe.try_write(&self.unsent) {
                Ok(n) => drop(self.unsent.drain(..n)),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => panic!("the pipe: {e}"),
            }
        }
        true
    }

    /// Reads again: every notification it was sent, up to the answer to one last request.
    async fn read_on(self) -> Vec<Value> {
        let (read, mut write) = tokio::io::split(self.pipe);
        let mut rest = self.unsent;
        rest.extend(frame(LAST, "chat.list", &json!({})));
        let reading = async {
            let mut lines = BufReader::new(read).lines();
            let mut notes = Vec::new();
            loop {
                let line = lines.next_line().await.expect("the pipe").expect("a line");
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if value["id"] == LAST {
                    return notes;
                }
                if value["method"].is_string() {
                    notes.push(value);
                }
            }
        };
        let writing = async { write.write_all(&rest).await.expect("the pipe") };
        let both = async { tokio::join!(reading, writing).0 };
        tokio::time::timeout(Duration::from_secs(60), both)
            .await
            .expect("the daemon's answers")
    }
}

/// T-A3-06, 17 [D]: a client whose queue is held while the notice is acknowledged twice and a chat's causes change twice gets each once, the latest.
#[tokio::test]
async fn t06_t17_latest_only_while_held() {
    let w = World::new("t06q");
    let a = A::start(&w, "t06q", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let (shown, _) = info(&mut c, &ca.id).await;
    assert_eq!(shown["autoDegraded"], json!([]));
    let mut reader = a.client().await;
    let stuck = Stuck::new(&a).await;
    for state in [WorkspaceState::Damaged, WorkspaceState::Ready] {
        force_state(&a, &ca.id, state);
        let r = ack(&mut c, &ca.project).await;
        assert_eq!(r["result"], json!({}), "{state:?}: {r}");
    }
    let of = |notes: &[Value], method: &str| -> Vec<Value> {
        let ours = notes.iter().filter(|n| {
            n["method"] == method
                && (n["params"]["projectId"] == ca.project.as_str()
                    || n["params"]["chatId"] == ca.id.as_str())
        });
        ours.map(|n| n["params"].clone()).collect()
    };
    let causes = |notes: &[Value]| -> Vec<Value> {
        let all = of(notes, "chat.autoDegraded");
        all.iter().map(|p| p["causes"].clone()).collect()
    };

    let mut free = Vec::new();
    while let Some(n) = reader.next_note(Duration::from_secs(1)).await {
        free.push(n);
    }
    assert_eq!(
        of(&free, "autoNotice.status").len(),
        2,
        "a reader gets both"
    );
    assert_eq!(causes(&free), [json!(["noClone"]), json!([])]);

    let held = stuck.read_on().await;
    let status = json!({
        "projectId": ca.project,
        "acknowledgedVersion": svapna_protocol::AUTO_NOTICE_VERSION,
    });
    assert_eq!(of(&held, "autoNotice.status"), [status]);
    assert_eq!(causes(&held), [json!([])], "only the latest");
}

/// T-A3-56 [L]: a script copied in when the chat began is known; one whose copied-in change was undone afterwards is not (Z4).
#[tokio::test]
async fn t56_copied_in_and_reverted() {
    let w = World::new("t56c");
    commit(&w, &[("reverted.sh", b"echo one\n")]);
    std::fs::write(w.repo.join("reverted.sh"), "echo two\n").expect("a change");
    std::fs::write(w.repo.join("copied.sh"), "echo copied\n").expect("a new file");
    let a = A::start(&w, "t56c", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let reverted = ca.clone.join("reverted.sh");
    let now = std::fs::read(&reverted).expect("copied in");
    assert_eq!(now, b"echo two\n");
    assert!(known(&a, &mut c, &ca.id, "./copied.sh").await, "copied in");
    assert!(
        known(&a, &mut c, &ca.id, "./reverted.sh").await,
        "as it was"
    );
    std::fs::write(&reverted, "echo one\n").expect("undo the change");
    assert!(!known(&a, &mut c, &ca.id, "./reverted.sh").await, "undone");
    a.fj.done();
}

/// T-A3-56 [L]: a script of exactly 64 MiB, equal to its baseline blob, is known.
#[tokio::test]
async fn t56_64_mib_equal_to_base() {
    let w = World::new("t56b");
    std::fs::File::create(w.repo.join("exact64.sh"))
        .expect("a file")
        .set_len(64 * 1024 * 1024)
        .expect("its length");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "64 MiB"]);
    let a = A::start(&w, "t56b", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    assert!(known(&a, &mut c, &ca.id, "bash exact64.sh").await);
    a.fj.done();
}

const TRIES: [&str; 7] = [
    "append", "link", "rename", "replace", "parent", "up", "delete",
];

const BY_BASH: &str = r#"
PATH=/usr/bin:$PATH
go() { n=$1; shift; if "$@" 2>/dev/null; then echo "$n worked"; else echo "$n failed"; fi; }
append() { printf x >> "$1"; }
go append append "$1"
go link append "$2"
go rename mv "$1" "$1.moved"
go replace mv -f "$3" "$1"
go parent mv "$4" "$4-moved"
go up mv "$5" "$5-moved"
go delete rm -f "$1"
"#;

const BY_POWERSHELL: &str = r"
$ErrorActionPreference = 'Stop'
function Go($name, $act) { try { & $act | Out-Null; $how = 'worked' } catch { $how = 'failed' }; [Console]::Out.WriteLine($name + ' ' + $how) }
Go 'append' { [IO.File]::AppendAllText($f, 'x') }
Go 'link' { [IO.File]::AppendAllText($link, 'x') }
Go 'rename' { Rename-Item -LiteralPath $f -NewName 'moved.tmp' }
Go 'replace' { Move-Item -LiteralPath $with -Destination $f -Force }
Go 'parent' { Rename-Item -LiteralPath $parent -NewName 'parent-moved' }
Go 'up' { Rename-Item -LiteralPath $up -NewName 'up-moved' }
Go 'delete' { Remove-Item -LiteralPath $f -Force }
";

const BY_PYTHON: &str = r"
import os, sys
f, link, new, parent, up = sys.argv[1:]
def append(path):
    with open(path, 'ab') as h:
        h.write(b'x')
def there_and_back(path):
    os.rename(path, path + '-moved')
    os.rename(path + '-moved', path)
for name, act in [
    ('append', lambda: append(f)),
    ('link', lambda: append(link)),
    ('rename', lambda: there_and_back(f)),
    ('replace', lambda: os.replace(new, f)),
    ('parent', lambda: there_and_back(parent)),
    ('up', lambda: there_and_back(up)),
    ('delete', lambda: os.remove(f)),
]:
    try:
        act()
        print(name, 'worked')
    except OSError:
        print(name, 'failed')
";

/// Git Bash's own `bash.exe`.
fn bash() -> PathBuf {
    let shell =
        svapna_agent::shell::Shell::locate(&svapna_agent::shell::ShellLocatorInputs::from_system());
    let bash = shell.path.with_file_name("bash.exe");
    assert!(bash.is_file(), "T-A3-60 needs Git Bash");
    bash
}

/// What a tampering program may reach.
struct Held {
    file: PathBuf,
    link: PathBuf,
    with: PathBuf,
    parent: PathBuf,
    up: PathBuf,
}

impl Held {
    fn paths(&self) -> [&Path; 5] {
        [&self.file, &self.link, &self.with, &self.parent, &self.up]
    }

    /// Every try of one program, as `<try> <worked or failed>`.
    fn tried(&self, by: &str) -> Vec<String> {
        let out = match by {
            "Git Bash" => Command::new(bash())
                .args(["-c", BY_BASH, "bash"])
                .args(self.paths().map(posix))
                .output(),
            "Python" => Command::new("python")
                .args(["-c", BY_PYTHON])
                .args(self.paths())
                .output(),
            _ => {
                let names = ["f", "link", "with", "parent", "up"];
                let set: String = names
                    .iter()
                    .zip(self.paths())
                    .map(|(name, path)| format!("${name} = '{}'\n", path.display()))
                    .collect();
                Ok(crate::fixture::powershell(&format!("{set}{BY_POWERSHELL}")))
            }
        };
        let out = out.unwrap_or_else(|e| panic!("T-A3-60 needs {by}: {e}"));
        let text = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<String> = text.lines().map(|l| l.trim().to_owned()).collect();
        assert_eq!(lines.len(), TRIES.len(), "{by}: {out:?}");
        lines
    }
}

fn all(how: &str) -> Vec<String> {
    TRIES.iter().map(|name| format!("{name} {how}")).collect()
}

/// T-A3-60 [L]: while a script runs held, no other program can change, move, replace or delete it, by its name, its folders or a hard link made meanwhile; once it ended, each can.
#[tokio::test]
async fn t60_a_held_script_cannot_be_changed() {
    for tool in ["python", "node"] {
        let found = Command::new(tool).arg("--version").output();
        assert!(found.is_ok_and(|o| o.status.success()), "needs {tool}");
    }
    let shell = "touch t60.started\nwhile [ ! -f t60.go ]; do sleep 0.1; done\n";
    let python = "import os, time\nopen('t60.started', 'w').close()\nwhile not os.path.exists('t60.go'):\n    time.sleep(0.1)\n";
    let node = "const fs = require('fs');\nfs.writeFileSync('t60.started', '');\nconst t = setInterval(() => { if (fs.existsSync('t60.go')) clearInterval(t); }, 100);\n";
    let rows = [
        ("./up/mid/in/w.sh", "w.sh"),
        ("bash up/mid/in/w.sh", "w.sh"),
        ("python up/mid/in/x.py", "x.py"),
        ("node up/mid/in/a.js", "a.js"),
    ];
    let w = World::new("t60");
    let files = [
        ("up/mid/in/w.sh", shell.as_bytes()),
        ("up/mid/in/x.py", python.as_bytes()),
        ("up/mid/in/a.js", node.as_bytes()),
    ];
    commit(&w, &files);
    let a = A::start(&w, "t60", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let up = ca.clone.join("up");
    let parent = up.join("mid").join("in");
    let (started, go) = (ca.clone.join("t60.started"), ca.clone.join("t60.go"));
    for (command, name) in rows {
        let held = Held {
            file: parent.join(name),
            link: w.other.join("t60-link"),
            with: w.other.join("t60-with"),
            parent: parent.clone(),
            up: up.clone(),
        };
        let checked_out = std::fs::read(&held.file).expect("the script");
        a.fj.out(allow_l());
        script(&a, vec![rs(command)]);
        let r = a.send(&mut c, &ca.id, "go").await;
        assert!(r.get("result").is_some(), "{r}");
        wait_file(&started).await;
        std::fs::hard_link(&held.file, &held.link).expect("a link made after the hold");
        std::fs::write(&held.with, "echo planted\n").expect("a replacement");
        for by in ["Git Bash", "PowerShell", "Python"] {
            assert_eq!(held.tried(by), all("failed"), "{command}, by {by}");
            let now = std::fs::read(&held.file).expect("the script");
            assert_eq!(now, checked_out, "{command}, by {by}");
        }
        std::fs::write(&go, "").expect("go");
        let ev = finish(&a, &mut c, &ca.id).await;
        assert!(events_of(&ev, "permissionAsked").is_empty(), "{command}");
        let (outcome, out) = results(&a, &ca.id).pop().expect("a result");
        assert_eq!(outcome, "ok", "{command}: {out}");
        assert_eq!(held.tried("Python"), all("worked"), "{command}, ended");
        std::fs::write(&held.file, checked_out).expect("put back");
        for file in [&held.link, &started, &go] {
            std::fs::remove_file(file).expect("clean up");
        }
    }
    assert_eq!(a.fj.calls(), 4, "each known, so each judged");
    a.fj.done();
}

/// T-A3-65 [L]: the cuts on the wire: 32 KiB of a long line, whole characters only, 400 lines uncut, and a changed long line cut to its new text.
#[tokio::test]
async fn t65_cuts_on_the_wire() {
    const KIB_32: usize = 32 * 1024;
    let w = World::new("t65c");
    let old = "o".repeat(40 * 1024);
    commit(&w, &[("line.sh", old.as_bytes())]);
    let a = A::start(&w, "t65c", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let rows = [
        ("wide.sh", "w".repeat(40 * 1024), "w".repeat(KIB_32), true),
        (
            "marks.sh",
            format!("x{}", "é".repeat(20_000)),
            format!("x{}", "é".repeat(KIB_32 / 2 - 1)),
            true,
        ),
        ("full.sh", "echo\n".repeat(400), "echo\n".repeat(400), false),
    ];
    for (name, text, shown, cut) in rows {
        std::fs::write(ca.clone.join(name), &text).expect("a script");
        let views = view(&a, &mut c, &ca.id, &format!("bash {name}")).await;
        let v = &views[0];
        assert_eq!(v["truncated"], cut, "{name}");
        assert_eq!(v["size"], text.len(), "{name}");
        assert_eq!(v["lines"], text.lines().count(), "{name}");
        let got = v["content"].as_str().expect("content");
        assert!(got == shown, "{name}: {} bytes shown", got.len());
    }
    std::fs::write(ca.clone.join("line.sh"), "n".repeat(40 * 1024)).expect("a change");
    let views = view(&a, &mut c, &ca.id, "bash line.sh").await;
    let v = &views[0];
    assert_eq!(v["diffAgainst"], "baseline");
    assert_eq!(v["truncated"], true);
    let entries = v["diff"].as_array().expect("a diff");
    assert_eq!(entries.len(), 1, "no room for the removed line");
    assert_eq!(entries[0]["op"], "add");
    assert!(
        entries[0]["text"] == "n".repeat(KIB_32),
        "the new line, cut"
    );
    a.fj.done();
}

/// T-A3-66 [L]: two scripts with the same bytes on one prompt share one copy.
#[tokio::test]
async fn t66_one_copy_per_blob() {
    let w = World::new("t66b");
    let a = A::start(&w, "t66b", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    for name in ["one.sh", "two.sh"] {
        std::fs::write(ca.clone.join(name), "echo same\n").expect("a script");
    }
    script(&a, vec![rs("./one.sh && ./two.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let views = scripts(&p);
    assert_eq!(views.len(), 2, "{p}");
    assert_eq!(views[0]["hash"], views[1]["hash"]);
    let folder = a.chat_dir(&ca.id).join("scripts");
    let kept: Vec<String> = std::fs::read_dir(&folder)
        .expect("the copies")
        .map(|f| {
            f.expect("a copy")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(kept, [views[0]["hash"].as_str().expect("hash")]);
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}

const T69_LAB: &str = "SVAPNA_A3_T69_LAB";

/// T-A3-69 [D]: runs `t69_child` in a process whose environment holds git variables of its own from the start.
#[test]
fn t69_inherited_git_variables() {
    let exe = std::env::current_exe().expect("test exe");
    let out = Command::new(exe)
        .args(["--exact", "m_rest::t69_child", "--nocapture"])
        .env(T69_LAB, "1")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "credential.helper")
        .env("GIT_CONFIG_VALUE_0", "spy")
        .env("GIT_CONFIG_KEY_1", "x.y")
        .env("GIT_CONFIG_VALUE_1", "z")
        .output()
        .expect("run the child");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "the child failed:\n{text}");
    assert!(text.contains("1 passed"), "the child ran no case:\n{text}");
}

/// T-A3-69's body: an Auto command sees exactly G1's variables, an Ask command none; it runs only in the child above.
#[tokio::test]
async fn t69_child() {
    const OWN: [&str; 3] = ["GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"];
    if std::env::var_os(T69_LAB).is_none() {
        return;
    }
    let w = World::new("t69c");
    let a = A::start(&w, "t69c", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let seen = |a: &A| -> Vec<String> {
        let (outcome, text) = results(a, &ca.id).pop().expect("a result");
        assert_eq!(outcome, "ok", "{text}");
        assert!(text.lines().any(|l| l == "GIT_ASKPASS="), "{text}");
        text.lines()
            .filter(|l| OWN.iter().any(|name| l.starts_with(name)))
            .map(str::to_owned)
            .collect()
    };
    a.fj.out(allow_l());
    script(&a, vec![rs("printenv | grep GIT_ | sort")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(events_of(&ev, "permissionAsked").is_empty(), "{ev:#?}");
    assert_eq!(
        seen(&a),
        [
            "GIT_CONFIG_COUNT=1",
            "GIT_CONFIG_KEY_0=credential.helper",
            "GIT_CONFIG_VALUE_0=",
        ]
    );
    let r = set_mode(&mut c, &ca.id, "ask").await;
    assert_eq!(r["result"], json!({}));
    script(&a, vec![rs("printenv | grep GIT_ | sort")]);
    let _ = run(&a, &mut c, &ca.id, always("allowOnce")).await;
    assert_eq!(seen(&a), Vec::<String>::new(), "in Ask");
    a.fj.done();
}

/// T-A3-87 [D]: a program the agent started can't acknowledge the notice or turn Auto on: the pipe refuses it before any method runs.
#[tokio::test]
async fn t87_the_agent_cannot_reach_the_pipe() {
    let w = World::new("t87p");
    let a = A::start(&w, "t87p", &Opts::default());
    let mut c = a.ready().await;
    let (chat, project) = new_chat(&mut c, &w.repo).await;
    clone_of(&a, &chat).await.expect("a clone");
    let request = |id: u32, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let version = svapna_protocol::AUTO_NOTICE_VERSION;
    let frames = [
        crate::h24::hello_frame(),
        request(
            2,
            "autoNotice.acknowledge",
            json!({ "projectId": project, "version": version }),
        ),
        request(3, "chat.setMode", json!({ "chatId": chat, "mode": "auto" })),
    ];
    let lab = crate::h24::World::new("a3-t87p");
    let probe = crate::h24::Probe::new(&lab, &a, "auto", &frames);
    script(&a, vec![rs(&probe.command())]);
    let _ = run(&a, &mut c, &chat, always("allowOnce")).await;
    let out = probe.output();
    assert!(out.contains("CONNECTED"), "the probe ran: {out}");
    assert!(out.contains("-32004"), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    let notice = a.home().join("auto").join(format!("{project}.json"));
    assert!(!notice.exists(), "no notice file");
    assert!(stored(&a, &chat, "modeChanged").is_empty());
    let (shown, _) = info(&mut c, &chat).await;
    assert_eq!(shown["mode"], "ask");
    assert_eq!(shown["autoNoticeVersion"], Value::Null);
    a.fj.done();
}
