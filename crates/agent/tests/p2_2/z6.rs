//! Helpers the perf PR 2C cases share (T-PERF-80 on): a committed checkout, COPYOUT and WALK digests, a prepare with a given cancel token.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::{self, CommitResult, Prepared};
use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, WorkspaceRecord};

use crate::gold;
use crate::h::{Lab, clone_of};

/// `git init` in the checkout with `files` committed as `base`.
pub fn base_repo(lab: &Lab, files: &[(&str, &[u8])]) {
    lab.hg(&lab.repo, &["init", "-q"]);
    for (rel, bytes) in files {
        lab.put(rel, bytes);
    }
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "base"]);
}

/// One prepare of `chat` on the lab's checkout with `cancel`.
pub fn prepare_with(lab: &Lab, chat: &ChatId, cancel: &CancelToken) -> Prepared {
    workspace::prepare(
        &lab.env,
        &lab.store,
        chat,
        &lab.repo,
        0,
        cancel,
        &mut |_| {},
    )
}

/// A prepare that must finish, with its record.
pub fn prepare_done(lab: &Lab, chat: &ChatId) -> WorkspaceRecord {
    match prepare_with(lab, chat, &CancelToken::new()) {
        Prepared::Done(r) => *r,
        Prepared::Cancelled => panic!("prepare was cancelled"),
    }
}

/// Text with the lab's folders replaced, so digests don't hold this machine's paths.
pub fn norm(lab: &Lab, text: &str) -> String {
    let base = lab.base().display().to_string();
    text.replace(&base, "<LAB>")
        .replace(&base.replace('\\', "/"), "<LAB>")
}

/// The temp files a copy left in the clone's `.git`.
pub fn temps(clone: &Path) -> Vec<String> {
    std::fs::read_dir(clone.join(".git"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("svapna-copy-"))
        .collect()
}

/// COPYOUT: state, report (skips sorted), the clone's tree with hashes, its status and baseline tree, and the temps in its `.git`.
pub fn copyout(lab: &Lab, rec: &WorkspaceRecord) -> Value {
    let report = rec.report.as_ref().map(|r| {
        let mut v = serde_json::to_value(r).expect("report");
        if let Some(skipped) = v["skipped"].as_array_mut() {
            skipped.sort_by_key(|s| s["path"].as_str().unwrap_or_default().to_owned());
        }
        v
    });
    let clone = rec
        .path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.exists());
    let (tree, status, ls, temps) =
        clone
            .as_ref()
            .map_or((Value::Null, Value::Null, Value::Null, Value::Null), |c| {
                (
                    json!(gold::tree(c)),
                    json!(lab.hg(c, &["status", "--porcelain", "-uall"])),
                    json!(lab.hg(c, &["ls-tree", "-r", "HEAD"])),
                    json!(temps(c)),
                )
            });
    json!({
        "state": format!("{:?}", rec.state),
        "message": rec.message.as_deref().map(|m| norm(lab, m)),
        "report": report,
        "tree": tree,
        "status": status,
        "lsTree": ls,
        "temps": temps,
    })
}

/// A ready clone's root.
pub fn ready_clone(rec: &WorkspaceRecord) -> PathBuf {
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    clone_of(rec)
}

/// WALK: what `commit_task` (which walks the clone) reports, the task commit's tree and the clone's status with ignored entries.
pub fn walkout(lab: &Lab, clone: &Path, result: &CommitResult) -> Value {
    let mut v = serde_json::to_value(result).expect("commit result");
    if let Some(o) = v.as_object_mut() {
        o.remove("commit");
        o.remove("patchId");
        o.remove("identityFallbacks");
    }
    let (tree, files) = result
        .commit
        .as_deref()
        .map_or((Value::Null, Value::Null), |c| {
            (
                json!(lab.hg(clone, &["rev-parse", &format!("{c}^{{tree}}")])),
                json!(lab.hg(clone, &["ls-tree", "-r", "--name-only", c])),
            )
        });
    json!({
        "result": v,
        "tree": tree,
        "files": files,
        "status": lab.hg(clone, &["status", "--porcelain", "-uall", "--ignored"]),
    })
}

/// The clone of `base` with `put` applied, then one task commit against the baseline; the digest of what the walk found.
pub fn walk_row(label: &str, base: &[(&str, &[u8])], put: &dyn Fn(&Lab, &Path)) -> (Lab, Value) {
    let lab = Lab::new(label);
    base_repo(&lab, base);
    let (chat, rec, clone) = lab.ready();
    put(&lab, &clone);
    let start = rec.baseline_commit.clone();
    let result = lab
        .commit(&chat, start.as_deref(), "walk row")
        .unwrap_or_else(|e| panic!("{label}: {e:?}"));
    let digest = walkout(&lab, &clone, &result);
    (lab, digest)
}

/// Turns on per-folder case sensitivity and checks it took: `a` and `A` are then two files.
pub fn case_sensitive(dir: &Path) -> bool {
    let set = std::process::Command::new(r"C:\Windows\System32sutil.exe")
        .args(["file", "setCaseSensitiveInfo"])
        .arg(dir)
        .arg("enable")
        .output()
        .is_ok_and(|o| o.status.success());
    let (lower, upper) = (dir.join("cs-probe"), dir.join("CS-PROBE"));
    let two = set
        && std::fs::write(&lower, b"l").is_ok()
        && std::fs::write(&upper, b"u").is_ok()
        && std::fs::read(&lower).is_ok_and(|b| b == b"l");
    let _ = std::fs::remove_file(&lower);
    let _ = std::fs::remove_file(&upper);
    two
}
