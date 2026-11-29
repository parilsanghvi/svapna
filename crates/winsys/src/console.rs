//! Reading a secret from the console with no echo (P1.3 K5).
//!
//! The text is read from the console itself (`CONIN$`), never from standard
//! input, so redirected stdin is never read; the prompt goes to `CONOUT$`.
//! A process with no console fails.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Console::{
    ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, GetConsoleMode, ReadConsoleW,
    SetConsoleMode, WriteConsoleW,
};

use crate::wide;

/// The longest line read, in UTF-16 units.
const MAX_UNITS: usize = 4096;

/// Opens one of the console devices (`CONIN$` or `CONOUT$`).
fn open_console(name: &str) -> io::Result<OwnedHandle> {
    let path = wide(std::ffi::OsStr::new(name));
    // SAFETY: `path` is a NUL-terminated UTF-16 string that outlives the
    // call; null security attributes and template are allowed.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is a valid handle this function owns from here on.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    handle.as_raw_handle()
}

fn write_console(out: &OwnedHandle, text: &str) -> io::Result<()> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut offset = 0;
    while offset < units.len() {
        let rest = &units[offset..];
        let len = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        let mut written = 0u32;
        // SAFETY: `rest` holds at least `len` initialised units; `written`
        // is a valid out pointer; the reserved argument must be null.
        let ok =
            unsafe { WriteConsoleW(raw(out), rest.as_ptr(), len, &raw mut written, ptr::null()) };
        if ok == 0 || written == 0 {
            return Err(io::Error::last_os_error());
        }
        offset += written as usize;
    }
    Ok(())
}

/// Restores the console input mode on drop.
struct ModeGuard<'a> {
    handle: &'a OwnedHandle,
    mode: u32,
}

impl Drop for ModeGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle is a valid console input handle.
        unsafe { SetConsoleMode(raw(self.handle), self.mode) };
    }
}

/// Shows `prompt` on the console, then reads one line from the console with
/// echo off and returns it without its line ending. The console mode is
/// restored afterwards, also on failure.
///
/// # Errors
///
/// Fails if the process has no console, or the console cannot be read or
/// written, or the line is longer than 4096 UTF-16 units, or the text is not
/// valid UTF-16.
pub fn read_secret(prompt: &str) -> io::Result<String> {
    let input = open_console("CONIN$")?;
    let output = open_console("CONOUT$")?;
    let mut mode = 0u32;
    // SAFETY: `input` is a valid console input handle; `mode` is a valid
    // out pointer.
    if unsafe { GetConsoleMode(raw(&input), &raw mut mode) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let guard = ModeGuard {
        handle: &input,
        mode,
    };
    let quiet = (mode & !ENABLE_ECHO_INPUT) | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT;
    // SAFETY: as above.
    if unsafe { SetConsoleMode(raw(&input), quiet) } == 0 {
        return Err(io::Error::last_os_error());
    }
    write_console(&output, prompt)?;
    let mut line: Vec<u16> = Vec::new();
    let mut buffer = [0u16; 512];
    loop {
        let mut read = 0u32;
        let len = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        // SAFETY: `buffer` has room for `len` units; `read` is a valid out
        // pointer; no read control is passed.
        let ok = unsafe {
            ReadConsoleW(
                raw(&input),
                buffer.as_mut_ptr().cast(),
                len,
                &raw mut read,
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if read == 0 {
            break;
        }
        line.extend_from_slice(&buffer[..read as usize]);
        if line.contains(&u16::from(b'\n')) {
            break;
        }
        if line.len() > MAX_UNITS {
            line.fill(0);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the line is too long",
            ));
        }
    }
    drop(guard);
    // The typed line ending was not echoed either.
    let _ = write_console(&output, "\r\n");
    let end = line
        .iter()
        .position(|u| *u == u16::from(b'\r') || *u == u16::from(b'\n'))
        .unwrap_or(line.len());
    let text = String::from_utf16(&line[..end])
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the text is not valid"));
    line.fill(0);
    buffer.fill(0);
    text
}
