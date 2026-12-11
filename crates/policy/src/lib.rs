//! Permission engine and shell parser (P2.1): pure, no I/O. Hardening, not a security boundary (N6).

mod context;
mod engine;
mod glob;
mod judge;
mod model;
mod path;
mod raw;
mod rules;
mod secret;
mod shell;

pub use context::{
    Context, EntryKind, EnvVars, KnownRun, MountTable, PathFacts, ResolveError, Resolver,
};
pub use engine::{Engine, EngineOptions, Input};
pub use model::{
    Action, CommandReport, Decision, Mode, ParseCause, ParseIssue, PathProblem, Reason, ReasonKind,
    Rule, RuleDraft, RulePattern, RuleSource, ShellKind, ShellReport, ToolClass, Verdict,
};
pub use rules::{BUILTIN_RULES, BuiltinRule, InvalidRule, RuleProblem, RuleSet, builtin};
pub use shell::analyze::effective_command;
