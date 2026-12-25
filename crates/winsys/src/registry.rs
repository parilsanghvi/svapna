//! Registry string values: reading them (P1.2 S27: Git for Windows' install path), and the user's own to write (V2.5 D6 L).

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW,
    RegGetValueW, RegSetKeyValueW,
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

/// Reads a `REG_SZ` value in the process's own registry view; a missing key or value is `Ok(None)`.
/// # Errors
/// Fails if the value exists but cannot be read as a string.
pub fn read_string(hive: RegistryHive, subkey: &str, value: &str) -> io::Result<Option<OsString>> {
    let subkey = wide(subkey.as_ref());
    let value = wide(value.as_ref());
    let mut buf: Vec<u16> = vec![0; 260];
    loop {
        let mut bytes = u32::try_from(buf.len() * 2).unwrap_or(u32::MAX);
        // SAFETY: both names are NUL-terminated; `buf` holds `bytes` bytes; the type out pointer may be null.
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
            other => return Err(failed(other)),
        }
    }
}

/// Writes a `REG_SZ` value of the current user; a missing key is made.
/// # Errors
/// Fails if it can't be written.
pub fn write_user_string(subkey: &str, value: &str, data: &OsStr) -> io::Result<()> {
    let (subkey, value, data) = (wide(subkey.as_ref()), wide(value.as_ref()), wide(data));
    let bytes = u32::try_from(data.len() * 2).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: both names are NUL-terminated; `data` holds `bytes` bytes, its NUL included.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            bytes,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        other => Err(failed(other)),
    }
}

/// Deletes a value of the current user; one that isn't there is no error.
/// # Errors
/// Fails if it is there and can't be deleted.
pub fn delete_user_value(subkey: &str, value: &str) -> io::Result<()> {
    let (subkey, value) = (wide(subkey.as_ref()), wide(value.as_ref()));
    // SAFETY: both names are NUL-terminated.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, subkey.as_ptr(), value.as_ptr()) };
    match status {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        other => Err(failed(other)),
    }
}

fn failed(status: u32) -> io::Error {
    io::Error::from_raw_os_error(i32::try_from(status).unwrap_or(i32::MAX))
}
