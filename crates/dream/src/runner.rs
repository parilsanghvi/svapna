//! One run from its begin to its end: the steps in their order, each with the budget and the pause check (D6 I).

use std::sync::Arc;

use svapna_memory::MemoryError;
use svapna_provider::clock::BoxFuture;
use svapna_store::RunId;

use crate::caller::{Caller, Models, Parts, Pause, Stop};
use crate::error::DreamError;
use crate::folder::{EndReason, Trigger};
use crate::run::Run;
use crate::schedule::is_too_old;
use crate::writer::NightEnd;

/// The steps of a dream (dreams.md section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// Checks late facts with git.
    LateFacts,
    /// Reads what is new in the chats.
    Read,
    /// Finalizes labels and scores.
    Labels,
    /// Groups what says the same.
    Group,
    /// Debates what may become a memory.
    Debate,
    /// Looks at promotions whose date has come.
    Promotions,
    /// Builds, commits and leaves the note, as one step of D1 (C4).
    Build,
}

impl Step {
    /// Its name in the status and the log.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LateFacts => "lateFacts",
            Self::Read => "read",
            Self::Labels => "labels",
            Self::Group => "group",
            Self::Debate => "debate",
            Self::Promotions => "promotions",
            Self::Build => "build",
        }
    }
}

/// How a step ended: `Some` when a question of it wasn't answered.
pub type StepResult = Result<Option<Stop>, DreamError>;

/// What a dream does, one method for each step. A resumed run gets every step again and finds its answers stored.
pub trait Steps: Send {
    /// Step 1.
    fn late_facts<'a>(&'a mut self, run: &'a Run) -> BoxFuture<'a, StepResult>;
    /// Step 2.
    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult>;
    /// Step 3.
    fn labels<'a>(&'a mut self, run: &'a Run) -> BoxFuture<'a, StepResult>;
    /// Step 4.
    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult>;
    /// Step 5.
    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult>;
    /// Step 6.
    fn promotions<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult>;
    /// Steps 7 to 9; it asks no model and nothing pauses it (P3).
    /// # Errors
    /// Those of [`Run::commit_night`].
    fn build(&mut self, run: &Run) -> Result<NightEnd, DreamError>;
}

/// Told where a run is.
pub trait Watch: Send + Sync {
    /// It began, or goes on.
    fn began(&self, run: &RunId, resumed: bool);
    /// This step begins.
    fn step(&self, step: Step);
}

/// How a stretch of work ended.
#[derive(Debug)]
pub enum Ending {
    /// The run is over and everything it changed is in place.
    Applied,
    /// The run is over; there was nothing to change and nothing to say.
    Empty,
    /// The run stays open and goes on later (P2).
    Paused(Pause),
    /// The run stays open and is tried again (S7); with the error, unless it was the provider's.
    Failed(Option<DreamError>),
}

/// Works on the open run or a new one until it ends, pauses or fails (ST2, ST3, S5).
pub async fn work(
    parts: Parts,
    (trigger, models, cap): (Trigger, Models, u64),
    steps: &mut dyn Steps,
    watch: &dyn Watch,
) -> Ending {
    let state = Arc::clone(&parts.state);
    let store = Arc::clone(&parts.store);
    let begun = state.recover().and_then(|_| {
        let run = state.begin(trigger)?;
        if !is_too_old(run.started_at(), store.clock().now()) {
            return Ok(run);
        }
        run.drop_run(EndReason::Cancelled)?;
        drop(run);
        state.recover()?;
        state.begin(trigger)
    });
    let run = match begun {
        Ok(run) => run,
        Err(error) => return stopped(None, error),
    };
    watch.began(run.id(), run.resumed());
    let ending = match walk(parts, &run, models, cap, steps, watch).await {
        Ok(ending) => ending,
        Err(error) => return stopped(Some(run.id()), error),
    };
    match &ending {
        Ending::Paused(why) => tracing::info!(run = %run.id(), ?why, "a dream run paused"),
        Ending::Failed(_) => tracing::info!(run = %run.id(), "a dream run failed"),
        Ending::Applied | Ending::Empty => {
            tracing::info!(run = %run.id(), ?ending, "a dream run ended");
            if let Err(error) = state.trim(store.clock().now()) {
                tracing::warn!(%error, "old dream answers weren't trimmed");
            }
        }
    }
    ending
}

fn stopped(run: Option<&RunId>, error: DreamError) -> Ending {
    let run = run.map(tracing::field::display);
    if matches!(
        error,
        DreamError::Memory(MemoryError::Held { .. } | MemoryError::Unavailable { .. })
    ) {
        tracing::info!(run, why = ?Pause::Memory, "a dream run paused");
        return Ending::Paused(Pause::Memory);
    }
    if matches!(error, DreamError::ChatGone) {
        tracing::info!(run, why = ?Pause::Purge, "a dream run paused");
        return Ending::Paused(Pause::Purge);
    }
    tracing::warn!(run, %error, "a dream run failed");
    Ending::Failed(Some(error))
}

async fn walk(
    parts: Parts,
    run: &Run,
    models: Models,
    cap: u64,
    steps: &mut dyn Steps,
    watch: &dyn Watch,
) -> Result<Ending, DreamError> {
    let pause = Arc::clone(&parts.pause);
    let dream_model = models.dream.clone();
    let mut caller = Caller::new(parts, run, models, cap);
    for step in [
        Step::LateFacts,
        Step::Read,
        Step::Labels,
        Step::Group,
        Step::Debate,
        Step::Promotions,
        Step::Build,
    ] {
        if let Err(why) = pause.check(&dream_model) {
            return Ok(Ending::Paused(why));
        }
        watch.step(step);
        let stop = match step {
            Step::LateFacts => steps.late_facts(run).await?,
            Step::Read => steps.read(&mut caller).await?,
            Step::Labels => steps.labels(run).await?,
            Step::Group => steps.group(&mut caller).await?,
            Step::Debate => steps.debate(&mut caller).await?,
            Step::Promotions => steps.promotions(&mut caller).await?,
            Step::Build => break,
        };
        match stop {
            Some(Stop::Paused(why)) => return Ok(Ending::Paused(why)),
            Some(Stop::Retry) => return Ok(Ending::Failed(None)),
            // B7: the steps after it still get their turn.
            Some(Stop::Share | Stop::Over(_)) | None => {}
        }
    }
    Ok(match steps.build(run)? {
        NightEnd::Applied => Ending::Applied,
        NightEnd::Empty => Ending::Empty,
        NightEnd::Later => Ending::Failed(None),
    })
}
