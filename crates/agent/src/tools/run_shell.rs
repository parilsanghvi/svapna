//! `run_shell { command, timeoutSeconds?, description? }` (P2.4 T4): one command through P2.3, in the chat's start folder.

use serde::Deserialize;

use super::text::thousands;

/// The arguments of `run_shell`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(description = "Runs one shell command.")]
pub struct RunShellArgs {
    /// The command, run exactly as written.
    pub command: String,
    /// The time limit in seconds, 1 to 3600; svapna cuts it to its configured maximum.
    #[schemars(range(min = 1, max = 3600))]
    pub timeout_seconds: Option<u64>,
    /// A short note of what the command does, at most 200 characters; the user sees it below the command.
    #[schemars(length(max = 200))]
    pub description: Option<String>,
}

/// The tool's description, stating the time limits read from config when the daemon started (T4, Q3).
#[must_use]
pub fn description(default_seconds: u32, max_seconds: u32) -> String {
    format!(
        "Runs one command in a fresh Git Bash shell (Windows PowerShell where Git Bash is missing), in the chat's folder, with no input. Nothing carries over between commands: no working folder, variables or functions. The user may need to allow the command first. The command has {} seconds by default and at most {} seconds (timeoutSeconds asks for another limit); a command that runs longer is stopped with everything it started. The result has the start and end of the output and the exit code.",
        thousands(u64::from(default_seconds)),
        thousands(u64::from(max_seconds)),
    )
}
