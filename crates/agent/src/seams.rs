//! Test-only counters and hooks for perf PR 2C (Q15, Q29), built only with the `test-support` feature; each thread has its own but [`ObjectReads`] and [`HeldHook`].

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What the clone walk did on this thread (Z6.4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkCounts {
    /// Folder listings read.
    pub listings: u64,
    /// `entry_info` calls on a folder's `.gitignore`.
    pub ignore_probes: u64,
    /// `.gitignore` matchers pushed.
    pub matchers_pushed: u64,
    /// `.git` probes on subfolders.
    pub git_probes: u64,
    /// The most folder listings held at once.
    pub max_live_listings: u64,
}

/// One step of the clone walk, recorded only while [`record_walk_events`] is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalkEvent {
    /// The walk entered a folder.
    Entered(PathBuf),
    /// A folder's listing was read, with its number of entries.
    Listed(PathBuf, usize),
    /// `entry_info` ran on this `.gitignore` path.
    IgnoreProbe(PathBuf),
    /// A matcher from the folder's `.gitignore` was pushed.
    MatcherPushed(PathBuf),
    /// A listed entry was evaluated.
    Evaluated(PathBuf),
    /// The `.git` probe ran under this subfolder.
    GitProbe(PathBuf),
    /// A folder's listing was dropped.
    ListingDropped(PathBuf),
}

/// What one or more `parse_status` calls did on this thread (Z6.5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatusCounts {
    /// Parent folders listed, failed listings included.
    pub listings: u64,
    /// Listings that failed and were kept as no names.
    pub failed_listings: u64,
    /// `symlink_metadata` calls on status paths.
    pub symlink_metadata: u64,
}

/// What the completion judge's hook read from one clone's git, on any thread (O5 I9, K9).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectReads {
    /// Blobs whose size was asked for, by id.
    pub sized: Vec<String>,
    /// Blobs whose bytes were read, by id.
    pub read: Vec<String>,
    /// Diffs run.
    pub diffs: u64,
}

/// What copy-in did on this thread (Z6.7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CopyCounts {
    /// `create_dir_all` calls for destinations' parent folders.
    pub create_dir_all: u64,
}

/// Called before each 64 KB read of a copy with the source and the bytes copied so far; may panic or cancel.
pub type ChunkHook = Box<dyn FnMut(&Path, u64)>;
/// Called when a copy's temp file is made, with its path.
pub type TempHook = Box<dyn FnMut(&Path)>;
/// Called before each `create_dir_all` of a copy-in destination's parent with that folder; an error fails that call.
pub type DirCreateFault = Box<dyn FnMut(&Path) -> Option<io::Error>>;
/// Called before each write to a copy's temp file with the bytes written so far; an error fails that write.
pub type WriteFault = Box<dyn FnMut(u64) -> Option<io::Error>>;
/// Called before each rename attempt with the attempt number from 1; an error fails that attempt.
pub type RenameFault = Box<dyn FnMut(u32) -> Option<io::Error>>;

/// Called before each file of the ignored copy with its source; an error fails that file (O2 I10).
pub type IgnoredCopyFault = Box<dyn FnMut(&Path) -> Option<io::Error>>;
/// Called before each file of a rolled-back ignored item is removed from the clone, with its path; an error fails the removal (O2 L2).
pub type ItemRemoveFault = Box<dyn FnMut(&Path) -> Option<io::Error>>;

/// A point of a catch-up a test can stop, fail or copy at (catch-up R1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatchUpStep {
    /// About to read this file of the folder.
    Reading(String),
    /// The look is over and the folder's lock is free.
    Looked,
    /// The commit is made and held by svapna's ref.
    Committed,
    /// `catchUpStarted` is stored.
    Started,
    /// The copy's branch, indexes and files are at the commit.
    Moved,
    /// The note is stored.
    Noted,
    /// `caughtUp` is stored.
    Stored,
}

/// A point of a bring-back a test can log or stop at (issue 340 FS1, FS5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BringStep {
    /// About to change the folder for the first time.
    Folder,
    /// About to move the private copy's branch.
    Branch,
    /// The backup folder is gone.
    BackupsGone,
    /// svapna's ref on the kept commit is gone.
    RefGone,
}

/// Called at each step of a bring-back on this thread.
pub type BringHook = Box<dyn FnMut(BringStep)>;

/// Called at each step of a catch-up; may panic or cancel.
pub type CatchUpHook = Box<dyn FnMut(&CatchUpStep)>;

#[derive(Default)]
struct CopyHooks {
    chunk: Option<ChunkHook>,
    temp: Option<TempHook>,
    write: Option<WriteFault>,
    rename: Option<RenameFault>,
    dir_create: Option<DirCreateFault>,
    ignored_copy: Option<IgnoredCopyFault>,
    item_remove: Option<ItemRemoveFault>,
}

thread_local! {
    static RELATIVE_PATHS: Cell<u64> = const { Cell::new(0) };
    static WALK: Cell<WalkCounts> = const {
        Cell::new(WalkCounts {
            listings: 0,
            ignore_probes: 0,
            matchers_pushed: 0,
            git_probes: 0,
            max_live_listings: 0,
        })
    };
    static LIVE_LISTINGS: Cell<u64> = const { Cell::new(0) };
    static WALK_EVENTS: RefCell<Option<Vec<WalkEvent>>> = const { RefCell::new(None) };
    static STATUS: Cell<StatusCounts> = const {
        Cell::new(StatusCounts {
            listings: 0,
            failed_listings: 0,
            symlink_metadata: 0,
        })
    };
    static COPY: Cell<CopyCounts> = const { Cell::new(CopyCounts { create_dir_all: 0 }) };
    static MARKED_DIRS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    static COPY_TIMEOUT: Cell<Option<Duration>> = const { Cell::new(None) };
    static IGNORED_CAPS: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
    static INSTALL_LIMIT: Cell<Option<u32>> = const { Cell::new(None) };
    static INSTALL_JOB_STUCK: Cell<bool> = const { Cell::new(false) };
    static INSTALL_RESET_FAILS: Cell<bool> = const { Cell::new(false) };
    static COPY_HOOKS: RefCell<CopyHooks> = RefCell::new(CopyHooks::default());
    static CATCH_UP: RefCell<Option<CatchUpHook>> = const { RefCell::new(None) };
    static BRING: RefCell<Option<BringHook>> = const { RefCell::new(None) };
}

/// Workspace-relative paths `search` built since the last call, the count then reset (Z6.3).
#[must_use]
pub fn take_relative_paths() -> u64 {
    RELATIVE_PATHS.with(|c| c.replace(0))
}

pub(crate) fn relative_path_built() {
    RELATIVE_PATHS.with(|c| c.set(c.get() + 1));
}

/// The clone walk's counts since the last call, then reset (Z6.4).
#[must_use]
pub fn take_walk_counts() -> WalkCounts {
    WALK.with(|c| c.replace(WalkCounts::default()))
}

fn walk_count(f: impl FnOnce(&mut WalkCounts)) {
    WALK.with(|c| {
        let mut counts = c.get();
        f(&mut counts);
        c.set(counts);
    });
}

/// Starts or stops recording the clone walk's events; starting clears the log.
pub fn record_walk_events(on: bool) {
    WALK_EVENTS.with(|e| *e.borrow_mut() = on.then(Vec::new));
}

/// The walk events recorded since the last call, the log then cleared and recording left as it was.
#[must_use]
pub fn take_walk_events() -> Vec<WalkEvent> {
    WALK_EVENTS.with(|e| e.borrow_mut().as_mut().map_or_default(std::mem::take))
}

pub(crate) fn walk_event(event: impl FnOnce() -> WalkEvent) {
    WALK_EVENTS.with(|e| {
        if let Some(log) = e.borrow_mut().as_mut() {
            log.push(event());
        }
    });
}

pub(crate) fn walk_ignore_probe(path: &Path) {
    walk_count(|c| c.ignore_probes += 1);
    walk_event(|| WalkEvent::IgnoreProbe(path.to_path_buf()));
}

pub(crate) fn walk_matcher_pushed(dir: &Path) {
    walk_count(|c| c.matchers_pushed += 1);
    walk_event(|| WalkEvent::MatcherPushed(dir.to_path_buf()));
}

pub(crate) fn walk_git_probe(dir: &Path) {
    walk_count(|c| c.git_probes += 1);
    walk_event(|| WalkEvent::GitProbe(dir.to_path_buf()));
}

/// A folder's listing held by the walk; dropping it marks the listing dropped.
pub(crate) struct LiveListing(PathBuf);

impl LiveListing {
    pub(crate) fn new(dir: &Path, entries: usize) -> Self {
        let live = LIVE_LISTINGS.with(|l| {
            l.set(l.get() + 1);
            l.get()
        });
        walk_count(|c| {
            c.listings += 1;
            c.max_live_listings = c.max_live_listings.max(live);
        });
        walk_event(|| WalkEvent::Listed(dir.to_path_buf(), entries));
        Self(dir.to_path_buf())
    }
}

impl Drop for LiveListing {
    fn drop(&mut self) {
        LIVE_LISTINGS.with(|l| l.set(l.get().saturating_sub(1)));
        walk_event(|| WalkEvent::ListingDropped(self.0.clone()));
    }
}

/// The status pass's counts since the last call, then reset (Z6.5).
#[must_use]
pub fn take_status_counts() -> StatusCounts {
    STATUS.with(|c| c.replace(StatusCounts::default()))
}

pub(crate) fn status_count(f: impl FnOnce(&mut StatusCounts)) {
    STATUS.with(|c| {
        let mut counts = c.get();
        f(&mut counts);
        c.set(counts);
    });
}

fn object_reads() -> MutexGuard<'static, BTreeMap<PathBuf, ObjectReads>> {
    static READS: Mutex<BTreeMap<PathBuf, ObjectReads>> = Mutex::new(BTreeMap::new());
    READS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The hook's reads in the clone at `root` since the last call, then reset (O5 I9, K9).
#[must_use]
pub fn take_object_reads(root: &Path) -> ObjectReads {
    object_reads().remove(root).unwrap_or_default()
}

pub(crate) fn object_read(root: &Path, f: impl FnOnce(&mut ObjectReads)) {
    f(object_reads().entry(root.to_path_buf()).or_default());
}

/// Called with a run file's path once it is held, before any of it is read (A3 S2, S3).
pub type HeldHook = Box<dyn FnMut(&Path) + Send>;

static HELD: Mutex<Vec<(PathBuf, HeldHook)>> = Mutex::new(Vec::new());

/// Removes its hook when dropped.
#[derive(Debug)]
pub struct HeldHooked(PathBuf);

impl Drop for HeldHooked {
    fn drop(&mut self) {
        let mut hooks = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        hooks.retain(|(under, _)| *under != self.0);
    }
}

/// Calls `hook` for each run file under `folder`, on any thread, until the guard is dropped; one hook a folder, and it must not wait.
#[must_use]
pub fn on_held(folder: &Path, hook: HeldHook) -> HeldHooked {
    let mut hooks = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    hooks.retain(|(under, _)| under != folder);
    hooks.push((folder.to_path_buf(), hook));
    HeldHooked(folder.to_path_buf())
}

pub(crate) fn held(path: &Path) {
    let mut hooks = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let ours = |under: &Path| {
        crate::auto::scripts::relative(&path.to_string_lossy(), &under.to_string_lossy())
    };
    if let Some((_, hook)) = hooks.iter_mut().find(|(under, _)| ours(under).is_some()) {
        hook(path);
    }
}

/// Copy-in's counts since the last call, then reset (Z6.7).
#[must_use]
pub fn take_copy_counts() -> CopyCounts {
    COPY.with(|c| c.replace(CopyCounts::default()))
}

pub(crate) fn copy_count(f: impl FnOnce(&mut CopyCounts)) {
    COPY.with(|c| {
        let mut counts = c.get();
        f(&mut counts);
        c.set(counts);
    });
}

/// The parent folders copy-in marked as made since the last call, in mark order, the log then cleared (Z6.7).
#[must_use]
pub fn take_marked_dirs() -> Vec<PathBuf> {
    MARKED_DIRS.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

pub(crate) fn dir_marked(dir: &Path) {
    MARKED_DIRS.with(|d| d.borrow_mut().push(dir.to_path_buf()));
}

/// Sets the copy's limit for prepares on this thread, `None` for the real 10 minutes (C4, Q29).
pub fn set_copy_timeout(timeout: Option<Duration>) {
    COPY_TIMEOUT.with(|t| t.set(timeout));
}

pub(crate) fn copy_timeout() -> Option<Duration> {
    COPY_TIMEOUT.with(Cell::get)
}

/// Sets the ignored copy's caps on files and bytes for prepares on this thread, `None` for the real ones (O2 I9).
pub fn set_ignored_caps(caps: Option<(u64, u64)>) {
    IGNORED_CAPS.with(|c| c.set(caps));
}

pub(crate) fn ignored_caps() -> Option<(u64, u64)> {
    IGNORED_CAPS.with(Cell::get)
}

/// Sets the install's time limit in seconds for prepares on this thread, `None` for the real one (O2 J5).
pub fn set_install_limit(seconds: Option<u32>) {
    INSTALL_LIMIT.with(|l| l.set(seconds));
}

pub(crate) fn install_limit() -> Option<u32> {
    INSTALL_LIMIT.with(Cell::get)
}

/// Makes installs on this thread end as if a process of theirs could not be stopped (O2 J8).
pub fn set_install_job_stuck(stuck: bool) {
    INSTALL_JOB_STUCK.with(|s| s.set(stuck));
}

pub(crate) fn install_job_stuck() -> bool {
    INSTALL_JOB_STUCK.with(Cell::get)
}

/// Makes the reset after an install fail on this thread, at the next start's recovery too (O2 C5, R2).
pub fn set_install_reset_fails(fails: bool) {
    INSTALL_RESET_FAILS.with(|f| f.set(fails));
}

pub(crate) fn install_reset_fails() -> bool {
    INSTALL_RESET_FAILS.with(Cell::get)
}

/// Sets the fault hook called before each file of the ignored copy (O2 I10).
pub fn set_ignored_copy_fault(hook: Option<IgnoredCopyFault>) {
    COPY_HOOKS.with(|h| h.borrow_mut().ignored_copy = hook);
}

/// Sets the fault hook called before each file of a rolled-back ignored item is removed from the clone (O2 L2).
pub fn set_item_remove_fault(hook: Option<ItemRemoveFault>) {
    COPY_HOOKS.with(|h| h.borrow_mut().item_remove = hook);
}

/// Sets the hook called at each step of a catch-up on this thread.
pub fn set_catch_up_hook(hook: Option<CatchUpHook>) {
    CATCH_UP.with(|h| *h.borrow_mut() = hook);
}

pub(crate) fn catch_up(step: &CatchUpStep) {
    CATCH_UP.with(|h| {
        if let Some(hook) = h.borrow_mut().as_mut() {
            hook(step);
        }
    });
}

/// Sets the hook called at each step of a bring-back on this thread.
pub fn set_bring_hook(hook: Option<BringHook>) {
    BRING.with(|h| *h.borrow_mut() = hook);
}

pub(crate) fn bring(step: BringStep) {
    BRING.with(|h| {
        if let Some(hook) = h.borrow_mut().as_mut() {
            hook(step);
        }
    });
}

/// Sets the hook called before each 64 KB read of a copy.
pub fn set_copy_chunk_hook(hook: Option<ChunkHook>) {
    COPY_HOOKS.with(|h| h.borrow_mut().chunk = hook);
}

/// Sets the hook called when a copy's temp file is made.
pub fn set_copy_temp_hook(hook: Option<TempHook>) {
    COPY_HOOKS.with(|h| h.borrow_mut().temp = hook);
}

/// Sets the fault hook called before each write to a copy's temp file.
pub fn set_copy_write_fault(hook: Option<WriteFault>) {
    COPY_HOOKS.with(|h| h.borrow_mut().write = hook);
}

/// Sets the fault hook called before each rename of a copy's temp file over its destination.
pub fn set_copy_rename_fault(hook: Option<RenameFault>) {
    COPY_HOOKS.with(|h| h.borrow_mut().rename = hook);
}

/// Sets the fault hook called before each `create_dir_all` of a copy-in destination's parent (Z6.7).
pub fn set_dir_create_fault(hook: Option<DirCreateFault>) {
    COPY_HOOKS.with(|h| h.borrow_mut().dir_create = hook);
}

/// Runs a hook taken out of the cell, so it may set hooks itself or panic; it is put back unless it panicked or was replaced.
fn with_hook<H, R>(
    slot: fn(&mut CopyHooks) -> &mut Option<H>,
    run: impl FnOnce(&mut H) -> R,
) -> Option<R> {
    let mut hook = COPY_HOOKS.with(|h| slot(&mut h.borrow_mut()).take())?;
    let out = run(&mut hook);
    COPY_HOOKS.with(|h| {
        let mut hooks = h.borrow_mut();
        let place = slot(&mut hooks);
        if place.is_none() {
            *place = Some(hook);
        }
    });
    Some(out)
}

pub(crate) fn copy_chunk(src: &Path, copied: u64) {
    with_hook(|h| &mut h.chunk, |hook| hook(src, copied));
}

pub(crate) fn copy_temp(path: &Path) {
    with_hook(|h| &mut h.temp, |hook| hook(path));
}

pub(crate) fn copy_write_fault(written: u64) -> Option<io::Error> {
    with_hook(|h| &mut h.write, |hook| hook(written)).flatten()
}

pub(crate) fn copy_rename_fault(attempt: u32) -> Option<io::Error> {
    with_hook(|h| &mut h.rename, |hook| hook(attempt)).flatten()
}

pub(crate) fn dir_create_fault(dir: &Path) -> Option<io::Error> {
    with_hook(|h| &mut h.dir_create, |hook| hook(dir)).flatten()
}

pub(crate) fn ignored_copy_fault(src: &Path) -> Option<io::Error> {
    with_hook(|h| &mut h.ignored_copy, |hook| hook(src)).flatten()
}

pub(crate) fn item_remove_fault(path: &Path) -> Option<io::Error> {
    with_hook(|h| &mut h.item_remove, |hook| hook(path)).flatten()
}
