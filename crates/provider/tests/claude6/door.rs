//! ANT's folder and CL's sign-in mode: a transport that takes a token where CL takes a key.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::SystemTime;

use serde_json::{Value, json};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_provider::sign_in::{SignIn, SignInParts};
use svapna_provider::{
    CallRequest, ClaudeProvider, Event, HttpRequest, HttpResponse, KeyStore as _, MemoryKeyStore,
    Provider as _, ResponseBody, Secrets, TokioClock, Transport, TransportError,
};
use tokio::sync::Barrier;

use crate::cl::{Cl, Reply};
use crate::p13::pass;
use crate::rig::{claude_key, entry, simple};

pub const FREE: &str = "/v1/models";
pub const HOME: &str = "wrkspc_01Home";

/// A folder of its own, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let own = format!("svapna-c6-{name}-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(own);
        std::fs::create_dir_all(&folder).expect("a folder");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The newest build of `tests/ant_stand_in.rs`.
pub fn ant_exe() -> &'static Path {
    static EXE: OnceLock<PathBuf> = OnceLock::new();
    EXE.get_or_init(|| {
        let own = std::env::current_exe().expect("current exe");
        let mut found = Vec::new();
        for root in own.ancestors().skip(1).take(4) {
            find(root, 3, &mut found);
            if !found.is_empty() {
                break;
            }
        }
        let newest = found.into_iter().max().map(|(_, path)| path);
        newest.expect("ANT isn't built; build it with: cargo test -p svapna-provider --test ant_stand_in --no-run")
    })
}

fn find(dir: &Path, depth: u32, found: &mut Vec<(SystemTime, PathBuf)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth > 0 {
                find(&path, depth - 1, found);
            }
        } else if name.starts_with("ant_stand_in-")
            && path.extension().is_some_and(|end| end == "exe")
            && let Ok(at) = entry.metadata().and_then(|data| data.modified())
        {
            found.push((at, path));
        }
    }
}

/// What ANT does, and the folder it notes everything in.
pub struct Ant {
    pub folder: Folder,
    seed: String,
}

/// How ANT was started once.
#[derive(Debug)]
pub struct Started {
    pub args: Vec<String>,
    pub env: Value,
    pub at_once: u64,
}

impl Ant {
    /// `prints` are its answers when asked for a token, a token for each one past them.
    pub fn new(prints: &Value, status: &str, wait_ms: u64) -> Self {
        let ant = Self {
            folder: Folder::new("ant"),
            seed: uuid::Uuid::now_v7().simple().to_string(),
        };
        let plan =
            json!({ "seed": ant.seed, "prints": prints, "status": status, "wait_ms": wait_ms });
        std::fs::write(ant.folder.0.join("plan.json"), plan.to_string()).expect("the plan");
        ant
    }

    /// TOKEN-`n`, counted from 1.
    pub fn token(&self, n: usize) -> String {
        format!("{}{}{}-{n}", "sk-ant", "-oat01-", self.seed)
    }

    pub fn started(&self) -> Vec<Started> {
        let log = std::fs::read_to_string(self.folder.0.join("log.jsonl")).unwrap_or_default();
        log.lines()
            .map(|line| {
                let line: Value = serde_json::from_str(line).expect("a line of ANT's");
                let args = line["args"].as_array().expect("arguments").iter();
                Started {
                    args: args
                        .map(|a| a.as_str().expect("a text").to_owned())
                        .collect(),
                    env: line["env"].clone(),
                    at_once: line["at_once"].as_u64().expect("a number"),
                }
            })
            .collect()
    }

    /// How often it was asked for a token.
    pub fn asked(&self) -> usize {
        let started = self.started();
        let prints = started.iter().filter(|s| s.args[1] == "print-credentials");
        prints.count()
    }

    /// Whether a copy of it runs right now.
    pub fn is_running(&self) -> bool {
        let entries = std::fs::read_dir(&self.folder.0).expect("the folder");
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("running-"))
    }

    pub fn never_twice_at_once(&self) {
        let most = self.started().iter().map(|s| s.at_once).max();
        assert!(most.is_none_or(|most| most == 1), "{most:?} copies at once");
    }
}

/// The answer to the free request.
#[derive(Debug, Clone, Copy)]
pub enum Free {
    /// It names this workspace.
    In(&'static str),
    NoHeader,
    Status(u16),
    NoConnection,
}

#[derive(Debug, Clone)]
pub struct Sent {
    pub method: String,
    pub path: String,
    /// What the key header carries.
    pub key: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Default)]
struct State {
    free: VecDeque<Free>,
    refused: Vec<String>,
    refuses_all: bool,
    /// Where the refused requests wait for each other.
    together: Option<Arc<Barrier>>,
    sent: Vec<Sent>,
}

#[derive(Clone)]
pub struct Door {
    cl: Cl,
    key: String,
    state: Arc<Mutex<State>>,
}

impl Door {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn sent(&self) -> Vec<Sent> {
        self.lock().sent.clone()
    }

    /// The requests that cost money.
    pub fn paid(&self) -> Vec<Sent> {
        let mut sent = self.sent();
        sent.retain(|sent| sent.path != FREE);
        sent
    }

    /// Answers 401 to this token from now on.
    pub fn refuse(&self, token: String) {
        self.lock().refused.push(token);
    }

    /// The same, but none gets its 401 before this many have come with the token.
    pub fn refuse_together(&self, token: String, count: usize) {
        self.refuse(token);
        self.lock().together = Some(Arc::new(Barrier::new(count)));
    }

    /// Answers 401 to every paid request.
    pub fn refuse_all(&self) {
        self.lock().refuses_all = true;
    }
}

struct NoBody;

impl ResponseBody for NoBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(std::future::ready(Ok(None)))
    }
}

fn bare(status: u16, headers: Vec<(String, String)>) -> HttpResponse {
    HttpResponse {
        status,
        headers,
        body: Box::new(NoBody),
    }
}

impl Transport for Door {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if let Err(error) = request.check() {
            return Box::pin(std::future::ready(Err(error)));
        }
        let carried = request.api_key.expose().to_owned();
        let mut state = self.lock();
        state.sent.push(Sent {
            method: request.method.clone(),
            path: request.path.clone(),
            key: carried.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        });
        let token = carried.strip_prefix("Bearer ").expect("a bearer token");
        if request.path == FREE {
            let free = state.free.pop_front().unwrap_or(Free::In(HOME));
            let named = |id: &str| vec![("anthropic-workspace-id".to_owned(), id.to_owned())];
            let answer = match free {
                Free::In(id) => Ok(bare(200, named(id))),
                Free::NoHeader => Ok(bare(200, Vec::new())),
                Free::Status(status) => Ok(bare(status, named(HOME))),
                Free::NoConnection => Err(TransportError::Connect),
            };
            return Box::pin(std::future::ready(answer));
        }
        if state.refuses_all || state.refused.iter().any(|refused| refused == token) {
            let together = state.together.clone();
            return Box::pin(async move {
                if let Some(all) = together {
                    all.wait().await;
                }
                Ok(bare(401, Vec::new()))
            });
        }
        drop(state);
        self.cl.send(HttpRequest {
            api_key: Secret::new(self.key.clone()),
            ..request
        })
    }
}

/// The test sign-in with ANT, Claude's client on it, and a stored key that nothing may use.
pub struct S {
    pub ant: Ant,
    pub door: Door,
    pub cl: Cl,
    /// KEY-C.
    pub stored: String,
    pub secrets: Secrets,
    pub sign_in: Arc<SignIn>,
    pub client: ClaudeProvider,
}

pub fn at_home() -> String {
    format!("Signed in.\nWorkspace: {HOME} (svapna)\n")
}

impl S {
    pub fn new(script: impl IntoIterator<Item = Reply>) -> Self {
        Self::with(Ant::new(&json!([]), &at_home(), 0), [], script)
    }

    pub fn with(
        ant: Ant,
        free: impl IntoIterator<Item = Free>,
        script: impl IntoIterator<Item = Reply>,
    ) -> Self {
        Self::at(ant, ant_exe().to_path_buf(), free, script)
    }

    pub fn at(
        ant: Ant,
        exe: PathBuf,
        free: impl IntoIterator<Item = Free>,
        script: impl IntoIterator<Item = Reply>,
    ) -> Self {
        let folder = ant.folder.0.clone();
        Self::over(ant, free, script, |door| SignInParts {
            ant: exe,
            folder,
            transport: Arc::new(door),
            clock: Arc::new(TokioClock::new()),
        })
    }

    pub fn over(
        ant: Ant,
        free: impl IntoIterator<Item = Free>,
        script: impl IntoIterator<Item = Reply>,
        parts: impl FnOnce(Door) -> SignInParts,
    ) -> Self {
        let inner = claude_key();
        let cl = Cl::new(&inner, script);
        let state = State {
            free: free.into_iter().collect(),
            ..State::default()
        };
        let door = Door {
            cl: cl.clone(),
            key: inner,
            state: Arc::new(Mutex::new(state)),
        };
        let stored = claude_key();
        let keys = MemoryKeyStore::new();
        let key = Secret::new(stored.clone());
        keys.set(&entry(), &key).expect("store the key");
        let secrets = Secrets::default();
        let sign_in = SignIn::new(parts(door.clone()), secrets.clone());
        let client = sign_in.client(Arc::new(keys), entry());
        Self {
            ant,
            door,
            cl,
            stored,
            secrets,
            sign_in,
            client,
        }
    }

    pub async fn ask(&self) -> Vec<Event> {
        ask(self.client.clone(), simple()).await
    }

    /// Every request carried one of ANT's tokens in the one header, and the stored key went nowhere.
    pub fn check(&self) {
        assert!(self.cl.refused().is_empty(), "{:?}", self.cl.refused());
        let tokens: Vec<String> = (1..=self.ant.asked().max(1))
            .map(|n| format!("Bearer {}", self.ant.token(n)))
            .collect();
        for sent in self.door.sent() {
            assert!(tokens.contains(&sent.key), "another token at {}", sent.path);
            let rest = format!("{:?} {}", sent.headers, String::from_utf8_lossy(&sent.body));
            assert!(!rest.contains(&self.stored) && !sent.key.contains(&self.stored));
            assert!(!rest.contains("-oat01-"), "a token outside its header");
        }
        self.ant.never_twice_at_once();
    }
}

pub async fn ask(client: ClaudeProvider, request: CallRequest) -> Vec<Event> {
    client.call(request, pass()).events.collect().await
}
