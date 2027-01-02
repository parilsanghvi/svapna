//! One client connection: framing, the handshake and every method; its outbox drains between messages, so an answer precedes events queued meanwhile (G3, P1).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_ipc::framing::{FrameError, LineReader, write_message};
use svapna_protocol::{
    BranchChangedData, BuildVersion, ChatCreateParams, ChatCreateResult, ConfigWarningParams,
    DaemonAge, ErrorCode, ErrorObject, FolderGitState, HelloParams, HelloResult, InvalidParamsData,
    InvalidParamsReason, JsonRpcVersion, Notification, OnboardingStartParams,
    OnboardingStartResult, PROTOCOL_VERSION, ProjectAnswerParams, ProjectAnswerResult,
    ProjectAskParams, ProjectCandidate, ProjectResolveParams, ProjectResolveResult,
    ProjectWarningParams, ProjectWarningReason, ProviderHasKeyParams, ProviderHasKeyResult,
    ProviderRemoveKeyParams, ProviderRemoveKeyResult, ProviderSetKeyParams, ProviderSetKeyResult,
    RequestId, Response, Secret, ShutdownParams, ShutdownReason, ShutdownResult, StoreDamagedData,
    StoreDamagedReason, daemon_age, method,
};
use svapna_provider::keychain::{WrongKey, check_key, validate_key};
use svapna_store::{
    AnswerError, Ask, ChatId, Config, GitStatus, Planned, ProjectResolver, Resolution,
    ResolveError, Store, StoreError,
};
use tokio::io::AsyncWriteExt;
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::watch;
use tokio::task::{JoinError, JoinSet};

use crate::auto::NewChatKind;
use crate::chats::{self, Accepted, ChatError, ChatHub, Deleting, Sent, TaskAction, Turn};
use crate::outbox::Outbox;
use tokio::time::{Instant, sleep_until, timeout, timeout_at};

/// A connection must complete the handshake within this time (H6).
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// A connection that got -32003 closes this long after it (K8, K34).
const MISMATCH_GRACE: Duration = Duration::from_secs(5);

/// Per-connection drain time at stop; with `chats::QUIT_STOP_WAIT` and the close wait, exit stays within P1.1 L3's 5 seconds.
const SHUTDOWN_DRAIN: Duration = Duration::from_secs(1);

/// What every connection shares.
pub struct Shared {
    /// The token clients must present (H2).
    pub token: Secret,
    /// This daemon's build (H5).
    pub version: BuildVersion,
    /// Set to true to stop the daemon (L3).
    pub shutdown: watch::Sender<bool>,
    /// svapna home, for naming damaged store files (S37).
    pub home: PathBuf,
    /// Config warnings, sent after every handshake while present (C3, S14).
    pub config_warning: Option<ConfigWarningParams>,
    /// Project identity, with its pending asks (P1 to P3).
    pub resolver: Arc<ProjectResolver>,
    /// The provider services (P1.3).
    pub services: crate::Services,
    /// The store (P1.2), for chats.
    pub store: Arc<Store>,
    /// The loaded config (P1.2 C1).
    pub config: Config,
    /// Chat subscriptions and running loops (P1.4, P1.5).
    pub chats: Arc<ChatHub>,
    /// Clones being made (P2.2 W1).
    pub workspaces: Arc<crate::workspaces::WorkspaceHub>,
    /// Every connection's outbox, for the test-only high-water mark (P1.5 W12).
    pub outboxes: std::sync::Mutex<std::collections::HashMap<u64, std::sync::Weak<Outbox>>>,
    /// Bumped by the test-only `TestDaemon::drop_all_connections` (P1.6 C26); every open connection closes.
    pub drop_all: watch::Sender<u64>,
    /// The daemon's agent job (P2.3 J2), the caller check's test (P2.4 C1).
    pub agent_job: Arc<svapna_agent::shell::AgentJob>,
    /// Every project's rules (P2.4 R).
    pub rules: Arc<svapna_agent::RulesBook>,
    /// Every project's config (O1 I).
    pub project_configs: Arc<svapna_agent::ProjectConfigBook>,
    /// The outside tool servers and their keys (V2.6 MCP1).
    pub tool_servers: Arc<svapna_mcp::ToolServerBook>,
    /// The connections to them (V2.6 MCP2).
    pub tool_connections: Arc<svapna_mcp::ToolConnections>,
    /// The shell commands run in, found once at start and again when a workspace becomes ready (P2.3 B3).
    pub shell: std::sync::Mutex<Option<Arc<svapna_agent::shell::Shell>>>,
    /// Auto's notices, degraded causes and judge (A3).
    pub auto: Arc<crate::auto::AutoHub>,
    /// The active onboarding chat of each project (O7 G5).
    pub onboarding: crate::onboarding::OnboardingHub,
    /// The kept lists of files, and the test hook of find and search (b2).
    pub finding: crate::finding::FindingHub,
    /// Project memory (M4 UP2).
    pub memory: crate::memory::MemoryHub,
    /// The waiting list and the preferences boxes (V2.5 D9).
    pub pending: crate::pending::PendingHub,
    /// When dreams run (V2.5 D6).
    pub dreams: crate::dreams::Dreams,
    /// Which model does what (Claude C3 J1).
    pub models: Arc<crate::models::ModelBook>,
}

/// The shell commands run in, found now if it was not yet (P2.3 B3). Blocking.
pub fn shell_of(shared: &Shared) -> Arc<svapna_agent::shell::Shell> {
    #[cfg(feature = "test-support")]
    crate::test_support::before_shell_search(&shared.home);
    let (shell, found) = {
        let mut slot = shared
            .shell
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(shell) = slot.as_ref() {
            (Arc::clone(shell), false)
        } else {
            let shell = Arc::new(svapna_agent::shell::Shell::detect());
            #[cfg(feature = "test-support")]
            let shell = crate::test_support::shell_found(&shared.home, shell);
            *slot = Some(Arc::clone(&shell));
            (shell, true)
        }
    };
    if found {
        crate::auto::refresh_shown(shared);
    }
    shell
}

/// Whether a connection's client may talk to the daemon: a live process outside the agent job (P2.4 C1); anything unknown refuses.
fn caller_allowed(shared: &Shared, pid: Option<u32>) -> bool {
    let Some(pid) = pid else {
        return false;
    };
    match shared.agent_job.contains_live(pid) {
        Ok(inside) => !inside,
        Err(e) => {
            tracing::info!(pid, error = %e, "the caller could not be checked; it is refused");
            false
        }
    }
}

impl Shared {
    /// Memory's reader for a task, which isn't shown what goes with a deleted chat; none once the daemon is stopping (V2.5 D10a CD2).
    pub fn lend_memory(&self) -> Option<svapna_agent::memory::LentReader> {
        let mut lent = self.memory.lend()?;
        lent.hidden = self.pending.hidden_memories();
        Some(lent)
    }

    /// The handshake answer, also the -32003 data (H4, H5, K13).
    fn info(&self) -> HelloResult {
        HelloResult {
            protocol_version: PROTOCOL_VERSION,
            daemon_version: self.version.clone(),
            running_tasks: self.chats.running_tasks(),
        }
    }
}

/// Serves one connection until it closes, then logs why.
pub async fn serve(shared: Arc<Shared>, pipe: NamedPipeServer, conn: u64, pid: Option<u32>) {
    let mut shutdown = shared.shutdown.subscribe();
    let mut drop_all = shared.drop_all.subscribe();
    let (read, mut write) = tokio::io::split(pipe);
    // P2.4 C1: before anything is read, a caller inside the agent job gets -32004 and the pipe closes.
    if !caller_allowed(&shared, pid) {
        let response = Response::error(None, ErrorObject::new(ErrorCode::CallerRefused));
        let _ = write_message(&mut write, &response).await;
        let _ = write.flush().await;
        tracing::info!(conn, pid, "caller refused");
        drop(read);
        return;
    }
    let outbox = Arc::new(Outbox::new());
    shared
        .outboxes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(conn, Arc::downgrade(&outbox));
    let mut connection = Connection {
        shared: Arc::clone(&shared),
        conn,
        pid,
        reader: LineReader::new(read),
        writer: write,
        outbox: Arc::clone(&outbox),
        state: State::AwaitHello,
        deadline: Some(Instant::now() + HANDSHAKE_TIMEOUT),
        write_failed: false,
        close_by: None,
        memory_calls: crate::memory::MemoryCalls::default(),
        opening: JoinSet::new(),
        waiting: JoinSet::new(),
        held: VecDeque::new(),
        readings: crate::finding::Readings::default(),
        changes: crate::changes::Line::default(),
    };
    let reason = if *shutdown.borrow_and_update() {
        "daemon shutting down"
    } else {
        connection.run(&mut shutdown, &mut drop_all).await
    };
    // A dropped connection's subscriptions end with it (P4).
    outbox.close();
    shared.chats.drop_connection(conn);
    shared.dreams.window(conn, false);
    shared
        .outboxes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&conn);
    tracing::info!(conn, pid, reason, "connection closed");
    let mut opening = std::mem::take(&mut connection.opening);
    drop(connection);
    // M3 PN4: a message still waiting for memory is kept, and only its answer has nowhere to go.
    while let Some(waited) = opening.join_next().await {
        let Ok((_, _, turn)) = waited else { continue };
        if let Ok(accepted) = turn.store(&shared).await {
            accepted.launch(&shared);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing but `daemon.hello` yet (H1, N1).
    AwaitHello,
    /// Got -32003: only control calls work (H4, R3-1).
    Mismatch,
    /// Handshake done.
    Ready,
}

/// What to do after a message.
enum Flow {
    Continue,
    Close(&'static str),
    Shutdown,
}

/// One incoming message, classified.
enum Message {
    Batch,
    /// Not a valid request or notification; the id if one could be read.
    Invalid(Option<RequestId>),
    Notification(String),
    Request {
        id: RequestId,
        method: String,
        params: Option<Value>,
    },
}

struct Connection {
    shared: Arc<Shared>,
    conn: u64,
    pid: Option<u32>,
    reader: LineReader<ReadHalf<NamedPipeServer>>,
    writer: WriteHalf<NamedPipeServer>,
    /// Where chat events for this connection are queued (P1.4 M4, P1.5 P5).
    outbox: Arc<Outbox>,
    state: State,
    deadline: Option<Instant>,
    write_failed: bool,
    /// When this connection, having asked for shutdown, must close.
    close_by: Option<Instant>,
    /// The memory methods running for this connection (M4 SV3).
    memory_calls: crate::memory::MemoryCalls,
    /// The sends whose new task waits for memory (M3 PN4).
    opening: JoinSet<Opening>,
    /// The waiting list's methods running for this connection, which may wait for a dream (V2.5 D9), and its deletes of chats.
    waiting: JoinSet<Waiting>,
    /// The requests about a chat that is being deleted, in order.
    held: VecDeque<Held>,
    /// This window's `chat.find` and `chat.search` that go on (b2 FC7, SE4).
    readings: crate::finding::Readings,
    changes: crate::changes::Line,
}

/// A request that waits until its chat's delete is over, and its mark that somebody wants the chat.
struct Held {
    chat: ChatId,
    message: Message,
    wanted: Option<chats::Wanted>,
}

/// The requests about a chat that don't show that somebody wants it, beside those of its notices.
const LEAVES_IT: [&str; 4] = [
    method::CHAT_DELETE,
    method::CHAT_DELETE_PREVIEW,
    method::CHAT_UNSUBSCRIBE,
    method::CHAT_CANCEL,
];

/// Waits until the delete that one of these requests waits for is over.
async fn one_is_free(hub: &ChatHub, held: &VecDeque<Held>) {
    hub.wait_until(|| held.iter().any(|one| !hub.is_going(&one.chat)))
        .await;
}

/// A method that ran beside the connection's loop: its request's id, its name and what came of it.
type Waiting = (RequestId, &'static str, Result<Value, ChatError>);

/// A send that waited: its request's id, its method and its turn.
type Opening = (RequestId, &'static str, Box<Turn>);

impl Connection {
    async fn run(
        &mut self,
        shutdown: &mut watch::Receiver<bool>,
        drop_all: &mut watch::Receiver<u64>,
    ) -> &'static str {
        loop {
            let deadline = self.deadline;
            let next = tokio::select! {
                () = self.outbox.ready() => {
                    self.drain_outbox().await;
                    if self.write_failed {
                        return "pipe error";
                    }
                    continue;
                }
                line = self.reader.next_line() => line,
                Some(waited) = self.opening.join_next() => {
                    self.opened(waited).await;
                    if self.write_failed {
                        return "pipe error";
                    }
                    continue;
                }
                Some(Ok((id, name, outcome))) = self.waiting.join_next() => {
                    self.drain_outbox().await;
                    self.reply_chat(id, name, outcome).await;
                    if self.write_failed {
                        return "pipe error";
                    }
                    continue;
                }
                () = one_is_free(&self.shared.chats, &self.held), if !self.held.is_empty() => {
                    self.take_held().await;
                    if self.write_failed {
                        return "pipe error";
                    }
                    continue;
                }
                () = wait_until(deadline) => {
                    return if self.state == State::Mismatch { "protocol mismatch timeout" } else { "handshake timeout" };
                }
                _ = drop_all.changed() => return "dropped by a test",
                _ = shutdown.changed() => {
                    // W17: queued Stop events go out first, within the drain budget.
                    let _ = timeout(SHUTDOWN_DRAIN, self.drain_outbox()).await;
                    return "daemon shutting down";
                }
            };
            let line = match next {
                Ok(Some(line)) => line,
                Ok(None) => return "closed by client",
                Err(FrameError::Io(_)) => return "pipe error",
                Err(FrameError::TooLong | FrameError::InvalidUtf8) => {
                    // W2, K12: -32700 with a null id, then close.
                    self.log(Direction::In, None, None);
                    self.reply_error(None, None, ErrorCode::ParseError).await;
                    return "invalid frame";
                }
            };
            let flow = self.handle(&line).await;
            if self.write_failed {
                return "pipe error";
            }
            match flow {
                Flow::Continue => {}
                Flow::Close(reason) => return reason,
                Flow::Shutdown => {
                    let _ = self.shared.shutdown.send_replace(true);
                    let close_by = self
                        .close_by
                        .unwrap_or_else(|| Instant::now() + SHUTDOWN_DRAIN);
                    let _ = timeout_at(close_by, self.drain_outbox()).await;
                    // Give the client a moment to read the answer and close.
                    let _ = timeout_at(close_by, async {
                        while let Ok(Some(_)) = self.reader.next_line().await {}
                    })
                    .await;
                    return "shutdown";
                }
            }
        }
    }

    async fn handle(&mut self, line: &str) -> Flow {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            self.log(Direction::In, None, None);
            self.reply_error(None, None, ErrorCode::ParseError).await;
            // K9: before the handshake it closes; K10: after, it stays.
            return if self.state == State::AwaitHello {
                Flow::Close("invalid JSON")
            } else {
                Flow::Continue
            };
        };
        let message = classify(value);
        match &message {
            Message::Request { id, method, .. } => self.log(Direction::In, Some(method), Some(id)),
            Message::Notification(method) => self.log(Direction::In, Some(method), None),
            Message::Invalid(id) => self.log(Direction::In, None, id.as_ref()),
            Message::Batch => self.log(Direction::In, None, None),
        }
        match self.state {
            State::AwaitHello => self.handle_first(message).await,
            State::Mismatch => self.handle_mismatch(message).await,
            State::Ready => self.handle_ready(message).await,
        }
    }

    /// The first message (H1, K9).
    async fn handle_first(&mut self, message: Message) -> Flow {
        match message {
            Message::Invalid(id) => {
                self.reply_error(id, None, ErrorCode::HandshakeRequired)
                    .await;
                Flow::Close("handshake required")
            }
            Message::Notification(m) if m == method::HELLO => {
                Flow::Close("hello sent as a notification")
            }
            Message::Batch | Message::Notification(_) => {
                self.reply_error(None, None, ErrorCode::HandshakeRequired)
                    .await;
                Flow::Close("handshake required")
            }
            Message::Request { id, method, params } => {
                if method == method::HELLO {
                    self.hello(id, params).await
                } else {
                    self.reply_error(Some(id), Some(&method), ErrorCode::HandshakeRequired)
                        .await;
                    Flow::Close("handshake required")
                }
            }
        }
    }

    /// A connection that got -32003 (H4, K8, K34, R3-1).
    async fn handle_mismatch(&mut self, message: Message) -> Flow {
        match message {
            Message::Batch => {
                self.reply_error(None, None, ErrorCode::InvalidRequest)
                    .await;
            }
            Message::Invalid(id) => self.reply_error(id, None, ErrorCode::InvalidRequest).await,
            Message::Notification(_) => {}
            Message::Request { id, method, params } => match method.as_str() {
                method::HELLO => return self.hello(id, params).await,
                method::SHUTDOWN => return self.shutdown(id, params).await,
                _ => {
                    let data = info_value(&self.shared);
                    self.reply(
                        Some(id),
                        Some(&method),
                        Err(ErrorObject::with_data(ErrorCode::ProtocolMismatch, data)),
                    )
                    .await;
                }
            },
        }
        Flow::Continue
    }

    /// After the handshake (W1, K8, K10, P1).
    async fn handle_ready(&mut self, message: Message) -> Flow {
        let Some(message) = self.hold(message) else {
            return Flow::Continue;
        };
        match message {
            Message::Batch => {
                self.reply_error(None, None, ErrorCode::InvalidRequest)
                    .await;
            }
            Message::Invalid(id) => self.reply_error(id, None, ErrorCode::InvalidRequest).await,
            Message::Notification(_) => {}
            Message::Request { id, method, params } => match method.as_str() {
                method::HELLO => {
                    self.reply_error(Some(id), Some(&method), ErrorCode::InvalidRequest)
                        .await;
                }
                method::SHUTDOWN => return self.shutdown(id, params).await,
                method::PROJECT_RESOLVE => self.project_resolve(id, params).await,
                method::PROJECT_ANSWER => self.project_answer(id, params).await,
                method::PROVIDER_SET_KEY => self.set_key(id, params).await,
                method::CHAT_CREATE => self.chat_create(id, params).await,
                method::ONBOARDING_START => self.onboarding_start(id, params).await,
                method::CHAT_SEND => self.chat_send(id, params).await,
                method::CHAT_LIST => {
                    let outcome = chats::list(&self.shared).await;
                    self.reply_chat(id, method::CHAT_LIST, outcome).await;
                }
                method::CHAT_GET => {
                    let outcome = chats::get(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_GET, outcome).await;
                }
                method::CHAT_CANCEL => {
                    let outcome = chats::cancel(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_CANCEL, outcome).await;
                }
                method::CHAT_SUBSCRIBE => self.chat_subscribe(id, params).await,
                method::CHAT_UNSUBSCRIBE => {
                    let outcome =
                        chats::unsubscribe(&self.shared, self.conn, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_UNSUBSCRIBE, outcome).await;
                }
                method::CHAT_RESUME => {
                    let outcome = chats::resume(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_RESUME, outcome).await;
                }
                method::CHAT_QUEUE => self.chat_queue(id, params).await,
                method::CHAT_UNQUEUE => {
                    let outcome = chats::unqueue(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_UNQUEUE, outcome).await;
                }
                method::CHAT_TOOL_RESULT => {
                    let outcome = chats::tool_result(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::CHAT_TOOL_RESULT, outcome).await;
                }
                method::PROVIDER_HAS_KEY => self.has_key(id, params).await,
                method::PROVIDER_REMOVE_KEY => self.remove_key(id, params).await,
                method::CHAT_DELETE => self.chat_delete(id, params).await,
                method::PERMISSION_ANSWER => {
                    let outcome = chats::permission_answer(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::PERMISSION_ANSWER, outcome)
                        .await;
                }
                method::CHAT_SET_MODE => self.set_mode(id, params).await,
                method::CHAT_SET_MODEL => self.set_model(id, params).await,
                method::CHAT_SET_THINKING_LEVEL => self.set_thinking_level(id, params).await,
                method::CHAT_RENAME => self.rename(id, params).await,
                method::RULES_REMOVE => {
                    let outcome = chats::rules_remove(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::RULES_REMOVE, outcome).await;
                }
                method::RULES_ACKNOWLEDGE => {
                    let outcome = chats::rules_acknowledge(&self.shared, params.as_ref()).await;
                    self.reply_chat(id, method::RULES_ACKNOWLEDGE, outcome)
                        .await;
                }
                method::TASK_MARK_DONE => {
                    self.task_method(id, params, TaskAction::MarkDone, method::TASK_MARK_DONE)
                        .await;
                }
                method::TASK_CLOSE => {
                    self.task_method(id, params, TaskAction::Close, method::TASK_CLOSE)
                        .await;
                }
                method::TASK_DISCARD => {
                    self.task_method(id, params, TaskAction::Discard, method::TASK_DISCARD)
                        .await;
                }
                method::TASK_BRING_BACK => {
                    let outcome = chats::task_bring_back(&self.shared, params.as_ref()).await;
                    self.drain_outbox().await;
                    self.reply_chat(id, method::TASK_BRING_BACK, outcome).await;
                }
                method::GATE_ANSWER => self.gate_answer(id, params).await,
                _ => self.auto_method(id, &method, params).await,
            },
        }
        Flow::Continue
    }

    async fn set_mode(&mut self, id: RequestId, params: Option<Value>) {
        let outcome = chats::set_mode(&self.shared, params.as_ref()).await;
        self.reply_chat(id, method::CHAT_SET_MODE, outcome).await;
    }

    async fn set_model(&mut self, id: RequestId, params: Option<Value>) {
        let outcome = chats::set_model(&self.shared, params.as_ref()).await;
        self.reply_chat(id, method::CHAT_SET_MODEL, outcome).await;
    }

    async fn set_thinking_level(&mut self, id: RequestId, params: Option<Value>) {
        let outcome = chats::set_thinking_level(&self.shared, params.as_ref()).await;
        self.reply_chat(id, method::CHAT_SET_THINKING_LEVEL, outcome)
            .await;
    }

    /// `autoNotice.acknowledge` and `permission.scriptText` (A3 M5, S8), `chat.moveBranch` (catch-up M1), `review.answer` and `review.diff` (O6 P3, P4), `plan.accept` (b7 PL5), then the project's methods.
    async fn auto_method(&mut self, id: RequestId, method: &str, params: Option<Value>) {
        match method {
            method::PLAN_ACCEPT => self.plan_accept(id, params).await,
            method::AUTO_NOTICE_ACKNOWLEDGE => {
                let outcome = crate::auto::acknowledge(&self.shared, params.as_ref()).await;
                self.reply_chat(id, method::AUTO_NOTICE_ACKNOWLEDGE, outcome)
                    .await;
            }
            method::CHAT_MOVE_BRANCH => {
                let outcome = chats::move_branch(&self.shared, params.as_ref()).await;
                self.drain_outbox().await;
                self.reply_chat(id, method::CHAT_MOVE_BRANCH, outcome).await;
            }
            method::REVIEW_ANSWER => {
                let outcome = chats::review_answer(&self.shared, params.as_ref()).await;
                self.drain_outbox().await;
                self.reply_chat(id, method::REVIEW_ANSWER, outcome).await;
            }
            method::REVIEW_DIFF => {
                let outcome = chats::review_diff(&self.shared, params.as_ref()).await;
                self.reply_chat(id, method::REVIEW_DIFF, outcome).await;
            }
            method::PERMISSION_SCRIPT_TEXT => {
                let outcome = crate::auto::script_text(&self.shared, params.as_ref()).await;
                self.reply_chat(id, method::PERMISSION_SCRIPT_TEXT, outcome)
                    .await;
            }
            _ => self.project_method(id, method, params).await,
        }
    }

    /// `projectConfig.get`, `set` and `acknowledge` (O1 P1 to P3), `rules.list` and `rules.add` (O9 RW1, RW2), `dream.*` and `window.open` (V2.5 D6), `toolServers.*` (V2.6 MCP1), then the waiting list's (V2.5 D9), find, search and files (b2), a task's changes (b4) and `memory.*` (M4 SV2), all answered later; any other method is not found.
    async fn project_method(&mut self, id: RequestId, method: &str, params: Option<Value>) {
        let params = params.as_ref();
        let outcome = match method {
            method::PROJECT_CONFIG_GET => crate::project_config::get(&self.shared, params).await,
            method::PROJECT_CONFIG_SET => crate::project_config::set(&self.shared, params).await,
            method::PROJECT_CONFIG_ACKNOWLEDGE => {
                crate::project_config::acknowledge(&self.shared, params).await
            }
            method::RULES_LIST => crate::rules::list(&self.shared, params).await,
            method::RULES_ADD => crate::rules::add(&self.shared, params).await,
            method::MODELS_SET => crate::models::set(&self.shared, params).await,
            method::DREAM_STATUS => crate::dreams::status(&self.shared, params),
            method::WINDOW_OPEN => crate::dreams::window_open(&self.shared, self.conn, params),
            method::DREAM_NOW => {
                let run = crate::dreams::now(Arc::clone(&self.shared), params.cloned());
                self.waiting
                    .spawn(async move { (id, method::DREAM_NOW, run.await) });
                return;
            }
            // A service may take its whole time to answer, and Stop must work meanwhile.
            method::TOOL_SERVERS_REFRESH => {
                let run = crate::tool_servers::refresh(Arc::clone(&self.shared), params.cloned());
                self.waiting
                    .spawn(async move { (id, method::TOOL_SERVERS_REFRESH, run.await) });
                return;
            }
            _ if let Some(name) = crate::pending::method_of(method) => {
                let run = crate::pending::run(Arc::clone(&self.shared), name, params.cloned());
                self.waiting.spawn(async move { (id, name, run.await) });
                return;
            }
            _ if let Some((name, run)) = crate::finding::start(
                &self.shared,
                &mut self.readings,
                &self.outbox,
                method,
                params,
            ) =>
            {
                self.waiting.spawn(async move { (id, name, run.await) });
                return;
            }
            _ if let Some((name, run)) =
                crate::changes::start(&self.shared, &mut self.changes, method, params) =>
            {
                self.waiting.spawn(async move { (id, name, run.await) });
                return;
            }
            _ if crate::memory::start(
                &self.shared,
                &self.memory_calls,
                &self.outbox,
                &id,
                method,
                params,
            ) =>
            {
                return;
            }
            // A sign-in takes a while, and the same window must be able to cancel it meanwhile.
            method::TOOL_SERVERS_SIGN_IN | method::TOOL_SERVERS_CANCEL_SIGN_IN => {
                let (name, run) =
                    crate::tool_servers::sign_in(Arc::clone(&self.shared), method, params.cloned());
                self.waiting.spawn(async move { (id, name, run.await) });
                return;
            }
            _ => {
                if let Some(outcome) =
                    crate::tool_servers::answer(&self.shared, method, params).await
                {
                    outcome
                } else {
                    self.reply_error(Some(id), Some(method), ErrorCode::MethodNotFound)
                        .await;
                    return;
                }
            }
        };
        self.reply_chat(id, method, outcome).await;
    }

    /// `task.markDone`, `task.close` and `task.discard` (P2.5 X5): the events the method stored go out before its answer (Q27).
    async fn task_method(
        &mut self,
        id: RequestId,
        params: Option<Value>,
        action: TaskAction,
        name: &'static str,
    ) {
        let outcome = chats::task_action(&self.shared, params.as_ref(), action).await;
        self.drain_outbox().await;
        self.reply_chat(id, name, outcome).await;
    }

    /// `gate.answer` (O3 P4): the events it stored, its answer, then the run Let it try again starts.
    async fn gate_answer(&mut self, id: RequestId, params: Option<Value>) {
        let shared = Arc::clone(&self.shared);
        let outcome = chats::gate_answer(&shared, self.conn, &self.outbox, params.as_ref()).await;
        self.drain_outbox().await;
        self.accepted(id, method::GATE_ANSWER, outcome).await;
    }

    /// `chat.delete`: the chat is claimed here, in the order of the requests, and the rest runs beside the connection.
    async fn chat_delete(&mut self, id: RequestId, params: Option<Value>) {
        let name = method::CHAT_DELETE;
        match chats::delete(&self.shared, self.conn, params.as_ref()).await {
            Ok(Deleting::Over(result)) => self.reply_chat(id, name, Ok(result)).await,
            Ok(Deleting::GoesOn(rest)) => {
                let rest = async move { rest.await.unwrap_or(Err(ChatError::Internal)) };
                self.waiting.spawn(async move { (id, name, rest.await) });
            }
            Err(e) => self.reply_chat(id, name, Err(e)).await,
        }
    }

    /// Puts a request about a chat that is being deleted aside until that is over, in order, or gives it back.
    fn hold(&mut self, message: Message) -> Option<Message> {
        let chat = match &message {
            Message::Request { params, .. } => chats::chat_id_param(params.as_ref()).ok(),
            _ => None,
        };
        let is_held = |chat: &ChatId| {
            self.shared.chats.is_going(chat) || self.held.iter().any(|one| one.chat == *chat)
        };
        match chat.filter(is_held) {
            Some(chat) => {
                let leaves =
                    |name: &str| LEAVES_IT.contains(&name) || crate::memory::is_method(name);
                let wants = matches!(&message, Message::Request { method, .. } if !leaves(method));
                let wanted = wants.then(|| self.shared.chats.want(&chat));
                self.held.push_back(Held {
                    chat,
                    message,
                    wanted,
                });
                None
            }
            None => Some(message),
        }
    }

    /// Takes up the requests whose chat is gone or stays by now.
    async fn take_held(&mut self) {
        let held = std::mem::take(&mut self.held).into_iter();
        let hub = &self.shared.chats;
        let (waits, free) = held.partition(|one| hub.is_going(&one.chat));
        self.held = waits;
        let free: VecDeque<_> = free;
        for one in free {
            let _ = self.handle_ready(one.message).await;
            drop(one.wanted);
        }
    }

    /// `plan.accept` (b7 PL5): the events it stored, its answer, then the run.
    async fn plan_accept(&mut self, id: RequestId, params: Option<Value>) {
        let shared = Arc::clone(&self.shared);
        let outcome = chats::plan_accept(&shared, self.conn, &self.outbox, params.as_ref()).await;
        self.drain_outbox().await;
        self.accepted(id, method::PLAN_ACCEPT, outcome).await;
    }

    /// `chat.send` (P1.4 M2, G3): the answer, then the `userMessage` event, then the loop.
    async fn chat_send(&mut self, id: RequestId, params: Option<Value>) {
        let shared = Arc::clone(&self.shared);
        let sent = chats::send(&shared, self.conn, &self.outbox, params.as_ref()).await;
        self.sent(id, method::CHAT_SEND, sent).await;
    }

    /// Answers a send, or lets its new task wait for memory while the connection goes on, so a Stop is heard (M3 PN4).
    async fn sent(&mut self, id: RequestId, name: &'static str, sent: Result<Sent, ChatError>) {
        match sent {
            Ok(Sent::Opens(turn)) => {
                let shared = Arc::clone(&self.shared);
                self.opening
                    .spawn(async move { (id, name, turn.prepare(&shared).await) });
            }
            Ok(Sent::Accepted(accepted)) => self.accepted(id, name, Ok(*accepted)).await,
            Err(e) => self.accepted(id, name, Err(e)).await,
        }
    }

    /// Stores and answers a send whose wait is over (M3 PN4).
    async fn opened(&mut self, waited: Result<Opening, JoinError>) {
        if let Ok((id, name, turn)) = waited {
            let outcome = turn.store(&self.shared).await;
            self.accepted(id, name, outcome).await;
        }
    }

    /// The answer first, then the run (G3).
    async fn accepted(
        &mut self,
        id: RequestId,
        name: &'static str,
        outcome: Result<Accepted, ChatError>,
    ) {
        match outcome {
            Ok(accepted) => {
                self.reply(Some(id), Some(name), Ok(accepted.result.clone()))
                    .await;
                accepted.launch(&self.shared);
            }
            Err(e) => self.reply_chat(id, name, Err(e)).await,
        }
    }

    /// `chat.queue` (P1.6 Q1): the answer first, then any at-once run starts, as for `chat.send`.
    async fn chat_queue(&mut self, id: RequestId, params: Option<Value>) {
        let shared = Arc::clone(&self.shared);
        let sent = chats::queue(&shared, self.conn, &self.outbox, params.as_ref()).await;
        self.sent(id, method::CHAT_QUEUE, sent).await;
    }

    async fn rename(&mut self, id: RequestId, params: Option<Value>) {
        let outcome = chats::rename(&self.shared, params.as_ref()).await;
        self.reply_chat(id, method::CHAT_RENAME, outcome).await;
    }

    /// `provider.hasKey` (P1.6 I6): whether the home-scoped entry holds a key, nothing else.
    async fn has_key(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::PROVIDER_HAS_KEY);
        let params = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ProviderHasKeyParams>(p).ok());
        let Some(ProviderHasKeyParams { provider }) = params else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let providers = self.shared.services.provider.clone();
        let read = tokio::task::spawn_blocking(move || providers.key(provider)).await;
        let read = read.map(|read| read.map(|key| key.is_some()));
        match read {
            Ok(Ok(has_key)) => {
                let result =
                    serde_json::to_value(ProviderHasKeyResult { has_key }).unwrap_or(Value::Null);
                self.reply(Some(id), m, Ok(result)).await;
            }
            Ok(Err(e)) => {
                tracing::warn!(conn = self.conn, error = %e, "the provider key store could not be read");
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
            Err(_) => {
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// `chat.create` (P1.4 M1): resolves as `project.resolve` does; a pending ask answers -32602 `projectAskPending`.
    async fn chat_create(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::CHAT_CREATE);
        let Some(params) = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ChatCreateParams>(p).ok())
        else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let Some(resolution) = self.resolve_folder(&id, m, &params.folder).await else {
            return;
        };
        let project_id = match resolution {
            Resolution::Project { project_id, .. } => project_id,
            Resolution::Ask { ask, .. } => {
                self.reply_ask_pending(id, m, &ask).await;
                return;
            }
        };
        let shared = Arc::clone(&self.shared);
        let folder = params.folder.clone();
        let conn = self.conn;
        let created = tokio::task::spawn_blocking(move || {
            chats::create(
                &shared,
                &project_id,
                &folder,
                NewChatKind::Normal,
                Some(conn),
            )
        })
        .await;
        match created {
            Ok(Ok(meta)) => {
                let result = ChatCreateResult {
                    chat_id: meta.chat_id.as_str().to_owned(),
                    project_id: meta.project_id.as_str().to_owned(),
                };
                let value = serde_json::to_value(result).unwrap_or(Value::Null);
                self.reply(Some(id), m, Ok(value)).await;
                // P2.2 W1: the answer first, then the clone in the background.
                crate::workspaces::start(&self.shared, &meta.chat_id, &meta.folder, 0);
            }
            Ok(Err(e)) => self.reply_store_error(id, m, &e).await,
            Err(_) => {
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// `chat.subscribe` (P1.5 P1): the answer, then the replay.
    async fn chat_subscribe(&mut self, id: RequestId, params: Option<Value>) {
        let outcome =
            chats::subscribe(&self.shared, self.conn, &self.outbox, params.as_ref()).await;
        match outcome {
            Ok((result, replay)) => {
                self.reply(Some(id), Some(method::CHAT_SUBSCRIBE), Ok(result))
                    .await;
                replay.start(&self.shared);
            }
            Err(e) => self.reply_chat(id, method::CHAT_SUBSCRIBE, Err(e)).await,
        }
    }

    /// Writes every queued message and logs each (method and id only, L5).
    async fn drain_outbox(&mut self) {
        for queued in self.outbox.take_all() {
            if self.write_failed {
                return;
            }
            self.log(Direction::Out, Some(queued.method), queued.id.as_ref());
            let mut line = queued.line.into_bytes();
            line.push(b'\n');
            if self.writer.write_all(&line).await.is_err() {
                self.write_failed = true;
            }
        }
        if !self.write_failed && self.writer.flush().await.is_err() {
            self.write_failed = true;
        }
    }

    /// Answers a chat method (P1.4 M1 to M3, H33).
    async fn reply_chat(&mut self, id: RequestId, method: &str, outcome: Result<Value, ChatError>) {
        let m = Some(method);
        match outcome {
            Ok(value) => self.reply(Some(id), m, Ok(value)).await,
            Err(ChatError::InvalidParams) => {
                self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                    .await;
            }
            Err(ChatError::Reason(reason)) => self.reply_invalid(id, m, reason).await,
            Err(ChatError::SeqAhead(last)) => {
                let data = serde_json::to_value(InvalidParamsData {
                    last_seq: Some(last),
                    ..InvalidParamsData::of(InvalidParamsReason::SeqAhead)
                })
                .unwrap_or(Value::Null);
                self.reply(
                    Some(id),
                    m,
                    Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
                )
                .await;
            }
            Err(ChatError::Data(data)) => {
                let data = serde_json::to_value(data).unwrap_or(Value::Null);
                let error = ErrorObject::with_data(ErrorCode::InvalidParams, data);
                self.reply(Some(id), m, Err(error)).await;
            }
            Err(ChatError::Failed(reason, message)) => {
                let data = serde_json::to_value(InvalidParamsData {
                    message: Some(message),
                    ..InvalidParamsData::of(reason)
                })
                .unwrap_or(Value::Null);
                self.reply(
                    Some(id),
                    m,
                    Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
                )
                .await;
            }
            Err(ChatError::BranchChanged(folder_branch)) => {
                let data = serde_json::to_value(BranchChangedData {
                    reason: InvalidParamsReason::BranchChanged,
                    folder_branch,
                })
                .unwrap_or(Value::Null);
                self.reply(
                    Some(id),
                    m,
                    Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
                )
                .await;
            }
            Err(ChatError::InvalidConfig(field)) => {
                let data = serde_json::to_value(InvalidParamsData {
                    field,
                    ..InvalidParamsData::of(InvalidParamsReason::InvalidConfig)
                })
                .unwrap_or(Value::Null);
                self.reply(
                    Some(id),
                    m,
                    Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
                )
                .await;
            }
            Err(ChatError::Store(e)) => self.reply_store_error(id, m, &e).await,
            Err(ChatError::Internal) => {
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// `daemon.hello`, validated in K35's order: token, params shape, protocol version.
    async fn hello(&mut self, id: RequestId, params: Option<Value>) -> Flow {
        let m = Some(method::HELLO);
        let token_ok = params
            .as_ref()
            .and_then(|p| p.get("token"))
            .and_then(Value::as_str)
            .is_some_and(|t| crate::token::matches(&self.shared.token, t));
        if !token_ok {
            // H3: no version information.
            self.reply_error(Some(id), m, ErrorCode::HandshakeRejected)
                .await;
            return Flow::Close("handshake rejected");
        }
        let hello = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<HelloParams>(p).ok())
            .filter(|h| h.client_version.has_valid_semver());
        let Some(hello) = hello else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return Flow::Close("invalid hello params");
        };
        let data = info_value(&self.shared);
        if hello.protocol_version != PROTOCOL_VERSION {
            self.reply(
                Some(id),
                m,
                Err(ErrorObject::with_data(ErrorCode::ProtocolMismatch, data)),
            )
            .await;
            if self.state != State::Mismatch {
                self.state = State::Mismatch;
                self.deadline = Some(Instant::now() + MISMATCH_GRACE);
            }
            return Flow::Continue;
        }
        self.reply(Some(id), m, Ok(data)).await;
        self.state = State::Ready;
        self.deadline = None;
        // C3, S14: config warnings on every new connection.
        if let Some(warning) = self.shared.config_warning.clone() {
            self.notify(
                method::CONFIG_WARNING,
                serde_json::to_value(warning).unwrap_or(Value::Null),
            )
            .await;
        }
        // P1.6 I4, I7, Q4: broadcasts reach this connection from now on; today's usage first.
        self.shared.chats.add_listener(self.conn, &self.outbox);
        let store = Arc::clone(&self.shared.store);
        if let Ok(Some(usage)) =
            tokio::task::spawn_blocking(move || crate::usage::usage_params(&store)).await
        {
            self.notify(
                method::USAGE_TOTALS,
                serde_json::to_value(usage).unwrap_or(Value::Null),
            )
            .await;
        }
        // P2.4 R7: every project whose known rules state isn't `ok`.
        for status in self.shared.rules.known_not_ok() {
            self.notify(
                method::RULES_STATUS,
                serde_json::to_value(status).unwrap_or(Value::Null),
            )
            .await;
        }
        // O1 P4: every project whose known config state isn't `ok`.
        let configs = Arc::clone(&self.shared.project_configs);
        let held = tokio::task::spawn_blocking(move || configs.known_not_ok()).await;
        for status in held.unwrap_or_default() {
            self.notify(
                method::PROJECT_CONFIG_STATUS,
                serde_json::to_value(status).unwrap_or(Value::Null),
            )
            .await;
        }
        // V2.6 MCP1: a held or unreadable list of tool servers, or a key that is still stored.
        let shared = Arc::clone(&self.shared);
        let servers = tokio::task::spawn_blocking(move || {
            crate::tool_servers::greeting(&shared.tool_servers, &shared.store)
        })
        .await;
        if let Ok(Some(status)) = servers {
            self.notify(
                method::TOOL_SERVERS_CHANGED,
                serde_json::to_value(status).unwrap_or(Value::Null),
            )
            .await;
        }
        // M4 ST2: memory's status, whatever the state.
        self.shared.memory.greet(&self.outbox);
        Flow::Continue
    }

    /// `project.resolve` (S1, S17, S28, S37); git runs on the blocking pool.
    async fn project_resolve(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::PROJECT_RESOLVE);
        let Some(params) = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ProjectResolveParams>(p).ok())
        else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let Some(resolution) = self.resolve_folder(&id, m, &params.folder).await else {
            return;
        };
        let result = match resolution {
            Resolution::Project { project_id, git } => ProjectResolveResult {
                project_id: Some(project_id.as_str().to_owned()),
                ask_id: None,
                state: git_state(git),
            },
            Resolution::Ask { ask, git } => ProjectResolveResult {
                project_id: None,
                ask_id: Some(ask.ask_id),
                state: git_state(git),
            },
        };
        let value = serde_json::to_value(result).unwrap_or(Value::Null);
        self.reply(Some(id), m, Ok(value)).await;
    }

    /// Resolves a picked folder (P1 to P3, S28, S37), sending its notices; on an error it answers itself and returns `None`.
    async fn resolve_folder(
        &mut self,
        id: &RequestId,
        m: Option<&str>,
        folder: &str,
    ) -> Option<Resolution> {
        let resolver = Arc::clone(&self.shared.resolver);
        let picked = folder.to_owned();
        let outcome = tokio::task::spawn_blocking(move || resolver.resolve(&picked)).await;
        let resolution = self.resolved(id, m, outcome).await?;
        let (ask, git) = match &resolution {
            Resolution::Project { git, .. } => (None, *git),
            Resolution::Ask { ask, git } => (Some(ask), *git),
        };
        self.announce(folder, ask, git).await;
        Some(resolution)
    }

    /// A resolution, or its error answered (S18, S37).
    async fn resolved<T>(
        &mut self,
        id: &RequestId,
        m: Option<&str>,
        outcome: Result<Result<T, ResolveError>, tokio::task::JoinError>,
    ) -> Option<T> {
        match outcome {
            Ok(Ok(resolution)) => Some(resolution),
            Ok(Err(ResolveError::FolderNotFound)) => {
                self.reply_invalid(id.clone(), m, InvalidParamsReason::FolderNotFound)
                    .await;
                None
            }
            Ok(Err(ResolveError::NotAFolder)) => {
                self.reply_invalid(id.clone(), m, InvalidParamsReason::NotAFolder)
                    .await;
                None
            }
            Ok(Err(ResolveError::Store(e))) => {
                self.reply_store_error(id.clone(), m, &e).await;
                None
            }
            Err(_) => {
                self.reply_error(Some(id.clone()), m, ErrorCode::InternalError)
                    .await;
                None
            }
        }
    }

    /// A resolution's notices: the pending ask, and git's state for the folder (P3, S28).
    async fn announce(&mut self, folder: &str, ask: Option<&Ask>, git: GitStatus) {
        if let Some(ask) = ask {
            let notice = ProjectAskParams {
                ask_id: ask.ask_id.clone(),
                folder: ask.folder.clone(),
                candidates: ask
                    .candidates
                    .iter()
                    .map(|c| ProjectCandidate {
                        project_id: c.project_id.as_str().to_owned(),
                        last_known_path: c.last_known_path.clone(),
                    })
                    .collect(),
            };
            self.notify(
                method::PROJECT_ASK,
                serde_json::to_value(notice).unwrap_or(Value::Null),
            )
            .await;
        }
        if let Some(state) = git_state(git) {
            let warning = ProjectWarningParams {
                folder: folder.to_owned(),
                state,
                reason: matches!(git, GitStatus::Refused { timeout: true })
                    .then_some(ProjectWarningReason::Timeout),
            };
            self.notify(
                method::PROJECT_WARNING,
                serde_json::to_value(warning).unwrap_or(Value::Null),
            )
            .await;
        }
    }

    /// Answers -32602 `projectAskPending` with the ask's id (P1.4 M1).
    async fn reply_ask_pending(&mut self, id: RequestId, m: Option<&str>, ask: &Ask) {
        let data = InvalidParamsData {
            ask_id: Some(ask.ask_id.clone()),
            ..InvalidParamsData::of(InvalidParamsReason::ProjectAskPending)
        };
        let data = serde_json::to_value(data).unwrap_or(Value::Null);
        self.reply(
            Some(id),
            m,
            Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
        )
        .await;
    }

    /// `onboarding.start` (O7 G1 to G3): resolved as `chat.create` resolves, with no project file written until every check passes; the answer, then the clone and the run's launch.
    async fn onboarding_start(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::ONBOARDING_START);
        let Some(params) = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<OnboardingStartParams>(p).ok())
        else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let resolver = Arc::clone(&self.shared.resolver);
        let picked = params.folder.clone();
        let outcome = tokio::task::spawn_blocking(move || resolver.plan(&picked)).await;
        let Some(planned) = self.resolved(&id, m, outcome).await else {
            return;
        };
        let project = match planned {
            Planned::Project { project, git } => {
                self.announce(&params.folder, None, git).await;
                project
            }
            Planned::Ask { ask, git } => {
                self.announce(&params.folder, Some(&ask), git).await;
                self.reply_ask_pending(id, m, &ask).await;
                return;
            }
        };
        let shared = Arc::clone(&self.shared);
        let folder = params.folder;
        let created = tokio::task::spawn_blocking(move || {
            crate::onboarding::create(&shared, &project, &folder)
        })
        .await;
        match created {
            Ok(Ok((meta, wait))) => {
                let result = OnboardingStartResult {
                    chat_id: meta.chat_id.as_str().to_owned(),
                    project_id: meta.project_id.as_str().to_owned(),
                };
                let value = serde_json::to_value(result).unwrap_or(Value::Null);
                self.reply(Some(id), m, Ok(value)).await;
                // P2.2 W1: the answer first, then the clone in the background.
                chats::launch_onboarding(&self.shared, &meta, wait);
            }
            Ok(Err(e)) => self.reply_chat(id, method::ONBOARDING_START, Err(e)).await,
            Err(_) => {
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// `project.answer` (S1, S37).
    async fn project_answer(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::PROJECT_ANSWER);
        let Some(params) = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ProjectAnswerParams>(p).ok())
        else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let resolver = Arc::clone(&self.shared.resolver);
        let outcome =
            tokio::task::spawn_blocking(move || resolver.answer(&params.ask_id, &params.choice))
                .await;
        match outcome {
            Ok(Ok(project_id)) => {
                let result = ProjectAnswerResult {
                    project_id: project_id.as_str().to_owned(),
                };
                let value = serde_json::to_value(result).unwrap_or(Value::Null);
                self.reply(Some(id), m, Ok(value)).await;
            }
            Ok(Err(AnswerError::UnknownAsk)) => {
                self.reply_invalid(id, m, InvalidParamsReason::UnknownAsk)
                    .await;
            }
            Ok(Err(AnswerError::InvalidChoice)) => {
                self.reply_invalid(id, m, InvalidParamsReason::InvalidChoice)
                    .await;
            }
            Ok(Err(AnswerError::Store(e))) => self.reply_store_error(id, m, &e).await,
            Err(_) => {
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// -32602 with `data.reason` (S37).
    async fn reply_invalid(
        &mut self,
        id: RequestId,
        method: Option<&str>,
        reason: InvalidParamsReason,
    ) {
        let data = serde_json::to_value(InvalidParamsData::of(reason)).unwrap_or(Value::Null);
        self.reply(
            Some(id),
            method,
            Err(ErrorObject::with_data(ErrorCode::InvalidParams, data)),
        )
        .await;
    }

    /// A damaged, newer or locked store file is -32010 with `data.reason` and `data.file` (S37, S43), else -32603; params never logged.
    async fn reply_store_error(&mut self, id: RequestId, method: Option<&str>, e: &StoreError) {
        tracing::warn!(conn = self.conn, method, error = %e, "store error");
        let reason = match e {
            StoreError::Damaged { .. } => Some(StoreDamagedReason::Damaged),
            StoreError::NewerFormat { .. } => Some(StoreDamagedReason::NewerFormat),
            StoreError::Locked { .. } => Some(StoreDamagedReason::Locked),
            _ => None,
        };
        let error = match (reason, e.file()) {
            (Some(reason), Some(file)) => {
                let rel = file.strip_prefix(&self.shared.home).unwrap_or(file);
                let data = StoreDamagedData {
                    reason,
                    file: rel.display().to_string(),
                };
                ErrorObject::with_data(
                    ErrorCode::StoreDamaged,
                    serde_json::to_value(data).unwrap_or(Value::Null),
                )
            }
            _ => ErrorObject::new(ErrorCode::InternalError),
        };
        self.reply(Some(id), method, Err(error)).await;
    }

    /// Sends a notification and logs it (method only, L5).
    async fn notify(&mut self, name: &str, params: Value) {
        self.log(Direction::Out, Some(name), None);
        let notification = Notification {
            jsonrpc: JsonRpcVersion::V2,
            method: name.to_owned(),
            params: Some(params),
        };
        if write_message(&mut self.writer, &notification)
            .await
            .is_err()
        {
            self.write_failed = true;
        }
    }

    /// `daemon.shutdown` (L3, K6, A16).
    async fn shutdown(&mut self, id: RequestId, params: Option<Value>) -> Flow {
        let m = Some(method::SHUTDOWN);
        let Some(params) = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ShutdownParams>(p).ok())
        else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return Flow::Continue;
        };
        if params.reason == ShutdownReason::Replace {
            match daemon_age(&self.shared.version, &params.client_version) {
                Err(_) => {
                    self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                        .await;
                    return Flow::Continue;
                }
                // T2: decided under one lock with every run start.
                Ok(DaemonAge::Older) if self.shared.chats.try_begin_replace() => {}
                Ok(_) => {
                    self.reply_error(Some(id), m, ErrorCode::ReplaceRefused)
                        .await;
                    return Flow::Continue;
                }
            }
        }
        let reason = match params.reason {
            ShutdownReason::UserQuit => "userQuit",
            ShutdownReason::Replace => "replace",
        };
        tracing::info!(conn = self.conn, reason, "shutdown requested");
        self.shared.dreams.stop();
        if params.reason == ShutdownReason::UserQuit {
            // T3, W17: every answer stopped, its records stored, first.
            let shared = Arc::clone(&self.shared);
            let waiting = async {
                while let Some(waited) = self.opening.join_next().await {
                    self.opened(waited).await;
                }
            };
            tokio::join!(chats::stop_all_for_quit(&shared), waiting);
            // Subscribed Stop events go first, within the drain budget shared with the answer.
            let close_by = Instant::now() + SHUTDOWN_DRAIN;
            self.close_by = Some(close_by);
            let _ = timeout_at(close_by, self.drain_outbox()).await;
        }
        let result = serde_json::to_value(ShutdownResult {}).unwrap_or_else(|_| json!({}));
        self.reply(Some(id), m, Ok(result)).await;
        Flow::Shutdown
    }

    /// `provider.setKey` (P1.3 K2, V17, Claude C3 K2, K3): validates the key and stores it in the keychain (K1); never logged or echoed.
    async fn set_key(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::PROVIDER_SET_KEY);
        let given = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ProviderSetKeyParams>(p).ok())
            .and_then(|p| Some((p.provider, validate_key(p.key.expose()).ok()?)));
        let providers = self.shared.services.provider.clone();
        let place = given.and_then(|(provider, key)| {
            let (store, entry) = providers.key_place(provider)?;
            Some((provider, key, store, entry))
        });
        let Some((provider, key, store, entry)) = place else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        if let Err(wrong) = check_key(provider, &key) {
            let reason = match wrong {
                WrongKey::NotAnApiKey => InvalidParamsReason::NotAnApiKey,
                WrongKey::WrongProvider => InvalidParamsReason::WrongProvider,
                WrongKey::NotAClaudeKey => InvalidParamsReason::NotAClaudeKey,
            };
            self.reply_invalid(id, m, reason).await;
            return;
        }
        // A request under way may still hold the replaced key, which stays hidden (Claude C1 N5).
        let before = providers.key(provider);
        providers.secrets().add(&key);
        let stored = store.set(entry, &key);
        drop(key);
        match stored {
            Ok(()) => {
                tracing::info!(conn = self.conn, %provider, "provider key stored");
                self.shared.dreams.new_key();
                // The card about dreams waits for the first key of their provider (V2.5 D10a CO1).
                if matches!(before, Ok(None)) && self.shared.dreams.may_ask_on(provider) {
                    self.shared.dreams.asks();
                }
                self.shared.dreams.tell_models();
                let result =
                    serde_json::to_value(ProviderSetKeyResult {}).unwrap_or_else(|_| json!({}));
                self.reply(Some(id), m, Ok(result)).await;
            }
            Err(e) => {
                tracing::warn!(conn = self.conn, %provider, error = %e, "the provider key could not be stored");
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    /// `provider.removeKey` (Claude C3 K2, K5): what runs goes on, and its next request finds no key.
    async fn remove_key(&mut self, id: RequestId, params: Option<Value>) {
        let m = Some(method::PROVIDER_REMOVE_KEY);
        let params = params
            .filter(Value::is_object)
            .and_then(|p| serde_json::from_value::<ProviderRemoveKeyParams>(p).ok());
        let Some(ProviderRemoveKeyParams { provider }) = params else {
            self.reply_error(Some(id), m, ErrorCode::InvalidParams)
                .await;
            return;
        };
        let providers = self.shared.services.provider.clone();
        // It stays hidden, since a request under way may still hold it (Claude C1 N5).
        let _ = providers.key(provider);
        let removed = match providers.key_place(provider) {
            Some((store, entry)) => store.delete(entry),
            None => Ok(()),
        };
        match removed {
            Ok(()) => {
                tracing::info!(conn = self.conn, %provider, "provider key removed");
                self.shared.dreams.tell_models();
                let result =
                    serde_json::to_value(ProviderRemoveKeyResult {}).unwrap_or_else(|_| json!({}));
                self.reply(Some(id), m, Ok(result)).await;
            }
            Err(e) => {
                tracing::warn!(conn = self.conn, %provider, error = %e, "the provider key could not be removed");
                self.reply_error(Some(id), m, ErrorCode::InternalError)
                    .await;
            }
        }
    }

    async fn reply_error(&mut self, id: Option<RequestId>, method: Option<&str>, code: ErrorCode) {
        self.reply(id, method, Err(ErrorObject::new(code))).await;
    }

    /// Sends a response and logs it (method and id only, L5).
    async fn reply(
        &mut self,
        id: Option<RequestId>,
        method: Option<&str>,
        outcome: Result<Value, ErrorObject>,
    ) {
        self.log(Direction::Out, method, id.as_ref());
        let response = match (outcome, id) {
            (Ok(result), Some(id)) => Response::success(id, result),
            (Ok(_), None) => Response::error(None, ErrorObject::new(ErrorCode::InternalError)),
            (Err(error), id) => Response::error(id, error),
        };
        if write_message(&mut self.writer, &response).await.is_err() {
            self.write_failed = true;
        }
    }

    /// One IPC log line (L5, K25): never params or results.
    fn log(&self, dir: Direction, method: Option<&str>, id: Option<&RequestId>) {
        let (conn, pid, dir) = (self.conn, self.pid, dir.as_str());
        match id {
            Some(RequestId::Number(n)) => tracing::info!(conn, pid, dir, method, id = *n, "ipc"),
            Some(RequestId::String(s)) => {
                tracing::info!(conn, pid, dir, method, id = s.as_str(), "ipc");
            }
            None => tracing::info!(conn, pid, dir, method, id = tracing::field::Empty, "ipc"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Direction {
    In,
    Out,
}

impl Direction {
    const fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }
}

/// The `state` of a resolve result and warning (S28, S39).
fn git_state(git: GitStatus) -> Option<FolderGitState> {
    match git {
        GitStatus::Ok => None,
        GitStatus::Missing => Some(FolderGitState::GitMissing),
        GitStatus::Refused { .. } => Some(FolderGitState::GitRefused),
        GitStatus::NotLocal => Some(FolderGitState::NotLocal),
    }
}

fn info_value(shared: &Shared) -> Value {
    serde_json::to_value(shared.info()).unwrap_or(Value::Null)
}

/// Waits until `deadline`, or forever without one.
async fn wait_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// Classifies one parsed message (W1, W3, K9, K10, K11).
fn classify(value: Value) -> Message {
    let Value::Object(mut obj) = value else {
        return if value.is_array() {
            Message::Batch
        } else {
            Message::Invalid(None)
        };
    };
    let id_present = obj.contains_key("id");
    let id = obj.get("id").and_then(parse_id);
    let version_ok = obj.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
    let method = obj.get("method").and_then(Value::as_str).map(str::to_owned);
    let params = obj.remove("params");
    let params_ok = matches!(params, None | Some(Value::Object(_) | Value::Array(_)));
    match (version_ok && params_ok, method, id_present, id) {
        (true, Some(method), false, _) => Message::Notification(method),
        (true, Some(method), true, Some(id)) => Message::Request { id, method, params },
        (_, _, _, id) => Message::Invalid(id),
    }
}

/// A request id: a string, or a number that fits in an `i64`.
fn parse_id(value: &Value) -> Option<RequestId> {
    match value {
        Value::String(s) => Some(RequestId::String(s.clone())),
        Value::Number(n) => n.as_i64().map(RequestId::Number),
        _ => None,
    }
}
