//! Whether a checkout's git data leads nowhere but its own location and this computer's own disks (M1 G8).

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Component, Path, PathBuf};

use svapna_winsys::fsinfo::{self, Drive};

use super::config_text::entries;
use super::pack_names;

/// The path settings Checkout mode's reads use, beside the work tree.
pub const CHECKOUT_KEYS: [&str; 3] = [
    "core.attributesfile",
    "extensions.objectstorage",
    "extensions.refstorage",
];

/// The path settings the harness's own checkout calls use, beside the work tree.
const HARNESS_KEYS: [&str; 7] = [
    "core.attributesfile",
    "extensions.objectstorage",
    "extensions.refstorage",
    "core.excludesfile",
    "mailmap.file",
    "diff.orderfile",
    "blame.ignorerevsfile",
];

/// The names git looks for at each level to find a repo: its git folder, or the parts of one.
const MARKS: [&str; 4] = [".git", "HEAD", "commondir", "objects"];

const WORK_TREE: &str = "core.worktree";
/// git's own depths for included settings and for borrowed objects.
const INCLUDE_DEPTH: usize = 10;
const ALTERNATE_DEPTH: usize = 5;
/// The most links followed for one path.
const LINKS: usize = 32;
/// The most letters a drive may go through.
const LETTERS: usize = 26;
/// The most of one file that is read; of a pack index, only its names count.
const FILE_CAP: u64 = 4 * 1024 * 1024;
/// What one check may cost in all: bytes read, and a fixed cost for each path and each file.
const BUDGET: u64 = 16 * 1024 * 1024;
const STEP: u64 = 4096;
/// `ERROR_FILE_NOT_FOUND` and `ERROR_PATH_NOT_FOUND`.
const MISSING: [i32; 2] = [2, 3];
/// `IO_REPARSE_TAG_MOUNT_POINT`.
const JUNCTION: u32 = 0xA000_0003;

/// It leads elsewhere, or that can't be told.
struct Stop;

impl From<io::Error> for Stop {
    fn from(_: io::Error) -> Self {
        Self
    }
}

/// An existing entry: where it is, and every path that names it.
#[derive(Clone)]
struct Place {
    real: PathBuf,
    names: Vec<PathBuf>,
}

impl Place {
    fn parents(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for parent in self.names.iter().filter_map(|n| n.parent()) {
            add(&mut out, parent.to_owned());
        }
        out
    }
}

fn add(names: &mut Vec<PathBuf>, name: PathBuf) {
    if !names.contains(&name) {
        names.push(name);
    }
}

fn is_separator(c: char) -> bool {
    matches!(c, '/' | '\\')
}

/// Whether everything `git_dir` leads to is in its own location or on this computer's own disks; `git_dir` is `<folder>\.git` or a bare repo, git runs in `run_in`, and `path_keys` are more path settings to check, in lower case.
#[must_use]
pub fn is_local(git_dir: &Path, run_in: &Path, path_keys: &[&str]) -> bool {
    Look::new(path_keys, false).all(git_dir, &[run_in]).is_ok()
}

/// As [`is_local`], for a git folder and a work tree that the harness names itself (P2.2 G2).
pub(super) fn is_named_local(git_dir: &Path, work_tree: &Path) -> bool {
    is_local(git_dir, work_tree, &HARNESS_KEYS)
}

/// As [`is_local`], for the repo directly in `folder`, somewhere in the checkout `top` (P2.2 N1).
pub(super) fn is_nested_local(folder: &Path, top: &Path) -> bool {
    Look::new(&HARNESS_KEYS, false)
        .all(&folder.join(MARKS[0]), &[folder, top])
        .is_ok()
}

/// The checks behind the junctions of one checkout, for one walk (P2.2 N1).
pub(super) struct Behind<'a> {
    top: &'a Path,
    look: Look<'a>,
}

impl<'a> Behind<'a> {
    /// `None` when `top` can't be told as an absolute path.
    pub(super) fn new(top: &'a Path) -> Option<Self> {
        let mut look = Look::new(&HARNESS_KEYS, false);
        look.give(&absolute(top).ok()?);
        Some(Self { top, look })
    }

    /// Whether the link leads somewhere local, and so does a repo directly behind it; only a junction is judged.
    pub(super) fn is_local(&mut self, link: &Path) -> bool {
        self.check(link).is_ok()
    }

    fn check(&mut self, link: &Path) -> Result<(), Stop> {
        let link = absolute(link)?;
        match fsinfo::entry_info(&link) {
            Ok(info) if info.reparse_tag == Some(JUNCTION) => {}
            Ok(_) => return Ok(()),
            Err(e) if is_missing(&e) => return Ok(()),
            Err(_) => return Err(Stop),
        }
        self.look.budget = BUDGET;
        if self.look.land(&link)?.is_none() || !exists(&link.join(MARKS[0]))? {
            return Ok(());
        }
        Look::new(&HARNESS_KEYS, false).all(&link.join(MARKS[0]), &[&link, self.top])
    }
}

/// Whether [`is_local`] holds for every git folder a call run in `folder` may find, from the folder up to its drive's root; `worktrees` adds where the repo says its linked worktrees are (P2.2 G2).
pub(super) fn is_found_local(folder: &Path, worktrees: bool) -> bool {
    all_found(folder, worktrees).is_ok()
}

/// Writes the log's line for a call that was not made.
pub(super) fn log_stop() {
    tracing::warn!(
        "no git call was made: the checkout's git data leads somewhere svapna doesn't follow"
    );
}

fn all_found(folder: &Path, worktrees: bool) -> Result<(), Stop> {
    let named = absolute(folder)?;
    let real = match fsinfo::final_path(&named) {
        Ok(real) => real,
        Err(e) if is_missing(&e) => return Ok(()),
        Err(_) => return Err(Stop),
    };
    let mut seen = HashSet::new();
    for start in [&named, &real] {
        for level in start.ancestors() {
            if !seen.insert(lower(level)) {
                break;
            }
            let [dot_git, head, common, objects] = marks(level)?;
            let own = (head && (common || objects)).then(|| level.to_owned());
            let below = dot_git.then(|| level.join(MARKS[0]));
            for git_dir in own.into_iter().chain(below) {
                Look::new(&HARNESS_KEYS, worktrees).all(&git_dir, &[level, &named])?;
            }
        }
    }
    Ok(())
}

/// Which of [`MARKS`] a folder holds.
fn marks(folder: &Path) -> Result<[bool; MARKS.len()], Stop> {
    let mut found = [false; MARKS.len()];
    for (mark, found) in MARKS.iter().zip(&mut found) {
        *found = exists(&folder.join(mark))?;
    }
    Ok(found)
}

/// Whether an entry is there, a link not followed.
fn exists(path: &Path) -> Result<bool, Stop> {
    match fsinfo::entry_info(path) {
        Ok(_) => Ok(true),
        Err(e) if is_missing(&e) => Ok(false),
        Err(_) => Err(Stop),
    }
}

pub(super) fn is_missing(e: &io::Error) -> bool {
    e.raw_os_error().is_some_and(|code| MISSING.contains(&code))
}

/// A checkout's git folder as git is given it: absolute, and with `/`, or git takes a relative pointer in it from its own folder.
pub(super) fn for_git(git_dir: &Path) -> Option<PathBuf> {
    let git_dir = absolute(git_dir).ok()?;
    Some(git_dir.to_str()?.replace('\\', "/").into())
}

struct Look<'a> {
    path_keys: &'a [&'a str],
    /// Whether the linked worktrees' places are checked too.
    worktrees: bool,
    /// The caller's folders and those above them, in lower case.
    given: HashSet<String>,
    /// Entries found not to be links.
    plain: HashSet<PathBuf>,
    /// Objects folders already checked; git reads each once too.
    objects: HashSet<PathBuf>,
    budget: u64,
}

impl<'a> Look<'a> {
    fn new(path_keys: &'a [&'a str], worktrees: bool) -> Self {
        Self {
            path_keys,
            worktrees,
            given: HashSet::new(),
            plain: HashSet::new(),
            objects: HashSet::new(),
            budget: BUDGET,
        }
    }

    fn all(mut self, git_dir: &Path, run_in: &[&Path]) -> Result<(), Stop> {
        let git_dir = absolute(git_dir)?;
        self.give(git_dir.parent().unwrap_or(&git_dir));
        let mut bases = Vec::new();
        for folder in run_in {
            let folder = absolute(folder)?;
            self.give(&folder);
            add(&mut bases, folder);
        }
        let Some(start) = self.places(vec![git_dir])?.pop() else {
            return Ok(());
        };
        let git_dirs = if fsinfo::entry_info(&start.real)?.is_directory() {
            vec![start]
        } else {
            let text = self.read(&start.real)?;
            let target = text.strip_prefix(b"gitdir: ").ok_or(Stop)?;
            self.targets(&start.parents(), one_line(target)?)?
        };
        let mut dirs = git_dirs.clone();
        for dir in &git_dirs {
            if let Some(file) = self.enter(dir, "commondir")? {
                let text = self.read(&file.real)?;
                dirs.extend(self.targets(&dir.names, one_line(&text)?)?);
            }
        }
        let mut settings = Vec::new();
        for dir in &dirs {
            self.links_in(dir)?;
            for name in ["info", "refs"] {
                if let Some(folder) = self.enter(dir, name)? {
                    self.links_in(&folder)?;
                }
            }
            if let Some(tables) = self.enter(dir, "reftable")? {
                self.links_in(&tables)?;
                if let Some(list) = self.enter(&tables, "tables.list")? {
                    let text = self.read(&list.real)?;
                    plain_names(text.split(|b| *b == b'\n').filter(|n| !n.is_empty()))?;
                }
            }
            for name in ["config", "config.worktree"] {
                if let Some(file) = self.enter(dir, name)? {
                    self.config(&file, 0, &mut settings)?;
                }
            }
            if let Some(objects) = self.enter(dir, "objects")? {
                self.objects(&objects, 0)?;
            }
            if self.worktrees
                && let Some(folder) = self.enter(dir, "worktrees")?
            {
                self.worktrees_in(&folder)?;
            }
        }
        self.settings(&dirs, bases, &settings)
    }

    /// Checks where each linked worktree is said to be.
    fn worktrees_in(&mut self, folder: &Place) -> Result<(), Stop> {
        for entry in fs::read_dir(fsinfo::verbatim(&folder.real)?)? {
            let Some(own) = self.enter(folder, entry?.file_name())? else {
                continue;
            };
            if !fsinfo::entry_info(&own.real)?.is_directory() {
                continue;
            }
            self.links_in(&own)?;
            if let Some(file) = self.enter(&own, "gitdir")? {
                let text = self.read(&file.real)?;
                self.targets(&own.names, one_line(&text)?)?;
            }
        }
        Ok(())
    }

    fn give(&mut self, folder: &Path) {
        self.given.extend(folder.ancestors().map(lower));
    }

    fn spend(&mut self, cost: u64) -> Result<(), Stop> {
        self.budget = self.budget.checked_sub(cost).ok_or(Stop)?;
        Ok(())
    }

    /// The entries `names` lead to, missing ones left out.
    fn places(&mut self, names: Vec<PathBuf>) -> Result<Vec<Place>, Stop> {
        let mut out: Vec<Place> = Vec::new();
        for name in names {
            let Some(real) = self.land(&name)? else {
                continue;
            };
            if let Some(known) = out.iter_mut().find(|p| p.real == real) {
                add(&mut known.names, name);
            } else {
                let mut names = vec![real.clone()];
                add(&mut names, name);
                out.push(Place { real, names });
            }
        }
        Ok(out)
    }

    /// The entries a pointer's text leads to from each of `bases`.
    fn targets(&mut self, bases: &[PathBuf], text: &str) -> Result<Vec<Place>, Stop> {
        let mut names = Vec::new();
        for base in bases {
            add(&mut names, resolve(base, text)?);
            if steps_back(text)
                && let Some(walked) = self.walk(base, text)?
            {
                add(&mut names, walked);
            }
        }
        self.places(names)
    }

    /// The same path taken name by name, as git may take it: a `..` after a link steps back from where the link leads.
    fn walk(&mut self, base: &Path, text: &str) -> Result<Option<PathBuf>, Stop> {
        let (mut path, rest) = start(base, text)?;
        let mut parts = rest.split(is_separator).peekable();
        while let Some(part) = parts.next() {
            match part {
                "" | "." => {}
                ".." => {
                    path.pop();
                }
                _ => match self.land(&path.join(part))? {
                    Some(real) => path = real,
                    None if parts.peek().is_none() => path.push(part),
                    None => return Ok(None),
                },
            }
        }
        Ok(Some(path))
    }

    /// As [`Look::targets`], for a setting that git expands first.
    fn setting_targets(&mut self, bases: &[PathBuf], text: &str) -> Result<Vec<Place>, Stop> {
        if text.starts_with("%(prefix)") {
            return Err(Stop);
        }
        let Some(rest) = text.strip_prefix('~') else {
            return self.targets(bases, text);
        };
        if !(rest.is_empty() || rest.starts_with('/')) {
            return Err(Stop);
        }
        let mut out = Vec::new();
        for home in homes()? {
            let base = PathBuf::from(&home);
            if !base.is_absolute() {
                return Err(Stop);
            }
            out.extend(self.targets(&[base], &format!("{home}{rest}"))?);
        }
        Ok(out)
    }

    /// The entry `name` in a folder.
    fn enter(&mut self, folder: &Place, name: impl AsRef<OsStr>) -> Result<Option<Place>, Stop> {
        let name = name.as_ref();
        let Some(real) = self.land(&folder.real.join(name))? else {
            return Ok(None);
        };
        let mut names = vec![real.clone()];
        for folder in &folder.names {
            add(&mut names, folder.join(name));
        }
        Ok(Some(Place { real, names }))
    }

    /// Where an absolute path ends, each link on the way checked before it is followed; `None` when it is missing.
    fn land(&mut self, path: &Path) -> Result<Option<PathBuf>, Stop> {
        let mut path = path.to_owned();
        'path: for _ in 0..=LINKS {
            self.spend(STEP)?;
            let (root, parts) = split(&path);
            if !self.given.contains(&lower(&root)) {
                match fsinfo::drive(letter(&root).ok_or(Stop)?) {
                    Drive::Disk => {}
                    Drive::Folder(folder) => {
                        path = folder;
                        path.extend(parts);
                        continue 'path;
                    }
                    Drive::Other => return Err(Stop),
                }
            }
            let mut done = root;
            let mut parts = parts.into_iter();
            while let Some(part) = parts.next() {
                let next = done.join(part);
                if self.plain.contains(&next) {
                    done = next;
                    continue;
                }
                let info = match fsinfo::entry_info(&next) {
                    Ok(info) => info,
                    Err(e) if is_missing(&e) => return Ok(None),
                    Err(_) => return Err(Stop),
                };
                if !info.is_name_surrogate() {
                    self.plain.insert(next.clone());
                    done = next;
                } else if self.given.contains(&lower(&next)) {
                    done = fsinfo::final_path(&next)?;
                    self.give(&done.clone());
                } else {
                    let target = fsinfo::link_target(&next)?;
                    let target = target.to_str().ok_or(Stop)?;
                    let is_junction = info.reparse_tag == Some(JUNCTION);
                    if is_junction && !Path::new(target).is_absolute() || steps_back(target) {
                        return Err(Stop);
                    }
                    path = resolve(&done, plain(target))?;
                    path.extend(parts);
                    continue 'path;
                }
            }
            return Ok(Some(done));
        }
        Err(Stop)
    }

    /// Checks each link directly in a folder.
    fn links_in(&mut self, folder: &Place) -> Result<(), Stop> {
        for entry in fs::read_dir(fsinfo::verbatim(&folder.real)?)? {
            let entry = entry?;
            if entry.file_type()?.is_symlink() {
                self.enter(folder, entry.file_name())?;
            }
        }
        Ok(())
    }

    fn read(&mut self, path: &Path) -> Result<Vec<u8>, Stop> {
        let mut bytes = Vec::new();
        File::open(fsinfo::verbatim(path)?)?
            .take(FILE_CAP + 1)
            .read_to_end(&mut bytes)?;
        let len = bytes.len() as u64;
        self.spend(STEP + len)?;
        if len > FILE_CAP || bytes.contains(&0) {
            return Err(Stop);
        }
        Ok(bytes)
    }

    /// Reads a config file and those it includes, whatever their conditions; path settings are kept for [`Look::settings`].
    fn config(
        &mut self,
        file: &Place,
        depth: usize,
        settings: &mut Vec<(Vec<u8>, String)>,
    ) -> Result<(), Stop> {
        let text = self.read(&file.real)?;
        for entry in entries(&text).ok_or(Stop)? {
            let key = entry.key;
            let includes = key == b"include.path"
                || (key.starts_with(b"includeif.") && key.ends_with(b".path"));
            let is_path = key == WORK_TREE.as_bytes()
                || self.path_keys.iter().any(|known| key == known.as_bytes());
            if !includes && !is_path {
                continue;
            }
            let value = String::from_utf8(entry.value.ok_or(Stop)?).map_err(|_| Stop)?;
            if is_path {
                settings.push((key, value));
                continue;
            }
            for included in self.setting_targets(&file.parents(), &value)? {
                if depth == INCLUDE_DEPTH {
                    return Err(Stop);
                }
                self.config(&included, depth + 1, settings)?;
            }
        }
        Ok(())
    }

    /// Checks an objects folder and those it borrows from.
    fn objects(&mut self, folder: &Place, depth: usize) -> Result<(), Stop> {
        if !self.objects.insert(folder.real.clone()) {
            return Ok(());
        }
        self.links_in(folder)?;
        if let Some(pack) = self.enter(folder, "pack")? {
            self.links_in(&pack)?;
            if let Some(index) = self.enter(&pack, "multi-pack-index")? {
                self.pack_index(&index)?;
            }
            if let Some(layers) = self.enter(&pack, "multi-pack-index.d")? {
                self.pack_index_layers(&layers)?;
            }
        }
        let Some(info) = self.enter(folder, "info")? else {
            return Ok(());
        };
        self.links_in(&info)?;
        if let Some(graphs) = self.enter(&info, "commit-graphs")? {
            self.links_in(&graphs)?;
        }
        let Some(file) = self.enter(&info, "alternates")? else {
            return Ok(());
        };
        let text = self.read(&file.real)?;
        for line in alternates(&text) {
            if depth > ALTERNATE_DEPTH {
                return Err(Stop);
            }
            let line = String::from_utf8(line).map_err(|_| Stop)?;
            for borrowed in self.targets(&folder.names, &line)? {
                self.objects(&borrowed, depth + 1)?;
            }
        }
        Ok(())
    }

    /// Checks each layer of an incremental pack index.
    fn pack_index_layers(&mut self, folder: &Place) -> Result<(), Stop> {
        self.links_in(folder)?;
        for entry in fs::read_dir(fsinfo::verbatim(&folder.real)?)? {
            let name = entry?.file_name();
            if Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("midx"))
                && let Some(layer) = self.enter(folder, &name)?
            {
                self.pack_index(&layer)?;
            }
        }
        Ok(())
    }

    /// Checks the names in a pack index.
    fn pack_index(&mut self, index: &Place) -> Result<(), Stop> {
        let mut file = File::open(fsinfo::verbatim(&index.real)?)?;
        let names = pack_names::read(&mut file, FILE_CAP)?;
        self.spend(STEP + names.iter().map(|n| n.len() as u64).sum::<u64>())?;
        plain_names(names.iter().map(Vec::as_slice))
    }

    /// Checks the path settings: work trees from the git folders, the rest from where git runs or a work tree.
    fn settings(
        &mut self,
        dirs: &[Place],
        run_in: Vec<PathBuf>,
        settings: &[(Vec<u8>, String)],
    ) -> Result<(), Stop> {
        let dirs: Vec<PathBuf> = dirs.iter().flat_map(|d| d.names.clone()).collect();
        let is_work_tree = |key: &[u8]| key == WORK_TREE.as_bytes();
        let mut bases = run_in.clone();
        for place in self.places(run_in)? {
            bases.extend(place.names);
        }
        for (_, value) in settings.iter().filter(|(key, _)| is_work_tree(key)) {
            for place in self.targets(&dirs, value)? {
                bases.extend(place.names);
            }
        }
        for (_, value) in settings.iter().filter(|(key, _)| !is_work_tree(key)) {
            self.setting_targets(&bases, value)?;
        }
        Ok(())
    }
}

fn lower(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// A caller's path in its plain absolute form.
fn absolute(path: &Path) -> Result<PathBuf, Stop> {
    let path = path.to_str().ok_or(Stop)?;
    Ok(std::path::absolute(plain(path))?)
}

/// A path without its `\\?\` when a drive letter follows; any other keeps it, and so is never taken for a relative one.
fn plain(path: &str) -> &str {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest,
        _ => path,
    }
}

/// A path's root and the names below it.
fn split(path: &Path) -> (PathBuf, Vec<OsString>) {
    let mut root = PathBuf::new();
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => root.push(component),
            _ => parts.push(component.as_os_str().to_owned()),
        }
    }
    (root, parts)
}

/// The letter of a root like `E:\`.
fn letter(root: &Path) -> Option<char> {
    match root.to_str()?.as_bytes() {
        [letter, b':', b'\\'] => Some(char::from(*letter)),
        _ => None,
    }
}

/// Whether a drive letter ends at a disk.
fn is_on_disk(letter: char) -> bool {
    let mut on = letter;
    for _ in 0..LETTERS {
        match fsinfo::drive(on) {
            Drive::Disk => return true,
            Drive::Folder(folder) => match folder.to_str().and_then(|f| f.chars().next()) {
                Some(next) => on = next,
                None => return false,
            },
            Drive::Other => return false,
        }
    }
    false
}

/// Whether a `..` comes after a name.
fn steps_back(target: &str) -> bool {
    let parts = target.split(is_separator);
    let mut parts = parts.skip_while(|p| matches!(*p, "" | "." | ".."));
    parts.any(|p| p == "..")
}

/// Where a target starts and the rest of its text: a relative path, or one on a disk of this computer.
fn start<'a>(base: &Path, target: &'a str) -> Result<(PathBuf, &'a str), Stop> {
    let (path, rest) = match target.as_bytes() {
        [on, b':', b'/' | b'\\', ..] if on.is_ascii_alphabetic() => {
            let on = char::from(*on);
            if !is_on_disk(on) {
                return Err(Stop);
            }
            (PathBuf::from(format!(r"{on}:\")), &target[3..])
        }
        _ if target.starts_with(is_separator) => return Err(Stop),
        _ => (base.to_owned(), target),
    };
    if rest.contains(|c: char| c.is_control() || c == ':') {
        return Err(Stop);
    }
    Ok((path, rest))
}

/// A target's absolute path by its text alone.
fn resolve(base: &Path, target: &str) -> Result<PathBuf, Stop> {
    let (mut path, rest) = start(base, target)?;
    for part in rest.split(is_separator) {
        match part {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            // Windows drops these endings, so the name it opens is another one.
            _ if part.ends_with(['.', ' ']) => return Err(Stop),
            _ => path.push(part),
        }
    }
    Ok(path)
}

/// Stops unless each name is a file name and nothing more.
fn plain_names<'a>(names: impl IntoIterator<Item = &'a [u8]>) -> Result<(), Stop> {
    for name in names {
        let name = std::str::from_utf8(name).map_err(|_| Stop)?;
        let is_plain = !name.is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(|c: char| c.is_control() || c == ':' || is_separator(c));
        if !is_plain {
            return Err(Stop);
        }
    }
    Ok(())
}

/// A one-line pointer file's text.
fn one_line(text: &[u8]) -> Result<&str, Stop> {
    let text = std::str::from_utf8(text).map_err(|_| Stop)?;
    Ok(text.trim_end_matches(['\n', '\r']))
}

/// The folders `~` may stand for, as git for Windows picks one.
fn homes() -> Result<Vec<String>, Stop> {
    let var = |name| std::env::var_os(name).map(|v| v.into_string().map_err(|_| Stop));
    if let Some(home) = var("HOME") {
        return Ok(vec![home?]);
    }
    let mut out = Vec::new();
    if let (Some(drive), Some(path)) = (var("HOMEDRIVE"), var("HOMEPATH")) {
        out.push(drive? + &path?);
    }
    if let Some(profile) = var("USERPROFILE") {
        out.push(profile?);
    }
    if out.is_empty() { Err(Stop) } else { Ok(out) }
}

/// The entries of an alternates file, cut as git cuts them.
fn alternates(text: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.first() {
        let line = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        let quoted = if *first == b'"' { unquote(rest) } else { None };
        let end = if let Some((entry, end)) = quoted {
            out.push(entry);
            end
        } else {
            if *first != b'#' {
                out.push(rest[..line].to_vec());
            }
            line
        };
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    out.retain(|entry| !entry.is_empty());
    out
}

/// A C-style quoted string at the start of `text`, and where it ends.
fn unquote(text: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    let mut at = 1;
    loop {
        let c = *text.get(at)?;
        at += 1;
        match c {
            b'"' => return Some((out, at)),
            b'\\' => {
                let c = *text.get(at)?;
                at += 1;
                out.push(match c {
                    b'a' => 7,
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'v' => 11,
                    b'\\' | b'"' => c,
                    b'0'..=b'3' => {
                        let digit = |i: usize| match text.get(i) {
                            Some(d @ b'0'..=b'7') => Some(d - b'0'),
                            _ => None,
                        };
                        let value = (c - b'0') * 64 + digit(at)? * 8 + digit(at + 1)?;
                        at += 2;
                        value
                    }
                    _ => return None,
                });
            }
            _ => out.push(c),
        }
    }
}
