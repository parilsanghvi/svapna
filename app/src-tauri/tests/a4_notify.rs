//! A4 relay-core cases with fake focus and notifier parts, no daemon, no window, no network, written by the test agent from a4-auto-app-tests.md (T-A4-11 PR3 row, T-A4-53; Q23 (b)): W2's once-per-id and focus gate, W4's fixed text and click mapping, and PR3's latest-only queue for `autoNotice.status` and `chat.autoDegraded`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_app_lib::relay::{
    BoxFuture, Clock, Connector, Dialogs, EventSink, Notifier, Opener, Relay, RelayParts,
    WAITING_BODY, WAITING_TITLE, WaitingNotice,
};
use svapna_ipc::{ConnectError, Connection, NotificationQueue};
use svapna_protocol::{HelloResult, JsonRpcVersion, Notification};

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The main window's focus and the system notifier, as the test sets and sees them.
#[derive(Default)]
struct FakeNotifier {
    focused: Mutex<bool>,
    shown: Mutex<Vec<(i32, String, String)>>,
}

impl FakeNotifier {
    fn set_focused(&self, f: bool) {
        *lock(&self.focused) = f;
    }

    fn shown(&self) -> Vec<(i32, String, String)> {
        lock(&self.shown).clone()
    }
}

impl Notifier for FakeNotifier {
    fn focused(&self) -> bool {
        *lock(&self.focused)
    }

    fn show(&self, number: i32, title: &str, body: &str) {
        lock(&self.shown).push((number, title.to_owned(), body.to_owned()));
    }
}

fn notice() -> (Arc<FakeNotifier>, WaitingNotice) {
    let fake = Arc::new(FakeNotifier::default());
    let notice = WaitingNotice::new(fake.clone());
    (fake, notice)
}

#[test]
fn t_a4_53_w2_w4_once_per_id_unfocused_fixed_text() {
    let (fake, n) = notice();
    let hostile = "git push C:\\work\\alpha Zq-publishing";
    assert!(n.notify(hostile));
    assert!(
        !n.notify(hostile),
        "a second call for the same id shows nothing"
    );
    let shown = fake.shown();
    assert_eq!(shown.len(), 1);
    let (_, title, body) = &shown[0];
    assert_eq!(title, "svapna is waiting for you");
    assert_eq!(body, "An Auto task needs your answer.");
    assert_eq!(WAITING_TITLE, "svapna is waiting for you");
    assert_eq!(WAITING_BODY, "An Auto task needs your answer.");
    for part in ["git", "alpha", "Zq", "publishing", "C:"] {
        assert!(!title.contains(part) && !body.contains(part), "{part}");
    }
}

#[test]
fn t_a4_53_w2_focused_never_and_marked_seen() {
    let (fake, n) = notice();
    fake.set_focused(true);
    assert!(!n.notify("a1"));
    assert_eq!(fake.shown(), vec![], "never while the window is focused");
    fake.set_focused(false);
    assert!(
        !n.notify("a1"),
        "an id that arrived while focused never notifies later"
    );
    assert_eq!(fake.shown(), vec![]);
    assert!(n.notify("a2"));
    assert_eq!(fake.shown().len(), 1);
}

#[test]
fn t_a4_53_w2_once_however_many_windows_ask() {
    let (fake, n) = notice();
    let n = Arc::new(n);
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let n = Arc::clone(&n);
            thread::spawn(move || n.notify("a1"))
        })
        .collect();
    let shown = handles
        .into_iter()
        .map(|h| h.join().unwrap_or(false))
        .filter(|s| *s)
        .count();
    assert_eq!(shown, 1);
    assert_eq!(fake.shown().len(), 1);
}

#[test]
fn t_a4_53_w4_a_click_maps_back_to_its_ask() {
    let (fake, n) = notice();
    assert!(n.notify("a1"));
    assert!(n.notify("a2"));
    let shown = fake.shown();
    let numbers: Vec<i32> = shown.iter().map(|(k, _, _)| *k).collect();
    assert_eq!(numbers.len(), 2);
    assert_ne!(
        numbers[0], numbers[1],
        "each notification has its own number"
    );
    assert_eq!(n.clicked(numbers[0]).as_deref(), Some("a1"));
    assert_eq!(n.clicked(numbers[1]).as_deref(), Some("a2"));
    let unknown = numbers.iter().max().copied().unwrap_or(0) + 100;
    assert_eq!(
        n.clicked(unknown),
        None,
        "a number it never showed maps to nothing"
    );
    fake.set_focused(true);
    assert!(!n.notify("a3"));
    assert_eq!(fake.shown().len(), 2, "no number is used for an unshown id");
}

/// Relay parts that are never asked for anything: no daemon is reached because the relay is never run.
struct Idle;

impl Connector for Idle {
    fn connect_or_start(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        Box::pin(std::future::pending())
    }

    fn connect_existing(&self) -> BoxFuture<'_, Result<Connection, ConnectError>> {
        Box::pin(std::future::pending())
    }

    fn quit_mismatched(&self) -> BoxFuture<'_, Result<HelloResult, ConnectError>> {
        Box::pin(std::future::pending())
    }
}

impl Clock for Idle {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    fn sleep(&self, _duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(std::future::pending())
    }
}

impl Dialogs for Idle {
    fn confirm(&self, _title: String, _message: String) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }

    fn pick_folder(&self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async { None })
    }

    fn pick_pictures(&self) -> BoxFuture<'_, Vec<PathBuf>> {
        Box::pin(async { Vec::new() })
    }
}

impl Opener for Idle {
    fn open_url(&self, _url: &str) -> std::io::Result<()> {
        Ok(())
    }

    fn open_path(&self, _path: &std::path::Path) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Sink(Mutex<Vec<Value>>);

impl EventSink for Sink {
    fn send(&self, batch: Value) -> bool {
        lock(&self.0).push(batch);
        true
    }
}

impl Sink {
    fn last(&self) -> Value {
        lock(&self.0).last().cloned().unwrap_or(Value::Null)
    }

    fn count(&self) -> usize {
        lock(&self.0).len()
    }
}

fn idle_relay() -> (Arc<Relay>, Arc<Sink>) {
    let idle = Arc::new(Idle);
    let relay = Relay::new(RelayParts {
        connector: idle.clone(),
        clock: idle.clone(),
        dialogs: idle.clone(),
        opener: idle,
        data_folder: (PathBuf::from("Z:\\a4-unused"), false),
        daemon_log: PathBuf::from("Z:\\a4-unused\\daemon.log"),
    });
    let sink = Arc::new(Sink::default());
    relay.attach(sink.clone());
    (relay, sink)
}

#[test]
fn t_a4_53_w4_a_click_reaches_the_window_as_a_waiting_clicked_item() {
    let (relay, sink) = idle_relay();
    assert_eq!(sink.count(), 1, "the first batch carries the current state");
    let first = sink.last()["batchId"].as_u64().unwrap_or(0);
    relay.waiting_clicked("a1".to_owned());
    relay.waiting_clicked("a2".to_owned());
    assert_eq!(
        sink.count(),
        1,
        "nothing goes while a batch is unacknowledged"
    );
    relay.ack(first);
    assert_eq!(sink.count(), 2);
    let items = sink.last()["items"].clone();
    assert_eq!(
        items,
        json!([{ "kind": "waitingClicked", "pendingAskId": "a2" }]),
        "the latest click only"
    );
}

fn note(method: &str, params: &Value) -> Notification {
    Notification {
        jsonrpc: JsonRpcVersion::V2,
        method: method.to_owned(),
        params: Some(params.clone()),
    }
}

fn drain(q: &mut NotificationQueue) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    while let Some(n) = q.pop() {
        out.push((n.method, n.params.unwrap_or(Value::Null)));
    }
    out
}

#[test]
fn t_a4_11_pr3_auto_notice_status_is_latest_only_per_project() {
    let mut q = NotificationQueue::default();
    q.push(note(
        "autoNotice.status",
        &json!({ "projectId": "p1", "acknowledgedVersion": 1 }),
    ));
    q.push(note(
        "autoNotice.status",
        &json!({ "projectId": "p2", "acknowledgedVersion": 1 }),
    ));
    q.push(note(
        "autoNotice.status",
        &json!({ "projectId": "p1", "acknowledgedVersion": null }),
    ));
    assert_eq!(
        drain(&mut q),
        vec![
            (
                "autoNotice.status".to_owned(),
                json!({ "projectId": "p2", "acknowledgedVersion": 1 })
            ),
            (
                "autoNotice.status".to_owned(),
                json!({ "projectId": "p1", "acknowledgedVersion": null })
            ),
        ]
    );
}

#[test]
fn t_a4_11_pr3_chat_auto_degraded_is_latest_only_per_chat() {
    let mut q = NotificationQueue::default();
    q.push(note(
        "chat.autoDegraded",
        &json!({ "chatId": "c1", "causes": ["elevated"] }),
    ));
    q.push(note(
        "chat.autoDegraded",
        &json!({ "chatId": "c2", "causes": ["noClone"] }),
    ));
    q.push(note(
        "chat.autoDegraded",
        &json!({ "chatId": "c1", "causes": [] }),
    ));
    q.push(note(
        "chat.autoDegraded",
        &json!({ "chatId": "c2", "causes": ["noClone", "noticeChanged"] }),
    ));
    assert_eq!(
        drain(&mut q),
        vec![
            (
                "chat.autoDegraded".to_owned(),
                json!({ "chatId": "c1", "causes": [] })
            ),
            (
                "chat.autoDegraded".to_owned(),
                json!({ "chatId": "c2", "causes": ["noClone", "noticeChanged"] })
            ),
        ]
    );
}

#[test]
fn t_a4_11_pr3_other_notifications_are_never_dropped_by_them() {
    let mut q = NotificationQueue::default();
    q.push(note(
        "chat.autoDegraded",
        &json!({ "chatId": "c1", "causes": [] }),
    ));
    q.push(note(
        "autoNotice.status",
        &json!({ "projectId": "c1", "acknowledgedVersion": 1 }),
    ));
    q.push(note("rules.status", &json!({ "projectId": "c1" })));
    assert_eq!(drain(&mut q).len(), 3, "keys differ by method");
}
