//! Writing a file whole without leaving a mix: a temporary file renamed over the target, keeping the target's attributes and access list (P2.4 T2, T3, T6).

use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateFileW, DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_LIST_DIRECTORY,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FileDispositionInfo, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    OPEN_ALWAYS, OPEN_EXISTING, ReplaceFileW, SetFileInformationByHandle,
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

/// Reading the list is what makes Windows check sharing: an open for attributes alone holds nothing.
const HOLD_ACCESS: u32 = FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY;

/// A folder held open without delete sharing, so it can't be renamed, deleted or swapped for a link while held.
#[derive(Debug)]
pub struct HeldFolder {
    _handle: OwnedHandle,
    /// The held folder's final long path.
    pub final_path: PathBuf,
    /// Its facts, from the same handle.
    pub info: EntryInfo,
}

fn create_here(path: &Path, access: u32, share: u32, disposition: u32) -> io::Result<OwnedHandle> {
    let name = wide(fsinfo::verbatim(path)?.as_os_str());
    // SAFETY: `name` is NUL-terminated and outlives the call; null security attributes and template are allowed.
    let handle: HANDLE = unsafe {
        CreateFileW(
            name.as_ptr(),
            access,
            share,
            ptr::null(),
            disposition,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` was just opened and is owned by nobody else; `OwnedHandle` closes it once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

/// Opens the entry `path` names itself, a reparse point not followed, and holds it open without delete sharing, so it can't be renamed, deleted or swapped while held (P2.8 G4).
/// # Errors
/// Fails if it doesn't exist, can't be opened, or is held open with delete access by someone else.
pub fn hold_folder_here(path: &Path) -> io::Result<HeldFolder> {
    let handle = create_here(
        path,
        HOLD_ACCESS,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        OPEN_EXISTING,
    )?;
    let final_path = fsinfo::handle_final_path(&handle)?;
    let info = fsinfo::handle_info(&handle)?;
    Ok(HeldFolder {
        _handle: handle,
        final_path,
        info,
    })
}

fn opened(handle: OwnedHandle) -> io::Result<fsinfo::Opened> {
    let final_path = fsinfo::handle_final_path(&handle)?;
    let info = fsinfo::handle_info(&handle)?;
    Ok(fsinfo::Opened {
        file: std::fs::File::from(handle),
        final_path,
        info,
    })
}

/// Opens the entry `path` names itself for reading and deleting, a reparse point not followed (P2.8 G4).
/// # Errors
/// Fails if it doesn't exist or can't be opened.
pub fn open_here(path: &Path) -> io::Result<fsinfo::Opened> {
    opened(create_here(
        path,
        FILE_GENERIC_READ | DELETE,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        OPEN_EXISTING,
    )?)
}

/// Opens the entry `path` names itself for reading, a reparse point not followed (V2.5 D1 F5).
/// # Errors
/// Fails if it doesn't exist or can't be opened.
pub fn open_to_read_here(path: &Path) -> io::Result<fsinfo::Opened> {
    opened(create_here(
        path,
        FILE_GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        OPEN_EXISTING,
    )?)
}

/// Opens the entry `path` names itself for reading and writing, a reparse point not followed, and makes it when nothing is there; others may only read it meanwhile (V2.5 D1 F5).
/// # Errors
/// Fails if it can't be opened or made.
pub fn open_to_append_here(path: &Path) -> io::Result<fsinfo::Opened> {
    opened(create_here(
        path,
        FILE_GENERIC_READ | FILE_GENERIC_WRITE,
        FILE_SHARE_READ,
        OPEN_ALWAYS,
    )?)
}

/// Creates a new file at `path` for writing, failing if anything is there already, a link included (P2.8 G4).
/// # Errors
/// Fails if the name exists or the file can't be created.
pub fn create_new_here(path: &Path) -> io::Result<fsinfo::Opened> {
    opened(create_here(
        path,
        FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE,
        0,
        CREATE_NEW,
    )?)
}

/// Deletes the entry an open handle names, once the handle closes; a link is deleted as itself.
/// # Errors
/// Fails if the handle lacks delete access or the entry can't be deleted.
pub fn delete_opened(file: &std::fs::File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    let size = u32::try_from(size_of::<FILE_DISPOSITION_INFO>()).unwrap_or(u32::MAX);
    // SAFETY: the handle is valid for the call; `info` is the struct this information class takes, of the size passed.
    let ok = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle().cast(),
            FileDispositionInfo,
            (&raw const info).cast(),
            size,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Renames `from` to `to`, replacing a file at `to` (a link at `to` is replaced, never followed), and returns once the rename is on disk.
/// # Errors
/// Fails as `MoveFileExW` does.
pub fn rename_replace(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide(fsinfo::verbatim(from)?.as_os_str());
    let to = wide(fsinfo::verbatim(to)?.as_os_str());
    // SAFETY: both names are NUL-terminated and outlive the call.
    let ok = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
            HOLD_ACCESS,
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
