//! Known folders (P1.1 K15).

use std::io;
use std::path::PathBuf;
use std::ptr;

use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::UI::Shell::{FOLDERID_Profile, SHGetKnownFolderPath};

use crate::from_wide_ptr;

/// The user profile folder, from the Known Folder API.
/// # Errors
/// Fails if the API cannot resolve the folder.
pub fn profile_dir() -> io::Result<PathBuf> {
    let mut path: *mut u16 = ptr::null_mut();
    let id = FOLDERID_Profile;
    // SAFETY: `id` is a valid GUID; flags 0 and a null token ask for the current user's folder; `path` is a valid out pointer.
    let hr = unsafe { SHGetKnownFolderPath(&raw const id, 0, ptr::null_mut(), &raw mut path) };
    let result = if hr >= 0 && !path.is_null() {
        // SAFETY: on success `path` is a NUL-terminated string.
        Ok(PathBuf::from(unsafe { from_wide_ptr(path) }))
    } else {
        Err(io::Error::from_raw_os_error(hr))
    };
    // SAFETY: the API allocates the string with CoTaskMemAlloc even on failure, where it may be null, which CoTaskMemFree accepts.
    unsafe { CoTaskMemFree(path.cast()) };
    result
}

/// The system's Windows folder (`%SystemRoot%`), from the Windows API rather than the environment (P2.3 B2).
/// # Errors
/// Fails if the API cannot report it.
pub fn system_windows_dir() -> io::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    let mut buf: Vec<u16> = vec![0; 260];
    loop {
        let cap = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: `buf` holds `cap` writable units.
        let len = unsafe { GetSystemWindowsDirectoryW(buf.as_mut_ptr(), cap) } as usize;
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            return Ok(PathBuf::from(std::ffi::OsString::from_wide(&buf)));
        }
        buf = vec![0; len + 1];
    }
}
