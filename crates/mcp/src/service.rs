//! Tool servers that are services at an address (V2.6 MCP2 S1 to S5): svapna's own HTTP client under the library, which decides where a request may go.

use std::cell::RefCell;
use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::StreamExt as _;
use futures_util::stream::BoxStream;
use http::{HeaderName, HeaderValue};
use rmcp::model::{
    ClientJsonRpcMessage, ClientRequest, ErrorCode, ErrorData, JsonRpcError, RequestId,
    ServerJsonRpcMessage, ServerResult,
};
use rmcp::transport::common::client_side_sse::NeverRetry;
use rmcp::transport::streamable_http_client::{
    SseError, StreamableHttpClient, StreamableHttpClientTransportConfig, StreamableHttpError,
    StreamableHttpPostResponse, StreamableHttpResponseLimits,
};
use sse_stream::Sse;
use svapna_protocol::Secret;
use tokio::sync::watch;
use url::Url;

use crate::check::{is_authorization, is_this_pc};
use crate::fault::Fault;
use crate::live::MAX_MESSAGE_BYTES;
use crate::signin::{News, SignIn, Tell, missing_rights};
use crate::tools::has_bad_header_note;

/// How long an old service may take to name its second address.
const FIRST_EVENT: Duration = Duration::from_secs(5);
/// How many redirects one connection follows (S2).
const MAX_MOVES: usize = 3;
/// Stands in the data of an error that didn't name the call it ended; only svapna reads it.
const NAMELESS: &str = "svapna: this error didn't name its call";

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
    /// The sign-in, or the want of one, ended the request (V2.6 MCP6 part 8).
    SignIn(Fault),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(_) => f.write_str("the request failed"),
            Self::Moved(_) => f.write_str("the service sends requests elsewhere"),
            Self::SignIn(_) => f.write_str("the service wants another sign-in"),
        }
    }
}

impl Error for HttpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Http(e) => Some(e),
            Self::Moved(_) | Self::SignIn(_) => None,
        }
    }
}

tokio::task_local! {
    /// Where the answer to the request of this task wants to send it.
    static NEXT: RefCell<Option<Url>>;
}

#[derive(Debug, Default)]
struct Route {
    /// The address in use since the last redirect that was followed.
    current: Option<Arc<str>>,
    moves: usize,
}

/// The HTTP client of one connection.
#[derive(Clone)]
pub(crate) struct ServiceClient {
    http: reqwest::Client,
    entered: Url,
    route: Arc<Mutex<Route>>,
    bad_notes: Arc<AtomicUsize>,
    /// What the last request failed with, since the library doesn't always pass it on.
    noted: Arc<Mutex<Option<Fault>>>,
    /// Set when an answer in pieces breaks a limit; the library doesn't end the request then.
    cut: Arc<watch::Sender<Option<Fault>>>,
    /// Whether the service said that it no longer knows this connection's session.
    forgotten: Arc<AtomicBool>,
    sign_in: Option<Arc<SignIn>>,
    /// Whether the user entered an `Authorization` header.
    has_key: bool,
    tell: Tell,
}

impl fmt::Debug for ServiceClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceClient").finish_non_exhaustive()
    }
}

impl ServiceClient {
    /// The client for one connection; what it learns of the sign-in goes to `tell`.
    pub(crate) fn new(
        address: &Secret,
        headers: &[(String, Secret)],
        sign_in: Option<Arc<SignIn>>,
        tell: Tell,
    ) -> Result<Self, Fault> {
        let entered = Url::parse(address.expose()).map_err(|_| no_client())?;
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                // A 303 asks for another kind of request, which svapna doesn't make.
                if attempt.status() != http::StatusCode::SEE_OTHER {
                    let _ = NEXT.try_with(|next| next.replace(Some(attempt.url().clone())));
                }
                attempt.stop()
            }))
            .pool_max_idle_per_host(0);
        if is_this_pc(entered.host().as_ref()) {
            builder = builder.no_proxy();
        }
        Ok(Self {
            http: builder.build().map_err(|_| no_client())?,
            entered,
            route: Arc::default(),
            bad_notes: Arc::default(),
            noted: Arc::default(),
            cut: Arc::new(watch::Sender::new(None)),
            forgotten: Arc::default(),
            sign_in,
            has_key: headers.iter().any(|(name, _)| is_authorization(name)),
            tell,
        })
    }

    /// Sends a request with the newest token, and once more with another one after a 401 (V2.6 MCP6 U1, U6).
    async fn with_token<T, F>(
        &self,
        auth_header: Option<String>,
        by_call: bool,
        send: impl Fn(Option<String>) -> F,
    ) -> Outcome<T>
    where
        F: Future<Output = Outcome<T>> + Send,
    {
        let Some(sign_in) = &self.sign_in else {
            return send(auth_header)
                .await
                .inspect(|_| (self.tell)(News::Fine { by_call }))
                .map_err(|e| self.without_sign_in(e, by_call));
        };
        let ended = |fault: Fault| {
            if fault == Fault::SignInAgain {
                (self.tell)(News::Again);
            }
            StreamableHttpError::Client(HttpError::SignIn(fault))
        };
        let mut token = sign_in.token().await.map_err(ended)?;
        let mut is_second = false;
        loop {
            let refused = match send(Some(token.expose().to_owned())).await {
                Ok(answer) => {
                    (self.tell)(News::Fine { by_call });
                    return Ok(answer);
                }
                Err(e) => e,
            };
            match status_of(&refused) {
                Some(401) if is_second => return Err(ended(Fault::SignInAgain)),
                Some(401) => token = sign_in.after_401(&token).await.map_err(ended)?,
                Some(403) => return Err(ended(self.forbidden(&refused))),
                _ => return Err(refused),
            }
            is_second = true;
        }
    }

    /// What a 403 means with a sign-in (V2.6 MCP6 U7).
    fn forbidden(&self, refused: &StreamableHttpError<HttpError>) -> Fault {
        let challenge = refused.auth_challenge().unwrap_or_default();
        let rights = missing_rights(challenge, &self.entered);
        if rights.is_empty() {
            return Fault::NotPermitted;
        }
        (self.tell)(News::Lacks(rights));
        Fault::NeedsMoreRights
    }

    /// A 401 without a key and without a sign-in asks for one, whatever its challenge says (V2.6 MCP6 part 8).
    fn without_sign_in(
        &self,
        e: StreamableHttpError<HttpError>,
        by_call: bool,
    ) -> StreamableHttpError<HttpError> {
        if self.has_key || status_of(&e) != Some(401) {
            return e;
        }
        let challenge = e.auth_challenge().map(str::to_owned);
        (self.tell)(News::Needed { challenge, by_call });
        StreamableHttpError::Client(HttpError::SignIn(Fault::NeedsSignIn))
    }

    fn headers(entered: &[(String, Secret)]) -> Result<Headers, Fault> {
        let mut headers = Headers::new();
        for (name, value) in entered {
            let bad = || Fault::EnterKeyAgain {
                field: "key".to_owned(),
            };
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| bad())?;
            let mut value = HeaderValue::from_str(value.expose()).map_err(|_| bad())?;
            value.set_sensitive(true);
            headers.insert(name, value);
        }
        Ok(headers)
    }

    /// The library's settings for this connection (S3, S4).
    pub(crate) fn config(
        address: &Secret,
        headers: &[(String, Secret)],
    ) -> Result<StreamableHttpClientTransportConfig, Fault> {
        let headers = Self::headers(headers)?;
        let mut config = StreamableHttpClientTransportConfig::with_uri(address.expose().to_owned())
            .custom_headers(headers)
            .reinit_on_expired_session(false)
            .max_sse_event_size(MAX_MESSAGE_BYTES)
            .max_json_response_size(MAX_MESSAGE_BYTES);
        config.retry_config = Arc::new(NeverRetry::default());
        Ok(config)
    }

    /// Tools the library drops before svapna sees the list, for their header notes (L3).
    pub(crate) fn dropped_tools(&self) -> usize {
        self.bad_notes.load(Ordering::Relaxed)
    }

    /// Whether only a new connection can go on (S6).
    pub(crate) fn is_forgotten(&self) -> bool {
        self.forgotten.load(Ordering::Relaxed)
    }

    fn route(&self) -> std::sync::MutexGuard<'_, Route> {
        self.route.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn address(&self, given: Arc<str>) -> Arc<str> {
        self.route().current.clone().unwrap_or(given)
    }

    fn note(&self, fault: Option<Fault>) {
        *self.noted.lock().unwrap_or_else(PoisonError::into_inner) = fault;
    }

    /// What the last request failed with.
    pub(crate) fn noted(&self) -> Option<Fault> {
        self.noted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits until an answer was cut.
    pub(crate) async fn was_cut(&self) -> Fault {
        let mut cut = self.cut.subscribe();
        let fault = cut.wait_for(Option::is_some).await.ok();
        fault
            .and_then(|fault| fault.clone())
            .unwrap_or(Fault::ConnectionBroke)
    }

    /// Whether the service only knows the form of 2024, whose stream begins with a second address; that one is never asked (part 4, S5).
    pub(crate) async fn is_of_2024(&self, headers: &[(String, Secret)]) -> bool {
        let Ok(headers) = Self::headers(headers) else {
            return false;
        };
        let address: Arc<str> = String::from(self.entered.clone()).into();
        let first = async {
            let mut events = self
                .get_stream(address, None, None, None, headers)
                .await
                .ok()?;
            events.next().await?.ok()?.event
        };
        let first = tokio::time::timeout(FIRST_EVENT, first).await;
        first.ok().flatten().as_deref() == Some("endpoint")
    }

    /// Where a request goes on after a redirect; an error when svapna doesn't go there (S2).
    fn moved(&self, next: Option<Url>, may_follow: bool) -> Result<Option<Arc<str>>, HttpError> {
        let mut route = self.route();
        let Some(next) = next else {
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

    /// The answer to the request `asked`, with the tools counted that the library will drop, and a stream's fault noted.
    fn watched(
        &self,
        answer: StreamableHttpPostResponse,
        drops_tools: bool,
        asked: Option<Asked>,
    ) -> StreamableHttpPostResponse {
        match answer {
            StreamableHttpPostResponse::Json(mut message, session) => {
                if let (ServerJsonRpcMessage::Error(error), Some(asked)) = (&mut message, asked) {
                    let id = error.id.as_ref();
                    let is_nameless = !id.is_some_and(is_of_svapna);
                    let names_another = id.map(ToString::to_string) != Some(asked.id.to_string());
                    // Many services refuse a lost session this way instead of with a 404; one that failed inside may still know it (S6).
                    if is_nameless
                        && asked.has_session
                        && error.error.code != ErrorCode::INTERNAL_ERROR
                    {
                        self.forgotten.store(true, Ordering::Relaxed);
                    }
                    asked.claim(error, names_another);
                }
                if drops_tools {
                    let bad = bad_notes_in(&message);
                    self.bad_notes.fetch_add(bad, Ordering::Relaxed);
                }
                StreamableHttpPostResponse::Json(message, session)
            }
            StreamableHttpPostResponse::Sse(events, session) => {
                let me = self.clone();
                let events = events.filter_map(move |event| {
                    let event = match (&asked, event) {
                        (Some(asked), Ok(event)) => claimed(event, asked).map(Ok),
                        (_, event) => Some(event),
                    };
                    std::future::ready(event)
                });
                let events = events.inspect(move |event| match event {
                    Ok(event) if drops_tools => {
                        let data = event.data.as_deref().unwrap_or_default();
                        // Only a list has inputs to look at; most events aren't one.
                        if data.contains("x-mcp-header")
                            && let Ok(message) = serde_json::from_str(data)
                        {
                            let bad = bad_notes_in(&message);
                            me.bad_notes.fetch_add(bad, Ordering::Relaxed);
                        }
                    }
                    Err(e) if e.to_string().contains("exceeded the maximum size") => {
                        me.cut.send_replace(Some(Fault::TooLarge {
                            limit_mb: MAX_MESSAGE_BYTES / (1024 * 1024),
                        }));
                    }
                    _ => {}
                });
                StreamableHttpPostResponse::Sse(events.boxed(), session)
            }
            answer => answer,
        }
    }
}

/// The request that an HTTP answer belongs to.
struct Asked {
    id: RequestId,
    is_call: bool,
    has_session: bool,
}

impl Asked {
    /// Makes an error the answer to this request (S7).
    fn claim(&self, error: &mut JsonRpcError, names_another: bool) {
        error.id = Some(self.id.clone());
        if names_another && self.is_call {
            error.error.data = Some(NAMELESS.into());
        }
    }
}

/// Whether an error came without naming its call, so that the call may have run (S7).
pub(crate) fn is_nameless(error: &ErrorData) -> bool {
    error.data.as_ref().and_then(serde_json::Value::as_str) == Some(NAMELESS)
}

/// An event of a request's stream (S7): an error that names no request answers this one, and one that names another is left out, since the library would take it for the end of the stream.
fn claimed(mut event: Sse, asked: &Asked) -> Option<Sse> {
    #[derive(serde::Deserialize)]
    struct Head {
        error: Option<serde::de::IgnoredAny>,
    }
    let data = event.data.as_deref().unwrap_or_default();
    let is_error = data.contains("\"error\"")
        && serde_json::from_str::<Head>(data).is_ok_and(|head| head.error.is_some());
    if is_error && let Ok(ServerJsonRpcMessage::Error(mut error)) = serde_json::from_str(data) {
        if let Some(id) = error.id.as_ref().filter(|id| is_of_svapna(id)) {
            let is_ours = id.to_string() == asked.id.to_string();
            return is_ours.then_some(event);
        }
        asked.claim(&mut error, true);
        if let Ok(data) = serde_json::to_string(&ServerJsonRpcMessage::Error(error)) {
            event.data = Some(data);
        }
    }
    Some(event)
}

/// svapna's requests have numbers, which some services give back as text.
fn is_of_svapna(id: &RequestId) -> bool {
    match id {
        RequestId::Number(_) => true,
        RequestId::String(id) => id.parse::<i64>().is_ok(),
    }
}

fn bad_notes_in(message: &ServerJsonRpcMessage) -> usize {
    let ServerJsonRpcMessage::Response(response) = message else {
        return 0;
    };
    let ServerResult::ListToolsResult(list) = &response.result else {
        return 0;
    };
    list.tools
        .iter()
        .filter(|tool| has_bad_header_note(&tool.input_schema))
        .count()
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
        let asked = match &message {
            ClientJsonRpcMessage::Request(request) => Some(Asked {
                id: request.id.clone(),
                is_call,
                has_session: session_id.is_some(),
            }),
            _ => None,
        };
        // From this version on the library drops tools with a bad header note; before, svapna finds them in the list.
        let drops_tools = custom_headers
            .get(&HeaderName::from_static("mcp-protocol-version"))
            .is_some_and(|version| version.as_bytes() >= b"2026-07-28".as_slice());
        let first = self.address(uri);
        let answer = self
            .with_token(auth_header, is_call, |auth_header| {
                let (mut address, message) = (self.address(Arc::clone(&first)), message.clone());
                let (session_id, custom_headers) = (session_id.clone(), custom_headers.clone());
                async move {
                    loop {
                        let request = async {
                            let answer = self
                                .http
                                .post_message_with_response_limits(
                                    address,
                                    message.clone(),
                                    session_id.clone(),
                                    auth_header.clone(),
                                    custom_headers.clone(),
                                    limits,
                                )
                                .await;
                            (answer, NEXT.with(RefCell::take))
                        };
                        let (answer, next) = NEXT.scope(RefCell::default(), request).await;
                        match self.moved(next, !is_call) {
                            Ok(Some(next)) => address = next,
                            Ok(None) => return answer.map_err(own),
                            Err(e) => return Err(StreamableHttpError::Client(e)),
                        }
                    }
                }
            })
            .await;
        self.note(answer.as_ref().err().and_then(http_fault));
        let is_refused = match &answer {
            Err(StreamableHttpError::SessionExpired) => true,
            Err(StreamableHttpError::UnexpectedServerResponse(text)) => {
                session_id.is_some() && text.starts_with("HTTP 400")
            }
            _ => false,
        };
        if is_refused {
            self.forgotten.store(true, Ordering::Relaxed);
        }
        answer.map(|answer| self.watched(answer, drops_tools, asked))
    }

    async fn delete_session(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Outcome<()> {
        let address = self.address(uri);
        self.with_token(auth_header, false, |auth_header| {
            let (address, session_id) = (Arc::clone(&address), Arc::clone(&session_id));
            let custom_headers = custom_headers.clone();
            async move {
                self.http
                    .delete_session(address, session_id, auth_header, custom_headers)
                    .await
                    .map_err(own)
            }
        })
        .await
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
        self.with_token(auth_header, false, |auth_header| {
            let (address, session_id) = (Arc::clone(&address), session_id.clone());
            let (last_event_id, custom_headers) = (last_event_id.clone(), custom_headers.clone());
            async move {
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
        })
        .await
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
        E::Client(HttpError::Http(e)) => request_fault(e),
        E::Client(HttpError::SignIn(fault)) => fault.clone(),
        // Only with a key; without one the sign-in has spoken already.
        E::AuthRequired(_) | E::InsufficientScope(_) => Fault::WrongKey,
        E::HttpStatus(e) if e.status == 429 => Fault::Busy {
            retry_after: e.retry_after.as_deref().and_then(wait_of),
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
        | E::MissingSessionIdInResponse => Fault::NotAToolServer,
        E::SessionExpired => Fault::ConnectionBroke,
        E::ResponseBodyTooLarge { max_size } => Fault::TooLarge {
            limit_mb: max_size / (1024 * 1024),
        },
        _ => return None,
    })
}

/// The status of a refused request, as far as the sign-in goes.
fn status_of(e: &StreamableHttpError<HttpError>) -> Option<u16> {
    use StreamableHttpError as E;
    match e {
        E::AuthRequired(_) => Some(401),
        E::InsufficientScope(_) => Some(403),
        E::HttpStatus(e) => Some(e.status),
        E::UnexpectedServerResponse(text) if text.starts_with("HTTP 401") => Some(401),
        E::UnexpectedServerResponse(text) if text.starts_with("HTTP 403") => Some(403),
        E::Client(HttpError::Http(e)) => e.status().map(|status| status.as_u16()),
        _ => None,
    }
}

/// `Retry-After` as words when it is a number; a service's text never stands in svapna's sentence.
fn wait_of(value: &str) -> Option<String> {
    match value.trim().parse::<u64>().ok()? {
        1 => Some("1 second".to_owned()),
        seconds => Some(format!("{seconds} seconds")),
    }
}

fn request_fault(e: &reqwest::Error) -> Fault {
    if !e.is_connect() {
        return Fault::ConnectionBroke;
    }
    let mut words = String::new();
    let mut next: Option<&(dyn Error + 'static)> = Some(e);
    while let Some(error) = next {
        words.push_str(&error.to_string().to_ascii_lowercase());
        words.push('\n');
        next = error.source();
    }
    if words.contains("certificate") {
        return Fault::NotProved;
    }
    let why = if words.contains("dns") {
        "its name isn't known"
    } else {
        "nothing answers at its address"
    };
    Fault::NotReached {
        why: why.to_owned(),
    }
}
