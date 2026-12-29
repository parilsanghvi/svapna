//! Test-only hooks on the steps of a store file's flush, built only with the `test-support` feature (issue 340).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// A step of an append or flush on one file, before it runs or once Windows has answered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStep<'a> {
    /// About to write these bytes; a fault first writes as many of them as it says.
    Write(&'a [u8]),
    /// These bytes were written.
    Written(&'a [u8]),
    /// About to flush the file to disk.
    Flush,
    /// The file is on the disk.
    Flushed,
    /// About to take back what the last write left.
    TakeBack,
    /// The file is as it was before that write, on the disk too.
    TakenBack,
}

/// Makes a step fail with `error`, a write after its first `written` bytes.
#[derive(Debug)]
pub struct Fault {
    /// The bytes written first; only for [`FileStep::Write`].
    pub written: usize,
    /// The error the step fails with.
    pub error: io::Error,
}

/// Called at each step with the file, on any thread; what it gives fails the step, unless it is over.
pub type FileHook = Box<dyn FnMut(&Path, FileStep<'_>) -> Option<Fault> + Send>;

static HOOKS: Mutex<Vec<(PathBuf, FileHook)>> = Mutex::new(Vec::new());

/// Removes its hook when dropped.
#[derive(Debug)]
pub struct Hooked(PathBuf);

impl Drop for Hooked {
    fn drop(&mut self) {
        let mut hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
        hooks.retain(|(under, _)| *under != self.0);
    }
}

/// Calls `hook` for every file under `folder` until the guard is dropped; one hook a folder, and it must not use the store.
#[must_use]
pub fn on_file_steps(folder: &Path, hook: FileHook) -> Hooked {
    let mut hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    hooks.retain(|(under, _)| under != folder);
    hooks.push((folder.to_path_buf(), hook));
    Hooked(folder.to_path_buf())
}

pub(crate) fn file_step(file: &Path, step: FileStep<'_>) -> Option<Fault> {
    let mut hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, hook) = hooks
        .iter_mut()
        .find(|(under, _)| file.starts_with(under))?;
    hook(file, step)
}
