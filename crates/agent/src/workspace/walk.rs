//! svapna's own walk of a clone's working tree, done before git reads it: links and nested repositories are found without going into them, so no harness call reads through one (P2.2 G6, G7, Y2 to Y5).

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::Path;
use std::time::Instant;

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use svapna_winsys::fsinfo::{self, EntryInfo};

/// `FILE_ATTRIBUTE_DIRECTORY`.
const DIRECTORY: u32 = 0x10;

/// Deeper than this, the walk gives up rather than risk the daemon's stack.
const MAX_DEPTH: usize = 400;

/// Tracked paths and every folder above one, keyed lower-cased (the clone's `core.ignorecase` is true), each with its tracked spelling.
#[derive(Debug, Default)]
pub(crate) struct Tracked {
    files: HashMap<String, String>,
    dirs: HashMap<String, String>,
}

impl Tracked {
    pub(crate) fn new(paths: &[String]) -> Self {
        let mut files = HashMap::with_capacity(paths.len());
        let mut dirs = HashMap::new();
        for path in paths {
            let lower = path.to_lowercase();
            let mut end = path.len();
            while let Some(i) = path[..end].rfind('/') {
                if dirs
                    .insert(lower[..i].to_owned(), path[..i].to_owned())
                    .is_some()
                {
                    break;
                }
                end = i;
            }
            files.insert(lower, path.clone());
        }
        Self { files, dirs }
    }

    pub(crate) fn is_file(&self, rel: &str) -> bool {
        self.files.contains_key(&rel.to_lowercase())
    }

    fn holds(&self, lower: &str) -> bool {
        self.files.contains_key(lower) || self.dirs.contains_key(lower)
    }
}

/// The last component of a `/`-separated path.
fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// What the walk found, as repo-relative paths with forward slashes.
#[derive(Debug, Default)]
pub(crate) struct Walk {
    /// Untracked files that the ignore rules don't ignore.
    pub(crate) untracked: Vec<String>,
    /// Links that are tracked, above a tracked path, or not ignored (G7).
    pub(crate) links: Vec<String>,
    /// Nested repositories, on the same terms (G6).
    pub(crate) nested: Vec<String>,
    /// Online-only placeholders, which reading would download (Y5).
    pub(crate) online_only: Vec<String>,
    /// Tracked files and folders spelled on disk with another case, with their tracked spelling, parents before children.
    pub(crate) misspelled: Vec<(String, String)>,
    /// Tracked files last written in the first second of 1970, which git's racy check can never treat as racy (Y14 on Q36).
    pub(crate) ancient: Vec<String>,
}

impl Walk {
    /// Every path git must be kept away from.
    pub(crate) fn hazards(&self) -> impl Iterator<Item = &String> {
        self.links
            .iter()
            .chain(&self.nested)
            .chain(&self.online_only)
    }
}

/// Why a walk stopped.
#[derive(Debug)]
pub(crate) enum WalkError {
    Io(io::Error),
    TooDeep,
    Timeout,
}

impl From<io::Error> for WalkError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl std::fmt::Display for WalkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::TooDeep => f.write_str("the folder tree is too deep"),
            Self::Timeout => f.write_str("listing the folder timed out"),
        }
    }
}

struct Walker<'a> {
    tracked: &'a Tracked,
    deadline: Instant,
    matchers: Vec<Gitignore>,
    out: Walk,
}

fn online_only(attributes: u32) -> bool {
    EntryInfo::from_raw(attributes, 0, 1).is_online_only()
}

impl Walker<'_> {
    /// Deepest `.gitignore` first, then `info/exclude`; a whitelist stops the search (gitignore precedence).
    fn ignored(&self, path: &Path, is_dir: bool) -> bool {
        for matcher in self.matchers.iter().rev() {
            match matcher.matched_path_or_any_parents(path, is_dir) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        false
    }

    fn join(rel: &str, name: &str) -> String {
        if rel.is_empty() {
            name.to_owned()
        } else {
            format!("{rel}/{name}")
        }
    }

    fn dir(&mut self, abs: &Path, rel: &str, depth: usize) -> Result<(), WalkError> {
        if depth > MAX_DEPTH {
            return Err(WalkError::TooDeep);
        }
        if Instant::now() > self.deadline {
            return Err(WalkError::Timeout);
        }
        let ignore_file = abs.join(".gitignore");
        let pushed = match fsinfo::entry_info(&ignore_file) {
            Ok(info)
                if !info.is_directory() && !info.is_reparse_point() && !info.is_hard_linked() =>
            {
                let mut builder = GitignoreBuilder::new(abs);
                builder.case_insensitive(true).ok();
                let _ = builder.add(&ignore_file);
                match builder.build() {
                    Ok(matcher) => {
                        self.matchers.push(matcher);
                        true
                    }
                    Err(_) => false,
                }
            }
            _ => false,
        };
        let result = self.entries(abs, rel, depth);
        if pushed {
            self.matchers.pop();
        }
        result
    }

    fn entries(&mut self, abs: &Path, rel: &str, depth: usize) -> Result<(), WalkError> {
        let entries = match fs::read_dir(abs) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let mut subdirs = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if rel.is_empty() && name.eq_ignore_ascii_case(".git") {
                continue;
            }
            let child_rel = Self::join(rel, &name);
            let lower = child_rel.to_lowercase();
            let child_abs = entry.path();
            let kind = entry.file_type()?;
            let meta = entry.metadata()?;
            let attributes = meta.file_attributes();
            let is_dir = attributes & DIRECTORY != 0;
            if kind.is_symlink() {
                if self.tracked.holds(&lower) || !self.ignored(&child_abs, is_dir) {
                    self.out.links.push(child_rel);
                }
                continue;
            }
            if is_dir {
                if fs::symlink_metadata(child_abs.join(".git")).is_ok() {
                    if self.tracked.holds(&lower) || !self.ignored(&child_abs, true) {
                        self.out.nested.push(child_rel);
                    }
                    continue;
                }
                if let Some(spelled) = self.tracked.dirs.get(&lower)
                    && last(spelled) != name
                {
                    self.out
                        .misspelled
                        .push((child_rel.clone(), spelled.clone()));
                }
                if self.tracked.dirs.contains_key(&lower) || !self.ignored(&child_abs, true) {
                    subdirs.push((child_abs, child_rel));
                }
                continue;
            }
            if let Some(spelled) = self.tracked.files.get(&lower) {
                if last(spelled) != name {
                    self.out
                        .misspelled
                        .push((child_rel.clone(), spelled.clone()));
                }
                let first_second = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
                if meta.modified().is_ok_and(|t| t < first_second) {
                    self.out.ancient.push(child_rel.clone());
                }
                if online_only(attributes) {
                    self.out.online_only.push(child_rel);
                }
                continue;
            }
            if self.ignored(&child_abs, false) {
                continue;
            }
            if online_only(attributes) {
                self.out.online_only.push(child_rel);
            } else {
                self.out.untracked.push(child_rel);
            }
        }
        for (child_abs, child_rel) in subdirs {
            self.dir(&child_abs, &child_rel, depth + 1)?;
        }
        Ok(())
    }
}

/// Walks the clone at `root`, links never followed, ignored folders with nothing tracked inside left out; `exclude` is the clone's `info/exclude` text.
pub(crate) fn walk(
    root: &Path,
    tracked: &Tracked,
    exclude: &str,
    deadline: Instant,
) -> Result<Walk, WalkError> {
    let mut base = GitignoreBuilder::new(root);
    base.case_insensitive(true).ok();
    for line in exclude.lines() {
        let _ = base.add_line(None, line);
    }
    let base = base.build().unwrap_or_else(|_| Gitignore::empty());
    let mut walker = Walker {
        tracked,
        deadline,
        matchers: vec![base],
        out: Walk::default(),
    };
    walker.dir(root, "", 0)?;
    Ok(walker.out)
}
