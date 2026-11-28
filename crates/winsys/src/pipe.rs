//! Named pipes with svapna's security rules (P1.1 S2, S3, S4, C0, K16, K19).

use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle};

use tokio::net::windows::named_pipe::NamedPipeServer;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
    SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::{
    CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

use crate::security::SecurityDescriptor;
use crate::wide;

/// Buffer size, in bytes, of each direction of a pipe instance.
const PIPE_BUFFER_SIZE: u32 = 64 * 1024;

/// The security quality-of-service flags a client passes when it opens the
/// daemon's pipe: impersonation limited to identification (C0, K19).
pub const CLIENT_SECURITY_QOS_FLAGS: u32 = SECURITY_IDENTIFICATION;

/// The flags [`create_pipe_server`] passes to `CreateNamedPipeW` (K16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeFlags {
    /// The `dwOpenMode` argument.
    pub open_mode: u32,
    /// The `dwPipeMode` argument.
    pub pipe_mode: u32,
}

impl PipeFlags {
    /// True if remote clients are rejected (`PIPE_REJECT_REMOTE_CLIENTS`).
    #[must_use]
    pub fn rejects_remote_clients(self) -> bool {
        self.pipe_mode & PIPE_REJECT_REMOTE_CLIENTS != 0
    }

    /// True if the instance must be the first with its name
    /// (`FILE_FLAG_FIRST_PIPE_INSTANCE`).
    #[must_use]
    pub fn is_first_instance(self) -> bool {
        self.open_mode & FILE_FLAG_FIRST_PIPE_INSTANCE != 0
    }
}

/// The flags used to create a pipe instance (K16). Pure; the wrapper uses it.
/// Remote clients are rejected on every instance; the first-instance flag is
/// set only when `first_instance` is true.
#[must_use]
pub fn pipe_creation_flags(first_instance: bool) -> PipeFlags {
    let mut open_mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first_instance {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    PipeFlags {
        open_mode,
        pipe_mode: PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
    }
}

/// Creates one instance of the named pipe `name` (for example
/// `\\.\pipe\svapna-...`), with an access list that grants the current user
/// only (S2), remote clients rejected, and, when `first_instance` is true,
/// the first-instance flag, so creation fails if any process already holds
/// the name (S3). The flags come from [`pipe_creation_flags`].
///
/// Must be called from within a tokio runtime.
///
/// # Errors
///
/// Fails if the pipe cannot be created; with `first_instance`, a name that is
/// already in use fails with an error for which [`is_name_in_use`] is true.
pub fn create_pipe_server(name: &str, first_instance: bool) -> io::Result<NamedPipeServer> {
    let flags = pipe_creation_flags(first_instance);
    let sd = SecurityDescriptor::owner_only("GA")?;
    let attrs = sd.attributes();
    let wide_name = wide(name.as_ref());
    // SAFETY: `wide_name` is NUL-terminated and `attrs` points at a
    // descriptor that lives until after the call.
    let handle = unsafe {
        CreateNamedPipeW(
            wide_name.as_ptr(),
            flags.open_mode,
            flags.pipe_mode,
            PIPE_UNLIMITED_INSTANCES,
            PIPE_BUFFER_SIZE,
            PIPE_BUFFER_SIZE,
            0,
            &raw const attrs,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is a pipe handle we own, opened for overlapped I/O as
    // tokio requires; ownership moves to the NamedPipeServer (which closes
    // it, also when this call fails).
    unsafe { NamedPipeServer::from_raw_handle(handle) }
}

/// True if a first-instance creation failed because the name is in use (S3).
#[must_use]
pub fn is_name_in_use(err: &io::Error) -> bool {
    err.raw_os_error() == i32::try_from(ERROR_ACCESS_DENIED).ok()
}

/// True if opening a pipe failed because every instance is busy.
#[must_use]
pub fn is_pipe_busy(err: &io::Error) -> bool {
    err.raw_os_error() == i32::try_from(ERROR_PIPE_BUSY).ok()
}

/// True if opening a pipe failed because no pipe has that name.
#[must_use]
pub fn is_pipe_not_found(err: &io::Error) -> bool {
    err.raw_os_error() == i32::try_from(ERROR_FILE_NOT_FOUND).ok()
}

/// The process id of the client connected to a server pipe instance (S4).
///
/// # Errors
///
/// Fails if the handle is not a connected server end.
pub fn pipe_client_process_id(server: BorrowedHandle<'_>) -> io::Result<u32> {
    let mut pid = 0u32;
    // SAFETY: the handle is valid for the call; `pid` is a valid out pointer.
    if unsafe { GetNamedPipeClientProcessId(server.as_raw_handle(), &raw mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(pid)
}

/// The process id of the server of a client pipe handle (C0).
///
/// # Errors
///
/// Fails if the handle is not a connected client end.
pub fn pipe_server_process_id(client: BorrowedHandle<'_>) -> io::Result<u32> {
    let mut pid = 0u32;
    // SAFETY: the handle is valid for the call; `pid` is a valid out pointer.
    if unsafe { GetNamedPipeServerProcessId(client.as_raw_handle(), &raw mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(pid)
}
