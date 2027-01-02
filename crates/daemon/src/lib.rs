//! The svapna daemon (P1.1 to P1.4); the binary only prepares home and the log and calls [`run`], so tests can start one in-process (P1.3 F1, V18).

mod auto;
mod changes;
mod chats;
mod checks;
mod conn;
mod dreams;
mod finding;
pub mod log;
mod memory;
mod models;
mod onboarding;
mod outbox;
mod pending;
mod pictures;
mod project_config;
mod rules;
mod token;
mod tool_servers;
mod usage;
mod workspaces;

#[cfg(feature = "test-support")]
pub mod test_support;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use svapna_ipc::home::{daemon_dir, home_hash_for, logs_dir, pipe_name_for_home};
use svapna_ipc::server::PipeListener;
use svapna_judge::{CompletionJudge, Judge};
use svapna_protocol::{BuildVersion, ConfigWarningParams, Secret};
use svapna_provider::{
    ClaudeProvider, Clock, GeminiOptions, GeminiProvider, KeyEntry, KeyStore, Provider as _,
    Providers, Secrets, TokioClock, WindowsKeyStore,
};
use svapna_store::{Config, ConfigWarning, GitLocatorInputs, ProjectResolver, Store, locate_git};
use svapna_winsys::pipe::is_name_in_use;
use tokio::sync::watch;
use tokio::task::JoinSet;

/// The provider crate, for callers of the test-only constructor.
pub use svapna_provider as provider;

pub use memory::{MemorySeams, MemoryStep, StepHook, TidyLook};
#[cfg(feature = "test-support")]
pub use memory::{actions as memory_actions, graph as memory_graph, typed as memory_typed};

pub use dreams::{
    AtLogin, DreamChoice, DreamSeams, Held, Pc, StepsMaker, ThisPc, at_login, is_installed,
};

pub use finding::{FindingHook, FindingStep};
pub use models::ModelSeams;
pub use pictures::{Cleaner, PictureSeams};

pub use auto::{AutoSetup, DefaultNotTaken, FirstMode, NewChatKind, first_mode};

/// Exit code for a failed start-up before the pipe exists.
pub const EXIT_STARTUP_FAILED: u8 = 1;

/// Exit code when another process already holds the pipe name (S3, L1).
pub const EXIT_PIPE_IN_USE: u8 = 2;

/// Bounds the wait for connections to close, so Quit's worst case (2 s loops, 1 s drain, this) stays under L3's 5 s.
const CLOSE_WAIT: Duration = Duration::from_millis(1500);

/// What the daemon serves besides the pipe protocol.
#[derive(Clone)]
pub struct Services {
    /// The providers, each with its own key entry (K1, K2, Claude C3 K1).
    pub provider: Providers,
    /// The clock the agent loop's delta window runs on (P1.4 H30).
    pub clock: Arc<dyn Clock>,
    /// The global git excludes file the read tools honour (P1.4 H22).
    pub global_excludes: Option<PathBuf>,
    /// Test-only: queued resumes wait until it opens (P1.5 W6).
    pub resume_gate: Option<ResumeGate>,
    /// Test-only: called by the tools at each file entry and 64 KB read (P1.5 W15).
    pub tool_hook: Option<svapna_agent::run::ToolHook>,
    /// Where chat clones live: `%USERPROFILE%\svwt` (P2.2 W2).
    pub clones_root: PathBuf,
    /// Test-only: the shell commands run in, in place of the one found on the system (P2.3 B3).
    pub shell: Option<Arc<svapna_agent::shell::Shell>>,
    /// Test-only inputs for Auto (A3); empty in the product.
    pub auto: AutoSetup,
    /// Test-only hooks for the gate (O3); empty in the product.
    pub gate: svapna_agent::gate::GateSeams,
    /// Test-only hooks for memory (M4); empty in the product.
    pub memory: MemorySeams,
    /// The trial that `main` read of, and test-only parts of dreams (V2.5 D6).
    pub dreams: DreamSeams,
    /// Test-only: what this build lets Claude's models do; empty in the product (Claude C3 J5).
    pub models: ModelSeams,
    /// Test-only: what cleans a picture, and how long it may take; empty in the product (b8 IN7).
    pub pictures: PictureSeams,
}

/// A gate queued resumes wait behind until it opens (P1.5 W6, test-only).
#[derive(Debug, Clone, Default)]
pub struct ResumeGate {
    open: Arc<tokio::sync::watch::Sender<bool>>,
}

impl ResumeGate {
    /// A closed gate.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open: Arc::new(tokio::sync::watch::Sender::new(false)),
        }
    }

    /// Opens the gate; waiting resumes start.
    pub fn open(&self) {
        self.open.send_replace(true);
    }

    /// Waits until the gate is open.
    pub async fn wait(&self) {
        let mut rx = self.open.subscribe();
        let _ = rx.wait_for(|open| *open).await;
    }
}

impl std::fmt::Debug for Services {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Services")
            .field("provider", &self.provider)
            .field("global_excludes", &self.global_excludes)
            .field("clones_root", &self.clones_root)
            .finish_non_exhaustive()
    }
}

/// The provider options `config.toml` gives (P1.4 L4, P1.3 I6, V27).
#[must_use]
pub fn provider_options(config: &Config) -> GeminiOptions {
    GeminiOptions {
        input_tpm: config
            .gemini_input_tpm()
            .iter()
            .map(|(model, tpm)| (model.clone(), *tpm))
            .collect::<HashMap<_, _>>(),
    }
}

impl Services {
    /// The production services for `home`: Credential Manager, the home-scoped entry and the real transport.
    /// # Errors
    /// Fails if the home hash cannot be computed or the store cannot be opened.
    pub fn production(home: &Path) -> io::Result<Self> {
        let home_hash = home_hash_for(home)?;
        let keys: Arc<dyn KeyStore> = Arc::new(WindowsKeyStore::new().map_err(io::Error::other)?);
        let entry = KeyEntry::gemini(&home_hash);
        let gemini = GeminiProvider::production(Arc::clone(&keys), entry, GeminiOptions::default());
        let entry = KeyEntry::claude(&home_hash);
        let claude = claude_client(keys, entry, gemini.secrets().clone());
        Ok(Self {
            provider: Providers::new(gemini).with_claude_client(claude),
            clock: Arc::new(TokioClock::new()),
            global_excludes: svapna_agent::default_global_excludes(),
            resume_gate: None,
            tool_hook: None,
            clones_root: svapna_winsys::folders::profile_dir()?
                .join(svapna_agent::workspace::CLONES_FOLDER),
            shell: None,
            auto: AutoSetup::default(),
            gate: svapna_agent::gate::GateSeams::default(),
            memory: MemorySeams::default(),
            dreams: DreamSeams::default(),
            models: ModelSeams::default(),
            pictures: PictureSeams::default(),
        })
    }
}

/// Claude's client on the user's key.
#[cfg(not(feature = "test-seam"))]
fn claude_client(keys: Arc<dyn KeyStore>, entry: KeyEntry, secrets: Secrets) -> ClaudeProvider {
    ClaudeProvider::production(keys, entry, secrets)
}

/// The same, or on our own test sign-in when the environment names one (Claude C6 R8).
#[cfg(feature = "test-seam")]
fn claude_client(keys: Arc<dyn KeyStore>, entry: KeyEntry, secrets: Secrets) -> ClaudeProvider {
    use svapna_provider::sign_in::{SignIn, SignInParts};
    match SignInParts::from_environment(Arc::new(TokioClock::new())) {
        Some(parts) => SignIn::new(parts, secrets).client(keys, entry),
        None => ClaudeProvider::production(keys, entry, secrets),
    }
}

/// The Gemini key's entry for `home` (K1): service `svapna`, user `gemini-<home hash>`.
/// # Errors
/// Fails if the home cannot be created or resolved.
pub fn gemini_entry(home: &Path) -> io::Result<KeyEntry> {
    Ok(KeyEntry::gemini(&home_hash_for(home)?))
}

/// Creates svapna home, `daemon\` and `logs\` if missing (K15).
/// # Errors
/// Fails if a folder cannot be created.
pub fn prepare_home(home: &Path) -> io::Result<()> {
    for dir in [home.to_path_buf(), daemon_dir(home), logs_dir(home)] {
        std::fs::create_dir_all(&dir)?;
    }
    Ok(())
}

/// Runs the daemon for `home` until `daemon.shutdown` (L2, L3).
pub async fn run(home: &Path, services: Services) -> ExitCode {
    let bound = match bind(home, services.dreams.wall.clone()) {
        Ok(bound) => bound,
        Err(failure) => return ExitCode::from(failure.code),
    };
    // P1.4 L4: the provider takes config's TPM overrides.
    let gemini = services
        .provider
        .gemini()
        .with_options(provider_options(&bound.config));
    let services = Services {
        provider: services.provider.clone().with_gemini(gemini),
        ..services
    };
    let (shutdown, _) = watch::channel(false);
    let (listener, shared) = make_shared(bound, services, shutdown);
    serve(home, listener, shared).await
}

/// This build's version (H5, K2).
fn this_version() -> BuildVersion {
    BuildVersion {
        semver: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: env!("SVAPNA_BUILD_ID").to_owned(),
    }
}

/// A pipe created as first instance, its token written (S3, H2), and the store opened (P1.2).
struct Bound {
    listener: PipeListener,
    token: Secret,
    version: BuildVersion,
    home: PathBuf,
    config_warnings: Vec<ConfigWarning>,
    resolver: Arc<ProjectResolver>,
    store: Arc<Store>,
    config: Config,
    git: Option<PathBuf>,
    agent_job: Arc<svapna_agent::shell::AgentJob>,
    /// Names the keys of the tool servers (V2.6 MCP1 K1).
    home_hash: String,
}

/// The config warnings as sent to clients after the handshake (C3, S14), the judge's after the store's, each key once (A3 U5).
fn config_warning_params(
    warnings: &[ConfigWarning],
    judge: &[svapna_judge::ConfigWarning],
) -> Option<ConfigWarningParams> {
    if warnings.is_empty() && judge.is_empty() {
        return None;
    }
    let mut keys: Vec<String> = Vec::new();
    let named = warnings
        .iter()
        .filter_map(ConfigWarning::key)
        .chain(judge.iter().map(svapna_judge::ConfigWarning::key));
    for key in named {
        if !keys.iter().any(|k| k == key) {
            keys.push(key.to_owned());
        }
    }
    Some(ConfigWarningParams {
        keys,
        unreadable: warnings.contains(&ConfigWarning::Unreadable),
    })
}

/// Why the daemon could not start; already logged.
#[derive(Debug)]
struct StartFailure {
    code: u8,
}

fn bind(home: &Path, wall: Option<Arc<dyn svapna_store::Clock>>) -> Result<Bound, StartFailure> {
    let version = this_version();
    let pipe = pipe_name_for_home(home).map_err(|e| {
        tracing::error!(reason = "the pipe name could not be computed", error = %e, "daemon not started");
        StartFailure {
            code: EXIT_STARTUP_FAILED,
        }
    })?;

    let home_hash = home_hash_for(home).map_err(|e| {
        tracing::error!(error = %e, "the home hash could not be computed");
        StartFailure {
            code: EXIT_STARTUP_FAILED,
        }
    })?;

    // S3: first instance, or exit without touching the token file.
    let listener = match PipeListener::bind_first(&pipe) {
        Ok(listener) => listener,
        Err(e) if is_name_in_use(&e) => {
            tracing::error!(
                reason = "another process already holds the pipe name",
                pipe = pipe.as_str(),
                "daemon not started"
            );
            return Err(StartFailure {
                code: EXIT_PIPE_IN_USE,
            });
        }
        Err(e) => {
            tracing::error!(reason = "the pipe could not be created", pipe = pipe.as_str(), error = %e, "daemon not started");
            return Err(StartFailure {
                code: EXIT_STARTUP_FAILED,
            });
        }
    };

    // H2: only after the pipe exists.
    let token = token::generate().map_err(|e| {
        tracing::error!(error = %e, "the token could not be generated");
        StartFailure {
            code: EXIT_STARTUP_FAILED,
        }
    })?;
    if let Err(e) = token::write(home, &token) {
        tracing::error!(error = %e, "the token file could not be written");
        return Err(StartFailure {
            code: EXIT_STARTUP_FAILED,
        });
    }

    // P1.2: the store, its start-up cleanup, config and git.
    let store = Arc::new(match wall {
        Some(wall) => Store::with_clock(home, wall),
        None => Store::open(home),
    });
    let stale = store.clean_stale_temp_files();
    let expired = store.purge_expired_deleted_chats();
    let config = store.load_config();
    let git = locate_git(&GitLocatorInputs::from_system());
    // P2.3 J2: every agent process lives in this job, the single test of P2.4 C1's caller check.
    let agent_job = svapna_agent::shell::AgentJob::new().map_err(|e| {
        tracing::error!(error = %e, "the agent job could not be created");
        StartFailure {
            code: EXIT_STARTUP_FAILED,
        }
    })?;

    tracing::info!(
        pid = std::process::id(),
        semver = version.semver.as_str(),
        build_id = version.build_id.as_str(),
        pipe = pipe.as_str(),
        home = %home.display(),
        git = git.as_ref().map(|g| g.display().to_string()),
        stale_temp_files = stale,
        expired_deleted_chats = expired,
        "daemon started"
    );
    Ok(Bound {
        listener,
        token,
        version,
        home: home.to_path_buf(),
        config_warnings: config.warnings,
        resolver: Arc::new(ProjectResolver::new(Arc::clone(&store), git.clone())),
        store,
        config: config.config,
        git,
        agent_job: Arc::new(agent_job),
        home_hash,
    })
}

/// What is wrong with the names of the checks in config.toml (A2 R1, A3 U5, O5 R4).
fn check_warnings(services: &Services, config: &Config) -> Vec<svapna_judge::ConfigWarning> {
    let role = |role| config.role_model(role).map(str::to_owned);
    let judges = svapna_judge::JudgeConfig {
        judge_light: role("judgeLight"),
        judge_strong: role("judgeStrong"),
    };
    let provider = Arc::new(services.provider.clone());
    let clock = Arc::clone(&services.clock);
    let mut warnings = Vec::new();
    if services.auto.judge.is_none() {
        let (_, of_auto) = Judge::from_config(&judges, provider.clone(), Arc::clone(&clock));
        warnings.extend(of_auto);
    }
    let end = role("completionJudge");
    let (_, of_end) = CompletionJudge::from_config(end.as_deref(), provider, clock);
    warnings.extend(of_end);
    warnings
}

/// The lines of `context.history_tokens` that are over their model's size, which the run holds them to (b5 BM3).
fn history_warnings(services: &Services, config: &Config) -> Vec<ConfigWarning> {
    let mut warnings = Vec::new();
    for (model, tokens) in config.history_tokens() {
        let size = services.provider.capabilities(model).context_tokens;
        if let Some(size) = size.filter(|size| size < tokens) {
            tracing::warn!(%model, tokens, size, "the history set for a model is over the model's size");
            warnings.push(ConfigWarning::Clamped {
                key: format!("context.history_tokens.\"{model}\""),
            });
        }
    }
    warnings
}

/// The state every connection shares, built from a bound pipe.
fn make_shared(
    bound: Bound,
    services: Services,
    shutdown: watch::Sender<bool>,
) -> (PipeListener, Arc<conn::Shared>) {
    let Bound {
        listener,
        token,
        version,
        home: bound_home,
        mut config_warnings,
        resolver,
        store,
        config,
        git,
        agent_job,
        home_hash,
    } = bound;
    config_warnings.extend(history_warnings(&services, &config));
    let judge_warnings = check_warnings(&services, &config);
    let auto = Arc::new(auto::AutoHub::new(services.auto.clone(), &store));
    let config_warning = config_warning_params(&config_warnings, &judge_warnings);
    let rules = Arc::new(svapna_agent::RulesBook::new(bound_home.clone()));
    let project_configs = Arc::new(svapna_agent::ProjectConfigBook::new(bound_home.clone()));
    let fixed_shell = services.shell.clone();
    let chats = Arc::new(chats::ChatHub::default());
    chats.pictures.set_seams(services.pictures.clone());
    let status_hub = Arc::clone(&chats);
    rules.set_listener(Arc::new(move |status| {
        chats::broadcast_rules_status(&status_hub, status);
    }));
    let config_hub = Arc::clone(&chats);
    project_configs.set_status_listener(Arc::new(move |status| {
        project_config::broadcast_status(&config_hub, status);
    }));
    let facts_store = Arc::clone(&store);
    project_configs.add_listener(Arc::new(move |event| {
        project_config::store_task_facts(&facts_store, event);
    }));
    let tool_servers = Arc::new(svapna_mcp::ToolServerBook::new(
        &bound_home,
        home_hash,
        Arc::clone(services.provider.gemini().key_store()),
    ));
    rules.set_servers(Arc::clone(&tool_servers));
    let (servers_hub, servers_store) = (Arc::clone(&chats), Arc::clone(&store));
    tool_servers.set_listener(Arc::new(move |status| {
        tool_servers::broadcast(&servers_hub, &servers_store, status);
    }));
    let tool_connections = tool_servers::connections(&bound_home, &tool_servers, &chats);
    let memory = memory::MemoryHub::open(
        &store,
        git,
        &chats,
        Arc::clone(&services.clock),
        services.memory.clone(),
    );
    let models = models::ModelBook::open(&store, &config, &services.provider, services.models);
    let pending =
        pending::PendingHub::open(&store, &memory, &chats, &services.provider, &tool_servers);
    let dreams = dreams::Dreams::new(
        &config,
        &models,
        &store,
        &chats,
        Arc::clone(&services.clock),
        services.dreams.clone(),
    );
    let shared = Arc::new(conn::Shared {
        token,
        version,
        shutdown,
        home: bound_home,
        config_warning,
        resolver,
        services,
        store,
        config,
        chats,
        workspaces: Arc::new(workspaces::WorkspaceHub::default()),
        outboxes: std::sync::Mutex::new(std::collections::HashMap::new()),
        drop_all: watch::channel(0).0,
        agent_job,
        rules,
        project_configs,
        tool_servers,
        tool_connections,
        shell: std::sync::Mutex::new(fixed_shell),
        auto,
        onboarding: onboarding::OnboardingHub::default(),
        finding: finding::FindingHub::default(),
        memory,
        pending,
        dreams,
        models,
    });
    let weak = Arc::downgrade(&shared);
    shared.chats.set_workspace_hook(Arc::new(move |chat| {
        if let Some(shared) = weak.upgrade() {
            auto::refresh_soon(&shared, chat);
        }
    }));
    (listener, shared)
}

/// Takes connections until the daemon is to stop, and gives those that are open.
async fn accept_until_stop(
    listener: &mut PipeListener,
    shared: &Arc<conn::Shared>,
    stopping: &mut watch::Receiver<bool>,
) -> JoinSet<()> {
    let mut connections = JoinSet::new();
    let mut next_conn: u64 = 1;
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(accepted) => {
                    let conn = next_conn;
                    next_conn += 1;
                    tracing::info!(conn, pid = accepted.client_pid, "connection accepted");
                    connections.spawn(conn::serve(Arc::clone(shared), accepted.pipe, conn, accepted.client_pid));
                }
                Err(e) => {
                    tracing::warn!(error = %e, "a connection could not be accepted");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            },
            // `wait_for` also sees a stop sent before this task first ran.
            () = async {
                let _ = stopping.wait_for(|stop| *stop).await;
            } => break,
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    connections
}

/// Serves until shutdown; every chat is repaired and resumes queued before any connection is accepted (P1.5 R2, R3, W7).
async fn serve(home: &Path, mut listener: PipeListener, shared: Arc<conn::Shared>) -> ExitCode {
    let mut stopping = shared.shutdown.subscribe();
    let repair_shared = Arc::clone(&shared);
    let (resumes, remembered) = tokio::task::spawn_blocking(move || {
        // O7 H10: before a cut-off clone is marked failed, so its onboarding chat still counts as never started.
        let (resumes, remembered) = chats::repair_all(
            &repair_shared.store,
            &repair_shared.chats,
            &repair_shared.config,
            &repair_shared.models,
        );
        // P2.2 Y9: a chat found preparing counts as a failed attempt, before any client sees it.
        let failed = svapna_agent::workspace::recover_at_start(
            &workspaces::env(&repair_shared),
            &repair_shared.store,
        );
        if failed > 0 {
            tracing::info!(chats = failed, "interrupted clones were marked failed");
        }
        // P2.8 W5: a write cut off by a crash is finished or put back before any client sees the chat.
        chats::repair_bring_backs(
            &workspaces::env(&repair_shared),
            || workspaces::review_services(&repair_shared),
            &repair_shared.store,
            &repair_shared.chats,
        );
        (resumes, Some(remembered))
    })
    .await
    .unwrap_or_default();
    // V2.5 D9 C1: beside the pipe, since settling an old dream may take long; tasks wait for its first step alone.
    let check_shared = Arc::clone(&shared);
    let remembered = remembered.unwrap_or_else(|| svapna_dream::Records {
        unread: true,
        ..svapna_dream::Records::default()
    });
    tokio::task::spawn_blocking(move || {
        check_shared.pending.check(&check_shared.store, remembered);
    });
    dreams::start(&shared);
    pictures::finish_deletes(&shared);
    // V2.6 MCP1 R6: a change cut off by a crash is finished or dropped, and keys left over are deleted.
    let servers = Arc::clone(&shared.tool_servers);
    tokio::task::spawn_blocking(move || servers.start());
    // P2.3 B3: the shell is found once when the daemon starts.
    let shell_shared = Arc::clone(&shared);
    tokio::task::spawn_blocking(move || {
        let _ = conn::shell_of(&shell_shared);
    });
    // P2.2 X3: clone folders left by an earlier delete, swept in the background.
    let sweep_shared = Arc::clone(&shared);
    tokio::task::spawn_blocking(move || {
        svapna_agent::workspace::sweep_pending_deletes(
            &workspaces::env(&sweep_shared),
            &sweep_shared.store,
        );
    });
    // P1.6 I4: every recorded model call kicks the usage push.
    let kick = Arc::new(tokio::sync::Notify::new());
    let listener_kick = Arc::clone(&kick);
    shared
        .store
        .set_usage_listener(Arc::new(move || listener_kick.notify_one()));
    tokio::spawn(usage::push_loop(
        Arc::clone(&shared.store),
        Arc::clone(&shared.services.clock),
        Arc::clone(&shared.chats),
        kick,
        shared.shutdown.subscribe(),
    ));
    tokio::spawn(chats::start_resumes(Arc::clone(&shared), resumes));
    // M4 HK2: memory is packed when nothing else is going on.
    tokio::spawn(memory::tidy_loop(
        Arc::clone(&shared),
        shared.shutdown.subscribe(),
    ));
    tokio::spawn(memory::check_again_loop(
        Arc::clone(&shared),
        shared.shutdown.subscribe(),
    ));
    let mut connections = accept_until_stop(&mut listener, &shared, &mut stopping).await;

    shared.dreams.stop();
    // O6 S1: the pipe is held until every review step ends; the process would wait for them anyway.
    let ((), left) = tokio::join!(shared.chats.wait_reviews_done(), shared.dreams.ended());
    // L3, K5: once the pipe name is gone another daemon may start, so the token goes first or this would delete that daemon's.
    token::remove(home);
    let Some(left) = left else {
        // V2.5 D6 P5: the pipe goes with the process, so no other daemon opens memory before the dream is gone.
        tracing::warn!("a dream didn't end in time, so the daemon ends as in a crash");
        shared.dreams.exit();
        return ExitCode::SUCCESS;
    };
    let close_wait = CLOSE_WAIT.min(left);
    drop(listener);
    shared.pending.close();
    let _ = tokio::join!(
        tokio::time::timeout(close_wait, async {
            while connections.join_next().await.is_some() {}
        }),
        // V2.6 MCP2 part 8: what is left after this ends with the daemon's jobs.
        tokio::time::timeout(close_wait, shared.tool_connections.end_all()),
        shared.memory.close(close_wait),
        shared.dreams.close_copy(close_wait),
    );
    connections.abort_all();
    tracing::info!("daemon stopped");
    ExitCode::SUCCESS
}
