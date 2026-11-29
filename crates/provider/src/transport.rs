//! The provider's HTTP transport (F1); the key only goes in a sensitive `x-goog-api-key` header (G1, N2).

use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use svapna_protocol::Secret;

use crate::clock::BoxFuture;

/// Gemini's API origin. Requests carry only the path.
pub const GEMINI_ORIGIN: &str = "https://generativelanguage.googleapis.com";

/// The header that carries the key (G1).
pub const API_KEY_HEADER: &str = "x-goog-api-key";

/// reqwest's connect timeout (G7, V15).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// One HTTP request to Gemini.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// The method, for example `POST`.
    pub method: String,
    /// The path and query, e.g. `/v1beta/models/gemini-4-hydrogen:streamGenerateContent?alt=sse`.
    pub path: String,
    /// The key, for the `x-goog-api-key` header only.
    pub api_key: Secret,
    /// The JSON body.
    pub body: Vec<u8>,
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
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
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
#[derive(Debug, Default)]
pub struct ReqwestTransport {
    client: OnceLock<reqwest::Client>,
}

impl ReqwestTransport {
    /// A transport for Gemini's API.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
        let client = self.client();
        Box::pin(async move {
            let client = client?;
            let method = reqwest::Method::from_bytes(request.method.as_bytes())
                .map_err(|_| TransportError::Build)?;
            let mut key = reqwest::header::HeaderValue::from_str(request.api_key.expose())
                .map_err(|_| TransportError::Build)?;
            key.set_sensitive(true);
            let url = format!("{GEMINI_ORIGIN}{}", request.path);
            let response = client
                .request(method, url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .header(API_KEY_HEADER, key)
                .body(request.body)
                .send()
                .await
                .map_err(|e| {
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
