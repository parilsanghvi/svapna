//! Permission engine and shell parser (P2.1): pure, no I/O. Hardening, not a security boundary (N6).

mod context;
mod engine;
mod floor;
mod glob;
mod guard;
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
pub use floor::{
    ConfigHeld, Floor, FloorDetail, FloorInput, FloorLayer, FloorReason, FloorRow, ReviewLevel,
    critical_paths, review_floor,
};
pub use glob::validate_repo_glob;
pub use guard::{
    Cause, Change, ChangeStatus, ConfigEdit, ConfigEdits, GateFlag, GateLists, GuardInput,
    GuardResult, InvalidGateGlob, RepoGlobs, SurfaceChange, SurfaceClass, has_test_files,
    test_change_guard,
};
pub use model::{
    Action, CommandReport, Decision, Mode, ParseCause, ParseIssue, PathProblem, Reason, ReasonKind,
    Rule, RuleDraft, RulePattern, RuleSource, ShellKind, ShellReport, ToolClass, Verdict,
};
pub use rules::{
    BUILTIN_RULES, BuiltinRule, InvalidRule, RuleProblem, RuleSet, builtin, plain_name,
};
pub use secret::is_secret_path;
pub use shell::analyze::{effective_command, names_interpreter, reads_as_option};
pub use shell::rule_words;
