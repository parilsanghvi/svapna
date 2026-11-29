//! The daemon's side of the pipe (S2, S3, S4, L6).

use std::io;
use std::os::windows::io::AsHandle;

use svapna_winsys::pipe::{create_pipe_server, pipe_client_process_id};
use tokio::net::windows::named_pipe::NamedPipeServer;

/// Accepts connections on the daemon's pipe. There is always one listening
/// instance, so several clients may connect at once (L6).
#[derive(Debug)]
pub struct PipeListener {
    name: String,
    listening: NamedPipeServer,
}

/// One accepted connection.
#[derive(Debug)]
pub struct Accepted {
    /// The connected pipe instance.
    pub pipe: NamedPipeServer,
    /// The client's process id, if it could be looked up (S4).
    pub client_pid: Option<u32>,
}

impl PipeListener {
    /// Creates the first instance of `name`, owner-only and rejecting remote
    /// clients, with the first-instance flag (S2, S3). Must be called from
    /// within a tokio runtime.
    ///
    /// # Errors
    ///
    /// Fails if the pipe cannot be created; if any process already holds the
    /// name, [`svapna_winsys::pipe::is_name_in_use`] is true for the error.
    pub fn bind_first(name: &str) -> io::Result<Self> {
        let listening = create_pipe_server(name, true)?;
        Ok(Self {
            name: name.to_owned(),
            listening,
        })
    }

    /// The pipe name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Waits for the next client. Before it returns, the next listening
    /// instance is created (without the first-instance flag, still
    /// owner-only and rejecting remote clients). Cancel safe.
    ///
    /// # Errors
    ///
    /// Fails if the connect or the next instance fails. The listener stays
    /// usable when a new instance could be created.
    pub async fn accept(&mut self) -> io::Result<Accepted> {
        if let Err(e) = self.listening.connect().await {
            // Drop the failed instance and listen on a fresh one.
            self.listening = create_pipe_server(&self.name, false)?;
            return Err(e);
        }
        let next = create_pipe_server(&self.name, false)?;
        let pipe = std::mem::replace(&mut self.listening, next);
        let client_pid = pipe_client_process_id(pipe.as_handle()).ok();
        Ok(Accepted { pipe, client_pid })
    }
}
