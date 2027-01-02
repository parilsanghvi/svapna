//! One open connection to a tool server (V2.6 MCP2 L1, L2, L5, C1 to C4): how it starts, its tool list, and one call at a time or several.

use std::error::Error;
use std::fmt;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ClientConfig, ClientRequest,
    ContentBlock, ElicitRequestParams, ElicitResult, ErrorCode, ErrorData, ListToolsRequest,
    PaginatedRequestParams, ProtocolVersion, ResourceContents, ServerResult, SubscriptionFilter,
};
#[expect(deprecated, reason = "older servers still ask in these ways")]
use rmcp::model::{CreateMessageRequestParams, CreateMessageResult, ListRootsResult};
use rmcp::service::{
    ClientInitializeError, ClientLifecycleMode, ClientServiceExt as _, NotificationContext,
    RequestContext, RunningService, RunningServiceCancellationToken, ServiceError,
};
use rmcp::transport::IntoTransport;
use rmcp::transport::async_rw::AsyncRwTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransport;
use rmcp::{ClientHandler, RoleClient};
use serde_json::{Map, Value};
use svapna_protocol::Secret;
use tokio::sync::watch;

use crate::book::Seen;
use crate::fault::{CallFailure, Fault, server_words, without_escapes};
use crate::live::MAX_MESSAGE_BYTES;
use crate::program::{Admitted, Pipes, Program};
use crate::service::{ServiceClient, fault_in, is_nameless};
use crate::tools::{Pages, ToolList};

/// The values shorter than this aren't blanked out: they are words like `true` (point 34).
const MIN_HIDDEN_CHARS: usize = 8;
/// What stands where a kept value was.
const HIDDEN: &str = "[hidden by svapna]";

/// One part of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Text of the server, an attached document's included.
    Text(String),
    /// Something svapna can't show, such as a picture, with its kind as the server names it.
    LeftOut {
        /// What it is.
        what: LeftOut,
        /// Its media type, if the server gave one.
        media_type: Option<String>,
    },
}

/// What a result held besides text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOut {
    /// A picture.
    Picture,
    /// A sound.
    Sound,
    /// A file that isn't text.
    File,
}

/// What a tool gave back.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// Its parts, in order.
    pub parts: Vec<Part>,
    /// The same as data, when the server sends that.
    pub data: Option<Value>,
    /// Whether the tool itself says that it failed.
    pub is_error: bool,
}

/// svapna's side of the connection: it offers nothing and answers no question (C3).
#[derive(Debug, Clone, Default)]
struct Svapna {
    list_changed: Arc<AtomicBool>,
}

fn refuse<T>() -> Result<T, ErrorData> {
    Err(ErrorData::new(
        ErrorCode::METHOD_NOT_FOUND,
        "svapna doesn't answer questions in the middle of a call",
        None,
    ))
}

#[expect(
    deprecated,
    clippy::unused_async_trait_impl,
    reason = "older servers still ask in these ways, and the library's own answers aren't all refusals"
)]
impl ClientHandler for Svapna {
    async fn create_message(
        &self,
        _: CreateMessageRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<CreateMessageResult, ErrorData> {
        refuse()
    }

    async fn list_roots(
        &self,
        _: RequestContext<RoleClient>,
    ) -> Result<ListRootsResult, ErrorData> {
        refuse()
    }

    async fn create_elicitation(
        &self,
        _: ElicitRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        refuse()
    }

    async fn on_tool_list_changed(&self, _: NotificationContext<RoleClient>) {
        self.list_changed.store(true, Ordering::Relaxed);
    }

    fn get_info(&self) -> ClientConfig {
        let mut info = ClientConfig::default();
        // Asked for only in the old way; the new way names its own.
        info.protocol_version = ProtocolVersion::V_2025_11_25;
        "svapna".clone_into(&mut info.client_info.name);
        env!("CARGO_PKG_VERSION").clone_into(&mut info.client_info.version);
        info
    }
}

type Client = RunningService<RoleClient, Svapna>;

fn versions() -> [ProtocolVersion; 2] {
    [ProtocolVersion::V_2026_07_28, ProtocolVersion::V_2025_11_25]
}

/// What svapna speaks, for the sentence about a server it can't use; of 2024 only the form without a second address.
fn known_versions() -> Vec<String> {
    let known = ProtocolVersion::KNOWN_VERSIONS.iter();
    known
        .filter(|version| **version != ProtocolVersion::V_2024_11_05)
        .map(ToString::to_string)
        .collect()
}

/// The new version first, the old one for a server that doesn't know it (part 4).
fn new_or_old() -> ClientLifecycleMode {
    let [new, old] = versions();
    ClientLifecycleMode::Auto {
        preferred_versions: vec![new],
        legacy_version: Some(old),
    }
}

/// Whether the server refused the new version and named an older one the library speaks.
fn only_knows_old(e: &ClientInitializeError) -> bool {
    matches!(e, ClientInitializeError::NoCompatibleProtocolVersion { server_supported, .. }
        if server_supported.iter().any(|v| v.has_initialize() && ProtocolVersion::KNOWN_VERSIONS.contains(v)))
}

/// Blanks out the values svapna keeps for a server, wherever its words repeat them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hides {
    /// Known from the start, the longest first.
    fixed: Arc<Vec<Secret>>,
    /// Those of its sign-in, which change while it is used (V2.6 MCP6 U9).
    seen: Option<Seen>,
}

fn is_long(value: &&Secret) -> bool {
    value.expose().chars().count() >= MIN_HIDDEN_CHARS
}

impl Hides {
    pub(crate) fn new(values: impl IntoIterator<Item = Secret>) -> Self {
        let mut values: Vec<Secret> = values.into_iter().filter(|v| is_long(&v)).collect();
        values.sort_by_key(|v| std::cmp::Reverse(v.expose().len()));
        Self {
            fixed: Arc::new(values),
            seen: None,
        }
    }

    pub(crate) fn and_seen(self, seen: Seen) -> Self {
        Self {
            seen: Some(seen),
            ..self
        }
    }

    pub(crate) fn blank(&self, text: &str) -> String {
        let blanked = |text: String, value: &Secret| text.replace(value.expose(), HIDDEN);
        let text = match &self.seen {
            None => text.to_owned(),
            Some(seen) => {
                let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
                let mut seen: Vec<Secret> = seen.iter().filter(is_long).cloned().collect();
                seen.sort_by_key(|v| std::cmp::Reverse(v.expose().len()));
                seen.iter().fold(text.to_owned(), blanked)
            }
        };
        self.fixed.iter().fold(text, blanked)
    }

    fn blank_all(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.blank(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.blank_all(item)),
            Value::Object(map) => {
                *map = std::mem::take(map)
                    .into_iter()
                    .map(|(key, mut item)| {
                        self.blank_all(&mut item);
                        (self.blank(&key), item)
                    })
                    .collect();
            }
            _ => {}
        }
    }

    /// Text without kept values and control characters; blanked out twice, so an escape inside a value doesn't hide it.
    pub(crate) fn clean(&self, text: &str) -> String {
        self.blank(&without_escapes(&self.blank(text)))
    }

    /// The server's raw words in a fault made fit to show.
    fn fault(&self, fault: Fault) -> Fault {
        let end = |text: &str| server_words(&self.clean(text), true);
        let start = |text: &str| server_words(&self.clean(text), false);
        match fault {
            Fault::StartFailed { code, text } => Fault::StartFailed {
                code,
                text: end(&text),
            },
            Fault::EndedByItself { code, text } => Fault::EndedByItself {
                code,
                text: end(&text),
            },
            Fault::ServerSaid { text } => Fault::ServerSaid { text: start(&text) },
            Fault::MovedTo { address } => Fault::MovedTo {
                address: start(&address),
            },
            fault => fault,
        }
    }
}

/// Blanks out `hidden` in every text of a value, names included.
pub fn blank_out(hidden: &[Secret], value: &mut Value) {
    Hides::new(hidden.iter().cloned()).blank_all(value);
}

/// Why a connection was ended from svapna's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// Stop, Discard, or the chat was deleted.
    Stopped,
    /// The server is off, gone or another one.
    OffOrGone,
    /// Nobody used it for a while, or its task is over.
    Unused,
}

impl Why {
    pub(crate) const fn fault(self) -> Fault {
        match self {
            Self::Stopped => Fault::Stopped,
            Self::OffOrGone | Self::Unused => Fault::OffOrGone,
        }
    }
}

/// Why a program gave no connection.
enum NoLink {
    /// It has to be asked the old way.
    OnlyKnowsOld,
    Fault(Fault),
}

/// An open connection.
pub(crate) struct Link {
    client: Client,
    closer: Mutex<Option<RunningServiceCancellationToken>>,
    me: Svapna,
    program: Option<Arc<Program>>,
    service: Option<ServiceClient>,
    hides: Hides,
    list: Mutex<Arc<ToolList>>,
    ended: watch::Sender<Option<Why>>,
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Link").finish_non_exhaustive()
    }
}

impl Link {
    /// Starts a program, connects to it and reads its list; when that fails or `given_up` comes first, it returns once the process is gone (P7).
    pub(crate) async fn program(
        admitted: Admitted,
        hides: Hides,
        given_up: impl Future<Output = Fault>,
    ) -> Result<Self, Fault> {
        let mut given_up = pin!(given_up);
        let mut how = new_or_old();
        loop {
            let (program, pipes) = Program::start(admitted.clone())
                .await
                .map_err(|e| hides.fault(e))?;
            let program = Arc::new(program);
            let opened = tokio::select! {
                biased;
                fault = &mut given_up => Err(NoLink::Fault(fault)),
                opened = Self::over_pipes(&program, pipes, &how, &hides) => opened,
            };
            let failed = match opened {
                Ok(link) => return Ok(link),
                Err(failed) => failed,
            };
            program.end(false).await;
            match failed {
                NoLink::OnlyKnowsOld if how != ClientLifecycleMode::Initialize => {
                    how = ClientLifecycleMode::Initialize;
                }
                NoLink::OnlyKnowsOld => return Err(Fault::NotAToolServer),
                NoLink::Fault(fault) => return Err(hides.fault(fault)),
            }
        }
    }

    async fn over_pipes(
        program: &Arc<Program>,
        (input, output): Pipes,
        how: &ClientLifecycleMode,
        hides: &Hides,
    ) -> Result<Self, NoLink> {
        let me = Svapna::default();
        let transport: AsyncRwTransport<RoleClient, _, _> =
            AsyncRwTransport::new(output, input).with_max_line_length(MAX_MESSAGE_BYTES);
        let client = match connect(me.clone(), transport, how.clone()).await {
            Ok(client) => client,
            Err(e) if only_knows_old(&e) => return Err(NoLink::OnlyKnowsOld),
            Err(e) => {
                let fault = connect_fault(&e);
                // A program leaves when its input is closed, so its end explains only what has no other reason.
                let ended = if fault == Fault::NotAToolServer {
                    program.ended().await
                } else {
                    None
                };
                return Err(NoLink::Fault(match ended {
                    Some((code, text)) => Fault::StartFailed {
                        code: Some(code),
                        text,
                    },
                    None => fault,
                }));
            }
        };
        let link = Self::over(client, me, Some(Arc::clone(program)), None, hides.clone());
        link.hear_changes();
        link.read_list().await.map_err(NoLink::Fault)?;
        Ok(link)
    }

    /// Connects to a service and reads its list.
    pub(crate) async fn service(
        client: ServiceClient,
        address: &Secret,
        headers: &[(String, Secret)],
        hides: Hides,
    ) -> Result<Self, Fault> {
        let me = Svapna::default();
        let start = async |how| {
            let config = ServiceClient::config(address, headers)?;
            let transport = StreamableHttpClientTransport::with_client(client.clone(), config);
            Ok::<_, Fault>(connect(me.clone(), transport, how).await)
        };
        let mut connected = start(new_or_old()).await?;
        if connected.as_ref().is_err_and(|e| only_knows_old(e)) {
            connected = start(ClientLifecycleMode::Initialize).await?;
        }
        let running = match connected {
            Ok(running) => running,
            Err(e) => {
                let mut fault = connect_fault(&e);
                if fault == Fault::NotAToolServer {
                    fault = client.noted().unwrap_or(fault);
                }
                if fault == Fault::NotAToolServer && client.is_of_2024(headers).await {
                    fault = Fault::TooOld {
                        theirs: vec![ProtocolVersion::V_2024_11_05.to_string()],
                        ours: known_versions(),
                    };
                }
                return Err(hides.fault(fault));
            }
        };
        let link = Self::over(running, me, None, Some(client), hides);
        link.read_list().await?;
        Ok(link)
    }

    fn over(
        client: Client,
        me: Svapna,
        program: Option<Arc<Program>>,
        service: Option<ServiceClient>,
        hides: Hides,
    ) -> Self {
        Self {
            closer: Mutex::new(Some(client.cancellation_token())),
            client,
            me,
            program,
            service,
            hides,
            list: Mutex::default(),
            ended: watch::Sender::new(None),
        }
    }

    /// Whether the service no longer knows this connection (S6).
    pub(crate) fn is_forgotten(&self) -> bool {
        let service = self.service.as_ref();
        service.is_some_and(ServiceClient::is_forgotten)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.ended.borrow().is_none()
            && !self.is_forgotten()
            && !self.client.is_closed()
            && !self.client.peer().is_transport_closed()
    }

    pub(crate) fn tools(&self) -> Arc<ToolList> {
        Arc::clone(&self.list.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether the server said that its list changed since it was read (L5).
    pub(crate) fn list_is_old(&self) -> bool {
        self.me.list_changed.load(Ordering::Relaxed)
    }

    /// Asks a server of the new version to say when its list changes, which it does only on request (L5).
    fn hear_changes(&self) {
        let peer = self.client.peer().clone();
        let tells = peer.peer_info().is_some_and(|info| {
            let tools = info.capabilities.tools.as_ref();
            !info.protocol_version.has_initialize()
                && tools.and_then(|tools| tools.list_changed) == Some(true)
        });
        if !tells {
            return;
        }
        let list_changed = Arc::clone(&self.me.list_changed);
        tokio::spawn(async move {
            let filter = SubscriptionFilter::builder().tools_list_changed().build();
            let Ok(mut heard) = peer.listen(filter).await else {
                return;
            };
            while let Ok(Some(_)) = heard.next().await {
                list_changed.store(true, Ordering::Relaxed);
            }
        });
    }

    /// Never ends for a program, whose library ends the request itself.
    async fn was_cut(&self) -> Fault {
        match &self.service {
            Some(service) => service.was_cut().await,
            None => std::future::pending().await,
        }
    }

    /// Reads the whole list anew (L1, L2).
    pub(crate) async fn read_list(&self) -> Result<Arc<ToolList>, Fault> {
        self.me.list_changed.store(false, Ordering::Relaxed);
        let before = self
            .service
            .as_ref()
            .map_or(0, ServiceClient::dropped_tools);
        let mut pages = Pages::default();
        let mut mark = None;
        loop {
            let page = PaginatedRequestParams::default().with_cursor(mark);
            let request = ListToolsRequest::with_param(page);
            let request = ClientRequest::ListToolsRequest(request);
            let answer = tokio::select! {
                biased;
                fault = self.was_cut() => return Err(fault),
                answer = self.client.peer().send_request(request) => answer,
            };
            let mut page = match answer {
                Ok(ServerResult::ListToolsResult(list)) => {
                    serde_json::to_value(list).unwrap_or(Value::Null)
                }
                // One bad tool makes the library give the page as it came.
                Ok(ServerResult::CustomResult(raw)) => raw.0,
                Ok(_) => return Err(Fault::NotAToolServer),
                Err(e) => return Err(self.fault_of(&e).await),
            };
            self.hides.blank_all(&mut page);
            mark = pages.take(&page)?;
            if mark.is_none() {
                break;
            }
        }
        let dropped = self
            .service
            .as_ref()
            .map_or(0, ServiceClient::dropped_tools);
        let list = Arc::new(pages.finish(dropped.saturating_sub(before)));
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&list);
        Ok(list)
    }

    /// Sends one call, once (C1, C2).
    pub(crate) async fn call(
        &self,
        tool: &str,
        input: Map<String, Value>,
        limit: Duration,
    ) -> Result<ToolResult, CallFailure> {
        let sent = |fault: Fault| CallFailure {
            may_have_run: !fault.settles_the_call(),
            fault,
        };
        let not_sent = |fault: Fault| CallFailure {
            may_have_run: false,
            fault,
        };
        let why = *self.ended.borrow();
        if let Some(why) = why {
            return Err(not_sent(why.fault()));
        }
        if !self.is_open() {
            return Err(not_sent(self.hides.fault(self.broken().await)));
        }
        let mut ended = self.ended.subscribe();
        let params = CallToolRequestParams::new(tool.to_owned()).with_arguments(input);
        let answer = tokio::select! {
            biased;
            why = ended.wait_for(Option::is_some) => {
                let why = why.ok().and_then(|why| *why);
                return Err(sent(why.unwrap_or(Why::Stopped).fault()));
            }
            fault = self.was_cut() => return Err(sent(fault)),
            answer = tokio::time::timeout(limit, self.client.peer().call_tool_once(params)) => answer,
        };
        match answer {
            Err(_) => Err(sent(Fault::CallTimedOut {
                seconds: limit.as_secs(),
            })),
            Ok(Ok(CallToolResponse::Complete(result))) => Ok(self.result(result)),
            Ok(Ok(_)) => Err(sent(Fault::AsksInTheMiddle)),
            Ok(Err(e)) => {
                let is_nameless = matches!(&e, ServiceError::McpError(e) if is_nameless(e));
                let failed = sent(self.fault_of(&e).await);
                Err(CallFailure {
                    may_have_run: failed.may_have_run || is_nameless,
                    ..failed
                })
            }
        }
    }

    fn result(&self, result: CallToolResult) -> ToolResult {
        let parts = result.content.into_iter().map(|part| match part {
            ContentBlock::Text(text) => Part::Text(self.hides.clean(&text.text)),
            ContentBlock::Image(picture) => Part::LeftOut {
                what: LeftOut::Picture,
                media_type: Some(self.hides.blank(&picture.mime_type)),
            },
            ContentBlock::Audio(sound) => Part::LeftOut {
                what: LeftOut::Sound,
                media_type: Some(self.hides.blank(&sound.mime_type)),
            },
            ContentBlock::Resource(attached) => match attached.resource {
                ResourceContents::TextResourceContents { text, .. } => {
                    Part::Text(self.hides.clean(&text))
                }
                ResourceContents::BlobResourceContents { mime_type, .. } => Part::LeftOut {
                    what: LeftOut::File,
                    media_type: mime_type.map(|kind| self.hides.blank(&kind)),
                },
                _ => Part::LeftOut {
                    what: LeftOut::File,
                    media_type: None,
                },
            },
            ContentBlock::ResourceLink(link) => Part::Text(self.hides.clean(&link.uri)),
            _ => Part::LeftOut {
                what: LeftOut::File,
                media_type: None,
            },
        });
        let mut data = result.structured_content;
        let parts = parts.collect();
        if let Some(data) = &mut data {
            self.hides.blank_all(data);
        }
        ToolResult {
            parts,
            data,
            is_error: result.is_error.unwrap_or(false),
        }
    }

    async fn fault_of(&self, e: &ServiceError) -> Fault {
        let fault = match e {
            ServiceError::McpError(e) => Fault::ServerSaid {
                text: e.message.to_string(),
            },
            ServiceError::ResponseTooLarge { max_line_length } => Fault::TooLarge {
                limit_mb: max_line_length / (1024 * 1024),
            },
            ServiceError::UnexpectedResponse | ServiceError::ResponseDecode { .. } => {
                Fault::NotAToolServer
            }
            e => match fault_in(e) {
                Some(fault) => fault,
                None => self.broken().await,
            },
        };
        self.hides.fault(fault)
    }

    /// The connection broke: the program ended, or the line did.
    async fn broken(&self) -> Fault {
        let Some(program) = &self.program else {
            let noted = self.service.as_ref().and_then(ServiceClient::noted);
            return noted.unwrap_or(Fault::ConnectionBroke);
        };
        match program.ended().await {
            Some((code, text)) => Fault::EndedByItself {
                code: Some(code),
                text,
            },
            None => Fault::NotAToolServer,
        }
    }

    /// Ends the connection and, for a program, everything it started; calls that run fail at once.
    pub(crate) async fn end(&self, why: Why, may_leave: bool) {
        self.ended.send_if_modified(|ended| {
            let first = ended.is_none();
            if first {
                *ended = Some(why);
            }
            first
        });
        let closer = self
            .closer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(closer) = closer {
            closer.cancel();
        }
        if let Some(program) = &self.program {
            program.end(may_leave).await;
        }
    }
}

async fn connect<T, E, A>(
    me: Svapna,
    transport: T,
    how: ClientLifecycleMode,
) -> Result<Client, Box<ClientInitializeError>>
where
    T: IntoTransport<RoleClient, E, A>,
    E: Error + Send + Sync + 'static,
{
    me.serve_with_lifecycle(transport, how)
        .await
        .map_err(Box::new)
}

/// Every version of MCP is a date; anything else is the server's own text.
fn is_a_date(version: &str) -> bool {
    version.len() == 10
        && version.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

fn connect_fault(e: &ClientInitializeError) -> Fault {
    let names = |versions: &[ProtocolVersion]| -> Vec<String> {
        versions.iter().take(10).map(ToString::to_string).collect()
    };
    match e {
        ClientInitializeError::NoCompatibleProtocolVersion {
            server_supported, ..
        } => Fault::TooOld {
            theirs: names(server_supported)
                .into_iter()
                .filter(|version| is_a_date(version))
                .collect(),
            ours: known_versions(),
        },
        ClientInitializeError::ResponseTooLarge { max_line_length } => Fault::TooLarge {
            limit_mb: max_line_length / (1024 * 1024),
        },
        ClientInitializeError::JsonRpcError(e) => Fault::ServerSaid {
            text: e.message.to_string(),
        },
        // The library puts its own words into the first answer, so only the second one counts.
        ClientInitializeError::LegacyFallbackFailed { fallback, .. } => connect_fault(fallback),
        ClientInitializeError::TransportError { error, .. } => {
            fault_in(error).unwrap_or(Fault::NotAToolServer)
        }
        e => fault_in(e).unwrap_or(Fault::NotAToolServer),
    }
}
