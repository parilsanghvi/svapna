//! Copying the ignored files the project config lists into a new clone, whole items in the list's order and never past a cap (O2 F, I).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_policy::RepoGlobs;
use svapna_protocol::{CopySkip, CopySkipReason, IgnoredCopyReport, ProjectConfigState};
use svapna_store::Store;
use svapna_winsys::fsinfo::{self, EntryInfo};

use super::checks::CheckoutInfo;
use super::commit::is_or_is_below;
use super::fsops::{
    TempFile, exists, first_link, is_link, prune_empty_parents, remove_entry, remove_under, under,
};
use super::git::{At, Call, GitFail, Out};
use super::prepare::{
    CopyOutcome, Fail, Halt, MadeDirs, Making, copy_file, discard_folder, make_folder, nested_above,
};
use super::walk::Tracked;
use crate::project_config::ProjectConfigView;

/// The most files one clone's ignored copy takes (I9).
const MAX_FILES: u64 = 20_000;

/// The most bytes it takes (I9).
const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// The most entries its report lists (I11).
const MAX_LISTED: usize = 1_000;

/// What a staging folder's name adds to its clone's (L2).
const STAGING_SUFFIX: &str = ".copy";

/// What the ignored copy did.
#[derive(Debug, Default)]
pub(super) struct IgnoredCopy {
    /// Absent when the config lists nothing (I11).
    pub(super) report: Option<IgnoredCopyReport>,
    /// The items copied, for the record (I12).
    pub(super) items: Vec<String>,
    /// Whether a file was ever put in the clone, one taken out again included (perf Z7.4).
    pub(super) wrote: bool,
}

/// One ignored entry of the checkout that an entry of the list matches (I2).
struct Item {
    path: String,
    /// The position of the first list entry matching it (I8).
    rank: usize,
    folder: bool,
}

/// Why an item is not in the clone.
enum Stop {
    /// Preparation ends.
    Fatal(Fail),
    /// The item would pass a cap.
    Cap(CopySkipReason),
    /// A file could not be read or written.
    Io,
    /// The shared copy limit passed.
    Time,
}

/// One file a scan found.
struct Found {
    path: String,
    size: u64,
    hard_linked: bool,
    online_only: bool,
}

impl Found {
    fn copyable(&self) -> bool {
        !self.hard_linked && !self.online_only
    }

    fn is_ignore_file(&self) -> bool {
        name_of(&self.path).eq_ignore_ascii_case(".gitignore")
    }
}

/// One item being scanned and copied.
#[derive(Default)]
struct Run {
    /// Entries not yet looked at, the next one last.
    stack: Vec<String>,
    /// Every file looked at, lower-cased, so a second look finds only new ones (I9).
    seen: HashSet<String>,
    files: u64,
    bytes: u64,
    copied: Vec<String>,
    copied_bytes: u64,
    /// The file being copied, whose folders may already be made.
    current: Option<String>,
    skips: Vec<CopySkip>,
    made: MadeDirs,
    /// The folder of ignore files the clone-side check reads, once the item has one of its own (I6).
    rules: Option<PathBuf>,
    /// Folders whose own `.gitignore` the clone would not ignore, so it and its rules stay out.
    ruled_out: Vec<String>,
}

impl Run {
    fn skip(&mut self, path: String, reason: CopySkipReason) {
        self.skips.push(CopySkip::new(path, reason));
    }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn is_below(path: &str, folder: &str) -> bool {
    folder.is_empty()
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn is_git_name(name: &str) -> bool {
    name.eq_ignore_ascii_case(".git")
}

fn caps() -> (u64, u64) {
    #[cfg(feature = "test-support")]
    if let Some(caps) = crate::seams::ignored_caps() {
        return caps;
    }
    (MAX_FILES, MAX_BYTES)
}

struct Copier<'a> {
    m: &'a Making<'a>,
    top: &'a Path,
    halt: Halt<'a>,
    /// The paths the clone already holds as its own, which no item may replace.
    own: Tracked,
    staging: PathBuf,
    staged: bool,
    files_left: u64,
    bytes_left: u64,
    /// Every file copied so far, lower-cased, so an item that holds an earlier one doesn't take it twice.
    done: HashSet<String>,
    /// The clone folders already checked for links.
    clone_folders: HashMap<String, bool>,
    nested: HashMap<String, bool>,
    report: IgnoredCopyReport,
    items: Vec<String>,
    wrote: bool,
}

impl Copier<'_> {
    fn check_halt(&self) -> Result<(), Stop> {
        if self.halt.cancel.is_cancelled() {
            return Err(Stop::Fatal(Fail::Msg("cancelled".to_owned())));
        }
        if self.halt.halted() {
            return Err(Stop::Time);
        }
        Ok(())
    }

    /// What a failed step of an item means: a cancel, the time limit, or an I/O error.
    fn failed(&self) -> Stop {
        self.check_halt().err().unwrap_or(Stop::Io)
    }

    fn list(&mut self, skip: CopySkip) {
        if self.report.skipped.len() < MAX_LISTED {
            self.report.skipped.push(skip);
        } else {
            self.report.more += 1;
        }
    }

    /// The staging folder beside the clone, made when first needed (L2).
    fn staging(&mut self) -> Result<PathBuf, Stop> {
        if !self.staged {
            let root = self.m.root.parent().ok_or(Stop::Io)?;
            if exists(&self.staging) {
                remove_entry(&self.staging).map_err(|_| Stop::Io)?;
            }
            make_folder(root, &self.staging).map_err(|_| Stop::Io)?;
            self.staged = true;
        }
        Ok(self.staging.clone())
    }

    /// Takes the items in order (I8); the one the time limit stops is listed and the rest only counted (I10).
    fn take(&mut self, items: &[Item]) -> Result<(), Fail> {
        for (i, item) in items.iter().enumerate() {
            let mut run = Run::default();
            let taken = self.item(item, &mut run);
            self.wrote |= !run.copied.is_empty();
            let Err(stop) = taken else {
                self.keep(item, run);
                continue;
            };
            self.remove(&run)?;
            let timed_out = matches!(stop, Stop::Time);
            let reason = match stop {
                Stop::Fatal(fail) => return Err(fail),
                Stop::Cap(reason) => {
                    self.report.cap_skipped += 1;
                    reason
                }
                Stop::Io => CopySkipReason::IoError,
                Stop::Time => CopySkipReason::CopyStopped,
            };
            let sized = reason != CopySkipReason::IoError;
            self.list(CopySkip {
                path: item.path.clone(),
                reason,
                files: sized.then_some(run.files),
                bytes: sized.then_some(run.bytes),
            });
            if timed_out {
                self.report.timed_out = true;
                self.report.more += u64::try_from(items.len() - i - 1).unwrap_or(u64::MAX);
                break;
            }
        }
        Ok(())
    }

    fn keep(&mut self, item: &Item, run: Run) {
        for skip in run.skips {
            self.list(skip);
        }
        if run.copied.is_empty() {
            return;
        }
        let files = u64::try_from(run.copied.len()).unwrap_or(u64::MAX);
        self.files_left = self.files_left.saturating_sub(files);
        self.bytes_left = self.bytes_left.saturating_sub(run.copied_bytes);
        self.report.copied += files;
        self.report.bytes += run.copied_bytes;
        self.done
            .extend(run.copied.iter().map(|path| path.to_lowercase()));
        self.items.push(item.path.clone());
    }

    /// Takes a given-up item's files out of the clone again; one that stays fails preparation (L2).
    fn remove(&self, run: &Run) -> Result<(), Fail> {
        let root = &self.m.root;
        for path in run.copied.iter().rev() {
            #[cfg(feature = "test-support")]
            if let Some(e) = crate::seams::item_remove_fault(&under(root, path)) {
                return Err(not_removed(&e));
            }
            let removed = remove_under(root, path).map_err(|e| not_removed(&e))?;
            if !removed && exists(&under(root, path)) {
                return Err(not_removed(&std::io::ErrorKind::NotADirectory.into()));
            }
            prune_empty_parents(root, path);
        }
        if let Some(path) = &run.current {
            prune_empty_parents(root, path);
        }
        Ok(())
    }

    /// Sizes the item, then copies it (I4, I6, I8, I9).
    fn item(&mut self, item: &Item, run: &mut Run) -> Result<(), Stop> {
        self.check_halt()?;
        if first_link(self.top, parent_of(&item.path))
            .map_err(|_| Stop::Io)?
            .is_some()
        {
            run.skip(item.path.clone(), CopySkipReason::Link);
            return Ok(());
        }
        if nested_above(self.top, &item.path, &mut self.nested).is_some() {
            run.skip(item.path.clone(), CopySkipReason::NestedRepo);
            return Ok(());
        }
        let mut copied = Vec::new();
        for mut file in self.size_up(item, run, Vec::new())? {
            if file.hard_linked {
                run.skip(file.path, CopySkipReason::HardLink);
            } else if file.online_only {
                run.skip(file.path, CopySkipReason::OnlineOnly);
            } else {
                let before = (run.copied.len(), run.copied_bytes);
                self.copy(run, file.path.clone())?;
                if run.copied.len() > before.0 {
                    file.size = run.copied_bytes - before.1;
                    copied.push(file);
                }
            }
        }
        self.still_fits(item, run, copied)
    }

    /// Adds the item's files not seen yet to the known ones, or stops where they pass a cap (I9).
    fn size_up(
        &mut self,
        item: &Item,
        run: &mut Run,
        mut files: Vec<Found>,
    ) -> Result<Vec<Found>, Stop> {
        run.stack.push(item.path.clone());
        while !run.stack.is_empty() {
            let found = self.scan(run, &files)?;
            files.extend(self.ignored_in_clone(item, run, found)?);
            (run.files, run.bytes) = size_of(&files);
            self.fits(run.files, run.bytes)?;
        }
        Ok(files)
    }

    /// Gives up a copied item that new files took past a cap meanwhile; a second look that can't finish keeps it (I9).
    fn still_fits(&mut self, item: &Item, run: &mut Run, copied: Vec<Found>) -> Result<(), Stop> {
        if copied.is_empty() {
            return Ok(());
        }
        let mut again = Run {
            seen: std::mem::take(&mut run.seen),
            rules: run.rules.clone(),
            ruled_out: run.ruled_out.clone(),
            ..Run::default()
        };
        match self.size_up(item, &mut again, copied) {
            Err(stop @ (Stop::Cap(_) | Stop::Fatal(_))) => {
                (run.files, run.bytes) = (again.files, again.bytes);
                Err(stop)
            }
            Ok(_) | Err(Stop::Io | Stop::Time) => Ok(()),
        }
    }

    fn fits(&self, files: u64, bytes: u64) -> Result<(), Stop> {
        if files > self.files_left {
            Err(Stop::Cap(CopySkipReason::CountCap))
        } else if bytes > self.bytes_left {
            Err(Stop::Cap(CopySkipReason::SizeCap))
        } else {
            Ok(())
        }
    }

    /// Looks at the item's next entries, never into a link or nested repository, until the end or until what it found would pass a cap (I4, I9).
    fn scan(&self, run: &mut Run, known: &[Found]) -> Result<Vec<Found>, Stop> {
        (run.files, run.bytes) = size_of(known);
        let mut found = Vec::new();
        while let Some(path) = run.stack.pop() {
            self.check_halt()?;
            let abs = under(self.top, &path);
            let info = fsinfo::entry_info(&abs).map_err(|_| Stop::Io)?;
            if is_link(info) || (info.is_directory() && info.is_reparse_point()) {
                run.skip(path, CopySkipReason::Link);
                continue;
            }
            if info.is_directory() {
                let mut names = Vec::new();
                for entry in fs::read_dir(&abs).map_err(|_| Stop::Io)? {
                    let entry = entry.map_err(|_| Stop::Io)?;
                    names.push(entry.file_name().to_string_lossy().into_owned());
                }
                if names.iter().any(|name| is_git_name(name)) {
                    run.skip(path, CopySkipReason::NestedRepo);
                    continue;
                }
                // A folder's `.gitignore` comes first, so a scan stopped early has every rule for the files it found.
                names.sort_by_key(|name| (name.eq_ignore_ascii_case(".gitignore"), name.clone()));
                let ignore_files =
                    names.partition_point(|name| !name.eq_ignore_ascii_case(".gitignore"));
                names[..ignore_files].reverse();
                run.stack
                    .extend(names.into_iter().map(|name| format!("{path}/{name}")));
                continue;
            }
            let key = path.to_lowercase();
            if self.done.contains(&key) || !run.seen.insert(key) {
                continue;
            }
            let file = Found {
                path,
                size: info.size,
                hard_linked: info.is_hard_linked(),
                online_only: info.is_online_only(),
            };
            if file.copyable() {
                run.files += 1;
                run.bytes = run.bytes.saturating_add(file.size);
            }
            found.push(file);
            if self.fits(run.files, run.bytes).is_err() {
                break;
            }
        }
        Ok(found)
    }

    /// Drops and lists the files the clone would not ignore, asked in one git call that also sees the item's own ignore files (I6).
    fn ignored_in_clone(
        &mut self,
        item: &Item,
        run: &mut Run,
        found: Vec<Found>,
    ) -> Result<Vec<Found>, Stop> {
        let (asked, own): (Vec<Found>, Vec<Found>) = found.into_iter().partition(|file| {
            !self.own.is_file(&file.path) && !exists(&under(&self.m.root, &file.path))
        });
        for file in own {
            if file.is_ignore_file() {
                let from = under(&self.m.root, &file.path);
                self.add_rules(item, run, &file.path, &from)?;
            }
            run.skip(file.path, CopySkipReason::NotIgnored);
        }
        if asked.is_empty() {
            return Ok(asked);
        }
        let mut own_rules = Vec::new();
        for file in asked.iter().filter(|f| f.is_ignore_file() && f.copyable()) {
            let from = under(self.top, &file.path);
            if self.add_rules(item, run, &file.path, &from)? {
                own_rules.push(file.path.clone());
            }
        }
        let ignored = self.check_ignore(run, &asked)?;
        run.ruled_out.extend(
            own_rules
                .iter()
                .filter(|path| !ignored.contains(*path))
                .map(|path| parent_of(path).to_owned()),
        );
        let mut kept = Vec::with_capacity(asked.len());
        for file in asked {
            let ruled_out = run
                .ruled_out
                .iter()
                .any(|folder| is_below(&file.path, folder));
            if ignored.contains(&file.path) && !ruled_out {
                kept.push(file);
            } else {
                run.skip(file.path, CopySkipReason::NotIgnored);
            }
        }
        Ok(kept)
    }

    /// Adds one ignore file to the folder the clone-side check reads, which starts with the clone's own ignore files above the item; false when a skip rule keeps it out.
    fn add_rules(
        &mut self,
        item: &Item,
        run: &mut Run,
        path: &str,
        from: &Path,
    ) -> Result<bool, Stop> {
        let staging = self.staging()?;
        let rules = if let Some(rules) = &run.rules {
            rules.clone()
        } else {
            let rules = staging.join("rules");
            remove_entry(&rules).map_err(|_| Stop::Io)?;
            fs::create_dir(&rules).map_err(|_| Stop::Io)?;
            run.rules = Some(rules.clone());
            let mut folder = item.path.as_str();
            while !folder.is_empty() {
                folder = parent_of(folder);
                let ignore_file = format!("{folder}/.gitignore");
                let above = under(&self.m.root, &ignore_file);
                if exists(&above) {
                    self.stage_rules(&above, &under(&rules, &ignore_file), &staging)?;
                }
            }
            rules
        };
        self.stage_rules(from, &under(&rules, path), &staging)
    }

    fn stage_rules(&self, from: &Path, to: &Path, staging: &Path) -> Result<bool, Stop> {
        let made = &mut MadeDirs::new();
        match copy_file(from, to, staging, made, Some(MAX_BYTES), self.halt) {
            Ok(CopyOutcome::Copied(_)) => Ok(true),
            Ok(CopyOutcome::Skipped(_)) => Ok(false),
            Err(_) => Err(self.failed()),
        }
    }

    /// The files git ignores with the clone's rules, and the item's own once they are staged.
    fn check_ignore(&self, run: &Run, files: &[Found]) -> Result<HashSet<String>, Stop> {
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        let list = TempFile::nul_list(&self.m.env.tmp(), &paths).map_err(|_| Stop::Io)?;
        let git_dir = self.m.root.join(".git");
        let at = match &run.rules {
            Some(rules) => At::CloneRules {
                git_dir: &git_dir,
                work_tree: rules,
            },
            None => self.m.at(),
        };
        let out = self
            .m
            .git
            .run(
                at,
                Call::new(["check-ignore", "-z", "--no-index", "--stdin"])
                    .stdin(list.path())
                    .timeout(left(self.halt))
                    .cancel(Some(self.halt.cancel)),
            )
            .map_err(|_| self.failed())?;
        if !out.ok && out.code != Some(1) {
            return Err(Stop::Io);
        }
        Ok(out.nul_list().into_iter().collect())
    }

    /// Copies one file through the staging folder, never past the bytes the cap leaves (L2, I9).
    fn copy(&mut self, run: &mut Run, path: String) -> Result<(), Stop> {
        self.check_halt()?;
        let parent = parent_of(&path);
        let linked = if let Some(linked) = self.clone_folders.get(parent) {
            *linked
        } else {
            let linked = first_link(&self.m.root, parent)
                .map_err(|_| Stop::Io)?
                .is_some();
            self.clone_folders.insert(parent.to_owned(), linked);
            linked
        };
        if linked {
            run.skip(path, CopySkipReason::Link);
            return Ok(());
        }
        let staging = self.staging()?;
        let src = under(self.top, &path);
        let dst = under(&self.m.root, &path);
        run.current = Some(path.clone());
        #[cfg(feature = "test-support")]
        if crate::seams::ignored_copy_fault(&src).is_some() {
            return Err(Stop::Io);
        }
        let room = self.bytes_left.saturating_sub(run.copied_bytes);
        match copy_file(&src, &dst, &staging, &mut run.made, Some(room), self.halt) {
            Ok(CopyOutcome::Copied(bytes)) => {
                run.copied_bytes += bytes;
                run.copied.push(path);
            }
            Ok(CopyOutcome::Skipped(CopySkipReason::SizeCap)) => {
                return Err(Stop::Cap(CopySkipReason::SizeCap));
            }
            Ok(CopyOutcome::Skipped(reason)) => run.skip(path, reason),
            Err(_) => return Err(self.failed()),
        }
        run.current = None;
        Ok(())
    }
}

/// The files that would be copied and their size.
fn size_of(files: &[Found]) -> (u64, u64) {
    files
        .iter()
        .filter(|file| file.copyable())
        .fold((0, 0), |(files, bytes), file| {
            (files + 1, bytes.saturating_add(file.size))
        })
}

fn left(halt: Halt<'_>) -> Duration {
    halt.deadline
        .saturating_duration_since(Instant::now())
        .max(Duration::from_millis(1))
}

fn not_removed(e: &std::io::Error) -> Fail {
    Fail::Msg(format!(
        "an ignored file could not be taken out of the copy again: {e}"
    ))
}

/// The staging folder beside a clone folder, under `svwt` (L2).
fn staging_path(clone: &Path) -> PathBuf {
    let mut name = clone.file_name().unwrap_or_default().to_owned();
    name.push(STAGING_SUFFIX);
    clone.with_file_name(name)
}

/// Whether a name under `svwt` is a staging folder's: a clone folder's, `<short>` or `<short>-<n>`, with the suffix (L2).
pub(super) fn is_staging_name(name: &str) -> bool {
    let Some(clone) = name.strip_suffix(STAGING_SUFFIX) else {
        return false;
    };
    let (short, n) = clone.split_once('-').unwrap_or((clone, "2"));
    short.len() == 8
        && short.bytes().all(|b| b.is_ascii_hexdigit())
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
}

/// The checkout's ignored entries as git lists them, a wholly ignored folder as one entry (I2).
fn ignored_entries(m: &Making<'_>, top: &Path, halt: Halt<'_>) -> Result<Vec<String>, Stop> {
    let args = [
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
    ];
    let call = Call::new(args)
        .timeout(left(halt))
        .cancel(Some(halt.cancel));
    match m.git.run(At::Checkout(top), call) {
        Ok(out) if out.ok => Ok(out.nul_list()),
        Err(e @ (GitFail::Cancelled | GitFail::NotLocal)) => Err(Stop::Fatal(Fail::Git(e))),
        failed => Err(not_listed(&failed, halt)),
    }
}

/// What a failed listing means: the time limit, or a failure whose cause is logged (I10).
fn not_listed(failed: &Result<Out, GitFail>, halt: Halt<'_>) -> Stop {
    if halt.halted() {
        return Stop::Time;
    }
    match failed {
        Ok(out) => tracing::warn!(code = ?out.code, "git could not list the ignored files"),
        Err(e) => tracing::warn!(cause = ?e, "git could not list the ignored files"),
    }
    Stop::Io
}

/// The entries the list matches, in the list's order then by path, without one inside a folder that is taken no later (I2, I8).
fn items_of(globs: &RepoGlobs, top: &Path, entries: &[String]) -> Vec<Item> {
    let mut items: Vec<Item> = entries
        .iter()
        .filter_map(|entry| {
            let path = entry.trim_end_matches('/');
            if path.split('/').any(is_git_name) {
                return None;
            }
            // git lists some folder links without the slash.
            let listed_folder = path.len() < entry.len();
            let folder = listed_folder
                || (globs.first_match(path, false).is_none()
                    && globs.first_match(path, true).is_some()
                    && fsinfo::entry_info(&under(top, path)).is_ok_and(EntryInfo::is_directory));
            let rank = globs.first_match(path, folder)?;
            Some(Item {
                path: path.to_owned(),
                rank,
                folder,
            })
        })
        .collect();
    items.sort_by(|a, b| (a.rank, &a.path).cmp(&(b.rank, &b.path)));
    let mut folders = HashSet::new();
    items.retain(|item| {
        let inside = is_or_is_below(&folders, &item.path);
        if item.folder && !inside {
            folders.insert(item.path.to_lowercase());
        }
        !inside
    });
    items
}

/// Copies the listed ignored files into the clone, or nothing while the config is held or unreadable (F2, F3, I); an error fails preparation.
pub(super) fn copy_ignored(
    m: &Making<'_>,
    store: &Store,
    info: &CheckoutInfo,
    view: &ProjectConfigView,
    copied_in: &[String],
    deadline: Instant,
) -> Result<IgnoredCopy, Fail> {
    let list = match &view.current {
        Some(config) if view.state == ProjectConfigState::Ok => &config.copy_ignored,
        _ => {
            return Ok(IgnoredCopy {
                report: Some(IgnoredCopyReport {
                    held: true,
                    ..IgnoredCopyReport::default()
                }),
                items: Vec::new(),
                wrote: false,
            });
        }
    };
    if list.is_empty() {
        return Ok(IgnoredCopy::default());
    }
    let halt = Halt {
        cancel: m.cancel,
        deadline,
    };
    let (files_left, bytes_left) = caps();
    let mut copier = Copier {
        m,
        top: &info.top_path,
        halt,
        own: Tracked::default(),
        staging: staging_path(&m.root),
        staged: false,
        files_left,
        bytes_left,
        done: HashSet::new(),
        clone_folders: HashMap::new(),
        nested: HashMap::new(),
        report: IgnoredCopyReport::default(),
        items: Vec::new(),
        wrote: false,
    };
    let taken = match find_items(m, info, list, copied_in, halt) {
        Ok((items, own)) => {
            copier.own = own;
            copier.take(&items)
        }
        Err(Stop::Fatal(fail)) => Err(fail),
        Err(Stop::Time) => {
            copier.report.timed_out = true;
            Ok(())
        }
        Err(Stop::Io | Stop::Cap(_)) => {
            copier.report.list_failed = true;
            Ok(())
        }
    };
    if copier.staged {
        discard_folder(m.env, store, &copier.staging);
    }
    taken?;
    Ok(IgnoredCopy {
        report: Some(copier.report),
        items: copier.items,
        wrote: copier.wrote,
    })
}

/// The items to take, and the files the clone already holds: the base commit's and copy-in's.
fn find_items(
    m: &Making<'_>,
    info: &CheckoutInfo,
    list: &[String],
    copied_in: &[String],
    halt: Halt<'_>,
) -> Result<(Vec<Item>, Tracked), Stop> {
    let globs = RepoGlobs::new(list).map_err(|_| {
        tracing::warn!("the list of ignored files to copy is not valid");
        Stop::Io
    })?;
    let entries = ignored_entries(m, &info.top_path, halt)?;
    let items = items_of(&globs, &info.top_path, &entries);
    if items.is_empty() {
        return Ok((items, Tracked::default()));
    }
    let call = Call::new(["ls-files", "-z"])
        .timeout(left(halt))
        .cancel(Some(halt.cancel));
    let mut own = match m.git.run(m.at(), call) {
        Ok(out) if out.ok => out.nul_list(),
        Err(GitFail::Cancelled) => return Err(Stop::Fatal(Fail::Git(GitFail::Cancelled))),
        failed => return Err(not_listed(&failed, halt)),
    };
    own.extend_from_slice(copied_in);
    Ok((items, Tracked::new(&own)))
}
