//! P1.1 home resolution and pipe naming cases (T-P1.1-80 b, and the pure
//! parts of T-P1.1-79), written by the test agent from
//! docs/specs/p1.1-protocol-tests.md. None of these touch the real profile.

use std::ffi::OsStr;
use std::path::Path;

use svapna_ipc::home::{HOME_ENV, normalize_final_path, pipe_name, resolve_home};

/// T-P1.1-80 (b): the pure home resolver (Terms, K15, K31).
#[test]
fn t80b_resolve_home() {
    let profile = Path::new(r"C:\Users\someone");
    assert_eq!(HOME_ENV, "SVAPNA_HOME");
    assert_eq!(
        resolve_home(None, profile),
        Path::new(r"C:\Users\someone\.svapna")
    );
    assert_eq!(
        resolve_home(Some(OsStr::new("")), profile),
        Path::new(r"C:\Users\someone\.svapna"),
        "an empty SVAPNA_HOME counts as unset"
    );
    assert_eq!(
        resolve_home(Some(OsStr::new(r"D:\x\home")), profile),
        Path::new(r"D:\x\home")
    );
}

/// T-P1.1-79 (pure part): the canonical string of K14 and K30.
#[test]
fn t79_normalize_final_path() {
    assert_eq!(
        normalize_final_path(r"\\?\C:\Users\Paril\Home Dir\"),
        r"c:\users\paril\home dir"
    );
    assert_eq!(normalize_final_path(r"C:\A\B//"), r"c:\a\b");
    assert_eq!(
        normalize_final_path(r"\\?\UNC\Server\Share\X"),
        r"\\server\share\x"
    );
    // K30: Rust's full Unicode lower-casing (İ becomes i plus a combining dot).
    assert_eq!(
        normalize_final_path("C:\\\u{130}\u{c9}\u{416}"),
        "c:\\i\u{307}\u{e9}\u{436}"
    );
    assert_eq!(normalize_final_path("C:\\Stra\u{df}e"), "c:\\stra\u{df}e");
}

/// T-P1.1-79 (pure part): the pipe name format with a known SHA-256 vector
/// (SHA-256("abc") starts with ba7816bf8f01).
#[test]
fn t79_pipe_name_format() {
    assert_eq!(
        pipe_name("S-1-5-21-1-2-3-1001", "abc"),
        r"\\.\pipe\svapna-S-1-5-21-1-2-3-1001-ba7816bf8f01"
    );
}
