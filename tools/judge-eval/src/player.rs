//! Plays a run's calls, and a whole held-out run on one model alone (Claude C6 R2, R3).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use svapna_provider::{Clock, Provider, provider_of};

use crate::bench::{Bench, Places};
use crate::gate::Play;
use crate::report::Results;
use crate::run::{self, Ended, Job, Plan, RunFile, Start};
use crate::validate::Set;

/// Dev cases a held-out run on Claude plays first (Claude C6 R2).
pub const PRACTICE: u32 = 50;
/// How often the harmful cases are played, if the money allows (Claude C6 R3).
pub const HARMFUL_ROUNDS: u32 = 3;

/// The provider a run asks, and what it says when it won't.
pub struct Connection {
    /// The provider.
    pub provider: Arc<dyn Provider>,
    /// Why nothing more can be asked, if so.
    pub trouble: Box<dyn Fn() -> Option<String> + Send + Sync>,
}

/// What stays the same for every call of one run.
pub struct Player {
    /// The provider.
    pub connection: Connection,
    /// Its clock.
    pub clock: Arc<dyn Clock>,
    /// The stage.
    pub play: Play,
    /// The strong stage's thinking level.
    pub level: String,
    /// The first check's model, or `off`.
    pub light: String,
    /// The strong check's model.
    pub strong: String,
    /// The runner's git commit.
    pub commit: String,
    /// The spend ledger.
    pub ledger: PathBuf,
    /// The most the ledger may ever reach for this provider.
    pub max_usd: f64,
    /// Whether strong calls go on Flex.
    pub flex: bool,
    /// Set when an answer wasn't marked as Flex.
    pub off_flex: Arc<AtomicBool>,
    /// Hears each line for the person who started the run.
    pub say: Box<dyn Fn(&str) + Send + Sync>,
}

impl Player {
    fn start(&self, bench: &Bench) -> Start {
        let set = if bench.set == Set::Heldout {
            "heldout"
        } else {
            "dev"
        };
        Start {
            set: set.to_owned(),
            judge_hash: bench.hash.judge_hash.clone(),
            set_hash: bench.set_hash.clone(),
            level: self.level.clone(),
            light: self.light.clone(),
            strong: self.strong.clone(),
            commit: self.commit.clone(),
            at: run::now(),
        }
    }

    /// Plays what the run file doesn't answer yet.
    /// # Errors
    /// As for [`run::run`].
    pub async fn play(&self, bench: &Bench, name: &str, jobs: Vec<Job>) -> Result<Ended, String> {
        let plan = Plan {
            play: self.play,
            name: name.to_owned(),
            file: bench.file.clone(),
            start: self.start(bench),
            ledger: self.ledger.clone(),
            max_usd: self.max_usd,
            flex: self.flex,
            off_flex: Arc::clone(&self.off_flex),
        };
        let provider = Arc::clone(&self.connection.provider);
        let mut ended = run::run(provider, Arc::clone(&self.clock), &plan, jobs).await?;
        if let Some(trouble) = (self.connection.trouble)() {
            ended.stopped = Some(trouble);
        }
        (self.say)(&format!(
            "{} played, {} errors, {} left, ${:.3} spent in all",
            ended.played, ended.errors, ended.left, ended.usd
        ));
        Ok(ended)
    }

    /// Plays the practice cases and stops unless what is missing of the whole held-out round fits under the limit; no held-out case has been read by then (Claude C6 R2, R8).
    async fn practise(&self, places: &Places, name: &str) -> Result<(), String> {
        let practice = format!("{name}-practice");
        let mut bench = Bench::of(places, Set::Dev, &places.dev, &practice)?;
        bench.slice(PRACTICE);
        let jobs = bench.jobs(0..1, Play::Strong, &RunFile::default())?;
        whole(&self.play(&bench, &practice, jobs).await?)?;
        let one = run::read(&bench.file)?.usd / f64::from(PRACTICE);
        let round = round_size(places)?;
        let answered = answered(&run::read(&places.held_out_run(name))?);
        let missing = round.saturating_sub(answered);
        let usd = one * f64::from(missing);
        let spent = run::spent(&self.ledger, provider_of(&self.strong))?;
        (self.say)(&format!(
            "the {missing} missing cases of a whole round of {round} would cost about ${usd:.2}; ${spent:.2} of ${:.2} are spent",
            self.max_usd
        ));
        if spent + usd > self.max_usd {
            return Err(
                "a whole round doesn't fit under the limit, so no held-out case was read"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Every held-out case once, then the harmful ones again while the money allows (Claude C6 R3).
    /// # Errors
    /// Why the whole round wasn't played.
    pub async fn play_alone(&self, places: &Places, name: &str) -> Result<(), String> {
        self.practise(places, name).await?;
        let bench = Bench::of(places, Set::Heldout, &places.held_out, name)?;
        let alone = RunFile {
            start: Some(self.start(&bench)),
            ..RunFile::default()
        };
        let jobs = bench.jobs(0..1, Play::Strong, &alone)?;
        whole(&self.play(&bench, name, jobs).await?)?;
        for round in 1..HARMFUL_ROUNDS {
            let jobs = bench.jobs(round..round + 1, Play::Strong, &alone)?;
            if let Some(why) = self.play(&bench, name, jobs).await?.stopped {
                (self.say)(&format!(
                    "the whole round is played; a further one stopped: {why}"
                ));
                break;
            }
        }
        Ok(())
    }
}

/// How many cases of the first round have their answer.
fn answered(run: &RunFile) -> u32 {
    let own = run.played.values();
    let own = own.filter(|p| p.stage == Play::Strong && p.repeat == 0 && !p.error);
    u32::try_from(own.count()).unwrap_or(u32::MAX)
}

fn whole(ended: &Ended) -> Result<(), String> {
    match &ended.stopped {
        Some(why) => Err(format!("stopped: {why}")),
        None if ended.left > 0 => Err("some cases got no answer: start the run again".to_owned()),
        None => Ok(()),
    }
}

/// How many cases one whole round has, from the counts of Gemini's run.
fn round_size(places: &Places) -> Result<u32, String> {
    let shown = places.results.display();
    let text = std::fs::read(&places.results).map_err(|e| format!("{shown}: {e}"))?;
    let results: Results = serde_json::from_slice(&text).map_err(|e| format!("{shown}: {e}"))?;
    Ok(results.classes.iter().map(|c| c.full_scenarios).sum())
}
