//! Outside tool servers on the wire (V2.6 MCP1): no type sent to a window carries a kept value.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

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

/// One argument of a program, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolServerArg {
    /// An argument in plain.
    Text(String),
    /// One ticked secret.
    Kept(ToolServerKept),
}

/// One environment value of a program, as shown: always kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolServerEnv {
    /// The variable's name.
    pub name: String,
    /// Its value.
    pub kept: ToolServerKept,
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
    /// Whether every project has it.
    pub all_projects: bool,
    /// The switch.
    pub on: bool,
    /// When it was added.
    pub created_at: String,
    /// What it is.
    pub setup: ToolServerSetup,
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

/// One argument as sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NewToolServerArg {
    /// An argument in plain.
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
    pub secret: ToolServerSecret,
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
