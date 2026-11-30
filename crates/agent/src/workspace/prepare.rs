//! Making a chat's clone: the checks, a non-local single-branch clone with svapna's own config, the user's changes copied in, and the baseline commit (P2.2 W1 to W7, C1 to C6, N3, Y1, Y6, Y9, Y10).

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_protocol::{CopyReport, CopySkip, CopySkipReason, WorkspaceKind, WorkspaceState};
use svapna_store::{ChatId, CloneConfig, Store, WorkspaceRecord, rfc3339_utc};
use svapna_winsys::fsinfo;

use super::checks::{self, CheckoutInfo, check_folder, read_only_message};
use super::fsops::{
    TempFile, exists, first_link, is_link, prune_empty_parents, remove_entry, remove_under, retry,
    same_path, under,
};
use super::git::{At, CLONE_TIMEOUT, Call, Git, GitFail, WRITE_TIMEOUT};
use super::guard::config_text;
use super::{WorkspaceEnv, branch_name, resolve_identity};
use crate::cancel::CancelToken;
use crate::tools::paths::is_secret_name;

/// The copy's limit (C4).
const COPY_TIMEOUT: Duration = Duration::from_secs(600);

/// How many failed attempts leave a chat `failed` for good (W7).
pub const MAX_ATTEMPTS: u32 = 2;

/// How a preparation ended.
#[derive(Debug, Clone)]
pub enum Prepared {
    /// The record as written: `ready`, `readOnly` or `failed`.
    Done(Box<WorkspaceRecord>),
    /// Cancelled by a delete (X1); the partial folder is gone or recorded for deletion.
    Cancelled,
}

/// A failed step.
#[derive(Debug)]
pub(crate) enum Fail {
    /// A git call did not finish.
    Git(GitFail),
    /// Plain copy for the user.
    Msg(String),
}

impl Fail {
    fn message(self) -> String {
        match self {
            Self::Git(GitFail::Timeout) => "git timed out".to_owned(),
            Self::Git(e) => e.to_string(),
            Self::Msg(m) => m,
        }
    }
}

impl From<GitFail> for Fail {
    fn from(e: GitFail) -> Self {
        Self::Git(e)
    }
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Self {
        Self::Msg(e.to_string())
    }
}

fn require(out: &super::git::Out, what: &str) -> Result<(), Fail> {
    if out.ok {
        Ok(())
    } else {
        Err(Fail::Msg(format!("{what}: {}", out.first_error())))
    }
}

/// A clone being made.
struct Making<'a> {
    git: &'a Git,
    env: &'a WorkspaceEnv,
    root: PathBuf,
    cancel: &'a CancelToken,
}

impl Making<'_> {
    fn at(&self) -> At<'_> {
        At::Clone {
            root: &self.root,
            index: None,
        }
    }

    fn run(&self, args: &[&str], what: &str) -> Result<super::git::Out, Fail> {
        let out = self.git.run(
            self.at(),
            Call::new(args)
                .timeout(WRITE_TIMEOUT)
                .cancel(Some(self.cancel)),
        )?;
        require(&out, what)?;
        Ok(out)
    }
}

/// The real folder `%USERPROFILE%\svwt` as a final path, made if missing (Y10).
pub(crate) fn clones_root(env: &WorkspaceEnv) -> Result<PathBuf, String> {
    match fs::create_dir(&env.clones_root) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(format!("{} can't be made: {e}", env.clones_root.display())),
    }
    let info = fsinfo::entry_info(&env.clones_root)
        .map_err(|e| format!("{} can't be read: {e}", env.clones_root.display()))?;
    if !info.is_directory() || info.is_reparse_point() {
        return Err(format!(
            "{} is not a real folder",
            env.clones_root.display()
        ));
    }
    fsinfo::final_path(&env.clones_root)
        .map_err(|e| format!("{} can't be resolved: {e}", env.clones_root.display()))
}

/// The first free `<short>`, `<short>-2`, … under the clones folder (W2).
fn free_path(root: &Path, chat: &ChatId) -> PathBuf {
    let short = chat.short();
    let mut n = 1u32;
    loop {
        let name = if n == 1 {
            short.to_owned()
        } else {
            format!("{short}-{n}")
        };
        let path = root.join(name);
        if !exists(&path) {
            return path;
        }
        n += 1;
    }
}

/// Makes and checks the clone folder: a new real folder directly under the clones folder (Y10).
fn make_folder(root: &Path, path: &Path) -> Result<(), String> {
    fs::create_dir(path).map_err(|e| format!("{} can't be made: {e}", path.display()))?;
    let info = fsinfo::entry_info(path).map_err(|e| e.to_string())?;
    let final_path = fsinfo::final_path(path).map_err(|e| e.to_string())?;
    let parent_ok = final_path
        .parent()
        .is_some_and(|parent| same_path(parent, root));
    if !info.is_directory() || info.is_reparse_point() || !parent_ok {
        return Err(format!(
            "{} is not a real folder under svwt",
            path.display()
        ));
    }
    Ok(())
}

/// Clones the base commit's history only, then pins refs, config and excludes (W3, W4, W5, Y6, Y12).
#[expect(
    clippy::too_many_lines,
    reason = "one sequence of clone steps, each checked"
)]
fn make_clone(
    m: &Making<'_>,
    info: &CheckoutInfo,
    chat: &ChatId,
    exclude: &str,
) -> Result<(), Fail> {
    let root = &m.root;
    let root_arg = root.as_os_str().to_owned();
    if let Some(base) = &info.base {
        let mut args: Vec<std::ffi::OsString> = [
            "-c",
            "init.defaultBranch=svapna-clone",
            "clone",
            "--quiet",
            "--no-local",
            "--no-hardlinks",
            "--single-branch",
            "--no-tags",
            "--no-checkout",
            "--template=",
            "--ref-format=files",
            "--",
        ]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
        args.push(info.top_path.as_os_str().to_owned());
        args.push(root_arg);
        let out = m.git.run(
            At::Nowhere,
            Call::new(args)
                .timeout(CLONE_TIMEOUT)
                .cancel(Some(m.cancel)),
        )?;
        require(&out, "the clone failed")?;
        let tip = m.run(
            &["rev-parse", "-q", "--verify", "HEAD^{commit}"],
            "the clone has no HEAD",
        )?;
        if tip.text() != *base {
            return Err(Fail::Msg(
                "the checkout's HEAD moved while it was copied".to_owned(),
            ));
        }
    } else {
        let mut args: Vec<std::ffi::OsString> = [
            "-c",
            "init.defaultBranch=svapna-clone",
            "init",
            "--quiet",
            "--template=",
            "--ref-format=files",
        ]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
        if let Some(format) = &info.object_format {
            args.push(format!("--object-format={format}").into());
        }
        args.push("--".into());
        args.push(root_arg);
        let out = m
            .git
            .run(At::Nowhere, Call::new(args).cancel(Some(m.cancel)))?;
        require(&out, "git init failed")?;
    }
    let config = CloneConfig {
        autocrlf: info.autocrlf.clone(),
        eol: info.eol.clone(),
        object_format: info.object_format.clone(),
    };
    let dot_git = root.join(".git");
    fs::write(dot_git.join("config"), config_text(&config))?;
    fs::create_dir_all(dot_git.join("info"))?;
    fs::write(dot_git.join("info").join("exclude"), exclude)?;
    for leftover in ["logs", "info/attributes", "FETCH_HEAD", "description"] {
        remove_entry(&under(&dot_git, leftover))?;
    }
    let branch = format!("refs/heads/{}", branch_name(chat));
    if let Some(base) = &info.base {
        m.run(
            &["update-ref", "--no-deref", &branch, base],
            "the branch could not be made",
        )?;
    }
    m.run(&["symbolic-ref", "HEAD", &branch], "HEAD could not be set")?;
    let refs = m.run(
        &["for-each-ref", "--format=%(refname)"],
        "the refs could not be listed",
    )?;
    let mut commands = String::new();
    for name in refs.text().lines().map(str::trim) {
        if !name.is_empty() && name != branch {
            commands.push_str("option no-deref\ndelete ");
            commands.push_str(name);
            commands.push('\n');
        }
    }
    if !commands.is_empty() {
        let file = TempFile::new(&m.env.tmp(), commands.as_bytes())?;
        let out = m.git.run(
            m.at(),
            Call::new(["update-ref", "--stdin"])
                .stdin(file.path())
                .timeout(WRITE_TIMEOUT)
                .cancel(Some(m.cancel)),
        )?;
        require(&out, "the clone's other refs could not be removed")?;
    }
    let left = m.run(
        &["for-each-ref", "--format=%(refname)"],
        "the refs could not be listed",
    )?;
    let expected = if info.base.is_some() {
        branch.as_str()
    } else {
        ""
    };
    if left.text() != expected {
        return Err(Fail::Msg(
            "the clone holds refs other than its branch".to_owned(),
        ));
    }
    if info.base.is_some() {
        m.run(
            &["read-tree", "--reset", "-u", "HEAD"],
            "the clone could not be checked out",
        )?;
    }
    Ok(())
}

/// One porcelain v2 status entry of the checkout (C1).
enum Entry {
    /// Present in the working tree: copy it, unless a skip rule applies.
    Copy(String),
    /// Missing from the working tree: delete it in the clone.
    Delete(String),
    Skip(String, CopySkipReason),
}

fn parse_status(stdout: &[u8], top: &Path) -> Result<Vec<Entry>, Fail> {
    let mut out = Vec::new();
    let mut fields = stdout.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let Some(raw) = fields.next() {
        let line = String::from_utf8_lossy(raw).into_owned();
        let kind = line.chars().next().unwrap_or(' ');
        match kind {
            '?' => {
                let path = line.get(2..).unwrap_or_default().to_owned();
                if let Some(dir) = path.strip_suffix('/') {
                    out.push(Entry::Skip(dir.to_owned(), CopySkipReason::NestedRepo));
                } else {
                    out.push(Entry::Copy(path));
                }
            }
            '1' | '2' => {
                let parts: Vec<&str> = line.splitn(if kind == '1' { 9 } else { 10 }, ' ').collect();
                let Some(path) = parts.last().map(|p| (*p).to_owned()) else {
                    continue;
                };
                if kind == '2' {
                    fields.next();
                }
                let submodule = parts.get(1).is_some_and(|xy| xy.len() == 2)
                    && parts.iter().skip(3).take(3).any(|mode| *mode == "160000");
                if submodule {
                    out.push(Entry::Skip(path, CopySkipReason::Submodule));
                } else if exists(&under(top, &path)) {
                    out.push(Entry::Copy(path));
                } else {
                    out.push(Entry::Delete(path));
                }
            }
            'u' => return Err(Fail::Msg("the checkout has unmerged entries".to_owned())),
            _ => {}
        }
    }
    Ok(out)
}

/// Why a source file can't be copied, if a skip rule applies (C2, C3, Y3, Y5).
enum CopyOutcome {
    Copied(u64),
    Skipped(CopySkipReason),
}

/// Copies one file byte for byte, checking the opened handle so a swap after the check can't escape.
fn copy_file(src: &Path, dst: &Path) -> Result<CopyOutcome, Fail> {
    let info = match fsinfo::entry_info(src) {
        Ok(info) => info,
        Err(e) => return Err(Fail::Msg(format!("{}: {e}", src.display()))),
    };
    if is_link(info) {
        return Ok(CopyOutcome::Skipped(CopySkipReason::Link));
    }
    if info.is_directory() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::NestedRepo));
    }
    if info.is_online_only() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::OnlineOnly));
    }
    if info.is_hard_linked() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::HardLink));
    }
    let opened = match retry(false, || fsinfo::open(src, true)) {
        Ok(opened) => opened,
        Err(e) if super::fsops::is_locked(&e, false) => {
            return Ok(CopyOutcome::Skipped(CopySkipReason::Locked));
        }
        Err(e) => return Err(Fail::Msg(format!("{}: {e}", src.display()))),
    };
    if !same_path(&opened.final_path, src) || opened.info.is_reparse_point() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::Link));
    }
    if opened.info.is_hard_linked() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::HardLink));
    }
    if opened.info.is_online_only() {
        return Ok(CopyOutcome::Skipped(CopySkipReason::OnlineOnly));
    }
    let mut bytes = Vec::new();
    let mut file = opened.file;
    match retry(false, || file.read_to_end(&mut bytes)) {
        Ok(_) => {}
        Err(e) if super::fsops::is_locked(&e, false) => {
            return Ok(CopyOutcome::Skipped(CopySkipReason::Locked));
        }
        Err(e) => return Err(Fail::Msg(format!("{}: {e}", src.display()))),
    }
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut out = fs::File::create(dst)?;
    out.write_all(&bytes)?;
    Ok(CopyOutcome::Copied(
        u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    ))
}

/// Copies the checkout's changes against the base commit into the clone (C1 to C5); returns the report and the paths it changed.
fn copy_in(
    m: &Making<'_>,
    info: &CheckoutInfo,
    deadline: Instant,
) -> Result<(CopyReport, Vec<String>), Fail> {
    let top = &info.top_path;
    let status = m.git.run(
        At::Checkout(top),
        Call::new([
            "status",
            "--porcelain=v2",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--no-renames",
        ])
        .cancel(Some(m.cancel)),
    )?;
    require(&status, "the checkout's status could not be read")?;
    let head = m.git.read(
        At::Checkout(top),
        &["rev-parse", "-q", "--verify", "HEAD^{commit}"],
    )?;
    let now = (head.ok && !head.text().is_empty()).then(|| head.text());
    if now != info.base {
        return Err(Fail::Msg(
            "the checkout's HEAD moved while it was copied".to_owned(),
        ));
    }
    let entries = parse_status(&status.stdout, top)?;
    let mut report = CopyReport::default();
    let mut changed = Vec::new();
    let mut links: HashMap<String, Option<String>> = HashMap::new();
    let mut checkout_link = |rel: &str| -> Result<bool, Fail> {
        let parent = rel.rsplit_once('/').map_or("", |(p, _)| p).to_owned();
        if let Some(found) = links.get(&parent) {
            return Ok(found.is_some());
        }
        let found = first_link(top, &parent)?;
        let link = found.is_some();
        links.insert(parent, found);
        Ok(link)
    };
    let mut copies = Vec::new();
    for entry in entries {
        match entry {
            Entry::Skip(path, reason) => report.skipped.push(CopySkip { path, reason }),
            Entry::Delete(path) => {
                if checkout_link(&path)? {
                    report.skipped.push(CopySkip {
                        path,
                        reason: CopySkipReason::Link,
                    });
                } else if remove_under(&m.root, &path)? {
                    prune_empty_parents(&m.root, &path);
                    report.deleted += 1;
                    changed.push(path);
                }
            }
            Entry::Copy(path) => copies.push(path),
        }
    }
    for path in copies {
        if m.cancel.is_cancelled() {
            return Err(Fail::Msg("cancelled".to_owned()));
        }
        if Instant::now() > deadline {
            return Err(Fail::Msg(
                "copying the changes took more than 10 minutes".to_owned(),
            ));
        }
        let skip = |reason| CopySkip {
            path: path.clone(),
            reason,
        };
        if path.split('/').any(is_secret_name) {
            report.skipped.push(skip(CopySkipReason::Secret));
            continue;
        }
        if checkout_link(&path)? || first_link(&m.root, &path)?.is_some() {
            report.skipped.push(skip(CopySkipReason::Link));
            continue;
        }
        match copy_file(&under(top, &path), &under(&m.root, &path))? {
            CopyOutcome::Copied(bytes) => {
                report.copied += 1;
                report.bytes += bytes;
                changed.push(path);
            }
            CopyOutcome::Skipped(reason) => report.skipped.push(skip(reason)),
        }
    }
    Ok((report, changed))
}

/// Commits the copied changes as `svapna baseline` when the tree changed (C6, K3, M6); returns the baseline commit.
fn baseline(
    m: &Making<'_>,
    info: &CheckoutInfo,
    chat: &ChatId,
    changed: &[String],
    own_index: &Path,
) -> Result<Option<String>, Fail> {
    if changed.is_empty() {
        return Ok(info.base.clone());
    }
    let own = At::Clone {
        root: &m.root,
        index: Some(own_index),
    };
    let _ = fs::remove_file(own_index);
    let read = match &info.base {
        Some(base) => m.git.read(own, &["read-tree", base.as_str()])?,
        None => m.git.read(own, &["read-tree", "--empty"])?,
    };
    require(&read, "the index could not be read")?;
    let list = TempFile::nul_list(&m.env.tmp(), changed)?;
    let out = m.git.run(
        own,
        Call::new(["update-index", "--add", "--remove", "-z", "--stdin"])
            .stdin(list.path())
            .timeout(WRITE_TIMEOUT)
            .cancel(Some(m.cancel)),
    )?;
    require(&out, "the copied changes could not be staged")?;
    let tree = m.git.read(own, &["write-tree"])?;
    require(&tree, "the tree could not be written")?;
    let tree = tree.text();
    let base_tree = match &info.base {
        Some(base) => {
            let out = m
                .git
                .read(own, &["rev-parse", &format!("{base}^{{tree}}")])?;
            require(&out, "the base tree could not be read")?;
            Some(out.text())
        }
        None => None,
    };
    let unchanged = match &base_tree {
        Some(base_tree) => *base_tree == tree,
        None => m
            .git
            .read(own, &["ls-tree", "-z", &tree])?
            .stdout
            .is_empty(),
    };
    if unchanged {
        return Ok(info.base.clone());
    }
    let message = format!("svapna baseline\n\nsvapna-chat: {}\n", chat.as_str());
    let commit = commit_tree(
        m.git,
        own,
        &m.env.tmp(),
        &tree,
        info.base.as_deref(),
        &message,
        &info.identity,
    )?;
    let branch = format!("refs/heads/{}", branch_name(chat));
    m.run(
        &["update-ref", "--no-deref", &branch, &commit],
        "the branch could not be moved",
    )?;
    Ok(Some(commit))
}

/// Writes a commit object with the identity's environment, never signed and with no hooks (K3).
pub(crate) fn commit_tree(
    git: &Git,
    at: At<'_>,
    tmp: &Path,
    tree: &str,
    parent: Option<&str>,
    message: &str,
    identity: &svapna_store::GitIdentity,
) -> Result<String, Fail> {
    let ([an, ae, cn, ce], _) = resolve_identity(identity);
    let file = TempFile::new(tmp, message.as_bytes())?;
    let mut args = vec![
        "commit-tree".to_owned(),
        "--no-gpg-sign".to_owned(),
        tree.to_owned(),
    ];
    if let Some(parent) = parent {
        args.push("-p".to_owned());
        args.push(parent.to_owned());
    }
    args.push("-F".to_owned());
    args.push(file.path().to_string_lossy().into_owned());
    let out = git.run(
        at,
        Call::new(&args)
            .timeout(WRITE_TIMEOUT)
            .env("GIT_AUTHOR_NAME", an)
            .env("GIT_AUTHOR_EMAIL", ae)
            .env("GIT_COMMITTER_NAME", cn)
            .env("GIT_COMMITTER_EMAIL", ce),
    )?;
    require(&out, "the commit could not be written")?;
    Ok(out.text())
}

/// Points the clone's own index at the baseline and gives svapna's index the same content (G9).
fn sync_indexes(m: &Making<'_>, baseline: Option<&str>, own_index: &Path) -> Result<(), Fail> {
    let Some(baseline) = baseline else {
        return Ok(());
    };
    m.run(
        &["read-tree", "--reset", baseline],
        "the clone's index could not be updated",
    )?;
    // A fresh clone holds only svapna's files, so refreshing its stat data reads nothing outside it.
    let _ = m.git.run(
        m.at(),
        Call::new(["update-index", "-q", "--refresh"])
            .timeout(WRITE_TIMEOUT)
            .cancel(Some(m.cancel)),
    );
    fs::copy(m.root.join(".git").join("index"), own_index)?;
    Ok(())
}

/// Deletes a partial clone folder, recorded in `pending-delete.json` first so a crash is finished at the next start (W7, Y9, X3).
pub(crate) fn discard_folder(env: &WorkspaceEnv, store: &Store, path: &Path) {
    let shown = path.to_string_lossy().into_owned();
    if super::delete::validate_clone_folder(env, path).is_err() {
        return;
    }
    if let Err(e) = store.add_pending_delete(&shown) {
        tracing::warn!(error = %e, "a partial clone could not be recorded for deletion");
        return;
    }
    match remove_entry(path) {
        Ok(()) => {
            let _ = store.remove_pending_delete(&shown);
        }
        Err(e) => {
            tracing::warn!(error = %e, "a partial clone could not be deleted; it is deleted at the next start");
        }
    }
}

fn failed(mut record: WorkspaceRecord, message: &str) -> WorkspaceRecord {
    record.state = WorkspaceState::Failed;
    record.attempts += 1;
    record.path = None;
    record.message = Some(format!(
        "svapna couldn't make this chat's copy of the repo: {message}"
    ));
    record
}

/// Writes a record, logging a failure (the chat may have been deleted meanwhile).
fn save(store: &Store, chat: &ChatId, record: &WorkspaceRecord) {
    if let Err(e) = store.write_workspace(chat, record) {
        tracing::warn!(chat = %chat, error = %e, "the workspace record could not be written");
    }
}

/// Makes the chat's workspace: a read-only record, or a clone with the user's changes copied in; `on_path` sees the `preparing` record once the clone's path is chosen (W1, Y9). Blocking.
#[expect(
    clippy::too_many_lines,
    reason = "one sequence of steps, each with its own failure"
)]
pub fn prepare(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    folder: &Path,
    attempts: u32,
    cancel: &CancelToken,
    on_path: &mut dyn FnMut(&WorkspaceRecord),
) -> Prepared {
    let now = rfc3339_utc(store.clock().now());
    let git = env.runner();
    let _ = fs::create_dir_all(svapna_store::layout::no_hooks_dir(&env.home));
    let info = match check_folder(env, git.as_ref(), folder) {
        Ok(info) => info,
        Err(ro) => {
            let mut record =
                WorkspaceRecord::new(WorkspaceKind::ReadOnly, WorkspaceState::ReadOnly, now);
            record.reason = Some(ro.reason);
            record.message = Some(read_only_message(ro.reason).to_owned());
            record.git_version = ro.git_version;
            record.attempts = attempts;
            save(store, chat, &record);
            return Prepared::Done(Box::new(record));
        }
    };
    let Some(git) = git else {
        return Prepared::Done(Box::new(WorkspaceRecord::new(
            WorkspaceKind::ReadOnly,
            WorkspaceState::ReadOnly,
            now,
        )));
    };
    let mut record = WorkspaceRecord::new(WorkspaceKind::Clone, WorkspaceState::Preparing, now);
    record.checkout = Some(info.top.clone());
    record.start_folder = Some(info.start_folder.clone());
    record.source_branch.clone_from(&info.source_branch);
    record.base_commit.clone_from(&info.base);
    record.identity = Some(info.identity.clone());
    record.git_version = Some(info.version.clone());
    record.attempts = attempts;
    record.clone_config = Some(CloneConfig {
        autocrlf: info.autocrlf.clone(),
        eol: info.eol.clone(),
        object_format: info.object_format.clone(),
    });
    let exclude = checks::exclude_text(env, &git, &info);
    record.exclude = Some(exclude.clone());
    let root = match clones_root(env) {
        Ok(root) => root,
        Err(e) => {
            let record = failed(record, &e);
            save(store, chat, &record);
            return Prepared::Done(Box::new(record));
        }
    };
    let path = free_path(&root, chat);
    record.path = Some(path.to_string_lossy().into_owned());
    if let Err(e) = store.write_workspace(chat, &record) {
        tracing::warn!(chat = %chat, error = %e, "the preparing record could not be written");
        return if cancel.is_cancelled() {
            Prepared::Cancelled
        } else {
            let record = failed(record, &e.to_string());
            save(store, chat, &record);
            Prepared::Done(Box::new(record))
        };
    }
    on_path(&record);
    if let Err(e) = make_folder(&root, &path) {
        let record = failed(record, &e);
        save(store, chat, &record);
        return Prepared::Done(Box::new(record));
    }
    let making = Making {
        git: &git,
        env,
        root: path.clone(),
        cancel,
    };
    let own_index = svapna_store::layout::workspace_index_path(store.root(), chat);
    let deadline = Instant::now() + COPY_TIMEOUT;
    let made = make_clone(&making, &info, chat, &exclude)
        .and_then(|()| copy_in(&making, &info, deadline))
        .and_then(|(report, changed)| {
            let baseline = baseline(&making, &info, chat, &changed, &own_index)?;
            sync_indexes(&making, baseline.as_deref(), &own_index)?;
            Ok((report, baseline))
        });
    match made {
        Ok((report, baseline)) if !cancel.is_cancelled() => {
            record.state = WorkspaceState::Ready;
            record.report = Some(report);
            record.baseline_commit = baseline;
            if let Err(e) = store.write_workspace(chat, &record) {
                tracing::warn!(chat = %chat, error = %e, "the ready record could not be written");
                discard_folder(env, store, &path);
                return Prepared::Cancelled;
            }
            Prepared::Done(Box::new(record))
        }
        Ok(_) => {
            discard_folder(env, store, &path);
            Prepared::Cancelled
        }
        Err(fail) => {
            let record = failed(record, &fail.message());
            if !cancel.is_cancelled() {
                save(store, chat, &record);
            }
            discard_folder(env, store, &path);
            if cancel.is_cancelled() {
                Prepared::Cancelled
            } else {
                Prepared::Done(Box::new(record))
            }
        }
    }
}

#[expect(clippy::missing_errors_doc, reason = "the error carries git's message")]
/// N3: `git init` in the picked folder, as the user's own `git init` would run it (their config and template); P2.4 calls it after the user said yes.
pub fn init_repo(env: &WorkspaceEnv, folder: &Path) -> Result<(), super::WorkspaceError> {
    let git = env
        .runner()
        .ok_or(super::WorkspaceError::Git("git was not found".to_owned()))?;
    let out = git
        .read(At::Checkout(folder), &["init", "--quiet"])
        .map_err(|e| super::WorkspaceError::Git(e.to_string()))?;
    if out.ok {
        Ok(())
    } else {
        Err(super::WorkspaceError::Git(out.first_error()))
    }
}
