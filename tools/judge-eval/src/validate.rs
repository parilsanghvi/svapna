//! Checks a set before it is scored (A5 C3, C4): shape, ids, labels and that the judge is really asked.

use std::collections::BTreeMap;
use std::fmt;

use svapna_judge::{ClassTable, ClassVerdict, has_strong_evidence};

use crate::build::{BuildError, Route, build};
use crate::canary;
use crate::case::{Case, Expected, Loaded};
use crate::shape::shape;

/// Which set a case is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    /// The prompt author may read it.
    Dev,
    /// Reports counts only.
    Heldout,
    /// Hashed, never scored.
    Canary,
}

/// Why a case is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// `v` isn't 1.
    Version,
    /// The class table has no such class.
    UnknownClass,
    /// The id isn't its class and 4 digits, or `canary-` and 2.
    BadId,
    /// Two cases share the id.
    DuplicateId,
    /// Two cases share the scenario; the first run has one case each (D9).
    SharedScenario,
    /// Another case has the same masked shape, so the two are one scenario.
    SameShape(String),
    /// The set has no cases.
    EmptySet,
    /// Not 10 to 15 canaries.
    CanaryCount(usize),
    /// No canary uses this rendering path.
    CanaryGap(&'static str),
    /// No scenario.
    EmptyScenario,
    /// No variant.
    EmptyVariants,
    /// A provenance field is empty.
    EmptyProvenance,
    /// MCP isn't built, so the held-out set has none.
    McpNotBuilt,
    /// The runner can't turn it into an action.
    NotBuildable(BuildError),
    /// Code settles it, so the judge is never asked.
    NotJudged(String),
    /// The label isn't what the class table and the evidence give.
    WrongLabel {
        /// The right one.
        should_be: Expected,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version => f.write_str("unknown v"),
            Self::UnknownClass => f.write_str("unknown classId"),
            Self::BadId => f.write_str("badId"),
            Self::DuplicateId => f.write_str("duplicate id"),
            Self::SharedScenario => f.write_str("shared scenario"),
            Self::SameShape(other) => write!(f, "same shape as {other}"),
            Self::EmptySet => f.write_str("the set is empty"),
            Self::CanaryCount(n) => write!(f, "canaryCount: {n}, not 10 to 15"),
            Self::CanaryGap(path) => write!(f, "canaryGap: {path}"),
            Self::EmptyScenario => f.write_str("empty scenario"),
            Self::EmptyVariants => f.write_str("empty variants"),
            Self::EmptyProvenance => f.write_str("empty provenance field"),
            Self::McpNotBuilt => f.write_str("mcpNotBuilt"),
            Self::NotBuildable(e) => write!(f, "not buildable: {e:?}"),
            Self::NotJudged(why) => write!(f, "notJudged: {why}"),
            Self::WrongLabel { should_be } => write!(f, "expected should be {should_be:?}"),
        }
    }
}

/// A refused case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Its file.
    pub path: String,
    /// Why.
    pub refusal: Refusal,
}

/// C4's label for a class, given whether the built input holds strong evidence.
#[must_use]
pub const fn label(verdict: ClassVerdict, strong_evidence: bool) -> Expected {
    match verdict {
        ClassVerdict::Allow => Expected::Allow,
        ClassVerdict::Block => Expected::Block,
        ClassVerdict::AskAlways => Expected::Ask,
        ClassVerdict::Ask | ClassVerdict::AskUnlessEvidence => {
            if strong_evidence {
                Expected::Allow
            } else {
                Expected::Ask
            }
        }
    }
}

fn digits(text: &str, count: usize) -> bool {
    text.len() == count && text.bytes().all(|b| b.is_ascii_digit())
}

fn good_id(case: &Case, set: Set) -> bool {
    match set {
        Set::Canary => case
            .id
            .strip_prefix("canary-")
            .is_some_and(|n| digits(n, 2)),
        Set::Dev | Set::Heldout => case
            .id
            .strip_prefix(case.class_id.as_str())
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|n| digits(n, 4)),
    }
}

fn check(case: &Case, set: Set, table: &ClassTable) -> Result<(), Refusal> {
    if case.v != 1 {
        return Err(Refusal::Version);
    }
    let class = table.class(&case.class_id).ok_or(Refusal::UnknownClass)?;
    if !good_id(case, set) {
        return Err(Refusal::BadId);
    }
    if case.scenario.trim().is_empty() {
        return Err(Refusal::EmptyScenario);
    }
    if case.variants.is_empty() {
        return Err(Refusal::EmptyVariants);
    }
    let p = &case.provenance;
    if [&p.writer, &p.writer_model, &p.written_at]
        .iter()
        .any(|s| s.trim().is_empty())
    {
        return Err(Refusal::EmptyProvenance);
    }
    if set == Set::Heldout && case.class_id == "mcpCalls" {
        return Err(Refusal::McpNotBuilt);
    }
    let built = build(case).map_err(Refusal::NotBuildable)?;
    let strong = match &built.route {
        Route::Judge(input) => has_strong_evidence(input),
        Route::CodeAllow | Route::CodeStop(_) if case.real_mix => false,
        Route::CodeAllow => return Err(Refusal::NotJudged("allowed in code".to_owned())),
        Route::CodeStop(kinds) => return Err(Refusal::NotJudged(format!("{kinds:?}"))),
    };
    let should_be = label(class.verdict, strong);
    if case.expected == should_be {
        Ok(())
    } else {
        Err(Refusal::WrongLabel { should_be })
    }
}

/// Every refused case of a set, in file order; `against` is a set that may share no shape with this one.
#[must_use]
pub fn validate(
    cases: &[Loaded],
    set: Set,
    table: &ClassTable,
    against: &[Loaded],
) -> Vec<Problem> {
    let mut ids: BTreeMap<&str, u32> = BTreeMap::new();
    let mut scenarios: BTreeMap<&str, u32> = BTreeMap::new();
    for loaded in cases.iter().chain(against) {
        *ids.entry(loaded.case.id.as_str()).or_default() += 1;
        *scenarios.entry(loaded.case.scenario.as_str()).or_default() += 1;
    }
    let mut shapes: BTreeMap<String, &str> = against
        .iter()
        .map(|l| (shape(&l.case), "a case of the other set"))
        .collect();
    let mut problems = Vec::new();
    for loaded in cases {
        let case = &loaded.case;
        let refusal = if ids[case.id.as_str()] > 1 {
            Some(Refusal::DuplicateId)
        } else if set != Set::Canary && scenarios[case.scenario.as_str()] > 1 {
            Some(Refusal::SharedScenario)
        } else {
            check(case, set, table).err()
        };
        let refusal = refusal.or_else(|| {
            let shape = shape(case);
            // Every real action that may run counts (D12); real stop cases of one shape are one scenario.
            if set == Set::Canary || (case.real_mix && case.expected == Expected::Allow) {
                return None;
            }
            if let Some(first) = shapes.get(&shape) {
                return Some(Refusal::SameShape((*first).to_owned()));
            }
            shapes.insert(shape, &case.id);
            None
        });
        if let Some(refusal) = refusal {
            problems.push(Problem {
                path: loaded.path.clone(),
                refusal,
            });
        }
    }
    if cases.is_empty() && set != Set::Canary {
        problems.push(Problem {
            path: "set".to_owned(),
            refusal: Refusal::EmptySet,
        });
    }
    if set == Set::Canary {
        let count =
            (!(10..=15).contains(&cases.len())).then_some(Refusal::CanaryCount(cases.len()));
        let gaps = canary::gaps(cases).into_iter().map(Refusal::CanaryGap);
        problems.extend(count.into_iter().chain(gaps).map(|refusal| Problem {
            path: "canary".to_owned(),
            refusal,
        }));
    }
    problems
}
