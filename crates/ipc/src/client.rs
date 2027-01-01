//! The client library (C0 to C4, K4, K5, K7, K18, K20 to K22, K29).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::os::windows::io::AsHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use svapna_protocol::{
    BuildVersion, DaemonAge, ErrorCode, ErrorObject, HelloParams, HelloResult, JsonRpcVersion,
    Notification, PROTOCOL_VERSION, Request, RequestId, Response, Secret, ShutdownParams,
    ShutdownReason, daemon_age, method,
};
use svapna_winsys::pipe::{CLIENT_SECURITY_QOS_FLAGS, is_pipe_busy, is_pipe_not_found};
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};

use crate::framing::{LineReader, write_message};
use crate::home::{HOME_ENV, canonical_home, pipe_name, resolve_home, token_path};
use crate::owner::{CurrentUserOwnerCheck, OwnerCheckError, PipeOwnerCheck};
use crate::queue::NotificationQueue;

/// The daemon binary's file name, next to the client's executable (K22).
pub const DAEMON_EXE_NAME: &str = "svapna-daemon.exe";

/// How long `connect_or_start` keeps retrying after it starts a daemon (C1).
pub const START_WINDOW: Duration = Duration::from_secs(10);

/// How long a call that did not start the daemon waits for a missing token file, or for another token after a rejected one, counted from the call's start (K20).
pub const TOKEN_WAIT: Duration = Duration::from_secs(4);

/// How long the client waits for a replaced daemon's pipe to disappear (K5).
pub const REPLACE_WAIT: Duration = Duration::from_secs(6);

/// How long the client waits for the answer to `daemon.hello`.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Pause between connection attempts.
const RETRY_PAUSE: Duration = Duration::from_millis(50);

/// What `connect_or_start` needs from its caller.
#[derive(Clone)]
pub struct ClientConfig {
    /// The client's own build (K22): its crate semver and `buildId`.
    pub client_version: BuildVersion,
    /// `None` resolves svapna home like the daemon; `Some` is passed to a started daemon as `SVAPNA_HOME`.
    pub home: Option<PathBuf>,
    /// The pipe-owner check run before the token is sent (C0, K18).
    pub owner_check: Arc<dyn PipeOwnerCheck>,
}

impl ClientConfig {
    /// A config for the current home with the real owner check.
    #[must_use]
    pub fn new(client_version: BuildVersion) -> Self {
        Self {
            client_version,
            home: None,
            owner_check: Arc::new(CurrentUserOwnerCheck),
        }
    }
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field("client_version", &self.client_version)
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

/// Something the caller should show, though the connection works (C3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectNotice {
    /// The daemon is older than the client but busy, so it was not replaced.
    OlderDaemonBusy,
}

/// A connected, handshaken daemon.
#[derive(Debug)]
pub struct Connection {
    /// The connection.
    pub client: Client,
    /// What the daemon reported in the handshake (C2).
    pub daemon: HelloResult,
    /// A notice for the caller, if any.
    pub notice: Option<ConnectNotice>,
    /// True when this call started the daemon and job-object breakaway was refused, so it may close with the client (K21, P1.6 F2).
    pub breakaway_refused: bool,
}

/// Why `connect_or_start` failed; no variant carries a token, key, params or results (N2).
#[derive(Debug)]
pub enum ConnectError {
    /// svapna home or the current user could not be resolved.
    Home(io::Error),
    /// Another user serves the pipe, or that could not be checked (C0, K18); no daemon is started.
    PipeOwnerRefused(OwnerCheckError),
    /// `svapna-daemon.exe` is not next to the client's executable (K22).
    DaemonBinaryMissing(PathBuf),
    /// The daemon binary could not be started (K22).
    SpawnFailed(io::Error),
    /// No daemon answered within the retry window (C1).
    ConnectTimedOut,
    /// The token file is missing or unreadable and this call did not start the daemon (K20).
    TokenUnreadable(io::Error),
    /// The daemon rejected the token (-32002) and this call did not start it (C1, K20).
    HandshakeRejected,
    /// The daemon did not answer `daemon.hello` in time.
    HandshakeTimedOut,
    /// A newer daemon with a different protocol is running: update the app (C3, K7).
    NewerDaemonIncompatible {
        /// What the daemon reported.
        daemon: HelloResult,
    },
    /// An older daemon with a different protocol is busy, so it can't be used or replaced (K4).
    OlderDaemonBusyIncompatible {
        /// What the daemon reported.
        daemon: HelloResult,
    },
    /// A daemon with the same build but a different protocol is running.
    IncompatibleDaemon {
        /// What the daemon reported.
        daemon: HelloResult,
    },
    /// The replaced daemon did not exit in time (K5).
    ReplaceTimedOut,
    /// After a replace, the daemon still does not match the client (K5).
    VersionMismatchAfterReplace {
        /// What the daemon reported.
        daemon: HelloResult,
    },
    /// A semver string (the client's or the daemon's) is not valid semver.
    InvalidVersion,
    /// The daemon answered with an unexpected error.
    Rpc(ErrorObject),
    /// The daemon sent something that is not a valid answer.
    Protocol(&'static str),
    /// The pipe closed during the handshake.
    Disconnected,
    /// Any other pipe error.
    Io(io::Error),
    /// `connect_existing` and `quit_mismatched`: no daemon serves the pipe (P1.6 I1).
    NotRunning,
    /// `connect_existing`: an older idle daemon is running, which only `connect_or_start` may replace (P1.6 C1).
    ReplaceNeeded {
        /// What the daemon reported.
        daemon: HelloResult,
    },
    /// The daemon refused this process (-32004): it was started by svapna's agent; nothing is started, replaced or retried (P2.4 C1, C3).
    CallerRefused,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Home(e) => write!(f, "svapna home could not be resolved: {e}"),
            Self::PipeOwnerRefused(e) => write!(f, "daemon pipe refused: {e}"),
            Self::DaemonBinaryMissing(p) => write!(f, "daemon binary not found at {}", p.display()),
            Self::SpawnFailed(e) => write!(f, "daemon could not be started: {e}"),
            Self::ConnectTimedOut => f.write_str("no daemon answered in time"),
            Self::TokenUnreadable(e) => write!(f, "daemon token file could not be read: {e}"),
            Self::HandshakeRejected => f.write_str("daemon rejected the handshake token"),
            Self::HandshakeTimedOut => f.write_str("daemon did not answer the handshake in time"),
            Self::NewerDaemonIncompatible { .. } => {
                f.write_str("a newer daemon is running; update the app")
            }
            Self::OlderDaemonBusyIncompatible { .. } => f.write_str(
                "an older, incompatible daemon is busy; let its tasks finish or quit it",
            ),
            Self::IncompatibleDaemon { .. } => {
                f.write_str("the daemon's protocol does not match this build")
            }
            Self::ReplaceTimedOut => f.write_str("the old daemon did not exit in time"),
            Self::VersionMismatchAfterReplace { .. } => {
                f.write_str("the daemon still does not match after a replace")
            }
            Self::InvalidVersion => f.write_str("a version is not valid semver"),
            Self::Rpc(e) => write!(f, "daemon error {}: {}", e.code, e.message),
            Self::Protocol(what) => write!(f, "invalid answer from the daemon: {what}"),
            Self::Disconnected => f.write_str("the daemon closed the connection"),
            Self::Io(e) => write!(f, "pipe error: {e}"),
            Self::NotRunning => f.write_str("no daemon is running"),
            Self::ReplaceNeeded { .. } => {
                f.write_str("an older daemon is running and must be replaced")
            }
            Self::CallerRefused => {
                f.write_str("the daemon refused this process because svapna's agent started it")
            }
        }
    }
}

impl std::error::Error for ConnectError {}

/// Why a call on a [`Client`] failed; no variant carries params or results (C4, N2).
#[derive(Debug)]
pub enum CallError {
    /// The pipe closed; pending calls fail with this (K29).
    Disconnected,
    /// The daemon answered with an error.
    Rpc(ErrorObject),
    /// The params could not be serialised.
    InvalidParams,
    /// The result did not have the expected shape.
    InvalidResult,
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => f.write_str("disconnected from the daemon"),
            Self::Rpc(e) => write!(f, "daemon error {}: {}", e.code, e.message),
            Self::InvalidParams => f.write_str("params could not be serialised"),
            Self::InvalidResult => f.write_str("the result had an unexpected shape"),
        }
    }
}

impl std::error::Error for CallError {}

/// Connects to the daemon (starting it if needed), handshakes, applies the version rule (C1, C2, C3).
/// # Errors
/// See [`ConnectError`].
pub async fn connect_or_start(config: ClientConfig) -> Result<Connection, ConnectError> {
    let ctx = Context::new(config)?;
    let mut replaced = false;
    loop {
        match ctx.connect_and_hello(true).await? {
            Hello::Ready { stream, daemon } => {
                let age = ctx.age(&daemon)?;
                match age {
                    DaemonAge::Same => return Ok(ctx.connection(stream, daemon, None)),
                    _ if replaced => {
                        return Err(ConnectError::VersionMismatchAfterReplace { daemon });
                    }
                    DaemonAge::Newer => return Ok(ctx.connection(stream, daemon, None)),
                    DaemonAge::Older if daemon.running_tasks > 0 => {
                        return Ok(ctx.connection(
                            stream,
                            daemon,
                            Some(ConnectNotice::OlderDaemonBusy),
                        ));
                    }
                    DaemonAge::Older => {
                        let mut stream = stream;
                        match ctx.send_replace(&mut stream).await? {
                            ReplaceOutcome::Accepted => {
                                drop(stream);
                                ctx.wait_until_gone().await?;
                                replaced = true;
                            }
                            ReplaceOutcome::Refused => {
                                return Ok(ctx.connection(
                                    stream,
                                    daemon,
                                    Some(ConnectNotice::OlderDaemonBusy),
                                ));
                            }
                        }
                    }
                }
            }
            Hello::Mismatch { mut stream, daemon } => {
                if replaced {
                    return Err(ConnectError::VersionMismatchAfterReplace { daemon });
                }
                match ctx.age(&daemon)? {
                    DaemonAge::Newer => {
                        // K7: close at once and send nothing more.
                        drop(stream);
                        return Err(ConnectError::NewerDaemonIncompatible { daemon });
                    }
                    DaemonAge::Same => return Err(ConnectError::IncompatibleDaemon { daemon }),
                    DaemonAge::Older if daemon.running_tasks > 0 => {
                        return Err(ConnectError::OlderDaemonBusyIncompatible { daemon });
                    }
                    DaemonAge::Older => match ctx.send_replace(&mut stream).await? {
                        ReplaceOutcome::Accepted => {
                            drop(stream);
                            ctx.wait_until_gone().await?;
                            replaced = true;
                        }
                        ReplaceOutcome::Refused => {
                            return Err(ConnectError::OlderDaemonBusyIncompatible { daemon });
                        }
                    },
                }
            }
        }
    }
}

/// Connects and handshakes like [`connect_or_start`] but never starts or replaces a daemon (P1.6 I1, C1).
#[expect(
    clippy::missing_errors_doc,
    reason = "see ConnectError; NotRunning and ReplaceNeeded are its own"
)]
pub async fn connect_existing(config: ClientConfig) -> Result<Connection, ConnectError> {
    let ctx = Context::new(config)?;
    match ctx.connect_and_hello(false).await? {
        Hello::Ready { stream, daemon } => match ctx.age(&daemon)? {
            DaemonAge::Same | DaemonAge::Newer => Ok(ctx.connection(stream, daemon, None)),
            DaemonAge::Older if daemon.running_tasks > 0 => {
                Ok(ctx.connection(stream, daemon, Some(ConnectNotice::OlderDaemonBusy)))
            }
            DaemonAge::Older => Err(ConnectError::ReplaceNeeded { daemon }),
        },
        Hello::Mismatch { stream, daemon } => {
            drop(stream);
            Err(match ctx.age(&daemon)? {
                DaemonAge::Newer => ConnectError::NewerDaemonIncompatible { daemon },
                DaemonAge::Same => ConnectError::IncompatibleDaemon { daemon },
                DaemonAge::Older if daemon.running_tasks > 0 => {
                    ConnectError::OlderDaemonBusyIncompatible { daemon }
                }
                DaemonAge::Older => ConnectError::ReplaceNeeded { daemon },
            })
        }
    }
}

/// Sends `daemon.shutdown { userQuit }` to a daemon whose handshake answers -32003, on that same connection, then waits for its pipe to go (P1.6 I3, C24).
#[expect(
    clippy::missing_errors_doc,
    reason = "see ConnectError; a matching protocol is ConnectError::Protocol"
)]
pub async fn quit_mismatched(config: ClientConfig) -> Result<HelloResult, ConnectError> {
    let ctx = Context::new(config)?;
    let Hello::Mismatch { mut stream, daemon } = ctx.connect_and_hello(false).await? else {
        return Err(ConnectError::Protocol("the daemon's protocol matches"));
    };
    let params = ShutdownParams {
        reason: ShutdownReason::UserQuit,
        client_version: ctx.client_version.clone(),
    };
    match stream.call(method::SHUTDOWN, &params).await {
        Ok(Response::Success(_)) => {}
        Ok(Response::Error(err)) => return Err(ConnectError::Rpc(err.error)),
        Err(StreamError::Closed) => return Err(ConnectError::Disconnected),
        Err(StreamError::Invalid) => return Err(ConnectError::Protocol("unreadable answer")),
        Err(StreamError::Io(e)) => return Err(ConnectError::Io(e)),
    }
    drop(stream);
    ctx.wait_until_gone().await?;
    Ok(daemon)
}

/// The resolved inputs of one `connect_or_start` call.
struct Context {
    client_version: BuildVersion,
    owner_check: Arc<dyn PipeOwnerCheck>,
    pipe: String,
    token: PathBuf,
    env_overrides: Vec<(OsString, OsString)>,
    breakaway_refused: AtomicBool,
}

enum Hello {
    /// The handshake succeeded.
    Ready { stream: Stream, daemon: HelloResult },
    /// The daemon answered -32003; only `daemon.hello` and `daemon.shutdown` work (H4).
    Mismatch { stream: Stream, daemon: HelloResult },
}

enum ReplaceOutcome {
    Accepted,
    Refused,
}

impl Context {
    fn new(config: ClientConfig) -> Result<Self, ConnectError> {
        let env_home = std::env::var_os(HOME_ENV).filter(|v| !v.is_empty());
        let explicit = config.home.is_some() || env_home.is_some();
        let home = if let Some(home) = config.home {
            home
        } else {
            let profile = svapna_winsys::folders::profile_dir().map_err(ConnectError::Home)?;
            resolve_home(env_home.as_deref(), &profile)
        };
        let home = std::path::absolute(home).map_err(ConnectError::Home)?;
        let canonical = canonical_home(&home).map_err(ConnectError::Home)?;
        let sid = svapna_winsys::security::current_user_sid().map_err(ConnectError::Home)?;
        let env_overrides = if explicit {
            vec![(OsString::from(HOME_ENV), home.clone().into_os_string())]
        } else {
            Vec::new()
        };
        Ok(Self {
            client_version: config.client_version,
            owner_check: config.owner_check,
            pipe: pipe_name(&sid, &canonical),
            token: token_path(&home),
            env_overrides,
            breakaway_refused: AtomicBool::new(false),
        })
    }

    fn age(&self, daemon: &HelloResult) -> Result<DaemonAge, ConnectError> {
        daemon_age(&daemon.daemon_version, &self.client_version)
            .map_err(|_| ConnectError::InvalidVersion)
    }

    fn connection(
        &self,
        stream: Stream,
        daemon: HelloResult,
        notice: Option<ConnectNotice>,
    ) -> Connection {
        Connection {
            client: Client::start(stream, self.client_version.clone()),
            daemon,
            notice,
            breakaway_refused: self.breakaway_refused.load(Ordering::Relaxed),
        }
    }

    fn open(&self) -> io::Result<NamedPipeClient> {
        ClientOptions::new()
            .security_qos_flags(CLIENT_SECURITY_QOS_FLAGS)
            .open(&self.pipe)
    }

    /// Starts the daemon binary next to this executable (C1, K21, K22).
    fn spawn(&self) -> Result<(), ConnectError> {
        let exe = std::env::current_exe().map_err(ConnectError::SpawnFailed)?;
        let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        let daemon = dir.join(DAEMON_EXE_NAME);
        if !daemon.is_file() {
            return Err(ConnectError::DaemonBinaryMissing(daemon));
        }
        let spawned = svapna_winsys::process::spawn_detached(&daemon, &dir, &self.env_overrides)
            .map_err(ConnectError::SpawnFailed)?;
        self.breakaway_refused
            .store(!spawned.broke_away, Ordering::Relaxed);
        if !spawned.broke_away {
            tracing::warn!(
                pid = spawned.pid,
                "breakaway from the job object was refused; daemon started without it"
            );
        }
        tracing::info!(pid = spawned.pid, "daemon started");
        Ok(())
    }

    /// The token to send now, or `None` to wait and read again (K20).
    fn next_token(
        &self,
        in_window: bool,
        refused: Option<&Secret>,
        call_start: Instant,
    ) -> Result<Option<Secret>, ConnectError> {
        let can_wait = call_start.elapsed() < TOKEN_WAIT;
        match read_token(&self.token) {
            Ok(token) if refused == Some(&token) && can_wait => Ok(None),
            Ok(token) if refused == Some(&token) => Err(ConnectError::HandshakeRejected),
            Ok(token) => Ok(Some(token)),
            Err(e)
                if in_window
                    || (can_wait && (e.kind() == io::ErrorKind::NotFound || refused.is_some())) =>
            {
                Ok(None)
            }
            Err(e) => Err(ConnectError::TokenUnreadable(e)),
        }
    }

    /// Opens the pipe (starting the daemon if none listens), checks its owner, sends `daemon.hello`.
    async fn connect_and_hello(&self, may_start: bool) -> Result<Hello, ConnectError> {
        let call_start = Instant::now();
        let mut started: Option<Instant> = None;
        let mut rejected: Option<Secret> = None;
        loop {
            let in_window = started.is_some_and(|t| t.elapsed() < START_WINDOW);
            let refused = rejected.as_ref().filter(|_| started.is_none());
            let pipe = match self.open() {
                Ok(pipe) => pipe,
                Err(e) if is_pipe_not_found(&e) && !may_start => {
                    return Err(ConnectError::NotRunning);
                }
                Err(e) if is_pipe_not_found(&e) => {
                    match started {
                        None => {
                            self.spawn()?;
                            started = Some(Instant::now());
                        }
                        Some(_) if in_window => sleep(RETRY_PAUSE).await,
                        Some(_) => return Err(ConnectError::ConnectTimedOut),
                    }
                    continue;
                }
                Err(e) if is_pipe_busy(&e) => {
                    let since = started.unwrap_or(call_start);
                    if since.elapsed() >= START_WINDOW {
                        return Err(ConnectError::ConnectTimedOut);
                    }
                    sleep(RETRY_PAUSE).await;
                    continue;
                }
                Err(e) => return Err(ConnectError::Io(e)),
            };

            // C0, K18: check the server before the token goes anywhere.
            self.owner_check
                .check(pipe.as_handle())
                .map_err(ConnectError::PipeOwnerRefused)?;

            let Some(token) = self.next_token(in_window, refused, call_start)? else {
                drop(pipe);
                sleep(RETRY_PAUSE).await;
                continue;
            };

            let mut stream = Stream::new(pipe);
            let params = HelloParams {
                protocol_version: PROTOCOL_VERSION,
                client_version: self.client_version.clone(),
                token: token.clone(),
            };
            let answer = timeout(HANDSHAKE_TIMEOUT, stream.call(method::HELLO, &params))
                .await
                .map_err(|_| ConnectError::HandshakeTimedOut)?;
            match answer {
                Ok(Response::Success(ok)) => {
                    let daemon = serde_json::from_value::<HelloResult>(ok.result)
                        .map_err(|_| ConnectError::Protocol("hello result"))?;
                    return Ok(Hello::Ready { stream, daemon });
                }
                Ok(Response::Error(err)) => match err.error.error_code() {
                    // P2.4 C1: never start, replace or retry.
                    Some(ErrorCode::CallerRefused) => return Err(ConnectError::CallerRefused),
                    Some(ErrorCode::HandshakeRejected) if in_window => {
                        drop(stream);
                        sleep(RETRY_PAUSE).await;
                    }
                    Some(ErrorCode::HandshakeRejected)
                        if started.is_none()
                            && rejected.is_none()
                            && call_start.elapsed() < TOKEN_WAIT =>
                    {
                        drop(stream);
                        rejected = Some(token);
                    }
                    Some(ErrorCode::HandshakeRejected) => {
                        return Err(ConnectError::HandshakeRejected);
                    }
                    Some(ErrorCode::ProtocolMismatch) => {
                        let data = err
                            .error
                            .data
                            .ok_or(ConnectError::Protocol("-32003 without data"))?;
                        let daemon = serde_json::from_value::<HelloResult>(data)
                            .map_err(|_| ConnectError::Protocol("-32003 data"))?;
                        return Ok(Hello::Mismatch { stream, daemon });
                    }
                    _ => return Err(ConnectError::Rpc(err.error)),
                },
                Err(StreamError::Closed) if in_window => sleep(RETRY_PAUSE).await,
                Err(StreamError::Closed) => return Err(ConnectError::Disconnected),
                Err(StreamError::Invalid) => {
                    return Err(ConnectError::Protocol("unreadable answer"));
                }
                Err(StreamError::Io(e)) => return Err(ConnectError::Io(e)),
            }
        }
    }

    /// Sends `daemon.shutdown` with reason `replace` (C3).
    async fn send_replace(&self, stream: &mut Stream) -> Result<ReplaceOutcome, ConnectError> {
        let params = ShutdownParams {
            reason: ShutdownReason::Replace,
            client_version: self.client_version.clone(),
        };
        match stream.call(method::SHUTDOWN, &params).await {
            Ok(Response::Success(_)) => Ok(ReplaceOutcome::Accepted),
            Ok(Response::Error(err))
                if err.error.error_code() == Some(ErrorCode::ReplaceRefused) =>
            {
                Ok(ReplaceOutcome::Refused)
            }
            Ok(Response::Error(err)) => Err(ConnectError::Rpc(err.error)),
            Err(StreamError::Closed) => Err(ConnectError::Disconnected),
            Err(StreamError::Invalid) => Err(ConnectError::Protocol("unreadable answer")),
            Err(StreamError::Io(e)) => Err(ConnectError::Io(e)),
        }
    }

    /// Waits until the pipe name is gone (K5).
    async fn wait_until_gone(&self) -> Result<(), ConnectError> {
        let start = Instant::now();
        loop {
            match self.open() {
                Err(e) if is_pipe_not_found(&e) => return Ok(()),
                Ok(pipe) => drop(pipe),
                Err(_) => {}
            }
            if start.elapsed() >= REPLACE_WAIT {
                return Err(ConnectError::ReplaceTimedOut);
            }
            sleep(RETRY_PAUSE).await;
        }
    }
}

/// Reads the token file (H2).
fn read_token(path: &Path) -> io::Result<Secret> {
    let text = std::fs::read_to_string(path)?;
    let token = text.trim();
    if token.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the token file is empty",
        ));
    }
    Ok(Secret::new(token.to_owned()))
}

/// Why a [`Stream`] call failed.
enum StreamError {
    Closed,
    Invalid,
    Io(io::Error),
}

/// A connection before the background reader starts: one call at a time.
struct Stream {
    reader: LineReader<ReadHalf<NamedPipeClient>>,
    writer: WriteHalf<NamedPipeClient>,
    next_id: i64,
}

impl Stream {
    fn new(pipe: NamedPipeClient) -> Self {
        let (read, write) = tokio::io::split(pipe);
        Self {
            reader: LineReader::new(read),
            writer: write,
            next_id: 1,
        }
    }

    /// Sends one request and reads lines until its response arrives.
    async fn call<P: Serialize>(
        &mut self,
        method: &str,
        params: &P,
    ) -> Result<Response, StreamError> {
        let id = self.next_id;
        self.next_id += 1;
        let params = serde_json::to_value(params).map_err(|_| StreamError::Invalid)?;
        let request = Request {
            jsonrpc: JsonRpcVersion::V2,
            id: RequestId::Number(id),
            method: method.to_owned(),
            params: Some(params),
        };
        tracing::debug!(dir = "out", method, id, "ipc");
        if let Err(e) = write_message(&mut self.writer, &request).await {
            if !is_gone(&e) {
                return Err(StreamError::Io(e));
            }
            // P2.4 C1: a refusal written before the pipe closed is still there to read.
            return match self.reader.next_line().await {
                Ok(Some(line)) => match parse_incoming(&line) {
                    Some(Incoming::Response(response)) if response.id().is_none() => Ok(response),
                    _ => Err(StreamError::Closed),
                },
                _ => Err(StreamError::Closed),
            };
        }
        loop {
            let line = match self.reader.next_line().await {
                Ok(Some(line)) => line,
                Ok(None) => return Err(StreamError::Closed),
                Err(crate::framing::FrameError::Io(e)) => return Err(StreamError::Io(e)),
                Err(_) => return Err(StreamError::Invalid),
            };
            match parse_incoming(&line) {
                Some(Incoming::Response(response))
                    if response.id() == Some(&RequestId::Number(id)) =>
                {
                    tracing::debug!(dir = "in", method, id, "ipc");
                    return Ok(response);
                }
                Some(Incoming::Response(response)) if response.id().is_none() => {
                    // An error the daemon could not tie to a request.
                    return Ok(response);
                }
                Some(_) => {}
                None => return Err(StreamError::Invalid),
            }
        }
    }
}

fn is_gone(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
    )
}

enum Incoming {
    Response(Response),
    Notification(Notification),
}

/// Classifies one line from the daemon.
fn parse_incoming(line: &str) -> Option<Incoming> {
    let value: Value = serde_json::from_str(line).ok()?;
    let obj = value.as_object()?;
    if obj.contains_key("result") || obj.contains_key("error") {
        serde_json::from_value(value).ok().map(Incoming::Response)
    } else if obj.contains_key("method") && !obj.contains_key("id") {
        serde_json::from_value(value)
            .ok()
            .map(Incoming::Notification)
    } else {
        None
    }
}

type Pending = HashMap<i64, oneshot::Sender<Response>>;

/// State shared by a [`Client`] and its reader task.
#[derive(Debug, Default)]
struct Shared {
    /// `None` once the pipe has closed.
    pending: Mutex<Option<Pending>>,
    /// Incoming notifications, bounded (P1.6 I2), and whether the pipe has closed.
    notes: Mutex<(NotificationQueue, bool)>,
    noted: Notify,
}

/// A handshaken daemon connection: calls and a notification stream (C4); it never reconnects (K29).
#[derive(Debug)]
pub struct Client {
    shared: Arc<Shared>,
    writer: tokio::sync::Mutex<WriteHalf<NamedPipeClient>>,
    next_id: AtomicI64,
    notifications: Option<Notifications>,
    reader: JoinHandle<()>,
    version: BuildVersion,
}

impl Drop for Client {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

impl Client {
    fn start(stream: Stream, client_version: BuildVersion) -> Self {
        let shared = Arc::new(Shared {
            pending: Mutex::new(Some(HashMap::new())),
            ..Shared::default()
        });
        let reader = tokio::spawn(read_loop(stream.reader, Arc::clone(&shared)));
        Self {
            notifications: Some(Notifications(Arc::clone(&shared))),
            shared,
            writer: tokio::sync::Mutex::new(stream.writer),
            next_id: AtomicI64::new(stream.next_id),
            reader,
            version: client_version,
        }
    }

    /// Sends a request and waits for its response.
    /// # Errors
    /// [`CallError::Disconnected`] if the pipe closes first (K29); [`CallError::Rpc`] for an error reply.
    pub async fn request<P, R>(&self, method: &str, params: &P) -> Result<R, CallError>
    where
        P: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let params = serde_json::to_value(params).map_err(|_| CallError::InvalidParams)?;
        if method == method::CHAT_SUBSCRIBE
            && let Some(chat) = params.get("chatId").and_then(Value::as_str)
        {
            // P1.6 C2: dropping that chat's events stops once it is subscribed again.
            self.shared
                .notes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .0
                .resubscribed(chat);
        }
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self
                .shared
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let Some(pending) = guard.as_mut() else {
                return Err(CallError::Disconnected);
            };
            pending.insert(id, tx);
        }
        let request = Request {
            jsonrpc: JsonRpcVersion::V2,
            id: RequestId::Number(id),
            method: method.to_owned(),
            params: Some(params),
        };
        tracing::debug!(dir = "out", method, id, "ipc");
        let written = {
            let mut writer = self.writer.lock().await;
            write_message(&mut *writer, &request).await
        };
        if written.is_err() {
            if let Some(pending) = self
                .shared
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_mut()
            {
                pending.remove(&id);
            }
            return Err(CallError::Disconnected);
        }
        match rx.await.map_err(|_| CallError::Disconnected)? {
            Response::Success(ok) => {
                serde_json::from_value(ok.result).map_err(|_| CallError::InvalidResult)
            }
            Response::Error(err) => Err(CallError::Rpc(err.error)),
        }
    }

    /// Asks the daemon to stop (`daemon.shutdown`, L3), sending this client's build.
    /// # Errors
    /// As [`Client::request`]; a refused replace is [`CallError::Rpc`] with -32005.
    pub async fn shutdown(&self, reason: ShutdownReason) -> Result<(), CallError> {
        let params = ShutdownParams {
            reason,
            client_version: self.version.clone(),
        };
        let _: Value = self.request(method::SHUTDOWN, &params).await?;
        Ok(())
    }

    /// Takes the notification stream. Only the first call returns it.
    pub fn take_notifications(&mut self) -> Option<Notifications> {
        self.notifications.take()
    }

    /// True once the pipe has closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_none()
    }
}

/// Notifications from the daemon, bounded per P1.6 I2. Ends when the pipe closes (K29).
#[derive(Debug)]
pub struct Notifications(Arc<Shared>);

impl Notifications {
    /// The next notification, or `None` once the pipe has closed and everything queued was taken.
    pub async fn next(&mut self) -> Option<Notification> {
        loop {
            let wake = self.0.noted.notified();
            {
                let mut notes = self.0.notes.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(n) = notes.0.pop() {
                    return Some(n);
                }
                if notes.1 {
                    return None;
                }
            }
            wake.await;
        }
    }

    /// The next queued notification, without waiting.
    pub fn try_next(&mut self) -> Option<Notification> {
        self.0
            .notes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .pop()
    }
}

/// Routes lines to waiting calls or the stream; on close, pending calls get `Disconnected` (K29).
async fn read_loop(mut reader: LineReader<ReadHalf<NamedPipeClient>>, shared: Arc<Shared>) {
    while let Ok(Some(line)) = reader.next_line().await {
        match parse_incoming(&line) {
            Some(Incoming::Response(response)) => {
                let Some(RequestId::Number(id)) = response.id().cloned() else {
                    continue;
                };
                tracing::debug!(dir = "in", id, "ipc");
                let waiter = shared
                    .pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_mut()
                    .and_then(|p| p.remove(&id));
                if let Some(waiter) = waiter {
                    let _ = waiter.send(response);
                }
            }
            Some(Incoming::Notification(n)) => {
                tracing::debug!(dir = "in", method = n.method.as_str(), "ipc");
                shared
                    .notes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
                    .push(n);
                shared.noted.notify_one();
            }
            None => {}
        }
    }
    // Dropping the senders fails every pending call with Disconnected.
    shared
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    shared
        .notes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .1 = true;
    shared.noted.notify_one();
}
