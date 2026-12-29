//! The task commit and discard, as library operations P2.5 calls: always from svapna's records, never from the clone's HEAD (P2.2 K1 to K7, D1, D2, G4 to G9, Y2 to Y5, Y11, Y13).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, GitIdentity, Store, WorkspaceRecord};
use svapna_winsys::fsinfo;

use super::checks::read_identity;
use super::fsops::{TempFile, exists, is_link, prune_empty_parents, remove_under, under};
use super::git::{At, Call, Git, GitFail, Out, WRITE_TIMEOUT};
use super::guard::{check_git_dir, owned_intact, restore_owned};
use super::prepare::{Fail, commit_tree};
use super::walk::{Tracked, Walk, walk};
use super::{
    ChangeStatus, ChangedPath, CommitResult, DiscardResult, SkipKind, SkippedPath, TaskFlag,
    WorkspaceEnv, WorkspaceError, branch_name, clone_root, resolve_identity,
};
use crate::cancel::CancelToken;

/// K7's diff options, the same on both sides of a patch-id comparison.
pub(crate) const PATCH_DIFF: [&str; 12] = [
    "-p",
    "--binary",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "-U3",
    "--inter-hunk-context=0",
    "--diff-algorithm=myers",
    "--indent-heuristic",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// The longest exclusion list passed on a command line.
const MAX_EXCLUDE_ARGS: usize = 24_000;

/// One operation in a clone: its runner, record and limits.
pub(crate) struct InClone<'a> {
    pub(crate) git: Git,
    pub(crate) env: &'a WorkspaceEnv,
    pub(crate) store: &'a Store,
    pub(crate) chat: &'a ChatId,
    pub(crate) record: WorkspaceRecord,
    pub(crate) root: PathBuf,
    pub(crate) own_index: PathBuf,
    pub(crate) deadline: Instant,
    pub(crate) flags: Vec<TaskFlag>,
    /// The operation's one `git --version` text (perf Z2.1).
    pub(crate) version: String,
    /// Kills a call in flight; cleared once the branch is about to move (P2.5 C6, Y13).
    pub(crate) cancel: Option<&'a CancelToken>,
    /// Whether the caller holds the chat's claim; without it nothing is restored or marked `damaged`.
    claimed: bool,
}

/// What [`InClone::stage`] made: the tree, what it left out, and the start's tree (perf Z2.5).
#[derive(Debug, Clone)]
pub(crate) struct Staged {
    pub(crate) tree: String,
    pub(crate) skipped: Vec<SkippedPath>,
    pub(crate) start_tree: String,
    /// The changes from the start's tree to `tree`, when the comparison that looked for links already gave them (perf Z2.6).
    changes: Option<Vec<ChangedPath>>,
}

/// One `diff-tree -r -z --raw --no-renames` entry: its `:<old mode> <new mode> <old> <new> <status>` field and its path.
pub(super) type RawLine = (String, String);

fn raw_lines(fields: &[String]) -> Vec<RawLine> {
    fields
        .chunks(2)
        .filter_map(|pair| match pair {
            [meta, path] => Some((meta.clone(), path.clone())),
            _ => None,
        })
        .collect()
}

/// New link (120000) or submodule (160000) entries the tree would hold, which K1 never commits.
fn special_entries(raw: &[RawLine]) -> Vec<(String, String)> {
    raw.iter()
        .filter_map(|(meta, path)| {
            let new_mode = meta.trim_start_matches(':').split(' ').nth(1).unwrap_or("");
            (new_mode == "120000" || new_mode == "160000")
                .then(|| (path.clone(), new_mode.to_owned()))
        })
        .collect()
}

/// The changed paths of a comparison, by its status letters (K4).
pub(super) fn changed_paths(raw: &[RawLine]) -> Vec<ChangedPath> {
    raw.iter()
        .filter_map(|(meta, path)| {
            let status = match meta.rsplit(' ').next()?.chars().next()? {
                'A' => ChangeStatus::Added,
                'D' => ChangeStatus::Deleted,
                'T' => ChangeStatus::TypeChanged,
                _ => ChangeStatus::Modified,
            };
            Some(ChangedPath {
                path: path.clone(),
                status,
            })
        })
        .collect()
}

/// The changed paths of a comparison, kept by status.
#[derive(Debug, Clone, Default)]
pub(super) struct ChangedPaths(Vec<ChangedPath>);

impl ChangedPaths {
    pub(super) fn of(raw: &[RawLine]) -> Self {
        Self(changed_paths(raw))
    }

    fn only(&self, keep: impl Fn(ChangeStatus) -> bool) -> Vec<String> {
        let kept = self.0.iter().filter(|c| keep(c.status));
        kept.map(|c| c.path.clone()).collect()
    }

    pub(super) fn with(&self, status: ChangeStatus) -> Vec<String> {
        self.only(|s| s == status)
    }

    /// The paths that have a file after the change.
    pub(super) fn others(&self) -> Vec<String> {
        self.only(|s| s != ChangeStatus::Deleted)
    }

    /// The paths that have a file before and after it.
    pub(super) fn modified(&self) -> Vec<String> {
        self.only(|s| !matches!(s, ChangeStatus::Added | ChangeStatus::Deleted))
    }
}

/// The lock git holds while it writes `index`.
fn lock_of(index: &Path) -> PathBuf {
    let mut lock = index.as_os_str().to_owned();
    lock.push(".lock");
    PathBuf::from(lock)
}

fn git_error(e: GitFail, flags: &[TaskFlag]) -> WorkspaceError {
    match e {
        GitFail::Timeout => WorkspaceError::Timeout {
            flags: flags.to_vec(),
        },
        GitFail::Cancelled => WorkspaceError::Cancelled,
        other => WorkspaceError::Git(other.to_string()),
    }
}

pub(super) fn io_error(e: &std::io::Error) -> WorkspaceError {
    WorkspaceError::Io(e.to_string())
}

impl<'a> InClone<'a> {
    /// Opens a ready clone's record (S1).
    pub(crate) fn open(
        env: &'a WorkspaceEnv,
        store: &'a Store,
        chat: &'a ChatId,
    ) -> Result<Self, WorkspaceError> {
        let record = store.read_workspace(chat)?.ok_or(WorkspaceError::NoClone)?;
        Self::of(env, store, chat, record)
    }

    /// As [`Self::open`], for a read that holds no claim on the chat (O6 K4).
    pub(super) fn look(
        env: &'a WorkspaceEnv,
        store: &'a Store,
        chat: &'a ChatId,
    ) -> Result<Self, WorkspaceError> {
        let record = store.read_workspace(chat)?.ok_or(WorkspaceError::NoClone)?;
        Self::with(env, store, chat, record, false)
    }

    /// As [`Self::open`], for a ready record the store may not hold yet (O2 C).
    pub(crate) fn of(
        env: &'a WorkspaceEnv,
        store: &'a Store,
        chat: &'a ChatId,
        record: WorkspaceRecord,
    ) -> Result<Self, WorkspaceError> {
        Self::with(env, store, chat, record, true)
    }

    fn with(
        env: &'a WorkspaceEnv,
        store: &'a Store,
        chat: &'a ChatId,
        record: WorkspaceRecord,
        claimed: bool,
    ) -> Result<Self, WorkspaceError> {
        let git = env.runner().ok_or(WorkspaceError::NoClone)?;
        let root = clone_root(&record)
            .map(Path::to_path_buf)
            .ok_or(WorkspaceError::NoClone)?;
        if record.state == WorkspaceState::Damaged {
            return Err(WorkspaceError::Damaged {
                reason: record.message.clone().unwrap_or_default(),
                flags: vec![TaskFlag::GitDirCheckFailed],
                record: Box::new(record),
            });
        }
        if record.state != WorkspaceState::Ready || record.clone_config.is_none() {
            return Err(WorkspaceError::NoClone);
        }
        // G8, Y14 on Q38: a git that became too old refuses the operation without damaging the workspace.
        let version = match super::checks::git_version(&git) {
            Some(v) if super::checks::new_enough(&v) => v,
            Some(v) => {
                return Err(WorkspaceError::Git(format!(
                    "svapna needs git 2.45.2 or later; this is {v}"
                )));
            }
            None => return Err(WorkspaceError::Git("git could not be run".to_owned())),
        };
        let mut op = Self {
            git,
            env,
            store,
            chat,
            record,
            root,
            own_index: svapna_store::layout::workspace_index_path(store.root(), chat),
            deadline: Instant::now() + WRITE_TIMEOUT,
            flags: Vec::new(),
            version,
            cancel: None,
            claimed,
        };
        // Y10: the recorded path must be a real folder directly under a real svwt before anything reads or writes there.
        if let Err(why) = super::delete::validate_clone_folder(env, &op.root) {
            return Err(op.damage(format!(
                "the clone folder failed svapna's path check: {why}"
            )));
        }
        Ok(op)
    }

    /// Every harness call in the clone uses svapna's own index, so the agent's `.git/index` never matters (G9).
    pub(crate) fn at(&self) -> At<'_> {
        self.own()
    }

    fn own(&self) -> At<'_> {
        At::Clone {
            root: &self.root,
            index: Some(&self.own_index),
        }
    }

    pub(super) fn left(&self) -> Duration {
        self.deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1))
    }

    pub(crate) fn call(&self, at: At<'_>, call: Call<'_>) -> Result<Out, WorkspaceError> {
        let limit = self.left();
        let ran = self.git.run(at, call.timeout(limit).cancel(self.cancel));
        if matches!(ran, Err(GitFail::Cancelled)) {
            // A killed git can leave its lock on svapna's index, which would fail every later commit.
            let _ = std::fs::remove_file(lock_of(&self.own_index));
        }
        ran.map_err(|e| git_error(e, &self.flags))
    }

    pub(crate) fn must(
        &self,
        at: At<'_>,
        call: Call<'_>,
        what: &str,
    ) -> Result<Out, WorkspaceError> {
        Self::ok(self.call(at, call)?, what)
    }

    /// As [`Self::must`], for a call that ran beside another.
    pub(super) fn answer(
        &self,
        ran: Result<Out, GitFail>,
        what: &str,
    ) -> Result<Out, WorkspaceError> {
        Self::ok(ran.map_err(|e| git_error(e, &self.flags))?, what)
    }

    fn ok(out: Out, what: &str) -> Result<Out, WorkspaceError> {
        if out.ok {
            Ok(out)
        } else {
            Err(WorkspaceError::Git(format!(
                "{what}: {}",
                out.first_error()
            )))
        }
    }

    /// Marks the workspace `damaged` and fails the operation (G4, S1); without the chat's claim it only fails.
    pub(super) fn damage(&mut self, reason: String) -> WorkspaceError {
        if !self.claimed {
            return WorkspaceError::Unclaimed(reason);
        }
        self.flags.push(TaskFlag::GitDirCheckFailed);
        let mut record = self.record.clone();
        record.state = WorkspaceState::Damaged;
        record.message = Some(format!(
            "svapna can't trust this chat's copy of the repo any more ({reason}). Start a new chat."
        ));
        if let Err(e) = self.store.write_workspace(self.chat, &record) {
            tracing::warn!(chat = %self.chat, error = %e, "the damaged record could not be written");
        }
        WorkspaceError::Damaged {
            reason,
            flags: self.flags.clone(),
            record: Box::new(record),
        }
    }

    /// G4 and G5 before any harness git call, then the recorded commits checked present.
    pub(crate) fn guard(&mut self, commits: &[&str]) -> Result<(), WorkspaceError> {
        if let Err(reason) = check_git_dir(&self.root) {
            return Err(self.damage(reason));
        }
        let config = self
            .record
            .clone_config
            .clone()
            .ok_or(WorkspaceError::NoClone)?;
        let exclude = self.record.exclude.clone().unwrap_or_default();
        if !self.claimed && !owned_intact(&self.root, &config, &exclude) {
            return Err(self.damage("svapna's files in .git were changed".to_owned()));
        }
        match restore_owned(&self.root, &config, &exclude) {
            Ok(true) => self.flags.push(TaskFlag::ConfigRestored),
            Ok(false) => {}
            Err(e) => {
                return Err(self.damage(format!("svapna's files in .git can't be restored: {e}")));
            }
        }
        let baseline = self.record.baseline_commit.clone();
        let install = self.record.install_commit.clone();
        let needed: Vec<&str> = commits
            .iter()
            .copied()
            .chain(baseline.as_deref())
            .chain(install.as_deref())
            .collect();
        if needed.is_empty() {
            return Ok(());
        }
        // perf Z2.8: one batch check, a line per commit in order; anything but `<id> commit <size>` is missing.
        let mut lines = String::new();
        for commit in &needed {
            lines.push_str(commit);
            lines.push_str("^{commit}\n");
        }
        let list = TempFile::new(&self.env.tmp(), lines.as_bytes()).map_err(|e| io_error(&e))?;
        let out = self.call(
            self.at(),
            Call::new(["cat-file", "--batch-check"]).stdin(list.path()),
        )?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut answers = text.lines();
        for commit in needed {
            let found = out.ok
                && answers
                    .next()
                    .is_some_and(|line| line.split(' ').nth(1) == Some("commit"));
            if !found {
                return Err(self.damage(format!("commit {commit} is missing")));
            }
        }
        Ok(())
    }

    fn flag(&mut self, flag: TaskFlag) {
        if !self.flags.contains(&flag) {
            self.flags.push(flag);
        }
    }

    /// The tree of a commit, or the empty tree for none.
    pub(crate) fn tree_of(&self, commit: Option<&str>) -> Result<String, WorkspaceError> {
        if let Some(c) = commit {
            return Ok(self
                .must(
                    self.at(),
                    Call::new(["rev-parse", &format!("{c}^{{tree}}")]),
                    "the tree could not be read",
                )?
                .text());
        }
        let empty = TempFile::new(&self.env.tmp(), b"").map_err(|e| io_error(&e))?;
        Ok(self
            .must(
                self.at(),
                Call::new(["hash-object", "-t", "tree", "--stdin"]).stdin(empty.path()),
                "the empty tree could not be named",
            )?
            .text())
    }

    /// HEAD's symbolic ref and commit, as the agent left them.
    fn head(&self) -> Result<(Option<String>, Option<String>), WorkspaceError> {
        let sym = self.call(self.at(), Call::new(["symbolic-ref", "-q", "HEAD"]))?;
        let commit = self.call(
            self.at(),
            Call::new(["rev-parse", "-q", "--verify", "HEAD^{commit}"]),
        )?;
        Ok((
            (sym.ok && !sym.text().is_empty()).then(|| sym.text()),
            (commit.ok && !commit.text().is_empty()).then(|| commit.text()),
        ))
    }

    /// `branchSwitched` and `historyRewritten` (K6).
    fn head_flags(
        &mut self,
        start: Option<&str>,
        head: &(Option<String>, Option<String>),
    ) -> Result<(), WorkspaceError> {
        let branch = format!("refs/heads/{}", branch_name(self.chat));
        if head.0.as_deref() != Some(branch.as_str()) {
            self.flag(TaskFlag::BranchSwitched);
        }
        if let Some(start) = start {
            let rewritten = match head.1.as_deref() {
                None => true,
                Some(h) if h == start => false,
                Some(h) => {
                    let out = self.call(
                        self.at(),
                        Call::new(["merge-base", "--is-ancestor", start, h]),
                    )?;
                    out.code != Some(0)
                }
            };
            if rewritten {
                self.flag(TaskFlag::HistoryRewritten);
            }
        }
        Ok(())
    }

    /// Puts `start`'s entries in svapna's own index, keeping the stat data of those it already had, and lists them.
    pub(super) fn read_own_index(
        &self,
        start: Option<&str>,
    ) -> Result<Vec<String>, WorkspaceError> {
        let own_read = match start {
            Some(s) => self.call(self.own(), Call::new(["read-tree", "--reset", s]))?,
            None => self.call(self.own(), Call::new(["read-tree", "--empty"]))?,
        };
        if !own_read.ok {
            // A locked index is another's to finish; only an unreadable one is made anew.
            if lock_of(&self.own_index).exists() {
                return Err(WorkspaceError::Git(format!(
                    "svapna's index is locked: {}",
                    own_read.first_error()
                )));
            }
            let _ = std::fs::remove_file(&self.own_index);
            let args: Vec<&str> = match start {
                Some(s) => vec!["read-tree", s],
                None => vec!["read-tree", "--empty"],
            };
            self.must(
                self.own(),
                Call::new(args),
                "svapna's index could not be read",
            )?;
        }
        Ok(self
            .must(
                self.own(),
                Call::new(["ls-files", "-z"]),
                "the index could not be listed",
            )?
            .nul_list())
    }

    /// The work tree as a tree object in svapna's own index: tracked files as they are, untracked ones not ignored, links, nested repositories, hard links and placeholders left at `start`'s entries (K1, G6 to G9, Y2 to Y5).
    #[expect(
        clippy::too_many_lines,
        reason = "one staging sequence, each step a few lines"
    )]
    pub(crate) fn stage(&mut self, start: Option<&str>) -> Result<Staged, WorkspaceError> {
        let tracked_paths = self.read_own_index(start)?;
        let tracked = Tracked::new(&tracked_paths);
        let exclude = self.record.exclude.clone().unwrap_or_default();
        let found = walk(&self.root, &tracked, &exclude, self.deadline)
            .map_err(|e| WorkspaceError::Io(e.to_string()))?;
        let mut skipped = hazard_skips(&found);
        if !found.links.is_empty() {
            self.flag(TaskFlag::LinkSkipped);
        }
        if !found.nested.is_empty() {
            self.flag(TaskFlag::NestedRepoSkipped);
        }
        let mut excludes: Vec<String> = found.hazards().cloned().collect();
        let untracked = self.not_ignored(&found.untracked)?;
        let mut adds = Vec::new();
        for path in untracked {
            match fsinfo::entry_info(&under(&self.root, &path)) {
                Ok(info) if is_link(info) => skipped.push(skip(&path, SkipKind::Link)),
                Ok(info) if info.is_hard_linked() => skipped.push(skip(&path, SkipKind::HardLink)),
                Ok(info) if info.is_directory() => {}
                Ok(_) => adds.push(path),
                Err(_) => {}
            }
        }
        let (adds, copied) = self.split_copied(adds)?;
        if !copied.is_empty() {
            self.flag(TaskFlag::CopiedPathLeftOut);
        }
        let mut dirty_args = vec![
            "diff-files".to_owned(),
            "-z".to_owned(),
            "--name-only".to_owned(),
            "--ignore-submodules=all".to_owned(),
            "--".to_owned(),
            ":/".to_owned(),
        ];
        let exclude_args: Vec<String> = excludes.iter().map(|p| exclude_spec(p)).collect();
        if exclude_args.iter().map(String::len).sum::<usize>() > MAX_EXCLUDE_ARGS {
            return Err(WorkspaceError::Io(
                "too many links or nested repositories in the clone to leave out".to_owned(),
            ));
        }
        dirty_args.extend(exclude_args);
        let (dirty, forced) = self.dirty_files(&dirty_args, &found.ancient, &tracked_paths)?;
        for path in &dirty {
            let abs = under(&self.root, path);
            if let Ok(info) = fsinfo::entry_info(&abs) {
                if is_link(info) {
                    skipped.push(skip(path, SkipKind::Link));
                    excludes.push(path.clone());
                } else if info.is_hard_linked() {
                    skipped.push(skip(path, SkipKind::HardLink));
                    excludes.push(path.clone());
                }
            }
        }
        if skipped
            .iter()
            .any(|s| matches!(s.reason, SkipKind::Link | SkipKind::HardLink))
        {
            self.flag(TaskFlag::LinkSkipped);
        }
        let mut removes = Vec::new();
        let mut updates = Vec::new();
        for path in dirty.into_iter().filter(|p| !excludes.contains(p)) {
            match std::fs::symlink_metadata(under(&self.root, &path)) {
                Ok(meta) if !meta.is_dir() => {
                    // update-index trusts matching stat data, so an entry whose content alone changed is removed first and added fresh.
                    if forced.contains(&path) {
                        removes.push(path.clone());
                    }
                    updates.push(path);
                }
                _ => removes.push(path),
            }
        }
        self.wait_readable(&updates)?;
        self.wait_readable(&adds)?;
        for (paths, args, what) in [
            (
                &removes,
                &["update-index", "--force-remove", "-z", "--stdin"][..],
                "the deleted files could not be staged",
            ),
            (
                &updates,
                &["update-index", "--add", "-z", "--stdin"][..],
                "the changed files could not be staged",
            ),
        ] {
            if paths.is_empty() {
                continue;
            }
            let list = TempFile::nul_list(&self.env.tmp(), paths).map_err(|e| io_error(&e))?;
            self.must(self.own(), Call::new(args).stdin(list.path()), what)?;
        }
        if !adds.is_empty() {
            let list = TempFile::nul_list(&self.env.tmp(), &adds).map_err(|e| io_error(&e))?;
            self.must(
                self.own(),
                Call::new(["update-index", "--add", "-z", "--stdin"]).stdin(list.path()),
                "the new files could not be staged",
            )?;
        }
        let mut tree = self
            .must(
                self.own(),
                Call::new(["write-tree"]),
                "the tree could not be written",
            )?
            .text();
        let start_tree = self.tree_of(start)?;
        let raw = self.raw_diff(&start_tree, &tree, "the trees could not be compared")?;
        let reverts = special_entries(&raw);
        let mut changes = Some(changed_paths(&raw));
        if !reverts.is_empty() {
            changes = None;
            self.revert(start, &reverts)?;
            for (path, mode) in &reverts {
                let kind = if mode == "160000" {
                    self.flag(TaskFlag::NestedRepoSkipped);
                    SkipKind::NestedRepo
                } else {
                    self.flag(TaskFlag::LinkSkipped);
                    SkipKind::Link
                };
                skipped.push(skip(path, kind));
            }
            tree = self
                .must(
                    self.own(),
                    Call::new(["write-tree"]),
                    "the tree could not be written",
                )?
                .text();
        }
        Ok(Staged {
            tree,
            skipped,
            start_tree,
            changes,
        })
    }

    /// The changed paths from the start's tree to the staged tree (K4), compared again only when `stage` reverted an entry.
    pub(crate) fn staged_changes(
        &self,
        staged: &Staged,
    ) -> Result<Vec<ChangedPath>, WorkspaceError> {
        match &staged.changes {
            Some(changes) => Ok(changes.clone()),
            None => self.changes(&staged.start_tree, &staged.tree),
        }
    }

    /// The tracked files whose content changed: those whose stat data differ, plus, for a same-size edit with its old timestamp put back (Y14 on Q36), those whose content differs though their stat data match; a file that stays locked counts as its stat data say.
    fn dirty_files(
        &self,
        args: &[String],
        ancient: &[String],
        tracked: &[String],
    ) -> Result<(Vec<String>, std::collections::HashSet<String>), WorkspaceError> {
        let mut locked: Option<Vec<String>> = None;
        // git fails a whole listing on a file it can't read; a locked tracked file is then left out of it and counts as its stat data say (X2, X3).
        let mut list = |what| -> Result<Vec<String>, WorkspaceError> {
            let out = self.call(self.own(), Call::new(args))?;
            if out.ok {
                return Ok(out.nul_list());
            }
            let held = locked.get_or_insert_with(|| self.locked_files(tracked));
            if held.is_empty() {
                return Err(WorkspaceError::Git(format!(
                    "{what}: {}",
                    out.first_error()
                )));
            }
            let mut retry_args = args.to_vec();
            retry_args.extend(held.iter().map(|p| exclude_spec(p)));
            Ok(self
                .must(self.own(), Call::new(&retry_args), what)?
                .nul_list())
        };
        let by_stat = list("the changed files could not be listed")?;
        let checked_at = std::time::SystemTime::now();
        // An index older than every file makes git compare each entry's content, reading only, writing no object.
        set_index_time(
            &self.own_index,
            std::time::UNIX_EPOCH + Duration::from_secs(1),
        )?;
        let by_content = list("the changed files could not be compared");
        set_index_time(&self.own_index, checked_at)?;
        let by_content = by_content?;
        let mut known: std::collections::HashSet<String> = by_stat.iter().cloned().collect();
        let mut out = by_stat;
        let mut forced = std::collections::HashSet::new();
        let mut by_content = by_content;
        known.extend(by_content.iter().cloned());
        let unchecked: Vec<&String> = ancient.iter().filter(|p| !known.contains(*p)).collect();
        by_content.extend(self.differing(&unchecked)?);
        // git lists a racy entry it can't read as changed; a locked file whose stat data match svapna's index counts as unchanged (X2, X3).
        let held: Vec<String> = out
            .iter()
            .filter(|p| {
                matches!(std::fs::File::open(under(&self.root, p)), Err(e) if super::fsops::is_locked(&e, false))
            })
            .cloned()
            .collect();
        if !held.is_empty() {
            let unchanged = self.stat_matches(&held)?;
            out.retain(|p| !unchanged.contains(p));
        }
        let known: std::collections::HashSet<String> = out.iter().cloned().collect();
        for path in by_content {
            if known.contains(&path) {
                continue;
            }
            match std::fs::File::open(under(&self.root, &path)) {
                Err(e) if super::fsops::is_locked(&e, false) => {}
                _ => {
                    forced.insert(path.clone());
                    out.push(path);
                }
            }
        }
        Ok((out, forced))
    }

    /// Of `paths`, those whose size and last-write time on disk equal what svapna's index recorded, read without opening the files.
    fn stat_matches(
        &self,
        paths: &[String],
    ) -> Result<std::collections::HashSet<String>, WorkspaceError> {
        let mut args = vec!["ls-files".to_owned(), "--debug".to_owned(), "--".to_owned()];
        args.extend(paths.iter().map(|p| format!(":(top,literal){p}")));
        let text = self
            .must(
                self.own(),
                Call::new(&args),
                "the index's stat data could not be read",
            )?
            .text();
        let mut out = std::collections::HashSet::new();
        let mut current: Option<String> = None;
        let mut mtime: Option<(u64, u32)> = None;
        for line in text.lines() {
            if !line.starts_with(' ') {
                current = Some(line.to_owned());
                mtime = None;
                continue;
            }
            let line = line.trim();
            if let Some(value) = line.strip_prefix("mtime: ") {
                let (sec, nsec) = value.split_once(':').unwrap_or((value, "0"));
                mtime = sec.parse().ok().zip(nsec.parse().ok());
            } else if let Some(rest) = line.strip_prefix("size: ") {
                let size: Option<u64> = rest.split_whitespace().next().and_then(|v| v.parse().ok());
                let (Some(path), Some((sec, nsec)), Some(size)) = (current.clone(), mtime, size)
                else {
                    continue;
                };
                let Ok(meta) = std::fs::symlink_metadata(under(&self.root, &path)) else {
                    continue;
                };
                let Ok(on_disk) = meta
                    .modified()
                    .map(|t| t.duration_since(std::time::UNIX_EPOCH))
                else {
                    continue;
                };
                let Ok(on_disk) = on_disk else { continue };
                let same_time =
                    on_disk.as_secs() == sec && (nsec == 0 || on_disk.subsec_nanos() == nsec);
                // git records size 0 for an entry it wrote while the file was racily clean; the last-write time still has to match.
                if same_time && (meta.len() == size || size == 0) {
                    out.insert(path);
                }
            }
        }
        Ok(out)
    }

    /// The tracked files another process holds locked right now.
    fn locked_files(&self, tracked: &[String]) -> Vec<String> {
        tracked
            .iter()
            .filter(|p| {
                matches!(super::fsops::first_link(&self.root, p), Ok(None))
                    && matches!(std::fs::File::open(under(&self.root, p)), Err(e) if super::fsops::is_locked(&e, false))
            })
            .cloned()
            .collect()
    }

    /// Fails when a file svapna must read to stage it stays locked for X3's 2 seconds: it may hold work, so the operation can't finish (X2).
    fn wait_readable(&self, paths: &[String]) -> Result<(), WorkspaceError> {
        for path in paths {
            match super::fsops::retry(false, || std::fs::File::open(under(&self.root, path))) {
                Err(e) if super::fsops::is_locked(&e, false) => {
                    return Err(WorkspaceError::Io(format!(
                        "{path} stayed locked for 2 seconds, so its content can't be read"
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Of `paths` (tracked files git's racy check can't reach), those whose content differs from svapna's index, hashed read-only; a locked file counts as unchanged.
    fn differing(&self, paths: &[&String]) -> Result<Vec<String>, WorkspaceError> {
        let readable: Vec<&String> = paths
            .iter()
            .copied()
            .filter(|p| {
                !matches!(std::fs::File::open(under(&self.root, p)), Err(e) if super::fsops::is_locked(&e, false))
            })
            .collect();
        if readable.is_empty() {
            return Ok(Vec::new());
        }
        let staged: std::collections::HashMap<String, String> = self
            .must(
                self.own(),
                Call::new(["ls-files", "-s", "-z"]),
                "the index could not be listed",
            )?
            .nul_list()
            .into_iter()
            .filter_map(|entry| {
                let (meta, path) = entry.split_once('\t')?;
                Some((path.to_owned(), meta.split(' ').nth(1)?.to_owned()))
            })
            .collect();
        let mut out = Vec::new();
        for path in readable {
            // Rare, so one call each: the file by its absolute path, its attributes by its repo path.
            let mut attr_path = std::ffi::OsString::from("--path=");
            attr_path.push(path.as_str());
            let hash = self
                .must(
                    self.own(),
                    Call::new([
                        std::ffi::OsString::from("hash-object"),
                        attr_path,
                        "--".into(),
                        under(&self.root, path).into_os_string(),
                    ]),
                    "a file could not be hashed",
                )?
                .text();
            if staged.get(path.as_str()) != Some(&hash) {
                out.push(path.clone());
            }
        }
        Ok(out)
    }

    /// Splits off the paths that are a copied ignored item or inside one and not in the baseline commit's tree, letter case ignored; no tree svapna takes holds those (O2 I12).
    pub(crate) fn split_copied(
        &self,
        paths: Vec<String>,
    ) -> Result<(Vec<String>, Vec<String>), WorkspaceError> {
        let items: std::collections::HashSet<String> = self
            .record
            .copied_items
            .iter()
            .flatten()
            .map(|item| item.to_lowercase())
            .collect();
        let (copied, mut kept): (Vec<String>, Vec<String>) = paths
            .into_iter()
            .partition(|path| !items.is_empty() && is_or_is_below(&items, path));
        if copied.is_empty() {
            return Ok((kept, copied));
        }
        let in_baseline = match &self.record.baseline_commit {
            Some(commit) => self
                .must(
                    self.at(),
                    Call::new([
                        "ls-tree",
                        "-r",
                        "-z",
                        "--name-only",
                        "--full-tree",
                        commit.as_str(),
                    ]),
                    "the baseline tree could not be listed",
                )?
                .nul_list(),
            None => Vec::new(),
        };
        let in_baseline = Tracked::new(&in_baseline);
        let (tracked, copied): (Vec<String>, Vec<String>) =
            copied.into_iter().partition(|p| in_baseline.is_file(p));
        kept.extend(tracked);
        Ok((kept, copied))
    }

    /// Drops the paths git ignores, as git itself decides (M4).
    fn not_ignored(&self, paths: &[String]) -> Result<Vec<String>, WorkspaceError> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let list = TempFile::nul_list(&self.env.tmp(), paths).map_err(|e| io_error(&e))?;
        let out = self.call(
            self.own(),
            Call::new(["check-ignore", "-z", "--no-index", "--stdin"]).stdin(list.path()),
        )?;
        if !out.ok && out.code != Some(1) {
            return Err(WorkspaceError::Git(format!(
                "the ignore rules could not be checked: {}",
                out.first_error()
            )));
        }
        let ignored: std::collections::HashSet<String> = out.nul_list().into_iter().collect();
        Ok(paths
            .iter()
            .filter(|p| !ignored.contains(*p))
            .cloned()
            .collect())
    }

    /// `diff-tree -r -z --raw --no-renames` between two trees.
    pub(super) fn raw_diff(
        &self,
        from: &str,
        to: &str,
        what: &str,
    ) -> Result<Vec<RawLine>, WorkspaceError> {
        let out = self.must(
            self.at(),
            Call::new(["diff-tree", "-r", "-z", "--raw", "--no-renames", from, to]),
            what,
        )?;
        Ok(raw_lines(&out.nul_list()))
    }

    /// Puts paths back to `start`'s entries in svapna's index, or removes them.
    fn revert(
        &self,
        start: Option<&str>,
        paths: &[(String, String)],
    ) -> Result<(), WorkspaceError> {
        let mut entries = Vec::new();
        let mut removals = Vec::new();
        for (path, _) in paths {
            let entry = match start {
                Some(s) => self
                    .call(self.at(), Call::new(["ls-tree", "-z", s, "--", path]))?
                    .nul_list()
                    .into_iter()
                    .find(|e| !e.starts_with("040000")),
                None => None,
            };
            match entry {
                Some(e) => entries.push(e),
                None => removals.push(path.clone()),
            }
        }
        if !entries.is_empty() {
            let file = TempFile::nul_list(&self.env.tmp(), &entries).map_err(|e| io_error(&e))?;
            self.must(
                self.own(),
                Call::new(["update-index", "-z", "--index-info"]).stdin(file.path()),
                "an entry could not be put back",
            )?;
        }
        if !removals.is_empty() {
            let file = TempFile::nul_list(&self.env.tmp(), &removals).map_err(|e| io_error(&e))?;
            self.must(
                self.own(),
                Call::new(["update-index", "--force-remove", "-z", "--stdin"]).stdin(file.path()),
                "an entry could not be removed",
            )?;
        }
        Ok(())
    }

    /// Points `svapna/<short>` at `commit` (or leaves it unborn), checks it out and sets the clone's index to it, the work tree untouched.
    pub(super) fn point_branch(&self, commit: Option<&str>) -> Result<(), WorkspaceError> {
        let branch = format!("refs/heads/{}", branch_name(self.chat));
        match commit {
            Some(c) => self.must(
                self.at(),
                Call::new(["update-ref", "--no-deref", &branch, c]),
                "the branch could not be moved",
            )?,
            None => self.must(
                self.at(),
                Call::new(["update-ref", "--no-deref", "-d", &branch]),
                "the branch could not be reset",
            )?,
        };
        self.must(
            self.at(),
            Call::new(["symbolic-ref", "HEAD", &branch]),
            "HEAD could not be set",
        )?;
        Ok(())
    }

    /// The checkout's identity now, else the recorded one (K3).
    pub(super) fn identity(&self) -> GitIdentity {
        let checkout = self.record.checkout.as_deref().map(Path::new);
        checkout
            .filter(|c| exists(c))
            .and_then(|c| read_identity(&self.git, c))
            .or_else(|| self.record.identity.clone())
            .unwrap_or_default()
    }

    /// Writes a commit object of `tree` in the clone (K3); the branch doesn't move.
    pub(super) fn write_commit(
        &self,
        tree: &str,
        parent: Option<&str>,
        message: &str,
        identity: &GitIdentity,
    ) -> Result<String, WorkspaceError> {
        commit_tree(
            &self.git,
            self.at(),
            &self.env.tmp(),
            tree,
            parent,
            message,
            identity,
        )
        .map_err(|e| match e {
            Fail::Git(e) => git_error(e, &self.flags),
            Fail::Msg(m) => WorkspaceError::Git(m),
        })
    }

    /// Gives the clone's own index svapna's index, which holds the tree just committed or reset to, with its stat data (G9).
    pub(super) fn adopt_own_index(&self) -> Result<(), WorkspaceError> {
        std::fs::copy(&self.own_index, self.root.join(".git").join("index"))
            .map(|_| ())
            .map_err(|e| io_error(&e))
    }

    /// The changed paths between two trees (K4).
    fn changes(&self, from: &str, to: &str) -> Result<Vec<ChangedPath>, WorkspaceError> {
        Ok(changed_paths(&self.raw_diff(
            from,
            to,
            "the changes could not be listed",
        )?))
    }

    fn files_of(&self, commit: &str) -> Result<Vec<String>, WorkspaceError> {
        Ok(self
            .must(
                self.at(),
                Call::new(["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit]),
                "the start tree could not be listed",
            )?
            .nul_list())
    }

    /// A commit's patch id by K7: its diff against its first parent fed to `git patch-id --verbatim`.
    pub(crate) fn patch_id(
        &self,
        parent: Option<&str>,
        commit: &str,
    ) -> Result<Option<String>, WorkspaceError> {
        let diff = TempFile::new(&self.env.tmp(), b"").map_err(|e| io_error(&e))?;
        let mut args = vec!["diff-tree".to_owned()];
        args.extend(PATCH_DIFF.iter().map(|a| (*a).to_owned()));
        args.push(parent.map_or_else(|| "--root".to_owned(), str::to_owned));
        args.push(commit.to_owned());
        self.must(
            self.at(),
            Call::new(&args).stdout(diff.path()),
            "the diff could not be made",
        )?;
        let out = self.must(
            At::Nowhere,
            Call::new(["patch-id", "--verbatim"]).stdin(diff.path()),
            "the patch id could not be computed",
        )?;
        Ok(out.text().split_whitespace().next().map(str::to_owned))
    }

    /// Y11: the tip is svapna's own earlier commit for this task.
    fn own_earlier_commit(
        &self,
        head: &str,
        start: Option<&str>,
        task_id: &str,
        tree: &str,
    ) -> Result<bool, WorkspaceError> {
        let out = self.call(self.at(), Call::new(["cat-file", "commit", head]))?;
        if !out.ok {
            return Ok(false);
        }
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let (header, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let parents: Vec<&str> = header
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .collect();
        let head_tree = header.lines().find_map(|l| l.strip_prefix("tree "));
        let parents_ok = match start {
            Some(s) => parents == [s],
            None => parents.is_empty(),
        };
        let trailer = format!("svapna-task: {task_id}");
        Ok(parents_ok && head_tree == Some(tree) && message.lines().any(|l| l.trim() == trailer))
    }
}

fn set_index_time(index: &Path, time: std::time::SystemTime) -> Result<(), WorkspaceError> {
    std::fs::OpenOptions::new()
        .write(true)
        .open(index)
        .and_then(|f| f.set_modified(time))
        .map_err(|e| io_error(&e))
}

/// Whether a path or a folder above it is in `lowered`, letter case ignored.
pub(crate) fn is_or_is_below(lowered: &std::collections::HashSet<String>, path: &str) -> bool {
    let path = path.to_lowercase();
    lowered.contains(&path)
        || path
            .match_indices('/')
            .any(|(i, _)| lowered.contains(&path[..i]))
}

fn skip(path: &str, reason: SkipKind) -> SkippedPath {
    SkippedPath {
        path: path.to_owned(),
        reason,
    }
}

fn hazard_skips(found: &Walk) -> Vec<SkippedPath> {
    let mut out: Vec<SkippedPath> = found
        .links
        .iter()
        .map(|p| skip(p, SkipKind::Link))
        .collect();
    out.extend(found.nested.iter().map(|p| skip(p, SkipKind::NestedRepo)));
    out.extend(
        found
            .online_only
            .iter()
            .map(|p| skip(p, SkipKind::OnlineOnly)),
    );
    out
}

/// A pathspec that leaves out exactly one repo-relative path.
fn exclude_spec(path: &str) -> String {
    format!(":(exclude,top,literal){path}")
}

/// Whether a message line, after leading whitespace, starts `svapna-` in any letter case, then trailer-key characters, optional whitespace and a colon (K1, P2.5 Q37).
pub(crate) fn is_svapna_trailer(line: &str) -> bool {
    let Some((key, _)) = line.trim_start().split_once(':') else {
        return false;
    };
    let key = key.trim_end();
    let prefix = "svapna-";
    key.len() > prefix.len()
        && key
            .get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The model's message with NUL characters and forged trailers removed, then svapna's two in their own last paragraph (K1, P2.5 C2, Q36, Q37).
fn task_message(message: &str, task_id: &str, chat: &ChatId) -> String {
    let message = message.replace('\0', "");
    let kept: Vec<&str> = message.lines().filter(|l| !is_svapna_trailer(l)).collect();
    let body = kept.join("\n");
    let body = body.trim_end();
    let trailers = format!("svapna-task: {task_id}\nsvapna-chat: {}\n", chat.as_str());
    if body.trim().is_empty() {
        trailers
    } else {
        format!("{body}\n\n{trailers}")
    }
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// K1: takes the work tree as it is now and makes one commit on the task start commit, or none when nothing changed. Blocking.
pub fn commit_task(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
    task_id: &str,
    message: &str,
    cancel: Option<&CancelToken>,
) -> Result<CommitResult, WorkspaceError> {
    super::timed(
        chat,
        "commit_task",
        || commit_task_inner(env, store, chat, task_start, task_id, message, None, cancel),
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

/// A tree of the clone's work tree, taken by K1's staging rule (O3 gate B3, T1).
#[derive(Debug, Clone)]
pub struct TakenTree {
    staged: Staged,
    /// The changes from the task's start commit, K4's list.
    pub changes: Vec<ChangedPath>,
    /// The flags taking it raised.
    pub flags: Vec<TaskFlag>,
}

impl TakenTree {
    /// The tree's id.
    #[must_use]
    pub fn tree(&self) -> &str {
        &self.staged.tree
    }

    /// The start commit's tree, the empty tree for none.
    pub(super) fn start_tree(&self) -> &str {
        &self.staged.start_tree
    }

    /// Whether it is the start commit's tree.
    #[must_use]
    pub fn is_start(&self) -> bool {
        self.staged.tree == self.staged.start_tree
    }

    /// Whether the work tree has something no commit takes: a link, a nested repo or a copied file (G6, G7, O2 C2).
    #[must_use]
    pub fn left_something_out(&self) -> bool {
        self.flags.iter().any(|flag| {
            matches!(
                flag,
                TaskFlag::LinkSkipped | TaskFlag::NestedRepoSkipped | TaskFlag::CopiedPathLeftOut
            )
        })
    }
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// Takes the clone's work tree into svapna's kept index and answers its tree, the branch and the clone's own index untouched. Blocking.
pub fn take_tree(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
    cancel: Option<&CancelToken>,
) -> Result<TakenTree, WorkspaceError> {
    super::timed(
        chat,
        "take_tree",
        || {
            let mut op = InClone::open(env, store, chat)?;
            op.cancel = cancel;
            op.guard(&task_start.into_iter().collect::<Vec<_>>())?;
            let staged = op.stage(task_start)?;
            let changes = op.staged_changes(&staged)?;
            Ok(TakenTree {
                staged,
                changes,
                flags: op.flags,
            })
        },
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "commit_task's arguments and the tree"
)]
/// K1 on a tree already taken, with no second staging (O3 gate T5). Blocking.
pub fn commit_taken(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
    task_id: &str,
    message: &str,
    taken: &TakenTree,
    cancel: Option<&CancelToken>,
) -> Result<CommitResult, WorkspaceError> {
    super::timed(
        chat,
        "commit_taken",
        || {
            commit_task_inner(
                env,
                store,
                chat,
                task_start,
                task_id,
                message,
                Some(taken),
                cancel,
            )
        },
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// The paths whose entry differs between two taken trees, in path order, no renames (O3 gate T3). Blocking.
pub fn changed_between(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    from: &TakenTree,
    to: &TakenTree,
) -> Result<Vec<ChangedPath>, WorkspaceError> {
    if from.tree() == to.tree() {
        return Ok(Vec::new());
    }
    InClone::open(env, store, chat)?.changes(from.tree(), to.tree())
}

/// The changed paths between two recorded commits, in path order, no renames, and the second one's files (O6 U2). Blocking.
pub(super) fn whole_change(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    base: Option<&str>,
    head: &str,
) -> Result<(Vec<ChangedPath>, Vec<String>), WorkspaceError> {
    let mut op = InClone::open(env, store, chat)?;
    let mut needed = vec![head];
    needed.extend(base);
    op.guard(&needed)?;
    let from = op.tree_of(base)?;
    Ok((op.changes(&from, head)?, op.files_of(head)?))
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// Every file of a commit (O3 gate W4). Blocking.
pub fn files_at(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    commit: &str,
) -> Result<Vec<String>, WorkspaceError> {
    InClone::open(env, store, chat)?.files_of(commit)
}

/// The lock files git leaves directly in `.git` (O3 gate R1).
const STALE_LOCKS: [&str; 4] = ["index.lock", "HEAD.lock", "config.lock", "packed-refs.lock"];

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// Deletes the git locks a check left in the clone; only for when no process of its job is alive (O3 gate R1). Blocking.
pub fn clear_stale_locks(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
) -> Result<usize, WorkspaceError> {
    let op = InClone::open(env, store, chat)?;
    check_git_dir(&op.root).map_err(WorkspaceError::Git)?;
    let removed = remove_locks(&op.root)?.len();
    if removed > 0 {
        tracing::info!(chat = %chat, removed, "stale git locks a check left were deleted");
    }
    Ok(removed)
}

/// Deletes the stale lock files in a `.git` that just passed G4's checks; answers their paths under `.git`.
fn remove_locks(root: &Path) -> Result<Vec<String>, WorkspaceError> {
    let dot_git = root.join(".git");
    let mut locks: Vec<PathBuf> = STALE_LOCKS.iter().map(|n| dot_git.join(n)).collect();
    ref_locks(&dot_git.join("refs"), &mut locks).map_err(|e| io_error(&e))?;
    let mut removed = Vec::new();
    for lock in locks {
        let is_file =
            fsinfo::entry_info(&lock).is_ok_and(|i| !i.is_directory() && !i.is_reparse_point());
        if is_file {
            super::fsops::remove_entry(&lock).map_err(|e| io_error(&e))?;
            let shown = lock.strip_prefix(&dot_git).unwrap_or(&lock);
            removed.push(shown.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(removed)
}

/// Deletes the git locks an install or a crash left, after G4's checks; only for when no process of the clone is alive (O2 C6, #304 R3).
pub(super) fn clear_dead_locks(op: &mut InClone<'_>) -> Result<(), WorkspaceError> {
    if let Err(reason) = check_git_dir(&op.root) {
        return Err(op.damage(reason));
    }
    for lock in remove_locks(&op.root)? {
        tracing::info!(chat = %op.chat, lock, "a stale git lock was deleted");
    }
    Ok(())
}

/// Commits what a passed install changed on the baseline, or none when it changed nothing; the branch, HEAD and the clone's own index end at the result either way (O2 C1, C2).
pub(super) fn commit_install(
    op: &mut InClone<'_>,
) -> Result<(Option<String>, Vec<ChangedPath>), WorkspaceError> {
    let baseline = op.record.baseline_commit.clone();
    op.guard(&[])?;
    let head = op.head()?;
    op.head_flags(baseline.as_deref(), &head)?;
    if head.1 != baseline {
        op.flag(TaskFlag::AgentCommitsFolded);
    }
    let staged = op.stage(baseline.as_deref())?;
    let commit = if staged.tree == staged.start_tree {
        None
    } else {
        let message = format!("svapna install\n\nsvapna-chat: {}\n", op.chat.as_str());
        Some(op.write_commit(&staged.tree, baseline.as_deref(), &message, &op.identity())?)
    };
    let changed = op.staged_changes(&staged)?;
    op.point_branch(commit.as_deref().or(baseline.as_deref()))?;
    op.adopt_own_index()?;
    Ok((commit, changed))
}

fn ref_locks(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let info = fsinfo::entry_info(&path)?;
        if info.is_reparse_point() {
            continue;
        }
        if info.is_directory() {
            ref_locks(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "lock") {
            out.push(path);
        }
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "commit_task's arguments and the tree"
)]
fn commit_task_inner(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
    task_id: &str,
    message: &str,
    taken: Option<&TakenTree>,
    cancel: Option<&CancelToken>,
) -> Result<CommitResult, WorkspaceError> {
    let mut op = InClone::open(env, store, chat)?;
    op.cancel = cancel;
    op.guard(&task_start.into_iter().collect::<Vec<_>>())?;
    let head = op.head()?;
    op.head_flags(task_start, &head)?;
    let staged = match taken {
        Some(taken) => {
            for flag in &taken.flags {
                op.flag(*flag);
            }
            op.must(
                op.at(),
                Call::new(["read-tree", "--reset", taken.tree()]),
                "svapna's index could not be read",
            )?;
            taken.staged.clone()
        }
        None => op.stage(task_start)?,
    };
    let tree = staged.tree.clone();
    if head.1.as_deref() != task_start {
        let own = match head.1.as_deref() {
            Some(h) => op.own_earlier_commit(h, task_start, task_id, &tree)?,
            None => false,
        };
        if !own {
            op.flag(TaskFlag::AgentCommitsFolded);
        }
    }
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(WorkspaceError::Cancelled);
    }
    if tree == staged.start_tree {
        op.cancel = None;
        op.point_branch(task_start)?;
        op.adopt_own_index()?;
        return Ok(CommitResult {
            commit: None,
            patch_id: None,
            changed: Vec::new(),
            skipped: staged.skipped,
            flags: op.flags,
            identity_fallbacks: Vec::new(),
        });
    }
    let identity = op.identity();
    let (_, identity_fallbacks) = resolve_identity(&identity);
    let text = task_message(message, task_id, chat);
    let commit = op.write_commit(&tree, task_start, &text, &identity)?;
    // Y13: a cancel before the branch moves changes nothing; after, the commit completes.
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(WorkspaceError::Cancelled);
    }
    op.cancel = None;
    op.point_branch(Some(&commit))?;
    op.adopt_own_index()?;
    let patch_id = op.patch_id(task_start, &commit)?;
    let changed = op.staged_changes(&staged)?;
    Ok(CommitResult {
        commit: Some(commit),
        patch_id,
        changed,
        skipped: staged.skipped,
        flags: op.flags,
        identity_fallbacks,
    })
}

/// In-progress operation files the agent may have left in the clone's `.git` (D1).
const IN_PROGRESS: [&str; 10] = [
    "MERGE_HEAD",
    "MERGE_MSG",
    "MERGE_MODE",
    "MERGE_RR",
    "AUTO_MERGE",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
    "sequencer",
];

/// D1, Y14 on Q27: clears any merge, rebase, cherry-pick, revert or bisect the agent left in the clone.
fn end_operations(op: &InClone<'_>) -> Result<(), WorkspaceError> {
    let dot_git = op.root.join(".git");
    for name in IN_PROGRESS {
        super::fsops::remove_entry(&under(&dot_git, name)).map_err(|e| io_error(&e))?;
    }
    let bisect: Vec<std::path::PathBuf> = std::fs::read_dir(&dot_git)
        .map_err(|e| io_error(&e))?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("BISECT_"))
        .map(|e| e.path())
        .chain([dot_git.join("refs").join("bisect")])
        .collect();
    for path in bisect {
        super::fsops::remove_entry(&path).map_err(|e| io_error(&e))?;
    }
    let packed = op.call(
        op.at(),
        Call::new(["for-each-ref", "--format=%(refname)", "refs/bisect/"]),
    )?;
    for name in packed.text().lines().filter(|l| !l.is_empty()) {
        op.must(
            op.at(),
            Call::new(["update-ref", "--no-deref", "-d", name]),
            "a bisect ref could not be removed",
        )?;
    }
    Ok(())
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// D1: clears any operation in progress, removes untracked non-ignored entries, puts the index and work tree back to the task start commit and points the branch at it. Blocking.
pub fn discard_task(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
    cancel: Option<&CancelToken>,
) -> Result<DiscardResult, WorkspaceError> {
    discard(&mut InClone::open(env, store, chat)?, task_start, cancel)
}

/// D1 in an opened clone; O2 C3 puts a clone back to its baseline with it.
pub(super) fn discard(
    op: &mut InClone<'_>,
    task_start: Option<&str>,
    cancel: Option<&CancelToken>,
) -> Result<DiscardResult, WorkspaceError> {
    op.guard(&task_start.into_iter().collect::<Vec<_>>())?;
    let head = op.head()?;
    op.head_flags(task_start, &head)?;
    if head.1.as_deref() != task_start {
        op.flag(TaskFlag::AgentCommitsFolded);
    }
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(WorkspaceError::Cancelled);
    }
    end_operations(op)?;
    let tracked = match task_start {
        Some(s) => op.files_of(s)?,
        None => Vec::new(),
    };
    let tracked = Tracked::new(&tracked);
    let exclude = op.record.exclude.clone().unwrap_or_default();
    let found = walk(&op.root, &tracked, &exclude, op.deadline)
        .map_err(|e| WorkspaceError::Io(e.to_string()))?;
    if !found.links.is_empty() {
        op.flag(TaskFlag::LinkSkipped);
    }
    if !found.nested.is_empty() {
        op.flag(TaskFlag::NestedRepoSkipped);
    }
    let mut removed = Vec::new();
    let untracked: Vec<String> = found
        .untracked
        .iter()
        .chain(found.online_only.iter().filter(|p| !tracked.is_file(p)))
        .cloned()
        .collect();
    let untracked = op.not_ignored(&untracked)?;
    let (removable, _) = op.split_copied(
        found
            .links
            .iter()
            .chain(&found.nested)
            .chain(&untracked)
            .cloned()
            .collect(),
    )?;
    for path in removable {
        if remove_under(&op.root, &path).map_err(|e| io_error(&e))? {
            prune_empty_parents(&op.root, &path);
            removed.push(path);
        }
    }
    // A case-only rename the agent made is put back to the tracked spelling, children before their folders, since the reset sees the same file on a case-insensitive disk.
    for (on_disk, spelled) in found.misspelled.iter().rev() {
        let parent = on_disk.rsplit_once('/').map_or("", |(p, _)| p);
        let name = spelled.rsplit('/').next().unwrap_or(spelled);
        let target = if parent.is_empty() {
            name.to_owned()
        } else {
            format!("{parent}/{name}")
        };
        if super::fsops::first_link(&op.root, on_disk)
            .map_err(|e| io_error(&e))?
            .is_none()
        {
            std::fs::rename(under(&op.root, on_disk), under(&op.root, &target))
                .map_err(|e| io_error(&e))?;
        }
    }
    // The clone's index becomes svapna's staged view of the work tree, which holds no path through a link, so the reset below removes and writes only inside the clone.
    let staged = op.stage(task_start)?;
    let mut changed = op.staged_changes(&staged)?;
    let removed_files: std::collections::HashSet<&String> = untracked.iter().collect();
    changed.extend(
        removed
            .iter()
            .filter(|p| removed_files.contains(p))
            .map(|p| ChangedPath {
                path: p.clone(),
                status: ChangeStatus::Added,
            }),
    );
    changed.sort_by(|a, b| a.path.cmp(&b.path));
    let target = match task_start {
        Some(s) => s.to_owned(),
        None => op.tree_of(None)?,
    };
    op.must(
        op.at(),
        Call::new(["read-tree", "--reset", "-u", &target]),
        "the work tree could not be reset",
    )?;
    op.adopt_own_index()?;
    op.point_branch(task_start)?;
    Ok(DiscardResult {
        removed,
        changed,
        flags: op.flags.clone(),
    })
}

#[expect(
    clippy::missing_errors_doc,
    reason = "WorkspaceError's variants are the failures"
)]
/// P2.5 R1: whether the clone's work tree differs from the task start commit, trusting svapna's index stat data and reading no file content. Blocking.
pub fn has_changes(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    task_start: Option<&str>,
) -> Result<bool, WorkspaceError> {
    let mut op = InClone::open(env, store, chat)?;
    op.guard(&task_start.into_iter().collect::<Vec<_>>())?;
    let start = match task_start {
        Some(s) => s.to_owned(),
        None => op.tree_of(None)?,
    };
    let tracked = op.must(
        op.at(),
        Call::new([
            "diff-index",
            "-z",
            "--name-only",
            "--ignore-submodules=all",
            &start,
            "--",
        ]),
        "the changed files could not be listed",
    )?;
    // Q4: what K1 would leave out (a nested repository, a link or what lies behind one, a hard-linked new file) is no change.
    let counts = |path: &str, new: bool| {
        if path.ends_with('/') {
            return false;
        }
        if !matches!(super::fsops::first_link(&op.root, path), Ok(None)) {
            return false;
        }
        !(new
            && fsinfo::entry_info(&under(&op.root, path))
                .is_ok_and(fsinfo::EntryInfo::is_hard_linked))
    };
    if tracked.nul_list().iter().any(|p| counts(p, false)) {
        return Ok(true);
    }
    let untracked = op.must(
        op.at(),
        Call::new(["ls-files", "-z", "--others", "--exclude-standard"]),
        "the new files could not be listed",
    )?;
    let (new, _) = op.split_copied(untracked.nul_list())?;
    Ok(new.iter().any(|p| counts(p, true)))
}
