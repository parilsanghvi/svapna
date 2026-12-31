//! The checks on `memory.git` before every Memory-mode process, and svapna's hold on its `config` while one runs (M1 G5, G6).

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use svapna_winsys::fsinfo::{self, EntryInfo};

use super::modes::GitError;
use crate::fsx::write_whole_file;
use crate::layout::{
    MEMORY_CONFIG, MEMORY_HEAD, memory_git_dir, memory_state_path, memory_tmp_dir,
};

/// `ERROR_ACCESS_DENIED`, `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`, which another program's look at a file gives for a moment.
const PASSING: [i32; 3] = [5, 32, 33];
/// How often such a refusal is tried again, and how far apart (Z37, issue 349).
const RETRIES: u32 = 3;
const DELAY: Duration = Duration::from_millis(50);
const LOGGED_PATH_BYTES: usize = 1024;
/// The most of `config` that is read; svapna's own is far smaller.
const CONFIG_READ_CAP: u64 = 1024 * 1024;

/// Entries that would point git at other objects, refs, settings or work trees (G5 check 3).
const REFUSED: [&str; 9] = [
    "commondir",
    r"objects\info\alternates",
    r"objects\info\http-alternates",
    r"info\grafts",
    r"info\attributes",
    "shallow",
    "config.worktree",
    "worktrees",
    "modules",
];

/// Folders that are absent or empty (G5 check 3).
const EMPTY: [&str; 2] = ["hooks", r"refs\replace"];

/// The check that failed (G5, G6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardCheck {
    /// Check 1: `memory.git` is a real folder, and nothing beside it is a link.
    Folders,
    /// Check 3: no link, redirect, hook or replacement inside `memory.git`.
    Contents,
    /// Check 4: `HEAD` names `refs/heads/live`.
    Head,
    /// Check 5: `config` is svapna's own.
    Config,
    /// `config` changed while git ran.
    ConfigChangedDuringCall,
    /// The template folder for a new repo is a real, empty folder (L5).
    Template,
    /// A checkout's git data leads nowhere but its own location and this computer's own disks (G8).
    Local,
}

impl std::fmt::Display for GuardCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Folders => "1",
            Self::Contents => "3",
            Self::Head => "4",
            Self::Config => "5",
            Self::ConfigChangedDuringCall => "configChangedDuringCall",
            Self::Template => "template",
            Self::Local => "local",
        })
    }
}

/// What check 3 found an entry to be (G5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundKind {
    /// It may not be there.
    Extra,
    /// It is a reparse point.
    Link,
    /// It is a file with a second hard link.
    Shared,
}

impl FoundKind {
    /// Its name in statuses and the log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Extra => "extra",
            Self::Link => "link",
            Self::Shared => "shared",
        }
    }
}

/// One entry in `memory.git` that fails check 3 (G5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardFound {
    /// Its whole path.
    pub path: PathBuf,
    /// Its path inside `memory.git`.
    pub inside: PathBuf,
    /// What it is.
    pub what: FoundKind,
}

fn fail(check: GuardCheck) -> GitError {
    GitError::Guard {
        check,
        found: None,
        is_unread: false,
    }
}

/// The failure of a check that couldn't look at a file; one that Windows refused for the moment says nothing about the repo.
fn unread(check: GuardCheck, error: &io::Error) -> GitError {
    GitError::Guard {
        check,
        found: None,
        is_unread: is_passing(error),
    }
}

fn is_passing(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .is_some_and(|code| PASSING.contains(&code))
}

/// Does `act` on the file or folder at `path` anew after a refusal that may pass, and logs the one that stays.
fn patiently<T>(path: &Path, act: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        let error = match act() {
            Ok(done) => return Ok(done),
            Err(error) => error,
        };
        let code = error.raw_os_error();
        if is_passing(&error) && tries < RETRIES {
            tries += 1;
            thread::sleep(DELAY);
            continue;
        }
        let file = logged_path(&inside(path).unwrap_or_default());
        tracing::warn!(
            code,
            file,
            "a check of the memory repo couldn't read a file"
        );
        return Err(error);
    }
}

/// A path as a log line holds it: escaped, and cut at 1,024 bytes (M1 D2).
#[must_use]
pub fn logged_path(path: &Path) -> String {
    let mut text = path.to_string_lossy().escape_debug().to_string();
    text.truncate(text.floor_char_boundary(LOGGED_PATH_BYTES));
    text
}

/// The part of `path` inside `memory.git`; none for one beside it.
fn inside(path: &Path) -> Option<PathBuf> {
    let repo = memory_git_dir(Path::new(""));
    let above = path.ancestors().find(|above| above.ends_with(&repo))?;
    path.strip_prefix(above).ok().map(Path::to_owned)
}

/// The entry's facts, a link not followed; `None` when nothing is there.
fn entry(path: &Path) -> io::Result<Option<EntryInfo>> {
    patiently(path, || match fsinfo::entry_info(path) {
        Ok(info) => Ok(Some(info)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    })
}

/// Check 1.
pub(super) fn check_folders(home: &Path) -> Result<(), GitError> {
    if check_folders_or_no_repo(home)? {
        Ok(())
    } else {
        Err(fail(GuardCheck::Folders))
    }
}

/// Check 1 where a missing `memory.git` is no failure; says whether it is there (K2).
pub(super) fn check_folders_or_no_repo(home: &Path) -> Result<bool, GitError> {
    let look = |path: &Path| entry(path).map_err(|e| unread(GuardCheck::Folders, &e));
    let repo = look(&memory_git_dir(home))?;
    let real = repo.is_none_or(|i| i.is_directory() && !i.is_reparse_point());
    let unlinked = |path: &Path| -> Result<bool, GitError> {
        Ok(look(path)?.is_none_or(|i| !i.is_reparse_point()))
    };
    if real && unlinked(&memory_tmp_dir(home))? && unlinked(&memory_state_path(home))? {
        Ok(repo.is_some())
    } else {
        Err(fail(GuardCheck::Folders))
    }
}

/// The folder a new repo is made from: real and empty, so `git init` copies no hook (L5).
pub(super) fn check_template(dir: &Path) -> Result<(), GitError> {
    match is_empty_folder(dir) {
        Ok(true) => Ok(()),
        Ok(false) | Err(_) => Err(fail(GuardCheck::Template)),
    }
}

fn is_empty_folder(dir: &Path) -> io::Result<bool> {
    patiently(dir, || {
        let info = fsinfo::entry_info(dir)?;
        Ok(info.is_directory() && !info.is_reparse_point() && fs::read_dir(dir)?.next().is_none())
    })
}

/// Check 3.
pub(super) fn check_contents(home: &Path) -> Result<(), GitError> {
    let repo = memory_git_dir(home);
    match not_allowed(&repo) {
        Ok(None) => Ok(()),
        Ok(Some((inside, what))) => Err(GitError::Guard {
            check: GuardCheck::Contents,
            found: Some(GuardFound {
                path: repo.join(&inside),
                inside,
                what,
            }),
            is_unread: false,
        }),
        Err(error) => Err(unread(GuardCheck::Contents, &error)),
    }
}

/// The first entry of `repo` that fails check 3, with its path inside it: the fixed names before the walk.
fn not_allowed(repo: &Path) -> io::Result<Option<(PathBuf, FoundKind)>> {
    let repo = fsinfo::verbatim(repo)?;
    // A name reached through a link is not in this folder: the link is what is wrong.
    let named = |name: &str| {
        let mut upward: Vec<&Path> = Path::new(name).ancestors().collect();
        upward.pop();
        for above in upward.into_iter().rev() {
            if entry(&repo.join(above))?.is_some_and(EntryInfo::is_reparse_point) {
                return Ok(Some((above.to_owned(), FoundKind::Link)));
            }
        }
        Ok(Some((PathBuf::from(name), FoundKind::Extra)))
    };
    for name in REFUSED {
        if entry(&repo.join(name))?.is_some() {
            return named(name);
        }
    }
    for name in EMPTY {
        let dir = repo.join(name);
        if entry(&dir)?.is_some() && !is_empty_folder(&dir)? {
            return named(name);
        }
    }
    let mut folders = vec![repo.clone()];
    while let Some(dir) = folders.pop() {
        let inside = |path: &Path| path.strip_prefix(&repo).map(Path::to_owned);
        // A try that comes later may find that the folder became a link.
        let listed = patiently(&dir, || {
            if fsinfo::entry_info(&dir)?.is_reparse_point() {
                return Ok(None);
            }
            let items = fs::read_dir(&dir)?;
            items.collect::<io::Result<Vec<_>>>().map(Some)
        })?;
        let Some(listed) = listed else {
            let inside = inside(&dir).map_err(io::Error::other)?;
            return Ok(Some((inside, FoundKind::Link)));
        };
        for item in listed {
            let path = item.path();
            // An entry that went away since the listing can redirect nothing.
            let Some(info) = entry(&path)? else {
                continue;
            };
            let what = if info.is_reparse_point() {
                FoundKind::Link
            } else if info.is_hard_linked() {
                FoundKind::Shared
            } else {
                if info.is_directory() {
                    folders.push(path);
                }
                continue;
            };
            let inside = inside(&path).map_err(io::Error::other)?;
            return Ok(Some((inside, what)));
        }
    }
    Ok(None)
}

/// A file opened with read sharing only, and what it holds up to a cap.
struct Held {
    file: File,
    bytes: Vec<u8>,
}

/// Opens a regular file with one link so that nothing can change it (Z31, Z37).
fn hold(path: &Path, cap: u64) -> io::Result<Held> {
    let is_own =
        |info: &EntryInfo| !info.is_directory() && !info.is_reparse_point() && info.links == 1;
    let (opened, bytes) = patiently(path, || {
        let opened = fsinfo::hold(path)?;
        let mut bytes = Vec::new();
        if is_own(&opened.info) {
            (&opened.file).take(cap).read_to_end(&mut bytes)?;
        }
        Ok((opened, bytes))
    })?;
    if !is_own(&opened.info) {
        return Err(io::Error::other("not a regular file with one link"));
    }
    Ok(Held {
        file: opened.file,
        bytes,
    })
}

/// Check 4 on the repo at `repo`.
pub(super) fn check_head(repo: &Path) -> Result<(), GitError> {
    let cap = MEMORY_HEAD.len() as u64 + 1;
    match hold(&repo.join("HEAD"), cap) {
        Ok(head) if head.bytes == MEMORY_HEAD.as_bytes() => Ok(()),
        Ok(_) => Err(fail(GuardCheck::Head)),
        Err(error) => Err(unread(GuardCheck::Head, &error)),
    }
}

/// svapna's hold on a `config` that has its own bytes; while it lives, nothing can write, rename or delete the file (Z31).
#[derive(Debug)]
pub(super) struct HeldConfig {
    path: PathBuf,
    _file: File,
}

impl HeldConfig {
    /// G6: compares `config` again, then lets go; called once the guarded process has exited, or at a session's first answer.
    pub(super) fn release(self) -> Result<(), GitError> {
        if hold(&self.path, CONFIG_READ_CAP).is_ok_and(|c| c.bytes == MEMORY_CONFIG.as_bytes()) {
            return Ok(());
        }
        tracing::warn!("the memory repo's config changed during a git call");
        Err(fail(GuardCheck::ConfigChangedDuringCall))
    }
}

/// svapna's own `config` and `HEAD` for a repo `git init` just made (L5).
pub(super) fn write_own_files(repo: &Path) -> Result<(), GitError> {
    for (name, bytes) in [("config", MEMORY_CONFIG), ("HEAD", MEMORY_HEAD)] {
        write_whole_file(&repo.join(name), bytes.as_bytes())
            .map_err(|e| GitError::Io(io::Error::other(e)))?;
    }
    Ok(())
}

/// Check 5 on the repo at `repo`: holds `config` once it has svapna's bytes, writing them first when `rewrite` (A8, W3).
pub(super) fn hold_config(repo: &Path, rewrite: bool) -> Result<HeldConfig, GitError> {
    let path = repo.join("config");
    let open = || hold(&path, CONFIG_READ_CAP).map_err(|e| unread(GuardCheck::Config, &e));
    let mut config = open()?;
    if config.bytes != MEMORY_CONFIG.as_bytes() {
        if is_newer(&config.bytes) {
            return Err(GitError::NewerFormat);
        }
        if !rewrite {
            return Err(GitError::NeedsExclusive);
        }
        // svapna's own hold would block the rename.
        drop(config);
        write_whole_file(&path, MEMORY_CONFIG.as_bytes())
            .map_err(|e| GitError::Io(io::Error::other(e)))?;
        tracing::warn!("the memory repo's config was not svapna's and was written again");
        config = open()?;
        if config.bytes != MEMORY_CONFIG.as_bytes() {
            return Err(fail(GuardCheck::Config));
        }
    }
    Ok(HeldConfig {
        path,
        _file: config.file,
    })
}

/// Whether a newer svapna wrote this config: a format version above 1, an extension L4 doesn't have, or another object format (Z13).
fn is_newer(config: &[u8]) -> bool {
    let text = String::from_utf8_lossy(config);
    let mut section = String::new();
    for line in text.lines() {
        let mut line = line.trim();
        if let Some(rest) = line.strip_prefix('[') {
            let Some((name, after)) = rest.split_once(']') else {
                continue;
            };
            section = name.trim().to_ascii_lowercase();
            line = after.trim();
        }
        let line = line.split(['#', ';']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().trim_matches('"');
        let newer = match section.as_str() {
            "core" if key == "repositoryformatversion" => above_one(value),
            "extensions" => key != "objectformat" || value != "sha256",
            _ => false,
        };
        if newer {
            return true;
        }
    }
    false
}

/// Whether a decimal of any length is above 1.
fn above_one(value: &str) -> bool {
    value.bytes().all(|b| b.is_ascii_digit()) && !matches!(value.trim_start_matches('0'), "" | "1")
}
