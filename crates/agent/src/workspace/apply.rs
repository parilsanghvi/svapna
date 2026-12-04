//! One bring-back's change against the user's checkout (P2.8 G1 to G7, W1, W2, Q2, Q4, Q5): the checks, the backups and exact-preimage hashes, `git apply`, the verify, and the restore.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};
use svapna_protocol::{BringBackHeldReason, ReadOnlyReason};
use svapna_winsys::fsinfo;

use super::checks::check_folder;
use super::commit::{InClone, PATCH_DIFF};
use super::fsops::{TempFile, is_within, remove_entry, same_path, under};
use super::git::{At, Call, Git, WRITE_TIMEOUT};
use super::{WorkspaceEnv, WorkspaceError};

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
    mtime: u64,
}

impl Stat {
    fn of(meta: &fs::Metadata) -> Self {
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

/// One touched path: its preimage and postimage blobs, and the checkout file's stat once backed up.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub(crate) path: String,
    pub(crate) kind: Kind,
    pub(crate) before: Option<String>,
    pub(crate) after: Option<String>,
    stat: Option<Stat>,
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
        })
    }
}

/// A change that passed G1 to G7, ready to back up and write.
#[derive(Debug)]
pub(crate) struct Plan {
    pub(crate) top: PathBuf,
    pub(crate) changes: Vec<Change>,
    /// Folders the write makes for added files, `/`-separated, outermost first; removed again on a restore.
    pub(crate) created: Vec<String>,
    pub(crate) patch: Option<TempFile>,
}

/// Why a change is held before anything is written.
#[derive(Debug)]
pub(crate) struct Hold {
    pub(crate) reason: BringBackHeldReason,
    pub(crate) paths: Vec<String>,
    pub(crate) detail: Option<String>,
}

fn hold(reason: BringBackHeldReason, paths: Vec<String>) -> Hold {
    Hold {
        reason,
        paths,
        detail: None,
    }
}

/// G1's reasons as the held line's plain copy.
fn not_ready(reason: ReadOnlyReason) -> &'static str {
    match reason {
        ReadOnlyReason::NotGit => "it isn't a git repo any more",
        ReadOnlyReason::GitMissing => "git wasn't found",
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

/// G1: P2.2 N1's checks again, plus a bisect in progress and a `.git` that is a file or a link.
fn checkout_problem(env: &WorkspaceEnv, git: &Git, top: &Path) -> Option<&'static str> {
    let info = match check_folder(env, Some(git), top) {
        Ok(info) => info,
        Err(ro) => return Some(not_ready(ro.reason)),
    };
    let same_top = match (fsinfo::final_path(&info.top_path), fsinfo::final_path(top)) {
        (Ok(a), Ok(b)) => same_path(&a, &b),
        _ => false,
    };
    if !same_top {
        return Some("it is no longer the top folder of its repo");
    }
    let dot_git = top.join(".git");
    match fsinfo::entry_info(&dot_git) {
        Ok(i) if i.is_directory() && !i.is_reparse_point() => {}
        _ => return Some("its .git folder is a link or points elsewhere"),
    }
    if fs::symlink_metadata(dot_git.join("BISECT_LOG")).is_ok() {
        return Some("a bisect is in progress there");
    }
    None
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
fn component(c: &str) -> String {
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

/// The checkout's `core.hooksPath` as a lower-cased `/`-separated path inside it, if it names one.
fn hooks_prefix(git: &Git, top: &Path) -> Option<String> {
    let out = git
        .read(
            At::Checkout(top),
            &["config", "--path", "--get", "core.hooksPath"],
        )
        .ok()
        .filter(|o| o.ok)?;
    let text = out.text();
    if text.is_empty() {
        return None;
    }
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
fn drivers(git: &Git, top: &Path) -> (HashSet<String>, HashSet<String>) {
    let mut filters = HashSet::new();
    let mut diffs = HashSet::new();
    let Ok(out) = git.read(
        At::Checkout(top),
        &["config", "--get-regexp", r"^(filter|diff)\."],
    ) else {
        return (filters, diffs);
    };
    for line in out.text().lines() {
        let Some(key) = line.split_whitespace().next() else {
            continue;
        };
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
fn names_driver(text: &str, filters: &HashSet<String>, diffs: &HashSet<String>) -> bool {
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
fn added_exists(top: &Path, rel: &str) -> bool {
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

/// G1 to G7 on the change from `from` to `to`; `consent` is the user's click, which lets G7's risky paths through but never `.git`.
#[expect(
    clippy::too_many_lines,
    reason = "the checks in their order, each a few lines"
)]
pub(crate) fn check(
    op: &InClone<'_>,
    top: &Path,
    from: Option<&str>,
    to: &str,
    consent: bool,
) -> Result<Result<Plan, Hold>, WorkspaceError> {
    if let Some(detail) = checkout_problem(op.env, &op.git, top) {
        return Ok(Err(Hold {
            reason: BringBackHeldReason::CheckoutNotReady,
            paths: Vec::new(),
            detail: Some(detail.to_owned()),
        }));
    }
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
    let (filters, diffs) = drivers(&op.git, top);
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
    if !consent {
        let hooks = hooks_prefix(&op.git, top);
        let risky: Vec<String> = changes
            .iter()
            .filter(|c| is_risky(&c.path, hooks.as_deref()))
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
    let exists: Vec<String> = changes
        .iter()
        .filter(|c| c.kind == Kind::Added && added_exists(top, &c.path))
        .map(|c| c.path.clone())
        .collect();
    if !exists.is_empty() {
        return Ok(Err(hold(BringBackHeldReason::AddedExists, exists)));
    }
    let mut created: Vec<String> = Vec::new();
    for c in changes.iter().filter(|c| c.kind == Kind::Added) {
        let parts: Vec<&str> = c.path.split('/').collect();
        for depth in 1..parts.len() {
            let folder = parts[..depth].join("/");
            if !created.contains(&folder) && fs::symlink_metadata(under(top, &folder)).is_err() {
                created.push(folder);
            }
        }
    }
    let patch = TempFile::new(&op.env.tmp(), b"").map_err(|e| WorkspaceError::Io(e.to_string()))?;
    let mut args = vec!["diff-tree".to_owned()];
    args.extend(PATCH_DIFF.iter().map(|a| (*a).to_owned()));
    args.push("--full-index".to_owned());
    args.push(from);
    args.push(to.to_owned());
    op.must(
        op.at(),
        Call::new(&args).stdout(patch.path()),
        "the change could not be made",
    )?;
    Ok(Ok(Plan {
        top: top.to_path_buf(),
        changes,
        created,
        patch: Some(patch),
    }))
}

fn backup_file(backup: &Path, rel: &str) -> PathBuf {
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
fn hash(git: &Git, top: &Path, rel: &str, file: &Path) -> Option<String> {
    let mut path = std::ffi::OsString::from("--path=");
    path.push(rel);
    let out = git
        .run(
            At::Checkout(top),
            Call::new([
                std::ffi::OsString::from("hash-object"),
                path,
                "--".into(),
                file.as_os_str().to_owned(),
            ])
            .timeout(WRITE_TIMEOUT),
        )
        .ok()
        .filter(|o| o.ok)?;
    Some(out.text())
}

/// G2: each modified or deleted file copied to the backup and its copy hashed against the preimage; the paths that differ, if any.
pub(crate) fn back_up(
    op: &InClone<'_>,
    mut plan: Plan,
    backup: &Path,
) -> Result<Result<Plan, Vec<String>>, WorkspaceError> {
    fs::create_dir_all(backup.join("files")).map_err(|e| WorkspaceError::Io(e.to_string()))?;
    let mut changed = Vec::new();
    for c in plan.changes.iter_mut().filter(|c| c.kind != Kind::Added) {
        let copy = backup_file(backup, &c.path);
        let Ok(Some(stat)) = copy_file(&under(&plan.top, &c.path), &copy) else {
            changed.push(c.path.clone());
            continue;
        };
        if hash(&op.git, &plan.top, &c.path, &copy) != c.before {
            changed.push(c.path.clone());
            continue;
        }
        c.stat = Some(stat);
    }
    if !changed.is_empty() {
        return Ok(Err(changed));
    }
    Ok(Ok(plan))
}

/// W1's last look: each backed-up file still has its size and last-write time, and each added path is still free.
pub(crate) fn restat(plan: &Plan) -> Option<(BringBackHeldReason, Vec<String>)> {
    let mut changed = Vec::new();
    let mut exists = Vec::new();
    for c in &plan.changes {
        if c.kind == Kind::Added {
            if added_exists(&plan.top, &c.path) {
                exists.push(c.path.clone());
            }
            continue;
        }
        let now = fs::symlink_metadata(under(&plan.top, &c.path))
            .ok()
            .map(|m| Stat::of(&m));
        if now.is_none() || now != c.stat {
            changed.push(c.path.clone());
        }
    }
    if !changed.is_empty() {
        return Some((BringBackHeldReason::ChangedSince, changed));
    }
    (!exists.is_empty()).then_some((BringBackHeldReason::AddedExists, exists))
}

/// W1, W2: `git apply` in the checkout with its own config, then every touched path checked against its postimage.
pub(crate) fn write(op: &InClone<'_>, plan: &Plan) -> Result<(), String> {
    let patch = plan
        .patch
        .as_ref()
        .ok_or_else(|| "the change was not made".to_owned())?
        .path();
    let out = op
        .git
        .run(
            At::Checkout(&plan.top),
            Call::new([
                std::ffi::OsString::from("apply"),
                "--whitespace=nowarn".into(),
                "--".into(),
                patch.as_os_str().to_owned(),
            ])
            .timeout(WRITE_TIMEOUT),
        )
        .map_err(|e| e.to_string())?;
    if !out.ok {
        return Err(out.first_error());
    }
    if verify_with(&op.git, plan) {
        Ok(())
    } else {
        Err("a written file does not hold the change".to_owned())
    }
}

/// W2: each added or modified path holds its postimage, each deleted path is gone.
pub(crate) fn verify_with(git: &Git, plan: &Plan) -> bool {
    plan.changes.iter().all(|c| {
        let path = under(&plan.top, &c.path);
        match &c.after {
            None => fs::symlink_metadata(&path).is_err(),
            Some(after) => {
                fs::symlink_metadata(&path).is_ok_and(|m| m.is_file())
                    && hash(git, &plan.top, &c.path, &path).as_deref() == Some(after.as_str())
            }
        }
    })
}

/// The checkout's current branch; `None` when detached (G6).
pub(crate) fn branch_with(git: &Git, top: &Path) -> Option<String> {
    git.read(
        At::Checkout(top),
        &["symbolic-ref", "-q", "--short", "HEAD"],
    )
    .ok()
    .filter(|o| o.ok && !o.text().is_empty())
    .map(|o| o.text())
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }
    let (Ok(mut fa), Ok(mut fb)) = (fs::File::open(a), fs::File::open(b)) else {
        return false;
    };
    let mut ba = vec![0u8; 64 * 1024];
    let mut bb = vec![0u8; 64 * 1024];
    loop {
        let Ok(n) = fa.read(&mut ba) else {
            return false;
        };
        if n == 0 {
            return true;
        }
        if fb.read_exact(&mut bb[..n]).is_err() || ba[..n] != bb[..n] {
            return false;
        }
    }
}

/// W2, W5, Q2: every touched path put back from its backup; a file holding neither the preimage nor the postimage is saved next to the backups first. Answers the saved copies' folder, if any.
pub(crate) fn restore_with(git: &Git, plan: &Plan, backup: &Path) -> Option<String> {
    let saved_dir = backup.join("current");
    let mut saved = false;
    for c in &plan.changes {
        let path = under(&plan.top, &c.path);
        let copy = backup_file(backup, &c.path);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                if c.kind != Kind::Added && same_bytes(&path, &copy) {
                    continue;
                }
                let is_post = c.after.is_some() && hash(git, &plan.top, &c.path, &path) == c.after;
                if !is_post {
                    let keep = under(&saved_dir, &c.path);
                    let kept = keep
                        .parent()
                        .map_or(Ok(()), fs::create_dir_all)
                        .and_then(|()| fs::copy(&path, &keep).map(|_| ()));
                    if let Err(e) = kept {
                        tracing::warn!(path = %c.path, error = %e, "a changed file could not be saved, so it is left as it is");
                        continue;
                    }
                    saved = true;
                }
            }
            Ok(_) => {
                tracing::warn!(path = %c.path, "a folder stands where svapna wrote a file; it is left as it is");
                continue;
            }
            Err(_) if c.kind == Kind::Added => continue,
            Err(_) => {}
        }
        let put_back = if c.kind == Kind::Added {
            remove_entry(&path)
        } else {
            put_back(&copy, &path, c.stat)
        };
        if let Err(e) = put_back {
            tracing::warn!(path = %c.path, error = %e, "a file could not be put back from its backup");
        }
    }
    for folder in plan.created.iter().rev() {
        let dir = under(&plan.top, folder);
        if fsinfo::entry_info(&dir).is_ok_and(|i| i.is_directory() && !i.is_reparse_point()) {
            let _ = fs::remove_dir(&dir);
        }
    }
    saved.then(|| saved_dir.to_string_lossy().into_owned())
}

fn put_back(copy: &Path, path: &Path, stat: Option<Stat>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(copy, path)?;
    if let Some(stat) = stat {
        let when = UNIX_EPOCH + std::time::Duration::from_nanos(stat.mtime);
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .and_then(|f| f.set_modified(when))?;
    }
    Ok(())
}
