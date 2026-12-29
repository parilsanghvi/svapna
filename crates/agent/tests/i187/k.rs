//! The I187 kit: a P2.2 lab holding fixture repos, the workspace flows on any of them, and the spy git's calls read back.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, WorkspaceEnv};
use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, WorkspaceRecord};

use crate::fx::{Built, DRIVER_PLANTS, Fx, Plant};
use crate::h::{Lab, Spy};

pub const T1: &str = "0193a1b2-0000-7000-8000-0000000187a1";

/// The checkout guard's `-c` values, in order.
pub const GUARD_C: [&str; 13] = [
    "core.fsmonitor=false",
    "core.pager=cat",
    "core.hooksPath=NUL",
    "submodule.recurse=false",
    "diff.submodule=short",
    "core.alternateRefsCommand=",
    "protocol.allow=never",
    "protocol.ext.allow=never",
    "protocol.file.allow=never",
    "protocol.ssh.allow=never",
    "protocol.git.allow=never",
    "protocol.http.allow=never",
    "protocol.https.allow=never",
];

/// The runner's own base values that a config read may still carry (H5).
pub const BASE_C: [&str; 6] = [
    "core.fsmonitor=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "core.symlinks=false",
    "core.logAllRefUpdates=false",
    "core.commitGraph=false",
];

/// Subcommands that read work-tree content through attributes (H10).
pub const CONTENT: [&str; 7] = [
    "status",
    "hash-object",
    "apply",
    "add",
    "diff",
    "checkout",
    "stash",
];

/// The drivers of the flow repo, each with the extension its hidden attributes name.
pub const HIDDEN: [(&str, &str); 7] = [
    ("hostile", "hc"),
    ("proc", "pc"),
    ("req", "rq"),
    ("MixedCase", "mc"),
    ("a.b", "ab"),
    ("a=b", "eq"),
    ("sm", "sm"),
];

/// The config plants a checkout can hold and still be prepared.
pub const FLOW_PLANTS: [Plant; 9] = [
    Plant::Textconv,
    Plant::Pager,
    Plant::Fsmonitor,
    Plant::AltRefs,
    Plant::AltOnly,
    Plant::Signature,
    Plant::ExtDiff,
    Plant::PackHook,
    Plant::Hooks,
];

pub struct Kit {
    pub lab: Lab,
    pub fx: Fx,
}

impl Kit {
    pub fn new(label: &str) -> Self {
        let lab = Lab::new(&format!("i187-{label}"));
        let fx = Fx::new(lab.base(), label, &crate::h::git_exe());
        Self { lab, fx }
    }

    /// A repo with every plant a checkout can hold and still be prepared, its filter drivers hidden from the `filters` check, and changes under them.
    pub fn flow(&self, name: &str) -> Built {
        let mut b = self.fx.clean(name);
        self.identity(&b.path);
        crate::fx::write(&b.path.join("x/keep.hc"), "kept\n");
        self.fx.hidden_drivers(&b.path, &HIDDEN);
        self.fx.plant(&mut b, name, &FLOW_PLANTS);
        self.fx.plant_drivers(&b.path, &DRIVER_PLANTS);
        Fx::modify_filtered(&b.path, &FLOW_PLANTS);
        self.fx.clear();
        b
    }

    /// A clean repo with `n` filter drivers, two of them named by hidden attributes on changed files.
    pub fn drivers(&self, name: &str, n: usize) -> Built {
        let b = self.fx.clean(name);
        self.identity(&b.path);
        let last = format!("d{}", n - 1);
        self.fx
            .hidden_drivers(&b.path, &[("d0", "d0"), (last.as_str(), "dl")]);
        self.fx.many_drivers(&b.path, n);
        self.fx.clear();
        b
    }

    pub fn identity(&self, r: &Path) {
        self.fx.hg(r, &["config", "user.name", "Paril Test"]);
        self.fx
            .hg(r, &["config", "user.email", "paril@example.test"]);
    }

    /// A spy whose real git reads no system config and the lab's empty global config.
    pub fn spy(&self, extra: &Value) -> Spy {
        let spy = self.lab.spy(&json!({
            "env": {
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": self.fx.global.display().to_string(),
            }
        }));
        spy.set(extra);
        spy
    }

    pub fn env(&self, spy: Option<&Spy>) -> WorkspaceEnv {
        spy.map_or_else(
            || self.lab.env.clone(),
            |s| self.lab.env_with_git(Some(s.exe.clone())),
        )
    }

    pub fn prepare(&self, env: &WorkspaceEnv, repo: &Path) -> (ChatId, WorkspaceRecord) {
        let chat = self.lab.chat_on(repo);
        let rec = match workspace::prepare(
            env,
            &self.lab.store,
            &chat,
            repo,
            0,
            &svapna_agent::CancelToken::new(),
            &mut |_| {},
        ) {
            workspace::Prepared::Done(r) => *r,
            workspace::Prepared::Cancelled => panic!("prepare was cancelled"),
        };
        (chat, rec)
    }

    /// Commits a new file, and a change to a filtered file where there is one, in the clone as task `T1`, and records it as P2.5 does.
    pub fn task(&self, env: &WorkspaceEnv, chat: &ChatId, rec: &WorkspaceRecord) -> Option<String> {
        let clone = PathBuf::from(rec.path.clone().expect("clone path"));
        crate::fx::write(&clone.join("added/new.txt"), "from the task\n");
        if clone.join("x/keep.hc").exists() {
            crate::fx::append(&clone.join("x/keep.hc"), "from the task\n");
        }
        let r = workspace::commit_task(env, &self.lab.store, chat, None, T1, "task", None)
            .expect("task commit");
        for record in [
            json!({ "type": "task", "taskId": T1 }),
            json!({ "type": "finished", "taskId": T1, "closedAs": "done", "by": "user", "commit": r.commit }),
        ] {
            self.lab
                .store
                .append_task(chat, record.as_object().expect("object"))
                .expect("append task");
        }
        r.commit
    }

    pub fn bring(&self, env: &WorkspaceEnv, chat: &ChatId) -> BringOutcome {
        workspace::bring_back(env, &self.lab.store, chat, BringTrigger::Click).expect("bring back")
    }

    /// Every flow on `repo` that its state allows; a description of where each stopped.
    pub fn every_flow(&self, env: &WorkspaceEnv, repo: &Path) -> Vec<String> {
        let mut seen = Vec::new();
        let (chat, rec) = self.prepare(env, repo);
        seen.push(format!("prepare: {:?} {:?}", rec.state, rec.reason));
        if rec.state != WorkspaceState::Ready {
            return seen;
        }
        let commit = self.task(env, &chat, &rec);
        seen.push(format!("task: {commit:?}"));
        seen.push(format!("bring: {:?}", self.bring(env, &chat)));
        seen.push(format!(
            "unbrought: {:?}",
            workspace::check_unbrought(env, &self.lab.store, &chat)
        ));
        seen.push(format!(
            "repair: {:?}",
            workspace::repair_bring_back(env, &self.lab.store, &chat)
        ));
        seen
    }
}

/// One spy record, read back.
pub struct Call {
    pub args: Vec<String>,
    pub sub: String,
    pub env: Value,
}

impl Call {
    pub fn all(spy: &Spy) -> Vec<Self> {
        spy.calls()
            .into_iter()
            .map(|c| Self {
                args: c["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| x.as_str().unwrap_or("").to_owned())
                    .collect(),
                sub: c["sub"].as_str().unwrap_or("").to_owned(),
                env: c["env"].clone(),
            })
            .collect()
    }

    pub fn env(&self, name: &str) -> Option<&str> {
        self.env[name].as_str()
    }

    /// The folder after `-C`: set for the checkout modes only.
    pub fn checkout(&self) -> Option<&str> {
        self.args
            .windows(2)
            .find(|w| w[0] == "-C")
            .map(|w| w[1].as_str())
    }

    pub fn c_values(&self) -> Vec<&str> {
        self.args
            .windows(2)
            .filter(|w| w[0] == "-c")
            .map(|w| w[1].as_str())
            .collect()
    }

    /// The names the call's `GIT_CONFIG_*` blanks cover.
    pub fn blanked(&self) -> BTreeSet<String> {
        let n: usize = self
            .env("GIT_CONFIG_COUNT")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        (0..n)
            .filter_map(|i| self.env(&format!("GIT_CONFIG_KEY_{i}")))
            .filter_map(|k| k.strip_prefix("filter."))
            .filter_map(|k| k.rsplit_once('.').map(|(name, _)| name.to_owned()))
            .collect()
    }

    pub fn line(&self) -> String {
        format!("{} {:?}", self.sub, self.args)
    }
}
