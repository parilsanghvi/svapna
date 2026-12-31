//! Rule sets: validation, compiled patterns, built-in rule ids and the stable text form (R1 to R6, L4).

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::glob::Glob;
use crate::model::{Decision, Rule, RuleDraft, RulePattern, RuleSource, ToolClass};

/// Fixed ids of the built-in rules (R5, W11).
pub mod builtin {
    /// Secret file names, deny for every class.
    pub const SECRET_FILES: &str = "builtin:secret-files";
    /// svapna home's `daemon\token`, deny for every class.
    pub const DAEMON_TOKEN: &str = "builtin:daemon-token";
    /// A read of anything in svapna home, deny.
    pub const SVAPNA_HOME_READ: &str = "builtin:svapna-home-read";
    /// A file-tool write inside a `.git` folder or to a `.git` file, deny.
    pub const GIT_WRITE: &str = "builtin:git-write";
    /// A hard-linked file: deny for file actions and redirects, ask as a shell argument.
    pub const HARD_LINK: &str = "builtin:hard-link";
    /// UNC, device, stream and DOS device paths and links to remote targets, deny.
    pub const REFUSED_PATH: &str = "builtin:refused-path";
    /// The always-ask set: writes in svapna home, shell paths in or above it.
    pub const SVAPNA_HOME_ASK: &str = "builtin:svapna-home-ask";
    /// A shell path argument under `.git`, ask.
    pub const GIT_PATH_ASK: &str = "builtin:git-path-ask";
    /// A shell path argument outside the workspace, ask.
    pub const OUTSIDE_PATH_ASK: &str = "builtin:outside-path-ask";
    /// A read inside the workspace, allow.
    pub const READ_INSIDE: &str = "builtin:read-inside";
    /// A read elsewhere, ask.
    pub const READ_OUTSIDE: &str = "builtin:read-outside";
    /// A write inside the workspace: ask, or allow in Accept edits.
    pub const WRITE_INSIDE: &str = "builtin:write-inside";
    /// A write elsewhere, ask.
    pub const WRITE_OUTSIDE: &str = "builtin:write-outside";
    /// A shell command, ask.
    pub const SHELL_DEFAULT: &str = "builtin:shell-default";
}

/// One built-in rule, for display (R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinRule {
    /// Its fixed id.
    pub id: &'static str,
    /// What it does.
    pub description: &'static str,
}

/// Every built-in rule; they are always present and can't be undone (W18).
pub const BUILTIN_RULES: [BuiltinRule; 14] = [
    BuiltinRule {
        id: builtin::SECRET_FILES,
        description: "deny secret files (.env, keys, credentials, .ssh, .aws, .gnupg) for every tool",
    },
    BuiltinRule {
        id: builtin::DAEMON_TOKEN,
        description: "deny svapna's daemon token for every tool",
    },
    BuiltinRule {
        id: builtin::SVAPNA_HOME_READ,
        description: "deny reads inside svapna's data folder",
    },
    BuiltinRule {
        id: builtin::GIT_WRITE,
        description: "deny file writes inside a .git folder or to a .git file",
    },
    BuiltinRule {
        id: builtin::HARD_LINK,
        description: "deny hard-linked files for file tools and redirects; ask as a shell argument",
    },
    BuiltinRule {
        id: builtin::REFUSED_PATH,
        description: "deny UNC, device, stream and DOS device paths and links to remote targets",
    },
    BuiltinRule {
        id: builtin::SVAPNA_HOME_ASK,
        description: "always ask for writes inside svapna's data folder and shell commands that name it",
    },
    BuiltinRule {
        id: builtin::GIT_PATH_ASK,
        description: "ask for shell path arguments under .git",
    },
    BuiltinRule {
        id: builtin::OUTSIDE_PATH_ASK,
        description: "ask for shell path arguments outside the workspace",
    },
    BuiltinRule {
        id: builtin::READ_INSIDE,
        description: "allow reads inside the workspace",
    },
    BuiltinRule {
        id: builtin::READ_OUTSIDE,
        description: "ask for reads elsewhere",
    },
    BuiltinRule {
        id: builtin::WRITE_INSIDE,
        description: "ask for writes inside the workspace (allow in Accept edits)",
    },
    BuiltinRule {
        id: builtin::WRITE_OUTSIDE,
        description: "ask for writes elsewhere",
    },
    BuiltinRule {
        id: builtin::SHELL_DEFAULT,
        description: "ask for shell commands",
    },
];

/// Why a rule is invalid (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleProblem {
    /// The id is not a UUID.
    IdNotUuid,
    /// The pattern or command name is empty.
    EmptyPattern,
    /// The glob does not compile.
    BadGlob,
    /// The tool class is not one svapna knows.
    UnknownClass,
    /// A path pattern on a shell rule, or a shell pattern on a file rule.
    PatternMismatch,
    /// An outside rule whose server isn't an id, or whose other fields don't fit its verdict (V2.6 MCP4 M2).
    BadOutside,
    /// A rule given as a project rule claims to be built in.
    BuiltinSource,
    /// An earlier rule in the set has the same id.
    DuplicateId,
}

/// A rule that is reported and never applied (R6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvalidRule {
    /// The rule as given.
    pub rule: Rule,
    /// What is wrong with it.
    pub problem: RuleProblem,
}

/// A valid rule's pattern, ready to match.
#[derive(Debug, Clone)]
pub(crate) enum Compiled {
    Path(Glob),
    Shell {
        command: String,
        args: Vec<String>,
        exact: bool,
    },
    /// Judged by its caller, never by the engine.
    Outside,
}

/// A valid user rule.
#[derive(Debug, Clone)]
pub(crate) struct CompiledRule {
    pub(crate) id: String,
    pub(crate) class: ToolClass,
    pub(crate) verdict: Decision,
    pub(crate) pattern: Compiled,
}

/// The project's user rules (R6): every rule as given, the valid ones compiled and the invalid ones reported.
#[derive(Debug, Clone)]
pub struct RuleSet {
    rules: Vec<Rule>,
    compiled: Vec<CompiledRule>,
    invalid: Vec<InvalidRule>,
}

/// Whether a text is a UUID as svapna writes one: in small letters, with its hyphens.
fn is_plain_uuid(text: &str) -> bool {
    uuid::Uuid::try_parse(text).is_ok_and(|id| id.to_string() == text)
}

/// Checks one rule (R6).
fn compile(rule: &Rule) -> Result<CompiledRule, RuleProblem> {
    if rule.source == RuleSource::Builtin {
        return Err(RuleProblem::BuiltinSource);
    }
    if uuid::Uuid::try_parse(&rule.id).is_err() {
        return Err(RuleProblem::IdNotUuid);
    }
    let pattern = match (&rule.class, &rule.pattern) {
        (ToolClass::Unknown(_), _) => return Err(RuleProblem::UnknownClass),
        (ToolClass::Read | ToolClass::Write, RulePattern::Path { glob }) => {
            if glob.is_empty() {
                return Err(RuleProblem::EmptyPattern);
            }
            Compiled::Path(Glob::compile(glob).map_err(|_| RuleProblem::BadGlob)?)
        }
        (
            ToolClass::Shell,
            RulePattern::Shell {
                command,
                args,
                exact,
            },
        ) => {
            if command.is_empty() {
                return Err(RuleProblem::EmptyPattern);
            }
            Compiled::Shell {
                command: command.clone(),
                args: args.clone(),
                exact: *exact,
            }
        }
        (
            ToolClass::Outside,
            RulePattern::Outside {
                server,
                tool,
                entry,
                version,
            },
        ) => {
            let is_given = |field: &Option<String>| field.as_ref().is_some_and(|f| !f.is_empty());
            let fits = if rule.verdict == Decision::Allow {
                is_plain_uuid(&rule.id) && [tool, entry, version].into_iter().all(is_given)
            } else {
                // A name no tool has would look like a block and be none.
                tool.as_ref()
                    .is_none_or(|tool| !tool.is_empty() && !tool.contains('*'))
            };
            if !fits || !is_plain_uuid(server) {
                return Err(RuleProblem::BadOutside);
            }
            Compiled::Outside
        }
        _ => return Err(RuleProblem::PatternMismatch),
    };
    Ok(CompiledRule {
        id: rule.id.clone(),
        class: rule.class.clone(),
        verdict: rule.verdict,
        pattern,
    })
}

impl RuleSet {
    /// Validates and compiles the project's user rules; built-in rules are always present and need no entry.
    #[must_use]
    pub fn new(rules: Vec<Rule>) -> Self {
        let mut compiled = Vec::new();
        let mut invalid = Vec::new();
        let mut ids = HashSet::new();
        for rule in &rules {
            let checked = if ids.insert(rule.id.as_str()) {
                compile(rule)
            } else {
                Err(RuleProblem::DuplicateId)
            };
            match checked {
                Ok(c) => compiled.push(c),
                Err(problem) => invalid.push(InvalidRule {
                    rule: rule.clone(),
                    problem,
                }),
            }
        }
        Self {
            rules,
            compiled,
            invalid,
        }
    }

    /// Every rule as given, in order.
    #[must_use]
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The rules that were not applied, and why.
    #[must_use]
    pub fn invalid(&self) -> &[InvalidRule] {
        &self.invalid
    }

    /// The set with one more rule at the end (Always allow).
    #[must_use]
    pub fn with(&self, rule: Rule) -> Self {
        let mut rules = self.rules.clone();
        rules.push(rule);
        Self::new(rules)
    }

    /// The set without the user rule `id` (L4); everything else is unchanged.
    #[must_use]
    pub fn without(&self, id: &str) -> Self {
        Self::new(self.rules.iter().filter(|r| r.id != id).cloned().collect())
    }

    pub(crate) fn compiled(&self) -> &[CompiledRule] {
        &self.compiled
    }
}

/// Whether a word must be quoted in the text form.
fn needs_quotes(word: &str) -> bool {
    word.is_empty()
        || word.chars().any(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '\'' | '"'
                        | '\\'
                        | '$'
                        | '`'
                        | '*'
                        | '?'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '|'
                        | '&'
                        | ';'
                        | '#'
                        | '~'
                        | '!'
                )
        })
}

/// A word in the text form: as is, or single-quoted.
fn quote(word: &str) -> String {
    if needs_quotes(word) {
        format!("'{}'", word.replace('\'', r"'\''"))
    } else {
        word.to_owned()
    }
}

/// A tool's name with everything but visible ASCII as a code, so that two names that look the same don't (V2.6 MCP4 U3).
#[must_use]
pub fn plain_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_graphic() && c != '\\' {
            out.push(c);
        } else {
            out.extend(c.escape_unicode());
        }
    }
    out
}

impl fmt::Display for RulePattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path { glob } => f.write_str(glob),
            Self::Shell {
                command,
                args,
                exact,
            } => {
                f.write_str(&quote(command))?;
                for arg in args {
                    write!(f, " {}", quote(arg))?;
                }
                if *exact {
                    f.write_str(" (exact)")?;
                }
                Ok(())
            }
            Self::Outside { server, tool, .. } => match tool {
                Some(tool) => write!(f, "{server}: {}", plain_name(tool)),
                None => write!(f, "{server}: every tool"),
            },
        }
    }
}

impl fmt::Display for Decision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Allow => "allow",
            Self::Judge => "judge",
            Self::Ask => "ask",
            Self::Deny => "deny",
        })
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.verdict, self.class, self.pattern)
    }
}

impl fmt::Display for RuleDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "allow {} {}", self.class, self.pattern)
    }
}
