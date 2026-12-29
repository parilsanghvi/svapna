//! Making a chat's clone: the checks, a non-local single-branch clone with svapna's own config, the user's changes copied in, and the baseline commit (P2.2 W1 to W7, C1 to C6, N3, Y1, Y6, Y9, Y10).

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_protocol::{
    CopyReport, CopySkip, CopySkipReason, IgnoredCopyReport, InstallResult, ReadOnlyReason,
    WorkspaceKind, WorkspaceState,
};
use svapna_store::{ChatId, CloneConfig, Store, WorkspaceRecord, rfc3339_utc};
use svapna_winsys::fsinfo;

use super::checks::{self, CheckoutInfo, check_folder, read_only_message};
use super::fsops::{
    TempFile, exists, first_link, is_link, prune_empty_parents, remove_entry, remove_under, retry,
    same_path, under,
};
use super::git::{At, CLONE_TIMEOUT, Call, Git, GitFail, WRITE_TIMEOUT};
use super::guard::config_text;
use super::ignored::{IgnoredCopy, copy_ignored};
use super::install::{InstallServices, Job, Settled, install};
use super::{WorkspaceEnv, branch_name, resolve_identity};
use crate::cancel::CancelToken;
use crate::project_config::ProjectConfigView;
use crate::tools::paths::is_secret_name;

/// The copy's limit (C4).
const COPY_TIMEOUT: Duration = Duration::from_secs(600);

/// A file up to this size is copied through memory as before; a larger one streams through a temp file (perf Z6.6).
const IN_MEMORY_MAX: usize = 8 * 1024 * 1024;

/// The streamed copy's read and write size.
const COPY_CHUNK: usize = 64 * 1024;

/// The option of the one call that writes the copy's files (perf Z7.7).
const CHECKOUT_WORKERS: &str = "checkout.workers=4";

/// How many failed attempts leave a chat `failed` for good (W7).
pub const MAX_ATTEMPTS: u32 = 2;

/// How a preparation ended.
#[derive(Debug, Clone)]
pub enum Prepared {
    /// The record as written: `ready`, `readOnly` or `failed`.
    Done(Box<WorkspaceRecord>),
    /// Cancelled by a delete (X1), the partial folder gone or recorded for deletion; or cut off in its install by Quit, the clone left for the next start (O2 R2).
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
pub(super) struct Making<'a> {
    pub(super) git: &'a Git,
    pub(super) env: &'a WorkspaceEnv,
    pub(super) root: PathBuf,
    pub(super) cancel: &'a CancelToken,
}

impl Making<'_> {
    pub(super) fn at(&self) -> At<'_> {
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
pub(super) fn make_folder(root: &Path, path: &Path) -> Result<(), String> {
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
    let mut init: Vec<std::ffi::OsString> = [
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
        init.push(format!("--object-format={format}").into());
    }
    init.push("--".into());
    init.push(root.as_os_str().to_owned());
    let out = m
        .git
        .run(At::Nowhere, Call::new(init).cancel(Some(m.cancel)))?;
    require(&out, "git init failed")?;
    let branch = format!("refs/heads/{}", branch_name(chat));
    if info.base.is_some() {
        // W3: the checkout's HEAD fetched over git's non-local transport straight into svapna's branch; no remote, no tags, no tag objects (include-tag is off with --no-tags).
        let mut refspec = std::ffi::OsString::from("+HEAD:");
        refspec.push(&branch);
        let fetch: Vec<std::ffi::OsString> = vec![
            "fetch".into(),
            "--quiet".into(),
            "--no-tags".into(),
            "--no-write-fetch-head".into(),
            "--no-recurse-submodules".into(),
            "--no-auto-gc".into(),
            "--".into(),
            info.top_path.as_os_str().to_owned(),
            refspec,
        ];
        m.git.check_local(&info.top_path)?;
        let out = m.git.run(
            m.at(),
            Call::new(fetch)
                .timeout(CLONE_TIMEOUT)
                .cancel(Some(m.cancel)),
        )?;
        require(&out, "the clone failed")?;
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
    m.run(&["symbolic-ref", "HEAD", &branch], "HEAD could not be set")?;
    let refs = list_refs(m)?;
    if let Some(base) = &info.base
        && !refs.contains(&format!("{base} commit {branch}"))
    {
        return Err(Fail::Msg(
            "the checkout's HEAD moved while it was copied".to_owned(),
        ));
    }
    let mut commands = String::new();
    for name in refs.iter().map(|line| ref_name(line)) {
        if name != branch {
            commands.push_str("option no-deref\ndelete ");
            commands.push_str(name);
            commands.push('\n');
        }
    }
    let left = if commands.is_empty() {
        refs
    } else {
        let file = TempFile::new(&m.env.tmp(), commands.as_bytes())?;
        let out = m.git.run(
            m.at(),
            Call::new(["update-ref", "--stdin"])
                .stdin(file.path())
                .timeout(WRITE_TIMEOUT)
                .cancel(Some(m.cancel)),
        )?;
        require(&out, "the clone's other refs could not be removed")?;
        list_refs(m)?
    };
    let expected = info.base.as_ref().map(|_| branch.as_str());
    if !left.iter().map(|line| ref_name(line)).eq(expected) {
        return Err(Fail::Msg(
            "the clone holds refs other than its branch".to_owned(),
        ));
    }
    if info.base.is_some() {
        let mut checkout = Call::new(["read-tree", "--reset", "-u", "HEAD"])
            .timeout(WRITE_TIMEOUT)
            .cancel(Some(m.cancel));
        if !info.case_twins {
            checkout = checkout.config(CHECKOUT_WORKERS);
        }
        let out = m.git.run(m.at(), checkout)?;
        require(&out, "the clone could not be checked out")?;
    }
    Ok(())
}

/// The clone's refs, each as `<object id> <type> <name>` (perf Z7.3).
fn list_refs(m: &Making<'_>) -> Result<Vec<String>, Fail> {
    let out = m.run(
        &[
            "for-each-ref",
            "--format=%(objectname) %(objecttype) %(refname)",
        ],
        "the refs could not be listed",
    )?;
    Ok(out.text().lines().map(|l| l.trim().to_owned()).collect())
}

fn ref_name(line: &str) -> &str {
    line.rsplit(' ').next().unwrap_or(line)
}

/// One porcelain v2 status entry of the checkout (C1).
pub(super) enum Entry {
    /// Present in the working tree: copy it, unless a skip rule applies.
    Copy(String),
    /// Missing from the working tree: delete it in the clone.
    Delete(String),
    Skip(String, CopySkipReason),
}

/// Each parent folder's exact names, listed at most once in one `parse_status` call and keyed by the exact parent path; `None` when the listing failed (perf Z6.5).
type Listings = HashMap<OsString, Option<HashSet<String>>>;

pub(super) fn parse_status(stdout: &[u8], top: &Path) -> Result<Vec<Entry>, Fail> {
    let mut out = Vec::new();
    let mut listings = Listings::new();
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
                } else if file_as_spelled(top, &path, &mut listings) {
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

/// Whether `rel` is in the checkout as an entry that is not a folder, its last component spelled exactly so (a case-only rename leaves the old spelling resolvable on a case-insensitive disk).
fn file_as_spelled(top: &Path, rel: &str, listings: &mut Listings) -> bool {
    let path = under(top, rel);
    #[cfg(feature = "test-support")]
    crate::seams::status_count(|c| c.symlink_metadata += 1);
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return false;
    };
    if meta.is_dir() {
        return false;
    }
    let (Some(parent), Some(name)) = (path.parent(), rel.rsplit('/').next()) else {
        return false;
    };
    listings
        .entry(parent.as_os_str().to_os_string())
        .or_insert_with(|| names_in(parent))
        .as_ref()
        .is_some_and(|names| names.contains(name))
}

/// A folder's entry names exactly as listed; `None` when it can't be listed.
pub(super) fn names_in(folder: &Path) -> Option<HashSet<String>> {
    let names: Option<HashSet<String>> = fs::read_dir(folder).ok().map(|entries| {
        entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    });
    #[cfg(feature = "test-support")]
    crate::seams::status_count(|c| {
        c.listings += 1;
        if names.is_none() {
            c.failed_listings += 1;
        }
    });
    names
}

/// The first folder above `rel` in the checkout holding a `.git` entry of any kind: a nested repository (C2, G6).
pub(super) fn nested_above(
    top: &Path,
    rel: &str,
    cache: &mut HashMap<String, bool>,
) -> Option<String> {
    let parts: Vec<&str> = rel.split('/').collect();
    for depth in 1..parts.len() {
        let dir = parts[..depth].join("/");
        let nested = *cache
            .entry(dir.clone())
            .or_insert_with(|| fs::symlink_metadata(under(top, &dir).join(".git")).is_ok());
        if nested {
            return Some(dir);
        }
    }
    None
}

/// Staged submodule entries in the checkout's index, which status hides with `--ignore-submodules=all` (C2, C5).
fn staged_gitlinks(m: &Making<'_>, top: &Path) -> Result<Vec<String>, Fail> {
    let out = m.git.run(
        At::Checkout(top),
        Call::new(["ls-files", "-z", "--stage"]).cancel(Some(m.cancel)),
    )?;
    require(&out, "the checkout's index could not be listed")?;
    Ok(out
        .nul_list()
        .into_iter()
        .filter_map(|entry| {
            let (meta, path) = entry.split_once('\t')?;
            meta.starts_with("160000").then(|| path.to_owned())
        })
        .collect())
}

/// What copy-in did to the clone.
struct CopyIn {
    report: CopyReport,
    copied: Vec<String>,
    deleted: Vec<String>,
}

/// Why a source file can't be copied, if a skip rule applies (C2, C3, Y3, Y5).
pub(super) enum CopyOutcome {
    Copied(u64),
    Skipped(CopySkipReason),
}

/// What stops a copy between reads: a cancel, or the copy's deadline passing (C4).
#[derive(Clone, Copy)]
pub(super) struct Halt<'a> {
    pub(super) cancel: &'a CancelToken,
    pub(super) deadline: Instant,
}

impl Halt<'_> {
    pub(super) fn halted(self) -> bool {
        self.cancel.is_cancelled() || Instant::now() > self.deadline
    }

    fn check(self) -> Result<(), Fail> {
        if self.cancel.is_cancelled() {
            return Err(Fail::Msg("cancelled".to_owned()));
        }
        if Instant::now() > self.deadline {
            return Err(Fail::Msg(
                "copying the changes took more than 10 minutes".to_owned(),
            ));
        }
        Ok(())
    }
}

fn byte_count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Reads once into `buf`, a locked read retried as before unless the copy is halted meanwhile; `None` when it stayed locked.
fn read_chunk(
    file: &mut fs::File,
    buf: &mut [u8],
    src: &Path,
    halt: Halt<'_>,
) -> Result<Option<usize>, Fail> {
    let read = retry(false, || {
        if halt.halted() {
            return Err(io::Error::other("the copy was stopped"));
        }
        loop {
            match file.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                other => return other,
            }
        }
    });
    match read {
        Ok(n) => Ok(Some(n)),
        Err(e) => {
            halt.check()?;
            if super::fsops::is_locked(&e, false) {
                Ok(None)
            } else {
                Err(Fail::Msg(format!("{}: {e}", src.display())))
            }
        }
    }
}

/// A copy's temp file outside the clone's work tree, removed when dropped unless it was renamed over its destination (perf Z6.6).
struct CopyTemp {
    path: PathBuf,
    file: Option<fs::File>,
    #[cfg(feature = "test-support")]
    written: u64,
    renamed: bool,
}

impl CopyTemp {
    fn create(dir: &Path) -> io::Result<Self> {
        let path = dir.join(format!(
            "svapna-copy-{}-{}.tmp",
            std::process::id(),
            uuid::Uuid::now_v7().simple()
        ));
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let temp = Self {
            path,
            file: Some(file),
            #[cfg(feature = "test-support")]
            written: 0,
            renamed: false,
        };
        #[cfg(feature = "test-support")]
        crate::seams::copy_temp(&temp.path);
        Ok(temp)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        #[cfg(feature = "test-support")]
        if let Some(e) = crate::seams::copy_write_fault(self.written) {
            return Err(e);
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("the temp file is closed"))?;
        file.write_all(bytes)?;
        #[cfg(feature = "test-support")]
        {
            self.written += byte_count(bytes.len());
        }
        Ok(())
    }

    /// Closes the temp and renames it over `dst` with lock retries; an existing file's read-only attribute is cleared first and put back if the rename gives up.
    fn replace(mut self, dst: &Path, halt: Halt<'_>) -> Result<(), Fail> {
        drop(self.file.take());
        let kept = match fs::symlink_metadata(dst) {
            Ok(meta) if meta.is_file() && meta.permissions().readonly() => {
                let mut perms = meta.permissions();
                #[expect(
                    clippy::permissions_set_readonly_false,
                    reason = "Windows: clears the read-only attribute of the clone's file a copy replaces"
                )]
                perms.set_readonly(false);
                fs::set_permissions(dst, perms)?;
                Some(meta.permissions())
            }
            _ => None,
        };
        #[cfg(feature = "test-support")]
        let mut attempt = 0;
        let renamed = retry(true, || {
            if halt.halted() {
                return Err(io::Error::other("the copy was stopped"));
            }
            #[cfg(feature = "test-support")]
            {
                attempt += 1;
                if let Some(e) = crate::seams::copy_rename_fault(attempt) {
                    return Err(e);
                }
            }
            fs::rename(&self.path, dst)
        });
        match renamed {
            Ok(()) => {
                self.renamed = true;
                Ok(())
            }
            Err(e) => {
                if let Some(perms) = kept {
                    let _ = fs::set_permissions(dst, perms);
                }
                halt.check()?;
                Err(e.into())
            }
        }
    }
}

impl Drop for CopyTemp {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.renamed {
            let _ = retry(true, || match fs::remove_file(&self.path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            });
        }
    }
}

/// The clone folders one `copy_in` call has made, each made once (perf Z6.7).
pub(super) type MadeDirs = HashSet<PathBuf>;

/// Makes `dst`'s parent folder the first time this copy-in sees it, marking it only once made; a failure fails as before.
fn make_parent(dst: &Path, made: &mut MadeDirs) -> io::Result<()> {
    if let Some(dir) = dst.parent()
        && !made.contains(dir)
    {
        #[cfg(feature = "test-support")]
        {
            crate::seams::copy_count(|c| c.create_dir_all += 1);
            if let Some(e) = crate::seams::dir_create_fault(dir) {
                return Err(e);
            }
        }
        fs::create_dir_all(dir)?;
        #[cfg(feature = "test-support")]
        crate::seams::dir_marked(dir);
        made.insert(dir.to_path_buf());
    }
    Ok(())
}

/// Copies one file byte for byte, checking the opened handle so a swap after the check can't escape; up to 8 MiB through memory, a larger file streamed through a temp file in `temp_dir`, so the destination is untouched on any skip or failure (C3, perf Z6.6); with `limit`, always through the temp file, and a file over it is a `sizeCap` skip (O2 L2).
pub(super) fn copy_file(
    src: &Path,
    dst: &Path,
    temp_dir: &Path,
    made: &mut MadeDirs,
    limit: Option<u64>,
    halt: Halt<'_>,
) -> Result<CopyOutcome, Fail> {
    let over = |bytes: u64| limit.is_some_and(|limit| bytes > limit);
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
    if over(opened.info.size) {
        return Ok(CopyOutcome::Skipped(CopySkipReason::SizeCap));
    }
    let head_max = IN_MEMORY_MAX + 1;
    let sized = usize::try_from(opened.info.size).unwrap_or(usize::MAX);
    let mut head = Vec::with_capacity(sized.min(IN_MEMORY_MAX) + 1);
    let mut file = opened.file;
    while head.len() < head_max {
        halt.check()?;
        #[cfg(feature = "test-support")]
        crate::seams::copy_chunk(src, byte_count(head.len()));
        let filled = head.len();
        let end = (filled + COPY_CHUNK).min(head_max);
        if end > head.capacity() {
            head.reserve_exact((head.capacity() * 2).clamp(end, head_max) - filled);
        }
        head.resize(end, 0);
        let Some(n) = read_chunk(&mut file, &mut head[filled..], src, halt)? else {
            return Ok(CopyOutcome::Skipped(CopySkipReason::Locked));
        };
        head.truncate(filled + n);
        if over(byte_count(head.len())) {
            return Ok(CopyOutcome::Skipped(CopySkipReason::SizeCap));
        }
        if n == 0 && limit.is_some() {
            break;
        }
        if n == 0 {
            make_parent(dst, made)?;
            let mut out = fs::File::create(dst)?;
            out.write_all(&head)?;
            return Ok(CopyOutcome::Copied(byte_count(head.len())));
        }
    }
    let mut temp = CopyTemp::create(temp_dir)?;
    temp.write(&head)?;
    let mut copied = byte_count(head.len());
    drop(head);
    let mut chunk = vec![0; COPY_CHUNK];
    loop {
        halt.check()?;
        #[cfg(feature = "test-support")]
        crate::seams::copy_chunk(src, copied);
        let Some(n) = read_chunk(&mut file, &mut chunk, src, halt)? else {
            return Ok(CopyOutcome::Skipped(CopySkipReason::Locked));
        };
        if n == 0 {
            break;
        }
        copied += byte_count(n);
        if over(copied) {
            return Ok(CopyOutcome::Skipped(CopySkipReason::SizeCap));
        }
        temp.write(&chunk[..n])?;
    }
    drop(file);
    make_parent(dst, made)?;
    temp.replace(dst, halt)?;
    Ok(CopyOutcome::Copied(copied))
}

/// Copies the checkout's changes against the base commit into the clone (C1 to C5); returns the report and the paths it changed.
#[expect(
    clippy::too_many_lines,
    reason = "C1's entries and C2's skips in one pass"
)]
fn copy_in(m: &Making<'_>, info: &CheckoutInfo, deadline: Instant) -> Result<CopyIn, Fail> {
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
        .filter_drivers(&checks::driver_names(info))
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
    let mut entries = parse_status(&status.stdout, top)?;
    for path in staged_gitlinks(m, top)? {
        let listed = entries
            .iter()
            .any(|e| matches!(e, Entry::Skip(p, CopySkipReason::Submodule) if *p == path));
        if !listed {
            entries.push(Entry::Skip(path, CopySkipReason::Submodule));
        }
    }
    let mut report = CopyReport::default();
    let mut copied = Vec::new();
    let mut deleted = Vec::new();
    let mut nested: HashMap<String, bool> = HashMap::new();
    let mut nested_listed: std::collections::HashSet<String> = std::collections::HashSet::new();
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
    let halt = Halt {
        cancel: m.cancel,
        deadline,
    };
    let temp_dir = m.root.join(".git");
    let mut made = MadeDirs::new();
    let mut to_copy = Vec::new();
    for entry in entries {
        match entry {
            Entry::Skip(path, reason) => report.skipped.push(CopySkip::new(path, reason)),
            Entry::Delete(path) => {
                if checkout_link(&path)? {
                    report
                        .skipped
                        .push(CopySkip::new(path, CopySkipReason::Link));
                } else if remove_under(&m.root, &path)? {
                    prune_empty_parents(&m.root, &path);
                    report.deleted += 1;
                    deleted.push(path);
                }
            }
            Entry::Copy(path) => to_copy.push(path),
        }
    }
    for path in to_copy {
        halt.check()?;
        let skip = |reason| CopySkip::new(path.clone(), reason);
        if let Some(dir) = nested_above(top, &path, &mut nested) {
            if nested_listed.insert(dir.clone()) {
                report
                    .skipped
                    .push(CopySkip::new(dir, CopySkipReason::NestedRepo));
            }
            continue;
        }
        if path.split('/').any(is_secret_name) {
            report.skipped.push(skip(CopySkipReason::Secret));
            continue;
        }
        if checkout_link(&path)? || first_link(&m.root, &path)?.is_some() {
            report.skipped.push(skip(CopySkipReason::Link));
            continue;
        }
        match copy_file(
            &under(top, &path),
            &under(&m.root, &path),
            &temp_dir,
            &mut made,
            None,
            halt,
        )? {
            CopyOutcome::Copied(bytes) => {
                report.copied += 1;
                report.bytes += bytes;
                copied.push(path);
            }
            CopyOutcome::Skipped(reason) => report.skipped.push(skip(reason)),
        }
    }
    Ok(CopyIn {
        report,
        copied,
        deleted,
    })
}

/// Commits the copied changes as `svapna baseline` when the tree changed (C6, K3, M6); returns the baseline commit.
fn baseline(
    m: &Making<'_>,
    info: &CheckoutInfo,
    chat: &ChatId,
    copied: &CopyIn,
    own_index: &Path,
) -> Result<Option<String>, Fail> {
    if copied.copied.is_empty() && copied.deleted.is_empty() {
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
    // Deletions by name first, so a case-only rename's old spelling is removed though the disk still resolves it.
    for (paths, args) in [
        (
            &copied.deleted,
            &["update-index", "--force-remove", "-z", "--stdin"][..],
        ),
        (
            &copied.copied,
            &["update-index", "--add", "--remove", "-z", "--stdin"][..],
        ),
    ] {
        if paths.is_empty() {
            continue;
        }
        let list = TempFile::nul_list(&m.env.tmp(), paths)?;
        let out = m.git.run(
            own,
            Call::new(args)
                .stdin(list.path())
                .timeout(WRITE_TIMEOUT)
                .cancel(Some(m.cancel)),
        )?;
        require(&out, "the copied changes could not be staged")?;
    }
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

/// Y14 on Q24: a start folder nothing was copied into (an ignored or empty folder) is made empty in the clone.
fn make_start_folder(m: &Making<'_>, start: &str) -> Result<(), Fail> {
    if start.is_empty() {
        return Ok(());
    }
    if first_link(&m.root, start)?.is_some() {
        return Err(Fail::Msg("the start folder's path holds a link".to_owned()));
    }
    fs::create_dir_all(under(&m.root, start))?;
    Ok(())
}

/// Points the clone's own index at the baseline, unless the checkout just wrote that index, and gives svapna's index the same content (G9, perf Z7.4).
fn sync_indexes(
    m: &Making<'_>,
    baseline: Option<&str>,
    own_index: &Path,
    as_checked_out: bool,
) -> Result<(), Fail> {
    let Some(baseline) = baseline else {
        return Ok(());
    };
    if !as_checked_out {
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
    }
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

pub(super) fn failed(mut record: WorkspaceRecord, message: &str) -> WorkspaceRecord {
    record.state = WorkspaceState::Failed;
    record.attempts += 1;
    record.path = None;
    record.copied_items = None;
    record.report = None;
    record.baseline_commit = None;
    record.stage = None;
    record.config_hash = None;
    record.install_commit = None;
    record.message = Some(format!(
        "svapna couldn't make this chat's copy of the repo: {message}"
    ));
    record
}

/// Writes a record, logging a failure (the chat may have been deleted meanwhile).
pub(super) fn save(store: &Store, chat: &ChatId, record: &WorkspaceRecord) {
    if let Err(e) = store.write_workspace(chat, record) {
        tracing::warn!(chat = %chat, error = %e, "the workspace record could not be written");
    }
}

/// The copy's limit: C4's 10 minutes, or a test's own (Q29).
fn copy_timeout() -> Duration {
    #[cfg(feature = "test-support")]
    if let Some(timeout) = crate::seams::copy_timeout() {
        return timeout;
    }
    COPY_TIMEOUT
}

/// One diagnostics line for a preparation that used the project config, with no path and no command (O2 D5).
fn log_config_use(
    chat: &ChatId,
    ignored: Option<&IgnoredCopyReport>,
    install: Option<&InstallResult>,
) {
    if ignored.is_none() && install.is_none() {
        return;
    }
    let none = IgnoredCopyReport::default();
    let report = ignored.unwrap_or(&none);
    let left_out = |reason| report.skipped.iter().any(|skip| skip.reason == reason);
    tracing::info!(
        chat = %chat,
        install = ?install.map(|i| i.outcome),
        install_reason = ?install.and_then(|i| i.reason),
        files = report.copied,
        bytes = report.bytes,
        held = report.held,
        cap_skipped = report.cap_skipped,
        count_cap = left_out(CopySkipReason::CountCap),
        size_cap = left_out(CopySkipReason::SizeCap),
        timed_out = report.timed_out,
        list_failed = report.list_failed,
        "the project config was used for a clone"
    );
}

/// Reads the chat's project config when preparation needs it, never before (O2 L4, F1).
pub type ReadConfig<'a> = &'a dyn Fn() -> ProjectConfigView;

/// What one preparation is made from.
#[derive(Clone, Copy)]
pub struct PrepareRequest<'a> {
    /// The folder the user picked.
    pub folder: &'a Path,
    /// The attempts that have failed so far (W7).
    pub attempts: u32,
    /// Stops it (X1).
    pub cancel: &'a CancelToken,
    /// The project config's reader; `None` for a clone that takes nothing from the config (O2 F4).
    pub config: Option<ReadConfig<'a>>,
    /// What running the config's install takes; `None` runs none (O2 F4).
    pub install: Option<InstallServices<'a>>,
}

/// As [`prepare_clone`], taking nothing from the project config. Blocking.
pub fn prepare(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    folder: &Path,
    attempts: u32,
    cancel: &CancelToken,
    on_path: &mut dyn FnMut(&WorkspaceRecord),
) -> Prepared {
    let request = PrepareRequest {
        folder,
        attempts,
        cancel,
        config: None,
        install: None,
    };
    prepare_clone(env, store, chat, &request, on_path)
}

/// Whether the folder would get a clone by N1's checks, with nothing made or written (O7 G2). Blocking.
/// # Errors
/// The reason it would be read-only.
pub fn clone_check(env: &WorkspaceEnv, folder: &Path) -> Result<(), ReadOnlyReason> {
    let deadline = Instant::now() + WRITE_TIMEOUT;
    check_folder(
        env,
        env.runner().as_ref(),
        folder,
        None,
        None,
        deadline,
        false,
    )
    .map(|_| ())
    .map_err(|ro| ro.reason)
}

/// Makes the chat's workspace: a read-only record, or a clone with the user's changes and listed ignored files copied in and the project's install run; `on_path` sees the `preparing` record once the clone's path is chosen, and again when the install starts (W1, Y9; O2 F, I, J). Blocking.
pub fn prepare_clone(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    request: &PrepareRequest<'_>,
    on_path: &mut dyn FnMut(&WorkspaceRecord),
) -> Prepared {
    super::timed(
        chat,
        "prepare",
        || prepare_inner(env, store, chat, request, on_path),
        |prepared| match prepared {
            Prepared::Cancelled => "cancelled",
            Prepared::Done(record) => match record.state {
                WorkspaceState::Ready => "ready",
                WorkspaceState::ReadOnly => "readOnly",
                WorkspaceState::Failed => "failed",
                WorkspaceState::Preparing => "preparing",
                WorkspaceState::Damaged => "damaged",
            },
        },
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "one sequence of steps, each with its own failure"
)]
fn prepare_inner(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    request: &PrepareRequest<'_>,
    on_path: &mut dyn FnMut(&WorkspaceRecord),
) -> Prepared {
    let PrepareRequest {
        folder,
        attempts,
        cancel,
        config,
        install: services,
    } = *request;
    let now = rfc3339_utc(store.clock().now());
    let git = env.runner();
    let _ = fs::create_dir_all(svapna_store::layout::no_hooks_dir(&env.home));
    let checks_end = Instant::now() + WRITE_TIMEOUT;
    let info = match check_folder(
        env,
        git.as_ref(),
        folder,
        None,
        Some(cancel),
        checks_end,
        false,
    ) {
        Ok(info) => info,
        Err(_) if cancel.is_cancelled() => return Prepared::Cancelled,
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
    let exclude = match checks::exclude_text(env, &git, &info) {
        Ok(exclude) => exclude,
        Err(e) => {
            let record = failed(record, &e.to_string());
            save(store, chat, &record);
            return Prepared::Done(Box::new(record));
        }
    };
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
    let deadline = Instant::now() + copy_timeout();
    let mut ignored_report = None;
    let made = make_clone(&making, &info, chat, &exclude)
        .and_then(|()| copy_in(&making, &info, deadline))
        .and_then(|copied| {
            let view = config.map(|read| read());
            let ignored = match &view {
                Some(view) => copy_ignored(&making, store, &info, view, &copied.copied, deadline)?,
                None => IgnoredCopy::default(),
            };
            ignored_report.clone_from(&ignored.report);
            if !ignored.items.is_empty() {
                record.copied_items = Some(ignored.items);
                store
                    .write_workspace(chat, &record)
                    .map_err(|e| Fail::Msg(e.to_string()))?;
            }
            make_start_folder(&making, &info.start_folder)?;
            let baseline = baseline(&making, &info, chat, &copied, &own_index)?;
            let as_checked_out =
                copied.copied.is_empty() && copied.deleted.is_empty() && !ignored.wrote;
            let mut report = copied.report;
            report.ignored = ignored.report;
            sync_indexes(&making, baseline.as_deref(), &own_index, as_checked_out)?;
            Ok((report, baseline, view))
        });
    let settled = match made {
        Ok(_) if cancel.is_cancelled() => Settled::Cancelled,
        Ok((report, baseline, view)) => {
            record.report = Some(report);
            record.baseline_commit = baseline;
            let job = Job {
                env,
                store,
                chat,
                cancel: Some(cancel),
            };
            if let (Some(view), Some(services)) = (&view, &services) {
                install(job, services, view, record, on_path)
            } else {
                record.state = WorkspaceState::Ready;
                Settled::Kept(record)
            }
        }
        Err(fail) => Settled::Failed(record, fail.message()),
    };
    let ran = match &settled {
        Settled::Kept(record) | Settled::Failed(record, _) => record.install.as_ref(),
        Settled::Cancelled | Settled::CutOff => None,
    };
    log_config_use(chat, ignored_report.as_ref(), ran);
    match settled {
        Settled::CutOff => Prepared::Cancelled,
        Settled::Kept(record) if !cancel.is_cancelled() => {
            if let Err(e) = store.write_workspace(chat, &record) {
                tracing::warn!(chat = %chat, error = %e, "the ready record could not be written");
                discard_folder(env, store, &path);
                return Prepared::Cancelled;
            }
            Prepared::Done(Box::new(record))
        }
        Settled::Failed(record, why) if !cancel.is_cancelled() => {
            let record = failed(record, &why);
            save(store, chat, &record);
            discard_folder(env, store, &path);
            Prepared::Done(Box::new(record))
        }
        Settled::Kept(_) | Settled::Failed(..) | Settled::Cancelled => {
            discard_folder(env, store, &path);
            Prepared::Cancelled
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
