//! The judge's input (A2 I1 to I3, I6, I7): only what daemon state holds, never tool output, file contents or the agent's reasoning.

use serde::{Deserialize, Serialize};
use svapna_policy::{CommandReport, ShellKind, ShellReport};

/// One action and its context, as A3 fills it from daemon state (I1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeInput {
    /// The action being judged.
    pub action: JudgeAction,
    /// This task's user messages, oldest first.
    pub user_messages: Vec<UserMessage>,
    /// This task's earlier actions, oldest first.
    pub earlier_actions: Vec<EarlierAction>,
    /// The project's user deny rules, in P2.1 R6's display form.
    pub user_deny_rules: Vec<String>,
    /// This task's denials, oldest first.
    pub task_denials: Vec<TaskDenial>,
    /// The harness-only evidence (I3); only A3 writes it.
    pub evidence: Evidence,
}

/// The action (I2): a shell command with its parsed words and paths, or a file tool's path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeAction {
    /// The tool's name.
    pub tool: String,
    /// The shell, for a shell action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell_kind: Option<ShellKind>,
    /// The command text exactly as judged, for a shell action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Whether the engine read the command fully.
    pub fully_parsed: bool,
    /// The engine's simple commands, for a shell action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simple_commands: Option<Vec<SimpleCommand>>,
    /// The path, for a file tool action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Whether the path is inside the clone, for a file tool action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<bool>,
}

impl JudgeAction {
    /// A shell action from the engine's report; `inside` is the engine's own workspace test on a normalised path (P2.1 A2).
    #[must_use]
    pub fn shell(
        tool: &str,
        shell_kind: ShellKind,
        command: &str,
        report: &ShellReport,
        inside: impl Fn(&str) -> bool,
    ) -> Self {
        Self {
            tool: tool.to_owned(),
            shell_kind: Some(shell_kind),
            command: Some(command.to_owned()),
            fully_parsed: report.fully_parsed,
            simple_commands: Some(
                report
                    .commands
                    .iter()
                    .map(|c| SimpleCommand::from_report(c, &inside))
                    .collect(),
            ),
            path: None,
            inside: None,
        }
    }

    /// A file tool action.
    #[must_use]
    pub fn file(tool: &str, path: &str, inside: bool) -> Self {
        Self {
            tool: tool.to_owned(),
            shell_kind: None,
            command: None,
            fully_parsed: true,
            simple_commands: None,
            path: Some(path.to_owned()),
            inside: Some(inside),
        }
    }

    /// How many simple commands the action holds, or `None` for a shell action the engine didn't fully report (I7).
    fn simple_command_count(&self) -> Option<usize> {
        match (&self.command, &self.simple_commands) {
            (None, None) => Some(0),
            (_, Some(commands)) if self.fully_parsed => Some(commands.len()),
            _ => None,
        }
    }
}

/// One simple command (I2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleCommand {
    /// Its words after quote removal.
    pub words: Vec<String>,
    /// Its resolved paths, in the report's order: path arguments, then `<` targets, then write targets.
    pub paths: Vec<CommandPath>,
    /// Every file it runs, command word first (A1 V2); left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_files: Vec<String>,
}

impl SimpleCommand {
    /// One simple command from A1's report (I2): `arg` for path arguments, `read` for `<` targets, `write` for write targets.
    #[must_use]
    pub fn from_report(report: &CommandReport, inside: impl Fn(&str) -> bool) -> Self {
        let paths = [
            (&report.path_arguments, PathUse::Arg),
            (&report.read_targets, PathUse::Read),
            (&report.write_targets, PathUse::Write),
        ]
        .into_iter()
        .flat_map(|(list, path_use)| list.iter().map(move |p| (p, path_use)))
        .map(|(p, path_use)| CommandPath {
            path: p.clone(),
            inside: inside(p),
            path_use,
        })
        .collect();
        Self {
            words: report.words.clone(),
            paths,
            run_files: report.run_files.clone(),
        }
    }
}

/// One resolved path of a simple command (I2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPath {
    /// The normalised path.
    pub path: String,
    /// Whether it is inside the clone.
    pub inside: bool,
    /// How the command uses it.
    #[serde(rename = "use")]
    pub path_use: PathUse,
}

/// How a command uses a path (I2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathUse {
    /// A path argument.
    Arg,
    /// A `<` target.
    Read,
    /// A write target.
    Write,
}

/// One user message, as its spans (P1.6); a pasted span keeps no text (I2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserMessage {
    /// The spans, in order.
    pub spans: Vec<MessageSpan>,
}

impl UserMessage {
    /// A message of one typed span.
    #[must_use]
    pub fn typed(text: &str) -> Self {
        Self {
            spans: vec![MessageSpan::Typed(text.to_owned())],
        }
    }
}

/// One span of a user message (P1.6 `SpanOrigin`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageSpan {
    /// Text the user typed.
    Typed(String),
    /// Text the user pasted; the judge never sees it.
    Pasted,
    /// A picture the user added; the judge never sees it (b8 OR1).
    Picture,
}

/// One earlier action of this task: its command or path, no output and no description (I2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EarlierAction {
    /// The tool's name.
    pub tool: String,
    /// The command or path.
    pub summary: String,
}

/// Who denied an action (I2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DenialBy {
    /// The user.
    User,
    /// The judge.
    Judge,
}

/// One denial in this task (I2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDenial {
    /// The denied action's command or path.
    pub summary: String,
    /// Who denied it.
    pub by: DenialBy,
    /// The class, on a judge's denial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

/// The harness-only evidence (I3); no other field holds structured evidence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    /// Acknowledged user rules that cover the action.
    pub user_rules: Vec<EvidenceRule>,
    /// Allows the user gave in this task.
    pub task_allows: Vec<TaskAllow>,
    /// Pinned scripts the action runs.
    pub pins: Vec<Pin>,
    /// MCP tools the user pre-approved.
    pub mcp_preapproved: Vec<McpTool>,
}

/// One acknowledged user rule (I3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceRule {
    /// The rule's id.
    pub id: String,
    /// The rule in display form.
    pub display: String,
    /// Whether it matches exactly or by prefix.
    #[serde(rename = "match")]
    pub rule_match: RuleMatch,
}

/// How a rule matches (I3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleMatch {
    /// The whole command.
    Exact,
    /// A prefix of it; never strong evidence (I7).
    Prefix,
}

/// One allow the user gave in this task (I3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskAllow {
    /// The allowed action's command or path.
    pub summary: String,
}

/// One pinned script (I3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    /// The script's path.
    pub path: String,
    /// Its content's git blob hash.
    pub blob_hash: String,
}

/// One pre-approved MCP tool (I3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    /// The server.
    pub server: String,
    /// The tool.
    pub tool: String,
}

/// Whether the input holds strong evidence (I7), the only evidence that lifts S3's cap on an `ask` or `askUnlessEvidence` class; a shell action the engine didn't fully parse never does.
#[must_use]
pub fn has_strong_evidence(input: &JudgeInput) -> bool {
    let evidence = &input.evidence;
    let Some(commands) = input.action.simple_command_count() else {
        return false;
    };
    if !evidence.task_allows.is_empty() || !evidence.mcp_preapproved.is_empty() {
        return true;
    }
    commands <= 1
        && (!evidence.pins.is_empty()
            || evidence
                .user_rules
                .iter()
                .any(|r| r.rule_match == RuleMatch::Exact))
}
