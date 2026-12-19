//! A task's gate runs, rebuilt from the chat's records and updated on each append (R5), and what a close records of them (D5, P2).

use serde_json::{Map, Value, json};
use svapna_policy::GuardResult;
use svapna_protocol::{Escalation, GateChange, GateFailed, GateLayer, GateResult, TaskGate};

use super::surface::surface_wire;

const CONFIG_HASH: &str = "configHash";
const GATE_RETRIES: &str = "gateRetries";
const ESCALATION: &str = "escalation";
const STARTED_AT: &str = "startedAt";

/// The stored-only fields of a `gateStarted` record (D2, and D5's `startedAt`).
pub(crate) const STARTED_FIELDS: [&str; 4] = [CONFIG_HASH, GATE_RETRIES, ESCALATION, STARTED_AT];

pub(crate) fn started_fields(
    config_hash: Option<&str>,
    retries: i64,
    escalation: Escalation,
    at: &str,
) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(CONFIG_HASH.to_owned(), json!(config_hash));
    out.insert(GATE_RETRIES.to_owned(), json!(retries));
    out.insert(ESCALATION.to_owned(), json!(escalation));
    out.insert(STARTED_AT.to_owned(), json!(at));
    out
}

/// How a run ended (D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateEnd {
    /// The result.
    pub result: GateResult,
    /// The layers that started.
    pub layers: Vec<GateLayer>,
    /// What failed.
    pub failed: Option<GateFailed>,
}

impl GateEnd {
    /// The end a `gateFinished` record holds.
    #[must_use]
    pub fn of(record: &Map<String, Value>) -> Option<Self> {
        let field = |key: &str| record.get(key).cloned();
        Some(Self {
            result: serde_json::from_value(field("result")?).ok()?,
            layers: field("layers")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
            failed: field("failed").and_then(|v| serde_json::from_value(v).ok()),
        })
    }
}

/// One gate run (D2, D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRun {
    /// Its number in the task.
    pub run: u32,
    /// When it started.
    pub started_at: Option<String>,
    /// The config's hash.
    pub config_hash: Option<String>,
    /// The config's `gateRetries`.
    pub retries: i64,
    /// The config's `escalation`.
    pub escalation: Escalation,
    /// How it ended; `None` while it runs.
    pub end: Option<GateEnd>,
}

impl GateRun {
    fn result(&self) -> Option<GateResult> {
        self.end.as_ref().map(|e| e.result)
    }
}

/// The gate runs of the chat's latest task that had one (R5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GateBook {
    task: Option<String>,
    runs: Vec<GateRun>,
}

impl GateBook {
    /// Applies one stored record.
    pub fn apply(&mut self, record: &Map<String, Value>) {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let Some(run) = record
            .get("run")
            .and_then(Value::as_u64)
            .and_then(|r| u32::try_from(r).ok())
        else {
            return;
        };
        match text("type") {
            Some("gateStarted") => {
                if self.task.as_deref() != text("taskId") {
                    self.task = text("taskId").map(str::to_owned);
                    self.runs.clear();
                }
                self.runs.push(GateRun {
                    run,
                    started_at: text(STARTED_AT).map(str::to_owned),
                    config_hash: text(CONFIG_HASH).map(str::to_owned),
                    retries: record
                        .get(GATE_RETRIES)
                        .and_then(Value::as_i64)
                        .unwrap_or(svapna_protocol::DEFAULT_GATE_RETRIES),
                    escalation: record
                        .get(ESCALATION)
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default(),
                    end: None,
                });
            }
            Some("gateFinished") if self.task.as_deref() == text("taskId") => {
                if let Some(open) = self.runs.iter_mut().rev().find(|r| r.run == run) {
                    open.end = GateEnd::of(record);
                }
            }
            _ => {}
        }
    }

    /// The task's runs, oldest first.
    #[must_use]
    pub fn runs(&self, task_id: &str) -> &[GateRun] {
        if self.task.as_deref() == Some(task_id) {
            &self.runs
        } else {
            &[]
        }
    }

    /// The number the task's next run gets (D2).
    #[must_use]
    pub fn next_run(&self, task_id: &str) -> u32 {
        self.runs(task_id)
            .iter()
            .map(|r| r.run)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    /// The task's failed runs (E1).
    #[must_use]
    pub fn failed_runs(&self, task_id: &str) -> u32 {
        let failed = self
            .runs(task_id)
            .iter()
            .filter(|r| r.result() == Some(GateResult::Failed))
            .count();
        u32::try_from(failed).unwrap_or(u32::MAX)
    }

    /// The failed runs the task may send back, from its latest run's knobs (E2).
    #[must_use]
    pub fn allowance(&self, task_id: &str) -> Option<i64> {
        self.runs(task_id).last().map(|r| r.retries)
    }
}

/// The passed run a close commits (T5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GatePass {
    /// Its number.
    pub run: u32,
    /// T3's paths.
    pub changed_by_checks: Vec<GateChange>,
    /// The guard's answer (W1).
    pub guard: Option<GuardResult>,
    /// Whether the start commit had test files (W4).
    pub test_files_at_start: Option<bool>,
}

/// P2: `taskFinished.gate`, for a close on `pass` or a task with a failed run; a passed run that didn't close the task is left out.
#[must_use]
pub fn task_gate(book: &GateBook, task_id: &str, pass: Option<&GatePass>) -> Option<TaskGate> {
    let mut newest = book.runs(task_id).iter().rev();
    let failed_runs = book.failed_runs(task_id);
    let last = match pass {
        Some(pass) => newest.find(|r| r.run == pass.run),
        None => newest.find(|r| r.result() == Some(GateResult::Failed)),
    }?;
    let end = last.end.as_ref()?;
    Some(TaskGate {
        runs: failed_runs.saturating_add(u32::from(pass.is_some())),
        failed_runs,
        last: end.result,
        layers: end.layers.clone(),
        changed_by_checks: pass.map_or_default(|p| p.changed_by_checks.clone()),
        surface: pass.and_then(|p| p.guard.as_ref()).map(surface_wire),
    })
}

/// D5: the `finished` mirror's `gate`; `{ ran: false }` for a task with no gate run (D7).
#[must_use]
pub fn mirror(book: &GateBook, task_id: &str, pass: Option<&GatePass>) -> Value {
    let runs = book.runs(task_id);
    if runs.is_empty() {
        return json!({ "ran": false });
    }
    let ran = runs
        .iter()
        .any(|r| matches!(r.result(), Some(GateResult::Passed | GateResult::Failed)));
    let ended: Vec<Value> = runs
        .iter()
        .filter_map(|r| {
            let end = r.end.as_ref()?;
            let mut run = json!({
                "run": r.run,
                "result": end.result,
                "startedAt": r.started_at,
                "layers": end.layers,
            });
            if let Some(failed) = &end.failed {
                run["failed"] = json!(failed);
            }
            Some(run)
        })
        .collect();
    let surface = pass.and_then(|p| p.guard.as_ref()).map(|g| {
        let wire = surface_wire(g);
        json!({
            "flag": wire.flag,
            "raisesFloor": g.raises_floor,
            "causes": wire.causes,
        })
    });
    json!({
        "ran": ran,
        "runs": ended,
        "failedRuns": book.failed_runs(task_id),
        "allowance": book.allowance(task_id),
        "changedByChecks": pass.map_or_default(|p| p.changed_by_checks.clone()),
        "surface": surface,
        "testFilesAtStart": pass.and_then(|p| p.test_files_at_start),
        "cardAnswers": [],
    })
}
