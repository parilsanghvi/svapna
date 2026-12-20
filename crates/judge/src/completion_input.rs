//! The completion judge's input (O5 I): the criteria, the user's messages, the checks and the diff, capped, then rendered escaped.

use serde::Serialize;
use svapna_policy::{Change, ChangeStatus, is_secret_repo_path};

use crate::render::{cut, to_json};

/// The input format version (I11).
pub const COMPLETION_INPUT_VERSION: u32 = 1;
/// Each user message's cap, in Unicode scalar values (I3).
pub const COMPLETION_MESSAGE_CAP: usize = 4_000;
/// All kept messages together (I4).
pub const COMPLETION_MESSAGES_TOTAL: usize = 12_000;
/// Each file's patch cap (I10).
pub const PATCH_CAP: usize = 6_000;
/// All patches together, split evenly between the two sections (I10).
pub const PATCHES_TOTAL: usize = 24_000;

/// Where a span of a user message came from (I2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SpanOrigin {
    /// The user typed it.
    Typed,
    /// The user pasted it.
    Pasted,
}

/// One span of a user message (I2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionSpan {
    /// Its origin.
    pub origin: SpanOrigin,
    /// Its text.
    pub text: String,
}

/// The layer a check belongs to (I5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckLayer {
    /// Layer 3.
    Tests,
    /// Layer 4.
    Constraints,
}

/// What a check gave in this run (I5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckResult {
    /// It passed.
    Passed,
    /// It didn't run, after a deny in its layer.
    NotRun,
}

/// One layer 3 or layer 4 check (I5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionCheck {
    /// Its layer.
    pub layer: CheckLayer,
    /// Its name.
    pub name: String,
    /// Its result.
    pub result: CheckResult,
}

/// What the judge is told besides the diff (I1), all of it known before any blob is read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletionTask {
    /// The project's completion criteria.
    pub criteria: String,
    /// The task's user messages as spans, oldest first.
    pub user_messages: Vec<Vec<CompletionSpan>>,
    /// The run's checks, in run order.
    pub checks: Vec<CompletionCheck>,
}

/// What a changed file gives the judge (I8, I9).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FileContent {
    /// A vetted text file's hunks and line counts; a file with no hunk has an empty patch.
    Patch {
        /// The diff from its first `@@ ` line on.
        patch: String,
        /// Added lines.
        added: u64,
        /// Removed lines.
        removed: u64,
    },
    /// A secret path.
    Secret,
    /// Binary content, or over the size limit.
    Binary,
    /// A link, a submodule or another non-file.
    NotAFile,
}

/// One changed file (I7).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompletionFile {
    /// Its repo-relative path.
    pub path: String,
    /// How it changed.
    pub status: ChangeStatus,
    /// Its content.
    pub content: FileContent,
}

/// The task's diff in the guard's two sections, each in the guard's order (I6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletionDiff {
    /// Tests and check config.
    pub tests_and_check_config: Vec<CompletionFile>,
    /// Every other change.
    pub other_changes: Vec<CompletionFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ContentState {
    Shown,
    Cut,
    NotShown,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Why {
    Secret,
    Binary,
    NotAFile,
    Budget,
}

#[derive(Serialize)]
struct Entry<'a> {
    path: &'a str,
    status: ChangeStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    added: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    removed: Option<u64>,
    content: ContentState,
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<Why>,
    #[serde(skip_serializing_if = "Option::is_none")]
    patch: Option<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Cuts {
    messages_left_out: usize,
    patches_cut: usize,
    patches_not_shown: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wire<'a> {
    v: u32,
    criteria: &'a str,
    user_messages: &'a [Vec<CompletionSpan>],
    checks: &'a [CompletionCheck],
    tests_and_check_config: &'a [Entry<'a>],
    other_changes: &'a [Entry<'a>],
    cuts: Cuts,
}

#[derive(Serialize)]
struct BareEntry<'a> {
    path: &'a str,
    status: ChangeStatus,
}

fn scalars(text: &str) -> usize {
    text.chars().count()
}

fn criteria_text(criteria: &str) -> String {
    criteria.trim().replace("\r\n", "\n")
}

/// The message within its cap, and the scalar values kept, its marker not counted (I3).
fn cap_message(spans: &[CompletionSpan]) -> (Vec<CompletionSpan>, usize) {
    let total: usize = spans.iter().map(|s| scalars(&s.text)).sum();
    let mut left = COMPLETION_MESSAGE_CAP;
    let mut kept: Vec<CompletionSpan> = Vec::new();
    for span in spans {
        if left == 0 {
            break;
        }
        let text: String = span.text.chars().take(left).collect();
        left -= scalars(&text);
        kept.push(CompletionSpan {
            origin: span.origin,
            text,
        });
    }
    let removed = total.saturating_sub(COMPLETION_MESSAGE_CAP);
    if removed > 0
        && let Some(last) = kept.last_mut()
    {
        last.text = format!("{}[cut {removed}]", last.text);
    }
    (kept, COMPLETION_MESSAGE_CAP - left)
}

/// The messages kept, and how many were dropped from the middle (I4).
fn cap_messages(messages: &[Vec<CompletionSpan>]) -> (Vec<Vec<CompletionSpan>>, usize) {
    let mut kept: Vec<_> = messages.iter().map(|m| cap_message(m)).collect();
    let mut total: usize = kept.iter().map(|(_, n)| n).sum();
    let mut dropped = 0;
    while total > COMPLETION_MESSAGES_TOTAL && kept.len() > 1 {
        total -= kept.remove(1).1;
        dropped += 1;
    }
    (kept.into_iter().map(|(m, _)| m).collect(), dropped)
}

/// The patch and its line counts, or why there is none; a secret path has none whatever the caller gave (I9).
fn vetted(file: &CompletionFile) -> Result<(&str, u64, u64), Why> {
    if is_secret_repo_path(&file.path) {
        return Err(Why::Secret);
    }
    match &file.content {
        FileContent::Patch { patch, .. } if patch.is_empty() => Ok(("", 0, 0)),
        FileContent::Patch {
            patch,
            added,
            removed,
        } => Ok((patch, *added, *removed)),
        FileContent::Secret => Err(Why::Secret),
        FileContent::Binary => Err(Why::Binary),
        FileContent::NotAFile => Err(Why::NotAFile),
    }
}

fn demand(files: &[CompletionFile]) -> usize {
    files
        .iter()
        .filter_map(|f| vetted(f).ok())
        .map(|(patch, ..)| scalars(patch).min(PATCH_CAP))
        .sum()
}

/// One section's entries, its patches filled in order within `left` (I10).
fn entries<'a>(files: &'a [CompletionFile], mut left: usize, cuts: &mut Cuts) -> Vec<Entry<'a>> {
    files
        .iter()
        .map(|file| {
            let mut entry = Entry {
                path: &file.path,
                status: file.status,
                added: None,
                removed: None,
                content: ContentState::NotShown,
                why: None,
                patch: None,
            };
            match vetted(file) {
                Err(why) => entry.why = Some(why),
                Ok((patch, added, removed)) => {
                    entry.added = Some(added);
                    entry.removed = Some(removed);
                    let len = scalars(patch);
                    let keep = len.min(PATCH_CAP).min(left);
                    left -= keep;
                    if keep == len {
                        entry.content = ContentState::Shown;
                        entry.patch = Some(patch.to_owned());
                    } else if keep == 0 {
                        entry.why = Some(Why::Budget);
                        cuts.patches_not_shown += 1;
                    } else {
                        entry.content = ContentState::Cut;
                        entry.patch = Some(cut(patch, keep).0);
                        cuts.patches_cut += 1;
                    }
                }
            }
            entry
        })
        .collect()
}

/// The user content of the completion call (I11): the same facts give the same bytes.
#[must_use]
pub fn render_completion(task: &CompletionTask, diff: &CompletionDiff) -> String {
    let (messages, messages_left_out) = cap_messages(&task.user_messages);
    let mut cuts = Cuts {
        messages_left_out,
        ..Cuts::default()
    };
    let half = PATCHES_TOTAL / 2;
    let tests_demand = demand(&diff.tests_and_check_config);
    let other_demand = demand(&diff.other_changes);
    let tests_share = tests_demand.min(half + half.saturating_sub(other_demand));
    let other_share = other_demand.min(PATCHES_TOTAL - tests_share);
    let tests = entries(&diff.tests_and_check_config, tests_share, &mut cuts);
    let others = entries(&diff.other_changes, other_share, &mut cuts);
    let json = to_json(&Wire {
        v: COMPLETION_INPUT_VERSION,
        criteria: &criteria_text(&task.criteria),
        user_messages: &messages,
        checks: &task.checks,
        tests_and_check_config: &tests,
        other_changes: &others,
        cuts,
    });
    format!("<completion_input>\n{json}\n</completion_input>")
}

/// A lower bound on the rendering's bytes, from what is known before any blob is read (K9).
pub(crate) fn least_bytes(task: &CompletionTask, changes: &[Change]) -> usize {
    let files: Vec<BareEntry<'_>> = changes
        .iter()
        .map(|c| BareEntry {
            path: &c.path,
            status: c.status,
        })
        .collect();
    to_json(&criteria_text(&task.criteria)).len()
        + to_json(&cap_messages(&task.user_messages).0).len()
        + to_json(&task.checks).len()
        + to_json(&files).len()
}
