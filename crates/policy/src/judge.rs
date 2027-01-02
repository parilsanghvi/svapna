//! E1 for each unit of an action: a file path, a shell path, a simple command, the raw text.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::engine::{Ctx, EngineOptions, Input};
use crate::glob::{Bases, Glob};
use crate::model::{Decision, Mode, PathProblem, Reason, ReasonKind, ToolClass};
use crate::path::{self, Flavor, NormPath, Resolved};
use crate::raw;
use crate::rules::{Compiled, builtin};
use crate::secret;
use crate::shell::analyze::{
    CommandFacts, Origin, PathUse, RunState, UseKind, Wrapping, bare_key, command_key,
};
use crate::shell::word::Word;

/// One reason.
pub(crate) fn reason(
    decision: Decision,
    kind: ReasonKind,
    rule: Option<&str>,
    path: Option<String>,
) -> Reason {
    Reason {
        kind,
        decision,
        rule_id: rule.map(str::to_owned),
        path,
    }
}

/// Whether any component below the drive is `.git` (any case, trailing dots stripped).
fn has_git_component(p: &NormPath) -> bool {
    p.keys().iter().skip(1).any(|k| k == ".git")
}

/// R4's loose name match: the word or its base name; for a path pattern, base names too.
fn name_matches_loosely(pattern: &str, word: &str) -> bool {
    let p = bare_key(pattern);
    bare_key(word) == p
        || command_key(word) == p
        || (pattern.contains(path::is_sep) && command_key(pattern) == command_key(word))
}

/// Whether lower-cased `args` appear among lower-cased `words` in order (R4), in one pass.
fn appears_in_order(args: &[String], words: &[String]) -> bool {
    let mut want = args.iter().peekable();
    for w in words {
        let Some(next) = want.peek() else {
            break;
        };
        if w == *next {
            want.next();
        }
    }
    want.peek().is_none()
}

/// A rule's argument words, lower-cased once.
fn lower_all(args: &[String]) -> Vec<String> {
    args.iter().map(|a| a.to_lowercase()).collect()
}

/// A raw segment ready for R4's loose match in linear time: its tokens lower-cased, and where each name first appears.
struct Segment {
    lower: Vec<String>,
    first: HashMap<String, usize>,
}

impl Segment {
    fn new(tokens: &[&str]) -> Self {
        let mut first = HashMap::new();
        for (i, tok) in tokens.iter().enumerate() {
            first.entry(bare_key(tok)).or_insert(i);
            first.entry(command_key(tok)).or_insert(i);
        }
        Self {
            lower: tokens.iter().map(|t| t.to_lowercase()).collect(),
            first,
        }
    }

    /// The earliest name match leaves the most words after it, so only it needs checking.
    fn matches(&self, command: &str, args: &[String]) -> bool {
        let mut start = self.first.get(&bare_key(command)).copied();
        if command.contains(path::is_sep)
            && let Some(i) = self.first.get(&command_key(command))
        {
            start = Some(start.map_or(*i, |s| s.min(*i)));
        }
        start.is_some_and(|i| appears_in_order(args, &self.lower[i + 1..]))
    }
}

/// File action classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileClass {
    Read,
    Write,
}

impl FileClass {
    pub(crate) fn tool(self) -> ToolClass {
        match self {
            Self::Read => ToolClass::Read,
            Self::Write => ToolClass::Write,
        }
    }
}

static BOTH: [ToolClass; 2] = [ToolClass::Read, ToolClass::Write];
static READ: [ToolClass; 1] = [ToolClass::Read];
static WRITE: [ToolClass; 1] = [ToolClass::Write];

/// One class as a slice for rule lookups.
fn only(class: &ToolClass) -> &'static [ToolClass] {
    if *class == ToolClass::Read {
        &READ
    } else {
        &WRITE
    }
}

/// A path's two forms (W20) and how it is shown.
struct Seen<'r> {
    paths: [&'r NormPath; 2],
    shown: Option<String>,
    hint: Option<bool>,
}

impl<'r> Seen<'r> {
    fn new(r: &'r Resolved) -> Self {
        Self {
            paths: [&r.given, &r.final_path],
            shown: Some(r.final_path.display()),
            hint: r.exists.then_some(r.is_folder),
        }
    }

    fn any(&self, f: impl Fn(&NormPath) -> bool) -> bool {
        self.paths.iter().any(|p| f(p))
    }
}

/// Judges the units of one action.
pub(crate) struct Judge<'a> {
    pub(crate) input: &'a Input<'a>,
    pub(crate) ctx: &'a Ctx,
    pub(crate) options: EngineOptions,
    evidence: RefCell<HashSet<String>>,
    known: RefCell<HashMap<String, bool>>,
}

impl<'a> Judge<'a> {
    pub(crate) fn new(input: &'a Input<'a>, ctx: &'a Ctx, options: EngineOptions) -> Self {
        Self {
            input,
            ctx,
            options,
            evidence: RefCell::new(HashSet::new()),
            known: RefCell::new(HashMap::new()),
        }
    }
}

impl Judge<'_> {
    fn bases(&self) -> Bases<'_> {
        self.ctx.bases()
    }

    pub(crate) fn auto(&self) -> bool {
        self.input.mode == Mode::Auto
    }

    fn note_evidence<S: AsRef<str>>(&self, ids: &[S]) {
        let mut set = self.evidence.borrow_mut();
        for id in ids {
            set.insert(id.as_ref().to_owned());
        }
    }

    /// The noted evidence, each id once, in the rule set's order (A1 EV2).
    pub(crate) fn evidence(&self) -> Vec<String> {
        let set = self.evidence.borrow();
        self.input
            .rules
            .compiled()
            .iter()
            .filter(|r| set.contains(&r.id))
            .map(|r| r.id.clone())
            .collect()
    }

    /// The pin predicate's answer for an existing run file, asked once per path; no predicate means not known (A1 S1, S2).
    fn known(&self, path: &NormPath) -> bool {
        let Some(predicate) = self.input.known_run else {
            return false;
        };
        let shown = path.display();
        if let Some(answer) = self.known.borrow().get(&shown) {
            return *answer;
        }
        let answer = predicate.known(&shown);
        self.known.borrow_mut().insert(shown, answer);
        answer
    }

    fn path_rules(
        &self,
        verdict: Decision,
        classes: &'static [ToolClass],
    ) -> impl Iterator<Item = (&str, &Glob)> {
        self.input
            .rules
            .compiled()
            .iter()
            .filter_map(move |r| match &r.pattern {
                Compiled::Path(g) if r.verdict == verdict && classes.contains(&r.class) => {
                    Some((r.id.as_str(), g))
                }
                _ => None,
            })
    }

    fn shell_rules(
        &self,
        verdict: Decision,
    ) -> impl Iterator<Item = (&str, &str, &[String], bool)> {
        self.input
            .rules
            .compiled()
            .iter()
            .filter_map(move |r| match &r.pattern {
                Compiled::Shell {
                    command,
                    args,
                    exact,
                } if r.verdict == verdict => {
                    Some((r.id.as_str(), command.as_str(), args.as_slice(), *exact))
                }
                _ => None,
            })
    }

    /// User path rules of `verdict` matching either form of the path.
    fn user_path_hits(
        &self,
        verdict: Decision,
        classes: &'static [ToolClass],
        seen: &Seen<'_>,
    ) -> Vec<Reason> {
        let kind = if verdict == Decision::Deny {
            ReasonKind::UserDeny
        } else {
            ReasonKind::UserAsk
        };
        let bases = self.bases();
        self.path_rules(verdict, classes)
            .filter(|(_, glob)| seen.any(|p| glob.matches(p, bases, seen.hint)))
            .map(|(id, _)| reason(verdict, kind, Some(id), seen.shown.clone()))
            .collect()
    }

    /// The first user allow rule of `class` matching the final path.
    fn allowing_rules(&self, classes: &'static [ToolClass], r: &Resolved) -> Vec<String> {
        let bases = self.bases();
        let folder = r.exists && r.is_folder;
        self.path_rules(Decision::Allow, classes)
            .filter(|(_, glob)| {
                glob.allows(&r.final_path, bases, folder, |p| {
                    self.input
                        .resolver
                        .facts(&p.display())
                        .is_ok_and(|f| f.is_folder())
                })
            })
            .map(|(id, _)| id.to_owned())
            .collect()
    }

    /// One `userAllow` reason per allowing rule (F3, W11).
    fn allow_reasons(ids: &[String], shown: Option<&str>) -> Vec<Reason> {
        ids.iter()
            .map(|id| {
                reason(
                    Decision::Allow,
                    ReasonKind::UserAllow,
                    Some(id),
                    shown.map(str::to_owned),
                )
            })
            .collect()
    }

    /// E1 step 1 for a file action: user deny rules and the never-unblocked built-ins.
    fn file_denies(&self, class: FileClass, r: &Resolved, seen: &Seen<'_>) -> Vec<Reason> {
        let ctx = self.ctx;
        let mut hits = self.user_path_hits(Decision::Deny, only(&class.tool()), seen);
        let mut add =
            |kind, rule| hits.push(reason(Decision::Deny, kind, Some(rule), seen.shown.clone()));
        if seen.any(|p| ctx.is_token(p)) {
            add(ReasonKind::Token, builtin::DAEMON_TOKEN);
        }
        if class == FileClass::Read && seen.any(|p| ctx.in_home(p)) {
            add(ReasonKind::SvapnaHome, builtin::SVAPNA_HOME_READ);
        }
        if class == FileClass::Write && seen.any(has_git_component) {
            add(ReasonKind::GitFolder, builtin::GIT_WRITE);
        }
        if r.exists && !r.is_folder && r.hard_links > 1 {
            add(ReasonKind::HardLink, builtin::HARD_LINK);
        }
        hits
    }

    /// For a secret path, the anchored literal allow rules of the class that name it exactly (W5, W20); `None` when it isn't a secret.
    fn unblocking_rules(
        &self,
        class: FileClass,
        r: &Resolved,
        seen: &Seen<'_>,
    ) -> Option<Vec<String>> {
        let secret: Vec<&NormPath> = seen
            .paths
            .iter()
            .copied()
            .filter(|p| secret::is_secret_norm(p))
            .collect();
        if secret.is_empty() {
            return None;
        }
        let bases = self.bases();
        Some(
            self.path_rules(Decision::Allow, only(&class.tool()))
                .filter(|(_, glob)| {
                    secret
                        .iter()
                        .all(|p| glob.names_exactly(p, bases, r.is_folder))
                })
                .map(|(id, _)| id.to_owned())
                .collect(),
        )
    }

    /// E1 step 2: a secret, unless an anchored literal allow rule of the class names it exactly (W5, W20).
    fn file_secret(&self, class: FileClass, r: &Resolved, seen: &Seen<'_>) -> Option<Reason> {
        let unblocking = self.unblocking_rules(class, r, seen)?;
        unblocking.is_empty().then(|| {
            reason(
                Decision::Deny,
                ReasonKind::SecretFile,
                Some(builtin::SECRET_FILES),
                seen.shown.clone(),
            )
        })
    }

    /// E1 step 6 for a file action, with E3's mode rule.
    fn file_default(&self, class: FileClass, r: &Resolved, shown: Option<String>) -> Reason {
        let inside = self.ctx.inside_workspace(&r.final_path);
        let (decision, kind, rule) = match (class, inside, self.input.mode) {
            (FileClass::Read, true, _) => (
                Decision::Allow,
                ReasonKind::InsideWorkspace,
                builtin::READ_INSIDE,
            ),
            (FileClass::Read, false, _) => (
                Decision::Ask,
                ReasonKind::OutsideWorkspace,
                builtin::READ_OUTSIDE,
            ),
            (FileClass::Write, true, Mode::AcceptEdits) => (
                Decision::Allow,
                ReasonKind::AcceptEdits,
                builtin::WRITE_INSIDE,
            ),
            (FileClass::Write, true, Mode::Ask) => {
                (Decision::Ask, ReasonKind::DefaultAsk, builtin::WRITE_INSIDE)
            }
            (FileClass::Write, true, Mode::Auto) => (
                Decision::Allow,
                ReasonKind::InsideWorkspace,
                builtin::WRITE_INSIDE,
            ),
            (FileClass::Write, false, _) => (
                Decision::Ask,
                ReasonKind::OutsideWorkspace,
                builtin::WRITE_OUTSIDE,
            ),
        };
        reason(decision, kind, Some(rule), shown)
    }

    /// A1 O1 to O5 for one file action, noting evidence (EV1): a deny alone, else every O1 to O3 reason (H2), else O4 or O5.
    fn auto_file_reasons(&self, class: FileClass, r: &Resolved) -> Vec<Reason> {
        let seen = Seen::new(r);
        let classes = only(&class.tool());
        let allows = self.allowing_rules(classes, r);
        self.note_evidence(&allows);
        let denies = self.file_denies(class, r, &seen);
        if !denies.is_empty() {
            return denies;
        }
        let mut stops = Vec::new();
        if let Some(unblocking) = self.unblocking_rules(class, r, &seen) {
            if unblocking.is_empty() {
                return vec![reason(
                    Decision::Deny,
                    ReasonKind::SecretFile,
                    Some(builtin::SECRET_FILES),
                    seen.shown,
                )];
            }
            self.note_evidence(&unblocking);
            stops.push(reason(
                Decision::Ask,
                ReasonKind::SecretFile,
                Some(builtin::SECRET_FILES),
                seen.shown.clone(),
            ));
        }
        stops.extend(self.user_path_hits(Decision::Ask, classes, &seen));
        let inside = self.ctx.inside_workspace(&r.final_path);
        let one = |d, k, rule: &str| reason(d, k, Some(rule), seen.shown.clone());
        if class == FileClass::Write {
            if seen.any(|p| self.ctx.in_home(p)) {
                stops.push(one(
                    Decision::Ask,
                    ReasonKind::AlwaysAsk,
                    builtin::SVAPNA_HOME_ASK,
                ));
            } else if !inside {
                stops.push(one(
                    Decision::Ask,
                    ReasonKind::OutsideWorkspace,
                    builtin::WRITE_OUTSIDE,
                ));
            }
        }
        if !stops.is_empty() {
            return stops;
        }
        if class == FileClass::Read && !inside && !allows.is_empty() {
            return vec![one(
                Decision::Judge,
                ReasonKind::AutoJudge,
                builtin::READ_OUTSIDE,
            )];
        }
        vec![self.file_default(class, r, seen.shown.clone())]
    }

    /// E1 for one file action, or A1's order in Auto; the flag says whether step 6 decided (L1).
    pub(crate) fn file_reasons(&self, class: FileClass, r: &Resolved) -> (Vec<Reason>, bool) {
        if self.auto() {
            return (self.auto_file_reasons(class, r), false);
        }
        let seen = Seen::new(r);
        let denies = self.file_denies(class, r, &seen);
        if !denies.is_empty() {
            return (denies, false);
        }
        if let Some(secret) = self.file_secret(class, r, &seen) {
            return (vec![secret], false);
        }
        if class == FileClass::Write && seen.any(|p| self.ctx.in_home(p)) {
            let ask = reason(
                Decision::Ask,
                ReasonKind::AlwaysAsk,
                Some(builtin::SVAPNA_HOME_ASK),
                seen.shown,
            );
            return (vec![ask], false);
        }
        let asks = self.user_path_hits(Decision::Ask, only(&class.tool()), &seen);
        if !asks.is_empty() {
            return (asks, false);
        }
        let allows = self.allowing_rules(only(&class.tool()), r);
        if !allows.is_empty() {
            return (Self::allow_reasons(&allows, seen.shown.as_deref()), false);
        }
        (vec![self.file_default(class, r, seen.shown)], true)
    }

    /// E1 steps 1 and 2 for a shell path: deny rules, never-unblocked built-ins, secrets.
    fn shell_path_denies(&self, kind: UseKind, r: &Resolved, seen: &Seen<'_>) -> Vec<Reason> {
        let ctx = self.ctx;
        let mut hits = self.user_path_hits(Decision::Deny, &BOTH, seen);
        let mut add =
            |kind, rule| hits.push(reason(Decision::Deny, kind, Some(rule), seen.shown.clone()));
        if seen.any(|p| ctx.is_token(p)) {
            add(ReasonKind::Token, builtin::DAEMON_TOKEN);
        }
        if kind == UseKind::WriteTarget && seen.any(has_git_component) {
            add(ReasonKind::GitFolder, builtin::GIT_WRITE);
        }
        if kind != UseKind::Argument && r.exists && !r.is_folder && r.hard_links > 1 {
            add(ReasonKind::HardLink, builtin::HARD_LINK);
        }
        if hits.is_empty() && seen.any(secret::is_secret_norm) {
            hits.push(reason(
                Decision::Deny,
                ReasonKind::SecretFile,
                Some(builtin::SECRET_FILES),
                seen.shown.clone(),
            ));
        }
        hits
    }

    /// E1 step 3 for a shell path: the always-ask set and F4's built-in asks.
    fn shell_path_asks(&self, kind: UseKind, r: &Resolved, seen: &Seen<'_>) -> Vec<Reason> {
        let ctx = self.ctx;
        let mut hits = Vec::new();
        let mut add =
            |kind, rule| hits.push(reason(Decision::Ask, kind, Some(rule), seen.shown.clone()));
        if seen.any(|p| ctx.in_or_above_home(p)) {
            add(ReasonKind::AlwaysAsk, builtin::SVAPNA_HOME_ASK);
        }
        if kind == UseKind::Argument && r.exists && !r.is_folder && r.hard_links > 1 {
            add(ReasonKind::HardLink, builtin::HARD_LINK);
        }
        if kind != UseKind::WriteTarget && seen.any(has_git_component) {
            add(ReasonKind::GitFolder, builtin::GIT_PATH_ASK);
        }
        if kind == UseKind::Argument && !ctx.inside_workspace(&r.final_path) {
            add(ReasonKind::OutsideWorkspace, builtin::OUTSIDE_PATH_ASK);
        }
        hits
    }

    /// E1 steps 5 and 6 for a shell path (A3, W8, W9).
    fn shell_path_rest(&self, kind: UseKind, r: &Resolved, shown: Option<&str>) -> Vec<Reason> {
        let inside = self.ctx.inside_workspace(&r.final_path);
        let one = |d, k, rule: &str| vec![reason(d, k, Some(rule), shown.map(str::to_owned))];
        match kind {
            UseKind::WriteTarget => {
                let allows = self.allowing_rules(&WRITE, r);
                if !allows.is_empty() {
                    Self::allow_reasons(&allows, shown)
                } else if inside {
                    one(Decision::Ask, ReasonKind::DefaultAsk, builtin::WRITE_INSIDE)
                } else {
                    one(
                        Decision::Ask,
                        ReasonKind::OutsideWorkspace,
                        builtin::WRITE_OUTSIDE,
                    )
                }
            }
            UseKind::ReadTarget if !inside => {
                let allows = self.allowing_rules(&READ, r);
                if allows.is_empty() {
                    one(
                        Decision::Ask,
                        ReasonKind::OutsideWorkspace,
                        builtin::READ_OUTSIDE,
                    )
                } else {
                    Self::allow_reasons(&allows, shown)
                }
            }
            UseKind::ReadTarget | UseKind::Argument => Vec::new(),
        }
    }

    /// E1 for one path a shell command touches (A3, F4, W9, W17, W22).
    pub(crate) fn path_reasons(&self, p: &PathUse, nfp: bool) -> Vec<Reason> {
        let r = match &p.outcome {
            Ok(r) => r,
            Err(problem) => {
                let refused = *problem == PathProblem::RemoteLink
                    || (p.kind != UseKind::Argument && problem.is_refused_form());
                return if refused {
                    vec![reason(
                        Decision::Deny,
                        ReasonKind::RefusedPath,
                        Some(builtin::REFUSED_PATH),
                        Some(p.text.clone()),
                    )]
                } else {
                    Vec::new()
                };
            }
        };
        let seen = Seen::new(r);
        if self.auto() {
            return self.auto_path_reasons(p.kind, r, &seen, nfp);
        }
        for step in [
            self.shell_path_denies(p.kind, r, &seen),
            self.shell_path_asks(p.kind, r, &seen),
            self.user_path_hits(Decision::Ask, &BOTH, &seen),
        ] {
            if !step.is_empty() {
                return step;
            }
        }
        self.shell_path_rest(p.kind, r, seen.shown.as_deref())
    }

    /// A1 O1 to O5 for one path a shell command touches, noting evidence (EV1): a deny alone, else every O2 and O3 reason (H2), else O4 or O5.
    fn auto_path_reasons(
        &self,
        kind: UseKind,
        r: &Resolved,
        seen: &Seen<'_>,
        nfp: bool,
    ) -> Vec<Reason> {
        let read_allows = match kind {
            UseKind::WriteTarget => {
                self.note_evidence(&self.allowing_rules(&WRITE, r));
                Vec::new()
            }
            UseKind::ReadTarget => {
                let allows = self.allowing_rules(&READ, r);
                self.note_evidence(&allows);
                allows
            }
            UseKind::Argument => Vec::new(),
        };
        let denies = self.shell_path_denies(kind, r, seen);
        if !denies.is_empty() {
            return denies;
        }
        let inside = self.ctx.inside_workspace(&r.final_path);
        let one = |d, k, rule: &str| vec![reason(d, k, Some(rule), seen.shown.clone())];
        let mut stops = self.user_path_hits(Decision::Ask, &BOTH, seen);
        stops.extend(self.shell_path_asks(kind, r, seen));
        if kind == UseKind::WriteTarget && !inside {
            stops.extend(one(
                Decision::Ask,
                ReasonKind::OutsideWorkspace,
                builtin::WRITE_OUTSIDE,
            ));
        }
        if !stops.is_empty() {
            return stops;
        }
        match kind {
            UseKind::WriteTarget => one(
                Decision::Allow,
                ReasonKind::InsideWorkspace,
                builtin::WRITE_INSIDE,
            ),
            UseKind::ReadTarget if !inside && (nfp || read_allows.is_empty()) => one(
                Decision::Ask,
                ReasonKind::OutsideWorkspace,
                builtin::READ_OUTSIDE,
            ),
            UseKind::ReadTarget if !inside => one(
                Decision::Judge,
                ReasonKind::AutoJudge,
                builtin::READ_OUTSIDE,
            ),
            UseKind::ReadTarget | UseKind::Argument => Vec::new(),
        }
    }

    /// R3: a strict allow match on the effective command words.
    fn allow_matches(
        &self,
        rule: (&str, &[String], bool),
        words: &[Word],
        runs_file: Option<&NormPath>,
    ) -> bool {
        let (command, args, exact) = rule;
        let cmd = &words[0].text;
        let name_ok = if command.contains(path::is_sep) {
            cmd.contains(path::is_sep)
                && runs_file.is_some_and(|f| {
                    path::lexical(command, Flavor::Bash, &self.ctx.workspace, &self.ctx.env)
                        .and_then(|l| path::resolve(&l, self.input.resolver))
                        .is_ok_and(|p| p.final_path.keys() == f.keys())
                })
        } else {
            !cmd.contains(path::is_sep) && bare_key(cmd) == bare_key(command)
        };
        let rest = &words[1..];
        name_ok
            && rest.len() >= args.len()
            && rest.iter().zip(args).all(|(w, a)| w.text == *a)
            && (!exact || rest.len() == args.len())
    }

    /// E1 steps 1 and 4 for a command: user deny and ask shell rules, matched loosely on every unwrapped view (R4).
    fn loose_hits(&self, facts: &CommandFacts, summary: Option<&String>) -> Vec<Reason> {
        let shown: Vec<&str> = facts.words.iter().map(Word::shown).collect();
        let lower: Vec<String> = shown.iter().map(|w| w.to_lowercase()).collect();
        let views = if shown.is_empty() {
            0
        } else {
            facts.effective.unwrap_or(0).min(shown.len() - 1) + 1
        };
        for (verdict, kind) in [
            (Decision::Deny, ReasonKind::UserDeny),
            (Decision::Ask, ReasonKind::UserAsk),
        ] {
            let hits: Vec<Reason> = self
                .shell_rules(verdict)
                .filter(|(_, command, args, _)| {
                    let args = lower_all(args);
                    (0..views).any(|i| {
                        name_matches_loosely(command, shown[i])
                            && appears_in_order(&args, &lower[i + 1..])
                    })
                })
                .map(|(id, ..)| reason(verdict, kind, Some(id), summary.cloned()))
                .collect();
            if !hits.is_empty() {
                return hits;
            }
        }
        Vec::new()
    }

    /// The user allow shell rules matching a command under E1 step 5's conditions (R3).
    fn allow_ids(&self, facts: &CommandFacts, nfp: bool) -> Vec<&str> {
        let Some(e) = facts
            .effective
            .filter(|_| facts.origin == Origin::Simple && facts.wrapping != Wrapping::Path && !nfp)
        else {
            return Vec::new();
        };
        let words = &facts.words[e..];
        if words.iter().any(|w| !w.known) {
            return Vec::new();
        }
        let runs_file = facts.runs_file.as_ref();
        self.shell_rules(Decision::Allow)
            .filter(|(_, command, args, exact)| {
                self.allow_matches((command, args, *exact), words, runs_file)
            })
            .map(|(id, ..)| id)
            .collect()
    }

    /// E1 steps 5 and 6 for a command, with the scripts rule (S2, A1 S3).
    fn allow_step(&self, facts: &CommandFacts, nfp: bool, summary: Option<String>) -> Vec<Reason> {
        let default = reason(
            Decision::Ask,
            ReasonKind::DefaultAsk,
            Some(builtin::SHELL_DEFAULT),
            summary.clone(),
        );
        let ids = self.allow_ids(facts, nfp);
        if ids.is_empty() {
            return vec![default];
        }
        let runs_file = facts.runs_file.as_ref();
        let changed = runs_file.is_some_and(|f| {
            facts.runs_file_is_file
                && self.options.scripts_rule(self.input.mode)
                && self.input.known_run.is_some_and(|k| !k.known(&f.display()))
        });
        let (decision, kind, shown) = if changed {
            (
                Decision::Ask,
                ReasonKind::ScriptChanged,
                runs_file.map(NormPath::display),
            )
        } else {
            (Decision::Allow, ReasonKind::UserAllow, summary)
        };
        ids.into_iter()
            .map(|id| reason(decision, kind, Some(id), shown.clone()))
            .collect()
    }

    /// E1 for one simple command: its secret words, its paths and its command against shell rules.
    pub(crate) fn command_reasons(&self, facts: &CommandFacts, nfp: bool) -> Vec<Reason> {
        let mut out: Vec<Reason> = facts
            .secrets
            .iter()
            .map(|s| {
                reason(
                    Decision::Deny,
                    ReasonKind::SecretFile,
                    Some(builtin::SECRET_FILES),
                    Some(s.clone()),
                )
            })
            .collect();
        let mut judged: HashSet<(UseKind, &str)> = HashSet::new();
        for p in &facts.paths {
            if judged.insert((p.kind, p.text.as_str())) {
                out.extend(self.path_reasons(p, nfp));
            }
        }
        if let Some(text) = &facts.script_refused {
            out.push(reason(
                Decision::Deny,
                ReasonKind::RefusedPath,
                Some(builtin::REFUSED_PATH),
                Some(text.clone()),
            ));
        }
        if facts.origin == Origin::Redirects {
            return out;
        }
        let summary = facts
            .words
            .iter()
            .map(Word::shown)
            .collect::<Vec<_>>()
            .join(" ");
        if self.auto() {
            self.auto_command(facts, nfp, summary, &mut out);
            return out;
        }
        let hits = self.loose_hits(facts, Some(&summary));
        if hits.is_empty() {
            out.extend(self.allow_step(facts, nfp, Some(summary)));
        } else {
            out.extend(hits);
        }
        out
    }

    /// A1 for a command's own words: deny and ask rules (O1, O2), its run files (O3, S2), else the judge (O6); allow rules are evidence (O7).
    fn auto_command(
        &self,
        facts: &CommandFacts,
        nfp: bool,
        summary: String,
        out: &mut Vec<Reason>,
    ) {
        if facts.words.is_empty() {
            return;
        }
        self.note_evidence(&self.allow_ids(facts, nfp));
        let hits = self.loose_hits(facts, Some(&summary));
        let unpinned: Vec<Reason> = facts
            .run_files
            .iter()
            .filter(|f| f.state != RunState::File || !self.known(&f.path))
            .map(|f| {
                reason(
                    Decision::Ask,
                    ReasonKind::UnpinnedRun,
                    None,
                    Some(f.path.display()),
                )
            })
            .collect();
        let denied_part = out.iter().any(|r| r.decision == Decision::Deny);
        let judged = hits.is_empty() && unpinned.is_empty() && !nfp && !denied_part;
        out.extend(hits);
        out.extend(unpinned);
        if judged {
            out.push(reason(
                Decision::Judge,
                ReasonKind::AutoJudge,
                Some(builtin::SHELL_DEFAULT),
                Some(summary),
            ));
        }
    }

    /// R4's raw match of user deny and ask shell rules within one segment.
    fn raw_rule_hits(&self, seg: &[&str]) -> Vec<Reason> {
        let indexed = Segment::new(seg);
        let mut out = Vec::new();
        for (verdict, kind) in [
            (Decision::Deny, ReasonKind::UserDeny),
            (Decision::Ask, ReasonKind::UserAsk),
        ] {
            for (id, command, args, _) in self.shell_rules(verdict) {
                if indexed.matches(command, &lower_all(args)) {
                    out.push(reason(verdict, kind, Some(id), Some(seg.join(" "))));
                }
            }
        }
        out
    }

    /// Whether a raw piece needs reading as a path: it may name svapna home, or user path rules exist.
    fn piece_needs_path(&self, piece: &str, path_rules: bool) -> bool {
        if path_rules || self.ctx.start_near_home {
            return true;
        }
        let mut chars = piece.chars();
        let first = chars.next();
        let drive = first.is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
        drive
            || first.is_some_and(|c| path::is_sep(c) || matches!(c, '~' | '$' | '%'))
            || piece.contains("..")
    }

    /// The raw checks on one token: secrets, svapna home, the token and user path rules (R4, R5, E6).
    fn raw_token_hits(&self, tok: &str, flavor: Flavor, path_rules: bool) -> Vec<Reason> {
        let ctx = self.ctx;
        let bases = self.bases();
        let shown = Some(tok.to_owned());
        let lower = tok.to_lowercase();
        let mut out = Vec::new();
        let mut add = |d, k, rule: &str| {
            let is_known = |r: &Reason| r.kind == k && r.rule_id.as_deref() == Some(rule);
            if !out.iter().any(is_known) {
                out.push(reason(d, k, Some(rule), shown.clone()));
            }
        };
        if secret::may_hold_secret(&lower) && secret::secret_in_word(tok).is_some() {
            add(
                Decision::Deny,
                ReasonKind::SecretFile,
                builtin::SECRET_FILES,
            );
        }
        let names_home = lower.contains("svapna_home")
            || (!ctx.home_name.is_empty()
                && lower.contains(ctx.home_name.as_str())
                && raw::components(tok)
                    .iter()
                    .any(|c| c.trim_end_matches([' ', '.']).to_lowercase() == ctx.home_name));
        if names_home {
            add(
                Decision::Ask,
                ReasonKind::AlwaysAsk,
                builtin::SVAPNA_HOME_ASK,
            );
        }
        for piece in raw::pieces(tok) {
            if !self.piece_needs_path(piece, path_rules) {
                continue;
            }
            let Ok(p) =
                path::lexical(piece, flavor, &ctx.start, &ctx.env).and_then(|l| l.lexical_path())
            else {
                continue;
            };
            if ctx.is_token(&p) {
                add(Decision::Deny, ReasonKind::Token, builtin::DAEMON_TOKEN);
            }
            if ctx.in_or_above_home(&p) {
                add(
                    Decision::Ask,
                    ReasonKind::AlwaysAsk,
                    builtin::SVAPNA_HOME_ASK,
                );
            }
            if !path_rules {
                continue;
            }
            for (verdict, kind) in [
                (Decision::Deny, ReasonKind::UserDeny),
                (Decision::Ask, ReasonKind::UserAsk),
            ] {
                for (id, glob) in self.path_rules(verdict, &BOTH) {
                    if glob.matches(&p, bases, None) {
                        add(verdict, kind, id);
                    }
                }
            }
        }
        out
    }

    /// The raw-text checks over a whole command (R4, R5, E6, W6, W7); a repeated segment or token adds nothing new.
    pub(crate) fn raw_reasons(&self, text: &str, flavor: Flavor) -> Vec<Reason> {
        let shell_rules = self.shell_rules(Decision::Deny).next().is_some()
            || self.shell_rules(Decision::Ask).next().is_some();
        let path_rules = self.path_rules(Decision::Deny, &BOTH).next().is_some()
            || self.path_rules(Decision::Ask, &BOTH).next().is_some();
        let cleaned = raw::without_continuations(text);
        let mut seen_segments: HashSet<Vec<&str>> = HashSet::new();
        let mut seen_tokens: HashSet<&str> = HashSet::new();
        let mut out = Vec::new();
        for seg in raw::segments(&cleaned) {
            for tok in &seg {
                if seen_tokens.insert(tok) {
                    out.extend(self.raw_token_hits(tok, flavor, path_rules));
                }
            }
            if shell_rules && !seen_segments.contains(&seg) {
                out.extend(self.raw_rule_hits(&seg));
                seen_segments.insert(seg);
            }
        }
        out
    }
}
