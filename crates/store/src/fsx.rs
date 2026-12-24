//! File operations: lock retries (R6, S8), temp-then-rename whole-file writes (R5, R3-2, S21), and temp-file cleanup (S38).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use svapna_winsys::fsinfo;

use crate::error::StoreError;

/// How long a sharing or lock violation is retried (R6).
pub const RETRY_WINDOW: Duration = Duration::from_secs(2);

/// The first retry delay; it doubles up to [`MAX_DELAY`].
const FIRST_DELAY: Duration = Duration::from_millis(10);

/// The longest single retry delay.
const MAX_DELAY: Duration = Duration::from_millis(200);

/// `ERROR_ACCESS_DENIED`.
const ERROR_ACCESS_DENIED: i32 = 5;
/// `ERROR_SHARING_VIOLATION`.
const ERROR_SHARING_VIOLATION: i32 = 32;
/// `ERROR_LOCK_VIOLATION`.
const ERROR_LOCK_VIOLATION: i32 = 33;

/// Which errors an operation retries (S8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Opening, reading or writing: sharing and lock violations.
    Open,
    /// Also access denied, which Windows reports while another process holds the file open.
    RenameOrDelete,
}

/// The outcome of a retried operation that still failed.
#[derive(Debug)]
pub enum FsError {
    /// Still locked after the retry window.
    Locked,
    /// Any other error.
    Io(io::Error),
}

impl FsError {
    /// The store's error for this failure on `file`.
    #[must_use]
    pub fn into_store(self, file: &Path) -> StoreError {
        match self {
            Self::Locked => StoreError::Locked {
                file: file.to_path_buf(),
            },
            Self::Io(e) => StoreError::io(file, e),
        }
    }

    /// Whether there is nothing under that name.
    #[must_use]
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Io(e) if e.kind() == io::ErrorKind::NotFound)
    }
}

fn is_retryable(e: &io::Error, op: Op) -> bool {
    match e.raw_os_error() {
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => true,
        Some(ERROR_ACCESS_DENIED) => op == Op::RenameOrDelete,
        _ => false,
    }
}

/// Retries sharing and lock violations with backoff for up to [`RETRY_WINDOW`] (R6, S8).
/// # Errors
/// [`FsError`]
pub fn retry<T>(op: Op, mut f: impl FnMut() -> io::Result<T>) -> Result<T, FsError> {
    let start = Instant::now();
    let mut delay = FIRST_DELAY;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) if is_retryable(&e, op) => {
                let elapsed = start.elapsed();
                if elapsed >= RETRY_WINDOW {
                    return Err(FsError::Locked);
                }
                std::thread::sleep(delay.min(RETRY_WINDOW.saturating_sub(elapsed)));
                delay = (delay * 2).min(MAX_DELAY);
            }
            Err(e) => return Err(FsError::Io(e)),
        }
    }
}

/// Reads a whole file, retrying locks. A missing file is `Ok(None)`.
pub(crate) fn read_file(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    match retry(Op::Open, || {
        let mut file = File::open(path)?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e.into_store(path)),
    }
}

/// Retries locks and access denied (S8); a missing file is fine.
pub(crate) fn remove_file(path: &Path) -> Result<(), StoreError> {
    match retry(Op::RenameOrDelete, || fs::remove_file(path)) {
        Ok(()) => Ok(()),
        Err(e) if e.is_not_found() => Ok(()),
        Err(e) => Err(e.into_store(path)),
    }
}

/// Whether nothing holds the file against a delete, waiting as [`remove_file`] does; a missing file is fine.
pub(crate) fn check_removable(path: &Path) -> Result<(), StoreError> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    let open = || {
        fs::OpenOptions::new()
            .access_mode(DELETE)
            .open(path)
            .map(drop)
    };
    match retry(Op::RenameOrDelete, open) {
        Ok(()) => Ok(()),
        Err(e) if e.is_not_found() => Ok(()),
        Err(e) => Err(e.into_store(path)),
    }
}

/// Creates `dir` and its parents.
pub(crate) fn create_dir_all(dir: &Path) -> Result<(), StoreError> {
    fs::create_dir_all(dir).map_err(|e| StoreError::io(dir, e))
}

/// `<file>.tmp.<pid>.<random>` (S21).
/// # Errors
/// Fails when the system's random source does.
pub fn temp_path(path: &Path) -> io::Result<PathBuf> {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random)
        .map_err(|_| io::Error::other("the system random source failed"))?;
    let mut name = path
        .file_name()
        .map_or_else(std::ffi::OsString::new, std::ffi::OsStr::to_os_string);
    name.push(format!(".tmp.{}.", std::process::id()));
    for byte in random {
        name.push(format!("{byte:02x}"));
    }
    Ok(path.with_file_name(name))
}

/// True if `name` has the temp-file form `<file>.tmp.<pid>.<random>` (S21).
#[must_use]
pub fn is_temp_name(name: &str) -> bool {
    let mut parts = name.rsplitn(3, '.');
    let (Some(random), Some(pid), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !random.is_empty()
        && random.bytes().all(|b| b.is_ascii_hexdigit())
        && !pid.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && rest.len() > ".tmp".len()
        && rest.as_bytes()[rest.len() - 4..].eq_ignore_ascii_case(b".tmp")
}

/// Writes through a flushed temp file renamed over `path`, so readers never see a mix (R5, R3-2, R6).
pub(crate) fn write_whole_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    if let Some(dir) = path.parent() {
        create_dir_all(dir)?;
    }
    let tmp = temp_path(path).map_err(|e| StoreError::io(path, e))?;
    let written = retry(Op::Open, || {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(e.into_store(path));
    }
    if let Err(e) = retry(Op::RenameOrDelete, || fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into_store(path));
    }
    Ok(())
}

/// Reads a whole file, retrying sharing and lock violations for up to [`RETRY_WINDOW`]; a missing file is `Ok(None)` (R6).
/// # Errors
/// [`StoreError::Locked`] when it stays locked, or the I/O error.
pub fn read_whole_file(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    read_file(path)
}

/// As [`read_whole_file`], reading at most one byte over `cap`, so a longer result means the file is over `cap` (O1 C8).
/// # Errors
/// As for [`read_whole_file`].
pub fn read_whole_file_capped(path: &Path, cap: u64) -> Result<Option<Vec<u8>>, StoreError> {
    match retry(Op::Open, || {
        let mut buf = Vec::new();
        File::open(path)?
            .take(cap.saturating_add(1))
            .read_to_end(&mut buf)?;
        Ok(buf)
    }) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e.into_store(path)),
    }
}

/// Deletes a file, retrying locks and access denied; a missing file is fine (S8).
/// # Errors
/// [`StoreError::Locked`] when the file stays locked, or the I/O error.
pub fn remove_whole_file(path: &Path) -> Result<(), StoreError> {
    remove_file(path)
}

/// Writes a whole file through a flushed temporary file renamed over it (R5, R3-2).
/// # Errors
/// [`StoreError::Locked`] when the file stays locked, or the I/O error.
pub fn write_file_whole(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_whole_file(path, bytes)
}

/// Renames a file or folder on one drive, retrying locks and access denied (S8).
/// # Errors
/// [`StoreError::Locked`] when it stays locked, or the I/O error.
pub fn rename_entry(from: &Path, to: &Path) -> Result<(), StoreError> {
    retry(Op::RenameOrDelete, || fs::rename(from, to)).map_err(|e| e.into_store(from))
}

/// Deletes a file, a folder with all it holds, or a link itself, never what a link names; a missing entry is fine (M1 K2).
/// # Errors
/// [`StoreError::Locked`] when something in it stays locked, or the I/O error.
pub fn remove_entry(path: &Path) -> Result<(), StoreError> {
    let removed = retry(Op::RenameOrDelete, || {
        let info = fsinfo::entry_info(path)?;
        match (info.is_directory(), info.is_reparse_point()) {
            (true, true) => fs::remove_dir(path),
            (true, false) => fs::remove_dir_all(path),
            (false, _) => fs::remove_file(path),
        }
    });
    match removed {
        Ok(()) => Ok(()),
        Err(e) if e.is_not_found() => Ok(()),
        Err(e) => Err(e.into_store(path)),
    }
}

/// Deletes temp files under `root` older than `max_age`, not following links; returns how many (S21, S38).
pub(crate) fn clean_temp_files(root: &Path, now: SystemTime, max_age: Duration) -> usize {
    let mut deleted = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            if !kind.is_file() || !entry.file_name().to_str().is_some_and(is_temp_name) {
                continue;
            }
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|age| age > max_age);
            if !old {
                continue;
            }
            match fs::remove_file(&path) {
                Ok(()) => deleted += 1,
                Err(e) => {
                    tracing::warn!(file = %path.display(), error = %e, "a stale temp file could not be deleted");
                }
            }
        }
    }
    deleted
}
