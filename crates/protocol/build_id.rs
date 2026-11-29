//! The one shared build-script helper that computes `buildId` (P1.1 K2, K32,
//! K33). Every svapna binary's `build.rs` includes this file with
//! `#[path = ".../crates/protocol/build_id.rs"] mod build_id;` and calls
//! [`emit`], so the app and the daemon built from the same tree always agree.
//! It is not part of the protocol crate's own build.
//!
//! `buildId` is the full git commit hash of the source tree, plus `-dirty`
//! when the tree has uncommitted changes (including untracked files that git
//! does not ignore). With no git, or no repository, it is `unknown` and the
//! build does not fail. The binary reads it with `env!("SVAPNA_BUILD_ID")`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Computes `buildId` for the tree holding the calling crate, sets the
/// `SVAPNA_BUILD_ID` compile-time variable, and tells cargo when to run the
/// build script again.
pub fn emit() {
    let dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let id = build_id(&dir);
    println!("cargo:rustc-env=SVAPNA_BUILD_ID={id}");
    for path in rerun_paths(&dir) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

/// The build id of the git tree holding `dir`.
fn build_id(dir: &Path) -> String {
    let Some(hash) = git(dir, &["rev-parse", "--verify", "HEAD"]) else {
        return "unknown".to_owned();
    };
    let hash = hash.trim().to_owned();
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return "unknown".to_owned();
    }
    // --no-optional-locks keeps git status from rewriting the index, which
    // would make the next build run this script again.
    match git(
        dir,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=normal",
        ],
    ) {
        Some(status) if !status.trim().is_empty() => format!("{hash}-dirty"),
        _ => hash,
    }
}

/// What makes the build id change: git's HEAD, index and refs, and the
/// tree's source folders. Best effort for dev builds (K33).
fn rerun_paths(dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let resolve = |args: &[&str]| {
        git(dir, args).map(|out| {
            let p = PathBuf::from(out.trim());
            if p.is_absolute() { p } else { dir.join(p) }
        })
    };
    if let Some(git_dir) = resolve(&["rev-parse", "--git-dir"]) {
        paths.push(git_dir.join("HEAD"));
        paths.push(git_dir.join("index"));
    }
    if let Some(common) = resolve(&["rev-parse", "--git-common-dir"]) {
        paths.push(common.join("packed-refs"));
        paths.push(common.join("refs").join("heads"));
    }
    if let Some(top) = resolve(&["rev-parse", "--show-toplevel"]) {
        for rel in [
            "Cargo.toml",
            "Cargo.lock",
            "crates",
            "app/src",
            "app/src-tauri/src",
        ] {
            paths.push(top.join(rel));
        }
    }
    paths
}

/// Runs git in `dir` and returns its stdout, or `None` if git is missing or
/// fails.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}
