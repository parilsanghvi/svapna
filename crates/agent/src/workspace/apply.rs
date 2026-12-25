//! One bring-back's change against the user's checkout (P2.8 G1 to G7, W1, Q4, Q5): the checks that hold it whatever is chosen, the patch, and the backups.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use serde_json::{Value, json};
use svapna_protocol::{BranchAt, BringBackClash, BringBackHeldReason, ReadOnlyReason};
use svapna_winsys::fsinfo;

use super::branch::{self, ChatBranch};
use super::checks::{
    CheckoutInfo, ConfigEntries, DRIVERS, check_folder, driver_names, path_value, unless_stopped,
};
use super::commit::{InClone, PATCH_DIFF};
use super::fsops::{TempFile, is_within, same_path, under};
use super::git::{At, Call, Git, GitFail, WRITE_TIMEOUT};
use super::{WorkspaceEnv, WorkspaceError};
use crate::cancel::CancelToken;

/// How a path changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Added,
    Modified,
    Deleted,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
        }
    }
}

/// A file's size and last-write time, in nanoseconds since 1970 (W1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stat {
    len: u64,
    pub(crate) mtime: u64,
}

impl Stat {
    pub(super) fn of(meta: &fs::Metadata) -> Self {
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
        Self {
            len: meta.len(),
            mtime,
        }
    }
}

/// One touched path: its preimage and postimage blobs, and the checkout file's stat once looked at. In a [`Plan`], `kind` and `before` are those of the user's file, which a choice can make differ from the change's own (#304 V1).
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub(crate) path: String,
    pub(crate) kind: Kind,
    pub(crate) before: Option<String>,
    pub(crate) after: Option<String>,
    pub(crate) stat: Option<Stat>,
    /// The git mode of the preimage, else of the postimage.
    pub(crate) mode: String,
}

impl Change {
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "path": self.path,
            "status": self.kind.as_str(),
            "before": self.before,
            "after": self.after,
            "size": self.stat.map(|s| s.len),
            "mtime": self.stat.map(|s| s.mtime),
        })
    }

    pub(crate) fn from_json(value: &Value) -> Option<Self> {
        let text = |k: &str| value.get(k).and_then(Value::as_str).map(str::to_owned);
        let kind = match value.get("status").and_then(Value::as_str)? {
            "added" => Kind::Added,
            "deleted" => Kind::Deleted,
            _ => Kind::Modified,
        };
        let stat = value
            .get("size")
            .and_then(Value::as_u64)
            .zip(value.get("mtime").and_then(Value::as_u64))
            .map(|(len, mtime)| Stat { len, mtime });
        Some(Self {
            path: text("path")?,
            kind,
            before: text("before"),
            after: text("after"),
            stat,
            mode: String::new(),
        })
    }
}

/// A change that passed every check no choice can settle (#304 S2).
#[derive(Debug)]
pub(crate) struct Checked {
    pub(crate) top: PathBuf,
    /// The branch and commit the checkout is at (catch-up B7).
    pub(crate) folder: BranchAt,
    /// The checkout's object folder, which a linked worktree shares with its repo.
    pub(crate) objects: PathBuf,
    /// The tree the change starts from.
    pub(crate) from: String,
    /// The commit it ends at.
    pub(crate) to: String,
    /// Every path of the change, in path order, as the change itself has it.
    pub(crate) changes: Vec<Change>,
    /// The checkout's filter drivers from this bring-back's config read (I187 H6).
    pub(crate) drivers: Vec<String>,
}

/// What to write, ready to back up.
#[derive(Debug)]
pub(crate) struct Plan {
    pub(crate) top: PathBuf,
    /// The paths to write, in path order.
    pub(crate) changes: Vec<Change>,
    /// Folders the write makes for added files, `/`-separated, outermost first; removed again on a restore.
    pub(crate) created: Vec<String>,
    pub(crate) patch: Option<TempFile>,
    /// A patch that makes the change's own preimages of the overruled files, when any has one (#304 V2).
    pub(crate) bases: Option<TempFile>,
    /// The paths where svapna's version goes in place of the user's own (#304 V1).
    pub(crate) overruled: HashSet<String>,
    /// The checkout's filter drivers from this bring-back's config read (I187 H6).
    pub(crate) drivers: Vec<String>,
}

/// Why a change is held before anything is written.
#[derive(Debug)]
pub(crate) struct Hold {
    pub(crate) reason: BringBackHeldReason,
    pub(crate) paths: Vec<String>,
    pub(crate) detail: Option<String>,
    /// For `clash` (#304 C2).
    pub(crate) clash: Option<Clashes>,
    /// For `otherBranch`: where the folder is, and the chat's branch (catch-up B5).
    pub(crate) branches: Option<Box<(BranchAt, BranchAt)>>,
    /// For `otherBranch`: the folder's repo has no such chat's branch any more.
    pub(crate) branch_gone: bool,
}

/// The files to choose a version of (#304 C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clashes {
    pub(crate) list: Vec<BringBackClash>,
    pub(crate) total: u32,
    pub(crate) others: u32,
}

pub(super) fn hold(reason: BringBackHeldReason, paths: Vec<String>) -> Hold {
    Hold {
        reason,
        paths,
        detail: None,
        clash: None,
        branches: None,
        branch_gone: false,
    }
}

/// The hold for work of another branch than the folder's (catch-up B5).
fn hold_other_branch(git: &Git, top: &Path, folder: BranchAt, chat: &ChatBranch) -> Hold {
    Hold {
        branches: Some(Box::new((folder, chat.at.clone()))),
        branch_gone: chat.is_gone(git, top).unwrap_or(false),
        ..hold(BringBackHeldReason::OtherBranch, Vec::new())
    }
}

/// Where the folder is, or the hold when that isn't the chat's branch or can't be told (catch-up B5).
pub(super) fn on_branch(git: &Git, top: &Path, chat: &ChatBranch) -> Result<BranchAt, Hold> {
    if_on_branch(git, top, branch::read(git, top), chat)
}

fn if_on_branch(
    git: &Git,
    top: &Path,
    place: Result<Option<BranchAt>, GitFail>,
    chat: &ChatBranch,
) -> Result<BranchAt, Hold> {
    match place {
        Ok(Some(folder)) if chat.is(&folder) => Ok(folder),
        Ok(Some(folder)) => Err(hold_other_branch(git, top, folder, chat)),
        Ok(None) => Err(hold_not_ready("git couldn't say which branch it is on")),
        Err(_) => Err(hold_not_local()),
    }
}

/// G1's hold, with why the checkout can't take the change.
fn hold_not_ready(detail: &str) -> Hold {
    Hold {
        detail: Some(detail.to_owned()),
        ..hold(BringBackHeldReason::CheckoutNotReady, Vec::new())
    }
}

/// The hold for a checkout whose git data turned out not to be all local.
pub(super) fn hold_not_local() -> Hold {
    hold_not_ready(not_ready(ReadOnlyReason::NotLocal))
}

/// G1's reasons as the held line's plain copy.
fn not_ready(reason: ReadOnlyReason) -> &'static str {
    match reason {
        ReadOnlyReason::NotGit => "it isn't a git repo any more",
        ReadOnlyReason::GitMissing => "git wasn't found",
        ReadOnlyReason::NotLocal => "this project's git data leads somewhere svapna doesn't follow",
        ReadOnlyReason::GitRefused => "git refused it",
        ReadOnlyReason::GitTooOld => "git is older than 2.45.2",
        ReadOnlyReason::MidOperation => {
            "a merge, rebase, cherry-pick or revert is in progress there"
        }
        ReadOnlyReason::Submodules => "it uses submodules",
        ReadOnlyReason::Filters => "it uses Git LFS or other filters",
        ReadOnlyReason::ShallowOrPartial => "it is a shallow or partial clone",
        ReadOnlyReason::InsideClones => "it is inside a svapna chat's copy of a repo",
        ReadOnlyReason::SafeDirectoryOnly => "git trusts it only through safe.directory",
        ReadOnlyReason::UnsupportedRepo => "it is a bare repo or inside a .git folder",
    }
}

/// Why G1 failed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Problem {
    /// The failed check, when it is one of P2.2 N1's.
    pub(super) reason: Option<ReadOnlyReason>,
    pub(super) detail: &'static str,
}

impl From<&'static str> for Problem {
    fn from(detail: &'static str) -> Self {
        Self {
            reason: None,
            detail,
        }
    }
}

/// What the folder's checks need from an operation, so they can run beside one that changes it.
#[derive(Debug)]
pub(super) struct Asker<'a> {
    env: &'a WorkspaceEnv,
    git: Git,
    version: String,
    cancel: Option<&'a CancelToken>,
    deadline: Instant,
    /// Whether the checks may run reads side by side.
    together: bool,
}

impl<'a> Asker<'a> {
    pub(super) fn of(op: &InClone<'a>, together: bool) -> Self {
        Self {
            env: op.env,
            git: op.git.clone(),
            version: op.version.clone(),
            cancel: op.cancel,
            deadline: op.deadline,
            together,
        }
    }
}

/// [`Asker::problem`] for an operation that does nothing meanwhile.
pub(super) fn checkout_problem(op: &InClone<'_>, top: &Path) -> Result<CheckoutInfo, Problem> {
    Asker::of(op, false).problem(top)
}

impl Asker<'_> {
    /// G1: P2.2 N1's checks again with the operation's git version, plus a bisect in progress and a `.git` that is a file or a link; the checkout's facts when none fails.
    pub(super) fn problem(&self, top: &Path) -> Result<CheckoutInfo, Problem> {
        let checked = check_folder(
            self.env,
            Some(&self.git),
            top,
            Some(&self.version),
            self.cancel,
            self.deadline,
            self.together,
        );
        let info = match checked {
            Ok(info) => info,
            Err(ro) => {
                return Err(Problem {
                    reason: Some(ro.reason),
                    detail: not_ready(ro.reason),
                });
            }
        };
        let same_top = match (fsinfo::final_path(&info.top_path), fsinfo::final_path(top)) {
            (Ok(a), Ok(b)) => same_path(&a, &b),
            _ => false,
        };
        if !same_top {
            return Err("it is no longer the top folder of its repo".into());
        }
        let dot_git = top.join(".git");
        match fsinfo::entry_info(&dot_git) {
            Ok(i) if i.is_directory() && !i.is_reparse_point() => {}
            _ => return Err("its .git folder is a link or points elsewhere".into()),
        }
        if fs::symlink_metadata(dot_git.join("BISECT_LOG")).is_ok() {
            return Err("a bisect is in progress there".into());
        }
        Ok(info)
    }
}

/// One raw entry of the change: old mode, new mode, old blob, new blob, path.
type RawEntry = (String, String, String, String, String);

fn raw_entries(op: &InClone<'_>, from: &str, to: &str) -> Result<Vec<RawEntry>, WorkspaceError> {
    let fields = op
        .must(
            op.at(),
            Call::new([
                "diff-tree",
                "-r",
                "-z",
                "--raw",
                "--no-renames",
                "--full-index",
                from,
                to,
            ]),
            "the change could not be listed",
        )?
        .nul_list();
    let mut out = Vec::new();
    for pair in fields.chunks(2) {
        let [meta, path] = pair else { continue };
        let parts: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        let [old_mode, new_mode, old, new, _status] = parts[..] else {
            continue;
        };
        out.push((
            old_mode.to_owned(),
            new_mode.to_owned(),
            old.to_owned(),
            new.to_owned(),
            path.clone(),
        ));
    }
    Ok(out)
}

fn is_zero(id: &str) -> bool {
    id.bytes().all(|b| b == b'0')
}

/// A path component as Windows resolves it: trailing dots and spaces dropped.
pub(super) fn component(c: &str) -> String {
    c.trim_end_matches(['.', ' ']).to_lowercase()
}

fn is_dot_git(c: &str) -> bool {
    matches!(component(c).as_str(), ".git" | "git~1")
}

/// G7: a path tools may run, by name at any depth, or under `core.hooksPath`.
fn is_risky(path: &str, hooks: Option<&str>) -> bool {
    let parts: Vec<String> = path.split('/').map(component).collect();
    let Some((last, folders)) = parts.split_last() else {
        return false;
    };
    if folders.iter().any(|c| c == ".githooks" || c == ".husky") {
        return true;
    }
    if last == ".envrc" {
        return true;
    }
    if folders.last().is_some_and(|c| c == ".vscode")
        && (last == "tasks.json" || last == "launch.json")
    {
        return true;
    }
    if let Some(prefix) = hooks {
        if prefix.is_empty() {
            return true;
        }
        let lower = parts.join("/");
        return lower == prefix || lower.starts_with(&format!("{prefix}/"));
    }
    false
}

/// Of `paths`, those G7 names, with the checkout's `core.hooksPath` as it is now; the fixed names alone when it can't be read (O6 I2).
pub(super) fn risky_paths<'p>(
    git: Option<&Git>,
    checkout: Option<&Path>,
    paths: impl IntoIterator<Item = &'p str>,
) -> Vec<String> {
    let hooks = git
        .zip(checkout)
        .and_then(|(git, top)| hooks_prefix(git, top, None).ok().flatten());
    paths
        .into_iter()
        .filter(|path| is_risky(path, hooks.as_deref()))
        .map(str::to_owned)
        .collect()
}

/// The checkout's `core.hooksPath` as a lower-cased `/`-separated path inside it, if it names one.
fn hooks_prefix(
    git: &Git,
    top: &Path,
    config: Option<&ConfigEntries>,
) -> Result<Option<String>, GitFail> {
    let named = path_value(git, top, config, "core.hooksPath")?;
    Ok(named.and_then(|text| prefix_in(&text, top)))
}

fn prefix_in(text: &str, top: &Path) -> Option<String> {
    let named = PathBuf::from(text.replace('/', "\\"));
    let abs = if named.is_absolute() {
        named
    } else {
        top.join(named)
    };
    let mut clean = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other),
        }
    }
    if !is_within(&clean, top) {
        return None;
    }
    let depth = top.components().count();
    let rel: Vec<String> = clean
        .components()
        .skip(depth)
        .map(|c| component(&c.as_os_str().to_string_lossy()))
        .collect();
    // A hooksPath of the top folder itself makes every path risky.
    Some(rel.join("/"))
}

/// The checkout's configured filter drivers and diff drivers with a textconv or command, lower-cased (Q4).
pub(super) fn drivers(info: &CheckoutInfo) -> (HashSet<String>, HashSet<String>) {
    let mut filters = HashSet::new();
    let mut diffs = HashSet::new();
    for (key, _) in info.config.matching(DRIVERS) {
        let lower = key.to_lowercase();
        let (section, rest) = lower.split_once('.').unwrap_or(("", ""));
        let Some((name, field)) = rest.rsplit_once('.') else {
            continue;
        };
        match (section, field) {
            ("filter", "clean" | "smudge" | "process") => {
                filters.insert(name.to_owned());
            }
            ("diff", "textconv" | "command") => {
                diffs.insert(name.to_owned());
            }
            _ => {}
        }
    }
    (filters, diffs)
}

/// Q4: an attributes text naming LFS, a configured filter driver, or a diff driver with a textconv.
pub(super) fn names_driver(text: &str, filters: &HashSet<String>, diffs: &HashSet<String>) -> bool {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .flat_map(str::split_whitespace)
        .any(|token| {
            let Some((key, value)) = token.split_once('=') else {
                return false;
            };
            let value = value.to_lowercase();
            match key.trim_start_matches(['-', '!']) {
                "filter" => value == "lfs" || filters.contains(&value),
                "diff" => value == "lfs" || diffs.contains(&value),
                "merge" => value == "lfs",
                _ => false,
            }
        })
}

/// G4: whether a component of `rel` under `top` is a reparse point; a missing component ends the check.
fn through_reparse(top: &Path, rel: &str) -> bool {
    let mut path = top.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        path.push(part);
        match fsinfo::entry_info(&path) {
            Ok(info) if info.is_reparse_point() => return true,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return false,
            Err(_) => return true,
        }
    }
    false
}

/// G3: whether a file or folder of the name exists, in any letter case.
pub(super) fn added_exists(top: &Path, rel: &str) -> bool {
    let path = under(top, rel);
    if fs::symlink_metadata(&path).is_ok() {
        return true;
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let name = name.to_string_lossy().to_lowercase();
    fs::read_dir(parent).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().to_lowercase() == name)
    })
}

/// What the user agreed to of G7's risky paths; never `.git`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Consent<'a> {
    /// Nothing.
    None,
    /// Any of them: "Bring back now".
    All,
    /// Those a review card showed (O6 A3b).
    Paths(&'a [String]),
}

impl Consent<'_> {
    fn covers(&self, path: &str) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Paths(paths) => paths.iter().any(|p| p == path),
        }
    }
}

/// G1, the branch (catch-up B5), G4 to G7 and Q4 on the change from `from` to `to`; `consent` lets G7's risky paths through but never `.git`.
#[expect(
    clippy::too_many_lines,
    reason = "the checks in their order, each a few lines"
)]
pub(crate) fn check(
    op: &InClone<'_>,
    top: &Path,
    chat: &ChatBranch,
    from: Option<&str>,
    to: &str,
    consent: Consent<'_>,
) -> Result<Result<Checked, Hold>, WorkspaceError> {
    let info = match checkout_problem(op, top) {
        Ok(info) => info,
        Err(problem) => {
            return Ok(Err(hold_not_ready(problem.detail)));
        }
    };
    let folder = match if_on_branch(&op.git, top, branch::read_or(&op.git, &info), chat) {
        Ok(folder) => folder,
        Err(hold) => return Ok(Err(hold)),
    };
    let from = match from {
        Some(f) => f.to_owned(),
        None => op.tree_of(None)?,
    };
    let entries = raw_entries(op, &from, to)?;
    let mut changes = Vec::new();
    let mut unsupported = Vec::new();
    for (old_mode, new_mode, old, new, path) in &entries {
        let special = |m: &str| m == "120000" || m == "160000";
        if special(old_mode) || special(new_mode) {
            unsupported.push(path.clone());
            continue;
        }
        let kind = match (is_zero(old), is_zero(new)) {
            (true, _) => Kind::Added,
            (_, true) => Kind::Deleted,
            _ => Kind::Modified,
        };
        changes.push(Change {
            path: path.clone(),
            kind,
            before: (!is_zero(old)).then(|| old.clone()),
            after: (!is_zero(new)).then(|| new.clone()),
            stat: None,
            mode: if is_zero(old) { new_mode } else { old_mode }.clone(),
        });
    }
    // G5: a case-only rename, or two paths that differ only in case, can't be written as plain edits on a case-insensitive disk.
    let mut seen: HashSet<String> = HashSet::new();
    for c in &changes {
        if !seen.insert(c.path.to_lowercase()) {
            unsupported.extend(
                changes
                    .iter()
                    .filter(|o| o.path.to_lowercase() == c.path.to_lowercase())
                    .map(|o| o.path.clone()),
            );
        }
    }
    let (filters, diffs) = drivers(&info);
    for c in &changes {
        let name = c.path.rsplit('/').next().unwrap_or(&c.path);
        let Some(after) = &c.after else { continue };
        if component(name) != ".gitattributes" {
            continue;
        }
        let blob = op.must(
            op.at(),
            Call::new(["cat-file", "blob", after]),
            "an attributes file could not be read",
        )?;
        if names_driver(&String::from_utf8_lossy(&blob.stdout), &filters, &diffs) {
            unsupported.push(c.path.clone());
        }
    }
    if !unsupported.is_empty() {
        unsupported.sort();
        unsupported.dedup();
        return Ok(Err(hold(
            BringBackHeldReason::UnsupportedChange,
            unsupported,
        )));
    }
    let dot_git: Vec<String> = changes
        .iter()
        .filter(|c| c.path.split('/').any(is_dot_git))
        .map(|c| c.path.clone())
        .collect();
    if !dot_git.is_empty() {
        return Ok(Err(hold(BringBackHeldReason::RiskyPath, dot_git)));
    }
    if consent != Consent::All {
        let Ok(hooks) = hooks_prefix(&op.git, top, info.paths.as_ref()) else {
            return Ok(Err(hold_not_local()));
        };
        let risky: Vec<String> = changes
            .iter()
            .filter(|c| is_risky(&c.path, hooks.as_deref()) && !consent.covers(&c.path))
            .map(|c| c.path.clone())
            .collect();
        if !risky.is_empty() {
            return Ok(Err(hold(BringBackHeldReason::RiskyPath, risky)));
        }
    }
    let links: Vec<String> = changes
        .iter()
        .filter(|c| through_reparse(top, &c.path))
        .map(|c| c.path.clone())
        .collect();
    if !links.is_empty() {
        return Ok(Err(hold(BringBackHeldReason::Link, links)));
    }
    Ok(Ok(Checked {
        top: top.to_path_buf(),
        folder,
        objects: info.common_dir.join("objects"),
        from,
        to: to.to_owned(),
        changes,
        drivers: driver_names(&info),
    }))
}

/// The change from one tree to another as a patch, by K7's options.
pub(super) fn patch_between(
    op: &InClone<'_>,
    from: &str,
    to: &str,
) -> Result<TempFile, WorkspaceError> {
    let patch = TempFile::new(&op.env.tmp(), b"").map_err(|e| WorkspaceError::Io(e.to_string()))?;
    let mut args = vec!["diff-tree"];
    args.extend(PATCH_DIFF);
    args.extend(["--full-index", from, to]);
    op.must(
        op.at(),
        Call::new(&args).stdout(patch.path()),
        "the change could not be made",
    )?;
    Ok(patch)
}

pub(crate) fn backup_file(backup: &Path, rel: &str) -> PathBuf {
    under(&backup.join("files"), rel)
}

/// Copies `src` to `dst`; the stat the copy was made at, `None` when the file changed during the copy or isn't a file.
fn copy_file(src: &Path, dst: &Path) -> io::Result<Option<Stat>> {
    let mut file = fs::File::open(src)?;
    let before = file.metadata()?;
    if !before.is_file() {
        return Ok(None);
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = fs::File::create(dst)?;
    let copied = io::copy(&mut file, &mut out)?;
    out.sync_all()?;
    drop(file);
    let stat = Stat::of(&before);
    let after = Stat::of(&fs::symlink_metadata(src)?);
    Ok((after == stat && copied == stat.len).then_some(stat))
}

/// The blob id `file` would get at repo path `rel` in the checkout, with its own config and attributes (G2, Q5).
pub(crate) fn hash(
    git: &Git,
    top: &Path,
    drivers: &[String],
    rel: &str,
    file: &Path,
) -> Result<Option<String>, GitFail> {
    hash_at(git, At::Checkout(top), drivers, rel, file)
}

/// As [`hash`], from wherever `at` runs.
pub(crate) fn hash_at(
    git: &Git,
    at: At<'_>,
    drivers: &[String],
    rel: &str,
    file: &Path,
) -> Result<Option<String>, GitFail> {
    let mut path = std::ffi::OsString::from("--path=");
    path.push(rel);
    let out = unless_stopped(
        git.run(
            at,
            Call::new([
                std::ffi::OsString::from("hash-object"),
                path,
                "--".into(),
                file.as_os_str().to_owned(),
            ])
            .filter_drivers(drivers)
            .timeout(WRITE_TIMEOUT),
        ),
    )?;
    Ok(out.filter(|o| o.ok).map(|o| o.text()))
}

/// G2: each file the write replaces or removes copied to the backup and its copy matched against what was looked at; the paths that differ by now, if any.
pub(crate) fn back_up(
    op: &InClone<'_>,
    plan: &mut Plan,
    backup: &Path,
) -> Result<Result<Vec<String>, Hold>, WorkspaceError> {
    fs::create_dir_all(backup.join("files")).map_err(|e| WorkspaceError::Io(e.to_string()))?;
    let mut moved = Vec::new();
    for c in plan.changes.iter_mut().filter(|c| c.kind != Kind::Added) {
        let copy = backup_file(backup, &c.path);
        let Ok(Some(stat)) = copy_file(&under(&plan.top, &c.path), &copy) else {
            moved.push(c.path.clone());
            continue;
        };
        let Ok(id) = hash(&op.git, &plan.top, &plan.drivers, &c.path, &copy) else {
            return Ok(Err(hold_not_local()));
        };
        if id != c.before {
            moved.push(c.path.clone());
            continue;
        }
        c.stat = Some(stat);
    }
    Ok(Ok(moved))
}

/// W1's last look: the paths whose file no longer has its size and last-write time, or whose free name was taken.
pub(crate) fn restat(plan: &Plan) -> Vec<String> {
    let removed: Vec<&str> = plan
        .changes
        .iter()
        .filter(|c| c.kind == Kind::Deleted)
        .map(|c| c.path.as_str())
        .collect();
    plan.changes
        .iter()
        .filter(|c| {
            if c.kind == Kind::Added {
                let becomes_file = removed.iter().any(|p| is_below(p, &c.path));
                return !becomes_file && added_exists(&plan.top, &c.path);
            }
            let now = fs::symlink_metadata(under(&plan.top, &c.path))
                .ok()
                .map(|m| Stat::of(&m));
            now.is_none() || now != c.stat
        })
        .map(|c| c.path.clone())
        .collect()
}

/// Whether `path` lies under the folder `folder`, letter case ignored.
pub(super) fn is_below(path: &str, folder: &str) -> bool {
    let (path, folder) = (path.to_lowercase(), folder.to_lowercase());
    path.strip_prefix(&folder)
        .is_some_and(|rest| rest.starts_with('/'))
}
