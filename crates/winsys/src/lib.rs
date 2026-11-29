//! The one Windows crate, and the only crate allowed to hold `unsafe` code
//! (P1.0 M2, P1.1 S5, N4). Every public function is a safe wrapper over the
//! Windows API calls it makes. No other crate depends on `windows-sys` (K28).
//!
//! What lives here:
//! - [`pipe`]: named-pipe creation with an owner-only access list, the
//!   reject-remote and first-instance flags (S2, S3, K16), and the client and
//!   server process-id lookups (S4, C0).
//! - [`security`]: the current user's SID, a process's user SID, owner-only
//!   files, and reading back an access list (H2, K17).
//! - [`process`]: starting the daemon detached, with breakaway from any Job
//!   Object and no inherited handles (C1, K21, K23).
//! - [`folders`]: the user profile folder from the Known Folder API (K15).
//! - [`job`]: child processes in a kill-on-close Job Object, so a timed-out
//!   git call dies with its whole process tree (P1.2 S33).
//! - [`registry`]: registry string values, for Git for Windows' install path
//!   (P1.2 S27).
//! - [`console`]: reading a secret from the console with no echo (P1.3 K5).
//! - [`fsinfo`]: an entry's attributes and reparse tag, final paths and link
//!   targets, for the read tools' containment and placeholder checks (P1.4
//!   R3, G6 to G8).
#![allow(
    unsafe_code,
    reason = "winsys is the one crate that may use unsafe code (P1.0 M2)"
)]

pub mod console;
pub mod folders;
pub mod fsinfo;
pub mod job;
pub mod pipe;
pub mod process;
pub mod registry;
pub mod security;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Encodes a string as a NUL-terminated UTF-16 buffer for a `PCWSTR` argument.
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
///
/// `p` must be non-null and point to a NUL-terminated UTF-16 string that
/// stays valid for the duration of the call.
unsafe fn from_wide_ptr(p: *const u16) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let mut len = 0usize;
    // SAFETY: the caller guarantees a NUL-terminated string, so every index
    // up to and including the terminator is in bounds.
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` elements before the terminator are initialised and valid.
    let slice = unsafe { std::slice::from_raw_parts(p, len) };
    std::ffi::OsString::from_wide(slice)
}
