//! `toolServers.*` (V2.6 MCP1): the saved list of outside tool servers and its keys, and what is known of their tools (V2.6 MCP2).

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use svapna_mcp::{Fault, Limits, Refused, Tool, ToolConnections, ToolServerBook, ToolServerError};
use svapna_policy::plain_name;
use svapna_protocol::{
    InvalidParamsData, InvalidParamsReason as Reason, ToolServerTool, ToolServerView,
    ToolServersAddParams, ToolServersAddResult, ToolServersDecideParams, ToolServersDone,
    ToolServersEditParams, ToolServersListParams, ToolServersListRead, ToolServersRefreshParams,
    ToolServersRefreshResult, ToolServersRemoveParams, ToolServersSetOnParams,
    ToolServersSignInParams, ToolServersSignInResult, ToolServersStatus, ToolServersToolsParams,
    ToolServersToolsResult, method,
};
use svapna_store::{ProjectId, Store};

use crate::chats::{ChatError, ChatHub, blocking, notification_line, params_as};
use crate::conn::Shared;

/// A refusal as the method answers it; the field and what is wrong with it, never a value (C5).
fn refused(e: ToolServerError) -> ChatError {
    let with_field = |reason, field| {
        ChatError::Data(Box::new(InvalidParamsData {
            field: Some(field),
            ..InvalidParamsData::of(reason)
        }))
    };
    ChatError::Reason(match e {
        ToolServerError::Unreadable => Reason::ToolServersUnreadable,
        ToolServerError::Held => Reason::ToolServersHeld,
        ToolServerError::UnknownServer | ToolServerError::OffOrGone => Reason::UnknownServer,
        ToolServerError::OutOfDate => Reason::OutOfDate,
        ToolServerError::HashMismatch => Reason::HashMismatch,
        ToolServerError::NotOffered => Reason::NotOffered,
        ToolServerError::KeyNotStored => Reason::KeyNotStored,
        ToolServerError::KeyUnavailable => Reason::KeyUnavailable,
        ToolServerError::NotAService => Reason::NotAService,
        ToolServerError::HasKey => Reason::HasKey,
        ToolServerError::EnterKeyAgain(field) => return with_field(Reason::EnterKeyAgain, field),
        ToolServerError::Refused(Refused {
            field,
            problem,
            letters,
        }) => {
            return ChatError::Data(Box::new(InvalidParamsData {
                field: Some(field),
                problem: Some(problem),
                message: letters,
                ..InvalidParamsData::of(Reason::InvalidServer)
            }));
        }
        ToolServerError::Store(e) => return ChatError::Store(e),
    })
}

/// Runs `f` on the blocking pool with the method's params.
async fn run<P, T>(
    shared: &Arc<Shared>,
    params: Option<&Value>,
    f: impl FnOnce(&Shared, P) -> Result<T, ChatError> + Send + 'static,
) -> Result<Value, ChatError>
where
    P: DeserializeOwned + Send + 'static,
    T: Serialize + Send + 'static,
{
    let params: P = params_as(params)?;
    let shared = Arc::clone(shared);
    let result = blocking(move || f(&shared, params)).await??;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

fn known_project(shared: &Shared, project_id: &str) -> Result<ProjectId, ChatError> {
    let unknown = || ChatError::Reason(Reason::UnknownProject);
    let project = ProjectId::parse(project_id).map_err(|_| unknown())?;
    shared.store.load_project(&project).map_err(|_| unknown())?;
    Ok(project)
}

fn done(outcome: Result<(), ToolServerError>) -> Result<ToolServersDone, ChatError> {
    outcome.map(|()| ToolServersDone {}).map_err(refused)
}

/// Where a server's project is, which only the store knows.
fn place(store: &Store, server: &mut ToolServerView) {
    server.project_folder = ProjectId::parse(&server.project_id)
        .ok()
        .and_then(|project| store.load_project(&project).ok())
        .map(|project| project.last_known_path);
}

/// The projects of a held change.
fn place_projects(store: &Store, status: &mut ToolServersStatus) {
    for change in status.changes.iter_mut().flatten() {
        for server in [&mut change.before, &mut change.after]
            .into_iter()
            .flatten()
        {
            place(store, server);
        }
        let shown = change.after.as_ref().or(change.before.as_ref());
        change.project_folder = shown.and_then(|server| server.project_folder.clone());
    }
}

/// The most of a tool's description on the page (V2.6 MCP5 D1).
const MAX_DESCRIPTION_CHARS: usize = 2_000;

/// `toolServers.tools`: the saved list, without inputs.
fn tools(shared: &Shared, p: &ToolServersToolsParams) -> Result<ToolServersToolsResult, ChatError> {
    let project = known_project(shared, &p.project_id)?;
    let list = shared.tool_connections.saved_tools(&project, &p.server_id);
    let shown = |tool: Tool| {
        let whole = tool.description.unwrap_or_default();
        let end = whole.char_indices().nth(MAX_DESCRIPTION_CHARS);
        let kept = end.map_or(whole.as_str(), |(end, _)| &whole[..end]);
        ToolServerTool {
            name: plain_name(&tool.name),
            description: (!kept.is_empty()).then(|| kept.to_owned()),
            is_cut: kept.len() < whole.len(),
        }
    };
    Ok(ToolServersToolsResult {
        tools: list.map(|list| list.tools.into_iter().map(shown).collect()),
    })
}

/// `toolServers.changed` to every connection, latest only (R2).
pub fn broadcast(hub: &ChatHub, store: &Store, status: &ToolServersStatus) {
    let mut status = status.clone();
    place_projects(store, &mut status);
    let line = notification_line(
        method::TOOL_SERVERS_CHANGED,
        serde_json::to_value(status).ok(),
    );
    hub.broadcast(
        method::TOOL_SERVERS_CHANGED,
        method::TOOL_SERVERS_CHANGED,
        &line,
    );
}

/// `toolServers.listRead` to every connection: this server's `connection` is new.
fn broadcast_list_read(hub: &ChatHub, server_id: &str) {
    let read = ToolServersListRead {
        server_id: server_id.to_owned(),
    };
    let line = notification_line(
        method::TOOL_SERVERS_LIST_READ,
        serde_json::to_value(read).ok(),
    );
    hub.broadcast(
        &format!("{}:{server_id}", method::TOOL_SERVERS_LIST_READ),
        method::TOOL_SERVERS_LIST_READ,
        &line,
    );
}

/// The connections to the tool servers, which tell every window when a list was read.
pub fn connections(
    home: &Path,
    book: &Arc<ToolServerBook>,
    hub: &Arc<ChatHub>,
) -> Arc<ToolConnections> {
    let connections = ToolConnections::new(home, Arc::clone(book), Limits::default());
    let hub = Arc::clone(hub);
    connections.set_listener(Arc::new(move |server_id| {
        broadcast_list_read(&hub, server_id);
    }));
    connections
}

/// `toolServers.refresh`: a failed reading is an answer; only what isn't the server's fault is refused.
async fn refresh(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ToolServersRefreshParams = params_as(params)?;
    let (at, id) = (Arc::clone(shared), p.project_id);
    let project = blocking(move || known_project(&at, &id)).await??;
    match shared
        .tool_connections
        .refresh(&project, &p.server_id)
        .await
    {
        Err(Fault::OffOrGone) => return Err(refused(ToolServerError::OffOrGone)),
        Err(Fault::ListUnreadable) => return Err(refused(ToolServerError::Unreadable)),
        Err(Fault::KeyUnavailable) => return Err(refused(ToolServerError::KeyUnavailable)),
        Err(Fault::NeedsOwnCopy) => return Err(ChatError::Reason(Reason::NotAService)),
        _ => {}
    }
    let (at, id) = (Arc::clone(shared), p.server_id);
    let connection = blocking(move || at.tool_connections.connection(&project, &id)).await?;
    serde_json::to_value(ToolServersRefreshResult { connection }).map_err(|_| ChatError::Internal)
}

/// `toolServers.signIn` and `toolServers.cancelSignIn` (V2.6 MCP6 part 7), which don't hold up the window's other requests.
pub fn sign_in(
    shared: Arc<Shared>,
    name: &str,
    params: Option<Value>,
) -> (
    &'static str,
    impl Future<Output = Result<Value, ChatError>> + Send + 'static,
) {
    let begins = name == method::TOOL_SERVERS_SIGN_IN;
    let run = async move {
        let p: ToolServersSignInParams = params_as(params.as_ref())?;
        let (at, id) = (Arc::clone(&shared), p.project_id);
        let project = blocking(move || known_project(&at, &id)).await??;
        let connections = &shared.tool_connections;
        if !begins {
            connections.cancel_sign_in(&p.server_id).await;
            return serde_json::to_value(ToolServersDone {}).map_err(|_| ChatError::Internal);
        }
        let link = connections.sign_in(&project, &p.server_id).await;
        let (link, host) = link.map_err(refused)?.unzip();
        let result = ToolServersSignInResult { link, host };
        serde_json::to_value(result).map_err(|_| ChatError::Internal)
    };
    let name = if begins {
        method::TOOL_SERVERS_SIGN_IN
    } else {
        method::TOOL_SERVERS_CANCEL_SIGN_IN
    };
    (name, run)
}

/// The status a new connection has to know, if there is one.
pub fn greeting(book: &ToolServerBook, store: &Store) -> Option<ToolServersStatus> {
    let mut status = book.greeting()?;
    place_projects(store, &mut status);
    Some(status)
}

/// Answers a `toolServers.*` method; `None` for any other.
pub async fn answer(
    shared: &Arc<Shared>,
    name: &str,
    params: Option<&Value>,
) -> Option<Result<Value, ChatError>> {
    let outcome = match name {
        method::TOOL_SERVERS_LIST => {
            run(shared, params, |shared, p: ToolServersListParams| {
                let project = known_project(shared, &p.project_id)?;
                let mut result = shared.tool_servers.list(&project);
                place_projects(&shared.store, &mut result.status);
                for server in &mut result.servers {
                    place(&shared.store, server);
                    server.connection = shared
                        .tool_connections
                        .connection(&project, &server.server_id);
                    server.sign_in = shared.tool_connections.sign_in_view(&project, server);
                }
                Ok(result)
            })
            .await
        }
        method::TOOL_SERVERS_ADD => {
            run(shared, params, |shared, p: ToolServersAddParams| {
                let project = known_project(shared, &p.project_id)?;
                let added = shared.tool_servers.add(&project, &p.server);
                added
                    .map(|server_id| ToolServersAddResult { server_id })
                    .map_err(refused)
            })
            .await
        }
        method::TOOL_SERVERS_EDIT => {
            run(shared, params, |shared, p: ToolServersEditParams| {
                let connections = &shared.tool_connections;
                done(connections.edit(&p.server_id, &p.base, &p.server))
            })
            .await
        }
        method::TOOL_SERVERS_SET_ON => {
            run(shared, params, |shared, p: ToolServersSetOnParams| {
                done(shared.tool_servers.set_on(&p.server_id, p.on))
            })
            .await
        }
        method::TOOL_SERVERS_REMOVE => {
            run(shared, params, |shared, p: ToolServersRemoveParams| {
                done(shared.tool_connections.remove(&p.server_id))
            })
            .await
        }
        method::TOOL_SERVERS_SIGN_OUT => {
            run(shared, params, |shared, p: ToolServersSignInParams| {
                known_project(shared, &p.project_id)?;
                done(shared.tool_connections.sign_out(&p.server_id))
            })
            .await
        }
        method::TOOL_SERVERS_ACCEPT_CHANGE => {
            run(shared, params, |shared, p: ToolServersDecideParams| {
                done(shared.tool_servers.accept_change(&p.hash))
            })
            .await
        }
        method::TOOL_SERVERS_PUT_BACK => {
            run(shared, params, |shared, p: ToolServersDecideParams| {
                done(shared.tool_servers.put_back(&p.hash))
            })
            .await
        }
        method::TOOL_SERVERS_REFRESH => refresh(shared, params).await,
        method::TOOL_SERVERS_TOOLS => {
            run(shared, params, |shared, p: ToolServersToolsParams| {
                tools(shared, &p)
            })
            .await
        }
        _ => return None,
    };
    let changes = !matches!(
        name,
        method::TOOL_SERVERS_LIST | method::TOOL_SERVERS_REFRESH | method::TOOL_SERVERS_TOOLS
    );
    if changes && outcome.is_ok() {
        let connections = Arc::clone(&shared.tool_connections);
        tokio::spawn(async move { connections.list_changed().await });
    }
    Some(outcome)
}
