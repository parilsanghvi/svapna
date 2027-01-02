//! Outside tool servers on the wire (V2.6 MCP1): no type sent to a window carries a kept value.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::auto::ScriptView;
use crate::secret::Secret;

/// The `hash` of a list file that isn't there (MCP1 R7).
pub const TOOL_SERVERS_MISSING: &str = "missing";

/// How the list file stands against the accepted list (MCP1 L3, R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServersState {
    /// The file is the accepted list.
    Ok,
    /// The file changed outside svapna; the accepted list stays in use until the user decides.
    ChangedOutside,
    /// The file can't be read, so no server can be used.
    Unreadable,
}

/// Why the list file can't be used (MCP1 L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServersFault {
    /// It can't be opened or read.
    CannotOpen,
    /// It is empty.
    Empty,
    /// It isn't valid TOML in UTF-8.
    NotToml,
    /// It has another format version.
    OtherVersion,
    /// A server's entry breaks a rule.
    BadEntry,
    /// It is over 1 MB or has over 100 servers.
    TooLarge,
}

/// Whether a kept value can be used (MCP1 K3, K4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerKeyState {
    /// It is there and whole.
    Saved,
    /// It isn't there, isn't whole, or was entered for another address or place.
    EnterAgain,
    /// The key store can't be read now.
    Unavailable,
}

/// A value in the key store, by its id only (MCP1 L2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerKept {
    /// Its id, for `keep`.
    pub value_id: String,
    /// Whether it can be used; absent in a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ToolServerKeyState>,
}

/// One argument or environment value of a program, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerArg {
    /// In plain.
    Text(String),
    /// One ticked secret.
    Kept(ToolServerKept),
}

/// One environment value of a program, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerEnv {
    /// The variable's name.
    pub name: String,
    /// Its value.
    pub value: ToolServerArg,
}

/// What a server is, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum ToolServerSetup {
    /// A service at an address.
    Service {
        /// The address without its hidden rest.
        address: String,
        /// Whether its path is hidden too.
        address_secret: bool,
        /// The hidden rest, if there is one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        address_rest: Option<ToolServerKept>,
        /// The header the key goes in.
        header: String,
        /// The key, if one was entered.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<ToolServerKept>,
        /// Further headers sent with every request.
        #[serde(default)]
        headers: Vec<ToolServerEnv>,
    },
    /// A program on this PC.
    Program {
        /// A bare name or a full path.
        command: String,
        /// Its arguments, in order.
        args: Vec<ToolServerArg>,
        /// The environment values entered for it.
        env: Vec<ToolServerEnv>,
    },
}

/// One server of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerView {
    /// Its id, never used again.
    pub server_id: String,
    /// The entry's hash, the `base` of an edit.
    pub hash: String,
    /// The name the user typed.
    pub name: String,
    /// The project it was added in.
    pub project_id: String,
    /// That project's folder, when svapna knows it (V2.6 MCP5 D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub project_folder: Option<String>,
    /// Whether every project has it.
    pub all_projects: bool,
    /// The switch.
    pub on: bool,
    /// When it was added.
    pub created_at: String,
    /// What it is.
    pub setup: ToolServerSetup,
    /// What came of the last reading of its tools; absent while nothing was read (V2.6 MCP2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub connection: Option<ToolServerConnection>,
    /// How its sign-in stands; absent when the server hasn't asked for one or has an `Authorization` header (V2.6 MCP6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub sign_in: Option<ToolServerSignIn>,
}

/// How a server's sign-in stands (V2.6 MCP6 part 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerSignInState {
    /// The server asked for one and there is none.
    Needed,
    /// svapna looks where to sign in.
    Finding,
    /// The browser has the link, and svapna waits for its answer.
    Waiting,
    /// The browser answered; svapna fetches and keeps the sign-in.
    Finishing,
    /// Signed in.
    Done,
    /// The sign-in has run out.
    Again,
    /// The key store can't be read now.
    Unavailable,
}

/// A server's sign-in as a window sees it: never a token (V2.6 MCP6 part 7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerSignIn {
    /// How it stands.
    pub state: ToolServerSignInState,
    /// The host of the sign-in page, in ASCII.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub host: Option<String>,
    /// When the user signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub signed_in_at: Option<String>,
    /// Whether svapna can renew it.
    pub renews: bool,
    /// What the service says it covers, which is outside content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub rights: Option<Vec<String>>,
    /// The sign-in page's whole address, while svapna waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub link: Option<String>,
    /// What a call needed beyond the sign-in, which is outside content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub needs_more: Option<Vec<String>>,
    /// Why the last sign-in failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub fault: Option<ToolServerSignInFault>,
}

/// Why a sign-in failed (V2.6 MCP6 part 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerSignInFault {
    /// What kind.
    pub kind: ToolServerSignInFaultKind,
    /// What happened, in svapna's words.
    pub text: String,
    /// The service's own words, which are outside content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub server_text: Option<String>,
}

/// What can go wrong with a sign-in (V2.6 MCP6 part 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerSignInFaultKind {
    /// The service offers none in the browser.
    NoSignIn,
    /// The service only takes apps it knows.
    NoRegistration,
    /// One of svapna's checks failed.
    UnsafeSignIn,
    /// The sign-in server can't be reached.
    SignInServerNotReached,
    /// The service refused part of what svapna asked for.
    AsksTooMuch,
    /// The user or the service said no.
    SignInDenied,
    /// Nothing came back from the browser in time.
    SignInTimedOut,
    /// The sign-in server's answer can't be used.
    SignInFailed,
    /// The key store didn't take it.
    SignInNotStored,
    /// The server's entry was changed meanwhile.
    SignInChanged,
}

/// What svapna knows of a server from the last time it asked (V2.6 MCP2 part 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerConnection {
    /// When its list was read; absent when no reading worked yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub read_at: Option<String>,
    /// How many of its tools can be used.
    pub tools: u32,
    /// How many can't.
    pub left_out: u32,
    /// Why the last reading failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub failure: Option<ToolServerFailure>,
}

/// A failure of a tool server (V2.6 MCP2 part 10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerFailure {
    /// What kind.
    pub kind: ToolServerFaultKind,
    /// What happened, in svapna's words.
    pub text: String,
    /// The server's own words, which are outside content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub server_text: Option<String>,
}

/// What can go wrong with a tool server (V2.6 MCP2 part 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerFaultKind {
    /// The command names no program on this PC.
    NotInstalled,
    /// The program ended before it was ready, or couldn't be started.
    StartFailed,
    /// An argument can't be given to a batch file as it is.
    UnsafeArgument,
    /// It wasn't ready in time.
    StartTimedOut,
    /// A call took too long.
    CallTimedOut,
    /// The program ended by itself.
    EndedByItself,
    /// The chat has no copy of its own to run a program in.
    NeedsOwnCopy,
    /// It is off or gone.
    OffOrGone,
    /// It was changed while the question waited.
    ChangedWhileWaiting,
    /// The list of tool servers can't be read.
    ListUnreadable,
    /// The key store can't be read.
    KeyUnavailable,
    /// A saved value has to be entered again.
    EnterKeyAgain,
    /// The service refused the key.
    WrongKey,
    /// The service wants a sign-in in the browser.
    #[serde(alias = "needsBrowserLogin")]
    NeedsSignIn,
    /// The sign-in has run out.
    SignInAgain,
    /// The sign-in doesn't cover what was asked.
    NeedsMoreRights,
    /// The signed-in account may not do it.
    NotPermitted,
    /// The sign-in couldn't be renewed now.
    SignInNotReached,
    /// The service sends svapna to another address.
    MovedTo,
    /// Nothing answers.
    NotReached,
    /// The connection ended before the answer.
    ConnectionBroke,
    /// The certificate doesn't prove the address.
    NotProved,
    /// The service has too many requests.
    Busy,
    /// The service failed.
    ServerError,
    /// It doesn't answer like a tool server.
    NotAToolServer,
    /// No version of MCP in common.
    TooOld,
    /// A message was over the limit.
    TooLarge,
    /// Its list is over a limit or never ends.
    ListTooLong,
    /// It has no such tool.
    UnknownTool,
    /// It asked something in the middle of a call.
    AsksInTheMiddle,
    /// It answered with an error.
    ServerSaid,
    /// The user stopped it.
    Stopped,
    /// The user said no to its start.
    NotAllowed,
}

/// What a change outside svapna did to a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerChangeKind {
    /// It is new.
    Added,
    /// It is gone.
    Removed,
    /// Something in its entry differs.
    Changed,
}

/// One server of a held change (MCP1 R2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerChange {
    /// What happened to it.
    pub change: ToolServerChangeKind,
    /// The server.
    pub server_id: String,
    /// As accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<ToolServerView>,
    /// As the file has it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ToolServerView>,
    /// Where svapna last saw its project, if it knows the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_folder: Option<String>,
    /// Whether Accept deletes a kept value of this server.
    pub deletes_keys: bool,
}

/// The list file's state, and params of `toolServers.changed` (MCP1 Methods).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersStatus {
    /// How the file stands.
    pub state: ToolServersState,
    /// Why it can't be used, when `unreadable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault: Option<ToolServersFault>,
    /// The file's hash, `missing` for no file; absent when it can't be opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// The file's path.
    pub file: String,
    /// The held change of all projects, when `changedOutside`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<ToolServerChange>>,
    /// Whether the accepted list can be written back (MCP1 R7).
    pub can_put_back: bool,
    /// Kept values whose deletion failed and that are still stored.
    pub keys_left: u32,
}

/// Params of `toolServers.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersListParams {
    /// The project whose servers to list.
    pub project_id: String,
}

/// Result of `toolServers.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersListResult {
    /// The list file's state.
    pub status: ToolServersStatus,
    /// The accepted servers of the project, in the list's order.
    pub servers: Vec<ToolServerView>,
}

/// A secret as sent: a new value, or the kept one to keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerSecret {
    /// The id of the kept value to keep.
    Keep(String),
    /// A new value.
    Value(Secret),
}

/// One argument or environment value as sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NewToolServerArg {
    /// In plain.
    Text(String),
    /// One ticked secret.
    Secret(ToolServerSecret),
}

/// One environment value as sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewToolServerEnv {
    /// The variable's name.
    pub name: String,
    /// Its value.
    pub value: NewToolServerArg,
}

/// What a server is, as sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum NewToolServerSetup {
    /// A service at an address.
    Service {
        /// The whole address, or the shown one with `keepAddressRest`.
        address: Secret,
        /// Whether the path is hidden too.
        address_secret: bool,
        /// The kept rest to keep.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep_address_rest: Option<String>,
        /// The header the key goes in.
        header: String,
        /// The key; absent for none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<ToolServerSecret>,
        /// Further headers sent with every request.
        #[serde(default)]
        headers: Vec<NewToolServerEnv>,
    },
    /// A program on this PC.
    Program {
        /// A bare name or a full path.
        command: String,
        /// Its arguments, in order.
        args: Vec<NewToolServerArg>,
        /// The environment values entered for it.
        env: Vec<NewToolServerEnv>,
    },
}

/// A server as sent in `toolServers.add` and `toolServers.edit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewToolServer {
    /// The name the user typed.
    pub name: String,
    /// Whether the user confirmed a name that mixes letters (MCP1 C1).
    #[serde(default)]
    pub confirm_name: bool,
    /// Whether every project has it.
    pub all_projects: bool,
    /// What it is.
    pub setup: NewToolServerSetup,
}

/// Params of `toolServers.add`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersAddParams {
    /// The project it is added in.
    pub project_id: String,
    /// The server.
    pub server: NewToolServer,
}

/// Result of `toolServers.add`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersAddResult {
    /// The new server's id.
    pub server_id: String,
}

/// Params of `toolServers.edit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersEditParams {
    /// The server to change.
    pub server_id: String,
    /// The entry's hash the edit starts from.
    pub base: String,
    /// The server as it is to be; a secret left out is removed.
    pub server: NewToolServer,
}

/// Params of `toolServers.setOn`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersSetOnParams {
    /// The server.
    pub server_id: String,
    /// The switch.
    pub on: bool,
}

/// Params of `toolServers.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersRemoveParams {
    /// The server.
    pub server_id: String,
}

/// Params of `toolServers.refresh`: reads a service's tools now (V2.6 MCP2 part 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersRefreshParams {
    /// The project whose page shows it.
    pub project_id: String,
    /// The server.
    pub server_id: String,
}

/// Params of `toolServers.signIn`, `toolServers.cancelSignIn` and `toolServers.signOut` (V2.6 MCP6 part 7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersSignInParams {
    /// The project whose page shows it.
    pub project_id: String,
    /// The server.
    pub server_id: String,
}

/// Result of `toolServers.signIn`: where to sign in; empty when no sign-in was needed or it failed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersSignInResult {
    /// The sign-in page's address, for the window that asked to open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub link: Option<String>,
    /// Its host, in ASCII.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub host: Option<String>,
}

/// Result of `toolServers.refresh`: what is known now, a failure included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersRefreshResult {
    /// What came of it.
    pub connection: Option<ToolServerConnection>,
}

/// Params of the notification `toolServers.listRead`: this server's `connection` is new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersListRead {
    /// The server.
    pub server_id: String,
}

/// Params of `toolServers.acceptChange` and `toolServers.putBack` (MCP1 R3, R7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersDecideParams {
    /// The `hash` of the status the user saw.
    pub hash: String,
}

/// Result of every `toolServers.*` method that has nothing to say: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ToolServersDone {}

/// Why a field of a server was refused, in `data.problem` (MCP1 C1 to C5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerProblem {
    /// Nothing was entered.
    Empty,
    /// It is over its limit.
    TooLong,
    /// There are too many.
    TooMany,
    /// It holds a character it may not have.
    BadCharacter,
    /// Another server that shows in the same project has the name.
    NameTaken,
    /// The name mixes Latin letters with look-alikes, given in `data.message`.
    MixedLetters,
    /// It isn't a web address.
    NotAnAddress,
    /// The address starts with something other than `https` or `http`.
    BadScheme,
    /// Only a service on this PC may go without HTTPS.
    NeedsHttps,
    /// A user name or a password stands in the address.
    LoginInAddress,
    /// A `#` part stands in the address.
    FragmentInAddress,
    /// The address has a new hidden part while the kept one is to stay.
    QueryWithKeep,
    /// HTTP or MCP uses that header itself.
    ReservedHeader,
    /// The command is neither a bare name nor a full path on this PC.
    NotABareNameOrFullPath,
    /// The same name stands there twice.
    Twice,
    /// A service can't become a program, or a program a service.
    KindChanged,
}

/// What changed since the user remembered a tool (V2.6 MCP4 A2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideChange {
    /// The server's entry.
    pub server: bool,
    /// The tool.
    pub tool: bool,
    /// svapna has no record that this was approved on a card.
    pub record: bool,
    /// The tool as it was approved, when the tool changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<OutsideBefore>,
    /// The description of its inputs now, when the tool changed (V2.6 MCP5 D2a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "Record<string, unknown> | null")]
    pub now: Option<serde_json::Value>,
}

/// Why svapna asks before a call, besides a change (V2.6 MCP5 D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideWhy {
    /// The chat's folder is read-only.
    ReadOnly,
    /// The chat is in Auto.
    Auto,
    /// The chat is in Plan (b7 MD3).
    Plan,
    /// The project's rules can't be read.
    RulesUnreadable,
    /// A change of the rules waits for the user.
    RulesHeld,
    /// A rule always asks.
    AlwaysAsk,
}

/// The step of a use that had to start a program (V2.6 MCP5 D4a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideStage {
    /// The program starts and svapna has never read its tools, so it may be downloading.
    StartingFirst,
    /// The program starts.
    Starting,
    /// It runs, and the call is on its way.
    Calling,
}

/// How a use of an outside tool ended (V2.6 MCP5 D4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideHow {
    /// The tool answered.
    Done,
    /// It failed, or svapna didn't send it.
    #[default]
    Failed,
    /// The user said no.
    Denied,
    /// A rule of the user blocks it.
    Blocked,
    /// Something changed while a card waited.
    NotSent,
    /// The program or the connection didn't start.
    NotStarted,
    /// The user stopped it.
    Stopped,
    /// No answer came.
    BrokeOff,
    /// svapna ended in the middle.
    CutByRestart,
    /// A lookup of tools.
    Lookup,
    /// A search in a kept result.
    Search,
    /// Reading on in a kept result.
    Read,
}

/// What the agent didn't get of a result (V2.6 MCP5 D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideCut {
    /// It got the start; the rest is kept.
    Shortened,
    /// The result was over the limit, and what is over is gone.
    Lost,
}

/// How many parts of a result svapna can't pass on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideLeftOut {
    /// Pictures.
    pub pictures: u32,
    /// Sounds.
    pub sounds: u32,
    /// Files that aren't text.
    pub files: u32,
}

/// A server on a line in the chat that needs a sign-in (V2.6 MCP6 part 7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideSignIn {
    /// The server's id.
    pub server_id: String,
    /// The name the user typed.
    pub server: String,
}

/// How a use of an outside tool went, for the line in the chat; no text of the server but the tool's name (V2.6 MCP5 D4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideLine {
    /// How it ended.
    pub how: OutsideHow,
    /// The server's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub server: Option<String>,
    /// The tool's name, odd characters as codes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub tool: Option<String>,
    /// What a lookup or a search looked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub query: Option<String>,
    /// Whether the call was sent.
    pub sent: bool,
    /// Whether it ran without a card, under a remembered approval.
    pub by_rule: bool,
    /// What couldn't be passed on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub left_out: Option<OutsideLeftOut>,
    /// Whether the agent got only a part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub cut: Option<OutsideCut>,
    /// Whether the answer had no content.
    pub is_empty: bool,
    /// Why a call was refused, when that is about the sign-in: `needsSignIn`, `signInAgain`, `needsMoreRights` or `notPermitted` (V2.6 MCP6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub fault: Option<ToolServerFaultKind>,
    /// The servers a sign-in would help: the one of a call, all that a lookup met (V2.6 MCP6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub sign_in: Option<Vec<OutsideSignIn>>,
}

/// What a use of an outside tool sent and got, svapna's words and the server's apart (V2.6 MCP5 D5).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideResult {
    /// The input, kept values hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "Record<string, unknown> | null")]
    pub input: Option<serde_json::Value>,
    /// What went wrong, in svapna's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault: Option<String>,
    /// The server's own words about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_text: Option<String>,
    /// The kept text of the result, when it was asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
}

/// A tool of a server's saved list (V2.6 MCP5 D1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerTool {
    /// Its name, odd characters as codes.
    pub name: String,
    /// What the server says it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub description: Option<String>,
    /// Whether the description is cut.
    pub is_cut: bool,
}

/// Params of `toolServers.tools`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersToolsParams {
    /// The project.
    pub project_id: String,
    /// The server.
    pub server_id: String,
}

/// Result of `toolServers.tools`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServersToolsResult {
    /// The tools of its saved list; absent when none was read yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub tools: Option<Vec<ToolServerTool>>,
}

/// A tool as it was approved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideBefore {
    /// The server's title for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What the server said it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The server's claim that it only reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_reads: Option<bool>,
    /// The description of its inputs.
    #[ts(type = "Record<string, unknown>")]
    pub input: serde_json::Value,
}

/// What a permission prompt says of an outside tool (V2.6 MCP3 C1, C5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum OutsideAsk {
    /// One call of a tool.
    Call {
        /// The name the user typed for the server.
        server: String,
        /// Its address or its command, hidden parts hidden.
        place: String,
        /// Whether it is a program on this PC.
        is_program: bool,
        /// The tool's real name.
        tool: String,
        /// The server's claim: the tool's title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// The server's claim: what the tool does.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        /// The server's claim: that the tool only reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only_reads: Option<bool>,
        /// The whole input as it will be sent.
        #[ts(type = "Record<string, unknown>")]
        input: serde_json::Value,
        /// The texts of the input that lead into svapna's folder, or mention it or a secret file.
        paths: Vec<String>,
        /// Why a tool the user remembered asks again; absent when nothing changed or it wasn't remembered (V2.6 MCP4 A2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        changed: Option<Box<OutsideChange>>,
        /// Whether an earlier call of this tool in the task may have run without svapna knowing.
        may_have_run: bool,
        /// Why svapna asks, besides a change (V2.6 MCP5 D2).
        why: Vec<OutsideWhy>,
        /// Whether a remembered approval covers the tool as it is.
        is_allowed: bool,
    },
    /// The start of a program whose files the chat changed.
    Start {
        /// The name the user typed for the server.
        server: String,
        /// Its command, hidden parts hidden.
        command: String,
        /// The files that differ from the chat's starting copy; one with only a path isn't shown, since it may hold secrets.
        files: Vec<ScriptView>,
    },
}
