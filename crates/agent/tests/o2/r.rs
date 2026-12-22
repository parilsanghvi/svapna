//! The install rig: scripts run from the lab, the services an install takes, its records, and a watcher that acts once a script reaches a point.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use svapna_agent::shell::{AgentJob, Shell};
use svapna_agent::workspace::{
    InstallServices, PrepareRequest, Prepared, WorkspaceEnv, prepare_clone,
};
use svapna_agent::{CancelToken, ProjectConfigView};
use svapna_protocol::{ChatMode, InstallOutcome, InstallResult, Secret, WorkspaceState};
use svapna_store::{ChatId, WorkspaceRecord};

use crate::w::*;

/// In every install command, and never in anything svapna writes (N9, D4).
pub const CANARY: &str = "CMD-CANARY-4e7b";

/// `p` as Git Bash spells it.
pub fn posix(p: &Path) -> String {
    let s = p.display().to_string().replace('\\', "/");
    let (drive, rest) = s.split_once(':').expect("a drive path");
    format!("/{}{rest}", drive.to_lowercase())
}

/// The view of an `ok` config with a copy list and an install.
pub fn installing(globs: &[&str], command: &str) -> ProjectConfigView {
    let mut view = listing(globs);
    for config in [&mut view.current, &mut view.acknowledged] {
        command.clone_into(&mut config.as_mut().expect("a config").install);
    }
    view
}

impl W {
    /// Writes a bash script outside the checkout and returns the command that runs it: it logs its start, then runs `body` with `$SIG` the folder of its signals.
    pub fn script(&self, name: &str, body: &str) -> String {
        let dir = self.lab.base().join("tools");
        std::fs::create_dir_all(self.sig()).expect("sig");
        let text = format!(
            "SIG='{}'\necho {name} >> \"$SIG/../installs.log\"\ncat /proc/$$/winpid > \"$SIG/pid\"\n{body}\n",
            posix(&self.sig())
        );
        let file = put(&dir, &format!("inst-{name}.sh"), text);
        format!("bash '{}' --tag {CANARY}", posix(&file))
    }

    pub fn sig(&self) -> PathBuf {
        self.lab.base().join("sig")
    }

    /// The installs started so far.
    pub fn starts(&self) -> Vec<String> {
        let log = self.lab.base().join("installs.log");
        let text = std::fs::read_to_string(log).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// The Windows id of the last script's shell.
    pub fn pid(&self) -> u32 {
        let text = std::fs::read_to_string(self.sig().join("pid")).expect("pid");
        text.trim().parse().expect("a process id")
    }

    /// The chat's `install` records in `log.jsonl`.
    pub fn install_log(&self, chat: &ChatId) -> Vec<Value> {
        let path = self.lab.home.join("chats").join(chat.as_str());
        let text = std::fs::read_to_string(path.join("log.jsonl")).unwrap_or_default();
        let records = text.lines().map(|l| serde_json::from_str(l).expect("json"));
        records.filter(|r: &Value| r["type"] == "install").collect()
    }

    /// N9, D3: no stored file of any chat names the command, and no message or task record exists.
    pub fn no_command_stored(&self) {
        for (path, bytes) in files(&self.lab.home) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains(CANARY), "the command is in {path}");
            for name in ["messages.jsonl", "tasks.jsonl"] {
                let written = path.ends_with(name) && text.contains("install");
                assert!(!written, "{path}: {text}");
            }
        }
    }
}

/// What the daemon gives an install, each changeable by a test.
pub struct Rig {
    pub shell: Arc<Shell>,
    pub job: AgentJob,
    pub keys: Option<Vec<Secret>>,
    pub mode: Cell<ChatMode>,
    pub stop: Arc<CancelToken>,
    pub cancel: Arc<CancelToken>,
    pub quit: Arc<AtomicBool>,
    /// The services asked for, in order.
    pub asked: RefCell<Vec<&'static str>>,
    /// The records seen while preparing.
    pub seen: RefCell<Vec<WorkspaceRecord>>,
}

impl Rig {
    pub fn new() -> Self {
        Self {
            shell: Arc::new(Shell::detect()),
            job: AgentJob::new().expect("job"),
            keys: Some(Vec::new()),
            mode: Cell::new(ChatMode::Ask),
            stop: Arc::default(),
            cancel: Arc::default(),
            quit: Arc::default(),
            asked: RefCell::default(),
            seen: RefCell::default(),
        }
    }

    /// A new chat's clone, made and installed into.
    pub fn run(&self, w: &W, view: &ProjectConfigView) -> Done {
        self.run_in(w, &w.lab.env, view)
    }

    pub fn run_in(&self, w: &W, env: &WorkspaceEnv, view: &ProjectConfigView) -> Done {
        let chat = w.lab.chat();
        match self.prepare(w, env, &chat, 0, view) {
            Prepared::Done(rec) => Done { chat, rec: *rec },
            Prepared::Cancelled => panic!("prepare was cancelled"),
        }
    }

    pub fn prepare(
        &self,
        w: &W,
        env: &WorkspaceEnv,
        chat: &ChatId,
        attempts: u32,
        view: &ProjectConfigView,
    ) -> Prepared {
        let shell = || {
            self.asked.borrow_mut().push("shell");
            Arc::clone(&self.shell)
        };
        let held_keys = || {
            self.asked.borrow_mut().push("keys");
            self.keys.clone()
        };
        let mode = || {
            self.asked.borrow_mut().push("mode");
            self.mode.get()
        };
        let quit = Arc::clone(&self.quit);
        let quitting = move || quit.load(Ordering::SeqCst);
        let read = || {
            self.asked.borrow_mut().push("config");
            view.clone()
        };
        let request = PrepareRequest {
            folder: &w.lab.repo,
            attempts,
            cancel: &self.cancel,
            config: Some(&read),
            install: Some(InstallServices {
                shell: &shell,
                held_keys: &held_keys,
                agent_job: &self.job,
                mode: &mode,
                stop: &self.stop,
                quitting: &quitting,
            }),
        };
        let mut on_path = |record: &WorkspaceRecord| {
            assert_eq!(*record, w.lab.record(chat), "the stored record");
            self.seen.borrow_mut().push(record.clone());
        };
        prepare_clone(env, &w.lab.store, chat, &request, &mut on_path)
    }

    /// Whether no live process with this id is in this rig's job; Windows may have given the id to a process outside it.
    pub fn gone(&self, pid: u32) -> bool {
        !matches!(self.job.contains_live(pid), Ok(true))
    }

    /// Whether no live process has this id at all, for one started in another rig's job.
    pub fn exited(&self, pid: u32) -> bool {
        self.job.contains_live(pid).is_err()
    }
}

impl Done {
    pub fn install(&self) -> &InstallResult {
        self.rec.install.as_ref().expect("an install result")
    }

    #[track_caller]
    pub fn ended(&self, state: WorkspaceState, outcome: InstallOutcome) -> &InstallResult {
        assert_eq!(self.rec.state, state, "{:?}", self.rec);
        assert_eq!(self.install().outcome, outcome, "{:?}", self.install());
        assert!(self.rec.stage.is_none() && self.rec.config_hash.is_none());
        self.install()
    }

    /// The changed or put-back paths as `path status`.
    pub fn listed(changes: &[svapna_protocol::GateChange]) -> Vec<String> {
        let shown = changes.iter().map(|c| {
            let status = serde_json::to_value(c.status).expect("json");
            format!("{} {}", c.path, status.as_str().expect("a status"))
        });
        shown.collect()
    }
}

/// Waits for a file.
pub fn wait_for(path: &Path) {
    let end = Instant::now() + Duration::from_secs(60);
    while !path.exists() {
        assert!(Instant::now() < end, "never made: {}", path.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// C2, C3: the branch and HEAD are at `at`, the clone's own index equals it, and only ignored files are extra.
pub fn settled_at(w: &W, clone: &Path, chat: &ChatId, at: &str) {
    let hg = |args: &[&str]| w.lab.hg(clone, args);
    let branch = format!("refs/heads/svapna/{}", chat.short());
    assert_eq!(hg(&["symbolic-ref", "HEAD"]), branch);
    assert_eq!(hg(&["rev-parse", "HEAD"]), at);
    assert_eq!(hg(&["diff", "--cached", "--name-only", "HEAD"]), "");
    assert_eq!(hg(&["status", "--porcelain", "-uall"]), "");
}

/// The lock files C6 names, as they are now.
pub fn locks(clone: &Path) -> Vec<String> {
    let names = snap(&clone.join(".git")).into_keys();
    names
        .filter(|n| n.to_lowercase().ends_with(".lock"))
        .collect()
}
