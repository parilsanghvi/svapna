//! One open connection to a tool server (V2.6 MCP2 L1, L2, L5, C1 to C4): how it starts, its tool list, and one call at a time or several.

use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ClientConfig, ClientRequest,
    ContentBlock, CreateMessageRequestParams, CreateMessageResult, ElicitRequestParams,
    ElicitResult, ErrorCode, ErrorData, ListRootsResult, ListToolsRequest, PaginatedRequestParams,
    ProtocolVersion, ResourceContents, ServerResult,
};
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

use crate::fault::{CallFailure, Fault, server_words};
use crate::live::MAX_MESSAGE_BYTES;
use crate::program::{Command, Program, ProgramPlace};
use crate::service::{ServiceClient, fault_in};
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
    was_asked: Arc<AtomicBool>,
}

impl Svapna {
    fn refuse<T>(&self) -> Result<T, ErrorData> {
        self.was_asked.store(true, Ordering::Relaxed);
        Err(ErrorData::new(
            ErrorCode::METHOD_NOT_FOUND,
            "svapna doesn't answer questions in the middle of a call",
            None,
        ))
    }
}

#[expect(
    deprecated,
    reason = "older servers still ask in these ways, and the library's own answers aren't all refusals"
)]
impl ClientHandler for Svapna {
    async fn create_message(
        &self,
        _: CreateMessageRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<CreateMessageResult, ErrorData> {
        self.refuse()
    }

    async fn list_roots(
        &self,
        _: RequestContext<RoleClient>,
    ) -> Result<ListRootsResult, ErrorData> {
        self.refuse()
    }

    async fn create_elicitation(
        &self,
        _: ElicitRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        self.refuse()
    }

    async fn on_tool_list_changed(&self, _: NotificationContext<RoleClient>) {
        self.list_changed.store(true, Ordering::Relaxed);
    }

    fn get_info(&self) -> ClientConfig {
        let mut info = ClientConfig::default();
        "svapna".clone_into(&mut info.client_info.name);
        env!("CARGO_PKG_VERSION").clone_into(&mut info.client_info.version);
        info
    }
}

type Client = RunningService<RoleClient, Svapna>;

fn versions() -> [ProtocolVersion; 2] {
    [ProtocolVersion::V_2026_07_28, ProtocolVersion::V_2025_11_25]
}

/// The new version first, the old one for a server that doesn't know it (part 4).
fn new_or_old() -> ClientLifecycleMode {
    let [new, old] = versions();
    ClientLifecycleMode::Auto {
        preferred_versions: vec![new],
        legacy_version: Some(old),
    }
}

/// Whether the server refused the new version and named the old one.
fn only_knows_old(e: &ClientInitializeError) -> bool {
    let [_, old] = versions();
    matches!(e, ClientInitializeError::NoCompatibleProtocolVersion { server_supported, .. }
        if server_supported.contains(&old))
}

/// Blanks out the values svapna keeps for a server, wherever its words repeat them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hides(Arc<Vec<Secret>>);

impl Hides {
    pub(crate) fn new(values: impl IntoIterator<Item = Secret>) -> Self {
        let mut values: Vec<Secret> = values
            .into_iter()
            .filter(|v| v.expose().chars().count() >= MIN_HIDDEN_CHARS)
            .collect();
        values.sort_by_key(|v| std::cmp::Reverse(v.expose().len()));
        Self(Arc::new(values))
    }

    pub(crate) fn blank(&self, text: &str) -> String {
        self.0.iter().fold(text.to_owned(), |text, value| {
            text.replace(value.expose(), HIDDEN)
        })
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

    /// The server's raw words in a fault made fit to show: blanked out first, then cleaned and cut.
    fn fault(&self, fault: Fault) -> Fault {
        let end = |text: &str| server_words(&self.blank(text), true);
        let start = |text: &str| server_words(&self.blank(text), false);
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

/// An open connection.
#[derive(Debug)]
pub(crate) struct Link {
    client: Client,
    closer: Mutex<Option<RunningServiceCancellationToken>>,
    me: Svapna,
    program: Option<Program>,
    service: Option<ServiceClient>,
    hides: Hides,
    list: Mutex<Arc<ToolList>>,
    ended: watch::Sender<Option<Why>>,
}

impl Link {
    /// Starts a program, connects to it and reads its list; given up on the way, its job closes and ends it.
    pub(crate) async fn program(
        command: Command,
        place: &ProgramPlace,
        hides: Hides,
    ) -> Result<Self, Fault> {
        let (program, (input, output)) = Program::start(command, place)
            .await
            .map_err(|e| hides.fault(e))?;
        let me = Svapna::default();
        let transport: AsyncRwTransport<RoleClient, _, _> =
            AsyncRwTransport::new(output, input).with_max_line_length(MAX_MESSAGE_BYTES);
        let client = match connect(me.clone(), transport, new_or_old()).await {
            Ok(client) => client,
            Err(e) => {
                let fault = match program.ended().await {
                    Some((code, text)) => Fault::StartFailed {
                        code: Some(code),
                        text,
                    },
                    None => connect_fault(&e),
                };
                return Err(hides.fault(fault));
            }
        };
        let link = Self::over(client, me, Some(program), None, hides);
        link.read_list().await?;
        Ok(link)
    }

    /// Connects to a service and reads its list.
    pub(crate) async fn service(
        address: &Secret,
        header: Option<&(String, Secret)>,
        hides: Hides,
    ) -> Result<Self, Fault> {
        let client = ServiceClient::new(address)?;
        let me = Svapna::default();
        let start = async |how| {
            let config = ServiceClient::config(address, header)?;
            let transport = StreamableHttpClientTransport::with_client(client.clone(), config);
            Ok::<_, Fault>(connect(me.clone(), transport, how).await)
        };
        let mut connected = start(new_or_old()).await?;
        if connected.as_ref().is_err_and(only_knows_old) {
            connected = start(ClientLifecycleMode::Initialize).await?;
        }
        let running = connected.map_err(|e| hides.fault(connect_fault(&e)))?;
        let link = Self::over(running, me, None, Some(client), hides);
        link.read_list().await?;
        Ok(link)
    }

    fn over(
        client: Client,
        me: Svapna,
        program: Option<Program>,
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

    pub(crate) fn is_open(&self) -> bool {
        self.ended.borrow().is_none() && !self.client.is_closed()
    }

    pub(crate) fn tools(&self) -> Arc<ToolList> {
        Arc::clone(&self.list.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether the server said that its list changed since it was read (L5).
    pub(crate) fn list_is_old(&self) -> bool {
        self.me.list_changed.load(Ordering::Relaxed)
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
            let mut request = ListToolsRequest::default();
            request.params = Some(PaginatedRequestParams::default().with_cursor(mark));
            let answer = self
                .client
                .peer()
                .send_request(ClientRequest::ListToolsRequest(request))
                .await;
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
        self.me.was_asked.store(false, Ordering::Relaxed);
        let mut ended = self.ended.subscribe();
        let params = CallToolRequestParams::new(tool.to_owned()).with_arguments(input);
        let answer = tokio::select! {
            biased;
            why = ended.wait_for(Option::is_some) => {
                let why = why.ok().and_then(|why| *why);
                return Err(sent(match why {
                    Some(Why::Stopped) | None => Fault::Stopped,
                    Some(Why::OffOrGone | Why::Unused) => Fault::OffOrGone,
                }));
            }
            answer = tokio::time::timeout(limit, self.client.peer().call_tool_once(params)) => answer,
        };
        let asked = self.me.was_asked.load(Ordering::Relaxed);
        match answer {
            Err(_) if asked => Err(sent(Fault::AsksInTheMiddle)),
            Err(_) => Err(sent(Fault::CallTimedOut {
                seconds: limit.as_secs(),
            })),
            Ok(Ok(CallToolResponse::Complete(result))) => Ok(self.result(result)),
            Ok(Ok(_)) => Err(sent(Fault::AsksInTheMiddle)),
            Ok(Err(_)) if asked => Err(sent(Fault::AsksInTheMiddle)),
            Ok(Err(e)) => Err(sent(self.fault_of(&e).await)),
        }
    }

    fn result(&self, result: CallToolResult) -> ToolResult {
        let parts = result.content.into_iter().map(|part| match part {
            ContentBlock::Text(text) => Part::Text(self.hides.blank(&text.text)),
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
                    Part::Text(self.hides.blank(&text))
                }
                ResourceContents::BlobResourceContents { mime_type, .. } => Part::LeftOut {
                    what: LeftOut::File,
                    media_type: mime_type.map(|kind| self.hides.blank(&kind)),
                },
            },
            ContentBlock::ResourceLink(link) => Part::Text(self.hides.blank(&link.uri)),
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
        match &self.program {
            Some(program) => match program.ended().await {
                Some((code, text)) => Fault::EndedByItself {
                    code: Some(code),
                    text,
                },
                None => Fault::NotAToolServer,
            },
            None => Fault::ConnectionBroke,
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
) -> Result<Client, ClientInitializeError>
where
    T: IntoTransport<RoleClient, E, A>,
    E: Error + Send + Sync + 'static,
{
    me.serve_with_lifecycle(transport, how).await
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
            ours: names(&versions()),
        },
        ClientInitializeError::ResponseTooLarge { max_line_length } => Fault::TooLarge {
            limit_mb: max_line_length / (1024 * 1024),
        },
        ClientInitializeError::JsonRpcError(e) => Fault::ServerSaid {
            text: e.message.to_string(),
        },
        ClientInitializeError::LegacyFallbackFailed { discover, fallback } => {
            match connect_fault(fallback) {
                Fault::NotAToolServer => connect_fault(discover),
                fault => fault,
            }
        }
        e => fault_in(e).unwrap_or(Fault::NotAToolServer),
    }
}
