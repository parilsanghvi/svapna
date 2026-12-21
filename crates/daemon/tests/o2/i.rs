//! Installs for the daemon tests: scripts beside the checkout, the files they signal with, and what they started.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub use crate::h24::posix;

/// In every install command, and never in anything svapna writes or sends (N9, D4).
pub const CANARY: &str = "CMD-CANARY-4e7b";

/// Printed by every script, and only ever in `log.jsonl` (J9).
pub const OUTPUT: &str = "OUT-CANARY-91d2";

/// Rewrites a tracked file, adds one, and fills an ignored folder.
pub const PASS: &str = "mkdir -p node_modules/x\necho made > node_modules/x/index.js\necho LOCK2 > package-lock.json\necho gen > gen.txt";

/// Says it started, then waits for `go`, but not for good, so a failed test ends.
pub const WAIT: &str = "touch \"$SIG/started\"\nfor _ in $(seq 1000); do [ -f \"$SIG/go\" ] && break; sleep 0.05; done";

/// Keeps the variables that turn git's login off, if any (A3 G1).
pub const LOGIN: &str =
    "env | grep -E '^GIT_CONFIG_(COUNT|KEY|VALUE)' | sort > \"$SIG/login\"\ntrue";

/// What [`LOGIN`] keeps in Auto.
pub const LOGIN_OFF: &str =
    "GIT_CONFIG_COUNT=1\nGIT_CONFIG_KEY_0=credential.helper\nGIT_CONFIG_VALUE_0=\n";

/// The folder of one test's install scripts.
pub struct Scripts {
    dir: PathBuf,
}

impl Scripts {
    pub fn new(base: &Path) -> Self {
        let dir = base.join("tools");
        std::fs::create_dir_all(dir.join("sig")).expect("tools");
        Self { dir }
    }

    /// Writes a bash script and returns the command that runs it: it logs its start, then runs `body` with `$SIG` the folder of its signals.
    pub fn script(&self, name: &str, body: &str) -> String {
        let text = format!(
            "SIG='{}'\necho {name} >> \"$SIG/../starts.log\"\ncat /proc/$$/winpid > \"$SIG/pid\"\necho {OUTPUT}\n{body}\n",
            posix(&self.dir.join("sig"))
        );
        std::fs::write(self.file(name), text).expect("a script");
        format!("bash {} --tag {CANARY}", posix(&self.file(name)))
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("inst-{name}.sh"))
    }

    pub fn sig(&self, name: &str) -> PathBuf {
        self.dir.join("sig").join(name)
    }

    /// The scripts started so far, in order.
    pub fn starts(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.join("starts.log")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// Waits for a signal and returns the script's process id.
    pub async fn reached(&self, name: &str) -> u32 {
        let end = Instant::now() + Duration::from_secs(60);
        while !self.sig(name).exists() {
            assert!(Instant::now() < end, "the install never reached {name}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let pid = std::fs::read_to_string(self.sig("pid")).expect("pid");
        pid.trim().parse().expect("a process id")
    }

    pub fn login(&self) -> String {
        std::fs::read_to_string(self.sig("login")).expect("login")
    }

    pub fn go(&self) {
        std::fs::write(self.sig("go"), "").expect("go");
    }

    /// Takes back the signals, for the next install.
    pub fn clear(&self) {
        for name in ["started", "go"] {
            let _ = std::fs::remove_file(self.sig(name));
        }
    }
}

/// A config with a copy list and an install.
pub fn installing(globs: &[&str], command: &str) -> String {
    let (globs, command) = (json!(globs), json!(command));
    format!("v = 1\ncopyIgnored = {globs}\ninstall = {command}\n")
}

/// The same config with Auto as the first mode of new chats (O8).
pub fn in_auto(config: &str) -> String {
    config.replacen("v = 1\n", "v = 1\ndefaultMode = \"auto\"\n", 1)
}

/// Whether a process with this id runs.
pub fn alive(pid: u32) -> bool {
    let filter = format!("PID eq {pid}");
    let out = std::process::Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &filter])
        .output()
        .expect("tasklist");
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

pub async fn gone(pid: u32) {
    let end = Instant::now() + Duration::from_secs(10);
    while alive(pid) {
        assert!(Instant::now() < end, "the install still runs");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The `install` records of a `log.jsonl`.
pub fn install_log(records: &[Value]) -> Vec<Value> {
    let found = records.iter().filter(|r| r["type"] == "install");
    found.cloned().collect()
}

/// N9, D3, D4, J9: no file svapna keeps names the command, and only a chat's log holds the output.
pub fn nothing_leaked(home: &Path) {
    for (path, bytes) in crate::support::all_files(home) {
        let text = String::from_utf8_lossy(&bytes);
        let name = path.file_name().expect("name").to_string_lossy();
        let config = name.ends_with(".config.toml") || name.ends_with(".config.state.json");
        assert!(config || !text.contains(CANARY), "{}", path.display());
        assert!(
            name == "log.jsonl" || !text.contains(OUTPUT),
            "{}",
            path.display()
        );
        let message = name == "messages.jsonl" || name == "tasks.jsonl";
        assert!(
            !message || !text.contains("\"install\""),
            "{}",
            path.display()
        );
    }
    let lines = crate::h::logged(CANARY);
    assert!(lines.is_empty(), "{lines:?}");
}
