//! The checks before every harness operation in a clone: a pinned, real `.git` with no links, hard links or redirect files (G4), and svapna's own config and excludes put back (G5, Y12, Y15).

use std::fs;
use std::io;
use std::path::Path;

use svapna_store::CloneConfig;
use svapna_winsys::fsinfo;

use super::fsops::{is_link, remove_entry, same_path};

/// Files that would point git at other objects, refs or a config (G4).
const REDIRECTS: [&str; 5] = [
    "commondir",
    "objects/info/alternates",
    "info/grafts",
    "shallow",
    "config.worktree",
];

/// The clone's `.git/config`, exactly W4's keys (with Y12's `logallrefupdates = false`); `autocrlf` and `eol` only when the checkout sets them (Y14 on Q45).
pub(crate) fn config_text(config: &CloneConfig) -> String {
    let version = u8::from(config.object_format.is_some());
    let mut text = format!(
        "[core]\n\trepositoryformatversion = {version}\n\tbare = false\n\tfilemode = false\n\tsymlinks = false\n\tignorecase = true\n\tlogallrefupdates = false\n\tlongpaths = true\n"
    );
    for (key, value) in [("autocrlf", &config.autocrlf), ("eol", &config.eol)] {
        if let Some(value) = value {
            text.push('\t');
            text.push_str(key);
            text.push_str(" = ");
            text.push_str(value);
            text.push('\n');
        }
    }
    if let Some(format) = &config.object_format {
        text.push_str("[extensions]\n\tobjectformat = ");
        text.push_str(format);
        text.push('\n');
    }
    text
}

/// Why `.git` can't be trusted, or `Ok` (G4).
pub(crate) fn check_git_dir(root: &Path) -> Result<(), String> {
    let dot_git = root.join(".git");
    let info = fsinfo::entry_info(&dot_git).map_err(|e| format!(".git can't be read: {e}"))?;
    if !info.is_directory() || info.is_reparse_point() {
        return Err(".git is not a real folder".to_owned());
    }
    let final_git =
        fsinfo::final_path(&dot_git).map_err(|e| format!(".git can't be resolved: {e}"))?;
    if !same_path(&final_git, &dot_git) {
        return Err(".git is not at the recorded path".to_owned());
    }
    for name in REDIRECTS {
        if fs::symlink_metadata(super::fsops::under(&dot_git, name)).is_ok() {
            return Err(format!(".git/{name} exists"));
        }
    }
    scan(&dot_git, ".git")
}

fn scan(dir: &Path, shown: &str) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{shown} can't be read: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{shown} can't be read: {e}"))?;
        let path = entry.path();
        let name = format!("{shown}/{}", entry.file_name().to_string_lossy());
        let info = fsinfo::entry_info(&path).map_err(|e| format!("{name} can't be read: {e}"))?;
        if info.is_reparse_point() {
            return Err(format!("{name} is a link or reparse point"));
        }
        if info.is_directory() {
            scan(&path, &name)?;
        } else if info.links > 1 {
            return Err(format!("{name} has more than one hard link"));
        }
    }
    Ok(())
}

/// Writes a fresh file where `path` was, deleting what was there as a link, never through it.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok() {
        remove_entry(path)?;
    }
    if let Some(dir) = path.parent() {
        let real = fsinfo::entry_info(dir).is_ok_and(|i| i.is_directory() && !is_link(i));
        if !real {
            if fs::symlink_metadata(dir).is_ok() {
                remove_entry(dir)?;
            }
            fs::create_dir(dir)?;
        }
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    io::Write::write_all(&mut file, bytes)
}

/// Whether [`restore_owned`] would find nothing to put back.
pub(crate) fn owned_intact(root: &Path, config: &CloneConfig, exclude: &str) -> bool {
    let info = root.join(".git").join("info");
    holds(&root.join(".git").join("config"), &config_text(config))
        && holds(&info.join("exclude"), exclude)
        && fs::symlink_metadata(info.join("attributes")).is_err()
}

fn holds(path: &Path, want: &str) -> bool {
    fs::read(path).is_ok_and(|have| have == want.as_bytes())
}

/// Puts back `.git/config` and `.git/info/exclude` and deletes `.git/info/attributes`; true when anything was changed (G5, Y15).
pub(crate) fn restore_owned(root: &Path, config: &CloneConfig, exclude: &str) -> io::Result<bool> {
    let dot_git = root.join(".git");
    let mut restored = false;
    for (path, want) in [
        (dot_git.join("config"), config_text(config)),
        (dot_git.join("info").join("exclude"), exclude.to_owned()),
    ] {
        if !holds(&path, &want) {
            replace(&path, want.as_bytes())?;
            restored = true;
        }
    }
    let attributes = dot_git.join("info").join("attributes");
    if fs::symlink_metadata(&attributes).is_ok() {
        remove_entry(&attributes)?;
        restored = true;
    }
    Ok(restored)
}
