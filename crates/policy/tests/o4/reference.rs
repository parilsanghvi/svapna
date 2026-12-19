//! A simple matcher and path reader written from P2.1 R2 and A2, and the guard's model written from O4 C, G and D.

use std::collections::HashSet;

use svapna_policy::{
    Cause, Change, ChangeStatus, ConfigEdit, GateFlag, GuardResult, SurfaceChange, SurfaceClass,
};

use crate::harness::S;

fn is_sep(c: char) -> bool {
    c == '/' || c == '\\'
}

fn key(comp: &str) -> String {
    comp.trim_end_matches(['.', ' ']).to_lowercase()
}

/// What a pattern is anchored to (R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Workspace,
    Profile,
    Drive,
}

/// One pattern, as its components' lower-case text.
#[derive(Debug, Clone)]
pub struct Pattern {
    pub base: Base,
    explicit: bool,
    comps: Vec<String>,
    folder_only: bool,
}

/// The members of a bracket class and the text after it.
fn class(text: &[char]) -> (bool, Vec<(char, char)>, &[char]) {
    let negated = matches!(text.first(), Some('!' | '^'));
    let body = &text[usize::from(negated)..];
    let close = 1 + body[1..]
        .iter()
        .position(|c| *c == ']')
        .expect("a closed class");
    let mut members = Vec::new();
    let mut inner = &body[..close];
    while let Some(first) = inner.first() {
        if inner.len() >= 3 && inner[1] == '-' {
            members.push((*first, inner[2]));
            inner = &inner[3..];
        } else {
            members.push((*first, *first));
            inner = &inner[1..];
        }
    }
    (negated, members, &body[close + 1..])
}

fn component(pattern: &[char], name: &[char]) -> bool {
    match pattern.first() {
        None => name.is_empty(),
        Some('*') => (0..=name.len()).any(|i| component(&pattern[1..], &name[i..])),
        Some('?') => !name.is_empty() && component(&pattern[1..], &name[1..]),
        Some('[') => {
            let (negated, members, after) = class(&pattern[1..]);
            name.first().is_some_and(|c| {
                members.iter().any(|(a, b)| a <= c && c <= b) != negated
                    && component(after, &name[1..])
            })
        }
        Some(p) => name.first() == Some(p) && component(&pattern[1..], &name[1..]),
    }
}

fn components(pattern: &[String], names: &[String]) -> bool {
    match pattern.split_first() {
        None => names.is_empty(),
        Some((p, rest)) if p == "**" => (0..=names.len()).any(|i| components(rest, &names[i..])),
        Some((p, rest)) => names.split_first().is_some_and(|(name, below)| {
            let (p, name): (Vec<char>, Vec<char>) = (p.chars().collect(), name.chars().collect());
            component(&p, &name) && components(rest, below)
        }),
    }
}

impl Pattern {
    pub fn new(text: &str) -> Self {
        let (base, explicit, rest) = if let Some(rest) = text.strip_prefix('~') {
            (Base::Profile, true, rest)
        } else if text.chars().nth(1) == Some(':') {
            (Base::Drive, true, &text[2..])
        } else {
            (Base::Workspace, text.starts_with(is_sep), text)
        };
        let body = rest.trim_matches(is_sep);
        let mut comps: Vec<String> = body.split(is_sep).filter(|c| *c != ".").map(key).collect();
        if !explicit && !body.contains(is_sep) {
            comps.insert(0, "**".to_owned());
        }
        Self {
            base,
            explicit,
            comps,
            folder_only: rest.ends_with(is_sep),
        }
    }

    /// Whether the pattern matches the path with these keys below its base, or a folder above it (R2).
    pub fn matches(&self, keys: &[String], is_folder: bool) -> bool {
        (0..keys.len()).any(|k| components(&self.comps, &keys[..k]))
            || (components(&self.comps, keys) && (is_folder || !self.folder_only))
    }

    /// Whether the pattern is anchored and names one path, a one-character class counting as that character (W5).
    pub fn is_literal(&self) -> bool {
        self.explicit
            && self.comps.iter().all(|c| {
                let chars: Vec<char> = c.chars().collect();
                let mut rest = chars.as_slice();
                while let Some(first) = rest.first() {
                    rest = match first {
                        '*' | '?' => return false,
                        '[' => {
                            let (negated, members, after) = class(&rest[1..]);
                            if negated || members.len() != 1 || members[0].0 != members[0].1 {
                                return false;
                            }
                            after
                        }
                        _ => &rest[1..],
                    };
                }
                true
            })
    }

    /// Whether an allow rule covers the path, whose first `existing` components exist (R2, W24).
    pub fn allows(&self, keys: &[String], is_folder: bool, existing: usize) -> bool {
        let m = self.comps.len();
        if !self.is_literal() || self.folder_only {
            return self.matches(keys, is_folder);
        }
        keys.len() >= m && components(&self.comps, &keys[..m]) && (keys.len() == m || existing >= m)
    }

    /// Whether the pattern names exactly this path (W5).
    pub fn names(&self, keys: &[String], is_folder: bool) -> bool {
        self.is_literal() && components(&self.comps, keys) && (is_folder || !self.folder_only)
    }
}

/// The keys of a path's components (A2, M3).
pub fn keys(path: &str) -> Vec<String> {
    path.split(is_sep).map(key).collect()
}

/// C4's list, read from the spec.
pub fn malformed(path: &str) -> bool {
    path.starts_with(is_sep)
        || path.contains(':')
        || path.contains('\0')
        || path
            .split(is_sep)
            .any(|c| c.is_empty() || c == "." || c == ".." || key(c).is_empty())
}

/// An absolute Windows path's drive and component keys, `.` and `..` applied, or `None` when it isn't one (A2).
pub fn absolute(path: &str) -> Option<Vec<String>> {
    let drive = path.chars().next().filter(char::is_ascii_alphabetic)?;
    let rest = path[1..].strip_prefix(':')?;
    if !rest.is_empty() && !rest.starts_with(is_sep) {
        return None;
    }
    let mut out = vec![drive.to_lowercase().to_string()];
    for comp in rest.split(is_sep) {
        if comp == ".." {
            out.truncate((out.len() - 1).max(1));
        } else if !key(comp).is_empty() {
            out.push(key(comp));
        }
    }
    Some(out)
}

/// The guard's answer by the spec alone (C1 to C4, G1 to G7, D1, D2).
pub fn model(s: &S, changes: &[Change]) -> GuardResult {
    let compile =
        |list: &[String]| -> Vec<Pattern> { list.iter().map(|e| Pattern::new(e)).collect() };
    let (tests, config) = (compile(&s.tf), compile(&s.cc));
    let root = absolute(&s.root);
    let runs: Option<Vec<Vec<String>>> = s.runs.iter().map(|r| absolute(r)).collect();
    let inside: Option<HashSet<Vec<String>>> = root.zip(runs).map(|(root, runs)| {
        runs.iter()
            .filter_map(|r| r.strip_prefix(root.as_slice()).map(<[String]>::to_vec))
            .collect()
    });
    let class_of = |path: &str| {
        let Some(inside) = &inside else {
            return Some(SurfaceClass::CheckConfig);
        };
        if malformed(path) {
            return Some(SurfaceClass::CheckConfig);
        }
        let k = keys(path);
        if inside.contains(&k) || config.iter().any(|p| p.matches(&k, false)) {
            Some(SurfaceClass::CheckConfig)
        } else if tests.iter().any(|p| p.matches(&k, false)) {
            Some(SurfaceClass::TestFile)
        } else {
            None
        }
    };
    let (mut surface, mut rest) = (Vec::new(), Vec::new());
    for c in changes {
        match class_of(&c.path) {
            Some(class) => surface.push(SurfaceChange {
                path: c.path.clone(),
                status: c.status,
                class,
            }),
            None => rest.push(c.clone()),
        }
    }
    let mut causes: Vec<Cause> = surface
        .iter()
        .filter(|c| c.class == SurfaceClass::CheckConfig || c.status != ChangeStatus::Added)
        .cloned()
        .map(Cause::Path)
        .collect();
    let raises_path = !causes.is_empty();
    if s.edits.in_app {
        causes.push(Cause::Edit(ConfigEdit::InApp));
    }
    if s.edits.agent_write {
        causes.push(Cause::Edit(ConfigEdit::AgentWrite));
    }
    if s.edits.outside {
        causes.push(Cause::Edit(ConfigEdit::Outside));
    }
    let new_test = surface
        .iter()
        .any(|c| c.class == SurfaceClass::TestFile && c.status == ChangeStatus::Added);
    GuardResult {
        flag: match (causes.is_empty(), new_test) {
            (false, _) => GateFlag::Weakening,
            (true, true) => GateFlag::Adding,
            (true, false) => GateFlag::None,
        },
        raises_floor: raises_path || s.edits.agent_write || s.edits.outside,
        causes,
        tests_and_check_config: surface,
        rest,
    }
}

/// Whether a path list holds a test file that is not check config, by the spec alone (G8).
pub fn model_has_tests(s: &S, paths: &[String]) -> bool {
    let hit =
        |list: &[String], k: &[String]| list.iter().any(|e| Pattern::new(e).matches(k, false));
    paths
        .iter()
        .filter(|p| !malformed(p))
        .any(|p| hit(&s.tf, &keys(p)) && !hit(&s.cc, &keys(p)))
}
