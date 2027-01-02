//! The A1 harness: setups over CTX-A and FS-A, the fake predicate KP, the shared assertions and the test document's expectation notation.

use std::cell::RefCell;
use std::collections::HashSet;

use serde_json::Value;
use svapna_policy::{
    Action, Context, Decision, Engine, EngineOptions, EntryKind, Input, KnownRun, Mode, ParseCause,
    Reason, ReasonKind, Resolver, Rule, RulePattern, RuleSet, RuleSource, ShellKind, ToolClass,
    Verdict,
};

use crate::fixtures::{AO, ctx_a, fs_a, parse_rule, uid};
use crate::support::{Fs, GIT_ROOT, TEMP, contract_problems, new_id};

/// Which file-system facts a setup uses: FS-A, FS-A-NOPY, FS-A-FOLD, or FS-A with files for its run and `+` name cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fsv {
    A,
    NoPy,
    Fold,
    Run,
    Plus,
}

/// FS-A and its variants, built fresh for every evaluation (DT).
pub fn build_fs(f: Fsv) -> Fs {
    match f {
        Fsv::A => fs_a(true),
        Fsv::NoPy => fs_a(false),
        Fsv::Fold => fs_a(true).folder(r"C:\w\c1\test").folder(r"C:\w\c1\build"),
        Fsv::Run => fs_a(true)
            .file(r"C:\w\c1\npm")
            .file(r"C:\w\c1\time")
            .file(r"C:\w\c1\nice")
            .folder(r"C:\w\c1\@scope")
            .file(r"C:\w\c1\@scope\x.js")
            .file(r"C:\w\c1\name@1.py")
            .file(r"C:\other\time")
            .remote(r"C:\w\c1\@r")
            .err(r"C:\w\c1\@e"),
        Fsv::Plus => ["+x.sh", "build+x.sh", "+x.py", "+x.js", "+x.pl"]
            .iter()
            .fold(fs_a(true).folder(r"C:\w\c1\lib.git"), |fs, f| {
                fs.file(&format!(r"C:\w\c1\{f}"))
            }),
    }
}

/// The fake predicate's rule (KP): `none`, KP-T, KP-F, KP{…}, everything except KP{…}, KP-rand(seed), KP-flip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum P {
    None,
    T,
    F,
    Only(Vec<String>),
    Except(Vec<String>),
    Rand(u64),
    Flip,
}

impl P {
    pub fn only(paths: &[&str]) -> Self {
        Self::Only(paths.iter().map(|p| (*p).to_owned()).collect())
    }

    pub fn except(paths: &[&str]) -> Self {
        Self::Except(paths.iter().map(|p| (*p).to_owned()).collect())
    }
}

/// KP: answers by its rule and records every call in order.
pub struct Kp {
    p: P,
    listed: Vec<String>,
    pub calls: RefCell<Vec<String>>,
    seen: RefCell<HashSet<String>>,
}

impl Kp {
    pub fn new(p: &P, ctx: &Context) -> Self {
        let listed = match p {
            P::Only(l) | P::Except(l) => l.iter().map(|x| lower(&expand(x, ctx))).collect(),
            _ => Vec::new(),
        };
        Self {
            p: p.clone(),
            listed,
            calls: RefCell::new(Vec::new()),
            seen: RefCell::new(HashSet::new()),
        }
    }
}

fn mix(seed: u64, text: &str) -> u64 {
    let mut h = seed ^ 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

impl KnownRun for Kp {
    fn known(&self, path: &str) -> bool {
        self.calls.borrow_mut().push(path.to_owned());
        let k = lower(path);
        match &self.p {
            P::None | P::F => false,
            P::T => true,
            P::Only(_) => self.listed.contains(&k),
            P::Except(_) => !self.listed.contains(&k),
            P::Rand(seed) => mix(*seed, &k) & 1 == 0,
            P::Flip => self.seen.borrow_mut().insert(k),
        }
    }
}

/// A path's comparison form: lower case, back slashes.
pub fn lower(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

/// A document path with its leading W, H, O, G or T expanded for the context.
pub fn expand(path: &str, ctx: &Context) -> String {
    let (head, rest) = path.split_once('\\').unwrap_or((path, ""));
    let base = match head {
        "W" => ctx.workspace.clone(),
        "H" => ctx.svapna_home.clone(),
        "O" => AO.to_owned(),
        "G" => GIT_ROOT.to_owned(),
        "T" => TEMP.to_owned(),
        _ => return path.to_owned(),
    };
    if rest.is_empty() {
        base
    } else {
        format!(r"{base}\{rest}")
    }
}

fn is_windows_path(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// Whether a shown path or word equals a document one: paths case-insensitively, words exactly.
fn same_text(got: &str, want: &str, ctx: &Context) -> bool {
    let want = expand(want, ctx);
    if let Some(prefix) = want.strip_suffix('*') {
        return lower(got).starts_with(&lower(prefix));
    }
    if is_windows_path(&want) {
        lower(got) == lower(&want)
    } else {
        got == want
    }
}

/// One evaluation set-up: CTX-A (or a variant) over FS-A (or a variant), rules, predicate, mode and options.
#[derive(Debug, Clone)]
pub struct S {
    pub ctx: &'static str,
    pub fs: Fsv,
    pub rules: Vec<String>,
    pub p: P,
    pub mode: Mode,
    pub opts: EngineOptions,
}

/// One evaluation's verdict, its JSON and what the fakes were asked.
pub struct Run {
    pub v: Verdict,
    pub json: Value,
    pub kp_calls: Vec<String>,
    pub fr_calls: Vec<String>,
}

pub fn shipped() -> EngineOptions {
    Engine::new().options()
}

pub fn switches(ask: bool, accept_edits: bool) -> EngineOptions {
    EngineOptions {
        scripts_rule_in_ask: ask,
        scripts_rule_in_accept_edits: accept_edits,
    }
}

/// An action in the document's text form: `read:`, `write:`, `ps:` or a bash command (optionally `sh:`).
pub fn action(text: &str, ctx: &Context) -> Action {
    if let Some(p) = text.strip_prefix("read:") {
        Action::Read {
            path: expand(p, ctx),
        }
    } else if let Some(p) = text.strip_prefix("write:") {
        Action::Write {
            path: expand(p, ctx),
        }
    } else if let Some(c) = text.strip_prefix("ps:") {
        Action::Shell {
            command: c.to_owned(),
            shell_kind: ShellKind::Powershell,
        }
    } else {
        Action::Shell {
            command: text.strip_prefix("sh:").unwrap_or(text).to_owned(),
            shell_kind: ShellKind::Bash,
        }
    }
}

/// The id a document label (`u-x`) stands for.
pub fn id(label: &str) -> String {
    label
        .strip_prefix("id:")
        .map_or_else(|| uid(label), str::to_owned)
}

/// R1W's rule for an action: allow shell <its first word>.
fn r1w(text: &str) -> Option<Rule> {
    let command = text
        .strip_prefix("ps:")
        .or_else(|| text.strip_prefix("sh:"))
        .unwrap_or(text);
    if text.starts_with("read:") || text.starts_with("write:") {
        return None;
    }
    let first = command.split_whitespace().next()?;
    Some(Rule {
        id: uid("u-first"),
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command: first.to_owned(),
            args: Vec::new(),
            exact: false,
        },
        verdict: Decision::Allow,
        source: RuleSource::User,
    })
}

const H1_KINDS: [ReasonKind; 3] = [
    ReasonKind::NotFullyParsed,
    ReasonKind::Powershell,
    ReasonKind::UnpinnedRun,
];

/// Whether a reason is one of H1's hard-stop reasons.
pub fn h1_reason(r: &Reason) -> bool {
    let rule = r.rule_id.as_deref();
    match r.kind {
        ReasonKind::AlwaysAsk => rule == Some("builtin:svapna-home-ask"),
        ReasonKind::OutsideWorkspace => {
            matches!(
                rule,
                Some("builtin:write-outside" | "builtin:outside-path-ask")
            )
        }
        ReasonKind::GitFolder => rule == Some("builtin:git-path-ask"),
        ReasonKind::HardLink => rule == Some("builtin:hard-link") && r.decision == Decision::Ask,
        k => H1_KINDS.contains(&k),
    }
}

fn fully_parsed(v: &Verdict) -> Option<bool> {
    v.shell.as_ref().map(|s| s.fully_parsed)
}

fn kinds(v: &Verdict) -> Vec<ReasonKind> {
    let mut k: Vec<ReasonKind> = v.reasons.iter().map(|r| r.kind).collect();
    k.sort();
    k
}

/// NX: none of A1's new keys or words in an Ask or Accept edits verdict.
pub fn nx(json: &Value) -> Result<(), String> {
    match json {
        Value::Object(o) => {
            for (k, x) in o {
                if ["hardStop", "evidence", "readTargets", "runFiles"].contains(&k.as_str()) {
                    return Err(format!("key {k}"));
                }
                if (k == "decision" && x == "judge")
                    || (k == "kind" && (x == "autoJudge" || x == "unpinnedRun"))
                {
                    return Err(format!("{k} {x}"));
                }
                nx(x)?;
            }
            Ok(())
        }
        Value::Array(a) => a.iter().try_for_each(nx),
        _ => Ok(()),
    }
}

/// Auto's shared assertions that read one verdict alone: NJ, NA, HS, JS, RK and T-A1-61's reason shapes.
pub fn auto_alone(v: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    let any = |k: ReasonKind| v.reasons.iter().any(|r| r.kind == k);
    if fully_parsed(v) == Some(false) {
        let ok = (v.decision == Decision::Ask && v.hard_stop) || v.decision == Decision::Deny;
        if !ok || any(ReasonKind::AutoJudge) {
            out.push("NJ".to_owned());
        }
    }
    if let Some(s) = &v.shell
        && s.commands.iter().any(|c| !c.words.is_empty())
        && v.decision == Decision::Allow
    {
        out.push("NA".to_owned());
    }
    let hard =
        v.decision == Decision::Ask && (v.reasons.is_empty() || v.reasons.iter().any(h1_reason));
    if hard != v.hard_stop {
        out.push(format!("HS (expected hardStop {hard})"));
    }
    if v.decision == Decision::Judge {
        let banned = [
            ReasonKind::UserDeny,
            ReasonKind::SecretFile,
            ReasonKind::SvapnaHome,
            ReasonKind::Token,
            ReasonKind::RefusedPath,
            ReasonKind::AlwaysAsk,
            ReasonKind::UserAsk,
            ReasonKind::GitFolder,
            ReasonKind::HardLink,
            ReasonKind::NotFullyParsed,
            ReasonKind::Powershell,
            ReasonKind::UnpinnedRun,
        ];
        let outside = v.reasons.iter().any(|r| {
            r.kind == ReasonKind::OutsideWorkspace
                && matches!(
                    r.rule_id.as_deref(),
                    Some(
                        "builtin:write-outside"
                            | "builtin:outside-path-ask"
                            | "builtin:read-outside"
                    )
                )
        });
        if v.hard_stop
            || !any(ReasonKind::AutoJudge)
            || fully_parsed(v) == Some(false)
            || banned.iter().any(|k| any(*k))
            || outside
        {
            out.push("JS".to_owned());
        }
    }
    for k in [
        ReasonKind::UserAllow,
        ReasonKind::DefaultAsk,
        ReasonKind::AcceptEdits,
        ReasonKind::ScriptChanged,
    ] {
        if any(k) {
            out.push(format!("RK ({k:?})"));
        }
    }
    for r in &v.reasons {
        let bad = match r.kind {
            ReasonKind::AutoJudge => !matches!(
                r.rule_id.as_deref(),
                Some("builtin:shell-default" | "builtin:read-outside")
            ),
            ReasonKind::UnpinnedRun => r.rule_id.is_some() || r.path.is_none(),
            _ => false,
        };
        if bad {
            out.push(format!("reason shape {r:?}"));
        }
    }
    let runs: Vec<String> = v
        .shell
        .iter()
        .flat_map(|s| &s.commands)
        .flat_map(|c| c.run_files.iter().map(|f| lower(f)))
        .collect();
    for r in v
        .reasons
        .iter()
        .filter(|r| r.kind == ReasonKind::UnpinnedRun)
    {
        if !r.path.as_ref().is_some_and(|p| runs.contains(&lower(p))) {
            out.push(format!("unpinnedRun {:?} not in runFiles", r.path));
        }
    }
    out
}

impl S {
    pub fn auto() -> Self {
        Self {
            ctx: "A",
            fs: Fsv::A,
            rules: Vec::new(),
            p: P::None,
            mode: Mode::Auto,
            opts: shipped(),
        }
    }

    pub fn ask() -> Self {
        Self::auto().mode(Mode::Ask)
    }

    #[must_use]
    pub fn r(mut self, rules: &[&str]) -> Self {
        self.rules = rules.iter().map(|r| (*r).to_owned()).collect();
        self
    }

    #[must_use]
    pub fn p(mut self, p: P) -> Self {
        self.p = p;
        self
    }

    #[must_use]
    pub fn ctx(mut self, name: &'static str) -> Self {
        self.ctx = name;
        self
    }

    #[must_use]
    pub fn fs(mut self, f: Fsv) -> Self {
        self.fs = f;
        self
    }

    #[must_use]
    pub fn mode(mut self, m: Mode) -> Self {
        self.mode = m;
        self
    }

    #[must_use]
    pub fn opts(mut self, o: EngineOptions) -> Self {
        self.opts = o;
        self
    }

    pub fn context(&self) -> Context {
        ctx_a(self.ctx).expect("a CTX-A variant")
    }

    /// The rule set for an action, R1W resolved; the specs use the `[label=]verdict[!] class pattern` form.
    pub fn rule_set(&self, text: &str) -> RuleSet {
        let mut rules = Vec::new();
        for (i, spec) in self.rules.iter().enumerate() {
            if spec == "R1W" {
                rules.extend(r1w(text));
            } else {
                rules.push(parse_rule(spec, i).unwrap_or_else(|| panic!("bad rule {spec:?}")));
            }
        }
        RuleSet::new(rules)
    }

    /// One evaluation with fresh fakes.
    pub fn run_with(&self, a: &Action, rules: &RuleSet, p: &P, mode: Mode) -> Run {
        let ctx = self.context();
        let fs = build_fs(self.fs);
        let kp = Kp::new(p, &ctx);
        let known = (*p != P::None).then_some(&kp as &dyn KnownRun);
        let v = Engine::with_options(self.opts).evaluate(&Input {
            action: a,
            mode,
            rules,
            context: &ctx,
            resolver: &fs,
            known_run: known,
        });
        Run {
            json: serde_json::to_value(&v).expect("verdict serialises"),
            v,
            kp_calls: kp.calls.take(),
            fr_calls: fs.calls(),
        }
    }

    /// One evaluation of this setup with no shared assertions.
    pub fn raw(&self, text: &str) -> Run {
        let ctx = self.context();
        self.run_with(
            &action(text, &ctx),
            &self.rule_set(text),
            &self.p,
            self.mode,
        )
    }

    /// Evaluates with every shared assertion of the mode, then checks the expectation; returns the run or every problem.
    pub fn check(&self, text: &str, expect: &str) -> Result<Run, Vec<String>> {
        let ctx = self.context();
        let a = action(text, &ctx);
        let rules = self.rule_set(text);
        let run = self.run_with(&a, &rules, &self.p, self.mode);
        let mut problems = self.shared(&a, &rules, &run);
        problems.extend(expectation(&run, &ctx, expect, self.mode));
        if problems.is_empty() {
            Ok(run)
        } else {
            Err(problems)
        }
    }

    /// DT, RT, RC, KC, then Auto's or Ask's shared assertions.
    fn shared(&self, a: &Action, rules: &RuleSet, run: &Run) -> Vec<String> {
        let mut out = Vec::new();
        let again = self.run_with(a, rules, &self.p, self.mode);
        if again.json != run.json {
            out.push("DT".to_owned());
        }
        let text = serde_json::to_string(&run.v).expect("serialises");
        if serde_json::from_str::<Verdict>(&text).ok().as_ref() != Some(&run.v) {
            out.push("RT".to_owned());
        }
        let bad = contract_problems(&run.fr_calls);
        if !bad.is_empty() {
            out.push(format!("RC {bad:?}"));
        }
        out.extend(self.kc(a, run));
        if self.mode == Mode::Auto {
            out.extend(auto_alone(&run.v));
            out.extend(self.auto_pairs(a, rules, run));
        } else if let Err(e) = nx(&run.json) {
            out.push(format!("NX {e}"));
        }
        out
    }

    /// KC, the predicate contract check.
    fn kc(&self, a: &Action, run: &Run) -> Vec<String> {
        let mut out = Vec::new();
        if run.kp_calls.is_empty() {
            return out;
        }
        let bad = contract_problems(&run.kp_calls);
        if !bad.is_empty() {
            out.push(format!("KC path form {bad:?}"));
        }
        let bash = matches!(
            a,
            Action::Shell {
                shell_kind: ShellKind::Bash,
                ..
            }
        );
        if !bash || fully_parsed(&run.v) != Some(true) {
            out.push("KC called for an action that is not a fully parsed bash action".to_owned());
        }
        let mode_ok = match self.mode {
            Mode::Auto => true,
            Mode::Ask => self.opts.scripts_rule_in_ask,
            Mode::AcceptEdits => self.opts.scripts_rule_in_accept_edits,
        };
        if !mode_ok {
            out.push("KC called with the scripts rule off".to_owned());
        }
        let fs = build_fs(self.fs);
        let commands: Vec<_> = run.v.shell.iter().flat_map(|s| &s.commands).collect();
        for c in &run.kp_calls {
            let listed = if self.mode == Mode::Auto {
                commands
                    .iter()
                    .any(|r| r.run_files.iter().any(|f| lower(f) == lower(c)))
            } else {
                commands
                    .iter()
                    .any(|r| r.runs_file.as_ref().is_some_and(|f| lower(f) == lower(c)))
            };
            if !listed {
                out.push(format!("KC {c} not a run file of the verdict"));
            }
            if !fs.facts(c).is_ok_and(|f| f.kind == EntryKind::File) {
                out.push(format!("KC {c} is not an existing file"));
            }
        }
        out
    }

    /// DP, OPA, ORA, EVS, PI and NX on the Ask verdict for the same inputs.
    fn auto_pairs(&self, a: &Action, rules: &RuleSet, run: &Run) -> Vec<String> {
        let mut out = Vec::new();
        let v = &run.v;
        let ask = self.run_with(a, rules, &self.p, Mode::Ask);
        if let Err(e) = nx(&ask.json) {
            out.push(format!("NX of the Ask verdict: {e}"));
        }
        if (v.decision == Decision::Deny) != (ask.v.decision == Decision::Deny)
            && !s2f_remote(v, &ask.v)
        {
            out.push(format!("DP (Ask gives {:?})", ask.v.decision));
        }
        out.extend(evs(v, &ask.v, rules));
        let may = v.decision == Decision::Judge || (v.decision == Decision::Ask && !v.hard_stop);
        let want_offer = may && ask.v.offer.is_some();
        if want_offer != v.offer.is_some() {
            out.push(format!(
                "OPA (Ask offer {:?}, Auto offer {:?})",
                ask.v.offer, v.offer
            ));
        }
        if let Some(offer) = &v.offer {
            let expected = match (a, &v.shell) {
                (Action::Shell { .. }, Some(s)) => s.commands.first().map(|c| RulePattern::Shell {
                    command: c.words[0].clone(),
                    args: c.words[1..].to_vec(),
                    exact: true,
                }),
                _ => ask.v.offer.as_ref().map(|o| o.pattern.clone()),
            };
            if expected.as_ref() != Some(&offer.pattern) {
                out.push(format!("OPA draft {offer:?}, expected {expected:?}"));
            }
            out.extend(self.ora(a, rules, run, offer.clone()));
        }
        for p in [P::None, P::T, P::F] {
            let other = self.run_with(a, rules, &p, Mode::Auto);
            if other.json.get("shell") != run.json.get("shell") {
                out.push(format!("PI ({p:?} changes the shell report)"));
            }
        }
        out
    }

    /// ORA: the offer added gives the same Auto verdict with its id in evidence (O4's read goes to the judge), and an allow in Ask.
    fn ora(
        &self,
        a: &Action,
        rules: &RuleSet,
        run: &Run,
        offer: svapna_policy::RuleDraft,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let rid = new_id();
        let file = !matches!(a, Action::Shell { .. });
        let with = rules.with(offer.into_rule(rid.clone()));
        let auto = self.run_with(a, &with, &self.p, Mode::Auto);
        let mut ev = run.v.evidence.clone();
        ev.push(rid.clone());
        let (want_decision, want_kinds) = if file {
            (Decision::Judge, vec![ReasonKind::AutoJudge])
        } else {
            (run.v.decision, kinds(&run.v))
        };
        if auto.v.decision != want_decision
            || auto.v.hard_stop != run.v.hard_stop
            || kinds(&auto.v) != want_kinds
            || auto.v.evidence != ev
        {
            out.push(format!(
                "ORA in Auto: {:?} {:?} ev {:?}",
                auto.v.decision,
                kinds(&auto.v),
                auto.v.evidence
            ));
        }
        let ask = self.run_with(a, &with, &self.p, Mode::Ask);
        let allowed = ask.v.decision == Decision::Allow
            && ask.v.reasons.iter().any(|r| {
                r.kind == ReasonKind::UserAllow && r.rule_id.as_deref() == Some(rid.as_str())
            });
        if !allowed {
            out.push(format!("ORA in Ask: {:?}", ask.v.decision));
        }
        out
    }
}

/// EVS: evidence ids distinct, valid user allow rules, in rule-set order, and covering every Ask `userAllow` id.
fn evs(v: &Verdict, ask: &Verdict, rules: &RuleSet) -> Vec<String> {
    let mut out = Vec::new();
    let invalid: Vec<&svapna_policy::Rule> = rules.invalid().iter().map(|r| &r.rule).collect();
    let mut seen_ids: HashSet<&str> = HashSet::new();
    let mut order: Vec<&str> = Vec::new();
    for r in rules.rules() {
        let first = seen_ids.insert(r.id.as_str());
        if first && r.verdict == Decision::Allow && !invalid.contains(&r) {
            order.push(r.id.as_str());
        }
    }
    let mut last = None;
    let mut seen = HashSet::new();
    for e in &v.evidence {
        let pos = order.iter().position(|o| o == e);
        if e.starts_with("builtin:") || pos.is_none() || !seen.insert(e) {
            out.push(format!(
                "EVS {e} is not a valid user allow rule, or repeats"
            ));
        }
        if pos.is_some() && pos < last {
            out.push("EVS out of rule-set order".to_owned());
        }
        last = pos.max(last);
    }
    let exception = fully_parsed(v) == Some(false) && fully_parsed(ask) == Some(true);
    if !exception {
        for r in ask
            .reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::UserAllow)
        {
            if let Some(i) = &r.rule_id
                && !v.evidence.contains(i)
            {
                out.push(format!("EVS: Ask's userAllow {i} is not in evidence"));
            }
        }
    }
    out
}

/// A rule alias of the document.
fn alias(a: &str) -> String {
    let full = match a {
        "sd" => "shell-default",
        "ri" => "read-inside",
        "ro" => "read-outside",
        "wi" => "write-inside",
        "wo" => "write-outside",
        "opa" => "outside-path-ask",
        "gpa" => "git-path-ask",
        "hl" => "hard-link",
        "sha" => "svapna-home-ask",
        "sf" => "secret-files",
        other => other,
    };
    format!("builtin:{full}")
}

/// One reason in the document's notation: `kind[/alias][:label][^decision][@path]`.
#[derive(Debug)]
struct Want {
    kind: String,
    rule: Option<String>,
    decision: Option<String>,
    path: Option<String>,
}

fn want(item: &str) -> Want {
    let (head, path) = match item.split_once('@') {
        Some((h, p)) => (h, Some(p.to_owned())),
        None => (item, None),
    };
    let (head, decision) = match head.split_once('^') {
        Some((h, d)) => (h, Some(d.to_owned())),
        None => (head, None),
    };
    let (head, label) = match head.split_once(':') {
        Some((h, l)) => (h, Some(id(l))),
        None => (head, None),
    };
    let (kind, rule) = match head.split_once('/') {
        Some((k, a)) => (k.to_owned(), Some(alias(a))),
        None => (head.to_owned(), None),
    };
    Want {
        kind,
        rule: label.or(rule),
        decision,
        path,
    }
}

fn kind_name(k: ReasonKind) -> String {
    serde_json::to_value(k)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn decision_name(d: Decision) -> String {
    serde_json::to_value(d)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn fits(r: &Reason, w: &Want, ctx: &Context) -> bool {
    kind_name(r.kind) == w.kind
        && w.rule
            .as_ref()
            .is_none_or(|x| r.rule_id.as_ref() == Some(x))
        && w.decision
            .as_ref()
            .is_none_or(|d| decision_name(r.decision) == *d)
        && w.path
            .as_ref()
            .is_none_or(|p| r.path.as_ref().is_some_and(|got| same_text(got, p, ctx)))
}

/// Splits at `sep` outside brackets and braces.
fn split_top<'a>(text: &'a str, sep: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && text[i..].starts_with(sep) {
            out.push(&text[start..i]);
            i += sep.len();
            start = i;
            continue;
        }
        i += 1;
    }
    out.push(&text[start..]);
    out.into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The inside of `name[…]` or `name{…}`.
fn inner<'a>(clause: &'a str, name: &str) -> Option<&'a str> {
    let rest = clause.strip_prefix(name)?;
    rest.strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .or_else(|| rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')))
}

fn list(text: &str) -> Vec<&str> {
    split_top(text, ", ")
}

fn same_list(got: &[String], want: &[&str], ctx: &Context) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(g, w)| same_text(g, w, ctx))
}

/// Checks one expectation in the document's notation; returns the problems.
pub fn expectation(run: &Run, ctx: &Context, spec: &str, mode: Mode) -> Vec<String> {
    let v = &run.v;
    let mut out = Vec::new();
    let mut ev_checked = false;
    let commands: Vec<_> = v.shell.iter().flat_map(|s| s.commands.clone()).collect();
    for clause in split_top(spec, "; ") {
        let head = clause.split('[').next().unwrap_or(clause);
        let decision = match head {
            "ALLOW" | "allow" => Some((Decision::Allow, false)),
            "JUDGE" => Some((Decision::Judge, false)),
            "ASK" | "ask" => Some((Decision::Ask, false)),
            "ASK-HS" => Some((Decision::Ask, true)),
            "DENY" | "deny" => Some((Decision::Deny, false)),
            _ => None,
        };
        if let Some((d, hs)) = decision {
            if v.decision != d {
                out.push(format!("decision {:?}, expected {head}", v.decision));
            }
            if v.hard_stop != hs {
                out.push(format!("hardStop {}, expected {hs}", v.hard_stop));
            }
            if let Some(body) = clause
                .strip_prefix(head)
                .and_then(|b| b.strip_prefix('['))
                .and_then(|b| b.strip_suffix(']'))
            {
                out.extend(reasons(v, ctx, body));
                if body.contains("outsideWorkspace") && fully_parsed(v) == Some(false) {
                    out.push(
                        "T-A1-01 [S]: an outsideWorkspace row must be fully parsed".to_owned(),
                    );
                }
            }
            continue;
        }
        if let Some(n) = clause.strip_prefix("AJ(").and_then(|c| c.strip_suffix(')')) {
            let n: usize = n.parse().expect("AJ count");
            let got = v
                .reasons
                .iter()
                .filter(|r| {
                    r.kind == ReasonKind::AutoJudge
                        && r.rule_id.as_deref() == Some("builtin:shell-default")
                })
                .count();
            if got != n {
                out.push(format!("AJ({got}), expected AJ({n})"));
            }
        } else if let Some(n) = clause.strip_prefix("total=") {
            if v.reasons.len().to_string() != n {
                out.push(format!("{} reasons, expected {n}", v.reasons.len()));
            }
        } else if clause == "ev?" {
            ev_checked = true;
        } else if let Some(body) = inner(clause, "ev") {
            ev_checked = true;
            let want: Vec<String> = list(body).iter().map(|l| id(l)).collect();
            if v.evidence != want {
                out.push(format!("evidence {:?}, expected {want:?}", v.evidence));
            }
        } else if let Some(o) = clause.strip_prefix("offer:") {
            out.extend(offer(v, o));
        } else if let Some(body) = inner(clause, "calls") {
            let want: HashSet<String> = list(body).iter().map(|p| lower(&expand(p, ctx))).collect();
            let got: HashSet<String> = run.kp_calls.iter().map(|p| lower(p)).collect();
            if got != want {
                out.push(format!("calls {:?}, expected {want:?}", run.kp_calls));
            }
        } else if clause == "fp" || clause == "nfp" {
            let want = clause == "fp";
            if fully_parsed(v) != Some(want) {
                out.push(format!(
                    "fullyParsed {:?}, expected {want}",
                    fully_parsed(v)
                ));
            }
        } else if let Some(c) = clause.strip_prefix("cause:") {
            let has = v.shell.iter().flat_map(|s| &s.issues).any(|i| {
                serde_json::to_value(i.cause)
                    .ok()
                    .and_then(|x| x.as_str().map(str::to_owned))
                    .as_deref()
                    == Some(c)
            });
            if !has {
                out.push(format!("no issue with cause {c}"));
            }
        } else if let Some(item) = clause.strip_prefix("no:") {
            let w = want(item);
            if v.reasons.iter().any(|r| fits(r, &w, ctx)) {
                out.push(format!("has a reason {item}"));
            }
        } else if let Some(item) = clause.strip_prefix("has:") {
            let w = want(item);
            if !v.reasons.iter().any(|r| fits(r, &w, ctx)) {
                out.push(format!("no reason {item}"));
            }
        } else if let Some(rest) = clause.strip_prefix("n:") {
            let (item, n) = rest.rsplit_once('=').expect("n:item=count");
            let w = want(item);
            let got = v.reasons.iter().filter(|r| fits(r, &w, ctx)).count();
            if got.to_string() != n {
                out.push(format!("{got} reasons {item}, expected {n}"));
            }
        } else if let Some(body) = inner(clause, "order") {
            let wants: Vec<Want> = list(body).iter().map(|i| want(i)).collect();
            let mut at = 0;
            for w in &wants {
                let Some(p) = v.reasons[at..].iter().position(|r| fits(r, w, ctx)) else {
                    out.push(format!("reasons not in the order {body}"));
                    break;
                };
                at += p + 1;
            }
        } else {
            out.extend(report_clause(&commands, ctx, clause));
        }
    }
    if mode == Mode::Auto && !ev_checked && !v.evidence.is_empty() {
        out.push(format!("evidence {:?}, expected none", v.evidence));
    }
    out
}

fn reasons(v: &Verdict, ctx: &Context, body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (exact, body) = match body
        .strip_prefix("exactly[")
        .and_then(|b| b.strip_suffix(']'))
    {
        Some(b) => (true, b),
        None => (false, body),
    };
    let wants: Vec<Want> = list(body).iter().map(|i| want(i)).collect();
    let mut used = vec![false; v.reasons.len()];
    for w in &wants {
        let hit = v
            .reasons
            .iter()
            .enumerate()
            .find(|(i, r)| !used[*i] && fits(r, w, ctx));
        match hit {
            Some((i, _)) => used[i] = true,
            None => out.push(format!("no reason {w:?}")),
        }
    }
    if exact && used.iter().any(|u| !u) {
        out.push("more reasons than exactly[…] lists".to_owned());
    }
    out
}

fn offer(v: &Verdict, text: &str) -> Vec<String> {
    if text == "none" {
        return if v.offer.is_some() {
            vec![format!("offer {:?}, expected none", v.offer)]
        } else {
            Vec::new()
        };
    }
    let rule = parse_rule(text, 0).expect("an offer rule");
    match &v.offer {
        Some(o) if o.class == rule.class && o.pattern == rule.pattern => Vec::new(),
        other => vec![format!("offer {other:?}, expected {text}")],
    }
}

/// `pa[…]`, `wt[…]`, `rt[…]`, `rfs[…]`, `rf=…`, `norf`, `norfs`, optionally on one command (`c1.rfs[…]`).
fn report_clause(
    commands: &[svapna_policy::CommandReport],
    ctx: &Context,
    clause: &str,
) -> Vec<String> {
    let (picked, clause): (Vec<&svapna_policy::CommandReport>, &str) = match clause
        .strip_prefix('c')
        .and_then(|c| c.split_once('.'))
        .and_then(|(n, rest)| n.parse::<usize>().ok().map(|n| (n, rest)))
    {
        Some((n, rest)) => (commands.get(n).into_iter().collect(), rest),
        None => (commands.iter().collect(), clause),
    };
    let field = |f: &dyn Fn(&svapna_policy::CommandReport) -> Vec<String>| -> Vec<String> {
        picked.iter().flat_map(|c| f(c)).collect()
    };
    let check = |name: &str, got: Vec<String>, body: &str| -> Vec<String> {
        let want = list(body);
        if same_list(&got, &want, ctx) {
            Vec::new()
        } else {
            vec![format!("{name} {got:?}, expected {want:?}")]
        }
    };
    if let Some(b) = inner(clause, "pa") {
        check("pa", field(&|c| c.path_arguments.clone()), b)
    } else if let Some(b) = inner(clause, "wt") {
        check("wt", field(&|c| c.write_targets.clone()), b)
    } else if let Some(b) = inner(clause, "rt") {
        check("rt", field(&|c| c.read_targets.clone()), b)
    } else if let Some(b) = inner(clause, "rfs") {
        check("rfs", field(&|c| c.run_files.clone()), b)
    } else if let Some(p) = clause.strip_prefix("rf=") {
        check(
            "rf",
            field(&|c| c.runs_file.clone().into_iter().collect()),
            p,
        )
    } else if clause == "norf" {
        check(
            "rf",
            field(&|c| c.runs_file.clone().into_iter().collect()),
            "",
        )
    } else if clause == "norfs" {
        check("rfs", field(&|c| c.run_files.clone()), "")
    } else {
        vec![format!("unknown clause {clause:?}")]
    }
}

/// Collects failing rows so one test reports every one.
#[derive(Default)]
pub struct Rows {
    fails: Vec<String>,
    pub count: usize,
}

impl Rows {
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks one row; returns its run when it passed.
    pub fn row(&mut self, s: &S, text: &str, expect: &str) -> Option<Run> {
        self.count += 1;
        match s.check(text, expect) {
            Ok(run) => Some(run),
            Err(problems) => {
                let got = s.raw(text);
                self.fails.push(format!(
                    "{text:?} [{} {:?} {:?} {:?} rules {:?}] expected {expect:?}: {}\n    got {}",
                    s.ctx,
                    s.fs,
                    s.mode,
                    s.p,
                    s.rules,
                    problems.join("; "),
                    serde_json::to_string(&got.v).unwrap_or_default()
                ));
                None
            }
        }
    }

    /// Checks many actions against one expectation.
    pub fn rows(&mut self, s: &S, texts: &[&str], expect: &str) {
        for t in texts {
            self.row(s, t, expect);
        }
    }

    pub fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    pub fn done(self) {
        assert!(
            self.fails.is_empty(),
            "{} of {} row(s) failed:\n{}",
            self.fails.len(),
            self.count,
            self.fails.join("\n")
        );
    }
}

/// S2f (Paril, 11 Dec): an Auto deny whose deny reasons are all `refusedPath` where Ask denies nothing, a remote link under a script word Ask doesn't resolve.
pub fn s2f_remote(v: &Verdict, ask: &Verdict) -> bool {
    let deny = |r: &&svapna_policy::Reason| r.decision == Decision::Deny;
    v.decision == Decision::Deny
        && ask.decision != Decision::Deny
        && v.reasons
            .iter()
            .filter(deny)
            .all(|r| r.kind == ReasonKind::RefusedPath)
}

/// Whether an issue of this cause is in the verdict.
pub fn has_cause(v: &Verdict, cause: ParseCause) -> bool {
    v.shell
        .iter()
        .flat_map(|s| &s.issues)
        .any(|i| i.cause == cause)
}
