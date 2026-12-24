//! `finish_task { summary, review? }` (P2.5 F1, O0-P 3a): the agent's done signal; the loop closes the task, never the tool runner.

use serde::Deserialize;
use serde_json::{Map, Value};

/// The arguments of `finish_task`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Ends the task once the user's request is done. If they asked a question or for an explanation, write the whole answer as a message in the chat first, in this turn or an earlier one: they never see your thinking, and `summary` doesn't count as the answer. When the task changed files, svapna first runs the project's checks, if it has any; if one fails, you get the reason and the task stays open. Then svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded."
)]
pub struct FinishTaskArgs {
    /// A short account of what you did, for the user and the commit message: the first line is the commit's title. Never the only place an answer appears.
    #[schemars(length(min = 1, max = 2000))]
    pub summary: String,
    /// Only when the user should look at this change more closely than usual. svapna decides how closely the user reviews each task; this can make it stricter, never looser.
    pub review: Option<ReviewArgs>,
}

/// The stricter review the agent asks for; stored with the call until O6 reads it (O6 I3, P9).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ReviewArgs {
    /// approve: the user must accept the change before it reaches their folder. inspect: they must also open the changes first.
    pub level: AskedReview,
    /// Why, in a sentence or two, for the user: shown with the review as your words.
    #[schemars(length(min = 1, max = 500))]
    pub reason: String,
}

/// The levels the agent may ask for; its variants stay undocumented, so the schema is one plain `enum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(inline)]
pub enum AskedReview {
    Approve,
    Inspect,
}

/// The call's arguments as layer 1 checks them: a null `review` reads as absent (O0-P 3a).
#[must_use]
pub fn without_null_review(args: &Map<String, Value>) -> Map<String, Value> {
    let mut args = args.clone();
    if args.get("review").is_some_and(Value::is_null) {
        args.remove("review");
    }
    args
}

/// Refuses a review whose reason is only whitespace, which the schema can't say (O0-P 3a).
#[must_use]
pub fn blank_reason(args: &Map<String, Value>) -> Option<&'static str> {
    args.get("review")?
        .get("reason")?
        .as_str()
        .filter(|reason| !reason.is_empty() && reason.trim().is_empty())
        .map(|_| "at /review/reason: the reason is only whitespace")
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
