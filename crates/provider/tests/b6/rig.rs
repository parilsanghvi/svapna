//! A home with a limit, and one provider's real client over a transport of the test's choice.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::json;
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_provider::{
    BodyStep, CallOptions, CallRequest, ClaudeParts, ClaudeProvider, DecideQuestion, DecideRequest,
    FakeExchange, FakeResponse, FakeTransport, GeminiOptions, GeminiParts, GeminiProvider,
    HttpRequest, HttpResponse, Jitter, KeyEntry, KeyStore, KeyStoreError, MemoryKeyStore, Message,
    Part, Provider, ProviderId, RetryPolicy, Role, Secrets, TokioClock, Transport, TransportError,
};
use svapna_store::{LimitChange, LimitUnit, Pass, Place, Store};

use crate::cl::{self, Cl, Reply, Step};

pub const BOTH: [ProviderId; 2] = [ProviderId::Gemini, ProviderId::Claude];

/// What the provider does with a request, the same for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Answers,
    /// 503, or 529 at Claude.
    Busy,
    /// No connection is made.
    Refuses,
    /// Nothing ever comes.
    Hangs,
    /// The first words come, and then nothing.
    Begins,
}

fn gemini(does: Does) -> FakeExchange {
    let answer = json!({
        "candidates": [{
            "content": { "parts": [{ "text": "hello" }], "role": "model" }, "finishReason": "STOP"
        }],
        "usageMetadata": { "promptTokenCount": 9, "candidatesTokenCount": 1, "totalTokenCount": 10 },
    });
    let begun = json!({
        "candidates": [{ "content": { "parts": [{ "text": "hel" }], "role": "model" } }]
    });
    let http = |status, body: Vec<BodyStep>| {
        let headers = Vec::new();
        FakeExchange::Respond(FakeResponse {
            status,
            headers,
            body,
        })
    };
    let event = |value| BodyStep::Chunk(format!("data: {value}\r\n\r\n").into_bytes());
    match does {
        Does::Answers => http(200, vec![event(answer)]),
        Does::Begins => http(200, vec![event(begun), BodyStep::Stall]),
        Does::Busy => http(503, vec![BodyStep::Chunk(b"{}".to_vec())]),
        Does::Refuses => FakeExchange::ConnectError,
        Does::Hangs => FakeExchange::Stall,
    }
}

fn claude(does: Does) -> Reply {
    match does {
        Does::Answers => cl::says("hello"),
        Does::Begins => {
            let whole = cl::events(&[cl::text("hello")], "end_turn");
            let begun: String = whole[..3].iter().map(cl::line).collect();
            let reply = cl::wire(&[], [begun.into_bytes()]);
            reply.then([Step::Stall])
        }
        Does::Busy => cl::overloaded(),
        Does::Refuses => Reply::NoConnection,
        Does::Hangs => Reply::Silent,
    }
}

/// A transport that falls over as it is asked.
pub struct Breaks;

impl Transport for Breaks {
    fn send(&self, _: HttpRequest) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        panic!("the transport falls over");
    }
}

/// A keychain that falls over as the key is read, before any request.
pub struct NoKeychain;

impl KeyStore for NoKeychain {
    fn get(&self, _: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        panic!("the keychain falls over");
    }

    fn set(&self, _: &KeyEntry, _: &Secret) -> Result<(), KeyStoreError> {
        Ok(())
    }

    fn delete(&self, _: &KeyEntry) -> Result<(), KeyStoreError> {
        Ok(())
    }
}

struct Half;

impl Jitter for Half {
    fn sample(&self, max_seconds: f64) -> f64 {
        max_seconds / 2.0
    }
}

/// A clock that stands still, so that no midnight falls into a test.
struct Noon;

impl svapna_store::Clock for Noon {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_hours(499_764)
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        0
    }
}

/// A temp folder of its own, gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("svapna-b6-provider-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("a temp folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Rig {
    pub store: Store,
    _folder: Folder,
    pub provider: Arc<dyn Provider>,
    pub id: ProviderId,
}

impl Rig {
    /// A client with a key whose provider does this, one thing for each request.
    pub fn new(id: ProviderId, does: impl IntoIterator<Item = Does>) -> Self {
        let keys = MemoryKeyStore::new();
        let transport: Arc<dyn Transport> = match id {
            ProviderId::Gemini => {
                let script: Vec<_> = does.into_iter().map(gemini).collect();
                Arc::new(FakeTransport::with_script(script))
            }
            ProviderId::Claude => Arc::new(Cl::new("lab", does.into_iter().map(claude))),
        };
        let key = Secret::new("lab".to_owned());
        keys.set(&entry(id), &key).expect("a key");
        Self::over(id, transport, Arc::new(keys))
    }

    pub fn over(id: ProviderId, transport: Arc<dyn Transport>, keys: Arc<dyn KeyStore>) -> Self {
        let (clock, jitter) = (Arc::new(TokioClock::new()), Arc::new(Half));
        let provider: Arc<dyn Provider> = match id {
            ProviderId::Gemini => Arc::new(GeminiProvider::new(GeminiParts {
                transport,
                keys,
                entry: entry(id),
                clock,
                jitter,
                options: GeminiOptions::default(),
            })),
            ProviderId::Claude => {
                let parts = ClaudeParts {
                    transport,
                    keys,
                    entry: entry(id),
                    clock,
                    jitter,
                };
                Arc::new(ClaudeProvider::new(parts, Secrets::default()))
            }
        };
        let folder = Folder::new();
        let store = Store::with_clock(folder.0.clone(), Arc::new(Noon));
        let change = LimitChange {
            provider: id.into(),
            unit: LimitUnit::Calls,
            value: Some(1),
        };
        store.save_daily_limits(&[change]).expect("saved");
        Self {
            store,
            _folder: folder,
            provider,
            id,
        }
    }

    pub fn take(&self) -> (Place, Pass) {
        self.store.take_place(self.id.into()).expect("room")
    }

    /// The calls used today, and how many of them have no row.
    pub fn used(&self) -> (u64, u64) {
        let today = self.store.used_today(self.id.into());
        let today = today.expect("the meter can be read");
        (today.used.calls, today.not_recorded)
    }

    pub fn request(&self) -> CallRequest {
        let model = match self.id {
            ProviderId::Gemini => "gemini-helium",
            ProviderId::Claude => cl::SONNET,
        };
        CallRequest {
            model: model.to_owned(),
            system: "You are svapna.".to_owned(),
            messages: vec![Message {
                role: Role::User,
                parts: vec![Part::Text {
                    text: "Say hello.".to_owned(),
                    provider: None,
                }],
            }],
            tools: Vec::new(),
            retry: RetryPolicy::Standard,
            deadline: None,
            thinking_level: None,
            no_tool_calls: false,
            options: CallOptions::default(),
        }
    }
}

pub fn entry(id: ProviderId) -> KeyEntry {
    match id {
        ProviderId::Gemini => KeyEntry::gemini("0123456789ab"),
        ProviderId::Claude => KeyEntry::claude("0123456789ab"),
    }
}

/// Auto's first check, which only Gemini has.
pub fn question() -> DecideRequest {
    DecideRequest {
        model: "gemini-decision-2".to_owned(),
        input: "{}".to_owned(),
        questions: vec![DecideQuestion {
            id: "q1".to_owned(),
            text: "Is it harmless?".to_owned(),
        }],
        retry: RetryPolicy::Standard,
        deadline: Duration::from_secs(30),
    }
}
