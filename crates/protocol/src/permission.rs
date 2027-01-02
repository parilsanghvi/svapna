//! Permissions on the wire (P2.4 A1 to A7, AU3, R7, M1, M2, N2, PR1).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A chat's permission mode (P2.4 M1); a new chat starts in its project's default (O8 F3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatMode {
    /// Every write and shell command asks unless a rule allows it.
    #[default]
    Ask,
    /// Edits and writes inside the workspace are allowed (P2.1 E3).
    AcceptEdits,
    /// The agent acts without asking within code limits and a model judge (A3 M1).
    Auto,
    /// The agent reads and proposes a plan: file edits are refused, and every command asks (b7 MD1).
    Plan,
}

/// One kind of reason behind a verdict (P2.1 V1), as a prompt lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionReason {
    /// A user deny rule matched.
    UserDeny,
    /// A secret file name.
    SecretFile,
    /// A read inside svapna home.
    SvapnaHome,
    /// svapna home's `daemon\token`.
    Token,
    /// A `.git` path.
    GitFolder,
    /// A file with more than one hard link.
    HardLink,
    /// A refused or unresolvable path.
    RefusedPath,
    /// The always-ask set.
    AlwaysAsk,
    /// A user ask rule matched.
    UserAsk,
    /// A user allow rule matched.
    UserAllow,
    /// The path is inside the workspace.
    InsideWorkspace,
    /// The path is outside the workspace.
    OutsideWorkspace,
    /// The built-in default asks.
    DefaultAsk,
    /// Accept edits allowed a write inside the workspace.
    AcceptEdits,
    /// The shell command could not be read fully.
    NotFullyParsed,
    /// PowerShell commands are never fully parsed.
    Powershell,
    /// The scripts rule stopped an allow rule.
    ScriptChanged,
    /// The judge decides this unit in Auto (A1 R1).
    AutoJudge,
    /// A run of a file neither in the starting snapshot nor pinned (A1 O3).
    UnpinnedRun,
    /// The chat is in Plan, where every command asks (b7 MD3).
    PlanMode,
}

/// The user's answer to a prompt (P2.4 A3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionAnswer {
    /// Run this call once; for an init offer, yes (N2).
    AllowOnce,
    /// Run it and write the offered rule (AU1); labelled "Allow and remember" (A3 P4).
    AlwaysAllow,
    /// Don't run it; for an init offer, no (N2).
    Deny,
    /// Run it once; evidence for the same action key for the rest of the task (A3 P7).
    AllowForTask,
}

/// Params of `permission.answer` (P2.4 A3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionAnswerParams {
    /// The chat holding the prompt.
    pub chat_id: String,
    /// The prompt.
    pub ask_id: String,
    /// The answer.
    pub answer: PermissionAnswer,
}

/// Result of `permission.answer` (P2.4 A3), sent once the call is judged again and any rule written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionAnswerResult {
    /// For `alwaysAllow`: whether the rule was written; false means the call ran once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_saved: Option<bool>,
}

/// A rule's verdict (P2.1 R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleVerdict {
    /// Runs without asking.
    Allow,
    /// Needs the user.
    Ask,
    /// Refused.
    Deny,
}

/// A rule's tool class (P2.1 R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleClass {
    /// File reads.
    Read,
    /// File writes.
    Write,
    /// Shell commands.
    Shell,
    /// Tools of outside servers (V2.6 MCP4 M1).
    Outside,
}

/// What an outside rule is for (V2.6 MCP4 U2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutsideRuleView {
    /// The server's id.
    pub server_id: String,
    /// Its name; absent when it isn't in the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// The tool's name, odd characters as codes; absent for every tool of the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Why an allow rule doesn't count now; absent when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub rests: Option<OutsideRests>,
    /// Absent for a server this project has and that is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub server_state: Option<OutsideServerState>,
    /// Whether the server's last list, if one was read, has no such tool (V2.6 MCP5 D7).
    pub is_unknown: bool,
}

/// Why a remembered approval doesn't count now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideRests {
    /// The server was changed since.
    Changed,
    /// svapna has no record of an approval on a card.
    NoRecord,
}

/// How the server of a rule stands in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OutsideServerState {
    /// It is off.
    Off,
    /// The project doesn't have it.
    Gone,
}

/// One user rule in the rules list (O9 RW1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuleView {
    /// The rule's id.
    pub rule_id: String,
    /// What it decides.
    pub verdict: RuleVerdict,
    /// The tool class it applies to.
    pub class: RuleClass,
    /// The rule in P2.1 R6's display form.
    pub display: String,
    /// For a shell allow rule: whether no further words may follow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
    /// When it was made, as the file says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    /// For a prefix shell allow rule on one of P2.1 P4's interpreters: its command word.
    pub interpreter: Option<String>,
    /// For an outside rule: what it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside: Option<OutsideRuleView>,
}

/// Params of `rules.list` (O9 RW1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesListParams {
    /// The project.
    pub project_id: String,
}

/// Result of `rules.list` (O9 RW1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesListResult {
    /// The project's rules state.
    pub state: RulesState,
    /// The file's SHA-256 in lowercase hex; `null` when the file is missing.
    pub hash: Option<String>,
    /// The rules file's absolute path.
    pub file: String,
    /// The file's valid rules in file order; empty while `unreadable`.
    pub rules: Vec<RuleView>,
}

/// The rule of a `rules.add` (O9 RW2): `command` for `shell`, `glob` for `read` and `write`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NewRule {
    /// `deny` or `ask`; `allow` is refused (Q5).
    pub verdict: RuleVerdict,
    /// The tool class.
    pub class: RuleClass,
    /// The command text as typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The path pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glob: Option<String>,
}

/// Params of `rules.add` (O9 RW2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesAddParams {
    /// The project.
    pub project_id: String,
    /// The file's hash the change starts from; `null` for a missing file.
    pub base_hash: Option<String>,
    /// The rule to add.
    pub rule: NewRule,
}

/// Result of `rules.add` (O9 RW2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesAddResult {
    /// The new rule's id.
    pub rule_id: String,
    /// The file's hash after the write.
    pub hash: String,
}

/// Params of `rules.remove`: from a prompt's Undo with `chatId` and `askId` (P2.4 AU3), else from the rules list (O9 RW3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesRemoveParams {
    /// The project whose rules file holds the rule.
    pub project_id: String,
    /// The rule to remove; from an Undo, an allow rule only.
    pub rule_id: String,
    /// With `askId`: the chat whose prompt's Undo this is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    /// With `chatId`: the prompt that wrote the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
}

/// Result of `rules.remove`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesRemoveResult {
    /// The file's hash after a removal from the rules list (O9 RW3); absent for an Undo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// Params of `rules.acknowledge` (P2.4 R7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesAcknowledgeParams {
    /// The project.
    pub project_id: String,
    /// The hash `rules.status` showed; `null` for a missing file.
    pub hash: Option<String>,
}

/// Result of `rules.acknowledge`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RulesAcknowledgeResult {}

/// Params of `chat.setMode` (P2.4 M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSetModeParams {
    /// The chat.
    pub chat_id: String,
    /// The new mode.
    pub mode: ChatMode,
}

/// Result of `chat.setMode`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatSetModeResult {}

/// A project's rules state (P2.4 R5 to R7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RulesState {
    /// The file is the one svapna last wrote or the user acknowledged.
    Ok,
    /// The file changed outside the app; its allow rules wait for an acknowledge (R6).
    ChangedOutside,
    /// The file can't be read; every action asks (R5).
    Unreadable,
}

/// How a rule differs from the acknowledged file (P2.4 R7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleChangeKind {
    /// New since the acknowledged file.
    Added,
    /// Gone since the acknowledged file.
    Removed,
    /// Same id, different rule.
    Changed,
}

/// One rule added, removed or changed since the acknowledged file (P2.4 R7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuleChange {
    /// What happened to it.
    pub change: RuleChangeKind,
    /// The rule's id.
    pub rule_id: String,
    /// The rule in P2.1 R6's display form; for `removed`, as it was.
    pub rule: String,
    /// For `changed`: the rule as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// True for an allow rule of an outside tool that svapna has no approval of, so it won't count (V2.6 MCP4 U2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rests: Option<bool>,
}

/// Params of the `rules.status` notification (P2.4 R7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RulesStatusParams {
    /// The project.
    pub project_id: String,
    /// Its rules state.
    pub state: RulesState,
    /// The file's SHA-256 in lowercase hex; `null` when the file is missing.
    pub hash: Option<String>,
    /// The rules file's absolute path.
    pub file: String,
    /// For `changedOutside`: every rule added, removed or changed since the acknowledged file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<RuleChange>>,
    /// The ids of rules that are reported and ignored (invalid allow rules, R2).
    #[serde(default)]
    pub ignored_rule_ids: Vec<String>,
}
