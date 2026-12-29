//! Setting damaged memory aside, unread and undeleted, and starting an empty one (M1 B).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use svapna_store::layout::{memory_broken_dir, memory_git_dir, memory_state_path, memory_tmp_dir};
use svapna_store::rename_entry;

use crate::error::{MemoryError, NotNow};
use crate::operation::{Core, Step};
use crate::repo::MemoryRepo;
use crate::start::exists;

impl MemoryRepo {
    /// Moves memory into a new `memory.broken-<time>\` and runs the start steps, which make an empty one; the state is then what they found (B3).
    /// # Errors
    /// `NotNow` unless [`crate::MemoryStatus::can_start_fresh`] is true, and `Io` when something can't be moved, which a second call may finish (B5).
    pub fn start_fresh(&self) -> Result<(), MemoryError> {
        self.core.start_fresh()
    }
}

impl Core {
    fn start_fresh(&self) -> Result<(), MemoryError> {
        let reader = &self.reader;
        reader.state.wait(None);
        let lock = reader.lock.exclusive_wait();
        let before = reader.state.status();
        if !before.can_start_fresh {
            return Err(MemoryError::NotNow {
                reason: NotNow::State(before.state),
            });
        }
        reader.reset();
        let folder = self.broken_folder()?;
        self.step(Step::FolderMade);
        let mut moved = Vec::new();
        let set_aside = self.set_aside(&folder, &mut moved);
        let reason = before.reason.map_or_default(|r| r.to_string());
        tracing::warn!(
            state = before.state.as_str(),
            reason,
            folder = %folder.display(),
            moved = moved.join(", "),
            whole = set_aside.is_ok(),
            "memory was set aside"
        );
        if let Err(error) = set_aside {
            if moved.is_empty() {
                let _ = fs::remove_dir(&folder);
            } else {
                reader.state.lost();
            }
            return Err(error);
        }
        reader.state.restart();
        self.start(lock);
        Ok(())
    }

    /// Makes a folder nothing else has (B3 step 3).
    fn broken_folder(&self) -> Result<PathBuf, MemoryError> {
        let now = self.clock.now();
        let mut repeat = 1;
        loop {
            let folder = memory_broken_dir(&self.reader.home, now, repeat);
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(folder),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => repeat += 1,
                Err(error) => {
                    tracing::warn!(%error, folder = %folder.display(), "no folder to set memory aside in");
                    return Err(MemoryError::Io { path: folder });
                }
            }
        }
    }

    /// Moves what there is by rename alone, a link as a link, and names what has moved (B4).
    fn set_aside(&self, folder: &Path, moved: &mut Vec<String>) -> Result<(), MemoryError> {
        let home = &self.reader.home;
        for (from, step) in [
            (memory_git_dir(home), Step::RepoSetAside),
            (memory_state_path(home), Step::StateFileSetAside),
            (memory_tmp_dir(home), Step::TempSetAside),
        ] {
            let name = from.file_name().unwrap_or_default();
            if exists(&from) {
                let to = folder.join(name);
                let name = name.to_string_lossy().into_owned();
                rename_entry(&from, &to).map_err(|error| {
                    tracing::warn!(%error, name, "memory can't be set aside");
                    MemoryError::Io { path: from }
                })?;
                moved.push(name);
            }
            self.step(step);
        }
        Ok(())
    }
}
