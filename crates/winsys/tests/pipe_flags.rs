//! P1.1 pipe flag cases (T-P1.1-03, and the flag part of the T-P1.1-07
//! review), written by the test agent from docs/specs/p1.1-protocol-tests.md.

use svapna_winsys::pipe::{CLIENT_SECURITY_QOS_FLAGS, pipe_creation_flags};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, SECURITY_DELEGATION, SECURITY_IDENTIFICATION,
    SECURITY_IMPERSONATION,
};
use windows_sys::Win32::System::Pipes::PIPE_REJECT_REMOTE_CLIENTS;

/// T-P1.1-03: reject-remote on every instance; first-instance on the first
/// only (A1, S2, S3, K16).
#[test]
fn t03_pipe_creation_flags() {
    let first = pipe_creation_flags(true);
    let later = pipe_creation_flags(false);
    assert!(first.rejects_remote_clients() && later.rejects_remote_clients());
    assert_ne!(first.pipe_mode & PIPE_REJECT_REMOTE_CLIENTS, 0);
    assert_ne!(later.pipe_mode & PIPE_REJECT_REMOTE_CLIENTS, 0);
    assert!(first.is_first_instance());
    assert_ne!(first.open_mode & FILE_FLAG_FIRST_PIPE_INSTANCE, 0);
    assert!(!later.is_first_instance());
    assert_eq!(later.open_mode & FILE_FLAG_FIRST_PIPE_INSTANCE, 0);
}

/// T-P1.1-07 (flag part): the client asks for identification only (C0, K19).
#[test]
fn t07_client_qos_is_identification() {
    assert_eq!(CLIENT_SECURITY_QOS_FLAGS, SECURITY_IDENTIFICATION);
    // The level is a two-bit field (SECURITY_DELEGATION is its mask).
    let level = CLIENT_SECURITY_QOS_FLAGS & SECURITY_DELEGATION;
    assert_eq!(level, SECURITY_IDENTIFICATION);
    assert_ne!(level, SECURITY_IMPERSONATION);
    assert_ne!(level, SECURITY_DELEGATION);
}
