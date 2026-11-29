//! The client's pipe-owner check (C0, K18).

use std::fmt;
use std::io;
use std::os::windows::io::BorrowedHandle;

use svapna_winsys::pipe::pipe_server_process_id;
use svapna_winsys::security::{current_user_sid, process_user_sid};

/// Why a pipe's server was refused.
#[derive(Debug)]
pub enum OwnerCheckError {
    /// The process serving the pipe runs as another user.
    NotCurrentUser,
    /// The server's user could not be looked up (treated as refused).
    Lookup(io::Error),
}

impl fmt::Display for OwnerCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCurrentUser => f.write_str("the pipe is served by another user's process"),
            Self::Lookup(e) => write!(f, "the pipe server's user could not be checked: {e}"),
        }
    }
}

impl std::error::Error for OwnerCheckError {}

/// Checks, before the token is sent, that the process serving a pipe runs as
/// the current user (C0). Injectable so tests can fake another owner (K18).
/// Any `Fn(BorrowedHandle<'_>) -> Result<(), OwnerCheckError>` closure is a
/// check too.
pub trait PipeOwnerCheck: Send + Sync {
    /// Checks the server of the connected client pipe `pipe`.
    ///
    /// # Errors
    ///
    /// Fails if the server is not the current user's, or cannot be checked.
    fn check(&self, pipe: BorrowedHandle<'_>) -> Result<(), OwnerCheckError>;
}

impl<F> PipeOwnerCheck for F
where
    F: Fn(BorrowedHandle<'_>) -> Result<(), OwnerCheckError> + Send + Sync,
{
    fn check(&self, pipe: BorrowedHandle<'_>) -> Result<(), OwnerCheckError> {
        self(pipe)
    }
}

/// The real check: the server's process id from the pipe, that process's
/// user SID, compared with the current user's SID.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrentUserOwnerCheck;

impl PipeOwnerCheck for CurrentUserOwnerCheck {
    fn check(&self, pipe: BorrowedHandle<'_>) -> Result<(), OwnerCheckError> {
        let pid = pipe_server_process_id(pipe).map_err(OwnerCheckError::Lookup)?;
        let server = process_user_sid(pid).map_err(OwnerCheckError::Lookup)?;
        let me = current_user_sid().map_err(OwnerCheckError::Lookup)?;
        if server.eq_ignore_ascii_case(&me) {
            Ok(())
        } else {
            Err(OwnerCheckError::NotCurrentUser)
        }
    }
}
