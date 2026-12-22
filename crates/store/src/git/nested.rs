//! One walk over a checkout for the repos nested in it (P2.2 N1).

use std::fs;
use std::io;
use std::os::windows::fs::FileTypeExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use svapna_winsys::fsinfo;

use super::local_data::{self, Behind};
use super::run::{Cancel, GitFail};

const THREADS: usize = 4;

struct Queue {
    folders: Vec<PathBuf>,
    /// How many threads are in a folder and may add more.
    busy: usize,
    failed: Option<GitFail>,
}

struct Walk<'a> {
    top: &'a Path,
    cancel: Option<&'a (dyn Cancel + Sync)>,
    deadline: Instant,
    queue: Mutex<Queue>,
    changed: Condvar,
}

/// Checks the git data of every repo nested below `top`, never following a link but looking one step behind each junction; `top`'s own is each call's to check.
/// # Errors
/// `NotLocal` when one leads elsewhere or that can't be told; `Cancelled`; `Timeout` at the deadline.
pub fn check_nested(
    top: &Path,
    cancel: Option<&(dyn Cancel + Sync)>,
    deadline: Instant,
) -> Result<(), GitFail> {
    let walk = Walk {
        top,
        cancel,
        deadline,
        queue: Mutex::new(Queue {
            folders: vec![top.to_owned()],
            busy: 0,
            failed: None,
        }),
        changed: Condvar::new(),
    };
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| walk.work());
        }
    });
    let failed = walk.lock().failed.take();
    match failed {
        Some(fail) => {
            if matches!(fail, GitFail::NotLocal) {
                local_data::log_stop();
            }
            Err(fail)
        }
        None => Ok(()),
    }
}

impl Walk<'_> {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut behind = Behind::new(self.top);
        while let Some(folder) = self.next() {
            let below = self.visit(&folder, behind.as_mut());
            let mut queue = self.lock();
            queue.busy -= 1;
            match below {
                Ok(below) => queue.folders.extend(below),
                Err(fail) => {
                    queue.failed.get_or_insert(fail);
                }
            }
            drop(queue);
            self.changed.notify_all();
        }
    }

    /// The next folder; `None` once all are done or one failed.
    fn next(&self) -> Option<PathBuf> {
        let mut queue = self.lock();
        loop {
            if queue.failed.is_some() {
                return None;
            }
            if let Some(folder) = queue.folders.pop() {
                queue.busy += 1;
                return Some(folder);
            }
            if queue.busy == 0 {
                return None;
            }
            queue = self
                .changed
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The folders directly in `folder`, its own repo checked.
    fn visit(
        &self,
        folder: &Path,
        mut behind: Option<&mut Behind<'_>>,
    ) -> Result<Vec<PathBuf>, GitFail> {
        if self.cancel.is_some_and(Cancel::is_cancelled) {
            return Err(GitFail::Cancelled);
        }
        if Instant::now() >= self.deadline {
            return Err(GitFail::Timeout);
        }
        let entries = match fsinfo::verbatim(folder).and_then(fs::read_dir) {
            Ok(entries) => entries,
            Err(e) if local_data::is_missing(&e) => return Ok(Vec::new()),
            // Passed over, as git does; its own repo is still checked.
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                return self.check(folder).map(|()| Vec::new());
            }
            Err(_) => return Err(GitFail::NotLocal),
        };
        let mut below = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| GitFail::NotLocal)?;
            let kind = entry.file_type().map_err(|_| GitFail::NotLocal)?;
            if entry.file_name().eq_ignore_ascii_case(".git") {
                self.check(folder)?;
            } else if kind.is_dir() {
                below.push(folder.join(entry.file_name()));
            } else if kind.is_symlink_dir() {
                let link = folder.join(entry.file_name());
                if !behind.as_mut().is_some_and(|b| b.is_local(&link)) {
                    return Err(GitFail::NotLocal);
                }
            }
        }
        Ok(below)
    }

    fn check(&self, folder: &Path) -> Result<(), GitFail> {
        if folder == self.top || local_data::is_nested_local(folder, self.top) {
            Ok(())
        } else {
            Err(GitFail::NotLocal)
        }
    }
}
