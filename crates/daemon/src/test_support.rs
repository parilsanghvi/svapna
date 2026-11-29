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
//!
//! P1.5: queued resumes can be held behind [`TestParts::resume_gate`] (W6);
//! the tools call [`TestParts::tool_hook`] at each file entry and 64 KB
//! read (W15); [`TestDaemon::outbox_high_water`] gives each connection's
//! queue high-water mark (W12); and [`TestDaemon::stop`] is Quit
//! (`userQuit`, W18).

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use svapna_provider::{
    Clock, GeminiOptions, GeminiParts, GeminiProvider, Jitter, KeyStore, Transport,
};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::{
    ResumeGate, Services, bind, chats, conn, gemini_entry, make_shared, prepare_home,
    provider_options, serve,
};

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
    /// Holds queued resumes until opened (P1.5 W6); `None` starts them at
    /// once.
    pub resume_gate: Option<ResumeGate>,
    /// Called by the tools at each file entry and 64 KB read (P1.5 W15).
    pub tool_hook: Option<svapna_agent::run::ToolHook>,
}

/// A daemon running in the test process.
pub struct TestDaemon {
    home: PathBuf,
    provider: GeminiProvider,
    shared: Arc<conn::Shared>,
    task: JoinHandle<ExitCode>,
}

impl std::fmt::Debug for TestDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestDaemon")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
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
            resume_gate: parts.resume_gate,
            tool_hook: parts.tool_hook,
        };
        let (listener, shared) = make_shared(bound, services, shutdown);
        let task = tokio::spawn({
            let home = home.to_path_buf();
            let shared = Arc::clone(&shared);
            async move { serve(&home, listener, shared).await }
        });
        Ok(Self {
            home: home.to_path_buf(),
            provider,
            shared,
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

    /// How many tasks run or wait to resume (P1.5 T1).
    #[must_use]
    pub fn running_tasks(&self) -> u32 {
        self.shared.chats.running_tasks()
    }

    /// Each open connection's outbound queue high-water mark: connection
    /// id, most events and most bytes ever queued at once (P1.5 W12).
    #[must_use]
    pub fn outbox_high_water(&self) -> Vec<(u64, usize, usize)> {
        let outboxes = self
            .shared
            .outboxes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut out: Vec<(u64, usize, usize)> = outboxes
            .iter()
            .filter_map(|(conn, weak)| {
                weak.upgrade().map(|o| {
                    let (events, bytes) = o.high_water();
                    (*conn, events, bytes)
                })
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// Closes every open connection at once, as a dropped pipe would; the daemon keeps serving (P1.6 C26).
    pub fn drop_all_connections(&self) {
        self.shared.drop_all.send_modify(|n| *n += 1);
    }

    /// Stops the daemon as `daemon.shutdown` with `userQuit` would (P1.5 T3,
    /// W18): every running answer and queued resume is stopped and its
    /// records stored, then the daemon stops; waits for it.
    ///
    /// # Errors
    ///
    /// Fails if the daemon's task panicked.
    pub async fn stop(self) -> io::Result<ExitCode> {
        chats::stop_all_for_quit(&self.shared).await;
        let _ = self.shared.shutdown.send_replace(true);
        self.task.await.map_err(io::Error::other)
    }
}
