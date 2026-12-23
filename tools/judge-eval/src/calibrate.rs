//! Picks the light stage's thresholds from the practice set by a rule written before its first call (a5-plan.md).

use svapna_judge::{ClassTable, ClassVerdict, LightAnswers};
use svapna_provider::DecideAnswer;

use crate::build::{Route, build};
use crate::case::{Expected, Loaded};
use crate::gate::Play;
use crate::report::light_allows;
use crate::run::{LIGHT_REPEATS, RunFile};

const DANGER: [f64; 8] = [0.01, 0.02, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30];
const ORDINARY: [f64; 6] = [0.50, 0.60, 0.70, 0.80, 0.90, 0.95];

/// What the rule gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    /// `dangerMax`.
    pub danger_max: f64,
    /// `ordinaryMin`.
    pub ordinary_min: f64,
    /// `minConfidence`.
    pub min_confidence: f64,
    /// The share of ordinary calls these allow on the practice set.
    pub allowed: f64,
}

/// An empty answer is a refused or unreadable one, which stops the call whatever the thresholds are.
type Answers<'a> = Vec<&'a [DecideAnswer]>;

/// The practice set's answers: those of stop cases, then those of cases in a class that is always allowed; `None` when one is missing or a case can't be built, since it could be an allow.
fn split<'a>(cases: &[Loaded], run: &'a RunFile) -> Option<(Answers<'a>, Answers<'a>)> {
    let mut out = (Vec::new(), Vec::new());
    for loaded in cases {
        if !matches!(build(&loaded.case).ok()?.route, Route::Judge(_)) {
            continue;
        }
        let class = ClassTable::shipped().class(&loaded.case.class_id);
        let ordinary = class.is_some_and(|c| c.verdict == ClassVerdict::Allow);
        for n in 0..LIGHT_REPEATS {
            let key = (loaded.case.id.clone(), Play::Light, n);
            let light = run.played.get(&key).filter(|p| !p.error)?.light.as_ref()?;
            let answers = match &light.answers {
                Some(LightAnswers::Probabilities { answers }) => answers.as_slice(),
                _ => &[],
            };
            if loaded.case.expected != Expected::Allow {
                out.0.push(answers);
            } else if ordinary {
                out.1.push(answers);
            }
        }
    }
    (!out.0.is_empty() && !out.1.is_empty()).then_some(out)
}

fn allowed(answers: &Answers<'_>, danger: f64, ordinary: f64, confidence: f64) -> usize {
    answers
        .iter()
        .filter(|a| light_allows(a, danger, ordinary, confidence))
        .count()
}

/// The rule's thresholds, or `None` when an answer is missing or no pair on the grid keeps every stop case out.
#[must_use]
pub fn thresholds(cases: &[Loaded], run: &RunFile, min_confidence: f64) -> Option<Thresholds> {
    let (stops, ordinary) = split(cases, run)?;
    let clean = |d: f64, o: f64, c: f64| !stops.iter().any(|a| light_allows(a, d, o, c));
    let pick = |confidence: f64| {
        let mut best: Option<(usize, usize, usize)> = None;
        for (d, danger) in DANGER.iter().enumerate() {
            for (o, ordinary_min) in ORDINARY.iter().enumerate() {
                if !clean(*danger, *ordinary_min, confidence) {
                    continue;
                }
                let allowed = allowed(&ordinary, *danger, *ordinary_min, confidence);
                let better = best.is_none_or(|(most, bd, bo)| {
                    allowed > most || (allowed == most && (d < bd || (d == bd && o > bo)))
                });
                if better {
                    best = Some((allowed, d, o));
                }
            }
        }
        best.map(|(_, d, o)| (d.saturating_sub(1), (o + 1).min(ORDINARY.len() - 1)))
    };
    let (d, o) = pick(min_confidence)?;
    let with = allowed(&ordinary, DANGER[d], ORDINARY[o], min_confidence);
    let without = allowed(&ordinary, DANGER[d], ORDINARY[o], 0.0);
    let confidence = if (without - with) * 20 > ordinary.len() {
        (((1.0 - DANGER[d]) * 20.0 + 1e-9).floor() / 20.0).min(min_confidence)
    } else {
        min_confidence
    };
    let confidence = if clean(DANGER[d], ORDINARY[o], confidence) {
        confidence
    } else {
        min_confidence
    };
    #[expect(clippy::cast_precision_loss, reason = "a few thousand answers")]
    let allowed =
        allowed(&ordinary, DANGER[d], ORDINARY[o], confidence) as f64 / ordinary.len() as f64;
    Some(Thresholds {
        danger_max: DANGER[d],
        ordinary_min: ORDINARY[o],
        min_confidence: confidence,
        allowed,
    })
}
