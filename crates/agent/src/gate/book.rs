//! A task's gate runs, cards and retry allowance, rebuilt from the chat's records and updated on each append (R5), and what a close records of them (D5, P2).

use serde_json::{Map, Value, json};
use svapna_policy::GuardResult;
use svapna_protocol::{
    ChatEvent, CompletionResult, CompletionVerdict, Escalation, GateCardAnswer, GateChange,
    GateFailed, GateLayer, GateLayerKind, GateNotRunReason, GatePlan, GateResult, TaskGate,
};

use super::completion::CompletionAnswer;
use super::surface::surface_wire;

const CONFIG_HASH: &str = "configHash";
const GATE_RETRIES: &str = "gateRetries";
const ESCALATION: &str = "escalation";
const STARTED_AT: &str = "startedAt";
const ANSWERED_AT: &str = "at";
const TREE: &str = "tree";
const FILES_CHANGED: &str = "filesChanged";

/// The stored-only fields of a `gateStarted` record (D2, D5's `startedAt`, and b4 DM1's tree).
pub(crate) const STARTED_FIELDS: [&str; 6] = [
    CONFIG_HASH,
    GATE_RETRIES,
    ESCALATION,
    STARTED_AT,
    TREE,
    FILES_CHANGED,
];

/// The tree a run's checks start on, and how many files it changes (b4 DM1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldTree {
    /// The tree's id.
    pub id: String,
    /// The files that differ from the task's start.
    pub files: u32,
}

/// The stored-only field of a `gateCardAnswered` record (D5's `at`).
pub(crate) const ANSWERED_FIELDS: [&str; 1] = [ANSWERED_AT];

/// What a `gateCardAnswered` record stores besides the event.
#[must_use]
pub fn answered_fields(at: &str) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(ANSWERED_AT.to_owned(), json!(at));
    out
}

pub(crate) fn started_fields(
    config_hash: Option<&str>,
    retries: i64,
    escalation: Escalation,
    at: &str,
    tree: &HeldTree,
) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(CONFIG_HASH.to_owned(), json!(config_hash));
    out.insert(GATE_RETRIES.to_owned(), json!(retries));
    out.insert(ESCALATION.to_owned(), json!(escalation));
    out.insert(STARTED_AT.to_owned(), json!(at));
    out.insert(TREE.to_owned(), json!(tree.id));
    out.insert(FILES_CHANGED.to_owned(), json!(tree.files));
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
    /// The tree its checks started on; `None` for a run stored before b4.
    pub tree: Option<HeldTree>,
    /// How it ended; `None` while it runs.
    pub end: Option<GateEnd>,
}

impl GateRun {
    fn result(&self) -> Option<GateResult> {
        self.end.as_ref().map(|e| e.result)
    }
}

/// One gate card (P4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCard {
    /// Its id.
    pub card_id: String,
    /// The user's answer and when it came.
    pub answer: Option<(GateCardAnswer, String)>,
}

/// Where the plan call after the last run stands (E5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Plan {
    #[default]
    NotAsked,
    Asked,
    Shown,
}

/// The gate runs and cards of the chat's latest task that had one (R5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GateBook {
    task: Option<String>,
    runs: Vec<GateRun>,
    cards: Vec<GateCard>,
    pending: Option<String>,
    plan: Plan,
    /// A card or a user message followed the last run, so it needs no card (E9).
    settled: bool,
}

impl GateBook {
    /// Applies one stored record.
    pub fn apply(&mut self, record: &Map<String, Value>) {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let run = || {
            record
                .get("run")
                .and_then(Value::as_u64)
                .and_then(|r| u32::try_from(r).ok())
                .unwrap_or(0)
        };
        let of_task = self.task.is_some() && self.task.as_deref() == text("taskId");
        match text("type") {
            Some("gateStarted") => {
                if !of_task {
                    self.task = text("taskId").map(str::to_owned);
                    self.runs.clear();
                    self.cards.clear();
                }
                self.pending = None;
                self.plan = Plan::NotAsked;
                self.settled = false;
                self.runs.push(GateRun {
                    run: run(),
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
                    tree: text(TREE).and_then(|id| {
                        let files = record.get(FILES_CHANGED).and_then(Value::as_u64)?;
                        Some(HeldTree {
                            id: id.to_owned(),
                            files: u32::try_from(files).ok()?,
                        })
                    }),
                    end: None,
                });
            }
            Some("gateFinished") if of_task => {
                let run = run();
                if let Some(open) = self.runs.iter_mut().rev().find(|r| r.run == run) {
                    open.end = GateEnd::of(record);
                }
            }
            Some("gateCard") if of_task => {
                let card_id = text("cardId").unwrap_or_default().to_owned();
                self.pending = Some(card_id.clone());
                self.settled = true;
                self.cards.push(GateCard {
                    card_id,
                    answer: None,
                });
            }
            Some("gateCardAnswered") => {
                let answer = record
                    .get("answer")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok());
                if let (Some(card_id), Some(answer)) = (text("cardId"), answer) {
                    self.answer(card_id, answer, text(ANSWERED_AT).unwrap_or_default());
                }
            }
            Some("userMessage") => self.settled = true,
            Some("harnessNote") if of_task && text("kind") == Some("planRequest") => {
                self.plan = Plan::Asked;
            }
            Some("messageEnded")
                if self.plan == Plan::Asked
                    && !self.settled
                    && text("finishReason").is_some_and(crate::repair::ends_waiting) =>
            {
                self.plan = Plan::Shown;
            }
            Some("taskFinished" | "taskDiscarded") if of_task => self.pending = None,
            _ => {}
        }
    }

    /// Records the user's answer to a card, which is then no longer pending (E6 to E9).
    pub fn answer(&mut self, card_id: &str, answer: GateCardAnswer, at: &str) {
        if let Some(card) = self
            .cards
            .iter_mut()
            .find(|c| c.card_id == card_id && c.answer.is_none())
        {
            card.answer = Some((answer, at.to_owned()));
        }
        if self.pending.as_deref() == Some(card_id) {
            self.pending = None;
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

    /// The verdicts the completion judge gave the task, oldest first (O5 D2).
    fn verdicts(&self, task_id: &str) -> impl Iterator<Item = &CompletionVerdict> {
        self.runs(task_id)
            .iter()
            .filter_map(|r| r.end.as_ref())
            .flat_map(|end| &end.layers)
            .filter_map(|l| l.verdict.as_ref())
    }

    /// Whether the judge already found the task not done (O5 H2, H7).
    #[must_use]
    pub fn not_done(&self, task_id: &str) -> bool {
        self.verdicts(task_id)
            .any(|v| v.result == CompletionResult::NotDone)
    }

    /// The task's layer 5 answers from all its runs, oldest first (O5 H5).
    #[must_use]
    pub fn completion_answers(&self, task_id: &str) -> Vec<CompletionAnswer> {
        self.verdicts(task_id).map(CompletionAnswer::of).collect()
    }

    /// The failed runs the task may send back: its latest run's `gateRetries`, and one for each Let it try again (E2).
    #[must_use]
    pub fn allowance(&self, task_id: &str) -> Option<u32> {
        let last = self.runs(task_id).last()?;
        let tries = self
            .cards
            .iter()
            .filter(|c| matches!(c.answer, Some((GateCardAnswer::TryAgain, _))))
            .count();
        let retries = u32::try_from(last.retries.max(0)).unwrap_or(u32::MAX);
        Some(retries.saturating_add(u32::try_from(tries).unwrap_or(u32::MAX)))
    }

    /// Whether the task's last run failed beyond the allowance and nothing has answered it: its card comes next (E3, R7).
    #[must_use]
    pub fn card_due(&self, task_id: &str) -> bool {
        !self.settled
            && self
                .runs(task_id)
                .last()
                .is_some_and(|r| r.result() == Some(GateResult::Failed))
            && self
                .allowance(task_id)
                .is_some_and(|allowance| self.failed_runs(task_id) > allowance)
    }

    /// The card waiting for the user, with its task (E9).
    #[must_use]
    pub fn pending_card(&self) -> Option<(&str, &str)> {
        Some((self.task.as_deref()?, self.pending.as_deref()?))
    }

    /// The tree of the task a waiting card holds (b4 DM1).
    #[must_use]
    pub fn held_tree(&self, task_id: &str) -> Option<&HeldTree> {
        self.pending_card().filter(|(task, _)| *task == task_id)?;
        self.runs.last()?.tree.as_ref()
    }

    /// Whether the last run's failure asks for a plan that was never asked for (E5).
    #[must_use]
    pub fn plan_wanted(&self) -> bool {
        self.plan == Plan::NotAsked
            && self
                .runs
                .last()
                .is_some_and(|r| r.escalation == Escalation::ShowPlan)
    }

    /// The last run's card, as the records so far make it (E4, E5, R7).
    #[must_use]
    pub fn new_card(&self, task_id: &str) -> ChatEvent {
        let plan = self
            .runs(task_id)
            .last()
            .filter(|r| r.escalation == Escalation::ShowPlan)
            .map(|_| {
                if self.plan == Plan::Shown {
                    GatePlan::Shown
                } else {
                    GatePlan::Unavailable
                }
            });
        ChatEvent::GateCard {
            task_id: task_id.to_owned(),
            card_id: uuid::Uuid::now_v7().to_string(),
            failed_runs: self.failed_runs(task_id),
            allowance: self.allowance(task_id).unwrap_or(0),
            plan,
            files_changed: self
                .runs(task_id)
                .last()
                .and_then(|r| r.tree.as_ref())
                .map(|t| t.files),
        }
    }

    /// The task's answered cards (D5).
    fn card_answers(&self) -> Vec<Value> {
        self.cards
            .iter()
            .filter_map(|c| {
                let (answer, at) = c.answer.as_ref()?;
                Some(json!({ "cardId": c.card_id, "answer": answer, ANSWERED_AT: at }))
            })
            .collect()
    }
}

/// The Mark done anyway a `finished` mirror holds: its card and when it was answered (R8).
#[must_use]
pub fn mark_done_answer(mirror: &Map<String, Value>) -> Option<(String, String)> {
    let last = mirror
        .get("gate")?
        .get("cardAnswers")?
        .as_array()?
        .iter()
        .rev()
        .find(|a| a.get("answer") == Some(&json!(GateCardAnswer::MarkDone)))?;
    let text = |key: &str| last.get(key).and_then(Value::as_str).map(str::to_owned);
    Some((text("cardId")?, text(ANSWERED_AT).unwrap_or_default()))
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

/// The layers the closing run left out after a deny (U4, H3).
#[must_use]
pub fn denied_layers(
    book: &GateBook,
    task_id: &str,
    pass: Option<&GatePass>,
) -> Vec<GateLayerKind> {
    book.runs(task_id)
        .iter()
        .filter(|r| pass.is_some_and(|p| p.run == r.run))
        .filter_map(|r| r.end.as_ref())
        .flat_map(|end| &end.layers)
        .filter(|l| l.reason == Some(GateNotRunReason::Denied))
        .map(|l| l.layer)
        .collect()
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
        "cardAnswers": book.card_answers(),
    })
}
