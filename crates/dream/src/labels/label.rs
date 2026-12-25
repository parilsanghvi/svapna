//! The label table (D2 LA).

use std::collections::BTreeSet;
use std::time::SystemTime;

use super::facts::{End, Gate, TaskFacts};
use crate::change::{CorrectedBy, Label};

/// What the records say of one task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Its label.
    pub label: Label,
    /// Its failed gate runs (LA4).
    pub failed_runs: u32,
    /// Whether it may have weakened its own checks (LA6).
    pub weakened: bool,
}

/// The first line of the table that fits, by the records from before `closes` (LA1).
#[must_use]
pub fn label(task: &TaskFacts, corrections: &BTreeSet<CorrectedBy>, closes: SystemTime) -> Outcome {
    let has_gate = !matches!(task.end, End::Discarded | End::ChatDeleted);
    let label = line(task, corrections, closes);
    let all_kept = task.all_kept.is_some_and(|at| at < closes);
    Outcome {
        label: if all_kept {
            without_reward(label)
        } else {
            label
        },
        failed_runs: if has_gate { task.gate.failed_runs } else { 0 },
        weakened: has_gate && task.gate.weakening.unwrap_or(task.commit),
    }
}

/// The label when nothing may be earned; the others stay (LA8, W5).
pub(super) fn without_reward(label: Label) -> Label {
    match label {
        Label::PassedFirst | Label::PassedAfterRetry | Label::ReviewedClean => Label::NoSignal,
        _ => label,
    }
}

fn line(task: &TaskFacts, corrections: &BTreeSet<CorrectedBy>, closes: SystemTime) -> Label {
    match task.end {
        End::Discarded => return Label::Discarded,
        End::Abandoned | End::ChatDeleted => return Label::Abandoned,
        End::Agent | End::User | End::Other => {}
    }
    if !corrections.is_empty() {
        return Label::Corrected;
    }
    let answer = task.reviews.iter().rfind(|review| review.at < closes);
    if answer.is_some_and(|review| review.kept) {
        return Label::NoSignal;
    }
    let taken = answer.is_some() && task.brought.iter().any(|at| *at < closes);
    match task.end {
        End::Agent if passed_a_check(&task.gate) && task.gate.failed_runs == 0 => {
            Label::PassedFirst
        }
        End::Agent if passed_a_check(&task.gate) => Label::PassedAfterRetry,
        End::User if ends_failed(&task.gate) => Label::Failed,
        End::Agent if taken && !task.gate.runs.iter().any(|run| run.configured) => {
            Label::ReviewedClean
        }
        _ => Label::NoSignal,
    }
}

/// Whether the closing run passed and had a layer 3 or 4 check that did (LA2).
fn passed_a_check(gate: &Gate) -> bool {
    let closing = gate.runs.last();
    closing.is_some_and(|run| run.passed == Some(true) && run.checked)
}

/// Whether a run failed and none passed after it (LA1 line 7).
fn ends_failed(gate: &Gate) -> bool {
    let last = gate.runs.iter().rev().find_map(|run| run.passed);
    gate.failed_runs > 0 && last != Some(true)
}
