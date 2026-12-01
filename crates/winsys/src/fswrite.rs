//! Writing a file whole without leaving a mix: a temporary file renamed over the target, keeping the target's attributes and access list (P2.4 T2, T3, T6).

use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
    FILE_SHARE_WRITE, MOVEFILE_WRITE_THROUGH, MoveFileExW, OPEN_EXISTING, ReplaceFileW,
};

use crate::fsinfo::{self, EntryInfo};
use crate::wide;

/// Puts `replacement` in place of `target` in one step; the target's attributes, access list, short name and creation time stay.
/// # Errors
/// Fails as `ReplaceFileW` does; the target is then unchanged and the replacement left for the caller to delete.
pub fn replace_file(target: &Path, replacement: &Path) -> io::Result<()> {
    let target = wide(fsinfo::verbatim(target)?.as_os_str());
    let replacement = wide(fsinfo::verbatim(replacement)?.as_os_str());
    // SAFETY: both names are NUL-terminated and outlive the call; no backup file, no flags, null reserved pointers.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            replacement.as_ptr(),
            ptr::null(),
            0,
            ptr::null(),
            ptr::null(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Renames `from` to `to`, failing if anything already exists at `to`, and returns once the rename is on disk.
/// # Errors
/// Fails as `MoveFileExW` does, for example when `to` exists.
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide(fsinfo::verbatim(from)?.as_os_str());
    let to = wide(fsinfo::verbatim(to)?.as_os_str());
    // SAFETY: both names are NUL-terminated and outlive the call; without MOVEFILE_REPLACE_EXISTING an existing target fails the call.
    let ok = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// A folder held open without delete sharing, so it can't be renamed, deleted or swapped for a link while held.
#[derive(Debug)]
pub struct HeldFolder {
    _handle: OwnedHandle,
    /// The held folder's final long path.
    pub final_path: PathBuf,
    /// Its facts, from the same handle.
    pub info: EntryInfo,
}

/// Opens `path`, links followed, and holds it open without delete sharing.
/// # Errors
/// Fails if it doesn't exist, can't be opened, or is held open with delete access by someone else.
pub fn hold_folder(path: &Path) -> io::Result<HeldFolder> {
    let name = wide(fsinfo::verbatim(path)?.as_os_str());
    // SAFETY: `name` is NUL-terminated and outlives the call; null security attributes and template are allowed.
    let handle: HANDLE = unsafe {
        CreateFileW(
            name.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` was just opened and is owned by nobody else; `OwnedHandle` closes it once.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
    let final_path = fsinfo::handle_final_path(&handle)?;
    let info = fsinfo::handle_info(&handle)?;
    Ok(HeldFolder {
        _handle: handle,
        final_path,
        info,
    })
}
