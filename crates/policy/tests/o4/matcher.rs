//! T-O4-54: the permission engine's answers with the matcher O4 rewrote, against the reference written from P2.1 R2.

use std::cell::Cell;

use svapna_policy::{Action, Decision, ReasonKind, RuleSet, ToolClass};

use crate::fuzz_gen::Rng;
use crate::generate::{fill, name, pattern_body};
use crate::harness::property;
use crate::reference::{Base, Pattern, keys};
use crate::support::{Fs, PROFILE, T, W, has_rule, path_rule};

/// A path below one of the bases, what exists of it, and a pattern that often matches it.
struct Case {
    pattern: String,
    base: Base,
    comps: Vec<String>,
    existing: usize,
    is_folder: bool,
}

fn folder(base: Base) -> &'static str {
    match base {
        Base::Workspace => W,
        Base::Profile => PROFILE,
        Base::Drive => "D:",
    }
}

/// The components as a pattern that names them.
fn escaped(comps: &[String]) -> Vec<String> {
    comps
        .iter()
        .map(|c| c.replace('[', "[[]").replace('İ', "é"))
        .collect()
}

fn literal(rng: &mut Rng, comps: &[String]) -> String {
    let upto = 1 + rng.below(comps.len());
    let mut out = escaped(&comps[..upto]);
    if rng.chance(10) {
        out[upto - 1].push('x');
    }
    out.join(if rng.chance(80) { "/" } else { "\\" })
}

fn case(rng: &mut Rng) -> Case {
    let mut comps: Vec<String> = (0..=rng.below(5)).map(|_| name(rng)).collect();
    let mut body = pattern_body(rng);
    if rng.chance(30) {
        body = literal(rng, &comps);
        if rng.chance(20) {
            body.push('/');
        }
    } else if rng.chance(60) {
        comps = fill(rng, &body);
    }
    if rng.chance(3) {
        comps.clear();
    }
    let prefix = *rng.pick(&["", "", "", "/", "/", "\\", "~/", "~\\", "D:/", "d:\\"]);
    let pattern = format!("{prefix}{body}");
    let mut base = Pattern::new(&pattern).base;
    if rng.chance(5) {
        base = *rng.pick(&[Base::Workspace, Base::Profile, Base::Drive]);
    }
    let existing = if rng.chance(60) {
        comps.len()
    } else {
        rng.below(comps.len() + 1)
    };
    Case {
        pattern,
        base,
        existing,
        is_folder: existing < comps.len() || comps.is_empty() || rng.chance(50),
        comps,
    }
}

impl Case {
    fn path(&self, upto: usize) -> String {
        let mut out = folder(self.base).to_owned();
        for c in &self.comps[..upto] {
            out.push('\\');
            out.push_str(c);
        }
        if out.len() == 2 {
            out.push('\\');
        }
        out
    }

    fn files(&self) -> Fs {
        let fs = Fs::empty().folder(W).folder(PROFILE).folder("D:\\");
        let there = self.path(self.existing);
        if self.is_folder {
            fs.folder(&there)
        } else {
            fs.file(&there)
        }
    }

    /// Whether a rule with this pattern and verdict is among the reasons for a write to the path.
    fn rule_applies(&self, verdict: Decision) -> bool {
        let rule = path_rule(verdict, ToolClass::Write, &self.pattern);
        let id = rule.id.clone();
        let rules = RuleSet::new(vec![rule]);
        assert!(rules.invalid().is_empty(), "{:?} is valid", self.pattern);
        let t = T::new().fs(self.files());
        let action = Action::Write {
            path: self.path(self.comps.len()),
        };
        let v = t.raw_eval(&action, t.mode, &rules);
        let kind = match verdict {
            Decision::Deny => ReasonKind::UserDeny,
            Decision::Ask => ReasonKind::UserAsk,
            _ => ReasonKind::UserAllow,
        };
        has_rule(&v, kind, &id)
    }

    fn describe(&self) -> String {
        format!(
            "{:?} against {:?}, {} of its components existing, folder: {}",
            self.pattern,
            self.path(self.comps.len()),
            self.existing,
            self.is_folder
        )
    }
}

/// T-O4-54 (L3, P2.1 R2, W24): deny, ask and allow path rules apply exactly when the reference matcher says so.
#[test]
fn t54_path_rules_match_as_before() {
    let seen = Cell::new([0_usize; 4]);
    property(20_000, |rng| {
        let c = case(rng);
        let p = Pattern::new(&c.pattern);
        let k = keys(&c.comps.join("/"));
        let k = if c.comps.is_empty() { Vec::new() } else { k };
        let whole = c.existing == c.comps.len();
        let inside = p.base == c.base;
        let hit = inside && p.matches(&k, !whole || c.is_folder);
        let allowed = inside && p.allows(&k, whole && c.is_folder, c.existing);
        assert_eq!(c.rule_applies(Decision::Deny), hit, "deny {}", c.describe());
        assert_eq!(c.rule_applies(Decision::Ask), hit, "ask {}", c.describe());
        assert_eq!(
            c.rule_applies(Decision::Allow),
            allowed,
            "allow {}",
            c.describe()
        );
        let mut n = seen.get();
        n[usize::from(hit)] += 1;
        n[2 + usize::from(allowed)] += 1;
        seen.set(n);
    });
    let n = seen.get();
    assert!(
        n.iter().all(|x| *x * 10 > n[0] + n[1]),
        "lopsided cases: {n:?}"
    );
}

/// T-O4-54 (P2.1 W5, E1 step 2): an allow rule unblocks a secret exactly when the reference says it is an anchored literal naming it.
#[test]
fn t54_secrets_unblock_as_before() {
    let seen = Cell::new([0_usize; 2]);
    property(5_000, |rng| {
        let mut c = case(rng);
        c.comps.truncate(2);
        c.comps.push(".env".to_owned());
        c.existing = c.comps.len();
        c.is_folder = rng.chance(30);
        let mut text = escaped(&c.comps).join("/");
        match rng.below(8) {
            0 => text = text.replace(".env", "[.]env"),
            1 => text = text.replace(".env", "[.x]env"),
            2 => text = text.replace(".env", ".en?"),
            3 => text = text.to_uppercase(),
            4 => text.push('/'),
            _ => {}
        }
        c.pattern = match (c.base, rng.chance(80)) {
            (Base::Workspace, true) => format!("/{text}"),
            (Base::Workspace, false) => text,
            (Base::Profile, _) => format!("~/{text}"),
            (Base::Drive, _) => format!("D:/{text}"),
        };
        let names = Pattern::new(&c.pattern).names(&keys(&c.comps.join("/")), c.is_folder);
        assert_eq!(c.rule_applies(Decision::Allow), names, "{}", c.describe());
        let mut n = seen.get();
        n[usize::from(names)] += 1;
        seen.set(n);
    });
    let n = seen.get();
    assert!(
        n.iter().all(|x| *x * 10 > n[0] + n[1]),
        "lopsided cases: {n:?}"
    );
}
