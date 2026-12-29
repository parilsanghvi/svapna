//! The O2 library harness: the checkout RO with its ignored files, clones made with a given copy list, and the checks every clone passes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::Value;
use svapna_agent::workspace::{Prepared, WorkspaceEnv, prepare_clone};
use svapna_agent::{CancelToken, ProjectConfigView, workspace::PrepareRequest};
use svapna_protocol::{
    CopySkip, CopySkipReason, IgnoredCopyReport, ProjectConfig, ProjectConfigState, WorkspaceState,
};
use svapna_store::{ChatId, WorkspaceRecord};

pub use crate::h::*;

pub const ENV: &str = "API=SECRET-ENV-5b1e\n";
pub const ENV_2: &str = "DB=SECRET-ENV-77aa\n";
pub const NPMRC: &str = "//registry/:_authToken=SECRET-NPM-0c3d\n";
/// What every secret value of RO starts with.
pub const SECRET: &str = "SECRET-";

const IGNORE: &str = "node_modules/\n.cache/\n.env\n.npmrc\n.venv/\ngen-big/\ngen-many/\n*.pem\n*.log\nout/\n.ssh/\nignored-dir/\nt-*/\n";

static RO: OnceLock<Template> = OnceLock::new();

/// A lab whose checkout is RO.
pub struct W {
    pub lab: Lab,
}

/// One clone made.
pub struct Done {
    pub chat: ChatId,
    pub rec: WorkspaceRecord,
}

impl Done {
    pub fn clone(&self) -> PathBuf {
        clone_of(&self.rec)
    }

    pub fn ignored(&self) -> &IgnoredCopyReport {
        let report = self.rec.report.as_ref().expect("a copy report");
        report.ignored.as_ref().expect("an ignored section")
    }

    /// Each skip's path and reason, in report order.
    pub fn skips(&self) -> Vec<(&str, CopySkipReason)> {
        let skipped = &self.ignored().skipped;
        skipped
            .iter()
            .map(|s| (s.path.as_str(), s.reason))
            .collect()
    }

    pub fn items(&self) -> Vec<&str> {
        let items = self.rec.copied_items.as_deref().unwrap_or_default();
        items.iter().map(String::as_str).collect()
    }
}

/// The view of an `ok` config listing `globs`.
pub fn listing(globs: &[&str]) -> ProjectConfigView {
    let config = ProjectConfig {
        copy_ignored: globs.iter().map(|g| (*g).to_owned()).collect(),
        ..ProjectConfig::default()
    };
    ProjectConfigView {
        state: ProjectConfigState::Ok,
        exists: true,
        hash: Some("00".repeat(32)),
        acknowledged: Some(config.clone()),
        current: Some(config),
    }
}

fn build(lab: &Lab) {
    let r = &lab.repo;
    lab.hg(r, &["init", "-q"]);
    lab.hg(r, &["config", "core.autocrlf", "false"]);
    lab.put(".gitignore", IGNORE);
    lab.put("package.json", "{}\n");
    lab.put("package-lock.json", lines(80));
    lab.put("src/app.js", lines(20));
    lab.put("scripts/build.sh", "echo build\n");
    lab.hg(r, &["add", "-A"]);
    lab.hg(r, &["commit", "-q", "-m", "c1"]);
    put(&r.join(".git/info"), "exclude", "scripts/local.sh\n");
    lab.put(".env", ENV);
    lab.put("config/.env", ENV_2);
    lab.put(".npmrc", NPMRC);
    lab.put("key.pem", "SECRET-PEM-91aa\n");
    lab.put(".ssh/config", "Host SECRET-SSH-4d4d\n");
    lab.put("debug.log", "log\n");
    lab.put("scripts/local.sh", "echo local\n");
    lab.put("edit.swp", "swp\n");
    for i in 0..60 {
        let pkg = format!("node_modules/p{}/f{i}.js", i % 6);
        lab.put(&pkg, format!("module {i}\n").repeat(1 + i));
    }
    for i in 0..10 {
        lab.put(
            &format!("packages/a/node_modules/m{i}.js"),
            format!("{i}\n"),
        );
    }
    lab.put(".venv/pyvenv.cfg", "home = x\n");
    lab.put(".venv/bin/python", [0_u8, 159, 146, 150, 13, 10]);
    lab.put(".venv/lib/site.py", "\r\n# site\r\n");
    lab.put("ignored-dir/.env", "IN=SECRET-ENV-0001\n");
    lab.put("ignored-dir/x.txt", "x\n");
}

impl W {
    pub fn new(label: &str) -> Self {
        let template = RO.get_or_init(|| {
            let lab = Lab::new("o2-template");
            build(&lab);
            Template::capture(&lab.repo)
        });
        let lab = Lab::new(&format!("o2-{label}"));
        lab.write_template(template);
        Self { lab }
    }

    /// Writes `n` files of `size` bytes as `dir/NNNN`.
    pub fn fill(&self, dir: &str, n: usize, size: usize) {
        for i in 0..n {
            self.lab.put(&format!("{dir}/{i:05}"), vec![b'x'; size]);
        }
    }

    /// A new chat's clone made with `globs`, which must end `ready`.
    pub fn copy(&self, globs: &[&str]) -> Done {
        self.copy_in(&self.lab.env, globs)
    }

    pub fn copy_in(&self, env: &WorkspaceEnv, globs: &[&str]) -> Done {
        let done = self.attempt(env, &listing(globs));
        assert_eq!(done.rec.state, WorkspaceState::Ready, "{:?}", done.rec);
        self.check(&done);
        done
    }

    /// A new chat's clone made with a config view, however it ends.
    pub fn attempt(&self, env: &WorkspaceEnv, view: &ProjectConfigView) -> Done {
        let chat = self.lab.chat();
        self.attempt_for(env, &chat, 0, &|| view.clone())
    }

    pub fn attempt_for(
        &self,
        env: &WorkspaceEnv,
        chat: &ChatId,
        attempts: u32,
        read: &dyn Fn() -> ProjectConfigView,
    ) -> Done {
        let request = PrepareRequest {
            folder: &self.lab.repo,
            attempts,
            cancel: &CancelToken::new(),
            config: Some(read),
            install: None,
        };
        let store = &self.lab.store;
        let Prepared::Done(rec) = prepare_clone(env, store, chat, &request, &mut |_| {}) else {
            panic!("prepare was cancelled");
        };
        assert_eq!(*rec, self.lab.record(chat), "the stored record");
        Done {
            chat: chat.clone(),
            rec: *rec,
        }
    }

    /// N3, N4, L2: each copied item is whole but for its listed skips, nothing else ignored is in the clone, the counts are right, no commit holds a copied file and no staging folder is left.
    pub fn check(&self, done: &Done) {
        let clone = done.clone();
        let mut want = BTreeMap::new();
        let skipped: BTreeSet<&str> = done.skips().iter().map(|s| s.0).collect();
        let listed_all = done.ignored().more == 0;
        for item in done.items() {
            assert_eq!(
                item,
                item.trim_matches('/').replace('\\', "/"),
                "not normalised"
            );
            for (path, size) in sizes(&self.lab.repo, item) {
                let mut above = path.match_indices('/').map(|(i, _)| &path[..i]);
                if !skipped.contains(path.as_str()) && !above.any(|dir| skipped.contains(dir)) {
                    want.insert(path, size);
                }
            }
        }
        let tracked = self.lab.tree(&clone, "HEAD");
        let mut got = sizes(&clone, "");
        got.retain(|path, _| !tracked.contains_key(path));
        if listed_all {
            assert_eq!(got, want, "the ignored files in the clone");
        }
        let report = done.ignored();
        assert_eq!(report.copied, got.len() as u64, "copied");
        assert_eq!(report.bytes, got.values().sum::<u64>(), "bytes");
        assert_eq!(done.rec.copied_items.is_some(), report.copied > 0);
        assert_eq!(
            self.lab.hg(&clone, &["status", "--porcelain", "-uall"]),
            "",
            "a copied file is not ignored in the clone"
        );
        self.no_staging();
    }

    /// The clone root holds no staging folder.
    pub fn no_staging(&self) {
        for name in self.clones() {
            assert!(!name.contains('.'), "{name} is left");
        }
    }

    /// The names in the clone root.
    pub fn clones(&self) -> Vec<String> {
        let entries = std::fs::read_dir(&self.lab.svwt).expect("svwt");
        let names = entries.map(|e| e.expect("entry").file_name());
        names.map(|n| n.to_string_lossy().into_owned()).collect()
    }

    /// `workspace.json` as JSON.
    pub fn file(&self, chat: &ChatId) -> Value {
        serde_json::from_slice(&read(&self.record_file(chat))).expect("json")
    }

    pub fn record_file(&self, chat: &ChatId) -> PathBuf {
        let chats = self.lab.home.join("chats");
        chats.join(chat.as_str()).join("workspace.json")
    }

    /// No object of the clone's repo holds one of RO's secret values.
    pub fn no_secret_object(&self, clone: &Path) {
        let args = ["cat-file", "--batch-all-objects", "--batch", "--unordered"];
        let out = self.lab.hg_out(clone, &args);
        assert!(out.status.success());
        assert_ne!(out.stdout.len(), 0);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(!text.contains(SECRET), "a secret is in the clone's objects");
    }
}

/// Every file at or below `dir/rel` with its size, links and `.git` folders left out.
pub fn sizes(dir: &Path, rel: &str) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    let mut stack = vec![rel.to_owned()];
    while let Some(rel) = stack.pop() {
        let meta = std::fs::symlink_metadata(dir.join(&rel)).expect("an entry");
        if meta.is_dir() {
            for e in std::fs::read_dir(dir.join(&rel)).expect("a folder") {
                let name = e.expect("entry").file_name().to_string_lossy().into_owned();
                if !name.eq_ignore_ascii_case(".git") {
                    stack.push(if rel.is_empty() {
                        name
                    } else {
                        format!("{rel}/{name}")
                    });
                }
            }
        } else if !meta.file_type().is_symlink() {
            out.insert(rel, meta.len());
        }
    }
    out
}

/// The reports' skip for an item left out whole, its size fields dropped.
pub fn bare(skip: &CopySkip) -> (&str, CopySkipReason) {
    (&skip.path, skip.reason)
}

/// The spy's calls of one git subcommand, each as its arguments joined.
pub fn calls(spy: &Spy, sub: &str) -> Vec<String> {
    let of = spy.calls().into_iter().filter(|c| c["sub"] == sub);
    of.map(|c| {
        let args = c["args"].as_array().expect("args");
        let args: Vec<&str> = args.iter().filter_map(Value::as_str).collect();
        args.join(" ")
    })
    .collect()
}
