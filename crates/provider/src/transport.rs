//! The providers' HTTP transport (F1): each is made for one endpoint, and its key goes only there, in one sensitive header (G1, N2, Claude C1 N4).

use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use svapna_protocol::Secret;

use crate::clock::BoxFuture;
use crate::scrub::contains_key;

/// reqwest's connect timeout (G7, V15).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Where one provider's requests go; a request names only a path (Claude C1 N4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    /// The origin, `https` and nothing after the host.
    pub origin: &'static str,
    /// The header that carries the key.
    pub key_header: &'static str,
    /// Headers every request carries.
    pub headers: &'static [(&'static str, &'static str)],
}

impl Endpoint {
    /// The address of `path`, which can't lead anywhere but to this origin.
    /// # Errors
    /// `Build` when the origin isn't a plain `https` one, or the path isn't exactly a path and a query.
    pub fn url(&self, path: &str) -> Result<reqwest::Url, TransportError> {
        let parse = |text: &str| reqwest::Url::parse(text).map_err(|_| TransportError::Build);
        let root = parse(self.origin)?;
        let has_login = !root.username().is_empty() || root.password().is_some();
        let is_whole = root.as_str() == format!("{}/", self.origin);
        let is_plain = root.scheme() == "https" && !has_login && is_whole;
        let url = parse(&format!("{}{path}", self.origin))?;
        let kept = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_owned(),
        };
        let same = url.origin() == root.origin() && kept == path && !path.starts_with("//");
        if is_plain && same {
            Ok(url)
        } else {
            Err(TransportError::Build)
        }
    }
}

/// Headers a request may never add: they carry a key or name another host.
const KEPT_HEADERS: [&str; 6] = [
    "authorization",
    "proxy-authorization",
    "x-api-key",
    "x-goog-api-key",
    "cookie",
    "host",
];

/// One HTTP request to a provider.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// The method, for example `POST`.
    pub method: String,
    /// The path and query, e.g. `/v1/models/gemini-helium:streamGenerateContent?alt=sse`.
    pub path: String,
    /// The key, for the endpoint's key header only.
    pub api_key: Secret,
    /// More headers, none of which may hold a secret ([`HttpRequest::check`]).
    pub headers: Vec<(String, String)>,
    /// The JSON body.
    pub body: Vec<u8>,
}

impl HttpRequest {
    /// Whether its own headers may go out; asked before anything is sent (Claude C1 N4).
    /// # Errors
    /// `Build` when one is kept for the endpoint, or holds the key.
    pub fn check(&self) -> Result<(), TransportError> {
        let is_bad = |(name, value): &(String, String)| {
            KEPT_HEADERS
                .iter()
                .any(|kept| name.eq_ignore_ascii_case(kept))
                || contains_key(value, self.api_key.expose())
        };
        if self.headers.iter().any(is_bad) {
            return Err(TransportError::Build);
        }
        Ok(())
    }
}

/// A response: status, headers and a body read chunk by chunk.
pub struct HttpResponse {
    /// The HTTP status code.
    pub status: u16,
    /// The response headers, names lower-cased, in arrival order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Box<dyn ResponseBody>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .finish_non_exhaustive()
    }
}

impl HttpResponse {
    /// The first header with this (lower-case) name.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

/// The first of `headers` with this name.
pub(crate) fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// A response body. Dropping it closes the connection.
pub trait ResponseBody: Send {
    /// The next chunk as it arrived from the network, `None` at the end.
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>>;
}

/// A transport failure; it carries no request text, so it can never hold the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// The connection could not be made (refused, DNS, TLS, connect timeout).
    Connect,
    /// The request or the body failed part way.
    Io,
    /// The request could not be built (e.g. a key that is not a valid header value).
    Build,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Connect => "the connection could not be made",
            Self::Io => "the connection failed",
            Self::Build => "the request could not be built",
        })
    }
}

impl std::error::Error for TransportError {}

/// Sends HTTP requests (F1).
pub trait Transport: Send + Sync {
    /// Sends one request and resolves when the response headers arrive; dropping it aborts the request.
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>>;
}

/// reqwest over rustls: HTTPS only, no redirects (V16), no retries (V9), 30 s connect timeout (G7).
#[derive(Debug)]
pub struct ReqwestTransport {
    endpoint: Endpoint,
    client: OnceLock<reqwest::Client>,
}

impl ReqwestTransport {
    /// A transport to one endpoint.
    #[must_use]
    pub const fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            client: OnceLock::new(),
        }
    }

    fn client(&self) -> Result<reqwest::Client, TransportError> {
        if let Some(client) = self.client.get() {
            return Ok(client.clone());
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .https_only(true)
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|_| TransportError::Build)?;
        Ok(self.client.get_or_init(|| client).clone())
    }
}

impl Transport for ReqwestTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let (client, endpoint) = (self.client(), self.endpoint);
        Box::pin(async move {
            request.check()?;
            let url = endpoint.url(&request.path)?;
            let client = client?;
            let method = reqwest::Method::from_bytes(request.method.as_bytes())
                .map_err(|_| TransportError::Build)?;
            let mut key = reqwest::header::HeaderValue::from_str(request.api_key.expose())
                .map_err(|_| TransportError::Build)?;
            key.set_sensitive(true);
            let mut sent = client
                .request(method, url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .header(endpoint.key_header, key);
            for (name, value) in endpoint.headers {
                sent = sent.header(*name, *value);
            }
            for (name, value) in request.headers {
                sent = sent.header(name, value);
            }
            let response = sent.body(request.body).send().await.map_err(|e| {
                if e.is_connect() || e.is_timeout() {
                    TransportError::Connect
                } else {
                    TransportError::Io
                }
            })?;
            let status = response.status().as_u16();
            let headers = response
                .headers()
                .iter()
                .filter_map(|(name, value)| {
                    value
                        .to_str()
                        .ok()
                        .map(|v| (name.as_str().to_ascii_lowercase(), v.to_owned()))
                })
                .collect();
            Ok(HttpResponse {
                status,
                headers,
                body: Box::new(ReqwestBody(response)),
            })
        })
    }
}

struct ReqwestBody(reqwest::Response);

impl ResponseBody for ReqwestBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            match self.0.chunk().await {
                Ok(chunk) => Ok(chunk.map(|bytes| bytes.to_vec())),
                Err(_) => Err(TransportError::Io),
            }
        })
    }
}
