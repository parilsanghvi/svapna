//! `finish_task { summary }` (P2.5 F1): the agent's done signal; the loop closes the task, never the tool runner.

use serde::Deserialize;

/// The arguments of `finish_task`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Ends the task once the user's request is done, including a question you have answered: svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded."
)]
pub struct FinishTaskArgs {
    /// A short account of what you did, for the user and the commit message: the first line is the commit's title.
    #[schemars(length(min = 1, max = 2000))]
    pub summary: String,
}

/// The display of a finished task (F4).
#[must_use]
pub fn display(files: usize) -> String {
    match files {
        0 => "finished the task (no changes)".to_owned(),
        1 => "finished the task (1 file)".to_owned(),
        n => format!("finished the task ({n} files)"),
    }
}

/// The result a closing `finish_task` gets (F4).
#[must_use]
pub fn result_text(commit: Option<&str>) -> String {
    match commit {
        Some(c) => format!("Task finished. Commit {c}."),
        None => "Task finished; nothing had changed, so there is no commit.".to_owned(),
    }
}

/// The result when its commit failed (C5).
#[must_use]
pub fn commit_failed_text(reason: &str) -> String {
    format!("Task not finished: the commit failed ({reason}).")
}

/// The `notRun` text when an earlier call of its turn failed (F2, Q26).
pub const NOT_RUN_EARLIER_FAILED: &str = "not run: an earlier call in this turn failed. Deal with that first, then call finish_task again.";

/// The `notRun` text of calls after it in its turn (F2, C5).
pub const NOT_RUN_FINISHING: &str = "not run: the task was being finished";
