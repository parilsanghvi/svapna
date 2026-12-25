//! The P2.8 harness: checkout R of p2.8-bring-back-tests.md, a chat with a ready clone, tasks committed and recorded as P2.5 writes them, and the bring-back checks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Held, WorkspaceEnv};
use svapna_protocol::BringBackHeldReason;
use svapna_store::ChatId;

pub use crate::h::{
    Lab, Row, Template, junction, put, read, same_snap, skip, snap, symlink_dir, symlink_file,
};

pub const T1: &str = "0193a1b2-0000-7000-8000-000000000001";
pub const T2: &str = "0193a1b2-0000-7000-8000-000000000002";
pub const T3: &str = "0193a1b2-0000-7000-8000-000000000003";

/// `a1` .. `a10`, LF.
pub fn numbered(p: &str, n: usize) -> String {
    (1..=n).map(|i| format!("{p}{i}\n")).collect()
}

/// R's binary file: NUL, lone CR and CRLF bytes.
pub fn logo() -> Vec<u8> {
    let mut b: Vec<u8> = (0..4096_u32)
        .map(|i| u8::try_from((i * 7919 + 13) % 256).unwrap_or(0))
        .collect();
    b.extend_from_slice(b"\0\r\r\n\0");
    b
}

pub struct W {
    pub lab: Lab,
    pub chat: ChatId,
    pub clone: PathBuf,
    pub out: PathBuf,
}

/// R built once per test binary for `world`, then written into each lab's checkout.
static R_TEMPLATE: OnceLock<Template> = OnceLock::new();

/// R: `c1` on `main`, clean, with the lab's checkout config; `setup` runs after `git init` and before the files are written and committed.
pub fn world_with(label: &str, setup: impl FnOnce(&Lab)) -> W {
    let lab = Lab::new(&format!("p28-{label}"));
    build_r(&lab, setup);
    ready_world(lab)
}

fn build_r(lab: &Lab, setup: impl FnOnce(&Lab)) {
    let r = lab.repo.clone();
    lab.hg(&r, &["init", "-q"]);
    for (k, v) in [
        ("core.autocrlf", "false"),
        ("core.symlinks", "false"),
        ("user.name", "Paril Test"),
        ("user.email", "paril@example.test"),
    ] {
        lab.hg(&r, &["config", k, v]);
    }
    setup(lab);
    if !r.join("src").join("a.txt").exists() {
        lab.put("src/a.txt", numbered("a", 10));
    }
    lab.put("src/b.txt", numbered("b", 10));
    lab.put("src/c.txt", numbered("c", 5));
    lab.put("sub/d.txt", "d\n");
    lab.put("img/logo.png", logo());
    lab.put("README.md", "# readme\n");
    lab.put(".gitignore", "build/\n*.log\n");
    lab.hg(&r, &["add", "-A"]);
    lab.hg(&r, &["commit", "-q", "-m", "c1"]);
}

fn ready_world(lab: Lab) -> W {
    let out = lab.base().join("outside");
    std::fs::create_dir_all(out.join("sub")).expect("outside");
    std::fs::write(out.join("victim.txt"), "victim\n").expect("victim");
    std::fs::write(out.join("sub").join("d.txt"), "d\n").expect("outside d");
    let (chat, _, clone) = lab.ready();
    W {
        lab,
        chat,
        clone,
        out,
    }
}

/// R with no setup, written from the template.
pub fn world(label: &str) -> W {
    let template = R_TEMPLATE.get_or_init(|| {
        let lab = Lab::new("p28-template");
        build_r(&lab, |_| {});
        Template::capture(&lab.repo)
    });
    let lab = Lab::new(&format!("p28-{label}"));
    lab.write_template(template);
    ready_world(lab)
}

/// A new chat on the folder as it is now, in place of the old one.
pub fn again(mut w: W) -> W {
    let (chat, _, clone) = w.lab.ready();
    (w.chat, w.clone) = (chat, clone);
    w
}

impl W {
    pub fn co(&self, rel: &str) -> PathBuf {
        self.lab.repo.join(rel)
    }

    /// Commits the clone's changes as task `id` and records it as P2.5 does; answers the commit.
    pub fn task(&self, id: &str, closed_as: &str, edit: impl FnOnce(&Path)) -> Option<String> {
        edit(&self.clone);
        let r = workspace::commit_task(
            &self.lab.env,
            &self.lab.store,
            &self.chat,
            None,
            id,
            "task",
            None,
        )
        .expect("task commit");
        self.finished(id, closed_as, r.commit.as_deref());
        r.commit
    }

    pub fn finished(&self, id: &str, closed_as: &str, commit: Option<&str>) {
        self.append(&json!({ "type": "task", "taskId": id }));
        self.append(&json!({
            "type": "finished", "taskId": id, "closedAs": closed_as, "by": "user", "commit": commit,
        }));
    }

    pub fn append(&self, record: &Value) {
        self.lab
            .store
            .append_task(&self.chat, record.as_object().expect("object"))
            .expect("append task");
    }

    pub fn bring(&self, t: BringTrigger<'_>) -> BringOutcome {
        self.bring_with(&self.lab.env, t)
    }

    pub fn bring_with(&self, env: &WorkspaceEnv, t: BringTrigger<'_>) -> BringOutcome {
        workspace::bring_back(env, &self.lab.store, &self.chat, t).expect("bring back")
    }

    pub fn tasks(&self) -> Vec<Map<String, Value>> {
        self.lab.store.read_tasks(&self.chat).expect("tasks")
    }

    pub fn recs(&self, kind: &str) -> Vec<Map<String, Value>> {
        self.tasks()
            .into_iter()
            .filter(|r| r.get("type").and_then(Value::as_str) == Some(kind))
            .collect()
    }

    /// The blob of `rel` at `rev` in the clone.
    pub fn blob(&self, rev: &str, rel: &str) -> String {
        self.lab
            .hg(&self.clone, &["rev-parse", &format!("{rev}:{rel}")])
    }

    /// FORM: the bytes git writes for the clone's `rev:rel` at `rel` with the checkout's line-ending config (read in the clone, so the checkout's objects stay untouched).
    pub fn form(&self, rev: &str, rel: &str) -> Vec<u8> {
        let mut args: Vec<String> = Vec::new();
        for key in ["core.autocrlf", "core.eol"] {
            let v = self.lab.hg_out(&self.lab.repo, &["config", "--get", key]);
            let v = String::from_utf8_lossy(&v.stdout).trim().to_owned();
            if !v.is_empty() {
                args.extend(["-c".to_owned(), format!("{key}={v}")]);
            }
        }
        args.extend([
            "cat-file".to_owned(),
            "--filters".to_owned(),
            format!("--path={rel}"),
            format!("{rev}:{rel}"),
        ]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.lab.hg_out(&self.clone, &refs);
        assert!(out.status.success(), "cat-file --filters {rel}");
        out.stdout
    }

    /// `git status --porcelain` in the checkout, sorted lines.
    pub fn status(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .lab
            .hg_raw(&self.lab.repo, &["status", "--porcelain", "-uall"])
            .lines()
            .map(str::to_owned)
            .collect();
        v.sort();
        v
    }

    pub fn git_snap(&self) -> BTreeMap<String, Row> {
        snap(&self.lab.repo.join(".git"))
    }

    pub fn work_snap(&self) -> BTreeMap<String, Vec<u8>> {
        files_but_git(&self.lab.repo)
    }

    pub fn out_snap(&self) -> BTreeMap<String, Vec<u8>> {
        files_but_git(&self.out)
    }
}

/// Every file under `dir` but `.git`, by `/`-separated path.
pub fn files_but_git(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if e.file_name() == ".git" {
            continue;
        }
        let Ok(m) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        let rel = p.strip_prefix(root).map_or_else(
            |_| String::new(),
            |r| r.to_string_lossy().replace('\\', "/"),
        );
        if m.is_dir() {
            walk(root, &p, out);
        } else {
            out.insert(rel, std::fs::read(&p).unwrap_or_default());
        }
    }
}

pub fn held(o: BringOutcome) -> Held {
    match o {
        BringOutcome::Held(h) => h,
        other => panic!("expected held, got {other:?}"),
    }
}

/// BROUGHT: the outcome, the records, each path's bytes against FORM of the newest commit, and the status in the checkout.
pub fn brought(
    w: &W,
    o: &BringOutcome,
    ids: &[&str],
    paths: &[&str],
    branch: Option<&str>,
    tip: &str,
) {
    match o {
        BringOutcome::Brought {
            task_ids,
            paths: p,
            branch: b,
            ..
        } => {
            assert_eq!(task_ids, &ids.to_vec(), "taskIds");
            assert_eq!(p, &paths.to_vec(), "paths");
            assert_eq!(b.as_deref(), branch, "branch");
        }
        other => panic!("expected brought, got {other:?}"),
    }
    let started = w.recs("bringBackStarted");
    let last_started = started.last().expect("a bringBackStarted record");
    assert_eq!(last_started["taskIds"], json!(ids));
    let rec = w.recs("broughtBack").pop().expect("a broughtBack record");
    assert_eq!(rec["taskIds"], json!(ids));
    assert_eq!(rec["paths"], json!(paths));
    for p in paths {
        let file = w.co(p);
        let in_tip = w
            .lab
            .hg_out(&w.clone, &["cat-file", "-e", &format!("{tip}:{p}")])
            .status
            .success();
        if in_tip {
            assert_eq!(rec["hashes"][*p], json!(w.blob(tip, p)), "hash of {p}");
            assert_eq!(
                read(&file),
                w.form(tip, p),
                "{p} holds FORM of its postimage"
            );
        } else {
            assert!(rec["hashes"][*p].is_null(), "deleted {p} has no hash");
            assert!(std::fs::symlink_metadata(&file).is_err(), "{p} is gone");
        }
    }
}

pub fn reason(h: &Held) -> BringBackHeldReason {
    h.reason
}
