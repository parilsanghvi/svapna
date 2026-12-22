//! git's ignore rules for a walk (P1.4 R2, G8, H22).

use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use svapna_store::git::local_data::is_local;
use svapna_winsys::fsinfo::{self, EntryInfo};

/// One folder's own rules.
struct Level {
    folder: PathBuf,
    ignore: Gitignore,
    exclude: Gitignore,
    /// Whether a repo starts here, which ends the rules of the folders above.
    is_top: bool,
}

/// The rules that apply where a sorted, depth-first walk is.
pub(super) struct Rules {
    in_repo: bool,
    global: Gitignore,
    /// From the drive's root down to the folder whose entries are being visited.
    levels: Vec<Level>,
    /// Whether a rule above the walk's root can't be parsed.
    pub(super) bad_above: bool,
}

fn info(path: &Path) -> Option<EntryInfo> {
    fsinfo::entry_info(path).ok()
}

/// Whether `folder` or one above it holds a `.git` entry of any kind.
pub(super) fn in_git_repo(folder: &Path) -> bool {
    folder
        .ancestors()
        .any(|dir| info(&dir.join(".git")).is_some())
}

/// The rules in `file` for what is below `folder`, and whether any can't be parsed; a missing file has none.
fn rules_in(folder: &Path, file: &Path, ignore_case: bool) -> (Gitignore, bool) {
    let mut builder = GitignoreBuilder::new(folder);
    let _ = builder.case_insensitive(ignore_case);
    let bad = builder.add(file).is_some_and(|e| !e.is_io());
    match builder.build() {
        Ok(rules) => (rules, bad),
        Err(_) => (Gitignore::empty(), true),
    }
}

/// The exclude file of a repo whose `.git` is a real folder; one reached through a link counts only when that leads somewhere local.
fn exclude_file(folder: &Path) -> Option<PathBuf> {
    let git_dir = folder.join(".git");
    let is_link = |path: &Path| info(path).is_some_and(EntryInfo::is_name_surrogate);
    if is_link(&git_dir) || !info(&git_dir)?.is_directory() {
        return None;
    }
    let parent = git_dir.join("info");
    let file = parent.join("exclude");
    let linked = is_link(&parent) || is_link(&file);
    (!linked || is_local(&git_dir, folder, &[])).then_some(file)
}

impl Level {
    fn read(folder: &Path, in_repo: bool) -> (Self, bool) {
        let file = folder.join(".gitignore");
        // A linked one counts as absent, as it does for git.
        let (ignore, bad_ignore) = match info(&file) {
            Some(entry) if !entry.is_name_surrogate() => rules_in(folder, &file, true),
            _ => (Gitignore::empty(), false),
        };
        let is_top = in_repo
            && [".git", ".jj"]
                .iter()
                .any(|name| info(&folder.join(name)).is_some());
        let (exclude, bad_exclude) = match exclude_file(folder).filter(|_| is_top) {
            Some(file) => rules_in(folder, &file, true),
            None => (Gitignore::empty(), false),
        };
        let level = Self {
            folder: folder.to_owned(),
            ignore,
            exclude,
            is_top,
        };
        (level, bad_ignore || bad_exclude)
    }
}

impl Rules {
    /// For a walk of `root` in the chat folder `folder`; the global excludes apply only in a repo (H22).
    pub(super) fn new(
        root: &Path,
        folder: &Path,
        in_repo: bool,
        global_excludes: Option<&Path>,
    ) -> Self {
        let mut bad_above = false;
        let mut levels = Vec::new();
        for above in root.ancestors().skip(1) {
            let (level, bad) = Level::read(above, in_repo);
            levels.push(level);
            bad_above |= bad;
        }
        levels.reverse();
        let global = global_excludes
            .filter(|file| in_repo && file.is_file())
            .map_or_else(Gitignore::empty, |file| rules_in(folder, file, false).0);
        Self {
            in_repo,
            global,
            levels,
            bad_above,
        }
    }

    /// Whether git would ignore this entry of the folder the walk is in.
    pub(super) fn ignore(&mut self, path: &Path, is_folder: bool) -> bool {
        let Some(parent) = path.parent() else {
            return false;
        };
        while self
            .levels
            .last()
            .is_some_and(|level| !parent.starts_with(&level.folder))
        {
            self.levels.pop();
        }
        if self.levels.last().is_none_or(|l| l.folder != parent) {
            self.levels.push(Level::read(parent, self.in_repo).0);
        }
        let mut by_ignore = Match::None;
        let mut by_exclude = Match::None;
        if !self.in_repo || self.levels.iter().any(|level| level.is_top) {
            for level in self.levels.iter().rev() {
                if by_ignore.is_none() {
                    by_ignore = level.ignore.matched(path, is_folder);
                }
                if by_exclude.is_none() {
                    by_exclude = level.exclude.matched(path, is_folder);
                }
                if level.is_top {
                    break;
                }
            }
        }
        by_ignore
            .or(by_exclude)
            .or(self.global.matched(path, is_folder))
            .is_ignore()
    }
}
