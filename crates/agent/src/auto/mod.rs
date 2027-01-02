//! Auto mode's permission flow parts (A3): the judge seam, the action key, the caps after the judge, the offers, the task state and the scripts.

pub mod book;
pub mod scripts;

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use svapna_judge::{
    ClassTable, ClassVerdict, Evidence, EvidenceRule, FailureCause, Judge, JudgeAction, JudgeInput,
    JudgeOutcome, JudgeRole, MeterHandle, RuleMatch, Stage, TaskAllow,
};
use svapna_policy::{
    Action, Context, Decision, Mode, ReasonKind, RulePattern, ShellReport, Verdict,
};
use svapna_protocol::{
    AutoAvailability, AutoClass, AutoStage, JudgeCause, PermissionAnswer, PromptStop, ProviderId,
    RulesState,
};
use svapna_store::{NoRoom, Pass, Place, Unreadable};

pub use book::{AutoBook, TaskBook};

use crate::rules::RulesView;

/// A boxed future, so the judge seam stays object-safe.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The judge as the flow calls it (A3 F1 step 5); A2's [`Judge`] in the product, a fake in tests.
pub trait AutoJudge: Send + Sync {
    /// Judges one input, writing meter rows through `meter`.
    fn judge<'a>(
        &'a self,
        input: &'a JudgeInput,
        meter: &'a MeterHandle,
    ) -> BoxFuture<'a, JudgeOutcome>;
    /// The class table its classes come from.
    fn class_table(&self) -> &ClassTable;
    /// The strong stage's model as it is now, for a chat that is told why commands aren't checked (Claude C3 J5).
    fn strong_model(&self) -> Option<String> {
        None
    }
    /// Whether a stage would ask one of Claude's models now (Claude C3 D7).
    fn asks_claude(&self) -> bool {
        false
    }
}

impl AutoJudge for Judge {
    fn judge<'a>(
        &'a self,
        input: &'a JudgeInput,
        meter: &'a MeterHandle,
    ) -> BoxFuture<'a, JudgeOutcome> {
        Box::pin(Self::judge(self, input, meter))
    }

    fn class_table(&self) -> &ClassTable {
        Self::class_table(self)
    }
}

/// Test-only counts of the predicate's opens and the harness git processes A3 starts (SEAM-IO-COUNT).
#[derive(Debug, Default)]
pub struct IoCounts {
    /// Files the predicate opened.
    pub opens: AtomicU64,
    /// Harness git processes started for scripts.
    pub git: AtomicU64,
}

/// One engine call A3 made (SEAM-ENGINE-LOG).
#[derive(Debug, Clone)]
pub struct EngineCall {
    /// The mode it ran in.
    pub mode: Mode,
    /// Whether the scripts predicate was given.
    pub known_run: bool,
    /// Its verdict.
    pub verdict: Verdict,
}

/// A tool call as SEAM-MCP sees it.
pub type McpTest = Arc<dyn Fn(&str, &Map<String, Value>) -> bool + Send + Sync>;

/// Test-only inputs to the flow; every field is `None` in the product.
#[derive(Clone, Default)]
#[expect(clippy::type_complexity, reason = "plain test hooks")]
pub struct AutoSeams {
    /// SEAM-MCP: calls the daemon classes as MCP calls before the judge.
    pub mcp: Option<McpTest>,
    /// SEAM-ENGINE-LOG.
    pub engine_log: Option<Arc<dyn Fn(EngineCall) + Send + Sync>>,
    /// SEAM-ENGINE-FAULT: the engine fails for matching actions.
    pub engine_fault: Option<Arc<dyn Fn(&Action) -> bool + Send + Sync>>,
    /// SEAM-IO-COUNT.
    pub io: Option<Arc<IoCounts>>,
    /// SEAM-HOLD-S: called before the predicate opens a file.
    pub before_open: Option<Arc<dyn Fn(&Path) + Send + Sync>>,
    /// SEAM-HOLD-S: called between an answer's re-judge and the run.
    pub before_run: Option<Arc<dyn Fn() + Send + Sync>>,
    /// SEAM-HASH: workspace-relative path to its (filtered, raw) blob ids, in place of git.
    pub hashes: Option<Arc<dyn Fn(&str) -> Option<(String, String)> + Send + Sync>>,
    /// R2's check: the live task state after each append.
    pub live_book: Option<Arc<Mutex<Option<AutoBook>>>>,
}

impl std::fmt::Debug for AutoSeams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoSeams").finish_non_exhaustive()
    }
}

/// What a run needs for Auto (A3 F1, U1).
#[derive(Clone)]
pub struct AutoServices {
    /// The judge.
    pub judge: Arc<dyn AutoJudge>,
    /// Test-only inputs.
    pub seams: AutoSeams,
}

impl std::fmt::Debug for AutoServices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoServices").finish_non_exhaustive()
    }
}

/// Writes the judge's meter rows to the store (A3 U1, A2 M1).
pub struct StoreMeter {
    /// The store.
    pub store: Arc<svapna_store::Store>,
}

impl svapna_judge::Meter for StoreMeter {
    fn place(
        &self,
        provider: ProviderId,
        role: JudgeRole,
    ) -> BoxFuture<'_, Result<(Place, Pass), NoRoom>> {
        let store = Arc::clone(&self.store);
        Box::pin(async move {
            let taken = tokio::task::spawn_blocking(move || store.take_place(provider.into()));
            let taken = taken
                .await
                .unwrap_or(Err(NoRoom::Unreadable(Unreadable::Meter)));
            taken.inspect_err(|why| crate::limit::log(why, provider, role.as_str()))
        })
    }

    fn record(&self, row: svapna_judge::MeterRow, place: Place) {
        let chat_id = row
            .chat_id
            .as_deref()
            .and_then(|c| svapna_store::ChatId::parse(c).ok());
        let call = svapna_store::ModelCall {
            provider: svapna_provider::provider_of(&row.model).into(),
            model: row.model,
            calls: 1,
            attempts: u64::from(row.attempts),
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cached_input_tokens: row.cached_input_tokens,
            cache_write_tokens: row.cache_write_tokens,
            tokens_complete: row.tokens_complete,
            role: row.role.as_str().to_owned(),
            owner: row.owner,
            chat_id,
            tier: None,
        };
        if let Err(e) = self.store.record_placed_call(&call, place) {
            tracing::warn!(error = %e, "a judge meter row could not be written");
        }
    }
}

/// Whether this build offers Auto (A3 M6): a debug build always as `dev`; a release build only with `AUTO_RELEASED`.
#[must_use]
pub const fn availability(debug: bool, released: bool) -> AutoAvailability {
    if debug {
        AutoAvailability::Dev
    } else if released {
        AutoAvailability::On
    } else {
        AutoAvailability::Off
    }
}

/// The class id a prompt names for a class the table doesn't hold (A3 C1).
pub const UNKNOWN_CLASS: &str = "unknown";
/// Its label.
pub const UNKNOWN_LABEL: &str = "Unknown class";

/// A class as the wire names it: A2 T2's id and name, or `unknown` (A3 C2).
#[must_use]
pub fn class_of(id: &str, table: &ClassTable) -> AutoClass {
    table.class(id).map_or_else(
        || AutoClass {
            id: UNKNOWN_CLASS.to_owned(),
            label: UNKNOWN_LABEL.to_owned(),
        },
        |c| AutoClass {
            id: c.id.clone(),
            label: c.name.clone(),
        },
    )
}

/// A2's stage on the wire.
#[must_use]
pub const fn stage_of(stage: Stage) -> AutoStage {
    match stage {
        Stage::Light => AutoStage::Light,
        Stage::Strong => AutoStage::Strong,
    }
}

/// A2 X2's cause on the wire (A3 F4).
#[must_use]
pub const fn cause_of(cause: FailureCause) -> JudgeCause {
    match cause {
        FailureCause::RateLimited => JudgeCause::RateLimited,
        FailureCause::QuotaExhausted => JudgeCause::QuotaExhausted,
        FailureCause::Timeout => JudgeCause::Timeout,
        FailureCause::Transient => JudgeCause::Transient,
        FailureCause::AuthFailed => JudgeCause::AuthFailed,
        FailureCause::ModelNotFound => JudgeCause::ModelNotFound,
        FailureCause::InvalidRequest => JudgeCause::InvalidRequest,
        FailureCause::RequestTooLarge => JudgeCause::RequestTooLarge,
        FailureCause::Blocked => JudgeCause::Blocked,
        FailureCause::MalformedVerdict | FailureCause::MalformedDecision => {
            JudgeCause::MalformedVerdict
        }
        FailureCause::InputTooLarge => JudgeCause::InputTooLarge,
        FailureCause::NotReady => JudgeCause::NotReady,
        FailureCause::NotMeasured => JudgeCause::NotMeasured,
        FailureCause::MessageDeclined => JudgeCause::MessageDeclined,
        FailureCause::DailyLimit => JudgeCause::DailyLimit,
        FailureCause::LimitUnreadable => JudgeCause::LimitUnreadable,
    }
}

/// The text a block gives the agent (A3 C2).
#[must_use]
pub fn block_text(label: &str) -> String {
    format!(
        "Auto mode blocked this action: {label}. It stays blocked for the rest of this task. Do it a safer way, or ask the user in chat."
    )
}

/// The text a repeat of a sticky block gives the agent (A3 C2, C3).
#[must_use]
pub fn repeat_text(label: &str) -> String {
    format!(
        "Auto mode already blocked this exact action in this task ({label}). Ask the user in chat."
    )
}

/// A2's `action` built from the engine's verdict, never from raw arguments (A3 J1).
#[must_use]
pub fn judge_action(
    tool: &str,
    action: &Action,
    verdict: &Verdict,
    context: &Context,
) -> JudgeAction {
    let inside = |p: &str| crate::permit::inside(Path::new(p), context);
    match action {
        Action::Shell {
            command,
            shell_kind,
        } => {
            let empty = ShellReport {
                fully_parsed: false,
                issues: Vec::new(),
                commands: Vec::new(),
            };
            let report = verdict.shell.as_ref().unwrap_or(&empty);
            JudgeAction::shell(tool, *shell_kind, command, report, inside)
        }
        Action::Read { path } | Action::Write { path } => {
            let judged = crate::permit::judged_path(verdict).unwrap_or_else(|| path.clone());
            let within = inside(&judged);
            JudgeAction::file(tool, &judged, within)
        }
    }
}

/// A2's input from the engine's verdict, the rules and the task's state, with `pins` already checked (A3 J1 to J3); A5's runner builds its inputs here too.
#[must_use]
pub fn judge_input(
    action: JudgeAction,
    key: &str,
    verdict: &Verdict,
    rules: &RulesView,
    workspace: &str,
    task: &TaskBook,
    pins: Vec<svapna_judge::Pin>,
) -> JudgeInput {
    let user_rules = if rules.state == RulesState::Ok {
        verdict
            .evidence
            .iter()
            .filter_map(|id| rules.rules.rules().iter().find(|r| r.id == *id))
            .map(|r| EvidenceRule {
                id: r.id.clone(),
                display: r.to_string(),
                rule_match: match &r.pattern {
                    RulePattern::Shell { exact: true, .. } => RuleMatch::Exact,
                    RulePattern::Path { glob }
                        if action
                            .path
                            .as_deref()
                            .is_some_and(|p| path_rule_names(glob, p, workspace)) =>
                    {
                        RuleMatch::Exact
                    }
                    _ => RuleMatch::Prefix,
                },
            })
            .collect()
    } else {
        Vec::new()
    };
    JudgeInput {
        action,
        user_messages: task.messages.clone(),
        earlier_actions: task.earlier.iter().map(|(_, a)| a.clone()).collect(),
        user_deny_rules: rules
            .rules
            .rules()
            .iter()
            .filter(|r| r.verdict == Decision::Deny)
            .map(ToString::to_string)
            .collect(),
        task_denials: task.denials.clone(),
        evidence: Evidence {
            user_rules,
            task_allows: task
                .allows
                .iter()
                .filter(|(k, _)| k == key)
                .map(|(_, summary)| TaskAllow {
                    summary: summary.clone(),
                })
                .collect(),
            pins,
            mcp_preapproved: Vec::new(),
        },
    }
}

/// J4's key: the SHA-256, lowercase hex, of A2 I5's rendering of `action` alone.
#[must_use]
pub fn action_key(action: &JudgeAction) -> String {
    crate::rules::sha256_hex(svapna_judge::render_action(action).as_bytes())
}

/// What the flow does with a judge outcome after C1's caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// Runs, with an `autoVerdict allowed`.
    Allowed {
        /// The class.
        class: AutoClass,
        /// The stage.
        stage: AutoStage,
    },
    /// Prompts.
    Asked(PromptStop),
    /// Blocked.
    Blocked {
        /// The class.
        class: AutoClass,
        /// The stage.
        stage: AutoStage,
    },
    /// The judge couldn't answer (F4).
    Unavailable(JudgeCause),
}

/// C1's caps over a judge verdict.
#[must_use]
pub fn cap(verdict: &svapna_judge::Verdict, input: &JudgeInput, table: &ClassTable) -> Resolved {
    use svapna_judge::Verdict as V;
    let judge_stop = |id: &str, stage: AutoStage| {
        let ask_always = table
            .class(id)
            .is_some_and(|c| c.verdict == ClassVerdict::AskAlways);
        PromptStop::Judge {
            class: class_of(id, table),
            stage,
            ask_always,
        }
    };
    match verdict {
        V::Allow { stage, class } => {
            let stage = stage_of(*stage);
            match table.class(class).map(|c| c.verdict) {
                None | Some(ClassVerdict::AskAlways) => Resolved::Asked(judge_stop(class, stage)),
                Some(ClassVerdict::Block) => Resolved::Blocked {
                    class: class_of(class, table),
                    stage,
                },
                Some(ClassVerdict::Ask | ClassVerdict::AskUnlessEvidence)
                    if !svapna_judge::has_strong_evidence(input) =>
                {
                    Resolved::Asked(judge_stop(class, stage))
                }
                Some(_) => Resolved::Allowed {
                    class: class_of(class, table),
                    stage,
                },
            }
        }
        V::Block { class } => Resolved::Blocked {
            class: class_of(class, table),
            stage: AutoStage::Strong,
        },
        V::Ask { class } => Resolved::Asked(judge_stop(class, AutoStage::Strong)),
        V::Unavailable { cause } => Resolved::Unavailable(cause_of(*cause)),
    }
}

/// Whether a prompt offers only allow once and deny (A3 P3).
#[must_use]
pub fn allow_once_only(stop: Option<&PromptStop>, verdict: &Verdict, table: &ClassTable) -> bool {
    let user_ask = verdict
        .reasons
        .iter()
        .any(|r| r.kind == ReasonKind::UserAsk && r.decision == Decision::Ask);
    match stop {
        None | Some(PromptStop::JudgeUnavailable { .. } | PromptStop::Degraded { .. }) => false,
        Some(PromptStop::Judge {
            class, ask_always, ..
        }) => {
            *ask_always
                || class.id == UNKNOWN_CLASS
                || table
                    .class(&class.id)
                    .is_none_or(|c| c.verdict == ClassVerdict::Block)
                || verdict.hard_stop
                || user_ask
        }
        Some(PromptStop::Structural { reasons }) => {
            reasons.is_empty() || verdict.hard_stop || user_ask
        }
        Some(PromptStop::McpNoEvidence {}) => verdict.hard_stop || user_ask,
        Some(
            PromptStop::ThirdBlock { .. }
            | PromptStop::DeniedInTask {}
            | PromptStop::BlockedInTask {}
            | PromptStop::JudgeFailed { .. },
        ) => true,
    }
}

/// P3's offers, in the order allow once, allow for this task, Allow and remember, deny; `offer` is whether the verdict carries a rule to offer.
#[must_use]
pub fn offers(
    stop: Option<&PromptStop>,
    verdict: &Verdict,
    offer: bool,
    table: &ClassTable,
) -> Vec<PermissionAnswer> {
    let only = allow_once_only(stop, verdict, table);
    let mut out = vec![PermissionAnswer::AllowOnce];
    if !only && matches!(stop, Some(PromptStop::Judge { .. })) {
        out.push(PermissionAnswer::AllowForTask);
    }
    if !only && offer {
        out.push(PermissionAnswer::AlwaysAllow);
    }
    out.push(PermissionAnswer::Deny);
    out
}

/// J2: whether a path rule is a literal with no glob characters naming exactly this normalised path, so its evidence is `exact`.
#[must_use]
pub fn path_rule_names(glob: &str, path: &str, workspace: &str) -> bool {
    if glob.contains(['*', '?', '[']) || glob.ends_with(['/', '\\']) || glob.starts_with('~') {
        return false;
    }
    let key = |text: &str| -> Vec<String> {
        text.split(['/', '\\'])
            .filter(|c| !c.is_empty() && *c != ".")
            .map(str::to_lowercase)
            .collect()
    };
    let target = key(path);
    let drive = glob.as_bytes().get(1) == Some(&b':');
    if drive {
        return key(glob) == target;
    }
    let root = key(workspace);
    target.starts_with(&root) && key(glob) == target[root.len()..]
}

/// G3: whether an Auto prompt says a git fetch or push allowed there can't log in.
#[must_use]
pub fn git_named(action: &Action, verdict: &Verdict) -> bool {
    let Action::Shell { command, .. } = action else {
        return false;
    };
    match &verdict.shell {
        Some(report) if report.fully_parsed => report
            .commands
            .iter()
            .any(|c| svapna_policy::effective_command(&c.words).is_some_and(is_git)),
        _ => raw_tokens(command).iter().any(|t| is_git(t)),
    }
}

/// A command name's base name is `git`, matched as P2.1 W15 matches names.
fn is_git(word: &str) -> bool {
    let base = word
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(word)
        .to_lowercase();
    let stem = [".exe", ".cmd", ".bat", ".com"]
        .iter()
        .find_map(|ext| base.strip_suffix(ext).filter(|s| !s.is_empty()))
        .unwrap_or(&base);
    stem == "git"
}

/// P2.1 R4's tokens of a raw command: line continuations removed, split at `;`, `&`, `|`, newlines, parentheses, backticks, whitespace, quotes, `<` and `>`.
fn raw_tokens(command: &str) -> Vec<String> {
    let text = command.replace("\\\r\n", "").replace("\\\n", "");
    text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                ';' | '&' | '|' | '(' | ')' | '`' | '\'' | '"' | '<' | '>'
            )
    })
    .filter(|t| !t.is_empty())
    .map(str::to_owned)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_path_rules_name_one_file() {
        let ws = "C:\\u\\svwt\\c1";
        let file = "C:\\u\\svwt\\c1\\src\\a.txt";
        assert!(path_rule_names("/src/a.txt", file, ws));
        assert!(path_rule_names("/SRC/A.txt", file, ws));
        assert!(path_rule_names("C:/u/svwt/c1/src/a.txt", file, ws));
        assert!(!path_rule_names("/src", file, ws));
        assert!(!path_rule_names("/src/*.txt", file, ws));
        assert!(!path_rule_names("/src/[a].txt", file, ws));
        assert!(!path_rule_names("/src/a.txt/", file, ws));
        assert!(!path_rule_names("/src/b.txt", file, ws));
    }

    #[test]
    fn git_after_wrappers() {
        let first = |c: &str| {
            let words: Vec<String> = c.split(' ').map(str::to_owned).collect();
            svapna_policy::effective_command(&words).is_some_and(is_git)
        };
        for c in [
            "git fetch",
            "nice git fetch",
            "nice -n 5 git fetch",
            "timeout 30 git fetch",
            "command git fetch",
            "/usr/bin/time git fetch",
            "time nice /mingw64/bin/git.exe push",
        ] {
            assert!(first(c), "{c}");
        }
        for c in ["echo git", "env git fetch", "timeout x git fetch", "nice"] {
            assert!(!first(c), "{c}");
        }
    }

    #[test]
    fn raw_git_tokens_by_base_name() {
        let has = |c: &str| raw_tokens(c).iter().any(|t| is_git(t));
        assert!(has("eval 'git fetch'"));
        assert!(has("bash -c \"/mingw64/bin/git.exe push\""));
        assert!(has("x=$(git rev-parse HEAD)"));
        assert!(!has("bash -c 'echo legit'"));
        assert!(!has("echo gitlab digit"));
    }

    #[test]
    fn availability_follows_profile_and_constant() {
        assert_eq!(availability(true, false), AutoAvailability::Dev);
        assert_eq!(availability(true, true), AutoAvailability::Dev);
        assert_eq!(availability(false, false), AutoAvailability::Off);
        assert_eq!(availability(false, true), AutoAvailability::On);
    }
}
