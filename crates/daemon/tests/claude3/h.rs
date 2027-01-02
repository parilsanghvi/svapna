//! A daemon with both providers' stand-ins and a key store that can fail for one of them.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::auto::{AutoBook, AutoJudge, AutoSeams, IoCounts};
use svapna_agent::gate::GateSeams;
use svapna_agent::shell::Shell;
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{
    Clock, GeminiOptions, HttpRequest, HttpResponse, KeyEntry, KeyStore, KeyStoreError,
    MemoryKeyStore, ResponseBody, TokioClock, Transport, TransportError,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_daemon_lib::{AutoSetup, DreamSeams, MemorySeams, ModelSeams};
use svapna_protocol::{ProviderId, Secret};
use svapna_store::ChatId;
use tokio::sync::Semaphore;

use crate::a3::{A, Fj};
use crate::cl::{Cl, Reply};
use crate::support::{Client, D, ManualClock, NoJitter, Root, Tt, canary_key};

pub const HELIUM: &str = "gemini-helium";
pub const HYDROGEN: &str = "gemini-4-hydrogen";
pub const BOTH: [ProviderId; 2] = ProviderId::ALL;

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A key of Claude's shape, made at run time so that no source holds one.
pub fn claude_key() -> String {
    let random = crate::support::unique();
    let words = random.chars().rev().cycle().take(40);
    let tail: String = words.filter(char::is_ascii_alphanumeric).collect();
    format!("{}{}{tail}", "sk-ant", "-api03-")
}

/// Where a home's key of a provider is kept.
pub fn entry(home: &Path, provider: ProviderId) -> KeyEntry {
    let gemini = svapna_daemon_lib::gemini_entry(home).expect("the entry");
    let user = gemini.user.replacen("gemini-", "", 1);
    KeyEntry::new(&gemini.service, &format!("{}-{user}", provider.as_str()))
}

/// KS: in memory, and able to fail on one provider's entry or to keep a key it should delete.
#[derive(Clone, Default)]
pub struct Ks {
    pub inner: MemoryKeyStore,
    unreadable: Arc<Mutex<Option<ProviderId>>>,
    pub keeps: Arc<AtomicBool>,
}

impl Ks {
    pub fn fail_on(&self, provider: Option<ProviderId>) {
        *lock(&self.unreadable) = provider;
    }
}

impl KeyStore for Ks {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        let failing = *lock(&self.unreadable);
        if failing.is_some_and(|provider| entry.user.starts_with(provider.as_str())) {
            return Err(KeyStoreError::Unavailable);
        }
        self.inner.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.inner.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        if self.keeps.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unavailable);
        }
        self.inner.delete(entry)
    }
}

/// CL behind a door: while it is shut, the next answer stops after so many chunks.
#[derive(Clone)]
pub struct Door {
    cl: Cl,
    shut_after: Arc<Mutex<Option<usize>>>,
    key: Arc<Semaphore>,
}

impl Door {
    fn new(cl: Cl) -> Self {
        Self {
            cl,
            shut_after: Arc::default(),
            key: Arc::new(Semaphore::new(0)),
        }
    }

    pub fn shut(&self, after: usize) {
        *lock(&self.shut_after) = Some(after);
    }

    pub fn open(&self) {
        self.key.add_permits(1);
    }
}

impl Transport for Door {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let shut_after = lock(&self.shut_after).take();
        let key = Arc::clone(&self.key);
        let answer = self.cl.send(request);
        Box::pin(async move {
            let mut answer = answer.await?;
            if let Some(left) = shut_after {
                let body = answer.body;
                answer.body = Box::new(Held { body, left, key });
            }
            Ok(answer)
        })
    }
}

struct Held {
    body: Box<dyn ResponseBody>,
    left: usize,
    key: Arc<Semaphore>,
}

impl ResponseBody for Held {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            if self.left == 0 {
                self.key.acquire().await.expect("the door").forget();
                self.left = usize::MAX;
            }
            self.left -= 1;
            self.body.next_chunk().await
        })
    }
}

/// How a daemon is started.
#[derive(Clone, Default)]
pub struct How {
    pub config: Option<String>,
    /// The clock of the providers' waits; the real one when absent.
    pub clock: Option<ManualClock>,
    pub models: ModelSeams,
    /// Gemini's key and Claude's in place of new ones.
    pub own: Option<[String; 2]>,
    /// Where clones go; svapna home when absent.
    pub clones: Option<PathBuf>,
    /// The judge in place of the daemon's own.
    pub judge: Option<Arc<dyn AutoJudge>>,
    /// The clock the days go by; the PC's when absent.
    pub wall: Option<Arc<dyn svapna_store::Clock>>,
    /// The shell commands run in; the PC's when absent.
    pub shell: Option<Shell>,
}

impl How {
    pub fn wake(model: &str) -> Self {
        Self::with(&format!("wake = \"{model}\""))
    }

    /// With these lines under `[models]`.
    pub fn with(lines: &str) -> Self {
        Self {
            config: Some(format!("[models]\n{lines}\n")),
            ..Self::default()
        }
    }

    pub fn on(mut self, world: &crate::a3::World) -> Self {
        self.clones = Some(world.svwt.clone());
        self
    }

    /// The build lets Claude do the checks, and Sonnet was measured.
    pub fn released(mut self) -> Self {
        self.models.checks_on_claude = Some(true);
        self.models.measured = Some(crate::cl::SONNET);
        self
    }

    /// The build doesn't let Claude do the checks.
    pub fn held_back(mut self) -> Self {
        self.models.checks_on_claude = Some(false);
        self
    }
}

/// What outlives a daemon.
struct Rest {
    home: Root,
    tt: Tt,
    cl: Cl,
    ks: Ks,
    gemini: String,
    claude: String,
}

impl Rest {
    fn new(home: Root, own: Option<&[String; 2]>) -> Self {
        let made = || [canary_key(), claude_key()];
        let [gemini, claude] = own.cloned().unwrap_or_else(made);
        Self {
            home,
            tt: Tt::default(),
            cl: Cl::new(&claude, []),
            ks: Ks::default(),
            gemini,
            claude,
        }
    }

    fn store(&self, provider: ProviderId) {
        let key = match provider {
            ProviderId::Gemini => &self.gemini,
            ProviderId::Claude => &self.claude,
        };
        let place = entry(&self.home.path, provider);
        let stored = self.ks.inner.set(&place, &Secret::new(key.clone()));
        stored.expect("the key");
    }
}

pub struct T {
    a: A,
    pub cl: Cl,
    pub door: Door,
    pub ks: Ks,
    /// Claude's key, stored or not.
    pub claude: String,
}

impl std::ops::Deref for T {
    type Target = A;
    fn deref(&self) -> &A {
        &self.a
    }
}

impl T {
    /// A daemon on a new home that holds the keys of these providers.
    pub fn start(label: &str, stored: &[ProviderId], how: &How) -> Self {
        let rest = Rest::new(Root::new(&format!("{label}-home")), how.own.as_ref());
        for provider in stored {
            rest.store(*provider);
        }
        Self::on(rest, how)
    }

    fn on(rest: Rest, how: &How) -> Self {
        let Rest {
            home,
            tt,
            cl,
            ks,
            gemini,
            claude,
        } = rest;
        let config = home.path.join("config.toml");
        match &how.config {
            Some(text) => std::fs::write(config, text).expect("config"),
            None => {
                let _ = std::fs::remove_file(config);
            }
        }
        let io = Arc::new(IoCounts::default());
        let book: Arc<Mutex<Option<AutoBook>>> = Arc::default();
        let seams = AutoSeams {
            io: Some(Arc::clone(&io)),
            live_book: Some(Arc::clone(&book)),
            ..AutoSeams::default()
        };
        let clock: Arc<dyn Clock> = match &how.clock {
            Some(clock) => Arc::new(clock.clone()),
            None => Arc::new(TokioClock::new()),
        };
        let door = Door::new(cl.clone());
        let clones = how.clones.clone();
        let svwt = clones.clone().unwrap_or_else(|| home.path.join("svwt"));
        let daemon = TestDaemon::start_with_dreams(
            &home.path,
            TestParts {
                keys: Arc::new(ks.clone()),
                transport: Arc::new(tt.clone()),
                clock,
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                resume_gate: None,
                tool_hook: None,
            },
            TestOptions {
                clones_root: clones,
                auto: Some(AutoSetup {
                    elevated: Some(false),
                    seams,
                    judge: how.judge.clone(),
                    ..AutoSetup::default()
                }),
                claude: Some(Arc::new(door.clone())),
                shell: how.shell.clone(),
                models: Some(how.models),
                ..TestOptions::default()
            },
            GateSeams::default(),
            MemorySeams::default(),
            DreamSeams {
                wall: how.wall.clone(),
                ..DreamSeams::default()
            },
        )
        .expect("start the daemon");
        Self {
            a: A {
                d: D {
                    daemon,
                    tt,
                    keys: ks.inner.clone(),
                    home,
                    key: gemini,
                },
                fj: Fj::new(),
                engine: Arc::default(),
                io,
                book,
                svwt,
            },
            cl,
            door,
            ks,
            claude,
        }
    }

    /// Stops the daemon and starts another on the same home, keys and networks.
    pub async fn restart(self, how: &How) -> Self {
        self.restart_after(how, |_| {}).await
    }

    /// The same, once `change` has changed the home.
    pub async fn restart_after(self, how: &How, change: impl FnOnce(&Path)) -> Self {
        let Self {
            a, cl, ks, claude, ..
        } = self;
        let D {
            daemon,
            tt,
            home,
            key,
            ..
        } = a.d;
        let _ = daemon.stop().await.expect("stop");
        change(&home.path);
        let rest = Rest {
            home,
            tt,
            cl,
            ks,
            gemini: key,
            claude,
        };
        Self::on(rest, how)
    }

    /// A daemon on a copy of the home as it is now, as after a kill at this moment; Claude answers it with this script.
    pub fn killed(
        &self,
        how: &How,
        script: impl IntoIterator<Item = Reply>,
        change: impl FnOnce(&Path),
    ) -> Self {
        let home = crate::h24::crash_image(&self.a.d, "c3");
        change(&home.path);
        let rest = Rest::new(home, None);
        rest.cl.trust();
        for provider in BOTH {
            let key = self.ks.inner.get(&entry(self.home(), provider));
            if key.expect("the store").is_some() {
                rest.store(provider);
            }
        }
        for reply in script {
            rest.cl.push(reply);
        }
        Self::on(rest, how)
    }

    /// A window that opens the chat as it stands, which one has to do after a restart to hear of it.
    pub async fn window(&self, chat: &str) -> Client {
        let mut c = self.client().await;
        let records = self.messages(chat);
        let last = records.iter().filter_map(|r| r["seq"].as_u64()).max();
        let params = json!({ "chatId": chat, "afterSeq": last.unwrap_or_default() });
        let opened = c.call("chat.subscribe", params).await;
        assert!(opened.get("result").is_some(), "chat.subscribe: {opened}");
        c
    }

    /// The user picks another model for the chat; the next daemon knows of it.
    pub fn pick(&self, chat: &str, model: &str) {
        let id = ChatId::parse(chat).expect("the chat's id");
        let record = json!({ "type": "modelChanged", "model": model });
        let record = record.as_object().expect("a record");
        let stored = self.daemon.store().append_message(&id, record);
        stored.expect("the chat's new model");
    }

    /// Runs one message on Claude or Gemini to its end, and waits until the chat is quiet.
    pub async fn say(&self, c: &mut Client, chat: &str, text: &str) -> Vec<(u64, Value)> {
        let events = self.run(c, chat, text).await;
        self.wait_idle(chat).await;
        events
    }

    pub fn push(&self, script: impl IntoIterator<Item = Reply>) {
        for reply in script {
            self.cl.push(reply);
        }
    }

    /// The requests Claude got.
    pub fn bodies(&self) -> Vec<Value> {
        self.cl.seen().iter().map(crate::cl::Seen::json).collect()
    }

    pub fn last_body(&self) -> Value {
        self.bodies().pop().expect("a request")
    }

    /// Claude took every request, both scripts are used up, and no key is in the home or a request's body.
    pub fn done(&self) {
        let refused = self.cl.refused();
        assert!(refused.is_empty(), "Claude refused: {refused:?}");
        assert_eq!((self.cl.left(), self.tt.remaining()), (0, 0));
        for key in [&self.key, &self.claude] {
            crate::support::sweep(self.still_home(), key, &self.tt.requests());
            for body in self.bodies() {
                assert!(!body.to_string().contains(key), "a body holds a key");
            }
        }
    }
}

pub async fn set_key(c: &mut Client, provider: ProviderId, key: &str) -> Value {
    let params = json!({ "provider": provider.as_str(), "key": key });
    c.call("provider.setKey", params).await
}

pub async fn remove_key(c: &mut Client, provider: ProviderId) -> Value {
    let params = json!({ "provider": provider.as_str() });
    c.call("provider.removeKey", params).await
}

pub async fn has_key(c: &mut Client, provider: ProviderId) -> Value {
    let params = json!({ "provider": provider.as_str() });
    c.call("provider.hasKey", params).await["result"].clone()
}

/// Continue, to the run's end.
pub async fn resume(t: &T, c: &mut Client, chat: &str) -> Vec<(u64, Value)> {
    let taken = c.call("chat.resume", json!({ "chatId": chat })).await;
    assert!(taken.get("result").is_some(), "chat.resume: {taken}");
    let events = t.collect(c, chat).await;
    t.wait_idle(chat).await;
    events
}

/// The last event of a type.
pub fn last<'a>(events: &'a [(u64, Value)], kind: &str) -> &'a Value {
    let mut all = events.iter().rev().map(|(_, event)| event);
    let found = all.find(|event| event["type"] == kind);
    found.unwrap_or_else(|| panic!("no {kind}: {events:#?}"))
}

/// The run stopped for want of a key; `provider` is what the key card opens for.
pub fn no_key(events: &[(u64, Value)], provider: &Value) {
    let error = last(events, "error");
    assert_eq!(error["kind"], "authFailed", "{error}");
    let auth = json!({ "cause": "keyMissing", "provider": provider });
    assert_eq!(error["auth"], auth, "{error}");
    assert_eq!(last(events, "taskState")["state"], "stopped");
}

/// The chat's model and provider in `chat.list` and `chat.get`, which agree.
pub async fn model_of(c: &mut Client, chat: &str) -> (Value, Value) {
    let (listed, _) = crate::a3::info(c, chat).await;
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let got = &got["result"];
    let both = |from: &Value| (from["model"].clone(), from["provider"].clone());
    assert_eq!(both(&listed), both(got), "{got}");
    both(&listed)
}

/// Waits until `is_so`; 30 s is a hang.
pub async fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !is_so() {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
