//! The permission engine (E1 to E6, L1 to L3, S2, and A1's Auto order): a pure function of its inputs.

use std::collections::HashSet;
use std::hash::Hash;

use crate::context::{Context, KnownRun, Resolver};
use crate::glob::Bases;
use crate::judge::{FileClass, Judge, reason};
use crate::model::{
    Action, CommandReport, Decision, Mode, ParseCause, ParseIssue, Reason, ReasonKind, RuleDraft,
    RulePattern, ShellKind, ShellReport, ToolClass, Verdict,
};
use crate::path::{self, Flavor, NormPath, PathEnv, Resolved};
use crate::rules::{RuleSet, builtin};
use crate::shell::analyze::{
    CommandFacts, Origin, PathUse, UseKind, Walker, Wrapping, command_key, find_run_files,
    is_unconditional_p4, looks_like_path,
};
use crate::shell::tree::{Command, Script, Timed};
use crate::shell::word::WordEnv;
use crate::shell::{self, issue};

/// Engine options (I5): the scripts-rule switch per mode (S2). Only tests build values other than the shipped one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineOptions {
    /// Whether the scripts rule applies in Ask mode.
    pub scripts_rule_in_ask: bool,
    /// Whether the scripts rule applies in Accept edits mode.
    pub scripts_rule_in_accept_edits: bool,
}

impl EngineOptions {
    pub(crate) fn scripts_rule(self, mode: Mode) -> bool {
        match mode {
            Mode::Ask => self.scripts_rule_in_ask,
            Mode::AcceptEdits => self.scripts_rule_in_accept_edits,
            Mode::Auto => false,
        }
    }
}

/// Everything one verdict depends on (I1).
#[derive(Clone, Copy)]
pub struct Input<'a> {
    /// The action to judge.
    pub action: &'a Action,
    /// The chat's mode.
    pub mode: Mode,
    /// The project's user rules; built-in rules are always applied.
    pub rules: &'a RuleSet,
    /// The folders, mounts and environment.
    pub context: &'a Context,
    /// The caller's file-system facts.
    pub resolver: &'a dyn Resolver,
    /// The pin predicate (A1 S1), when the caller has one.
    pub known_run: Option<&'a dyn KnownRun>,
}

/// The permission engine. Hardening, not a security boundary.
#[derive(Debug, Clone, Default)]
pub struct Engine {
    options: EngineOptions,
}

/// The context's folders, parsed once.
pub(crate) struct Ctx {
    pub(crate) workspace: NormPath,
    pub(crate) start: NormPath,
    pub(crate) home: NormPath,
    pub(crate) token: NormPath,
    pub(crate) profile: NormPath,
    pub(crate) home_name: String,
    pub(crate) start_near_home: bool,
    pub(crate) env: PathEnv,
    pub(crate) words: WordEnv,
}

impl Ctx {
    pub(crate) fn bases(&self) -> Bases<'_> {
        Bases {
            workspace: &self.workspace,
            profile: &self.profile,
        }
    }

    pub(crate) fn inside_workspace(&self, p: &NormPath) -> bool {
        p.starts_with(&self.workspace)
    }

    pub(crate) fn in_home(&self, p: &NormPath) -> bool {
        p.starts_with(&self.home)
    }

    pub(crate) fn in_or_above_home(&self, p: &NormPath) -> bool {
        p.starts_with(&self.home) || self.home.starts_with(p)
    }

    pub(crate) fn is_token(&self, p: &NormPath) -> bool {
        p.keys() == self.token.keys()
    }
}

/// Parses an environment value that may be a Windows or a Git Bash path.
fn parse_env_path(value: &str, partial: &PathEnv) -> Option<NormPath> {
    path::parse_absolute(value).or_else(|| {
        if !value.starts_with('/') {
            return None;
        }
        path::lexical(value, Flavor::Bash, &NormPath::drive('C'), partial)
            .and_then(|l| l.lexical_path())
            .ok()
    })
}

/// Parses the context (I1); a folder that isn't an absolute Windows path is named in the error.
fn prepare(c: &Context) -> Result<Ctx, String> {
    let need = |text: &str| path::parse_absolute(text).ok_or_else(|| text.to_owned());
    let workspace = need(&c.workspace)?;
    let start = match &c.start_folder {
        Some(s) => need(s)?,
        None => workspace.clone(),
    };
    let home = need(&c.svapna_home)?;
    let profile = need(&c.user_profile)?;
    let mut token = home.clone();
    token.push("daemon");
    token.push("token");
    let partial = PathEnv {
        home: None,
        user_profile_var: None,
        git_root: path::parse_absolute(&c.mounts.git_root),
        drives_at_root: c.mounts.drives_at_root,
        unknown: c
            .mounts
            .unknown
            .iter()
            .map(|m| path::mount_keys(m))
            .collect(),
    };
    let parse_var = |v: &Option<String>| v.as_deref().and_then(|v| parse_env_path(v, &partial));
    let env = PathEnv {
        home: parse_var(&c.env.home),
        user_profile_var: parse_var(&c.env.user_profile),
        ..partial.clone()
    };
    let words = WordEnv {
        home: c.env.home.clone(),
        user_profile: c.env.user_profile.clone(),
        tilde: Some(c.env.home.clone().unwrap_or_else(|| c.user_profile.clone())),
    };
    Ok(Ctx {
        home_name: home.name_key().to_owned(),
        start_near_home: start.starts_with(&home) || home.starts_with(&start),
        workspace,
        start,
        home,
        token,
        profile,
        env,
        words,
    })
}

/// The strictest decision among the reasons; no reason at all asks.
fn strictest(reasons: &[Reason]) -> Decision {
    reasons
        .iter()
        .map(|r| r.decision)
        .max()
        .unwrap_or(Decision::Ask)
}

/// The items without repeats, in first-seen order.
fn dedup<T: Clone + Eq + Hash>(items: Vec<T>) -> Vec<T> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|r| seen.insert(r.clone()))
        .collect()
}

/// A glob character escaped as a one-character bracket, which counts as literal (W5).
fn escape_glob(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '[' => out.push_str("[[]"),
            '*' => out.push_str("[*]"),
            '?' => out.push_str("[?]"),
            other => out.push(other),
        }
    }
    out
}

/// A verdict that refuses outright.
fn refused(path: String) -> Verdict {
    Verdict {
        decision: Decision::Deny,
        reasons: vec![reason(
            Decision::Deny,
            ReasonKind::RefusedPath,
            Some(builtin::REFUSED_PATH),
            Some(path),
        )],
        shell: None,
        offer: None,
        hard_stop: false,
        evidence: Vec::new(),
    }
}

/// Whether a reason is one of A1 O3's hard stops (H1).
fn is_hard_stop_reason(r: &Reason) -> bool {
    let rule = r.rule_id.as_deref();
    match r.kind {
        ReasonKind::AlwaysAsk => rule == Some(builtin::SVAPNA_HOME_ASK),
        ReasonKind::OutsideWorkspace => {
            rule == Some(builtin::WRITE_OUTSIDE) || rule == Some(builtin::OUTSIDE_PATH_ASK)
        }
        ReasonKind::GitFolder => rule == Some(builtin::GIT_PATH_ASK),
        ReasonKind::HardLink => rule == Some(builtin::HARD_LINK) && r.decision == Decision::Ask,
        ReasonKind::NotFullyParsed | ReasonKind::Powershell | ReasonKind::UnpinnedRun => true,
        _ => false,
    }
}

/// A1 H1 and M4: an ask with an O3 reason, or with no reason at all, is a hard stop.
fn hard_stop(decision: Decision, reasons: &[Reason]) -> bool {
    decision == Decision::Ask && (reasons.is_empty() || reasons.iter().any(is_hard_stop_reason))
}

/// A1 L1: in Auto an offer may go only on a judge or an ask that isn't a hard stop.
fn auto_may_offer(decision: Decision, hard: bool) -> bool {
    decision == Decision::Judge || (decision == Decision::Ask && !hard)
}

/// The same input in Ask mode, for A1 L1's "would Ask offer one".
fn in_ask_mode<'a>(input: &Input<'a>) -> Input<'a> {
    Input {
        mode: Mode::Ask,
        ..*input
    }
}

impl Engine {
    /// The shipped engine: the scripts rule is off in Ask and Accept edits (S2).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine with other options; only tests use this (I5).
    #[must_use]
    pub fn with_options(options: EngineOptions) -> Self {
        Self { options }
    }

    /// The engine's options.
    #[must_use]
    pub fn options(&self) -> EngineOptions {
        self.options
    }

    /// Judges one action (E1 to E6); the same inputs always give the same verdict (V3).
    #[must_use]
    pub fn evaluate(&self, input: &Input<'_>) -> Verdict {
        let ctx = match prepare(input.context) {
            Ok(ctx) => ctx,
            Err(bad) => return refused(bad),
        };
        let judge = Judge::new(input, &ctx, self.options);
        let mut verdict = match input.action {
            Action::Read { path } => evaluate_file(&judge, FileClass::Read, path),
            Action::Write { path } => evaluate_file(&judge, FileClass::Write, path),
            Action::Shell {
                command,
                shell_kind: ShellKind::Bash,
            } => evaluate_bash(&judge, command),
            Action::Shell {
                command,
                shell_kind: ShellKind::Powershell,
            } => evaluate_powershell(&judge, command),
        };
        if judge.auto() {
            verdict.evidence = judge.evidence();
        }
        verdict
    }
}

/// L3: the anchored single-file rule for a file action.
fn file_draft(ctx: &Ctx, class: FileClass, r: &Resolved) -> RuleDraft {
    let glob = match r.final_path.rel_forward(&ctx.workspace) {
        Some(rel) => format!("/{}", escape_glob(&rel)),
        None => escape_glob(&r.final_path.forward()),
    };
    RuleDraft {
        class: class.tool(),
        pattern: RulePattern::Path { glob },
    }
}

/// F1, F2: a file action, its path normalised from the start folder (W19).
fn evaluate_file(judge: &Judge<'_>, class: FileClass, text: &str) -> Verdict {
    let ctx = judge.ctx;
    let resolved = path::lexical(text, Flavor::Windows, &ctx.start, &ctx.env)
        .and_then(|l| path::resolve(&l, judge.input.resolver));
    let Ok(r) = resolved else {
        return refused(text.to_owned());
    };
    let (reasons, defaults) = judge.file_reasons(class, &r);
    let decision = strictest(&reasons);
    if !judge.auto() {
        let offer = (decision == Decision::Ask && defaults).then(|| file_draft(ctx, class, &r));
        return Verdict {
            decision,
            reasons,
            shell: None,
            offer,
            hard_stop: false,
            evidence: Vec::new(),
        };
    }
    let hard = hard_stop(decision, &reasons);
    let offer = auto_may_offer(decision, hard)
        .then(|| {
            let ask_input = in_ask_mode(judge.input);
            let ask = Judge::new(&ask_input, ctx, judge.options);
            let (ask_reasons, ask_defaults) = ask.file_reasons(class, &r);
            (strictest(&ask_reasons) == Decision::Ask && ask_defaults)
                .then(|| file_draft(ctx, class, &r))
        })
        .flatten();
    Verdict {
        decision,
        reasons,
        shell: None,
        offer,
        hard_stop: hard,
        evidence: Vec::new(),
    }
}

/// E5: PowerShell is never fully parsed; only the raw-text checks run.
fn evaluate_powershell(judge: &Judge<'_>, text: &str) -> Verdict {
    let mut reasons = judge.raw_reasons(text, Flavor::Windows);
    reasons.push(reason(Decision::Ask, ReasonKind::Powershell, None, None));
    reasons.push(reason(
        Decision::Ask,
        ReasonKind::NotFullyParsed,
        None,
        None,
    ));
    let reasons = dedup(reasons);
    let decision = strictest(&reasons);
    Verdict {
        hard_stop: judge.auto() && hard_stop(decision, &reasons),
        decision,
        reasons,
        shell: Some(ShellReport {
            fully_parsed: false,
            issues: vec![issue(ParseCause::Powershell)],
            commands: Vec::new(),
        }),
        offer: None,
        evidence: Vec::new(),
    }
}

/// E4: each simple command judged, then the raw-text checks, the strictest winning.
fn evaluate_bash(judge: &Judge<'_>, text: &str) -> Verdict {
    let ctx = judge.ctx;
    let auto = judge.auto();
    let parsed = shell::parse(text);
    let mut issues: Vec<ParseIssue> = parsed.issues;
    let mut walker = Walker::new(&ctx.env, &ctx.words, judge.input.resolver, auto);
    if let Some(script) = &parsed.script {
        walker.walk(script, &ctx.start);
    }
    issues.append(&mut walker.issues);
    let mut shared = Vec::new();
    for s in &walker.header_secrets {
        shared.push(reason(
            Decision::Deny,
            ReasonKind::SecretFile,
            Some(builtin::SECRET_FILES),
            Some(s.clone()),
        ));
    }
    shared.extend(judge.raw_reasons(text, Flavor::Bash));
    if !walker.unresolved_runs.is_empty() {
        let denied = o1_denies(judge, &walker.commands, &shared);
        issues.extend(
            walker
                .unresolved_runs
                .drain(..)
                .filter_map(|(s2c, p21)| if denied { p21 } else { Some(s2c) }),
        );
    }
    let issues = dedup(issues);
    let nfp = !issues.is_empty();
    if auto && !nfp {
        find_run_files(&mut walker.commands, &ctx.workspace);
    }
    let reasons_of = |j: &Judge<'_>| {
        let mut reasons = Vec::new();
        for facts in &walker.commands {
            reasons.extend(j.command_reasons(facts, nfp));
        }
        reasons.extend(shared.iter().cloned());
        if nfp {
            reasons.push(reason(
                Decision::Ask,
                ReasonKind::NotFullyParsed,
                None,
                None,
            ));
        }
        dedup(reasons)
    };
    let reasons = reasons_of(judge);
    let decision = strictest(&reasons);
    let hard = auto && hard_stop(decision, &reasons);
    let offer = match &parsed.script {
        Some(script) if !auto && decision == Decision::Ask && !nfp => {
            shell_offer(script, &walker.commands, &reasons)
        }
        Some(script) if auto && !nfp && auto_may_offer(decision, hard) => {
            let ask_input = in_ask_mode(judge.input);
            let ask_reasons = reasons_of(&Judge::new(&ask_input, ctx, judge.options));
            if strictest(&ask_reasons) == Decision::Ask {
                shell_offer(script, &walker.commands, &ask_reasons)
                    .map(|_| exact_draft(&walker.commands[0]))
            } else {
                None
            }
        }
        _ => None,
    };
    Verdict {
        decision,
        reasons,
        shell: Some(ShellReport {
            fully_parsed: !nfp,
            issues,
            commands: walker.commands.iter().map(|f| report(f, auto)).collect(),
        }),
        offer,
        hard_stop: hard,
        evidence: Vec::new(),
    }
}

/// Whether O1 denies the action, judged as not fully parsed so that no run file is looked at (A1 S2c).
fn o1_denies(judge: &Judge<'_>, commands: &[CommandFacts], shared: &[Reason]) -> bool {
    let denies = |r: &Reason| r.decision == Decision::Deny;
    shared.iter().any(denies)
        || commands
            .iter()
            .any(|f| judge.command_reasons(f, true).iter().any(denies))
}

/// A1 L2: in Auto a shell draft is the exact command, every word after quote removal.
fn exact_draft(facts: &CommandFacts) -> RuleDraft {
    RuleDraft {
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command: facts.words[0].text.clone(),
            args: facts.words[1..].iter().map(|w| w.text.clone()).collect(),
            exact: true,
        },
    }
}

/// A path use as the report shows it.
fn shown_path(p: &PathUse) -> String {
    p.outcome
        .as_ref()
        .map_or_else(|_| p.text.clone(), |r| r.final_path.display())
}

/// A command as the verdict shows it; in Auto `<` targets go to `read_targets` (A1 V2).
fn report(facts: &CommandFacts, auto: bool) -> CommandReport {
    let paths = |keep: &dyn Fn(UseKind) -> bool| {
        facts
            .paths
            .iter()
            .filter(|p| keep(p.kind))
            .map(shown_path)
            .collect()
    };
    let runs_file = if auto {
        facts.script_run.as_ref().or(facts.runs_file.as_ref())
    } else {
        facts.runs_file.as_ref()
    };
    CommandReport {
        words: facts.words.iter().map(|w| w.shown().to_owned()).collect(),
        path_arguments: paths(&|k| k == UseKind::Argument || (!auto && k == UseKind::ReadTarget)),
        write_targets: paths(&|k| k == UseKind::WriteTarget),
        runs_file: runs_file.map(NormPath::display),
        read_targets: if auto {
            paths(&|k| k == UseKind::ReadTarget)
        } else {
            Vec::new()
        },
        run_files: facts.run_files.iter().map(|f| f.path.display()).collect(),
    }
}

/// Commands that run other packages or code, never offered Always allow (L2).
const NEVER_OFFERED: [&str; 7] = ["npx", "pnpx", "bunx", "uvx", "pipx", "dotnet", "java"];
/// Runner subcommands whose next word is part of the offered rule (L2).
const RUNNER_SUBCOMMANDS: [&str; 5] = ["run", "run-script", "exec", "x", "dlx"];

/// Whether the word at `index` is a path for L2 (W3): it looks like one, or it exists from the start folder.
fn is_path_word(facts: &CommandFacts, index: usize) -> bool {
    looks_like_path(&facts.words[index].text)
        || facts
            .paths
            .iter()
            .any(|p| p.word_index == Some(index) && p.outcome.as_ref().is_ok_and(|r| r.exists))
}

/// Whether the action is exactly one plain simple command whose only asks are step 6's (L1, L2, W18).
fn offerable_shape(script: &Script, commands: &[CommandFacts], reasons: &[Reason]) -> bool {
    let only_defaults = reasons.iter().all(|r| match r.decision {
        Decision::Allow => true,
        Decision::Ask => {
            r.kind == ReasonKind::DefaultAsk && r.rule_id.as_deref() == Some(builtin::SHELL_DEFAULT)
        }
        Decision::Judge | Decision::Deny => false,
    });
    let [item] = script.items.as_slice() else {
        return false;
    };
    let [facts] = commands else {
        return false;
    };
    let pipeline = &item.list.first;
    let plain = !item.background
        && item.list.rest.is_empty()
        && !pipeline.bang
        && pipeline.timed == Timed::No;
    let simple = match pipeline.commands.as_slice() {
        [Command::Simple(s)] => {
            s.assignments.is_empty() && s.redirects.is_empty() && s.substitutions.is_empty()
        }
        _ => false,
    };
    only_defaults
        && plain
        && simple
        && facts.wrapping == Wrapping::None
        && facts.origin == Origin::Simple
        && facts.effective == Some(0)
        && facts.words.iter().all(|w| w.known)
}

/// The Always allow offer for a shell action (L1, L2, W3, W10, W18).
fn shell_offer(
    script: &Script,
    commands: &[CommandFacts],
    reasons: &[Reason],
) -> Option<RuleDraft> {
    if !offerable_shape(script, commands, reasons) {
        return None;
    }
    let facts = &commands[0];
    let name = facts.words[0].text.clone();
    let key = command_key(&name);
    if name.contains(path::is_sep)
        || is_unconditional_p4(&key)
        || NEVER_OFFERED.contains(&key.as_str())
    {
        return None;
    }
    let texts: Vec<String> = facts.words[1..].iter().map(|w| w.text.clone()).collect();
    let shell = |args: Vec<String>, exact: bool| RuleDraft {
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command: name.clone(),
            args,
            exact,
        },
    };
    let Some(first) = texts.first() else {
        return Some(shell(Vec::new(), true));
    };
    if first.starts_with('-') {
        return None;
    }
    if is_path_word(facts, 1) {
        return Some(shell(texts, true));
    }
    if RUNNER_SUBCOMMANDS.contains(&first.as_str()) {
        return Some(match texts.get(1) {
            None => shell(vec![first.clone()], true),
            Some(second) if second.starts_with('-') || looks_like_path(second) => {
                shell(texts, true)
            }
            Some(second) => shell(vec![first.clone(), second.clone()], false),
        });
    }
    Some(shell(vec![first.clone()], false))
}
