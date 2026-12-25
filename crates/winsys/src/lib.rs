//! The one Windows crate and the only one allowed `unsafe` code; every public function is a safe wrapper (P1.0 M2, P1.1 S5, K28).
#![allow(
    unsafe_code,
    reason = "winsys is the one crate that may use unsafe code (P1.0 M2)"
)]

pub mod clock;
pub mod command;
pub mod console;
mod create;
pub mod folders;
pub mod fsinfo;
pub mod fswrite;
pub mod input;
pub mod job;
pub mod launch;
pub mod pipe;
pub mod power;
pub mod priority;
pub mod process;
pub mod registry;
pub mod security;
pub mod spawn;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Encodes a string as a NUL-terminated UTF-16 buffer for a `PCWSTR` argument.
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string; `p` must be non-null and stay valid for the call.
unsafe fn from_wide_ptr(p: *const u16) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let mut len = 0usize;
    // SAFETY: the caller guarantees a NUL-terminated string, so every index up to the terminator is in bounds.
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` elements before the terminator are initialised and valid.
    let slice = unsafe { std::slice::from_raw_parts(p, len) };
    std::ffi::OsString::from_wide(slice)
}
