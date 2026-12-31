//! A copy of memory in another svapna home, for the trial nights (V2.5 D6 T2).

use std::fs::{self, File};
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use svapna_store::layout::{memory_git_dir, memory_state_path};

use crate::error::{MemoryError, NotNow};
use crate::repo::MemoryRepo;
use crate::state::StateName;

const REPARSE_POINT: u32 = 0x400;
/// How long the look at where memory stands may take.
const LOOK: Duration = Duration::from_secs(10);

impl MemoryRepo {
    /// Copies memory and its state file, as they are at one moment, into the home `to`, which has neither yet; a write waits until it is done.
    /// # Errors
    /// `NotNow` unless memory is `ok` with no change unfinished, and `Io` for a file that can't be copied; what is there by then stays.
    pub fn copy_to(&self, to: &Path) -> Result<(), MemoryError> {
        let reader = &self.core.reader;
        reader.state.wait(None);
        let lock = reader.lock.exclusive_wait();
        self.is_ok()?;
        let held = self.core.begin(lock)?;
        // Someone else may have moved it since svapna last looked, and a copy of that would be on hold for ever.
        if let Some(live) = reader.live_under(&held.hold, Instant::now() + LOOK)? {
            reader.state.saw(live);
        }
        self.is_ok()?;
        if self.has_pending() {
            let reason = NotNow::Pending;
            return Err(MemoryError::NotNow { reason });
        }
        copy_folder(&memory_git_dir(&reader.home), &memory_git_dir(to))?;
        copy_file(&memory_state_path(&reader.home), &memory_state_path(to))
    }

    fn is_ok(&self) -> Result<(), MemoryError> {
        let state = self.core.reader.state.status().state;
        if state == StateName::Ok {
            return Ok(());
        }
        let reason = NotNow::State(state);
        Err(MemoryError::NotNow { reason })
    }
}

fn at<T>(path: &Path, done: io::Result<T>) -> Result<T, MemoryError> {
    done.map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "memory can't be copied");
        MemoryError::Io {
            path: path.to_path_buf(),
        }
    })
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), MemoryError> {
    at(to, fs::create_dir(to))?;
    for entry in at(from, fs::read_dir(from))? {
        let entry = at(from, entry)?;
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        let data = at(&path, fs::symlink_metadata(&path))?;
        if data.file_attributes() & REPARSE_POINT != 0 {
            return at(&path, Err(io::Error::other("a link")));
        }
        if data.is_dir() {
            copy_folder(&path, &to)?;
        } else {
            copy_file(&path, &to)?;
        }
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<(), MemoryError> {
    let copied = || {
        let mut file = File::create_new(to)?;
        io::copy(&mut File::open(from)?, &mut file)?;
        file.sync_all()
    };
    at(from, copied())
}
