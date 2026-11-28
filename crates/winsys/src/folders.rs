//! Known folders (P1.1 K15).

use std::io;
use std::path::PathBuf;
use std::ptr;

use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_Profile, SHGetKnownFolderPath};

use crate::from_wide_ptr;

/// The user profile folder (for example `C:\Users\name`), from the Windows
/// Known Folder API.
///
/// # Errors
///
/// Fails if the API cannot resolve the folder.
pub fn profile_dir() -> io::Result<PathBuf> {
    let mut path: *mut u16 = ptr::null_mut();
    let id = FOLDERID_Profile;
    // SAFETY: `id` is a valid GUID; flags 0 and a null token ask for the
    // current user's folder; `path` is a valid out pointer.
    let hr = unsafe { SHGetKnownFolderPath(&raw const id, 0, ptr::null_mut(), &raw mut path) };
    let result = if hr >= 0 && !path.is_null() {
        // SAFETY: on success `path` is a NUL-terminated string.
        Ok(PathBuf::from(unsafe { from_wide_ptr(path) }))
    } else {
        Err(io::Error::from_raw_os_error(hr))
    };
    // SAFETY: the API allocates the string with CoTaskMemAlloc, also on
    // failure (where it may be null, which CoTaskMemFree accepts).
    unsafe { CoTaskMemFree(path.cast()) };
    result
}
