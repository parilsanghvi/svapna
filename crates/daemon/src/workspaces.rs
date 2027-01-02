//! Chat workspaces in the daemon: clones made in the background, the state each run start waits for, and `chat.workspace` to every connection (P2.2 W1, W7, N2, S1, S2, Y9).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use svapna_agent::gate::ReviewServices;
use svapna_agent::shell::redaction_values;
use svapna_agent::workspace::{
    self, InstallServices, MAX_ATTEMPTS, PrepareRequest, Prepared, ReadConfig, WorkspaceEnv,
};
use svapna_agent::{
    CancelToken, HeldKeysSource, InitFuture, InitGit, RunServices, RunWorkspace, Writable,
};
use svapna_mcp::ToolServerBook;
use svapna_protocol::{
    BranchAt, ChatKind, ChatWorkspaceParams, WorkspaceKind, WorkspaceState, method,
};
use svapna_store::{ChatId, ChatMeta, ProjectId, Store, WorkspaceRecord};
use tokio::sync::watch;

use crate::chats::notification_line;
use crate::checks::ChatChecks;
use crate::conn::Shared;

/// A preparation in flight.
#[derive(Debug)]
struct Running {
    cancel: Arc<CancelToken>,
    done: watch::Receiver<bool>,
    /// The clone's path once the `preparing` record names it.
    path: Option<String>,
    /// Stops only the install (O2 R1).
    install_stop: Arc<CancelToken>,
    /// What `chat.workspace` says while the install runs (O2 P1).
    installing: Option<ChatWorkspaceParams>,
}

/// The chats whose clone is being made.
#[derive(Debug, Default)]
pub struct WorkspaceHub {
    running: Mutex<HashMap<ChatId, Running>>,
}

/// The latest-only key of a chat's `chat.workspace` (S2).
pub fn workspace_key(chat: &ChatId) -> String {
    format!("{}:{}", method::CHAT_WORKSPACE, chat.as_str())
}

/// The workspace operations' inputs for this daemon.
pub fn env(shared: &Shared) -> WorkspaceEnv {
    WorkspaceEnv {
        git: shared.resolver.git_path().map(PathBuf::from),
        home: shared.home.clone(),
        clones_root: shared.services.clones_root.clone(),
        global_excludes: shared.services.global_excludes.clone(),
    }
}

/// What a review reads (O6 L4). Blocking: the shell may be found first.
pub fn review_services(shared: &Shared) -> ReviewServices {
    ReviewServices {
        env: env(shared),
        project_configs: Arc::clone(&shared.project_configs),
        engine: svapna_policy::Engine::new(),
        shell: crate::conn::shell_of(shared),
        profile: svapna_winsys::folders::profile_dir().unwrap_or_default(),
    }
}

/// Where a chat's folder was when last read, and whether its changes are being taken in (catch-up A2, A6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// The branch the chat belongs to.
    pub chat: Option<BranchAt>,
    /// The branch its folder was on.
    pub folder: Option<BranchAt>,
    /// The look has taken more than a second and still runs.
    pub catching_up: bool,
}

/// `chat.workspace`'s params for a record (S2).
pub fn params_of(chat: &ChatId, record: &WorkspaceRecord, places: Places) -> ChatWorkspaceParams {
    let clone = record.kind == WorkspaceKind::Clone && record.path.is_some();
    let ready = clone && record.state == WorkspaceState::Ready;
    let first = || BranchAt {
        branch: record.source_branch.clone(),
        head_commit: record.base_commit.clone(),
    };
    ChatWorkspaceParams {
        chat_id: chat.as_str().to_owned(),
        state: record.state,
        kind: record.kind,
        path: record.path.clone(),
        branch: clone.then(|| workspace::branch_name(chat)),
        start_folder: record.start_folder.clone(),
        source_branch: record.source_branch.clone(),
        base_commit: record.base_commit.clone(),
        report: record.report.clone(),
        reason: record.reason,
        message: record.message.clone(),
        stage: record.stage,
        install_commit: record.install_commit.clone(),
        install: record.install.clone(),
        chat_branch: ready.then(|| places.chat.unwrap_or_else(first)),
        folder_branch: places.folder.filter(|_| ready),
        catching_up: ready && places.catching_up,
    }
}

fn preparing_params(chat: &ChatId, path: Option<String>) -> ChatWorkspaceParams {
    ChatWorkspaceParams {
        chat_id: chat.as_str().to_owned(),
        state: WorkspaceState::Preparing,
        kind: WorkspaceKind::Clone,
        branch: path.as_ref().map(|_| workspace::branch_name(chat)),
        path,
        start_folder: None,
        source_branch: None,
        base_commit: None,
        report: None,
        reason: None,
        message: None,
        stage: None,
        install_commit: None,
        install: None,
        chat_branch: None,
        folder_branch: None,
        catching_up: false,
    }
}

/// The `chat.workspace` line for these params (S2).
pub fn line(params: &ChatWorkspaceParams) -> String {
    notification_line(method::CHAT_WORKSPACE, serde_json::to_value(params).ok())
}

/// Sends `chat.workspace` to every connection (S2).
fn broadcast(shared: &Shared, params: &ChatWorkspaceParams) {
    let Ok(chat) = ChatId::parse(&params.chat_id) else {
        return;
    };
    shared
        .chats
        .broadcast(&workspace_key(&chat), method::CHAT_WORKSPACE, &line(params));
    shared.chats.workspace_moved(&chat);
}

impl WorkspaceHub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ChatId, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn preparing(&self, chat: &ChatId) -> Option<watch::Receiver<bool>> {
        self.lock().get(chat).map(|r| r.done.clone())
    }

    fn preparing_params(&self, chat: &ChatId) -> Option<ChatWorkspaceParams> {
        self.lock().get(chat).map(|r| {
            r.installing
                .clone()
                .unwrap_or_else(|| preparing_params(chat, r.path.clone()))
        })
    }

    fn set_record(&self, chat: &ChatId, params: &ChatWorkspaceParams) {
        if let Some(running) = self.lock().get_mut(chat) {
            running.path.clone_from(&params.path);
            running.installing = params.stage.is_some().then(|| params.clone());
        }
    }

    /// Stops the chat's install, its clone kept; false when none is running (O2 R1).
    pub fn stop_install(&self, chat: &ChatId) -> bool {
        let running = self.lock();
        let Some(running) = running.get(chat).filter(|r| r.installing.is_some()) else {
            return false;
        };
        running.install_stop.cancel();
        true
    }

    /// Cancels a preparation in flight and waits for it to end, its partial folder gone (X1).
    pub async fn cancel_and_wait(&self, chat: &ChatId) {
        let found = self
            .lock()
            .get(chat)
            .map(|r| (Arc::clone(&r.cancel), r.done.clone()));
        if let Some((cancel, mut done)) = found {
            cancel.cancel();
            let _ = done.wait_for(|d| *d).await;
        }
    }

    /// Whether the chat's clone is being made.
    pub fn is_preparing(&self, chat: &ChatId) -> bool {
        self.lock().contains_key(chat)
    }
}

/// Starts making the chat's workspace in the background, unless already started; `chat.create` and run starts call it (W1, N2, W7).
pub fn start(shared: &Arc<Shared>, chat: &ChatId, folder: &str, attempts: u32) {
    let hub = Arc::clone(&shared.workspaces);
    let cancel = Arc::new(CancelToken::new());
    let install_stop = Arc::new(CancelToken::new());
    let (done_tx, done_rx) = watch::channel(false);
    {
        let mut running = hub.lock();
        if running.contains_key(chat) {
            return;
        }
        running.insert(
            chat.clone(),
            Running {
                cancel: Arc::clone(&cancel),
                done: done_rx,
                path: None,
                install_stop: Arc::clone(&install_stop),
                installing: None,
            },
        );
    }
    broadcast(shared, &preparing_params(chat, None));
    let shared = Arc::clone(shared);
    let chat = chat.clone();
    let folder = PathBuf::from(folder);
    tokio::spawn(async move {
        let env = env(&shared);
        let store = Arc::clone(&shared.store);
        let task_shared = Arc::clone(&shared);
        let task_chat = chat.clone();
        let task_cancel = Arc::clone(&cancel);
        let outcome = tokio::task::spawn_blocking(move || {
            let mut on_path = |record: &WorkspaceRecord| {
                let params = params_of(&task_chat, record, Places::default());
                task_shared.workspaces.set_record(&task_chat, &params);
                broadcast(&task_shared, &params);
            };
            let project = store
                .chat_meta(&task_chat)
                .ok()
                .filter(takes_config)
                .map(|m| m.project_id);
            let read_config = project.map(|project| {
                let configs = Arc::clone(&task_shared.project_configs);
                move || configs.view(&project)
            });
            let shell = || crate::conn::shell_of(&task_shared);
            let held_keys = held_keys(&task_shared);
            let mode = || task_shared.chats.mode(&task_chat);
            let shutdown = task_shared.shutdown.subscribe();
            let quitting = || *shutdown.borrow();
            let install = InstallServices {
                shell: &shell,
                held_keys: &*held_keys,
                agent_job: &task_shared.agent_job,
                mode: &mode,
                stop: &install_stop,
                quitting: &quitting,
            };
            let request = PrepareRequest {
                folder: &folder,
                attempts,
                cancel: &task_cancel,
                config: read_config.as_ref().map(|read| read as ReadConfig<'_>),
                install: Some(install),
            };
            workspace::prepare_clone(&env, &store, &task_chat, &request, &mut on_path)
        })
        .await;
        shared.workspaces.lock().remove(&chat);
        let _ = done_tx.send(true);
        match outcome {
            Ok(Prepared::Done(record)) => {
                tracing::info!(chat = %chat, state = ?record.state, "the chat's workspace is prepared");
                broadcast(&shared, &params_of(&chat, &record, Places::default()));
                // P2.3 B3: the shell is found again when a workspace becomes ready.
                if record.state == WorkspaceState::Ready
                    && shared.services.shell.is_none()
                    && let Ok(shell) =
                        tokio::task::spawn_blocking(svapna_agent::shell::Shell::detect).await
                {
                    *shared.shell.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some(Arc::new(shell));
                    let refresh_shared = Arc::clone(&shared);
                    let _ = tokio::task::spawn_blocking(move || {
                        crate::auto::refresh_shown(&refresh_shared);
                    })
                    .await;
                }
            }
            Ok(Prepared::Cancelled) => {
                tracing::info!(chat = %chat, "the chat's clone was cancelled");
            }
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "preparing the chat's workspace panicked");
            }
        }
    });
}

/// At a run start: makes a clone for a chat that has none yet, re-checks a read-only reason, retries a first failure, and waits while the clone is made; a Stop ends the wait (W1, W7, N2).
pub async fn ensure_for_run(
    shared: &Arc<Shared>,
    chat: &ChatId,
    folder: &str,
    cancel: &CancelToken,
) {
    if !shared.workspaces.is_preparing(chat) {
        let store = Arc::clone(&shared.store);
        let target = chat.clone();
        let record = tokio::task::spawn_blocking(move || store.read_workspace(&target))
            .await
            .ok()
            .and_then(Result::ok);
        let attempts = match record {
            None => None,
            Some(None) => Some(0),
            Some(Some(r)) => match r.state {
                WorkspaceState::ReadOnly => Some(r.attempts),
                WorkspaceState::Failed if r.attempts < MAX_ATTEMPTS => Some(r.attempts),
                _ => None,
            },
        };
        if let Some(attempts) = attempts {
            start(shared, chat, folder, attempts);
        }
    }
    wait_prepared(shared, chat, cancel).await;
}

/// Waits while the chat's clone is made; a Stop ends the wait.
pub async fn wait_prepared(shared: &Shared, chat: &ChatId, cancel: &CancelToken) {
    let Some(mut done) = shared.workspaces.preparing(chat) else {
        return;
    };
    tokio::select! {
        _ = done.wait_for(|d| *d) => {}
        () = cancel.cancelled() => {}
    }
}

/// Whether the chat's clone takes anything from the project config; an onboarding chat's runs no install and copies no listed ignored file (O7 G6).
fn takes_config(meta: &ChatMeta) -> bool {
    meta.kind != ChatKind::Onboarding
}

/// The chat's current `chat.workspace` line, for a new subscriber (S2); `None` for a chat with no workspace yet. Blocking.
pub fn current_line(
    hub: &WorkspaceHub,
    store: &Store,
    chat: &ChatId,
    mut places: Places,
) -> Option<String> {
    if let Some(params) = hub.preparing_params(chat) {
        return Some(line(&params));
    }
    let record = store.read_workspace(chat).ok()??;
    places.chat = workspace::chat_branch(store, chat).ok().flatten();
    Some(line(&params_of(chat, &record, places)))
}

/// The chat's workspace state for `chat.list` and `chat.get` (PR1). Blocking.
pub fn state_of(hub: &WorkspaceHub, store: &Store, chat: &ChatId) -> Option<WorkspaceState> {
    if hub.is_preparing(chat) {
        return Some(WorkspaceState::Preparing);
    }
    store.read_workspace(chat).ok().flatten().map(|r| r.state)
}

/// The copy a call gets in a chat whose workspace could not be read.
const NO_WORKSPACE: &str =
    "svapna couldn't prepare this chat's workspace, so it can read the folder but not change it.";

/// A read-only workspace on the picked folder with no reason.
pub fn read_only_workspace(project: &ProjectId, folder: &Path) -> RunWorkspace {
    RunWorkspace {
        project_id: project.clone(),
        folder: folder.to_path_buf(),
        root: folder.to_path_buf(),
        start: String::new(),
        writable: Writable::No {
            reason: None,
            message: NO_WORKSPACE.to_owned(),
        },
    }
}

/// The run's workspace from the chat's record (P2.2 T2, T3, N1, W7, G4; P2.4 T5, N1). Blocking.
pub fn run_workspace(
    store: &Store,
    chat: &ChatId,
    project: &ProjectId,
    folder: &Path,
) -> RunWorkspace {
    let mut ws = read_only_workspace(project, folder);
    let Ok(Some(record)) = store.read_workspace(chat) else {
        return ws;
    };
    match (record.state, record.kind, &record.path) {
        (WorkspaceState::Ready, WorkspaceKind::Clone, Some(path)) => {
            ws.root = PathBuf::from(path);
            ws.start = record.start_folder.clone().unwrap_or_default();
            ws.writable = Writable::Yes;
        }
        (WorkspaceState::ReadOnly, _, _) => {
            ws.writable = Writable::No {
                reason: record.reason,
                message: record.reason.map_or_else(
                    || {
                        record
                            .message
                            .clone()
                            .unwrap_or_else(|| NO_WORKSPACE.to_owned())
                    },
                    |r| workspace::read_only_message(r).to_owned(),
                ),
            };
        }
        _ => {
            ws.writable = Writable::No {
                reason: None,
                message: record
                    .message
                    .clone()
                    .unwrap_or_else(|| NO_WORKSPACE.to_owned()),
            };
        }
    }
    ws
}

/// The keys svapna holds or held in this run, the stored ones read from the keychain at each call (P2.3 E2, Claude C1 N5, C3 K4).
pub fn held_keys(shared: &Shared) -> HeldKeysSource {
    let own = provider_keys(&shared.services.provider);
    let trial = shared.dreams.trial_key();
    Arc::new(move || {
        let mut held = own()?;
        held.extend(trial.clone());
        Some(held)
    })
}

/// As [`held_keys`], for a caller without the daemon's shared state.
pub fn provider_keys(providers: &svapna_provider::Providers) -> HeldKeysSource {
    let providers = providers.clone();
    Arc::new(move || {
        for provider in svapna_provider::ProviderId::ALL {
            providers.key(provider).ok()?;
        }
        Some(providers.secrets().keys())
    })
}

/// What memory and dreams may hold none of, each value with its name: a command's own list, and the secrets of the tool servers of every project.
pub fn memory_secrets(shared: &Shared) -> Option<Vec<(String, String)>> {
    with_servers(&held_keys(shared), &shared.tool_servers)
}

/// A command's own list with these keys, and the tool servers' secrets; none while one of either can't be read.
pub fn with_servers(
    keys: &HeldKeysSource,
    servers: &ToolServerBook,
) -> Option<Vec<(String, String)>> {
    let mut all = redaction_values(&keys()?);
    for (name, secret) in servers.secrets()? {
        if !all.iter().any(|(_, value)| value == secret.expose()) {
            all.push((name, secret.expose().to_owned()));
        }
    }
    Some(all)
}

/// The tools' services for one run (P2.4 L1, T4). Blocking: the shell may be found now.
pub fn run_services(shared: &Arc<Shared>, chat: &ChatId) -> Arc<RunServices> {
    let checks = Arc::new(ChatChecks::new(shared, chat));
    Arc::new(RunServices {
        rules: Arc::clone(&shared.rules),
        project_configs: Arc::clone(&shared.project_configs),
        engine: svapna_policy::Engine::new(),
        shell: crate::conn::shell_of(shared),
        agent_job: Arc::clone(&shared.agent_job),
        held_keys: held_keys(shared),
        shell_timeout: shared.config.shell_timeout_seconds(),
        shell_max_timeout: shared.config.shell_max_timeout_seconds(),
        profile: svapna_winsys::folders::profile_dir().unwrap_or_default(),
        init_git: Arc::new(DaemonInit {
            shared: Arc::clone(shared),
        }),
        workspace_env: env(shared),
        auto: auto_services(shared, Arc::clone(&checks)),
        completion: checks,
        gate: shared.services.gate.clone(),
        outside: Some(svapna_agent::OutsideTools {
            book: Arc::clone(&shared.tool_servers),
            connections: Arc::clone(&shared.tool_connections),
        }),
    })
}

/// The judge and the flow's seams every run uses (A3 F, J, U1).
fn auto_services(
    shared: &Arc<Shared>,
    checks: Arc<ChatChecks>,
) -> svapna_agent::auto::AutoServices {
    svapna_agent::auto::AutoServices {
        judge: shared.auto.judge.clone().unwrap_or(checks),
        seams: shared.auto.seams.clone(),
    }
}

/// The init offer's yes in this daemon (P2.4 N2, P2.2 N3).
struct DaemonInit {
    shared: Arc<Shared>,
}

impl InitGit for DaemonInit {
    fn init_git(&self, chat: ChatId, folder: PathBuf, task_id: String) -> InitFuture {
        let shared = Arc::clone(&self.shared);
        Box::pin(async move {
            let env = env(&shared);
            let init_folder = folder.clone();
            let initialised =
                tokio::task::spawn_blocking(move || workspace::init_repo(&env, &init_folder))
                    .await
                    .map_err(|_| "git init failed unexpectedly".to_owned())?;
            if let Err(e) = initialised {
                return Err(format!("git init failed, so this chat can only read: {e}"));
            }
            start(&shared, &chat, &folder.to_string_lossy(), 0);
            if let Some(mut done) = shared.workspaces.preparing(&chat) {
                let _ = done.wait_for(|d| *d).await;
            }
            let store = Arc::clone(&shared.store);
            let target = chat.clone();
            let read = tokio::task::spawn_blocking(move || {
                let project = store.chat_meta(&target).map(|m| m.project_id)?;
                let ws = run_workspace(&store, &target, &project, &folder);
                // P2.5 O2: the task's start commit is recorded before its call runs in the new clone.
                if ws.writable == Writable::Yes {
                    svapna_agent::task::ensure_start_commit(&store, &target, &task_id)?;
                }
                Ok::<_, svapna_store::StoreError>(ws)
            })
            .await
            .map_err(|_| "the new clone could not be read".to_owned())?
            .map_err(|e| format!("the new clone could not be read: {e}"))?;
            match &read.writable {
                Writable::Yes => Ok(read),
                Writable::No { message, .. } => Err(format!(
                    "git was initialised, but svapna couldn't make this chat's copy, so it can only read: {message}"
                )),
            }
        })
    }
}
