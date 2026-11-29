//! The test-only constructor (P1.3 F1, V18; behind the `test-support`
//! feature, never in a shipped build): a daemon running inside the test
//! process, serving its pipe for a test svapna home, with an injected key
//! store, transport, clock and jitter. A test connects to it through the
//! normal pipe protocol (for example to call `provider.setKey`) and makes
//! model calls through [`TestDaemon::provider`], which reads the key the
//! daemon stored.
//!
//! It must be started inside a tokio runtime. It does not install the
//! diagnostics log; a test that wants one calls [`crate::log::init`].
//!
//! Chats run their agent loops on the injected clock (P1.4 H30). The
//! provider takes the TPM overrides of the test home's `config.toml`, with
//! the injected options on top (P1.4 L4). The read tools honour no global
//! git excludes file unless one is given to
//! [`TestDaemon::start_with_excludes`] (P1.4 H22).

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use svapna_provider::{
    Clock, GeminiOptions, GeminiParts, GeminiProvider, Jitter, KeyStore, Transport,
};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::{Services, bind, gemini_entry, prepare_home, provider_options, serve};

/// The parts a test injects.
#[derive(Clone)]
pub struct TestParts {
    /// The key store (an in-memory one, D2).
    pub keys: Arc<dyn KeyStore>,
    /// The transport (a fake one, F1).
    pub transport: Arc<dyn Transport>,
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// The jitter source.
    pub jitter: Arc<dyn Jitter>,
    /// Plain provider configuration.
    pub options: GeminiOptions,
}

/// A daemon running in the test process.
#[derive(Debug)]
pub struct TestDaemon {
    home: PathBuf,
    provider: GeminiProvider,
    shutdown: watch::Sender<bool>,
    task: JoinHandle<ExitCode>,
}

impl TestDaemon {
    /// Starts a daemon for `home` with the injected parts: prepares the
    /// home, creates the pipe as first instance and writes the token, as the
    /// real daemon does, then serves in a spawned task.
    ///
    /// # Errors
    ///
    /// Fails if the home cannot be prepared or the pipe cannot be created
    /// (for example because another daemon serves the same home).
    pub fn start(home: &Path, parts: TestParts) -> io::Result<Self> {
        Self::start_with_excludes(home, parts, None)
    }

    /// As [`TestDaemon::start`], with a global git excludes file for the
    /// read tools (P1.4 H22).
    ///
    /// # Errors
    ///
    /// As for [`TestDaemon::start`].
    pub fn start_with_excludes(
        home: &Path,
        parts: TestParts,
        global_excludes: Option<PathBuf>,
    ) -> io::Result<Self> {
        prepare_home(home)?;
        let entry = gemini_entry(home)?;
        let bound = bind(home).map_err(|failure| {
            io::Error::other(format!(
                "the test daemon could not start (exit code {})",
                failure.code
            ))
        })?;
        let mut options = provider_options(&bound.config);
        options.input_tpm.extend(parts.options.input_tpm);
        let provider = GeminiProvider::new(GeminiParts {
            transport: parts.transport,
            keys: parts.keys,
            entry,
            clock: Arc::clone(&parts.clock),
            jitter: parts.jitter,
            options,
        });
        let (shutdown, _) = watch::channel(false);
        let services = Services {
            provider: provider.clone(),
            clock: parts.clock,
            global_excludes,
        };
        let task = tokio::spawn({
            let home = home.to_path_buf();
            let shutdown = shutdown.clone();
            async move { serve(&home, bound, services, shutdown).await }
        });
        Ok(Self {
            home: home.to_path_buf(),
            provider,
            shutdown,
            task,
        })
    }

    /// The daemon's provider handle (V18).
    #[must_use]
    pub fn provider(&self) -> &GeminiProvider {
        &self.provider
    }

    /// The svapna home it serves.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Whether the daemon is still serving.
    #[must_use]
    pub fn is_running(&self) -> bool {
        !self.task.is_finished()
    }

    /// Stops the daemon as `daemon.shutdown` would and waits for it.
    ///
    /// # Errors
    ///
    /// Fails if the daemon's task panicked.
    pub async fn stop(self) -> io::Result<ExitCode> {
        let _ = self.shutdown.send(true);
        self.task.await.map_err(io::Error::other)
    }
}
