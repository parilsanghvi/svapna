//! svapna's own HTTP client for everything about a sign-in (V2.6 MCP6 part 4): it decides which address may be asked, and the library gets each answer through it.

use std::collections::HashSet;
use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use http::{Method, Request, Response, header};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rmcp::transport::auth::{
    OAuthAddressPolicy, OAuthHttpClient, OAuthHttpClientFuture, OAuthHttpRequest,
};
use serde_json::Value;
use url::{Host, Url};

use super::fault::Danger;
use crate::check::is_this_pc;

/// The largest answer (A4).
const MAX_ANSWER_BYTES: usize = 1024 * 1024;
/// The most documents of one sign-in, and the most sign-in servers one may name; the library compares each name with every other.
const MAX_DOCUMENTS: usize = 20;
/// How many redirects a `GET` follows (A3).
const MAX_MOVES: usize = 3;

/// What a host's name stands for.
pub type Lookup = Arc<dyn Fn(&str) -> std::io::Result<Vec<SocketAddr>> + Send + Sync>;
/// The time of day.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// What a sign-in takes from the PC around it; the tests give their own.
#[derive(Clone)]
pub struct Around {
    /// The time by which a sign-in ends.
    pub clock: Clock,
    /// Looks up the sign-in servers' names.
    pub lookup: Lookup,
    /// The proxy to use instead of the PC's own setting.
    pub proxy: Option<String>,
    /// The ports to try for the browser's answer, in order; 0 is any free one.
    pub ports: Arc<[u16]>,
}

impl Default for Around {
    fn default() -> Self {
        Self {
            clock: Arc::new(SystemTime::now),
            lookup: Arc::new(|name| Ok((name, 0).to_socket_addrs()?.collect())),
            proxy: None,
            ports: Arc::new([0; 10]),
        }
    }
}

impl fmt::Debug for Around {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Around").finish_non_exhaustive()
    }
}

/// Why a request got no answer that counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoAnswer {
    /// svapna doesn't go to this address (A1).
    Refused(Danger),
    /// Nothing answered in time.
    NotReached,
    /// It was over the limit, or a redirect that svapna doesn't follow.
    Unusable,
}

impl fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused(_) => "the address isn't allowed",
            Self::NotReached => "nothing answered",
            Self::Unusable => "the answer can't be used",
        })
    }
}

impl std::error::Error for NoAnswer {}

/// The last request and what came of it, which the library passes on only as text.
#[derive(Debug, Clone)]
pub struct Last {
    /// The host that was asked.
    pub host: String,
    /// Its answer, or why there was none.
    pub outcome: Result<(u16, Vec<u8>), NoAnswer>,
}

/// Looks names up, and refuses addresses outside the public network for those svapna asked for; any other name is the proxy's.
struct PublicOnly {
    lookup: Lookup,
    asked: Arc<Mutex<HashSet<String>>>,
    refused: Arc<AtomicBool>,
}

/// Only public addresses pass: it is made for a public server.
fn public() -> Option<OAuthAddressPolicy> {
    let base = Url::parse("https://svapna.invalid/").ok()?;
    Some(OAuthAddressPolicy::new(&base))
}

fn plain_host(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let is_checked = asked.contains(&plain_host(&host));
        drop(asked);
        let (lookup, refused) = (Arc::clone(&self.lookup), Arc::clone(&self.refused));
        Box::pin(async move {
            let found = tokio::task::spawn_blocking(move || lookup(&host)).await??;
            if !is_checked {
                return Ok(Box::new(found.into_iter()) as Addrs);
            }
            let count = found.len();
            let policy = public();
            let allowed: Vec<SocketAddr> = found
                .into_iter()
                .filter(|address| {
                    policy
                        .as_ref()
                        .is_some_and(|p| p.allows_resolved_ip(address.ip()))
                })
                .collect();
            if allowed.is_empty() && count > 0 {
                refused.store(true, Ordering::SeqCst);
                return Err(NoAnswer::Refused(Danger::Private).into());
            }
            Ok(Box::new(allowed.into_iter()) as Addrs)
        })
    }
}

/// The client of one server's sign-in.
pub struct Http {
    server: Url,
    is_this_pc: bool,
    around: Around,
    /// For the server's own address and, if it is on this PC, others on it; each is made at its first use, since that takes long.
    near: OnceLock<Option<reqwest::Client>>,
    far: OnceLock<Option<reqwest::Client>>,
    asked: Arc<Mutex<HashSet<String>>>,
    refused: Arc<AtomicBool>,
    limit: Duration,
    last: Mutex<Option<Last>>,
    /// The host of the last request, answered or not.
    asked_last: Mutex<Option<String>>,
    /// Every whole document a `GET` brought, the newest last.
    documents: Mutex<Vec<Vec<u8>>>,
    /// The status of each answer to a `GET`; 0 for none that counts.
    statuses: Mutex<Vec<u16>>,
}

impl fmt::Debug for Http {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Http").finish_non_exhaustive()
    }
}

impl Http {
    /// The client for the sign-in of the server at `address`, which passed the checks of the list.
    pub fn new(address: &str, limit: Duration, around: &Around) -> Option<Self> {
        let server = Url::parse(address).ok()?;
        let is_this_pc = is_this_pc(server.host().as_ref());
        Some(Self {
            around: around.clone(),
            near: OnceLock::new(),
            far: OnceLock::new(),
            server,
            is_this_pc,
            asked: Arc::default(),
            refused: Arc::default(),
            limit,
            last: Mutex::default(),
            asked_last: Mutex::default(),
            documents: Mutex::default(),
            statuses: Mutex::default(),
        })
    }

    /// A client without redirects and kept connections; `None` if it can't be made.
    fn make(&self, is_near: bool) -> Option<reqwest::Client> {
        let plain = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(0);
        if is_near && self.is_this_pc {
            return plain.no_proxy().build().ok();
        }
        let builder = match &self.around.proxy {
            None => plain,
            Some(proxy) => plain.proxy(reqwest::Proxy::all(proxy.as_str()).ok()?),
        };
        if is_near {
            return builder.build().ok();
        }
        let public_only = PublicOnly {
            lookup: Arc::clone(&self.around.lookup),
            asked: Arc::clone(&self.asked),
            refused: Arc::clone(&self.refused),
        };
        builder.dns_resolver(Arc::new(public_only)).build().ok()
    }

    /// Whether svapna may use an address by its text alone (A1, A2, A4).
    pub fn check(&self, text: &str) -> Result<Url, Danger> {
        let url = Url::parse(text).map_err(|_| Danger::Http)?;
        self.check_url(&url)?;
        Ok(url)
    }

    fn is_near(&self, url: &Url) -> bool {
        url.origin() == self.server.origin() || (self.is_this_pc && is_this_pc(url.host().as_ref()))
    }

    fn check_url(&self, url: &Url) -> Result<(), Danger> {
        let is_plain =
            url.username().is_empty() && url.password().is_none() && url.fragment().is_none();
        let is_near = self.is_near(url);
        let scheme_fits = url.scheme() == "https" || (url.scheme() == "http" && is_near);
        if !is_plain || !scheme_fits {
            return Err(Danger::Http);
        }
        if is_near {
            return Ok(());
        }
        let is_local = match url.host() {
            None => return Err(Danger::Http),
            Some(Host::Domain(name)) => {
                let name = plain_host(name);
                let last = name.rsplit('.').next();
                last == Some("localhost") || (last == Some("local") && name != "local")
            }
            Some(_) => !public().is_some_and(|policy| policy.allows_url(url)),
        };
        if is_local {
            return Err(Danger::Private);
        }
        Ok(())
    }

    /// What came of the last request.
    pub fn last(&self) -> Option<Last> {
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        last.clone()
    }

    /// The host that was asked last, also while its answer is awaited.
    pub fn asked_last(&self) -> Option<String> {
        let asked = self
            .asked_last
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }

    /// The documents the service and its sign-in server gave, the newest last.
    pub fn documents(&self) -> Vec<Vec<u8>> {
        let documents = self
            .documents
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        documents.clone()
    }

    /// Whether nobody the service's details name has any details: after the first document only 404s came.
    pub fn found_nothing_more(&self) -> bool {
        let statuses = self.statuses.lock().unwrap_or_else(PoisonError::into_inner);
        let first = statuses.iter().position(|status| *status == 200);
        let later = first.map_or(&[][..], |first| &statuses[first + 1..]);
        !later.is_empty() && later.iter().all(|status| *status == 404)
    }

    fn has_enough(&self) -> bool {
        let statuses = self.statuses.lock().unwrap_or_else(PoisonError::into_inner);
        statuses.len() >= MAX_DOCUMENTS
    }

    /// Sends one request by the rules of part 4.
    pub async fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, NoAnswer> {
        let host = request.uri().host().unwrap_or_default().to_owned();
        *self
            .asked_last
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(host.clone());
        let is_get = request.method() == Method::GET;
        let answer = if is_get && self.has_enough() {
            Err(NoAnswer::Unusable)
        } else {
            tokio::time::timeout(self.limit, self.follow(request))
                .await
                .unwrap_or(Err(NoAnswer::NotReached))
        };
        let answer = answer.and_then(|answer| {
            let is_fine = !is_get || !names_too_many(answer.body());
            is_fine.then_some(answer).ok_or(NoAnswer::Unusable)
        });
        let outcome = match &answer {
            Ok(answer) => Ok((answer.status().as_u16(), answer.body().clone())),
            Err(e) => Err(*e),
        };
        if is_get {
            let status = outcome.as_ref().map_or(0, |(status, _)| *status);
            let mut statuses = self.statuses.lock().unwrap_or_else(PoisonError::into_inner);
            statuses.push(status);
        }
        if is_get && let Ok((200, body)) = &outcome {
            let mut documents = self
                .documents
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            documents.push(body.clone());
        }
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(Last { host, outcome });
        answer
    }

    async fn follow(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, NoAnswer> {
        let mut request =
            reqwest::Request::try_from(request).map_err(|_| NoAnswer::Refused(Danger::Http))?;
        let is_get = request.method() == Method::GET;
        for _ in 0..=MAX_MOVES {
            self.check_url(request.url()).map_err(NoAnswer::Refused)?;
            let next = is_get.then(|| request.try_clone()).flatten();
            let from = request.url().clone();
            let answer = self.ask(request).await?;
            if !answer.status().is_redirection() {
                return whole(answer).await;
            }
            let to = answer.headers().get(header::LOCATION);
            let to = to
                .and_then(|to| to.to_str().ok())
                .and_then(|to| from.join(to).ok());
            let (Some(mut next), Some(to)) = (next, to) else {
                return Err(NoAnswer::Unusable);
            };
            if to.origin() != from.origin() {
                return Err(NoAnswer::Unusable);
            }
            *next.url_mut() = to;
            request = next;
        }
        Err(NoAnswer::Unusable)
    }

    async fn ask(&self, request: reqwest::Request) -> Result<reqwest::Response, NoAnswer> {
        let client = if self.is_near(request.url()) {
            self.near.get_or_init(|| self.make(true))
        } else {
            let host = plain_host(request.url().host_str().unwrap_or_default());
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            asked.insert(host);
            drop(asked);
            self.far.get_or_init(|| self.make(false))
        };
        let client = client.as_ref().ok_or(NoAnswer::NotReached)?;
        self.refused.store(false, Ordering::SeqCst);
        client.execute(request).await.map_err(|_| {
            if self.refused.load(Ordering::SeqCst) {
                NoAnswer::Refused(Danger::Private)
            } else {
                NoAnswer::NotReached
            }
        })
    }
}

/// Whether a service's details name more sign-in servers than svapna would ask.
fn names_too_many(document: &[u8]) -> bool {
    let fields: Option<Value> = serde_json::from_slice(document).ok();
    let servers = fields.as_ref().and_then(|f| f.get("authorization_servers"));
    let servers = servers.and_then(Value::as_array);
    servers.is_some_and(|servers| servers.len() > MAX_DOCUMENTS)
}

/// The whole answer, unless it is over the limit.
async fn whole(mut answer: reqwest::Response) -> Result<Response<Vec<u8>>, NoAnswer> {
    let mut body = Vec::new();
    // Somebody answered, so an answer that breaks off is one that can't be used.
    while let Some(piece) = answer.chunk().await.map_err(|_| NoAnswer::Unusable)? {
        if piece.len() > MAX_ANSWER_BYTES - body.len() {
            return Err(NoAnswer::Unusable);
        }
        body.extend_from_slice(&piece);
    }
    let mut whole = Response::new(body);
    *whole.status_mut() = answer.status();
    *whole.headers_mut() = answer.headers().clone();
    Ok(whole)
}

/// The library's way in; the client itself is shared with what svapna sends.
pub struct ForLibrary(pub Arc<Http>);

impl OAuthHttpClient for ForLibrary {
    fn execute(&self, request: OAuthHttpRequest) -> OAuthHttpClientFuture<'_> {
        Box::pin(async move { self.0.send(request.request).await.map_err(Into::into) })
    }
}
