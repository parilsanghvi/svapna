//! Our own paid tests reach Claude through a browser sign-in with Anthropic's `ant`, never with a key (Claude C6 R8); only a test build has this file.

use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use svapna_protocol::Secret;
use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};
use tokio::sync::Mutex;

use crate::claude::request::BETA_HEADER;
use crate::claude::{ClaudeParts, ClaudeProvider, ENDPOINT};
use crate::clock::{BoxFuture, Clock, RandomJitter};
use crate::keychain::{KeyEntry, KeyStore, KeyStoreError};
use crate::secrets::Secrets;
use crate::transport::{
    Endpoint, HttpRequest, HttpResponse, ReqwestTransport, ResponseBody, Transport, TransportError,
};

/// Claude's API with a login token in place of the key.
pub const SIGNED_IN: Endpoint = Endpoint {
    key_header: "authorization",
    ..ENDPOINT
};

/// The sign-in's profile, and the workspace with the spend limit, which it must run in.
const PROFILE: &str = "svapna";
const WORKSPACE: &str = "svapna";
/// The free request that tells the workspace.
const FREE_PATH: &str = "/v1/models";
const LOGIN_BETA: &str = "oauth-2025-04-20";
const WORKSPACE_HEADER: &str = "anthropic-workspace-id";
/// How long a token is used before `ant` is asked again.
const KEPT_FOR: Duration = Duration::from_mins(10);
/// The longest `ant` may take.
const ANT_LIMIT: Duration = Duration::from_secs(60);
/// What the store answers for Claude's key; it opens nothing.
const NO_KEY: &str = "svapna-test-sign-in";

/// Why nothing may be asked; each is one sentence for the person who started the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// `ant` isn't there, or gave no token.
    NotSignedIn,
    /// Claude refused the token, and a new one too.
    Refused,
    /// Its workspace isn't the one with the spend limit.
    OtherWorkspace,
    /// Its workspace couldn't be asked for.
    NotChecked,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSignedIn => {
                "the test sign-in is missing or has ended: run signin.py, then start again"
            }
            Self::Refused => {
                "Claude refused the test sign-in, so it has ended: run signin.py, then start again"
            }
            Self::OtherWorkspace => {
                "the test sign-in runs in another workspace: sign in again and pick \"svapna\", which has the spend limit"
            }
            Self::NotChecked => {
                "the workspace of the test sign-in could not be checked, so nothing was asked"
            }
        })
    }
}

impl std::error::Error for Trouble {}

/// What the sign-in needs from outside.
#[derive(Clone)]
pub struct SignInParts {
    /// Anthropic's `ant`.
    pub ant: PathBuf,
    /// The folder that holds this sign-in and no other.
    pub folder: PathBuf,
    /// Sends to [`SIGNED_IN`].
    pub transport: Arc<dyn Transport>,
    /// The clock a token's age is read from.
    pub clock: Arc<dyn Clock>,
}

impl SignInParts {
    /// The real ones, for the `ant` at `ant`.
    #[must_use]
    pub fn new(ant: PathBuf, folder: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self {
            ant,
            folder,
            transport: Arc::new(ReqwestTransport::new(SIGNED_IN)),
            clock,
        }
    }

    /// `ant` from `SVAPNA_TEST_ANT` and the folder from `SVAPNA_TEST_SIGN_IN`, else the usual one; `None` when the first isn't set.
    #[must_use]
    pub fn from_environment(clock: Arc<dyn Clock>) -> Option<Self> {
        let ant = PathBuf::from(std::env::var_os("SVAPNA_TEST_ANT")?);
        let usual = || {
            let profile = PathBuf::from(std::env::var_os("USERPROFILE")?);
            Some(profile.join(r".svapna-dev\claude-signin"))
        };
        let folder = std::env::var_os("SVAPNA_TEST_SIGN_IN").map(PathBuf::from);
        Some(Self::new(ant, folder.or_else(usual)?, clock))
    }
}

struct Held {
    token: Secret,
    at: Duration,
}

/// One sign-in for the whole program.
pub struct SignIn {
    parts: SignInParts,
    secrets: Secrets,
    held: Mutex<Option<Held>>,
    /// Locked by the thread `ant` runs on: it outlives a request that is dropped, and only one ever runs.
    running: Arc<StdMutex<()>>,
    is_checked: Mutex<bool>,
    trouble: StdMutex<Option<Trouble>>,
}

impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignIn").finish_non_exhaustive()
    }
}

impl SignIn {
    /// A sign-in whose tokens `secrets` hides.
    #[must_use]
    pub fn new(parts: SignInParts, secrets: Secrets) -> Arc<Self> {
        Arc::new(Self {
            parts,
            secrets,
            held: Mutex::default(),
            running: Arc::default(),
            is_checked: Mutex::default(),
            trouble: StdMutex::default(),
        })
    }

    /// Claude's client on this sign-in, which then counts as the key in `entry`.
    #[must_use]
    pub fn client(self: &Arc<Self>, keys: Arc<dyn KeyStore>, entry: KeyEntry) -> ClaudeProvider {
        let store = SignedInStore {
            others: keys,
            entry: entry.clone(),
        };
        let parts = ClaudeParts {
            transport: self.transport(),
            keys: Arc::new(store),
            entry,
            clock: Arc::clone(&self.parts.clock),
            jitter: Arc::new(RandomJitter),
        };
        ClaudeProvider::new(parts, self.secrets.clone())
    }

    /// The way to Claude on this sign-in, whatever key a request brings.
    #[must_use]
    pub fn transport(self: &Arc<Self>) -> Arc<dyn Transport> {
        Arc::new(SignedInTransport(Arc::clone(self)))
    }

    /// The last reason nothing was asked.
    #[must_use]
    pub fn trouble(&self) -> Option<Trouble> {
        *self.trouble.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn noted(&self, trouble: Trouble) -> Trouble {
        tracing::error!("{trouble}");
        *self.trouble.lock().unwrap_or_else(PoisonError::into_inner) = Some(trouble);
        trouble
    }

    /// Asks once, for free, whether requests run in the workspace with the spend limit.
    /// # Errors
    /// Why nothing may be asked.
    pub async fn ready(&self) -> Result<(), Trouble> {
        let mut is_checked = self.is_checked.lock().await;
        if !*is_checked {
            self.check().await.map_err(|trouble| self.noted(trouble))?;
            *is_checked = true;
        }
        Ok(())
    }

    async fn check(&self) -> Result<(), Trouble> {
        let request = HttpRequest {
            method: "GET".to_owned(),
            path: FREE_PATH.to_owned(),
            api_key: bearer(&self.token(None).await?),
            headers: vec![(BETA_HEADER.to_owned(), LOGIN_BETA.to_owned())],
            body: Vec::new(),
        };
        let answer = self.parts.transport.send(request).await;
        let answer = answer.map_err(|_| Trouble::NotChecked)?;
        match answer.status {
            200 => {}
            401 | 403 => return Err(Trouble::Refused),
            _ => return Err(Trouble::NotChecked),
        }
        let id = answer.header(WORKSPACE_HEADER);
        let id = id.filter(|id| !id.is_empty()).ok_or(Trouble::NotChecked)?;
        let known = self.ant(&["auth", "status"]).await?;
        match name_of(id, &known) {
            Some(WORKSPACE) => Ok(()),
            Some(_) => Err(Trouble::OtherWorkspace),
            None => Err(Trouble::NotChecked),
        }
    }

    /// The token to use now: another one after ten minutes, or when Claude has just refused this one.
    async fn token(&self, refused: Option<&Secret>) -> Result<Secret, Trouble> {
        let mut held = self.held.lock().await;
        let now = self.parts.clock.now();
        if let Some(held) = held.as_ref()
            && now.saturating_sub(held.at) < KEPT_FOR
            && refused != Some(&held.token)
        {
            return Ok(held.token.clone());
        }
        *held = None;
        let said = self
            .ant(&["auth", "print-credentials", "--access-token"])
            .await?;
        let token = Secret::new(said.trim().to_owned());
        self.secrets.add(&token);
        if !is_token(token.expose()) {
            return Err(Trouble::NotSignedIn);
        }
        *held = Some(Held {
            token: token.clone(),
            at: now,
        });
        Ok(token)
    }

    /// What `ant` prints for these arguments.
    async fn ant(&self, args: &'static [&'static str]) -> Result<String, Trouble> {
        let (ant, folder) = (self.parts.ant.clone(), self.parts.folder.clone());
        let running = Arc::clone(&self.running);
        let run = move || {
            let _one = running.lock().unwrap_or_else(PoisonError::into_inner);
            run_ant(ant, folder, args)
        };
        let ran = tokio::task::spawn_blocking(run).await;
        ran.ok()
            .and_then(Result::ok)
            .flatten()
            .ok_or(Trouble::NotSignedIn)
    }

    async fn send(
        &self,
        request: HttpRequest,
    ) -> Result<Result<HttpResponse, TransportError>, Trouble> {
        self.ready().await?;
        let with = |token: &Secret| HttpRequest {
            api_key: bearer(token),
            ..request.clone()
        };
        let token = self.token(None).await.map_err(|t| self.noted(t))?;
        let answer = self.parts.transport.send(with(&token)).await;
        if !is_refused(&answer) {
            return Ok(answer);
        }
        let token = self.token(Some(&token)).await.map_err(|t| self.noted(t))?;
        let answer = self.parts.transport.send(with(&token)).await;
        if is_refused(&answer) {
            self.noted(Trouble::Refused);
        }
        Ok(answer)
    }
}

fn is_refused(answer: &Result<HttpResponse, TransportError>) -> bool {
    answer.as_ref().is_ok_and(|answer| answer.status == 401)
}

fn bearer(token: &Secret) -> Secret {
    Secret::new(format!("Bearer {}", token.expose()))
}

fn is_token(text: &str) -> bool {
    text.strip_prefix("sk-ant-oat").is_some_and(|rest| {
        let is_allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
        !rest.is_empty() && rest.bytes().all(is_allowed)
    })
}

/// The name `ant auth status` gives beside a workspace's id: `<id> (<name>)`.
fn name_of<'a>(id: &str, status: &'a str) -> Option<&'a str> {
    let (_, rest) = status.split_once(&format!("{id} ("))?;
    let (name, _) = rest.split_once(')')?;
    Some(name.trim_matches('"'))
}

/// Runs `ant` with the sign-in's own folder and none of this machine's other sign-ins; `None` when it says that it couldn't.
fn run_ant(ant: PathBuf, folder: PathBuf, args: &[&str]) -> io::Result<Option<String>> {
    let is_other = |name: &OsString| {
        let name = name.to_string_lossy().to_ascii_uppercase();
        name.starts_with("ANTHROPIC_") || name.starts_with("CLAUDE_")
    };
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| !is_other(name))
        .collect();
    env.push(("ANTHROPIC_CONFIG_DIR".into(), folder.into_os_string()));
    let mut command = JobCommand::new(ant);
    command
        .exact_env(env)
        .args(args)
        .args(["--profile", PROFILE])
        .stdout(Stdio::Piped)
        .stderr(Stdio::Piped);
    let (mut child, job) = spawn_in_job(&command)?;
    let (said, complained) = (reader(child.stdout.take()), reader(child.stderr.take()));
    let waited = wait_for_exit(&child, Instant::now() + ANT_LIMIT, || false)?;
    drop(job);
    let (said, complained) = (joined(said)?, joined(complained)?);
    let has_worked = matches!(waited, Waited::Exited(status) if status.success());
    Ok((has_worked && !complained.contains("refresh failed")).then_some(said))
}

fn reader(pipe: Option<File>) -> JoinHandle<io::Result<String>> {
    std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut text)?;
        }
        Ok(String::from_utf8_lossy(&text).into_owned())
    })
}

fn joined(reader: JoinHandle<io::Result<String>>) -> io::Result<String> {
    reader
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("a reader of ant's output failed")))
}

struct SignedInTransport(Arc<SignIn>);

impl Transport for SignedInTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let sign_in = Arc::clone(&self.0);
        Box::pin(async move {
            // A rejected key is what every caller already ends on without asking again.
            sign_in.send(request).await.unwrap_or_else(|_| {
                Ok(HttpResponse {
                    status: 401,
                    headers: Vec::new(),
                    body: Box::new(NoBody),
                })
            })
        })
    }
}

struct NoBody;

impl ResponseBody for NoBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(std::future::ready(Ok(None)))
    }
}

/// The other keys as they are, and the sign-in in place of Claude's.
struct SignedInStore {
    others: Arc<dyn KeyStore>,
    entry: KeyEntry,
}

impl KeyStore for SignedInStore {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        if *entry == self.entry {
            return Ok(Some(Secret::new(NO_KEY.to_owned())));
        }
        self.others.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        if *entry == self.entry {
            return Err(KeyStoreError::Unavailable);
        }
        self.others.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        if *entry == self.entry {
            return Err(KeyStoreError::Unavailable);
        }
        self.others.delete(entry)
    }
}
