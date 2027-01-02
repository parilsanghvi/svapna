//! The test-only daemon (P1.3 F1, V18): runs in the test process with an injected key store, transport, clock and jitter; needs a tokio runtime.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use svapna_protocol::ChatEvent;
use svapna_provider::{
    ClaudeParts, ClaudeProvider, Clock, GeminiOptions, GeminiParts, GeminiProvider, Jitter,
    KeyEntry, KeyStore, Provider, Providers, Transport,
};
use svapna_store::ChatId;
use tokio::sync::watch;
use tokio::task::JoinHandle;

pub use crate::chats::DeleteStep;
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
    /// Holds queued resumes until opened (P1.5 W6); `None` starts them at once.
    pub resume_gate: Option<ResumeGate>,
    /// Called by the tools at each file entry and 64 KB read (P1.5 W15).
    pub tool_hook: Option<svapna_agent::run::ToolHook>,
}

/// What else a test may give the daemon (P2.2 W2, P2.3 B3).
#[derive(Clone, Default)]
pub struct TestOptions {
    /// The global git excludes file the read tools honour (P1.4 H22).
    pub global_excludes: Option<PathBuf>,
    /// Where chat clones go; `<home>\svwt` when absent.
    pub clones_root: Option<PathBuf>,
    /// The shell commands run in; the one found on the system when absent.
    pub shell: Option<svapna_agent::shell::Shell>,
    /// Auto's test-only inputs (A3); absent, the daemon is not elevated (SEAM-ELEV's default) and uses A2's judge.
    pub auto: Option<crate::AutoSetup>,
    /// The transport of Claude's client (Claude C3); absent, the one of `TestParts`.
    pub claude: Option<Arc<dyn Transport>>,
    /// What this build lets Claude's models do (Claude C3 J5); as the product when absent.
    pub models: Option<crate::ModelSeams>,
    /// What cleans a picture, for how long, and the models that read one (b8); as the product when absent.
    pub pictures: Option<crate::PictureSeams>,
}

impl std::fmt::Debug for TestOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestOptions").finish_non_exhaustive()
    }
}

/// The longest a held shell search waits for its test.
const SEARCH_WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct SearchState {
    ended: bool,
    gave_up: bool,
}

/// A daemon's search for its shell that finds nothing until the test ends it (A3 D3).
pub struct ShellSearch {
    home: PathBuf,
    finds: Arc<svapna_agent::shell::Shell>,
    state: Mutex<SearchState>,
    changed: Condvar,
}

impl std::fmt::Debug for ShellSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShellSearch")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

static SEARCHES: Mutex<Vec<Arc<ShellSearch>>> = Mutex::new(Vec::new());

/// Holds the search of the next daemon on `home`, which then finds `finds`.
#[must_use]
pub fn hold_shell_search(home: &Path, finds: svapna_agent::shell::Shell) -> Arc<ShellSearch> {
    let search = Arc::new(ShellSearch {
        home: home.to_path_buf(),
        finds: Arc::new(finds),
        state: Mutex::default(),
        changed: Condvar::new(),
    });
    SEARCHES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Arc::clone(&search));
    search
}

impl ShellSearch {
    /// Ends the search; false when it had waited too long and went on without the test.
    #[must_use]
    pub fn end(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.ended = true;
        self.changed.notify_all();
        !state.gave_up
    }

    fn wait(&self) {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, SEARCH_WAIT, |s| !s.ended && !s.gave_up)
            .unwrap_or_else(PoisonError::into_inner);
        state.gave_up |= !state.ended;
    }
}

fn search_of(home: &Path) -> Option<Arc<ShellSearch>> {
    let searches = SEARCHES.lock().unwrap_or_else(PoisonError::into_inner);
    searches.iter().find(|s| s.home == home).cloned()
}

pub(crate) fn before_shell_search(home: &Path) {
    if let Some(search) = search_of(home) {
        search.wait();
    }
}

pub(crate) fn shell_found(
    home: &Path,
    found: Arc<svapna_agent::shell::Shell>,
) -> Arc<svapna_agent::shell::Shell> {
    search_of(home).map_or(found, |search| Arc::clone(&search.finds))
}

/// A payload whose serialization always fails (perf Z5.5, Q9).
struct Unserializable;

impl serde::Serialize for Unserializable {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom(
            "this test payload never serializes",
        ))
    }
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
    /// Starts a daemon for `home` with the injected parts, as the real daemon does, serving in a spawned task.
    /// # Errors
    /// Fails if the home cannot be prepared or the pipe cannot be created (another daemon serves the home).
    pub fn start(home: &Path, parts: TestParts) -> io::Result<Self> {
        Self::start_with_excludes(home, parts, None)
    }

    /// As [`TestDaemon::start`], with a global git excludes file for the read tools (P1.4 H22); chat clones go to `<home>\svwt`.
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_excludes(
        home: &Path,
        parts: TestParts,
        global_excludes: Option<PathBuf>,
    ) -> io::Result<Self> {
        let clones_root = home.join(svapna_agent::workspace::CLONES_FOLDER);
        Self::start_with_clones(home, parts, global_excludes, clones_root)
    }

    /// As [`TestDaemon::start_with_excludes`], with the folder chat clones go to in place of `%USERPROFILE%\svwt` (P2.2 W2).
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_clones(
        home: &Path,
        parts: TestParts,
        global_excludes: Option<PathBuf>,
        clones_root: PathBuf,
    ) -> io::Result<Self> {
        Self::start_with_options(
            home,
            parts,
            TestOptions {
                global_excludes,
                clones_root: Some(clones_root),
                ..TestOptions::default()
            },
        )
    }

    /// As [`TestDaemon::start`], with [`TestOptions`].
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_options(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
    ) -> io::Result<Self> {
        Self::start_with_gate(
            home,
            parts,
            options,
            svapna_agent::gate::GateSeams::default(),
        )
    }

    /// As [`TestDaemon::start_with_options`], with the gate's test hooks (O3).
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_gate(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
        gate: svapna_agent::gate::GateSeams,
    ) -> io::Result<Self> {
        Self::start_with_memory(home, parts, options, gate, crate::MemorySeams::default())
    }

    /// As [`TestDaemon::start_with_gate`], with memory's test hooks (M4).
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_memory(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
        gate: svapna_agent::gate::GateSeams,
        memory: crate::MemorySeams,
    ) -> io::Result<Self> {
        Self::start_with_dreams(
            home,
            parts,
            options,
            gate,
            memory,
            crate::DreamSeams::default(),
        )
    }

    /// As [`TestDaemon::start_with_memory`], with a PC, steps and a clock for dreams (V2.5 D6).
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_dreams(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
        gate: svapna_agent::gate::GateSeams,
        memory: crate::MemorySeams,
        dreams: crate::DreamSeams,
    ) -> io::Result<Self> {
        Self::start_whole(home, parts, options, (gate, memory, dreams), None)
    }

    /// As [`TestDaemon::start_with_options`], with a client for Claude's models (Claude C1 N2).
    /// # Errors
    /// As for [`TestDaemon::start`].
    pub fn start_with_claude(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
        dreams: crate::DreamSeams,
        claude: Arc<dyn Provider>,
    ) -> io::Result<Self> {
        let hooks = (
            svapna_agent::gate::GateSeams::default(),
            crate::MemorySeams::default(),
            dreams,
        );
        Self::start_whole(home, parts, options, hooks, Some(claude))
    }

    fn start_whole(
        home: &Path,
        parts: TestParts,
        options: TestOptions,
        (gate, memory, mut dreams): (
            svapna_agent::gate::GateSeams,
            crate::MemorySeams,
            crate::DreamSeams,
        ),
        claude: Option<Arc<dyn Provider>>,
    ) -> io::Result<Self> {
        let TestOptions {
            global_excludes,
            clones_root,
            shell,
            auto,
            claude: claude_transport,
            models,
            pictures,
        } = options;
        let clones_root =
            clones_root.unwrap_or_else(|| home.join(svapna_agent::workspace::CLONES_FOLDER));
        prepare_home(home)?;
        let entry = gemini_entry(home)?;
        // The real exit would end every test of the process, and as if all had passed.
        dreams.exit.get_or_insert_with(|| Arc::new(|| {}));
        let bound = bind(home, dreams.wall.clone()).map_err(|failure| {
            io::Error::other(format!(
                "the test daemon could not start (exit code {})",
                failure.code
            ))
        })?;
        let mut options = provider_options(&bound.config);
        options.input_tpm.extend(parts.options.input_tpm);
        let claude_parts = ClaudeParts {
            transport: claude_transport.unwrap_or_else(|| Arc::clone(&parts.transport)),
            keys: Arc::clone(&parts.keys),
            entry: KeyEntry::claude(&bound.home_hash),
            clock: Arc::clone(&parts.clock),
            jitter: Arc::clone(&parts.jitter),
        };
        let provider = GeminiProvider::new(GeminiParts {
            transport: parts.transport,
            keys: parts.keys,
            entry,
            clock: Arc::clone(&parts.clock),
            jitter: parts.jitter,
            options,
        });
        let client = ClaudeProvider::new(claude_parts, provider.secrets().clone());
        let (shutdown, _) = watch::channel(false);
        let mut providers = Providers::new(provider.clone()).with_claude_client(client);
        if let Some(claude) = claude {
            providers = providers.with_claude(claude);
        }
        let pictures = pictures.unwrap_or_default();
        let providers = providers.with_picture_models(pictures.models);
        let services = Services {
            provider: providers,
            clock: parts.clock,
            global_excludes,
            resume_gate: parts.resume_gate,
            tool_hook: parts.tool_hook,
            clones_root,
            shell: shell.map(Arc::new),
            auto: auto.unwrap_or_else(|| crate::AutoSetup {
                elevated: Some(false),
                ..crate::AutoSetup::default()
            }),
            gate,
            memory,
            dreams,
            models: models.unwrap_or_default(),
            pictures,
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

    /// The inputs this daemon's workspace operations use, for calling them directly (P2.2 K, D, X).
    #[must_use]
    pub fn workspace_env(&self) -> svapna_agent::workspace::WorkspaceEnv {
        crate::workspaces::env(&self.shared)
    }

    /// Makes the user's choice about dreams, as the methods that carry it will (V2.5 D6 O5).
    /// # Errors
    /// Fails if `config.toml` can't be written.
    pub fn choose(&self, choice: &crate::DreamChoice) -> Result<(), svapna_store::SetConfigError> {
        let made = self.shared.dreams.choose(std::slice::from_ref(choice));
        made.map(|_| ())
    }

    /// The daemon's store, for calling the workspace operations directly.
    #[must_use]
    pub fn store(&self) -> Arc<svapna_store::Store> {
        Arc::clone(&self.shared.store)
    }

    /// Whether process `pid` is inside this daemon's agent job, as the caller check asks (P2.3 J2, P2.4 C1).
    /// # Errors
    /// Fails if the process can't be opened or has exited.
    pub fn is_agent_process(&self, pid: u32) -> io::Result<bool> {
        self.shared.agent_job.contains_live(pid)
    }

    /// The shell this daemon's commands run in (P2.3 B3). Blocking.
    #[must_use]
    pub fn shell(&self) -> Arc<svapna_agent::shell::Shell> {
        crate::conn::shell_of(&self.shared)
    }

    /// Memory's one handle, for a test that writes through it (M4); `None` once the daemon is stopping.
    #[must_use]
    pub fn memory_repo(&self) -> Option<Arc<svapna_memory::MemoryRepo>> {
        self.shared.memory.repo()
    }

    /// Dream state's one handle, for a test that reads what a night left (V2.5 D11); `None` once the daemon is stopping.
    #[must_use]
    pub fn dreams(&self) -> Option<Arc<svapna_dream::DreamState>> {
        self.shared.pending.dreams()
    }

    /// From now on the daemon looks code references up with `git`, memory's own `head` included (M4 CC, WR3).
    pub fn memory_checkouts(&self, git: Arc<dyn svapna_memory::CheckoutGit>) {
        self.shared.memory.look_up_with(git);
    }

    /// Counts a write made through [`TestDaemon::memory_repo`] and sends memory's status, as the daemon's own writes do (M4 ST2, HK2).
    pub fn memory_wrote(&self) {
        self.shared.memory.wrote();
    }

    /// Calls `hook` before each read of memory a task open or a run makes, on the read's own thread, which waits until it returns (M3 PN4).
    pub fn on_memory_read(&self, hook: svapna_agent::memory::ReadHook) {
        self.shared.memory.set_read_hook(hook);
    }

    /// Until dropped, counts as a running memory method that writes or checks (M4 HK2).
    #[must_use]
    pub fn memory_working(&self) -> impl Drop + Send + use<> {
        self.shared.memory.working()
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

    /// Each open connection's id with the most events and bytes ever queued at once (P1.5 W12).
    #[must_use]
    pub fn outbox_high_water(&self) -> Vec<(u64, usize, usize)> {
        let outboxes = self
            .shared
            .outboxes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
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

    /// Publishes `event` as stored event `seq` of `chat` with a line that fails to serialize, so nothing is sent while `event` still updates the run state (perf Z5.5, Q9).
    pub fn publish_unserializable(&self, chat: &ChatId, seq: u64, event: &ChatEvent) {
        let stored = svapna_store::Appended {
            seq,
            stored_at: None,
        };
        self.shared
            .chats
            .publish_as(chat, &stored, event, &Unserializable);
    }

    /// Calls `hook` on the blocking pool each time a new chat's folder exists but its first mode isn't decided yet (O8 F1, F7); only the first hook set counts.
    pub fn on_chat_creating(&self, hook: Arc<dyn Fn(&ChatId) + Send + Sync>) {
        self.shared.chats.set_creating_hook(hook);
    }

    /// Calls `hook` on the blocking pool at each step of every chat's delete (UI-2 UC4); only the first hook set counts.
    pub fn on_delete_step(&self, hook: crate::chats::DeleteHook) {
        self.shared.chats.set_delete_hook(hook);
    }

    /// Calls `hook` on the blocking pool in the middle of each `chat.subscribe`, once the chat's state is noted and before any of it is sent; only the first hook set counts.
    pub fn on_chat_opening(&self, hook: Arc<dyn Fn(&ChatId) + Send + Sync>) {
        self.shared.chats.set_opening_hook(hook);
    }

    /// Calls `hook` at each step of `chat.find`, `chat.search` and `chat.files`, on the thread that reads (b2); only the first hook set counts.
    pub fn on_finding_step(&self, hook: crate::FindingHook) {
        self.shared.finding.set_hook(hook);
    }

    /// Makes `chat.files` list at most `most` files (b2 AT5).
    pub fn set_most_files(&self, most: usize) {
        self.shared.finding.listings.set_most(most);
    }

    /// Closes every open connection at once, as a dropped pipe would; the daemon keeps serving (P1.6 C26).
    pub fn drop_all_connections(&self) {
        self.shared.drop_all.send_modify(|n| *n += 1);
    }

    /// Stops the daemon as `daemon.shutdown` with `userQuit` would (P1.5 T3, W18) and waits for it.
    /// # Errors
    /// Fails if the daemon's task panicked.
    pub async fn stop(self) -> io::Result<ExitCode> {
        chats::stop_all_for_quit(&self.shared).await;
        let _ = self.shared.shutdown.send_replace(true);
        let code = self.task.await.map_err(io::Error::other)?;
        let shared = self.shared;
        let _ = tokio::task::spawn_blocking(move || shared.memory.wait_closed()).await;
        Ok(code)
    }
}
