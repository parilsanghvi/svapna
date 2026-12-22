//! Reading `refs/heads/live` from the ref files, never through git (M1 E8).

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use svapna_store::git::modes::GitError;
use svapna_store::layout::memory_git_dir;
use svapna_winsys::fsinfo;

use super::object::{Fault, Job, Stance};
use super::session::ObjectKind;
use super::{MAX_REWRITES, MemoryReader, locked};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash};
use crate::layout::LIVE_REF;
use crate::lock::Hold;
use crate::state::{LiveRef, MemoryStatus};

/// `ERROR_SHARING_VIOLATION`.
const ERROR_SHARING_VIOLATION: i32 = 32;
/// How often a sharing violation or an absent ref is read again, and how far apart.
const RETRIES: u32 = 3;
const DELAY: Duration = Duration::from_millis(50);
/// An id and its LF.
const LOOSE_LEN: usize = 65;
const MAX_PACKED: usize = 1024 * 1024;

/// What the ref files say, before the commit is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    Id(Hash),
    Absent,
    Foreign,
}

impl MemoryReader {
    /// What `refs/heads/live` holds now; the state doesn't change unless the trusted commit itself is broken (E8).
    /// # Errors
    /// [`MemoryError`], `Io` when a ref file stays shared or can't be read.
    pub fn read_live(&self, deadline: Instant) -> Result<LiveRef, MemoryError> {
        self.ready(deadline)?;
        self.state.trusted()?;
        self.with_live(deadline, |live| live)
    }

    /// Looks at `live` now, holds memory when it moved without svapna, and gives the state that leaves (X1).
    /// # Errors
    /// [`MemoryError`], as for [`MemoryReader::read_live`]; an unavailable state is not one.
    pub fn check_live(&self, deadline: Instant) -> Result<MemoryStatus, MemoryError> {
        self.ready(deadline)?;
        if self.state.trusted().is_ok() {
            match self.with_live(deadline, |live| self.state.saw(live)) {
                Ok(()) | Err(MemoryError::Unavailable { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(self.state.status())
    }

    /// Reads `live` and uses it before anything can move it.
    fn with_live<T>(
        &self,
        deadline: Instant,
        mut then: impl FnMut(LiveRef) -> T,
    ) -> Result<T, MemoryError> {
        self.under_shared(deadline, |hold| {
            Ok(self.live_under(hold, deadline)?.map(&mut then))
        })
    }

    /// Runs `read` under a shared hold of its own, again each time it gives `None` because `config` has to be written first.
    pub(crate) fn under_shared<T>(
        &self,
        deadline: Instant,
        mut read: impl FnMut(&Hold) -> Result<Option<T>, MemoryError>,
    ) -> Result<T, MemoryError> {
        for _ in 0..=MAX_REWRITES {
            let hold = self.lock.shared(deadline).ok_or(MemoryError::DEADLINE)?;
            let hold = Hold::Shared(hold);
            if let Some(found) = read(&hold)? {
                return Ok(found);
            }
            drop(hold);
            self.rewrite_config(deadline)?;
        }
        Err(self.git_failed(GitError::NeedsExclusive))
    }

    /// `live` under the caller's hold; `None` when that is shared and `config` has to be written first.
    pub(crate) fn live_under(
        &self,
        hold: &Hold,
        deadline: Instant,
    ) -> Result<Option<LiveRef>, MemoryError> {
        let id = match named(&memory_git_dir(&self.home), deadline)? {
            Named::Id(id) => CommitId(id),
            Named::Absent => return Ok(Some(LiveRef::Absent)),
            Named::Foreign => return Ok(Some(LiveRef::Foreign)),
        };
        let trusted = self.state.trusted()? == Some(id);
        let stance = if trusted {
            Stance::Trusted
        } else {
            Stance::Outside
        };
        let mut job = Job::new(self, id, stance, deadline).holding(Some(hold.clone()));
        // A commit already read whole costs one request, to see that it is still there.
        let known = *locked(&self.live_read) == Some(id);
        let read = if known {
            job.size(id.0, ObjectKind::Commit).map(drop)
        } else {
            job.commit(id).map(drop)
        };
        match read {
            Ok(()) => {
                *locked(&self.live_read) = Some(id);
                Ok(Some(LiveRef::At(id)))
            }
            Err(Fault::Capped(_)) => Ok(Some(LiveRef::At(id))),
            Err(Fault::Rewrite) => Ok(None),
            Err(Fault::Broken(_)) if !trusted => Ok(Some(LiveRef::Foreign)),
            Err(fault) => Err(job.commit_error(id, fault)),
        }
    }
}

/// Where git keeps `live` when it isn't packed.
pub(crate) fn loose_live(repo: &Path) -> PathBuf {
    LIVE_REF.split('/').fold(repo.to_owned(), |p, n| p.join(n))
}

/// Reads the ref files, again after a sharing violation or an absent ref.
pub(super) fn named(repo: &Path, deadline: Instant) -> Result<Named, MemoryError> {
    let mut tries = 0;
    loop {
        let found = ref_files(repo);
        let again = match &found {
            Ok(named) => *named == Named::Absent,
            Err((_, e)) => e.raw_os_error() == Some(ERROR_SHARING_VIOLATION),
        };
        if !again || tries == RETRIES {
            return found.map_err(|(path, _)| MemoryError::Io { path });
        }
        if deadline.saturating_duration_since(Instant::now()) <= DELAY {
            return Err(MemoryError::DEADLINE);
        }
        tries += 1;
        thread::sleep(DELAY);
    }
}

/// The loose file, or the packed one when that is absent.
fn ref_files(repo: &Path) -> Result<Named, (PathBuf, io::Error)> {
    let loose = loose_live(repo);
    match read_file(&loose, LOOSE_LEN) {
        Ok(Contents::Absent) => {}
        Ok(Contents::NotAFile) => return Ok(Named::Foreign),
        Ok(Contents::Bytes(bytes)) => {
            let id = bytes.strip_suffix(b"\n").and_then(Hash::from_hex);
            return Ok(id.map_or(Named::Foreign, Named::Id));
        }
        Err(e) => return Err((loose, e)),
    }
    let packed = repo.join("packed-refs");
    match read_file(&packed, MAX_PACKED) {
        Ok(Contents::Absent) => Ok(Named::Absent),
        Ok(Contents::NotAFile) => Ok(Named::Foreign),
        Ok(Contents::Bytes(bytes)) => Ok(packed_live(&bytes).unwrap_or(Named::Foreign)),
        Err(e) => Err((packed, e)),
    }
}

enum Contents {
    Absent,
    NotAFile,
    /// Up to one byte over the cap.
    Bytes(Vec<u8>),
}

fn read_file(path: &Path, cap: usize) -> io::Result<Contents> {
    let opened = match fsinfo::hold(path) {
        Ok(opened) => opened,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Contents::Absent),
        Err(e) => return Err(e),
    };
    if opened.info.is_directory() || opened.info.is_reparse_point() {
        return Ok(Contents::NotAFile);
    }
    let mut bytes = Vec::new();
    opened.file.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    Ok(Contents::Bytes(bytes))
}

/// `live` in a `packed-refs` file; `None` when the file is over its cap or isn't in git's form.
fn packed_live(file: &[u8]) -> Option<Named> {
    if file.len() > MAX_PACKED {
        return None;
    }
    if file.is_empty() {
        return Some(Named::Absent);
    }
    let mut live = Named::Absent;
    let mut can_peel = false;
    for (n, line) in file.strip_suffix(b"\n")?.split(|b| *b == b'\n').enumerate() {
        if n == 0 && line.starts_with(b"#") {
            continue;
        }
        if let Some(peeled) = line.strip_prefix(b"^") {
            Hash::from_hex(peeled).filter(|_| can_peel)?;
            can_peel = false;
            continue;
        }
        let (id, name) = line.split_at_checked(64)?;
        let (id, name) = (Hash::from_hex(id)?, name.strip_prefix(b" ")?);
        if name.is_empty() || name.iter().any(u8::is_ascii_control) {
            return None;
        }
        if name == LIVE_REF.as_bytes() {
            if live != Named::Absent {
                return None;
            }
            live = Named::Id(id);
        }
        can_peel = true;
    }
    Some(live)
}
