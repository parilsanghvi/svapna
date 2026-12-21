//! A project's config on the wire (O1 P1 to P6), and C3's and C4's caps and defaults.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ChatMode;

/// The most checks each of `test` and `constraint` holds (O1 C3).
pub const MAX_CHECKS: usize = 20;
/// The most characters of a check's `name` (O1 C3).
pub const MAX_CHECK_NAME_CHARS: usize = 80;
/// The most characters of a check's `command` (O1 C3).
pub const MAX_COMMAND_CHARS: usize = 500;
/// The most characters of a check's `folder` (O1 C3).
pub const MAX_FOLDER_CHARS: usize = 260;
/// A check's `folder` when none is given: the clone's root (O1 C3).
pub const DEFAULT_FOLDER: &str = ".";
/// The least a check's `timeoutMinutes` may be (O1 C3).
pub const MIN_TIMEOUT_MINUTES: i64 = 1;
/// The most a check's `timeoutMinutes` may be (O1 C3).
pub const MAX_TIMEOUT_MINUTES: i64 = 60;
/// A check's `timeoutMinutes` when none is given (O1 C3).
pub const DEFAULT_TIMEOUT_MINUTES: i64 = 10;
/// The most characters of `criteria`, each line break counting as one (O1 C3).
pub const MAX_CRITERIA_CHARS: usize = 1_000;
/// The most characters of one glob (O1 C4).
pub const MAX_GLOB_CHARS: usize = 300;
/// The most globs in one list (O1 C4).
pub const MAX_GLOBS: usize = 200;
/// The most characters of `install` (O1 C3).
pub const MAX_INSTALL_CHARS: usize = 500;
/// The most `gateRetries` may be (O1 C3).
pub const MAX_GATE_RETRIES: i64 = 10;
/// `gateRetries` when none is given (O1 C3).
pub const DEFAULT_GATE_RETRIES: i64 = 2;

/// One test or constraint of a project (O1 C3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectCheck {
    /// Its name, unique across both lists.
    pub name: String,
    /// The command the machine's shell runs.
    pub command: String,
    /// Where it runs, relative to the clone's root.
    pub folder: String,
    /// Its time limit in minutes.
    #[ts(type = "number")]
    pub timeout_minutes: i64,
}

/// What the gate does when its retries are used up (O1 C3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Escalation {
    /// Ask the user.
    #[default]
    Ask,
    /// Show the user a plan.
    ShowPlan,
}

/// How closely finished work is reviewed (O1 C3, P6).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewLevel {
    /// No review by the user is needed.
    #[default]
    Auto,
    /// The user approves.
    Approve,
    /// The user inspects the changes.
    Inspect,
}

/// A project's config with defaults filled in, its fields in C3's order (O1 C3, P6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfig {
    /// The tests, in run order.
    pub test: Vec<ProjectCheck>,
    /// The constraints, in run order.
    pub constraint: Vec<ProjectCheck>,
    /// The completion criteria; only whitespace means none.
    pub criteria: String,
    /// The gate surface's test files.
    pub test_files: Vec<String>,
    /// The gate surface's check config.
    pub check_config: Vec<String>,
    /// The critical paths.
    pub critical_paths: Vec<String>,
    /// Ignored files to copy into a clone.
    pub copy_ignored: Vec<String>,
    /// The install command; empty means none.
    pub install: String,
    /// The mode a new chat starts in.
    pub default_mode: ChatMode,
    /// How many times the gate retries.
    #[ts(type = "number")]
    pub gate_retries: i64,
    /// What happens when the retries are used up.
    pub escalation: Escalation,
    /// The least review a task gets.
    pub review_minimum: ReviewLevel,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            test: Vec::new(),
            constraint: Vec::new(),
            criteria: String::new(),
            test_files: Vec::new(),
            check_config: Vec::new(),
            critical_paths: Vec::new(),
            copy_ignored: Vec::new(),
            install: String::new(),
            default_mode: ChatMode::Ask,
            gate_retries: DEFAULT_GATE_RETRIES,
            escalation: Escalation::Ask,
            review_minimum: ReviewLevel::Auto,
        }
    }
}

/// One check an onboarding run proposes (O7 T2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProposedCheck {
    /// Its name.
    pub name: String,
    /// Its command.
    pub command: String,
}

/// The draft an onboarding run ends with, absent fields filled in as none (O7 T2, P4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigProposal {
    /// The tests.
    pub test: Vec<ProposedCheck>,
    /// The constraints.
    pub constraint: Vec<ProposedCheck>,
    /// The gate surface's test files.
    pub test_files: Vec<String>,
    /// The gate surface's check config.
    pub check_config: Vec<String>,
    /// The critical paths.
    pub critical_paths: Vec<String>,
    /// The install command; `null` means none.
    pub install: Option<String>,
    /// Ignored files to copy into a clone.
    pub copy_ignored: Vec<String>,
}

/// Params of `onboarding.start` (O7 G1, P1): the folder of the chat that showed the card, or the project's path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OnboardingStartParams {
    /// The folder, as an absolute path.
    pub folder: String,
}

/// Result of `onboarding.start` (O7 G1, P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OnboardingStartResult {
    /// The new onboarding chat.
    pub chat_id: String,
    /// The project the folder resolved to.
    pub project_id: String,
}

/// A project config's state (O1 H4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProjectConfigState {
    /// The file is the one svapna last wrote or the user acknowledged, or there is none.
    Ok,
    /// The file changed outside the app and waits for an acknowledge.
    ChangedOutside,
    /// The file can't be used.
    Unreadable,
}

/// What happened to a value since the acknowledged file (O1 H6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConfigChangeKind {
    /// New since the acknowledged file.
    Added,
    /// Gone since the acknowledged file.
    Removed,
    /// Another value than in the acknowledged file.
    Changed,
}

/// One change from the acknowledged file to the file as it is (O1 H6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfigChange {
    /// The field, as C3 names it.
    pub field: String,
    /// For `test` and `constraint`: the check's name; absent for `order`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// For `test` and `constraint`: `command`, `folder`, `timeoutMinutes` or `order`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// What happened.
    pub change: ConfigChangeKind,
    /// The acknowledged value, for `removed` and `changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The file's value, for `added` and `changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// Why a config file can't be used (O1 P4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConfigProblemKind {
    /// Not valid TOML.
    Syntax,
    /// Not UTF-8.
    NotUtf8,
    /// No bytes.
    Empty,
    /// `v` is missing, not an integer or not 1.
    Version,
    /// A field has another type.
    WrongType,
    /// A field breaks a rule, or a required one is missing.
    InvalidValue,
    /// Over 1 MiB.
    TooLarge,
    /// Still locked after 2 seconds.
    Locked,
    /// Another I/O error.
    Io,
}

/// The first problem of an unreadable config file (O1 P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfigProblem {
    /// What is wrong.
    pub kind: ConfigProblemKind,
    /// For `wrongType` and `invalidValue`: where, such as `test[0].command`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// Params of the `projectConfig.status` notification, also part of `projectConfig.get`'s result (O1 P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigStatusParams {
    /// The project.
    pub project_id: String,
    /// Its config's state.
    pub state: ProjectConfigState,
    /// Whether the file is there.
    pub exists: bool,
    /// The file's SHA-256 in lowercase hex; `null` without a file or when its bytes weren't read whole.
    pub hash: Option<String>,
    /// The file's full path.
    pub file: String,
    /// For `changedOutside`: the changes since the acknowledged file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<ConfigChange>>,
    /// For `unreadable`: the first problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<ConfigProblem>,
    /// The ignored keys, sorted, at most 100; those in a check as `test[0].key`.
    pub unknown_keys: Vec<String>,
}

/// Params of `projectConfig.get` (O1 P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigGetParams {
    /// The project.
    pub project_id: String,
}

/// Result of `projectConfig.get` (O1 P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigGetResult {
    /// The config's status.
    pub status: ProjectConfigStatusParams,
    /// The file's values with defaults filled in; `null` while `unreadable`.
    pub config: Option<ProjectConfig>,
}

/// Params of `projectConfig.set` (O1 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigSetParams {
    /// The project.
    pub project_id: String,
    /// The hash the values were based on; `null` for no file.
    pub base_hash: Option<String>,
    /// Every final value.
    pub config: ProjectConfig,
}

/// Result of `projectConfig.set` (O1 P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigSetResult {
    /// The file's hash now.
    pub hash: String,
}

/// Params of `projectConfig.acknowledge` (O1 P3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectConfigAcknowledgeParams {
    /// The project.
    pub project_id: String,
    /// The hash `projectConfig.status` showed; `null` for no file.
    pub hash: Option<String>,
}

/// Result of `projectConfig.acknowledge`: the empty object `{}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectConfigAcknowledgeResult {}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_FOLDER, DEFAULT_GATE_RETRIES, DEFAULT_TIMEOUT_MINUTES, MAX_CHECK_NAME_CHARS,
        MAX_CHECKS, MAX_COMMAND_CHARS, MAX_CRITERIA_CHARS, MAX_FOLDER_CHARS, MAX_GATE_RETRIES,
        MAX_GLOB_CHARS, MAX_GLOBS, MAX_INSTALL_CHARS, MAX_TIMEOUT_MINUTES, MIN_TIMEOUT_MINUTES,
    };

    #[test]
    fn export_bindings_project_config_constants() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let lines = [
            format!("export const MAX_CHECKS = {MAX_CHECKS};"),
            format!("export const MAX_CHECK_NAME_CHARS = {MAX_CHECK_NAME_CHARS};"),
            format!("export const MAX_COMMAND_CHARS = {MAX_COMMAND_CHARS};"),
            format!("export const MAX_FOLDER_CHARS = {MAX_FOLDER_CHARS};"),
            format!("export const DEFAULT_FOLDER = \"{DEFAULT_FOLDER}\";"),
            format!("export const MIN_TIMEOUT_MINUTES = {MIN_TIMEOUT_MINUTES};"),
            format!("export const MAX_TIMEOUT_MINUTES = {MAX_TIMEOUT_MINUTES};"),
            format!("export const DEFAULT_TIMEOUT_MINUTES = {DEFAULT_TIMEOUT_MINUTES};"),
            format!("export const MAX_CRITERIA_CHARS = {MAX_CRITERIA_CHARS};"),
            format!("export const MAX_GLOB_CHARS = {MAX_GLOB_CHARS};"),
            format!("export const MAX_GLOBS = {MAX_GLOBS};"),
            format!("export const MAX_INSTALL_CHARS = {MAX_INSTALL_CHARS};"),
            format!("export const MAX_GATE_RETRIES = {MAX_GATE_RETRIES};"),
            format!("export const DEFAULT_GATE_RETRIES = {DEFAULT_GATE_RETRIES};"),
        ];
        let text = format!(
            "// Written by svapna-protocol's export_bindings_project_config_constants test (O1 P6). Do not edit.\n\n{}\n",
            lines.join("\n\n")
        );
        std::fs::write(
            std::path::Path::new(&dir).join("ProjectConfigConstants.ts"),
            text,
        )
        .expect("write ProjectConfigConstants.ts");
    }
}
