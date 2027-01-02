//! The thin relay between the window and the daemon (P1.6 A1 to A9, S9 to S11, C3, C23, C24, C26, C27).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::pictures::{self, PictureSets};
use serde::Serialize;
use serde_json::{Value, json};
use svapna_ipc::{
    CallError, Client, ConnectError, ConnectNotice, Connection, NotificationQueue, Notifications,
};
use svapna_protocol::{
    ChatListParams, ChatListResult, ChatState, ErrorObject, HelloResult, InvalidParamsReason,
    Notification, ProviderId, ProviderSetKeyParams, Secret, ShutdownReason, WindowOpenParams,
    WindowOpenResult, method,
};
use tokio::sync::mpsc;

/// A boxed future, so the injectable parts stay object-safe.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The only methods `daemon_request` forwards (A2, P2.6 L1, P2.8 A2, O1 P7, O6 P8, O7 P6, O9 RW4, M4 WT5, V2.5 D9 E4, b8 WA1).
pub const ALLOWED_METHODS: [&str; 113] = [
    method::PROJECT_RESOLVE,
    method::PROJECT_ANSWER,
    method::CHAT_CREATE,
    method::CHAT_SEND,
    method::CHAT_LIST,
    method::CHAT_CANCEL,
    method::CHAT_SUBSCRIBE,
    method::CHAT_UNSUBSCRIBE,
    method::CHAT_RESUME,
    method::CHAT_QUEUE,
    method::CHAT_UNQUEUE,
    method::CHAT_TOOL_RESULT,
    method::CHAT_FIND,
    method::CHAT_SEARCH,
    method::CHAT_STOP_SEARCH,
    method::CHAT_FILES,
    method::CHAT_DELETE,
    method::CHAT_DELETE_PREVIEW,
    method::CHAT_SET_MODE,
    method::CHAT_SET_MODEL,
    method::CHAT_SET_THINKING_LEVEL,
    method::MODELS_SET,
    method::CHAT_RENAME,
    method::PERMISSION_ANSWER,
    method::RULES_LIST,
    method::RULES_ADD,
    method::RULES_REMOVE,
    method::RULES_ACKNOWLEDGE,
    method::TOOL_SERVERS_LIST,
    method::TOOL_SERVERS_ADD,
    method::TOOL_SERVERS_EDIT,
    method::TOOL_SERVERS_SET_ON,
    method::TOOL_SERVERS_REMOVE,
    method::TOOL_SERVERS_ACCEPT_CHANGE,
    method::TOOL_SERVERS_PUT_BACK,
    method::TOOL_SERVERS_REFRESH,
    method::TOOL_SERVERS_TOOLS,
    method::TASK_MARK_DONE,
    method::TASK_CLOSE,
    method::TASK_DISCARD,
    method::TASK_BRING_BACK,
    method::CHAT_MOVE_BRANCH,
    method::GATE_ANSWER,
    method::PLAN_ACCEPT,
    method::REVIEW_ANSWER,
    method::REVIEW_DIFF,
    method::TASK_CHANGES,
    method::TASK_DIFF,
    method::PROVIDER_HAS_KEY,
    method::PROVIDER_REMOVE_KEY,
    method::AUTO_NOTICE_ACKNOWLEDGE,
    method::PERMISSION_SCRIPT_TEXT,
    method::PROJECT_CONFIG_GET,
    method::PROJECT_CONFIG_SET,
    method::PROJECT_CONFIG_ACKNOWLEDGE,
    method::ONBOARDING_START,
    method::MEMORY_GET_STATUS,
    method::MEMORY_SCOPES,
    method::MEMORY_GRAPH,
    method::MEMORY_NODE,
    method::MEMORY_HISTORY,
    method::MEMORY_VERSION,
    method::MEMORY_DELETED,
    method::MEMORY_OUTSIDE_CHANGE,
    method::MEMORY_OUTSIDE_FILE,
    method::MEMORY_CHECK_OUTSIDE,
    method::MEMORY_CREATE,
    method::MEMORY_EDIT,
    method::MEMORY_PIN,
    method::MEMORY_RELINK,
    method::MEMORY_GROUP,
    method::MEMORY_DELETE_PREVIEW,
    method::MEMORY_DELETE,
    method::MEMORY_RESTORE_PREVIEW,
    method::MEMORY_RESTORE,
    method::MEMORY_ACKNOWLEDGE,
    method::MEMORY_REVERT,
    method::MEMORY_START_FRESH,
    method::MEMORY_RECHECK,
    method::MEMORY_CHECK_CODE_REFS,
    method::MEMORY_CANCEL_CHECK,
    method::MEMORY_HEAD,
    method::MEMORY_COUNTS,
    method::MEMORY_CHAT_NOTICES,
    method::PENDING_ADD,
    method::PENDING_LIST,
    method::PENDING_DROP,
    method::PROJECT_SET_PREFERENCES,
    method::PROJECT_PREFERENCES,
    method::DREAM_NOW,
    method::DREAM_STATUS,
    method::DREAM_NOTES,
    method::DREAM_RUNS,
    method::DREAM_RUN,
    method::DREAM_ITEMS,
    method::DREAM_MEMORY,
    method::DREAM_MARKS,
    method::DREAM_REPORT,
    method::DREAM_NOTE_SEEN,
    method::DREAM_ACCEPT,
    method::DREAM_REJECT,
    method::DREAM_UNDO_PREVIEW,
    method::DREAM_UNDO,
    method::DREAM_DROP_REJECTION,
    method::DREAM_STOP,
    method::DREAM_START_FRESH,
    method::DREAM_CONSENT,
    method::DREAM_SETTINGS,
    method::DREAM_SET_SETTINGS,
    method::CHAT_ADD_PICTURE,
    method::CHAT_DROP_PICTURE,
    method::CHAT_DELETE_PICTURE,
    method::CHAT_PICTURE,
];

/// How long the pipe may stay absent after a drop before the daemon-died card (S10).
pub const DIED_GRACE: Duration = Duration::from_secs(10);
const FIRST_BACKOFF: Duration = Duration::from_millis(100);
const MAX_BACKOFF: Duration = Duration::from_secs(5);
const BATCH_MAX: usize = 1_024;
/// The notice for an older busy daemon used as is (S11).
const OLDER_DAEMON_BUSY: &str = "olderDaemonBusy";
/// The notice for a daemon started without job-object breakaway, which closes with the app (P1.6 F2).
const DAEMON_CLOSES_WITH_APP: &str = "daemonClosesWithApp";

/// Starts or reaches the daemon (I1, I3, P1.1 C1).
pub trait Connector: Send + Sync {
    /// `connect_or_start`.
    fn connect_or_start(&self) -> BoxFuture<'_, Result<Connection, ConnectError>>;
    /// `connect_existing`.
    fn connect_existing(&self) -> BoxFuture<'_, Result<Connection, ConnectError>>;
    /// `quit_mismatched`.
    fn quit_mismatched(&self) -> BoxFuture<'_, Result<HelloResult, ConnectError>>;
}

/// The relay's clock, for the reconnect back-off and the died grace.
pub trait Clock: Send + Sync {
    /// Time since a fixed origin.
    fn now(&self) -> Duration;
    /// Completes after `duration`.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()>;
}

/// Native dialogs, run in Rust (A2, A6).
pub trait Dialogs: Send + Sync {
    /// A confirmation; true when the user confirms.
    fn confirm(&self, title: String, message: String) -> BoxFuture<'_, bool>;
    /// The folder picker; the picked folder, if any.
    fn pick_folder(&self) -> BoxFuture<'_, Option<String>>;
    /// The dialog for pictures; none when it was cancelled.
    fn pick_pictures(&self) -> BoxFuture<'_, Vec<PathBuf>>;
}

/// Opens links and the diagnostics log outside the window (A5, A2).
#[expect(
    clippy::missing_errors_doc,
    reason = "failures are the system's own open errors"
)]
pub trait Opener: Send + Sync {
    /// Opens a checked http(s) URL in the system browser.
    fn open_url(&self, url: &str) -> std::io::Result<()>;
    /// Opens a file with its default handler.
    fn open_path(&self, path: &std::path::Path) -> std::io::Result<()>;
}

/// The waiting notification's parts (A4 W1, W2): the main window's focus and the system notifier.
pub trait Notifier: Send + Sync {
    /// Whether the main window is focused; minimised or hidden counts as not focused.
    fn focused(&self) -> bool;
    /// Shows one notification; `number` comes back with a click on it.
    fn show(&self, number: i32, title: &str, body: &str);
}

/// The waiting notification's fixed title (A4 W4, X6).
pub const WAITING_TITLE: &str = "svapna is waiting for you";
/// The waiting notification's fixed body (A4 W4, X6).
pub const WAITING_BODY: &str = "An Auto task needs your answer.";

/// `notify_waiting` (A4 W2, W3, W4): one notification per pending ask id, however many windows ask, never while the window is focused.
pub struct WaitingNotice {
    notifier: Arc<dyn Notifier>,
    seen: Mutex<HashSet<String>>,
    shown: Mutex<HashMap<i32, String>>,
}

impl WaitingNotice {
    /// A notice built on its notifier.
    #[must_use]
    pub fn new(notifier: Arc<dyn Notifier>) -> Self {
        Self {
            notifier,
            seen: Mutex::new(HashSet::new()),
            shown: Mutex::new(HashMap::new()),
        }
    }

    /// Shows W4's fixed text for an id not asked before while the window isn't focused; true when shown.
    pub fn notify(&self, pending_ask_id: &str) -> bool {
        let first = self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(pending_ask_id.to_owned());
        if !first || self.notifier.focused() {
            return false;
        }
        let number = {
            let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
            let number = i32::try_from(shown.len()).map_or(i32::MAX, |n| n.saturating_add(1));
            shown.insert(number, pending_ask_id.to_owned());
            number
        };
        self.notifier.show(number, WAITING_TITLE, WAITING_BODY);
        true
    }

    /// A click on notification `number` (A4 W4): the pending ask id it was shown for, if this notice showed it.
    pub fn clicked(&self, number: i32) -> Option<String> {
        self.shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&number)
            .cloned()
    }
}

/// Where batches go: the window's Channel, or a test's sink (A3, C26). False when it is gone.
pub trait EventSink: Send + Sync {
    /// Sends one batch `{ batchId, items }`.
    fn send(&self, batch: Value) -> bool;
}

/// Everything the relay is built from.
pub struct RelayParts {
    /// Reaches the daemon.
    pub connector: Arc<dyn Connector>,
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// Native dialogs.
    pub dialogs: Arc<dyn Dialogs>,
    /// The opener.
    pub opener: Arc<dyn Opener>,
    /// The resolved data folder, and whether it is the default one (S12).
    pub data_folder: (PathBuf, bool),
    /// The daemon's diagnostics log (S10).
    pub daemon_log: PathBuf,
}

/// An error answered to the window: a daemon error as is, or the relay's own.
#[derive(Debug, Clone, Serialize)]
pub struct RelayError {
    /// The JSON-RPC style code.
    pub code: i32,
    /// Fixed text, never params.
    pub message: String,
    /// Extra data, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RelayError {
    fn relay(code: i32, message: &str, tag: &str) -> Self {
        Self {
            code,
            message: message.to_owned(),
            data: Some(json!({ "relay": tag })),
        }
    }

    /// The refusal of a method outside the allow-list (A2, C26).
    #[must_use]
    pub fn not_allowed() -> Self {
        Self {
            code: -32601,
            message: "method not allowed".to_owned(),
            data: None,
        }
    }

    fn disconnected() -> Self {
        Self::relay(-32603, "disconnected", "disconnected")
    }

    fn unavailable() -> Self {
        Self::relay(-32600, "not available now", "unavailable")
    }

    fn refused_picture(reason: InvalidParamsReason) -> Self {
        Self {
            code: -32602,
            message: "invalid params".to_owned(),
            data: Some(json!({ "reason": reason })),
        }
    }

    fn from_call(e: CallError) -> Self {
        match e {
            CallError::Rpc(ErrorObject {
                code,
                message,
                data,
            }) => Self {
                code,
                message,
                data,
            },
            CallError::Disconnected => Self::disconnected(),
            CallError::InvalidParams => Self::relay(-32602, "invalid params", "invalidParams"),
            CallError::InvalidResult => Self::relay(-32603, "invalid result", "invalidResult"),
        }
    }
}

/// How a Quit daemon request ended (A6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitOutcome {
    /// The daemon was told to quit; the app closes.
    Quit,
    /// The user cancelled the confirmation.
    Cancelled,
    /// Not connected, or a card is showing (C24).
    Unavailable,
}

enum Command {
    Restart,
    #[cfg_attr(
        not(feature = "test-seam"),
        expect(dead_code, reason = "only the test build drops connections")
    )]
    Drop,
}

enum Phase {
    Start,
    Serve(Connection),
    Reconnect,
    Wait,
    Exit,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent fact about the connection or the batches"
)]
struct State {
    connection: Value,
    connected: bool,
    client: Option<Arc<Client>>,
    daemon: Option<HelloResult>,
    notice: Option<&'static str>,
    closes_with_app: bool,
    config_warning: Option<Value>,
    usage: Option<Value>,
    memory: Option<Value>,
    last_error: Option<ConnectError>,
    queue: NotificationQueue,
    connection_pending: bool,
    sink: Option<Arc<dyn EventSink>>,
    in_flight: Option<u64>,
    next_batch: u64,
    first_batch: bool,
    quitting: bool,
    clicked: Option<String>,
    drag: Option<bool>,
    close_held: bool,
    dropped: Option<Dropped>,
    pictures: PictureSets,
    drops: u64,
}

impl State {
    /// The status line's notices, most important first (S11, P1.6 F2).
    fn notices(&self) -> Vec<&'static str> {
        self.notice
            .into_iter()
            .chain(self.closes_with_app.then_some(DAEMON_CLOSES_WITH_APP))
            .collect()
    }
}

/// The relay: one daemon connection for the window, no chat state (A1).
pub struct Relay {
    parts: RelayParts,
    state: Mutex<State>,
    commands: mpsc::UnboundedSender<Command>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<Command>>>,
    connected_tx: tokio::sync::watch::Sender<bool>,
}

fn error_kind(e: &ConnectError) -> &'static str {
    match e {
        ConnectError::Home(_) => "home",
        ConnectError::PipeOwnerRefused(_) => "pipeOwnerRefused",
        ConnectError::DaemonBinaryMissing(_) => "daemonBinaryMissing",
        ConnectError::SpawnFailed(_) => "spawnFailed",
        ConnectError::ConnectTimedOut => "connectTimedOut",
        ConnectError::TokenUnreadable(_) => "tokenUnreadable",
        ConnectError::HandshakeRejected => "handshakeRejected",
        ConnectError::HandshakeTimedOut => "handshakeTimedOut",
        ConnectError::NewerDaemonIncompatible { .. } => "newerDaemonIncompatible",
        ConnectError::OlderDaemonBusyIncompatible { .. } => "olderDaemonBusyIncompatible",
        ConnectError::IncompatibleDaemon { .. } => "incompatibleDaemon",
        ConnectError::ReplaceTimedOut => "replaceTimedOut",
        ConnectError::VersionMismatchAfterReplace { .. } => "versionMismatchAfterReplace",
        ConnectError::InvalidVersion => "invalidVersion",
        ConnectError::Rpc(_) => "rpc",
        ConnectError::Protocol(_) => "protocol",
        ConnectError::Disconnected => "disconnected",
        ConnectError::Io(_) => "io",
        ConnectError::NotRunning => "notRunning",
        ConnectError::ReplaceNeeded { .. } => "replaceNeeded",
        ConnectError::CallerRefused => "callerRefused",
    }
}

fn error_daemon(e: &ConnectError) -> Option<&HelloResult> {
    match e {
        ConnectError::NewerDaemonIncompatible { daemon }
        | ConnectError::OlderDaemonBusyIncompatible { daemon }
        | ConnectError::IncompatibleDaemon { daemon }
        | ConnectError::VersionMismatchAfterReplace { daemon }
        | ConnectError::ReplaceNeeded { daemon } => Some(daemon),
        _ => None,
    }
}

/// How long a dropped folder has to answer (B1 DR5).
pub const DROP_CHECK: Duration = Duration::from_secs(3);

/// What a drop brought.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    /// One folder (B1 DR1).
    Folder(String),
    /// Files alone (b8 IN3).
    Files(Vec<PathBuf>),
    /// Anything else (B1 DR2).
    Other,
}

enum Dropped {
    Folder(String),
    Pictures(Value),
    Other,
    Slow,
}

/// The path's text, unless it names a device or depends on where svapna runs (B1 DR5).
fn plain_path(path: &std::path::Path) -> Option<&str> {
    let text = path.to_str()?;
    let same = text.replace('/', r"\");
    let is_device = same.starts_with(r"\\.\") || same.starts_with(r"\\?\");
    (!is_device && path.is_absolute()).then_some(text)
}

/// The folder a drop brought: exactly one path, and a folder; a device path is refused unread (B1 DR2, DR5).
#[must_use]
pub fn dropped_folder(paths: &[PathBuf]) -> Option<String> {
    let [path] = paths else {
        return None;
    };
    let text = plain_path(path)?;
    path.is_dir().then(|| text.to_owned())
}

/// What the dropped paths are: one folder, files alone, or something svapna doesn't take (B1 DR2, b8 IN3).
#[must_use]
pub fn what_dropped(paths: Vec<PathBuf>) -> Found {
    if let Some(folder) = dropped_folder(&paths) {
        return Found::Folder(folder);
    }
    let is_file = |path: &PathBuf| plain_path(path).is_some() && path.is_file();
    if !paths.is_empty() && paths.iter().all(is_file) {
        return Found::Files(paths);
    }
    Found::Other
}

fn notification_item(n: &Notification) -> Value {
    json!({ "kind": "notification", "method": n.method, "params": n.params })
}

#[expect(
    clippy::missing_errors_doc,
    reason = "errors are RelayError, answered to the window as is"
)]
impl Relay {
    /// A relay built from its parts (C26); call [`Relay::run`] once to connect.
    #[must_use]
    pub fn new(parts: RelayParts) -> Arc<Self> {
        let (commands, receiver) = mpsc::unbounded_channel();
        Arc::new(Self {
            parts,
            state: Mutex::new(State {
                connection: json!({ "kind": "connection", "state": "connecting", "detail": null }),
                connected: false,
                client: None,
                daemon: None,
                notice: None,
                closes_with_app: false,
                config_warning: None,
                usage: None,
                memory: None,
                last_error: None,
                queue: NotificationQueue::default(),
                connection_pending: false,
                sink: None,
                in_flight: None,
                next_batch: 1,
                first_batch: false,
                quitting: false,
                clicked: None,
                drag: None,
                close_held: false,
                dropped: None,
                pictures: PictureSets::default(),
                drops: 0,
            }),
            commands,
            receiver: Mutex::new(Some(receiver)),
            connected_tx: tokio::sync::watch::Sender::new(false),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_connection(&self, state: &str, detail: &Value) {
        {
            let mut st = self.lock();
            st.connected = state == "connected";
            st.connection = json!({ "kind": "connection", "state": state, "detail": detail });
            st.connection_pending = true;
        }
        self.connected_tx.send_replace(state == "connected");
        tracing::info!(state, "connection");
        self.flush();
    }

    fn fail(&self, e: ConnectError) {
        tracing::warn!(error = error_kind(&e), "connection error");
        let detail = json!({
            "error": error_kind(&e),
            "message": e.to_string(),
            "daemon": error_daemon(&e),
        });
        self.lock().last_error = Some(e);
        self.set_connection("error", &detail);
    }

    /// Sends the next batch if a sink is attached and none is in flight (C3, C27).
    fn flush(&self) {
        let ready = {
            let mut st = self.lock();
            let Some(sink) = st.sink.clone() else {
                return;
            };
            if st.in_flight.is_some() {
                return;
            }
            let mut items = Vec::new();
            if st.first_batch {
                st.first_batch = false;
                st.connection_pending = false;
                items.push(st.connection.clone());
                if let Some(usage) = &st.usage {
                    items.push(json!({ "kind": "notification", "method": method::USAGE_TOTALS, "params": usage }));
                }
                if let Some(memory) = &st.memory {
                    items.push(json!({ "kind": "notification", "method": method::MEMORY_STATUS, "params": memory }));
                }
                if let Some(warning) = &st.config_warning {
                    items.push(json!({ "kind": "notification", "method": method::CONFIG_WARNING, "params": warning }));
                }
            } else if st.connection_pending {
                st.connection_pending = false;
                items.push(st.connection.clone());
            }
            if let Some(id) = st.clicked.take() {
                items.push(json!({ "kind": "waitingClicked", "pendingAskId": id }));
            }
            if let Some(over) = st.drag.take() {
                items.push(json!({ "kind": "folderDrag", "over": over }));
            }
            if std::mem::take(&mut st.close_held) {
                items.push(json!({ "kind": "closeHeld" }));
            }
            if let Some(dropped) = st.dropped.take() {
                let folder = |path: Option<String>, slow: bool| json!({ "kind": "folderDropped", "path": path, "slow": slow });
                items.push(match dropped {
                    Dropped::Folder(path) => folder(Some(path), false),
                    Dropped::Pictures(set) => json!({ "kind": "picturesDropped", "set": set }),
                    Dropped::Other => folder(None, false),
                    Dropped::Slow => folder(None, true),
                });
            }
            while items.len() < BATCH_MAX {
                let Some(n) = st.queue.pop() else {
                    break;
                };
                items.push(notification_item(&n));
            }
            if items.is_empty() {
                return;
            }
            let id = st.next_batch;
            st.next_batch += 1;
            st.in_flight = Some(id);
            (sink, json!({ "batchId": id, "items": items }))
        };
        let (sink, batch) = ready;
        if !sink.send(batch) {
            let mut st = self.lock();
            if st.sink.as_ref().is_some_and(|s| Arc::ptr_eq(s, &sink)) {
                st.sink = None;
                st.in_flight = None;
            }
        }
    }

    fn on_notification(&self, n: Notification) {
        {
            let mut st = self.lock();
            match n.method.as_str() {
                method::USAGE_TOTALS => st.usage.clone_from(&n.params),
                method::MEMORY_STATUS => st.memory.clone_from(&n.params),
                method::CONFIG_WARNING => st.config_warning.clone_from(&n.params),
                _ => {}
            }
            st.queue.push(n);
        }
        self.flush();
    }

    /// `attach_events`: a later sink replaces the earlier one; the first batch carries the current state (A2, C27).
    pub fn attach(&self, sink: Arc<dyn EventSink>) {
        {
            let mut st = self.lock();
            st.sink = Some(sink);
            st.in_flight = None;
            st.first_batch = true;
        }
        self.flush();
    }

    /// A4 W4: a click on the waiting notification for `pending_ask_id`; the window opens that chat as Ctrl+J does, the latest click only.
    pub fn waiting_clicked(&self, pending_ask_id: String) {
        self.lock().clicked = Some(pending_ask_id);
        self.flush();
    }

    /// Something is dragged over the window, or no longer (B1 DR3, DR5).
    pub fn folder_drag(&self, over: bool) {
        self.lock().drag = Some(over);
        self.flush();
    }

    /// The window was asked to close while the page has notes that weren't sent (b4 NT4).
    pub fn close_held(&self) {
        self.lock().close_held = true;
        self.flush();
    }

    /// A drop on the window: `check` runs off its thread and has [`DROP_CHECK`] to answer; only the latest drop counts (B1 DR5).
    pub async fn folder_dropped(&self, check: impl FnOnce() -> Found + Send + 'static) {
        let drop = {
            let mut st = self.lock();
            st.drops += 1;
            st.drops
        };
        let answer = tokio::task::spawn_blocking(check);
        let found = tokio::select! {
            found = answer => Some(found.unwrap_or(Found::Other)),
            () = self.parts.clock.sleep(DROP_CHECK) => None,
        };
        {
            let mut st = self.lock();
            if st.drops != drop {
                return;
            }
            st.dropped = Some(match found {
                Some(Found::Folder(path)) => Dropped::Folder(path),
                Some(Found::Files(paths)) => Dropped::Pictures(st.pictures.keep(paths)),
                Some(Found::Other) => Dropped::Other,
                None => Dropped::Slow,
            });
        }
        self.flush();
    }

    /// `ack_events`: the window applied a batch; the next may go (C3).
    pub fn ack(&self, batch_id: u64) {
        {
            let mut st = self.lock();
            if st.in_flight != Some(batch_id) {
                return;
            }
            st.in_flight = None;
        }
        self.flush();
    }

    /// `daemon_request`: forwards an allow-listed method and answers the daemon's result or error as is (A2, A8).
    pub async fn request(&self, method_name: &str, params: Value) -> Result<Value, RelayError> {
        if !ALLOWED_METHODS.contains(&method_name) {
            tracing::warn!(method = method_name, "request refused");
            return Err(RelayError::not_allowed());
        }
        if method_name == method::CHAT_SUBSCRIBE
            && let Some(chat) = params.get("chatId").and_then(Value::as_str)
        {
            self.lock().queue.resubscribed(chat);
        }
        let client = self.lock().client.clone();
        let Some(client) = client else {
            tracing::info!(method = method_name, outcome = "disconnected", "request");
            return Err(RelayError::disconnected());
        };
        let outcome = client
            .request::<Value, Value>(method_name, &params)
            .await
            .map_err(RelayError::from_call);
        match &outcome {
            Ok(_) => tracing::info!(method = method_name, outcome = "ok", "request"),
            Err(e) => tracing::info!(method = method_name, outcome = e.code, "request"),
        }
        outcome
    }

    /// `set_key`: the key arrives already wrapped in a `Secret` and goes only to `provider.setKey` (A2, N3).
    pub async fn set_key(&self, provider: ProviderId, key: Secret) -> Result<Value, RelayError> {
        let client = self.lock().client.clone();
        let Some(client) = client else {
            return Err(RelayError::disconnected());
        };
        let params = ProviderSetKeyParams { provider, key };
        let outcome = client
            .request::<ProviderSetKeyParams, Value>(method::PROVIDER_SET_KEY, &params)
            .await
            .map_err(RelayError::from_call);
        drop(params);
        match &outcome {
            Ok(_) => tracing::info!(method = method::PROVIDER_SET_KEY, outcome = "ok", "request"),
            Err(e) => tracing::info!(
                method = method::PROVIDER_SET_KEY,
                outcome = e.code,
                "request"
            ),
        }
        outcome
    }

    /// `daemon_status` (A2).
    pub fn status(&self) -> Value {
        let st = self.lock();
        let (path, is_default) = &self.parts.data_folder;
        json!({
            "connection": { "state": st.connection["state"], "detail": st.connection["detail"] },
            "daemon": st.daemon,
            "dataFolder": { "path": path.display().to_string(), "isDefault": is_default },
            "configWarning": st.config_warning,
            "usage": st.usage,
            "notices": st.notices(),
        })
    }

    /// `daemon_restart`: `connect_or_start` again, unless connected (S10, S11, C24).
    pub fn restart(&self) -> Value {
        if !self.lock().connected {
            let _ = self.commands.send(Command::Restart);
        }
        self.status()
    }

    /// `quit_old_daemon`: with K4's card showing, a native confirmation naming the running answers, then I3 and a fresh start (A6, C24).
    pub async fn quit_old_daemon(&self) -> Result<Value, RelayError> {
        let running = {
            let st = self.lock();
            match (&st.last_error, st.connected) {
                (Some(ConnectError::OlderDaemonBusyIncompatible { daemon }), false) => {
                    daemon.running_tasks
                }
                _ => return Err(RelayError::unavailable()),
            }
        };
        let confirmed = self
            .parts
            .dialogs
            .confirm(
                "Quit the old svapna daemon?".to_owned(),
                format!("Quitting stops {running} running answers in the older svapna daemon."),
            )
            .await;
        if !confirmed {
            return Ok(self.status());
        }
        match self.parts.connector.quit_mismatched().await {
            Ok(_) => {
                tracing::info!("old daemon quit");
                let _ = self.commands.send(Command::Restart);
                Ok(self.status())
            }
            Err(e) => {
                let code = error_kind(&e);
                self.fail(e);
                Err(RelayError::relay(
                    -32603,
                    "the old daemon could not be quit",
                    code,
                ))
            }
        }
    }

    /// Quit daemon from the native menu: a confirmation when answers run, then `daemon.shutdown { userQuit }` (A6, PQ1, C24).
    pub async fn quit_daemon(&self) -> QuitOutcome {
        let client = {
            let st = self.lock();
            if !st.connected {
                return QuitOutcome::Unavailable;
            }
            st.client.clone()
        };
        let Some(client) = client else {
            return QuitOutcome::Unavailable;
        };
        let running = client
            .request::<ChatListParams, ChatListResult>(method::CHAT_LIST, &ChatListParams {})
            .await
            .map_or(0, |list| {
                list.chats
                    .iter()
                    .filter(|c| matches!(c.state, ChatState::Running | ChatState::Interrupted))
                    .count()
            });
        if running > 0 {
            let noun = if running == 1 { "answer" } else { "answers" };
            let confirmed = self
                .parts
                .dialogs
                .confirm(
                    "Quit svapna's daemon?".to_owned(),
                    format!("Quitting stops {running} running {noun}."),
                )
                .await;
            if !confirmed {
                return QuitOutcome::Cancelled;
            }
        }
        self.lock().quitting = true;
        if let Err(e) = client.shutdown(ShutdownReason::UserQuit).await {
            tracing::warn!(error = %e, "daemon.shutdown failed");
        }
        tracing::info!(method = method::SHUTDOWN, outcome = "sent", "request");
        QuitOutcome::Quit
    }

    /// Waits until the connected flag differs from `last`, and returns it (C24's menu state).
    pub async fn wait_connected_change(&self, last: bool) -> bool {
        let mut rx = self.connected_tx.subscribe();
        rx.wait_for(|now| *now != last)
            .await
            .map_or(last, |now| *now)
    }

    /// Whether Quit daemon may be offered now (C24).
    #[must_use]
    pub fn quit_available(&self) -> bool {
        self.lock().connected
    }

    /// `open_url`: only http and https go to the system browser (A5).
    pub fn open_url(&self, url: &str) -> Result<(), RelayError> {
        let refused = || {
            tracing::warn!("open_url refused");
            RelayError::relay(-32602, "only http and https links open", "refused")
        };
        let parsed = tauri::Url::parse(url).map_err(|_| refused())?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err(refused());
        }
        self.parts
            .opener
            .open_url(parsed.as_str())
            .map_err(|_| RelayError::relay(-32603, "the link could not be opened", "openFailed"))
    }

    /// `open_diagnostics_log` (S10).
    pub fn open_diagnostics_log(&self) -> Result<(), RelayError> {
        self.parts
            .opener
            .open_path(&self.parts.daemon_log)
            .map_err(|_| RelayError::relay(-32603, "the log could not be opened", "openFailed"))
    }

    /// `pick_folder` (A2, S3).
    pub async fn pick_folder(&self) -> Option<String> {
        self.parts.dialogs.pick_folder().await
    }

    /// `pick_pictures`: the picked files as a drop's would come (b8 IN1).
    pub async fn pick_pictures(&self) -> Option<Value> {
        let paths = self.parts.dialogs.pick_pictures().await;
        (!paths.is_empty()).then(|| self.lock().pictures.keep(paths))
    }

    /// `add_dropped_picture`: reads one file of a drop or a dialog and hands it to the daemon (b8 IN3, WA1).
    pub async fn add_dropped_picture(
        &self,
        token: u64,
        index: usize,
        chat_id: &str,
    ) -> Result<Value, RelayError> {
        let path = {
            let mut st = self.lock();
            if st.client.is_none() {
                return Err(RelayError::disconnected());
            }
            st.pictures.take(token, index)
        };
        let Some(path) = path else {
            return Err(RelayError::relay(-32602, "no such picture", "noPicture"));
        };
        let reading = tokio::task::spawn_blocking(move || pictures::read(&path));
        let data = tokio::select! {
            read = reading => read.unwrap_or(Err(InvalidParamsReason::PictureUnreadable)),
            () = self.parts.clock.sleep(pictures::READ_LIMIT) => Err(InvalidParamsReason::PictureTooSlow),
        };
        let data = data.map_err(RelayError::refused_picture)?;
        let params = json!({ "chatId": chat_id, "data": data });
        self.request(method::CHAT_ADD_PICTURE, params).await
    }

    /// Test-only: drops the daemon connection as a broken pipe would (C26).
    #[cfg(feature = "test-seam")]
    pub fn drop_connection(&self) {
        let _ = self.commands.send(Command::Drop);
    }

    /// Connects, serves, reconnects and waits for Restart until the app ends (S9 to S11, C23); call once.
    pub async fn run(self: Arc<Self>) {
        let Some(mut commands) = self
            .receiver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        else {
            return;
        };
        let mut phase = Phase::Start;
        loop {
            phase = match phase {
                Phase::Start => {
                    self.lock().closes_with_app = false;
                    self.set_connection("connecting", &Value::Null);
                    match self.parts.connector.connect_or_start().await {
                        Ok(c) => Phase::Serve(c),
                        Err(e) => {
                            self.fail(e);
                            Phase::Wait
                        }
                    }
                }
                Phase::Serve(c) => self.serve(c, &mut commands).await,
                Phase::Reconnect => self.reconnect().await,
                Phase::Wait => loop {
                    match commands.recv().await {
                        Some(Command::Restart) => break Phase::Start,
                        Some(Command::Drop) => {}
                        None => break Phase::Exit,
                    }
                },
                Phase::Exit => return,
            };
        }
    }

    async fn serve(
        self: &Arc<Self>,
        connection: Connection,
        commands: &mut mpsc::UnboundedReceiver<Command>,
    ) -> Phase {
        let Connection {
            mut client,
            daemon,
            notice,
            breakaway_refused,
        } = connection;
        let notes = client.take_notifications();
        let client = Arc::new(client);
        if breakaway_refused {
            tracing::warn!(
                "breakaway from the job object was refused, so the daemon will close with the app"
            );
        }
        let notice = {
            let mut st = self.lock();
            st.client = Some(Arc::clone(&client));
            st.daemon = Some(daemon.clone());
            st.notice = notice.map(|ConnectNotice::OlderDaemonBusy| OLDER_DAEMON_BUSY);
            st.closes_with_app |= breakaway_refused;
            st.last_error = None;
            st.notices().first().copied()
        };
        self.set_connection("connected", &json!({ "daemon": daemon, "notice": notice }));
        let window = Arc::clone(&client);
        tokio::spawn(async move {
            let said =
                window.request::<_, WindowOpenResult>(method::WINDOW_OPEN, &WindowOpenParams {});
            if let Err(error) = said.await {
                tracing::warn!(%error, "the daemon wasn't told that the window is open");
            }
        });
        let (done_tx, mut done_rx) = tokio::sync::oneshot::channel::<()>();
        let pump = tokio::spawn(Arc::clone(self).pump(notes, done_tx));
        loop {
            tokio::select! {
                _ = &mut done_rx => break,
                command = commands.recv() => match command {
                    Some(Command::Drop) => {
                        pump.abort();
                        break;
                    }
                    Some(Command::Restart) => {}
                    None => {
                        pump.abort();
                        return Phase::Exit;
                    }
                },
            }
        }
        {
            let mut st = self.lock();
            st.client = None;
            st.connected = false;
        }
        drop(client);
        if self.lock().quitting {
            self.set_connection("quit", &Value::Null);
            return Phase::Exit;
        }
        Phase::Reconnect
    }

    async fn pump(
        self: Arc<Self>,
        notes: Option<Notifications>,
        done: tokio::sync::oneshot::Sender<()>,
    ) {
        if let Some(mut notes) = notes {
            while let Some(n) = notes.next().await {
                self.on_notification(n);
            }
        }
        let _ = done.send(());
    }

    /// S9, S10, C23: `connect_existing` with back-off; no daemon or a plain pipe error past the grace is the died card, anything else S11's card.
    async fn reconnect(&self) -> Phase {
        self.set_connection("reconnecting", &Value::Null);
        let dropped = self.parts.clock.now();
        let mut backoff = FIRST_BACKOFF;
        loop {
            match self.parts.connector.connect_existing().await {
                Ok(c) => return Phase::Serve(c),
                Err(
                    e @ (ConnectError::NotRunning
                    | ConnectError::Io(_)
                    | ConnectError::Disconnected),
                ) => {
                    if !matches!(e, ConnectError::NotRunning) {
                        tracing::warn!(error = %e, "reconnect attempt failed");
                    }
                    if self.parts.clock.now().saturating_sub(dropped) >= DIED_GRACE {
                        self.set_connection("died", &Value::Null);
                        return Phase::Wait;
                    }
                }
                Err(e) => {
                    self.fail(e);
                    return Phase::Wait;
                }
            }
            self.parts.clock.sleep(backoff).await;
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    }
}
