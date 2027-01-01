//! The public data model: actions, rules, verdicts and reports (T3, R1, V1, V2).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The shell a command is written for (T3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellKind {
    /// Git Bash.
    Bash,
    /// Windows PowerShell or pwsh.
    Powershell,
}

/// One action the agent wants to take (T3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    /// `read_file`, or the folder of `list` and `search`.
    Read {
        /// The path as the tool was given it.
        path: String,
    },
    /// `edit_file` or `write_file`.
    Write {
        /// The path as the tool was given it.
        path: String,
    },
    /// A shell command.
    Shell {
        /// The exact command text.
        command: String,
        /// Which shell runs it.
        shell_kind: ShellKind,
    },
}

/// The chat's permission mode (T4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Every write and shell command asks unless a rule allows it.
    Ask,
    /// Writes inside the workspace are allowed (E3).
    AcceptEdits,
    /// The agent acts without asking; a model judge decides what code doesn't (A1 T1).
    Auto,
}

/// Allow, judge, ask or deny, ordered from least to most strict (T5, A1 M2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    /// Runs without asking.
    Allow,
    /// A model judge decides; only in Auto, and the caller resolves it before anything is stored (A1 M2, C3).
    Judge,
    /// Needs the user.
    Ask,
    /// Refused.
    Deny,
}

/// A rule's tool class (R1); an unknown class read from a rules file makes the rule invalid (R6).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ToolClass {
    /// File reads.
    Read,
    /// File writes.
    Write,
    /// Shell commands.
    Shell,
    /// Tools of outside servers (V2.6 MCP4 M1); the engine never judges them.
    Outside,
    /// Any other name, kept so it can be reported.
    Unknown(String),
}

impl ToolClass {
    /// The wire name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Shell => "shell",
            Self::Outside => "outside",
            Self::Unknown(other) => other,
        }
    }
}

impl fmt::Display for ToolClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for ToolClass {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ToolClass {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(match name.as_str() {
            "read" => Self::Read,
            "write" => Self::Write,
            "shell" => Self::Shell,
            "outside" => Self::Outside,
            _ => Self::Unknown(name),
        })
    }
}

/// Who made a rule (R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleSource {
    /// Shipped with svapna (R5).
    Builtin,
    /// Written by the user, by hand or through Always allow.
    User,
}

/// What a rule matches (R2, R3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RulePattern {
    /// A gitignore-style glob, for `read` and `write` rules (R2).
    Path {
        /// The glob text.
        glob: String,
    },
    /// A command name and leading argument words, for `shell` rules (R3).
    Shell {
        /// The command name: a bare name or a path.
        command: String,
        /// The argument words that must follow it.
        #[serde(default)]
        args: Vec<String>,
        /// Whether no further words may follow.
        #[serde(default)]
        exact: bool,
    },
    /// A tool of an outside server, for `outside` rules (V2.6 MCP4 M1).
    Outside {
        /// The server's id.
        server: String,
        /// The tool's name; only a deny or ask rule may leave it out, for every tool of the server.
        #[serde(default)]
        tool: Option<String>,
        /// For an allow rule: the fingerprint of the server's entry it was made for.
        #[serde(default)]
        entry: Option<String>,
        /// For an allow rule: the hash of the tool it was made for.
        #[serde(default)]
        version: Option<String>,
    },
}

/// A permission rule (R1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// A version 7 UUID for user rules; `builtin:<name>` for built-in ones.
    pub id: String,
    /// The tool class it applies to.
    pub class: ToolClass,
    /// What it matches.
    pub pattern: RulePattern,
    /// What it decides.
    pub verdict: Decision,
    /// Who made it.
    pub source: RuleSource,
}

/// The rule Always allow would write, without an id: the caller assigns one (L1, W11).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleDraft {
    /// The tool class.
    pub class: ToolClass,
    /// The narrowest pattern (L2, L3).
    pub pattern: RulePattern,
}

impl RuleDraft {
    /// The user `allow` rule this draft becomes once the caller gives it an id.
    #[must_use]
    pub fn into_rule(self, id: String) -> Rule {
        Rule {
            id,
            class: self.class,
            pattern: self.pattern,
            verdict: Decision::Allow,
            source: RuleSource::User,
        }
    }
}

/// The fixed kinds of reason a verdict carries (V1); the wire names are the camelCase forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasonKind {
    /// A user deny rule matched.
    UserDeny,
    /// A secret file name (R5, A5, E6).
    SecretFile,
    /// A read inside svapna home.
    SvapnaHome,
    /// svapna home's `daemon\token`.
    Token,
    /// A `.git` path.
    GitFolder,
    /// A file with more than one hard link.
    HardLink,
    /// A UNC, device, stream or DOS device path, a link to a remote target, or an unresolvable file path.
    RefusedPath,
    /// The always-ask set (R5).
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
    /// Accept edits allowed a write inside the workspace (E3).
    AcceptEdits,
    /// The shell command could not be read fully (P4, P5).
    NotFullyParsed,
    /// PowerShell commands are never fully parsed (E5).
    Powershell,
    /// The scripts rule stopped an allow rule (S2).
    ScriptChanged,
    /// A unit the judge decides, in Auto only (A1 R1).
    AutoJudge,
    /// A run of a file that is missing, a folder or not known, in Auto only (A1 R1, S2).
    UnpinnedRun,
}

/// One reason behind a verdict (V1, F3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    /// The fixed kind.
    pub kind: ReasonKind,
    /// The decision this reason pushes toward.
    pub decision: Decision,
    /// The rule that caused it, if a rule did.
    #[serde(default)]
    pub rule_id: Option<String>,
    /// The path, word or token that caused it, if any.
    #[serde(default)]
    pub path: Option<String>,
}

/// Why a shell action was not fully parsed (P4, P5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParseCause {
    /// The parser reported an error.
    ParseError,
    /// Over 100,000 characters.
    TooLong,
    /// Nested deeper than 64 levels (P8).
    TooDeep,
    /// More tokens than the engine judges within P8's time.
    TooManyTokens,
    /// An ASCII control character other than tab and newline (P4, W14).
    ControlCharacter,
    /// A Unicode bidirectional control character.
    BidiControl,
    /// `$(` or a backtick outside single quotes, or a command substitution in a word.
    CommandSubstitution,
    /// A process substitution.
    ProcessSubstitution,
    /// A heredoc body holding a substitution (P4, W13).
    HeredocSubstitution,
    /// A word that is not known (P3, W12).
    UnknownWord,
    /// A path that can't be resolved (P5).
    UnresolvablePath,
    /// A UNC, device, stream or DOS device form in a shell argument (W2, W22).
    RefusedForm,
    /// `eval`, `source`, `exec`, `alias` and the other builtins P4 lists.
    ShellBuiltin,
    /// A function definition.
    FunctionDefinition,
    /// A background `&`.
    Background,
    /// An interpreter running inline code or reading its program from input.
    Interpreter,
    /// A command that runs another command or leaves the process tree.
    Runner,
    /// A git form that runs commands or changes its own configuration.
    GitForm,
    /// `find` with `-exec`, `-execdir`, `-ok` or `-okdir`.
    FindExec,
    /// An assignment prefix or a bare assignment.
    Assignment,
    /// `export`, `unset` and the like before a later command.
    StateBeforeCommand,
    /// A wrapper in a form P6 does not unwrap, or `env`.
    Wrapper,
    /// A `cd`, `pushd` or `popd` the engine can't track (P7).
    WorkingFolder,
    /// PowerShell (E5).
    Powershell,
}

/// A problem with a path (P5); also the detail of a refused path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathProblem {
    /// `C:x`.
    DriveRelative,
    /// `\x`.
    RootRelative,
    /// `\\host\…` or `//host/…`.
    Unc,
    /// `\\?\` or `\\.\`.
    Device,
    /// `name:stream`.
    Stream,
    /// `CON`, `NUL.txt` and the other DOS device names (P1.4 H15).
    DosDevice,
    /// `~user/`.
    TildeUser,
    /// `/proc`, `/cygdrive`, `/dev` or `/tmp` (I3).
    PosixSpecial,
    /// A link before a `..` component.
    LinkBeforeDotDot,
    /// The resolver failed.
    ResolverError,
    /// A link on the way points to a remote or device target.
    RemoteLink,
    /// A variable the engine does not know.
    UnknownVariable,
    /// More components or characters than a Windows path can hold.
    TooLong,
    /// A `..` above the drive root.
    AboveRoot,
}

impl PathProblem {
    /// Whether P1.4 refuses this form outright (R5), as opposed to it being unresolvable.
    #[must_use]
    pub fn is_refused_form(self) -> bool {
        matches!(
            self,
            Self::Unc | Self::Device | Self::Stream | Self::DosDevice
        )
    }
}

/// One cause of a not-fully-parsed shell action (V1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseIssue {
    /// The cause.
    pub cause: ParseCause,
    /// The word, path or name that caused it.
    #[serde(default)]
    pub detail: Option<String>,
    /// For a path, what was wrong with it.
    #[serde(default)]
    pub path_problem: Option<PathProblem>,
}

/// One simple command as the engine understood it (V1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandReport {
    /// Its words after quote removal; an unknown word appears as written.
    pub words: Vec<String>,
    /// Its normalised path arguments, `<` targets included outside Auto (A1).
    pub path_arguments: Vec<String>,
    /// Its normalised write targets (A3).
    pub write_targets: Vec<String>,
    /// The normalised file it directly runs, if any (A4).
    #[serde(default)]
    pub runs_file: Option<String>,
    /// Its normalised `<` targets, in Auto only (A1 V2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_targets: Vec<String>,
    /// Every file it runs, the command word first, in a fully parsed Auto action only (A1 V2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_files: Vec<String>,
}

/// What the engine understood of a shell command (V1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellReport {
    /// Whether the command was read fully (P4).
    pub fully_parsed: bool,
    /// Why not, when not.
    pub issues: Vec<ParseIssue>,
    /// The simple commands inside it.
    pub commands: Vec<CommandReport>,
}

/// The engine's answer for one action (V1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    /// Allow, judge, ask or deny.
    pub decision: Decision,
    /// Every contributing reason (F3, W11).
    pub reasons: Vec<Reason>,
    /// For a shell action, what was understood of it.
    #[serde(default)]
    pub shell: Option<ShellReport>,
    /// The rule Always allow would write, when it may be offered (L1).
    #[serde(default)]
    pub offer: Option<RuleDraft>,
    /// Whether the ask offers only allow once and deny, in Auto only (A1 H1).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hard_stop: bool,
    /// The user allow rules that cover any unit of the action, in Auto only (A1 EV).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}
