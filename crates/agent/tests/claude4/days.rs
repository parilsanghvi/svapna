//! T-C4-26 and C4-A6: random sequences of what can happen in a chat, on changing models; the seeds are fixed, the time is bounded.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use svapna_agent::RunOutcome;

use crate::cl::{OPUS, SONNET};
use crate::play::{Answer, Cue, Cues, Play, is_claude};
use crate::rig::HELIUM;

/// How many sequences are tried when the time allows it, and how many in any case.
const MOST: u64 = 1_000;
const LEAST: u64 = 40;
const TIME: Duration = Duration::from_secs(6);

const MODELS: [&str; 3] = [HELIUM, SONNET, OPUS];

/// One thing that happens; the ends of a run are the ones from `Says` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The model answers so, and its tools run.
    Gives(Answer),
    /// The user picks this model after the last answer, or between two runs.
    Picks(usize),
    /// The model is busy for long, and the user picks this one in the wait.
    Leaves(usize),
    /// A message is queued for the next run.
    Queues,
    /// The project's rules change.
    Rules,
    /// svapna starts anew.
    Restarts,
    /// The next run goes on with the task, if it may.
    GoesOn,
    /// The run ends with this answer.
    Ends(Answer),
    /// svapna is killed at one of these moments of an answer.
    Killed(usize),
}

const KILLS: [&str; 3] = ["messageStarted", "toolCall", "toolResult"];

/// Splitmix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides).expect("a small number")
    }

    fn step(&mut self) -> Step {
        match self.roll(24) {
            0..=3 => Step::Gives(Answer::Reads(1 + self.roll(3))),
            4 => Step::Gives(Answer::Wrong),
            5 => Step::Gives(Answer::Missing),
            6 => Step::Gives(Answer::Busy),
            7..=10 => Step::Picks(self.roll(3)),
            11 => Step::Leaves(self.roll(3)),
            12 => Step::Queues,
            13 => Step::Rules,
            14 => Step::Restarts,
            15..=16 => Step::GoesOn,
            17 => Step::Ends(Answer::Says),
            18 => Step::Ends(Answer::Finishes),
            19 => Step::Ends(Answer::Down),
            20..=21 => Step::Ends(Answer::Hangs),
            22 => Step::Ends(Answer::Declines),
            _ => Step::Killed(self.roll(3)),
        }
    }
}

fn sequence(seed: u64) -> Vec<Step> {
    let mut dice = Dice(seed);
    let count = 5 + dice.roll(36);
    (0..count).map(|_| dice.step()).collect()
}

/// A chat on its way through a sequence.
struct Day {
    play: Play,
    model: &'static str,
    /// The changes of the next run, by the answers it already has.
    cues: Cues,
    /// How often in a row the model was busy or its call was no good.
    busy: usize,
    bad: usize,
    goes_on: bool,
    /// How many requests Claude may still refuse: one for each change of the rules, each new start, and each decline, which may take a message out from before some reasoning.
    refusals: usize,
}

impl Day {
    fn new() -> Self {
        let play = Play::new("c4t26", HELIUM);
        Self {
            play,
            model: HELIUM,
            cues: Cues::new(),
            busy: 0,
            bad: 0,
            goes_on: false,
            refusals: 0,
        }
    }

    fn gives(&mut self, given: Answer) {
        let is_bad = matches!(given, Answer::Wrong | Answer::Missing);
        // A third bad call or a fourth refusal in a row would end the run too early.
        let given = if (is_bad && self.bad == 2) || (given == Answer::Busy && self.busy == 3) {
            Answer::Reads(1)
        } else {
            given
        };
        self.play.answers(self.model, given);
        if given == Answer::Busy {
            self.busy += 1;
            return;
        }
        let is_bad = matches!(given, Answer::Wrong | Answer::Missing);
        self.bad = if is_bad { self.bad + 1 } else { 0 };
        self.busy = 0;
        self.cues.push_back((Cue::Ended, None));
    }

    fn picks(&mut self, model: &'static str) {
        if model == self.model || self.busy > 0 {
            return;
        }
        match self.cues.back_mut() {
            None => self.play.switch(model),
            Some((Cue::Ended, next)) => *next = Some(model),
            Some((Cue::Waits, _)) => return,
        }
        self.model = model;
    }

    fn leaves(&mut self, model: &'static str) {
        if model == self.model {
            return;
        }
        self.play.answers(self.model, Answer::Away);
        self.cues.push_back((Cue::Waits, Some(model)));
        self.busy = 0;
        self.model = model;
    }

    /// Between two runs only.
    fn restarts(&mut self) {
        let has_run = self.play.rig.history(&self.play.chat).last_task().is_some();
        if has_run && self.cues.is_empty() && self.busy == 0 {
            self.play.rig.restart(&self.play.chat);
            self.refusals += 1;
        }
    }

    /// Whether the next run is Continue.
    fn takes_up(&mut self) -> bool {
        let play = &self.play;
        let history = play.rig.history(&play.chat);
        let cause = history.tail().resume_cause(Some(&play.chat.first));
        let may = cause.is_some() && history.declines().may_go_on(&play.rig.model(&play.chat));
        std::mem::take(&mut self.goes_on) && may
    }

    async fn ends(&mut self, given: Answer) -> Result<(), String> {
        let is_new = !self.takes_up();
        self.play.answers(self.model, given);
        let cues = std::mem::take(&mut self.cues);
        let with = self.play.on_cue(cues, given == Answer::Hangs);
        let text = format!("MSG-{}.", self.play.next());
        let text = is_new.then_some(text.as_str());
        let ran = self.play.rig.run(&self.play.chat, text, with).await;
        let is_right = match given {
            Answer::Says | Answer::Finishes => ran.outcome == RunOutcome::Finished,
            Answer::Declines if !is_claude(self.model) => ran.outcome == RunOutcome::Finished,
            _ => matches!(ran.outcome, RunOutcome::Stopped(_)),
        };
        if !is_right {
            return Err(format!("{given:?} ended {:?}", ran.outcome));
        }
        self.looks()?;
        self.refusals += usize::from(given == Answer::Declines && is_claude(self.model));
        Ok(())
    }

    async fn killed(&mut self, at: &'static str) -> Result<(), String> {
        if !self.cues.is_empty() || self.busy > 0 {
            return self.ends(Answer::Down).await;
        }
        // A refused request takes no answer from the script.
        let may_be_refused = self.refusals > 0 && is_claude(self.model);
        let at = if may_be_refused { "toolCall" } else { at };
        let is_new = !self.takes_up();
        self.play.answers(self.model, Answer::Reads(1));
        let text = format!("MSG-{}.", self.play.next());
        let text = is_new.then_some(text.as_str());
        let play = &mut self.play;
        play.rig.killed(&play.chat, text, at).await;
        self.looks()?;
        self.refusals += 1;
        Ok(())
    }

    fn looks(&mut self) -> Result<(), String> {
        (self.busy, self.bad) = (0, 0);
        let play = &mut self.play;
        let refused = play.sound.look(&play.rig, &play.chat, self.refusals)?;
        self.refusals -= refused;
        if play.rig.cl.left() > 0 {
            return Err("Claude was asked too little".to_owned());
        }
        play.rig.gm.done(false)?;
        Ok(())
    }

    async fn takes(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Gives(given) => self.gives(given),
            Step::Picks(model) => self.picks(MODELS[model]),
            Step::Leaves(model) => self.leaves(MODELS[model]),
            Step::Queues => {
                let text = format!("MSG-{}.", self.play.next());
                self.play.rig.kept.queue(&text);
            }
            Step::Rules => {
                self.play.rig.rules = format!("\nRule {}.\n", self.play.next());
                self.refusals += 1;
            }
            Step::Restarts => self.restarts(),
            Step::GoesOn => self.goes_on = true,
            Step::Ends(given) => self.ends(given).await?,
            Step::Killed(at) => self.killed(KILLS[at]).await?,
        }
        Ok(())
    }
}

async fn day(steps: &[Step]) -> Result<(), String> {
    let mut day = Day::new();
    for step in steps {
        day.takes(*step).await?;
    }
    if !day.cues.is_empty() || day.busy > 0 {
        day.ends(Answer::Down).await?;
    }
    // Whatever came before, a new message on either provider helps.
    for model in [HELIUM, SONNET] {
        day.picks(model);
        day.ends(Answer::Says).await?;
    }
    Ok(())
}

/// Why the sequence fails, if it does.
fn fault(steps: &[Step]) -> Option<String> {
    let run = || {
        let mut runtime = tokio::runtime::Builder::new_current_thread();
        let runtime = runtime.enable_all().build().expect("a runtime");
        runtime.block_on(Box::pin(day(steps)))
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(result) => result.err(),
        Err(panic) => {
            let text = panic.downcast_ref::<String>().cloned();
            let text = text.or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            Some(text.unwrap_or_else(|| "a panic".to_owned()))
        }
    }
}

/// The fewest steps of these that still fail, and why.
fn shortest(mut steps: Vec<Step>, mut why: String) -> (Vec<Step>, String) {
    let mut at = 0;
    while at < steps.len() {
        let mut fewer = steps.clone();
        fewer.remove(at);
        match fault(&fewer) {
            Some(still) => (steps, why) = (fewer, still),
            None => at += 1,
        }
    }
    (steps, why)
}

#[test]
fn t26_random_days() {
    let start = Instant::now();
    let next = AtomicU64::new(0);
    let failed = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    let is_over = seed >= LEAST && start.elapsed() > TIME;
                    if seed >= MOST || is_over {
                        return;
                    }
                    let steps = sequence(seed);
                    if let Some(why) = fault(&steps) {
                        let mut failed = failed.lock().unwrap_or_else(PoisonError::into_inner);
                        failed.get_or_insert((seed, steps, why));
                        next.store(MOST, Ordering::SeqCst);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some((seed, steps, why)) = failed {
        let (steps, why) = shortest(steps, why);
        panic!("seed {seed}, cut to {steps:?}: {why}");
    }
}
