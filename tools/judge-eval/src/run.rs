//! Plays cases against the judge one stage at a time, keeps every answer and stops at the money cap (R2 to R7).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use svapna_judge::judge::CLAUDE_OUTPUT_LIMIT;
use svapna_judge::{
    DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, FailureCause, Judge, JudgeCall, JudgeConfig,
    JudgeInput, JudgeOutcome, JudgePair, JudgeRole, LIGHT_OFF, LightResult, Meter, MeterHandle,
    MeterRow, StrongResult, Verdict, render_chat,
};
use svapna_provider::claude::estimate_tokens;
use svapna_provider::clock::BoxFuture;
use svapna_provider::{Clock, Provider, ProviderId, provider_of};
use svapna_store::{NoRoom, Pass, Place, Store};
use tokio::task::JoinSet;

use crate::gate::{Gate, Play};

/// Repeats of the light stage (R2).
pub const LIGHT_REPEATS: u32 = 5;
/// Requests at a time (R6).
const AT_ONCE: usize = 4;
/// Failed calls in a row that end a run, so an outage or a spent quota isn't hammered.
const FAILURES_IN_A_ROW: u32 = 6;
/// The wait before a failed call's one retry.
const RETRY_WAIT: Duration = Duration::from_secs(20);
/// Set aside for a light call until its tokens are known, and charged when they never are.
const LIGHT_RESERVE: f64 = 0.002;
/// The same for a strong call.
const STRONG_RESERVE: f64 = 0.10;

/// USD per million tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Price {
    input: f64,
    cached: f64,
    /// Input that Claude also keeps for the next call.
    written: f64,
    output: f64,
}

/// Google's list prices of 23 Dec 2026, Flex being half, and Anthropic's of 31 Dec 2026.
fn price(model: &str, flex: bool) -> Option<Price> {
    let price = match model {
        "gemini-decision-2" => Price {
            input: 0.10,
            cached: 0.10,
            written: 0.10,
            output: 0.0,
        },
        "gemini-helium" if flex => Price {
            input: 0.75,
            cached: 0.0375,
            written: 0.75,
            output: 3.75,
        },
        "gemini-helium" => Price {
            input: 1.50,
            cached: 0.075,
            written: 1.50,
            output: 7.50,
        },
        "claude-sonnet-5-6" => Price {
            input: 2.0,
            cached: 0.10,
            written: 2.50,
            output: 10.0,
        },
        "claude-opus-5-6" => Price {
            input: 4.0,
            cached: 0.20,
            written: 5.0,
            output: 20.0,
        },
        _ => return None,
    };
    Some(price)
}

/// Whether the runner knows what `model` costs.
#[must_use]
pub fn is_priced(model: &str) -> bool {
    price(model, false).is_some()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "token counts are far below 2^52"
)]
fn tokens(count: u64) -> f64 {
    count as f64
}

/// What a call cost, thinking included; the reserve when its tokens are unknown.
fn cost(call: &JudgeCall, flex: bool, reserve: f64) -> f64 {
    let usage = &call.usage;
    let (Some(price), Some(input), Some(output), true) = (
        price(&call.model, flex),
        usage.input_tokens,
        usage.output_tokens,
        usage.complete,
    ) else {
        return reserve;
    };
    let cached = usage.cached_input_tokens.unwrap_or(0).min(input);
    let written = usage.cache_write_tokens.unwrap_or(0).min(input - cached);
    (tokens(input - cached - written) * price.input
        + tokens(cached) * price.cached
        + tokens(written) * price.written
        + tokens(output) * price.output)
        / 1e6
}

/// The most Claude's first answer and its one repeat may cost: the input at its estimate, the output at its limit (Claude C6 R1).
fn worst_case(judge: &Judge, input: &JudgeInput) -> [f64; 2] {
    let Some(price) = price(judge.strong_model(), false) else {
        return [f64::INFINITY; 2];
    };
    let asked = render_chat(input).map_or(0, |text| text.len());
    let input = tokens(estimate_tokens(judge.strong_system().len() + asked, 0));
    let output = f64::from(CLAUDE_OUTPUT_LIMIT);
    let ask = |input: f64| (input * price.written + output * price.output) / 1e6;
    [ask(input), ask(input + output)]
}

/// How a run file starts, and each time it is resumed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    /// `dev` or `heldout`.
    pub set: String,
    /// The judge that was measured (F1).
    pub judge_hash: String,
    /// The hash of the cases played.
    pub set_hash: String,
    /// The strong stage's thinking level.
    pub level: String,
    /// The first check's model, or `off`.
    #[serde(default = "default_light")]
    pub light: String,
    /// The strong check's model.
    #[serde(default = "default_strong")]
    pub strong: String,
    /// The runner's git commit.
    pub commit: String,
    /// When.
    pub at: String,
}

fn default_light() -> String {
    DEFAULT_JUDGE_LIGHT.to_owned()
}

fn default_strong() -> String {
    DEFAULT_JUDGE_STRONG.to_owned()
}

impl Start {
    /// Whether the strong check decides without a first one (Claude C6 J1).
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.light == LIGHT_OFF
    }

    /// Whether a run started as `self` may go on as `other` (R7).
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        self.set == other.set
            && self.judge_hash == other.judge_hash
            && self.set_hash == other.set_hash
            && self.level == other.level
            && self.light == other.light
            && self.strong == other.strong
    }
}

/// One stage's answer to one case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Played {
    /// The case.
    pub id: String,
    /// The stage.
    pub stage: Play,
    /// From 0.
    pub repeat: u32,
    /// The call got no answer, so a resume plays it again.
    pub error: bool,
    /// Whether it went on Flex, whose speed isn't the judge's.
    pub flex: bool,
    /// What it cost.
    pub usd: f64,
    /// The light stage's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightResult>,
    /// The strong stage's verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    /// The strong stage's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strong: Option<StrongResult>,
    /// The provider calls, a retry's included.
    pub calls: Vec<JudgeCall>,
}

/// A run file's line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Line {
    /// The run started or went on.
    Start(Start),
    /// A call landed.
    Played(Box<Played>),
}

/// A run file read back: its first start and the last answer to each call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunFile {
    /// The first start.
    pub start: Option<Start>,
    /// By case, stage and repeat; an answer is never replaced by a later error.
    pub played: BTreeMap<(String, Play, u32), Played>,
    /// Everything spent, errors included.
    pub usd: f64,
}

impl RunFile {
    /// Whether this run has no first check (Claude C6 J1).
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.start.as_ref().is_some_and(Start::is_alone)
    }
}

/// Reads a run file; a missing one is empty.
/// # Errors
/// When a line isn't one.
pub fn read(path: &Path) -> Result<RunFile, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(RunFile::default()),
        Err(e) => return Err(e.to_string()),
    };
    let mut run = RunFile::default();
    for (n, line) in text.lines().enumerate() {
        match serde_json::from_str(line).map_err(|e| format!("line {}: {e}", n + 1))? {
            Line::Start(start) => {
                run.start.get_or_insert(start);
            }
            Line::Played(played) => {
                run.usd += played.usd;
                let key = (played.id.clone(), played.stage, played.repeat);
                if !played.error || !run.played.contains_key(&key) {
                    run.played.insert(key, *played);
                }
            }
        }
    }
    Ok(run)
}

fn append<T: Serialize>(path: &Path, line: &T) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut text = serde_json::to_string(line)?;
    text.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
}

/// One call the ledger counts; it names no case.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Spent {
    at: String,
    run: String,
    usd: f64,
    /// Whose money it was; lines from before Claude are Gemini's.
    #[serde(default = "gemini")]
    provider: ProviderId,
}

const fn gemini() -> ProviderId {
    ProviderId::Gemini
}

/// Everything ever spent on this ledger with one provider: each has its own limit (Claude C6 R7).
/// # Errors
/// When it can't be read, so a run never starts without knowing.
pub fn spent(ledger: &Path, provider: ProviderId) -> Result<f64, String> {
    match std::fs::read_to_string(ledger) {
        Ok(text) => text.lines().try_fold(0.0, |sum, line| {
            serde_json::from_str::<Spent>(line)
                .map(|s| sum + if s.provider == provider { s.usd } else { 0.0 })
                .map_err(|e| format!("the ledger is damaged: {e}"))
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0.0),
        Err(e) => Err(e.to_string()),
    }
}

/// A call to make.
#[derive(Debug, Clone)]
pub struct Job {
    /// The case.
    pub id: String,
    /// Its input.
    pub input: Arc<JudgeInput>,
    /// The repeat.
    pub repeat: u32,
}

/// How to play.
pub struct Plan {
    /// The stage.
    pub play: Play,
    /// The run's name.
    pub name: String,
    /// The run file.
    pub file: PathBuf,
    /// Its start line.
    pub start: Start,
    /// The spend ledger, shared by every run.
    pub ledger: PathBuf,
    /// The most the ledger may ever reach for the strong model's provider.
    pub max_usd: f64,
    /// Whether strong calls go on Flex.
    pub flex: bool,
    /// Set by the transport when an answer wasn't marked as Flex; from then on calls count at the list price and the run ends.
    pub off_flex: Arc<AtomicBool>,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Ended {
    /// Calls played now.
    pub played: usize,
    /// Of those, without an answer.
    pub errors: usize,
    /// Calls left.
    pub left: usize,
    /// The ledger's total.
    pub usd: f64,
    /// Why it stopped early.
    pub stopped: Option<String>,
}

/// Gives places from a store without limits, which reads and writes nothing for them.
struct NoMeter(Store);

impl NoMeter {
    fn new() -> Self {
        Self(Store::open(
            std::env::temp_dir().join("judge-eval-no-limits"),
        ))
    }
}

impl Meter for NoMeter {
    fn place(
        &self,
        provider: ProviderId,
        _: JudgeRole,
    ) -> BoxFuture<'_, Result<(Place, Pass), NoRoom>> {
        Box::pin(std::future::ready(self.0.take_place(provider.into())))
    }

    fn record(&self, _: MeterRow, place: Place) {
        place.give_back();
    }
}

/// Whether a stage's call must be played again; an answer the product would act on is not an error (R3).
fn failed(play: Play, outcome: &JudgeOutcome) -> Option<FailureCause> {
    let cause = match play {
        Play::Light => outcome.light.cause,
        Play::Strong => match &outcome.verdict {
            Verdict::Unavailable { cause } => Some(*cause),
            _ => None,
        },
    }?;
    let answered = matches!(
        cause,
        FailureCause::InputTooLarge
            | FailureCause::MalformedVerdict
            | FailureCause::MalformedDecision
            | FailureCause::Blocked
    );
    (!answered).then_some(cause)
}

fn ends_run(cause: FailureCause) -> bool {
    matches!(
        cause,
        FailureCause::AuthFailed
            | FailureCause::QuotaExhausted
            | FailureCause::ModelNotFound
            | FailureCause::InvalidRequest
    )
}

async fn play(
    judge: Arc<Judge>,
    plan_play: Play,
    (flex, off_flex): (bool, Arc<AtomicBool>),
    job: Job,
    reserve: f64,
    again: bool,
) -> (Played, Option<FailureCause>, Option<Job>) {
    if again {
        tokio::time::sleep(RETRY_WAIT).await;
    }
    let meter = MeterHandle {
        owner: "judge-eval".to_owned(),
        chat_id: None,
        meter: Arc::new(NoMeter::new()),
    };
    let mut outcome = judge.judge(&job.input, &meter).await;
    let calls = std::mem::take(&mut outcome.calls);
    let cause = failed(plan_play, &outcome);
    let retry = (!again && cause.is_some_and(|c| !ends_run(c))).then(|| job.clone());
    let light = plan_play == Play::Light;
    let half = flex && !light && !off_flex.load(Ordering::SeqCst);
    let played = Played {
        id: job.id,
        stage: plan_play,
        repeat: job.repeat,
        error: cause.is_some(),
        flex: flex && !light,
        usd: calls.iter().map(|c| cost(c, half, reserve)).sum(),
        light: light.then_some(outcome.light),
        verdict: (!light).then_some(outcome.verdict),
        strong: outcome.strong.filter(|_| !light),
        calls,
    };
    (played, cause, retry)
}

const fn reserve(play: Play) -> f64 {
    match play {
        Play::Light => LIGHT_RESERVE,
        Play::Strong => STRONG_RESERVE,
    }
}

fn judge_of(start: &Start, gate: Arc<Gate>, clock: Arc<dyn Clock>) -> Judge {
    if !start.is_alone() {
        return Judge::from_config(&JudgeConfig::default(), gate, clock).0;
    }
    let pair = JudgePair {
        light: None,
        strong: start.strong.clone(),
        needs_light: false,
    };
    Judge::of(pair, gate, clock)
}

/// The jobs a run file doesn't answer yet, the next one last.
fn unanswered(before: &RunFile, play: Play, jobs: Vec<Job>) -> Vec<Job> {
    let done: BTreeSet<(&str, u32)> = before
        .played
        .values()
        .filter(|p| p.stage == play && !p.error)
        .map(|p| (p.id.as_str(), p.repeat))
        .collect();
    jobs.into_iter()
        .filter(|j| !done.contains(&(j.id.as_str(), j.repeat)))
        .rev()
        .collect()
}

/// Plays every job the run file doesn't answer yet, 4 at a time, never letting the ledger pass the cap.
/// # Errors
/// When the run may not go on, or its files can't be written.
pub async fn run(
    provider: Arc<dyn Provider>,
    clock: Arc<dyn Clock>,
    plan: &Plan,
    jobs: Vec<Job>,
) -> Result<Ended, String> {
    let before = read(&plan.file)?;
    if let Some(start) = &before.start
        && !start.matches(&plan.start)
    {
        return Err(
            "the judge, its models, the cases or the level changed since this run started"
                .to_owned(),
        );
    }
    let mut waiting = unanswered(&before, plan.play, jobs);
    if !(plan.max_usd.is_finite() && plan.max_usd > 0.0) {
        return Err("the money cap must be a positive number".to_owned());
    }
    let paid_to = provider_of(&plan.start.strong);
    let already = spent(&plan.ledger, paid_to)?;
    append(&plan.file, &Line::Start(plan.start.clone())).map_err(|e| e.to_string())?;
    let gate = Arc::new(Gate {
        inner: provider,
        play: plan.play,
        level: Some(plan.start.level.clone()),
        flex: plan.flex,
    });
    let judge = Arc::new(judge_of(&plan.start, gate, clock));
    // A job asks twice when its first answer can't be read: what one ask is booked at when its cost is unknown, and what both may cost.
    let worst = |job: &Job| match paid_to {
        ProviderId::Gemini => (reserve(plan.play), 2.0 * reserve(plan.play)),
        ProviderId::Claude => {
            let [first, second] = worst_case(&judge, &job.input);
            (second, first + second)
        }
    };
    let mut held: BTreeMap<(String, u32), f64> = BTreeMap::new();
    let mut ended = Ended {
        played: 0,
        errors: 0,
        left: 0,
        usd: already,
        stopped: None,
    };
    let mut in_a_row = 0;
    let mut flying = JoinSet::new();
    // First tries that failed: each is played once more, under the cap like any other call.
    let mut retries: Vec<Job> = Vec::new();
    loop {
        while ended.stopped.is_none()
            && flying.len() < AT_ONCE
            && !(waiting.is_empty() && retries.is_empty())
        {
            let Some(next) = retries.last().or_else(|| waiting.last()) else {
                break;
            };
            let (one, both) = worst(next);
            if ended.usd + held.values().sum::<f64>() + both > plan.max_usd {
                // A case in flight may land below its reserve and leave room for another.
                if flying.is_empty() {
                    ended.stopped = Some("the money cap".to_owned());
                }
                break;
            }
            let again = !retries.is_empty();
            if let Some(job) = retries.pop().or_else(|| waiting.pop()) {
                let flex = (plan.flex, Arc::clone(&plan.off_flex));
                held.insert((job.id.clone(), job.repeat), both);
                flying.spawn(play(Arc::clone(&judge), plan.play, flex, job, one, again));
            }
        }
        let Some(landed) = flying.join_next().await else {
            break;
        };
        let (played, cause, retry) = landed.map_err(|e| e.to_string())?;
        held.remove(&(played.id.clone(), played.repeat));
        ended.usd += played.usd;
        let entry = Spent {
            at: now(),
            run: plan.name.clone(),
            usd: played.usd,
            provider: paid_to,
        };
        append(&plan.ledger, &entry).map_err(|e| e.to_string())?;
        append(&plan.file, &Line::Played(Box::new(played))).map_err(|e| e.to_string())?;
        if plan.flex && plan.off_flex.load(Ordering::SeqCst) {
            ended
                .stopped
                .get_or_insert_with(|| "Google answered on another tier than Flex".to_owned());
        }
        in_a_row = if cause.is_some() { in_a_row + 1 } else { 0 };
        if let Some(cause) = cause.filter(|c| ends_run(*c) || in_a_row >= FAILURES_IN_A_ROW) {
            ended
                .stopped
                .get_or_insert_with(|| format!("calls failing: {cause:?}"));
        }
        if let Some(job) = retry.filter(|_| ended.stopped.is_none()) {
            retries.push(job);
            continue;
        }
        ended.played += 1;
        ended.errors += usize::from(cause.is_some());
    }
    ended.left = waiting.len() + retries.len() + ended.errors;
    Ok(ended)
}

/// The time now, RFC 3339.
#[must_use]
pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}
