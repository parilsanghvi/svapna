//! The daemon's side of the pipe (S2, S3, S4, L6).

use std::io;
use std::os::windows::io::AsHandle;

use svapna_winsys::pipe::{create_pipe_server, pipe_client_process_id};
use tokio::net::windows::named_pipe::NamedPipeServer;

/// Accepts connections on the daemon's pipe; one instance always listens, so clients can connect at once (L6).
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
    /// Creates the first owner-only, remote-rejecting instance of `name` (S2, S3); needs a tokio runtime.
    /// # Errors
    /// Fails if the pipe cannot be created; [`svapna_winsys::pipe::is_name_in_use`] tells if the name is taken.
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

    /// Waits for the next client, creating the next listening instance before it returns. Cancel safe.
    /// # Errors
    /// Fails if the connect or the next instance fails; the listener stays usable if an instance was made.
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
