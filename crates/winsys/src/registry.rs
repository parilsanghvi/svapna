//! Reading registry string values (P1.2 S27: Git for Windows' install path).

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};

use crate::wide;

/// A registry root key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryHive {
    /// `HKEY_LOCAL_MACHINE`, the machine-wide settings.
    LocalMachine,
    /// `HKEY_CURRENT_USER`, the current user's settings.
    CurrentUser,
}

impl RegistryHive {
    fn key(self) -> HKEY {
        match self {
            Self::LocalMachine => HKEY_LOCAL_MACHINE,
            Self::CurrentUser => HKEY_CURRENT_USER,
        }
    }
}

/// Reads the `REG_SZ` value `value` of `hive\subkey` (the process's own
/// registry view). A missing key or value is `Ok(None)`.
///
/// # Errors
///
/// Fails if the value exists but cannot be read as a string.
pub fn read_string(hive: RegistryHive, subkey: &str, value: &str) -> io::Result<Option<OsString>> {
    let subkey = wide(subkey.as_ref());
    let value = wide(value.as_ref());
    let mut buf: Vec<u16> = vec![0; 260];
    loop {
        let mut bytes = u32::try_from(buf.len() * 2).unwrap_or(u32::MAX);
        // SAFETY: both names are NUL-terminated; `buf` holds `bytes` bytes;
        // the type out pointer may be null.
        let status = unsafe {
            RegGetValueW(
                hive.key(),
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &raw mut bytes,
            )
        };
        match status {
            ERROR_SUCCESS => {
                let len = (bytes as usize / 2).min(buf.len());
                let text = &buf[..len];
                let text = text.strip_suffix(&[0]).unwrap_or(text);
                return Ok(Some(OsString::from_wide(text)));
            }
            ERROR_FILE_NOT_FOUND => return Ok(None),
            ERROR_MORE_DATA if buf.len() < 32 * 1024 => {
                buf = vec![0; (bytes as usize).div_ceil(2) + 1];
            }
            other => {
                return Err(io::Error::from_raw_os_error(
                    i32::try_from(other).unwrap_or(i32::MAX),
                ));
            }
        }
    }
}
