//! Where the two shared lab roots (the fixture `Root` and the P2.3 `Lab`) make their folders (P1.0 C24.11).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder the labs share in cargo's target.
pub const LAB: &str = "svapna-lab";

/// This process's lab folder, chosen once from cargo's `CARGO_TARGET_TMPDIR`.
pub fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| choose(Path::new(env!("CARGO_TARGET_TMPDIR"))))
}

/// `<candidate>\svapna-lab`, created, unless the candidate or a parent holds a `.git` entry; then the system temp folder.
pub fn choose(candidate: &Path) -> PathBuf {
    if in_git_tree(candidate) {
        return std::env::temp_dir();
    }
    let lab = candidate.join(LAB);
    std::fs::create_dir_all(&lab).expect("svapna-lab folder");
    lab
}

/// Whether `dir` or any parent holds a `.git` entry of any kind or case; a folder that can't be listed counts as holding one.
pub fn in_git_tree(dir: &Path) -> bool {
    dir.ancestors().any(|d| match std::fs::read_dir(d) {
        Ok(mut entries) => {
            entries.any(|e| e.map_or(true, |e| e.file_name().eq_ignore_ascii_case(".git")))
        }
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    })
}
