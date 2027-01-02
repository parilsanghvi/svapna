//! The svapna desktop app: a thin relay to the daemon (P1.6 A1 to A9) and the window it serves.

pub mod hold;
pub mod pictures;
pub mod relay;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hold::{CloseHold, HoldClose};
use relay::{
    BoxFuture, Clock, Connector, Dialogs, EventSink, Notifier, Opener, QuitOutcome, Relay,
    RelayError, RelayParts, WaitingNotice,
};
use serde_json::Value;
use svapna_ipc::{ClientConfig, ConnectError, Connection};
use svapna_protocol::{BuildVersion, HelloResult, ProviderId, Secret};
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::webview::NewWindowResponse;
use tauri::{
    AppHandle, DragDropEvent, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

/// The window commands, the only ones the window may call (A2, A4); `build.rs` declares the same list.
pub const COMMANDS: [&str; 14] = [
    "daemon_request",
    "set_key",
    "daemon_status",
    "attach_events",
    "ack_events",
    "daemon_restart",
    "quit_old_daemon",
    "open_diagnostics_log",
    "pick_folder",
    "open_url",
    "notify_waiting",
    "hold_close",
    "pick_pictures",
    "add_dropped_picture",
];

const MAIN_WINDOW: &str = "main";
const QUIT_DAEMON_ID: &str = "quit-daemon";

fn app_version() -> BuildVersion {
    BuildVersion {
        semver: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: env!("SVAPNA_BUILD_ID").to_owned(),
    }
}

struct IpcConnector;

impl Connector for IpcConnector {
    fn connect_or_start(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        Box::pin(svapna_ipc::connect_or_start(ClientConfig::new(
            app_version(),
        )))
    }

    fn connect_existing(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        Box::pin(svapna_ipc::connect_existing(ClientConfig::new(
            app_version(),
        )))
    }

    fn quit_mismatched(&self) -> BoxFuture<'_, Result<HelloResult, ConnectError>> {
        Box::pin(svapna_ipc::quit_mismatched(
            ClientConfig::new(app_version()),
        ))
    }
}

struct TokioClock(tokio::time::Instant);

impl Clock for TokioClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

struct NativeDialogs(AppHandle);

impl NativeDialogs {
    fn window(&self) -> Option<tauri::WebviewWindow> {
        self.0.get_webview_window(MAIN_WINDOW)
    }
}

impl Dialogs for NativeDialogs {
    fn confirm(&self, title: String, message: String) -> BoxFuture<'_, bool> {
        let mut dialog = rfd::AsyncMessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(message)
            .set_buttons(rfd::MessageButtons::OkCancel);
        if let Some(window) = self.window() {
            dialog = dialog.set_parent(&window);
        }
        Box::pin(async move { matches!(dialog.show().await, rfd::MessageDialogResult::Ok) })
    }

    fn pick_folder(&self) -> BoxFuture<'_, Option<String>> {
        let mut dialog = rfd::AsyncFileDialog::new().set_title("Pick a folder for the chat");
        if let Some(window) = self.window() {
            dialog = dialog.set_parent(&window);
        }
        Box::pin(async move {
            dialog
                .pick_folder()
                .await
                .map(|f| f.path().display().to_string())
        })
    }

    fn pick_pictures(&self) -> BoxFuture<'_, Vec<PathBuf>> {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("Add pictures to the message")
            .add_filter("Pictures", &["png", "jpg", "jpeg"]);
        if let Some(window) = self.window() {
            dialog = dialog.set_parent(&window);
        }
        Box::pin(async move {
            let files = dialog.pick_files().await.unwrap_or_default();
            files.iter().map(|f| f.path().to_owned()).collect()
        })
    }
}

#[cfg(not(feature = "test-seam"))]
struct SystemOpener;

#[cfg(not(feature = "test-seam"))]
impl Opener for SystemOpener {
    fn open_url(&self, url: &str) -> std::io::Result<()> {
        open::that_detached(url)
    }

    fn open_path(&self, path: &Path) -> std::io::Result<()> {
        open::that_detached(path)
    }
}

/// The test build's opener (C26): it records what it would open, one line each, in `logs\opened.log`.
#[cfg(feature = "test-seam")]
struct RecordingOpener(PathBuf);

#[cfg(feature = "test-seam")]
impl RecordingOpener {
    fn record(&self, what: &str) -> std::io::Result<()> {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)?;
        writeln!(file, "{what}")
    }
}

#[cfg(feature = "test-seam")]
impl Opener for RecordingOpener {
    fn open_url(&self, url: &str) -> std::io::Result<()> {
        self.record(url)
    }

    fn open_path(&self, path: &Path) -> std::io::Result<()> {
        self.record(&path.display().to_string())
    }
}

/// A4 W1, W2, W4: Windows notifications from Rust, only while the main window isn't focused; a click opens the waiting chat (Open 4).
struct SystemNotifier(AppHandle);

impl Notifier for SystemNotifier {
    fn focused(&self) -> bool {
        self.0.get_webview_window(MAIN_WINDOW).is_some_and(|w| {
            w.is_focused().unwrap_or(false)
                && !w.is_minimized().unwrap_or(true)
                && w.is_visible().unwrap_or(false)
        })
    }

    fn show(&self, number: i32, title: &str, body: &str) {
        if let Err(e) = self
            .0
            .notification()
            .builder()
            .id(number)
            .title(title)
            .body(body)
            .show()
        {
            tracing::warn!(error = %e, "waiting notification failed");
        }
    }
}

/// A4 W4: a click on the waiting notification brings the window forward, then the window opens the chat as Ctrl+J does.
fn on_waiting_click(app: &AppHandle, notice: &WaitingNotice, relay: &Relay, number: Option<i32>) {
    if let Some(w) = app.get_webview_window(MAIN_WINDOW) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    if let Some(id) = number.and_then(|n| notice.clicked(n)) {
        relay.waiting_clicked(id);
    }
}

struct ChannelSink(Channel<Value>);

impl EventSink for ChannelSink {
    fn send(&self, batch: Value) -> bool {
        self.0.send(batch).is_ok()
    }
}

#[tauri::command]
async fn daemon_request(
    relay: State<'_, Arc<Relay>>,
    method: String,
    params: Value,
) -> Result<Value, RelayError> {
    relay.request(&method, params).await
}

#[tauri::command]
async fn set_key(
    relay: State<'_, Arc<Relay>>,
    provider: ProviderId,
    key: Secret,
) -> Result<Value, RelayError> {
    relay.set_key(provider, key).await
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn daemon_status(relay: State<'_, Arc<Relay>>) -> Value {
    relay.status()
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn attach_events(relay: State<'_, Arc<Relay>>, channel: Channel<Value>) {
    relay.attach(Arc::new(ChannelSink(channel)));
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn ack_events(relay: State<'_, Arc<Relay>>, batch_id: u64) {
    relay.ack(batch_id);
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn daemon_restart(relay: State<'_, Arc<Relay>>) -> Value {
    relay.restart()
}

#[tauri::command]
async fn quit_old_daemon(relay: State<'_, Arc<Relay>>) -> Result<Value, RelayError> {
    relay.quit_old_daemon().await
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn open_diagnostics_log(relay: State<'_, Arc<Relay>>) -> Result<(), RelayError> {
    relay.open_diagnostics_log()
}

#[tauri::command]
async fn pick_folder(relay: State<'_, Arc<Relay>>) -> Result<Option<String>, RelayError> {
    Ok(relay.pick_folder().await)
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn open_url(relay: State<'_, Arc<Relay>>, url: String) -> Result<(), RelayError> {
    relay.open_url(&url)
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn notify_waiting(notice: State<'_, Arc<WaitingNotice>>, pending_ask_id: String) {
    notice.notify(&pending_ask_id);
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn hold_close(closing: State<'_, Arc<CloseHold>>, window: WebviewWindow, hold: HoldClose) {
    if closing.set(hold)
        && let Err(error) = window.close()
    {
        tracing::warn!(%error, "the window could not be closed");
    }
}

#[tauri::command]
async fn pick_pictures(relay: State<'_, Arc<Relay>>) -> Result<Option<Value>, RelayError> {
    Ok(relay.pick_pictures().await)
}

#[tauri::command]
async fn add_dropped_picture(
    relay: State<'_, Arc<Relay>>,
    token: u64,
    index: usize,
    chat_id: String,
) -> Result<Value, RelayError> {
    relay.add_dropped_picture(token, index, &chat_id).await
}

#[cfg(feature = "test-seam")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
fn test_drop_connection(relay: State<'_, Arc<Relay>>) {
    relay.drop_connection();
}

/// The data folder, whether it is the default, and the logs folder (P1.2 S42, C26).
fn folders() -> (PathBuf, bool) {
    let home = svapna_ipc::home::current_home()
        .or_else(|_| svapna_ipc::home::default_home())
        .unwrap_or_default();
    let is_default = svapna_ipc::home::default_home().is_ok_and(|d| d == home);
    (home, is_default)
}

/// The app's and relay's log: `app.log` in the data folder's logs folder (A8, C26).
fn init_log(home: &Path) {
    let dir = svapna_ipc::home::logs_dir(home);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("app.log"))
    else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
}

/// The only origin the window may show: the dev server in development, Tauri's own otherwise (A5).
fn allowed_origin(app: &tauri::App) -> String {
    let dev = app.config().build.dev_url.clone().filter(|_| cfg!(dev));
    dev.map_or_else(
        || "http://tauri.localhost".to_owned(),
        |url| url.origin().ascii_serialization(),
    )
}

/// B1 DR5: the drag is told as it is; a drop's path is checked off the window's thread first.
fn on_drag(event: &DragDropEvent, relay: &Arc<Relay>) {
    match event {
        DragDropEvent::Enter { paths, .. } if !paths.is_empty() => relay.folder_drag(true),
        DragDropEvent::Leave => relay.folder_drag(false),
        DragDropEvent::Drop { paths, .. } => {
            relay.folder_drag(false);
            if paths.is_empty() {
                return;
            }
            let (paths, relay) = (paths.clone(), Arc::clone(relay));
            tauri::async_runtime::spawn(async move {
                relay
                    .folder_dropped(move || relay::what_dropped(paths))
                    .await;
            });
        }
        _ => {}
    }
}

fn build_window(app: &tauri::App, relay: &Arc<Relay>) -> tauri::Result<()> {
    let handle = app.handle();
    let quit = MenuItem::with_id(handle, QUIT_DAEMON_ID, "Quit daemon", false, None::<&str>)?;
    let menu = Menu::with_items(
        handle,
        &[&Submenu::with_items(handle, "svapna", true, &[&quit])?],
    )?;
    let origin = allowed_origin(app);
    let menu_relay = Arc::clone(relay);
    let window = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::App("index.html".into()))
        .title("svapna")
        .inner_size(1000.0, 700.0)
        .min_inner_size(720.0, 480.0)
        .browser_accelerator_keys(false)
        .on_navigation(move |url| url.origin().ascii_serialization() == origin)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .menu(menu)
        .on_menu_event(move |window, event| {
            if event.id() == QUIT_DAEMON_ID {
                let relay = Arc::clone(&menu_relay);
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    if relay.quit_daemon().await == QuitOutcome::Quit {
                        app.exit(0);
                    }
                });
            }
        })
        .build()?;
    let drop_relay = Arc::clone(relay);
    let closing = Arc::new(CloseHold::default());
    app.manage(Arc::clone(&closing));
    window.on_window_event(move |event| match event {
        WindowEvent::DragDrop(event) => on_drag(event, &drop_relay),
        WindowEvent::CloseRequested { api, .. } if closing.holds() => {
            api.prevent_close();
            drop_relay.close_held();
        }
        _ => {}
    });
    // C24: Quit daemon is enabled only while connected.
    let poll_relay = Arc::clone(relay);
    tauri::async_runtime::spawn(async move {
        let mut last = false;
        loop {
            let now = poll_relay.wait_connected_change(last).await;
            if quit.set_enabled(now).is_err() {
                return;
            }
            last = now;
        }
    });
    Ok(())
}

/// Starts the app and blocks until its window closes.
/// # Panics
/// Panics if Tauri fails to start.
pub fn run() {
    let (home, is_default) = folders();
    init_log(&home);
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            daemon_request,
            set_key,
            daemon_status,
            attach_events,
            ack_events,
            daemon_restart,
            quit_old_daemon,
            open_diagnostics_log,
            pick_folder,
            open_url,
            notify_waiting,
            hold_close,
            pick_pictures,
            add_dropped_picture,
            #[cfg(feature = "test-seam")]
            test_drop_connection,
        ])
        .setup(move |app| {
            #[cfg(not(feature = "test-seam"))]
            let opener: Arc<dyn Opener> = Arc::new(SystemOpener);
            #[cfg(feature = "test-seam")]
            let opener: Arc<dyn Opener> = Arc::new(RecordingOpener(
                svapna_ipc::home::logs_dir(&home).join("opened.log"),
            ));
            let relay = Relay::new(RelayParts {
                connector: Arc::new(IpcConnector),
                clock: Arc::new(TokioClock(tokio::time::Instant::now())),
                dialogs: Arc::new(NativeDialogs(app.handle().clone())),
                opener,
                data_folder: (home.clone(), is_default),
                daemon_log: svapna_ipc::home::log_path(&home),
            });
            app.manage(Arc::clone(&relay));
            let notice = Arc::new(WaitingNotice::new(Arc::new(SystemNotifier(
                app.handle().clone(),
            ))));
            app.manage(Arc::clone(&notice));
            let (handle, clicks) = (app.handle().clone(), Arc::clone(&relay));
            app.notification().on_action(move |performed| {
                if performed.action_id() == "tap" {
                    let number = performed
                        .notification()
                        .map(tauri_plugin_notification::ActiveNotification::id);
                    on_waiting_click(&handle, &notice, &clicks, number);
                }
            })?;
            #[cfg(feature = "test-seam")]
            app.add_capability(include_str!("../test-seam-capability.json"))?;
            build_window(app, &relay)?;
            tauri::async_runtime::spawn(relay.run());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the Tauri app failed to start");
}
