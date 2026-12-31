//! Tool servers that are services at an address (V2.6 MCP2 S1 to S5): svapna's own HTTP client under the library, which decides where a request may go.

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::stream::BoxStream;
use http::{HeaderName, HeaderValue};
use rmcp::model::{ClientJsonRpcMessage, ClientRequest, ServerJsonRpcMessage, ServerResult};
use rmcp::transport::common::client_side_sse::NeverRetry;
use rmcp::transport::streamable_http_client::{
    SseError, StreamableHttpClient, StreamableHttpClientTransportConfig, StreamableHttpError,
    StreamableHttpPostResponse, StreamableHttpResponseLimits,
};
use sse_stream::Sse;
use svapna_protocol::Secret;
use url::{Host, Url};

use crate::fault::{Fault, server_words};
use crate::live::MAX_MESSAGE_BYTES;
use crate::tools::has_bad_header_note;

/// How many redirects one connection follows (S2).
const MAX_MOVES: usize = 3;

type Headers = HashMap<HeaderName, HeaderValue>;
type Outcome<T> = Result<T, StreamableHttpError<HttpError>>;
type Events = BoxStream<'static, Result<Sse, SseError>>;

/// What went wrong below the library.
#[derive(Debug)]
pub(crate) enum HttpError {
    /// The request failed.
    Http(reqwest::Error),
    /// The service sends svapna to an address it doesn't go to, or in a circle.
    Moved(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(_) => f.write_str("the request failed"),
            Self::Moved(_) => f.write_str("the service sends requests elsewhere"),
        }
    }
}

impl Error for HttpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Http(e) => Some(e),
            Self::Moved(_) => None,
        }
    }
}

#[derive(Debug, Default)]
struct Route {
    /// Where the last answer wanted to send the request.
    next: Option<Url>,
    /// The address in use since the last redirect that was followed.
    current: Option<Arc<str>>,
    moves: usize,
}

/// The HTTP client of one connection.
#[derive(Debug, Clone)]
pub(crate) struct ServiceClient {
    http: reqwest::Client,
    entered: Url,
    route: Arc<Mutex<Route>>,
    bad_notes: Arc<AtomicUsize>,
}

fn is_this_pc(address: &Url) -> bool {
    match address.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

impl ServiceClient {
    pub(crate) fn new(address: &Secret) -> Result<Self, Fault> {
        let entered = Url::parse(address.expose()).map_err(|_| no_client())?;
        let route = Arc::new(Mutex::new(Route::default()));
        let seen = Arc::clone(&route);
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                let mut route = seen.lock().unwrap_or_else(PoisonError::into_inner);
                route.next = Some(attempt.url().clone());
                attempt.stop()
            }))
            .pool_max_idle_per_host(0);
        if is_this_pc(&entered) {
            builder = builder.no_proxy();
        }
        Ok(Self {
            http: builder.build().map_err(|_| no_client())?,
            entered,
            route,
            bad_notes: Arc::default(),
        })
    }

    /// The library's settings for this connection (S3, S4).
    pub(crate) fn config(
        address: &Secret,
        header: Option<&(String, Secret)>,
    ) -> Result<StreamableHttpClientTransportConfig, Fault> {
        let mut headers = Headers::new();
        if let Some((name, value)) = header {
            let bad = |_| Fault::EnterKeyAgain {
                field: "key".to_owned(),
            };
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| bad(()))?;
            let mut value = HeaderValue::from_str(value.expose()).map_err(|_| bad(()))?;
            value.set_sensitive(true);
            headers.insert(name, value);
        }
        let mut config = StreamableHttpClientTransportConfig::with_uri(address.expose().to_owned())
            .custom_headers(headers)
            .reinit_on_expired_session(false)
            .max_sse_event_size(MAX_MESSAGE_BYTES)
            .max_json_response_size(MAX_MESSAGE_BYTES);
        config.retry_config = Arc::new(NeverRetry);
        Ok(config)
    }

    /// Tools the library drops before svapna sees the list, for their header notes (L3).
    pub(crate) fn dropped_tools(&self) -> usize {
        self.bad_notes.load(Ordering::Relaxed)
    }

    fn route(&self) -> std::sync::MutexGuard<'_, Route> {
        self.route.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn address(&self, given: Arc<str>) -> Arc<str> {
        let mut route = self.route();
        route.next = None;
        route.current.clone().unwrap_or(given)
    }

    /// Where a request goes on after a redirect; an error when svapna doesn't go there (S2).
    fn moved(&self, may_follow: bool) -> Result<Option<Arc<str>>, HttpError> {
        let mut route = self.route();
        let Some(next) = route.next.take() else {
            return Ok(None);
        };
        let same = next.origin() == self.entered.origin();
        if !same || !may_follow || route.moves >= MAX_MOVES {
            return Err(HttpError::Moved(without_query(next)));
        }
        route.moves += 1;
        let next: Arc<str> = String::from(next).into();
        route.current = Some(Arc::clone(&next));
        Ok(Some(next))
    }

    fn count_bad_notes(&self, answer: &StreamableHttpPostResponse) {
        if let StreamableHttpPostResponse::Json(ServerJsonRpcMessage::Response(response), _) =
            answer
            && let ServerResult::ListToolsResult(list) = &response.result
        {
            let bad = list
                .tools
                .iter()
                .filter(|tool| has_bad_header_note(&tool.input_schema))
                .count();
            self.bad_notes.fetch_add(bad, Ordering::Relaxed);
        }
    }
}

fn without_query(mut address: Url) -> String {
    address.set_query(None);
    address.set_fragment(None);
    let _ = address.set_password(None);
    let _ = address.set_username("");
    address.into()
}

fn no_client() -> Fault {
    Fault::NotReached {
        why: "svapna couldn't set up the connection".to_owned(),
    }
}

/// The library's error with svapna's own type inside.
fn own(e: StreamableHttpError<reqwest::Error>) -> StreamableHttpError<HttpError> {
    use StreamableHttpError as E;
    match e {
        E::Client(e) => E::Client(HttpError::Http(e)),
        E::Sse(e) => E::Sse(e),
        E::Io(e) => E::Io(e),
        E::HttpStatus(e) => E::HttpStatus(e),
        E::UnexpectedEndOfStream => E::UnexpectedEndOfStream,
        E::UnexpectedServerResponse(text) => E::UnexpectedServerResponse(text),
        E::ResponseBodyTooLarge { max_size } => E::ResponseBodyTooLarge { max_size },
        E::UnexpectedContentType(kind) => E::UnexpectedContentType(kind),
        E::ServerDoesNotSupportSse => E::ServerDoesNotSupportSse,
        E::ServerDoesNotSupportDeleteSession => E::ServerDoesNotSupportDeleteSession,
        E::Deserialize(e) => E::Deserialize(e),
        E::MissingSessionIdInResponse => E::MissingSessionIdInResponse,
        E::AuthRequired(e) => E::AuthRequired(e),
        E::InsufficientScope(e) => E::InsufficientScope(e),
        E::ReservedHeaderConflict(name) => E::ReservedHeaderConflict(name),
        E::SessionExpired => E::SessionExpired,
        _ => E::TransportChannelClosed,
    }
}

impl StreamableHttpClient for ServiceClient {
    type Error = HttpError;

    async fn post_message(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Outcome<StreamableHttpPostResponse> {
        let mut limits = StreamableHttpResponseLimits::default();
        limits.max_sse_event_size = MAX_MESSAGE_BYTES;
        limits.max_json_response_size = MAX_MESSAGE_BYTES;
        self.post_message_with_response_limits(
            uri,
            message,
            session_id,
            auth_header,
            custom_headers,
            limits,
        )
        .await
    }

    async fn post_message_with_response_limits(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        auth_header: Option<String>,
        custom_headers: Headers,
        limits: StreamableHttpResponseLimits,
    ) -> Outcome<StreamableHttpPostResponse> {
        let is_call = matches!(&message, ClientJsonRpcMessage::Request(request)
            if matches!(request.request, ClientRequest::CallToolRequest(_)));
        let mut address = self.address(uri);
        loop {
            let answer = self
                .http
                .post_message_with_response_limits(
                    address,
                    message.clone(),
                    session_id.clone(),
                    auth_header.clone(),
                    custom_headers.clone(),
                    limits.clone(),
                )
                .await;
            if let Some(next) = self.moved(!is_call).map_err(StreamableHttpError::Client)? {
                address = next;
                continue;
            }
            let answer = answer.map_err(own)?;
            self.count_bad_notes(&answer);
            return Ok(answer);
        }
    }

    async fn delete_session(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Outcome<()> {
        let address = self.address(uri);
        self.http
            .delete_session(address, session_id, auth_header, custom_headers)
            .await
            .map_err(own)
    }

    async fn get_stream(
        &self,
        uri: Arc<str>,
        session_id: Option<Arc<str>>,
        last_event_id: Option<String>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Outcome<Events> {
        self.get_stream_with_max_sse_event_size(
            uri,
            session_id,
            last_event_id,
            auth_header,
            custom_headers,
            MAX_MESSAGE_BYTES,
        )
        .await
    }

    async fn get_stream_with_max_sse_event_size(
        &self,
        uri: Arc<str>,
        session_id: Option<Arc<str>>,
        last_event_id: Option<String>,
        auth_header: Option<String>,
        custom_headers: Headers,
        max_sse_event_size: usize,
    ) -> Outcome<Events> {
        let address = self.address(uri);
        self.http
            .get_stream_with_max_sse_event_size(
                address,
                session_id,
                last_event_id,
                auth_header,
                custom_headers,
                max_sse_event_size,
            )
            .await
            .map_err(own)
    }
}

/// What an error of the connection means, looked for in the whole chain of causes.
pub(crate) fn fault_in(error: &(dyn Error + 'static)) -> Option<Fault> {
    let mut next = Some(error);
    while let Some(error) = next {
        if let Some(e) = error.downcast_ref::<StreamableHttpError<HttpError>>()
            && let Some(fault) = http_fault(e)
        {
            return Some(fault);
        }
        next = error.source();
    }
    None
}

fn http_fault(e: &StreamableHttpError<HttpError>) -> Option<Fault> {
    use StreamableHttpError as E;
    Some(match e {
        E::Client(HttpError::Moved(address)) => Fault::MovedTo {
            address: address.clone(),
        },
        E::Client(HttpError::Http(e)) => request_fault(e)?,
        E::AuthRequired(e) => refused_key(&e.www_authenticate_header),
        E::InsufficientScope(_) => Fault::WrongKey,
        E::HttpStatus(e) if e.status == 429 => Fault::Busy {
            retry_after: e.retry_after.as_deref().map(wait_of),
        },
        E::HttpStatus(e) => Fault::ServerError { status: e.status },
        E::UnexpectedServerResponse(text)
            if text.starts_with("HTTP 401") || text.starts_with("HTTP 403") =>
        {
            Fault::WrongKey
        }
        E::UnexpectedServerResponse(_)
        | E::UnexpectedContentType(_)
        | E::Deserialize(_)
        | E::MissingSessionIdInResponse
        | E::SessionExpired => Fault::NotAToolServer,
        E::ResponseBodyTooLarge { max_size } => Fault::TooLarge {
            limit_mb: max_size / (1024 * 1024),
        },
        _ => return None,
    })
}

/// A challenge with a login description means a browser login (T-MCP2-20).
fn refused_key(challenge: &str) -> Fault {
    let challenge = challenge.to_ascii_lowercase();
    if challenge.contains("resource_metadata") || challenge.contains("authorization_uri") {
        Fault::NeedsBrowserLogin
    } else {
        Fault::WrongKey
    }
}

/// `Retry-After` as words: seconds, or the date the service gave.
fn wait_of(value: &str) -> String {
    match value.trim().parse::<u64>() {
        Ok(1) => "1 second".to_owned(),
        Ok(seconds) => format!("{seconds} seconds"),
        Err(_) => server_words(value, false),
    }
}

/// `None` for a connection that broke after the request was sent.
fn request_fault(e: &reqwest::Error) -> Option<Fault> {
    if !e.is_connect() {
        return None;
    }
    let mut words = String::new();
    let mut next: Option<&(dyn Error + 'static)> = Some(e);
    while let Some(error) = next {
        words.push_str(&error.to_string().to_ascii_lowercase());
        words.push('\n');
        next = error.source();
    }
    if words.contains("certificate") {
        return Some(Fault::NotProved);
    }
    let why = if words.contains("dns") {
        "its name isn't known"
    } else {
        "nothing answers at its address"
    };
    Some(Fault::NotReached {
        why: why.to_owned(),
    })
}
