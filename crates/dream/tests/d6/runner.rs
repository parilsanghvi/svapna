//! STEPS under the real runner, dream state, caller and git: T-D6-03, 09, 18, 20, 26, 44 and 56.

use std::sync::Arc;
use std::time::Duration;

use svapna_dream::{
    Asked, Caller, Committed, DreamError, DreamStep, Ending, Night, NightEnd, Pause, Run, RunEnd,
    StepResult, Steps, Trigger, Watch, work,
};
use svapna_memory::{MemoryRepo, StateName};
use svapna_provider::clock::BoxFuture;
use svapna_store::RunId;

use crate::h::{far, put};
use crate::lab::{CH1, MARK, answers, edits, night_edits, note, watermark};
use crate::rig::*;
use crate::tf::*;

use DreamStep::{Build, Debate, Group, Labels, LateFacts, Promotions, Read};

const ALL: [DreamStep; 7] = [LateFacts, Read, Labels, Group, Debate, Promotions, Build];

const PAUSES: [Pause; 7] = [
    Pause::Input,
    Pause::Task,
    Pause::Battery,
    Pause::Memory,
    Pause::Off,
    Pause::Provider,
    Pause::Purge,
];

const KEYS: [&str; 5] = ["r1", "g1", "a1", "s1", "v1"];

type Calls = Vec<(DreamStep, &'static [&'static str])>;

/// The steps of a run with scripted calls, one build, and something that goes wrong.
struct Script {
    order: Order,
    checks: Arc<Checks>,
    mem: Arc<MemoryRepo>,
    calls: Calls,
    night: fn() -> Night,
    /// This turns true as the step ends.
    after: Option<(DreamStep, Pause)>,
    /// This step fails.
    breaks: Option<DreamStep>,
}

fn applied() -> Night {
    Night {
        changes: vec![watermark(CH1, 25)],
        memory: Some(edits(night_edits())),
        note: Some(note()),
    }
}

impl Script {
    /// SHORT.
    fn new(rig: &Rig) -> Self {
        Self {
            order: rig.order.clone(),
            checks: Arc::clone(&rig.checks),
            mem: Arc::clone(&rig.world.mem),
            calls: vec![
                (Read, &["r1"]),
                (Group, &["g1"]),
                (Debate, &["a1", "s1", "v1"]),
            ],
            night: applied,
            after: None,
            breaks: None,
        }
    }

    /// No call, and nothing to change.
    fn empty(rig: &Rig) -> Self {
        Self {
            calls: Vec::new(),
            night: Night::default,
            ..Self::new(rig)
        }
    }

    fn does(&self, step: DreamStep) -> Result<(), DreamError> {
        self.order.add(format!("does {}", step.as_str()));
        if self.breaks == Some(step) {
            return Err(DreamError::NotAllowed);
        }
        Ok(())
    }

    async fn step(&self, step: DreamStep, caller: Option<&mut Caller<'_>>) -> StepResult {
        self.does(step)?;
        let mut ended = None;
        if let Some(caller) = caller {
            let mine = self.calls.iter().filter(|(at, _)| *at == step);
            for key in mine.flat_map(|(_, keys)| *keys) {
                if let Asked::Stop(stop) = try_ask(caller, &call(key).0).await? {
                    ended = Some(stop);
                    break;
                }
            }
        }
        if let Some((at, why)) = self.after
            && at == step
        {
            self.checks.pause(why);
        }
        Ok(ended)
    }
}

impl Steps for Script {
    fn late_facts<'a>(&'a mut self, _run: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(LateFacts, None))
    }
    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(Read, Some(caller)))
    }
    fn labels<'a>(&'a mut self, _run: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(Labels, None))
    }
    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(Group, Some(caller)))
    }
    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(Debate, Some(caller)))
    }
    fn promotions<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(self.step(Promotions, Some(caller)))
    }
    fn build(&mut self, run: &Run) -> Result<NightEnd, DreamError> {
        self.does(Build)?;
        let base = self.mem.status().last.expect("a trusted commit");
        let done = run.commit(base, |_| Ok((self.night)()))?;
        Ok(match done {
            Committed::Applied => NightEnd::Applied,
            Committed::Empty => NightEnd::Empty,
        })
    }
}

struct Watched(Order);

impl Watch for Watched {
    fn began(&self, run: &RunId, resumed: bool) {
        self.0.add(format!("began {} {resumed}", run.as_str()));
    }
    fn step(&self, step: DreamStep) {
        self.0.add(format!("step {}", step.as_str()));
    }
}

/// What one stretch of work was: its end, its run, whether that was resumed, and its steps.
struct Went {
    ending: String,
    run: Option<(String, bool)>,
    steps: Vec<String>,
    order: Vec<String>,
}

async fn go(rig: &Rig, script: &mut Script) -> Went {
    go_as(rig, script, Trigger::Schedule).await
}

async fn go_as(rig: &Rig, script: &mut Script, trigger: Trigger) -> Went {
    rig.order.take();
    let watch = Watched(rig.order.clone());
    let how = (trigger, rig.models.clone(), rig.cap);
    let ending = work(rig.parts(), how, script, &watch).await;
    let ending = match ending {
        Ending::Failed(Some(DreamError::Unavailable { .. })) => "Failed(Unavailable)".to_owned(),
        other => format!("{other:?}"),
    };
    let order = rig.order.take();
    let mut steps = Vec::new();
    let mut run = None;
    for line in &order {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        match what {
            "began" => {
                assert!(run.is_none() && steps.is_empty(), "{order:?}");
                let (id, resumed) = rest.split_once(' ').expect("two words");
                run = Some((id.to_owned(), resumed == "true"));
            }
            "step" => steps.push(rest.to_owned()),
            "does" => assert_eq!(steps.last().map(String::as_str), Some(rest), "{order:?}"),
            _ => {}
        }
    }
    let done = order
        .iter()
        .filter(|line| line.starts_with("does "))
        .count();
    assert_eq!(done, steps.len(), "each step once: {order:?}");
    Went {
        ending,
        run,
        steps,
        order,
    }
}

impl Went {
    fn assert(&self, what: &str, ending: &str, steps: usize) {
        assert_eq!(self.ending, ending, "{what}");
        let want: Vec<&str> = ALL[..steps].iter().map(|step| step.as_str()).collect();
        assert_eq!(self.steps, want, "{what}");
    }

    fn id(&self) -> &str {
        &self.run.as_ref().expect("a run").0
    }

    fn resumed(&self) -> bool {
        self.run.as_ref().expect("a run").1
    }
}

/// Every request gets its standard answer after two minutes.
fn answering(label: &str) -> Rig {
    let rig = Rig::new(label);
    good_answers(&rig);
    rig
}

fn good_answers(rig: &Rig) {
    rig.tf
        .wild(|seen| A::After(Duration::from_mins(2), Box::new(call(&seen.key).1)));
}

fn sent(rig: &Rig) -> Vec<String> {
    rig.tf.requests().into_iter().map(|seen| seen.key).collect()
}

fn lines<'a>(heard: &'a [String], what: &str) -> Vec<&'a String> {
    heard.iter().filter(|line| line.contains(what)).collect()
}

fn folders(rig: &Rig) -> Vec<String> {
    let Ok(runs) = std::fs::read_dir(rig.home.d().join("runs")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = runs
        .map(|run| run.expect("a run").file_name().into_string().expect("text"))
        .collect();
    names.sort();
    names
}

fn meta(rig: &Rig, run: &str) -> String {
    let file = rig.home.d().join("runs").join(run).join("meta.json");
    std::fs::read_to_string(file).expect("meta.json")
}

#[tokio::test(start_paused = true)]
async fn t56_the_order_of_the_steps_and_the_log() {
    let rig = answering("t56");
    let mut script = Script::new(&rig);
    let tf = rig.tf.clone();
    rig.checks.say(move |_| {
        if tf.requests().len() >= 4 {
            Err(Pause::Input)
        } else {
            Ok(())
        }
    });
    listen();
    let first = go(&rig, &mut script).await;
    first.assert("a pause in step 5", "Paused(Input)", 5);
    assert!(!first.resumed());
    rig.checks.clear();
    let second = go(&rig, &mut script).await;
    second.assert("every step again", "Applied", 7);
    assert_eq!((second.id(), second.resumed()), (first.id(), true));
    assert_eq!(sent(&rig), KEYS, "an answer it has is used again");
    rig.assert_spent("SHORT", N22, 58_000);

    let heard = heard();
    let messages = [
        "dream state was recovered",
        "a dream run began",
        "a dream run paused",
    ];
    let ends = ["a dream run ended", "old dream answers were trimmed"];
    let row: Vec<&str> = heard
        .iter()
        .filter_map(|line| {
            messages
                .iter()
                .chain(&ends)
                .find(|what| line.contains(**what))
        })
        .copied()
        .collect();
    let want = [
        messages[0],
        messages[1],
        messages[2],
        messages[0],
        messages[1],
        ends[0],
        ends[1],
    ];
    assert_eq!(row, want, "one line each: {heard:#?}");
    assert!(lines(&heard, messages[2])[0].contains("why=Input"));
    assert!(lines(&heard, messages[1])[1].contains("resumed=true"));
    assert!(lines(&heard, ends[0])[0].contains("Applied"));
    let calls = lines(&heard, "a dream call ended");
    assert_eq!(calls.len(), 5);
    for line in calls {
        for field in ["role=", "tier=", "input=", "output=", "ms="] {
            assert!(line.contains(field), "{field}: {line}");
        }
    }
    assert!(!heard.iter().any(|line| line.contains(MARK)), "QUIET");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t56_the_model_steps_end_and_the_others_go_on() {
    let mut rig = answering("t56over");
    rig.over = true;
    rig.tf.answer([A::Ok(18_000, 16_001)]);
    let mut script = Script::new(&rig);
    script.calls[0].1 = &["r1", "r2"];
    go(&rig, &mut script)
        .await
        .assert("the budget", "Applied", 7);
    assert_eq!(sent(&rig), ["r1"]);

    let mut rig = answering("t56share");
    rig.cap = 50_000;
    let mut script = Script::new(&rig);
    go(&rig, &mut script)
        .await
        .assert("reading's share", "Applied", 7);
    assert_eq!(
        sent(&rig),
        ["g1", "a1", "s1", "v1"],
        "34,000 are over the share"
    );
    rig.finish();

    for (what, no) in [("quota", DAY), ("key", BAD_KEY), ("model", NO_MODEL)] {
        let rig = answering("t56no");
        rig.tf.answer([A::Ok(18_000, 9_000), no]);
        let mut script = Script::new(&rig);
        go(&rig, &mut script).await.assert(what, "Applied", 7);
        assert_eq!(sent(&rig), ["r1", "g1"], "{what}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t56_a_step_that_fails_ends_the_stretch() {
    let rig = answering("t56fail");
    let mut script = Script::new(&rig);
    listen();
    let mut id = None;
    for (n, step) in ALL.into_iter().enumerate() {
        script.breaks = Some(step);
        let went = go(&rig, &mut script).await;
        went.assert(step.as_str(), "Failed(Some(NotAllowed))", n + 1);
        assert_eq!(went.resumed(), n > 0, "{step:?}");
        assert_eq!(
            id.get_or_insert(went.id().to_owned()),
            went.id(),
            "{step:?}"
        );
    }
    let heard = heard();
    assert_eq!(lines(&heard, "a dream run failed").len(), 7);
    assert_eq!(
        lines(&heard, "were trimmed").len(),
        0,
        "only a finished run trims"
    );
    script.breaks = None;
    go(&rig, &mut script)
        .await
        .assert("it goes on", "Applied", 7);
    assert_eq!(sent(&rig), KEYS, "nothing is paid for twice");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t56_three_errors_in_a_row_leave_the_run_open() {
    let rig = Rig::new("t56errors");
    rig.tf.answer([
        A::Fails(500, None),
        A::Fails(500, None),
        A::Fails(500, None),
    ]);
    let mut script = Script::new(&rig);
    let went = go(&rig, &mut script).await;
    went.assert("S7", "Failed(None)", 2);
    assert_eq!(rig.spent(N22), 0);
    good_answers(&rig);
    let again = go(&rig, &mut script).await;
    again.assert("the next try", "Applied", 7);
    assert_eq!((again.id(), again.resumed()), (went.id(), true));
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t03_recover_before_and_trim_after_a_finished_run() {
    let rig = answering("t03");
    let old = rig.begin();
    answers(&old);
    let file = rig.home.d().join("runs").join(old.id().as_str());
    let file = file.join("observations.jsonl");
    old.drop_run(svapna_dream::EndReason::Cancelled)
        .expect("drop");
    drop(old);
    tokio::time::advance(Duration::from_hours(91 * 24)).await;

    let mut script = Script::empty(&rig);
    script.after = Some((Labels, Pause::Task));
    go(&rig, &mut script)
        .await
        .assert("paused", "Paused(Task)", 3);
    assert!(file.exists(), "a pause trims nothing");
    rig.checks.clear();
    (script.after, script.breaks) = (None, Some(Promotions));
    let failed = go(&rig, &mut script).await;
    failed.assert("failed", "Failed(Some(NotAllowed))", 6);
    assert!(file.exists(), "a failure trims nothing");

    script.breaks = None;
    rig.world.seam.refuse("delete runs/R/observations.jsonl");
    listen();
    go(&rig, &mut script)
        .await
        .assert("a trim that fails", "Empty", 7);
    let warned = heard();
    assert_eq!(lines(&warned, "weren't trimmed").len(), 1, "{warned:?}");
    let runs = rig.state.runs().expect("runs");
    assert_eq!(runs.last().map(|run| run.end), Some(RunEnd::Empty));
    assert!(file.exists());
    rig.world.seam.calm();
    go(&rig, &mut script)
        .await
        .assert("the next one", "Empty", 7);
    assert!(!file.exists(), "with the time of the clock");
}

#[tokio::test(start_paused = true)]
async fn t18_a_fact_at_every_step_boundary() {
    let rig = answering("t18");
    let mut script = Script::new(&rig);
    let mut id = None;
    for why in PAUSES {
        for (n, step) in ALL[..6].iter().enumerate() {
            rig.checks.clear();
            script.after = Some((*step, why));
            let went = go(&rig, &mut script).await;
            went.assert(step.as_str(), &format!("Paused({why:?})"), n + 1);
            assert_eq!(id.get_or_insert(went.id().to_owned()), went.id());
            let does = format!("does {}", step.as_str());
            let at = went
                .order
                .iter()
                .position(|line| *line == does)
                .expect("it ran");
            let after = &went.order[at + 1..];
            let last = after.iter().rposition(|line| line.starts_with("request"));
            let rest = &after[last.map_or(0, |last| last + 1)..];
            let asks = rest
                .iter()
                .filter(|line| line.starts_with("check") || *line == "count");
            assert!(asks.count() <= 1, "{why:?} after {step:?}: {rest:?}");
        }
    }
    rig.checks.clear();
    script.after = None;
    go(&rig, &mut script).await.assert("the end", "Applied", 7);
    assert_eq!(sent(&rig), KEYS);
    assert_eq!(folders(&rig).len(), 1);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t18_a_fact_while_a_call_is_in_flight() {
    let rig = answering("t18flight");
    let mut script = Script::new(&rig);
    let mut paid = 0;
    let costs = [27_000, 5_000, 7_000, 8_000, 11_000];
    for (n, cost) in costs.into_iter().enumerate() {
        let why = PAUSES[n];
        let paused = format!("Paused({why:?})");
        let checks = Arc::clone(&rig.checks);
        rig.tf.at_count(move || checks.pause(why));
        let went = go(&rig, &mut script).await;
        assert_eq!(went.ending, paused, "during a count");
        assert_eq!(rig.tf.requests().len(), n, "its request doesn't leave");

        rig.checks.clear();
        let checks = Arc::clone(&rig.checks);
        rig.tf.at_request(move || checks.pause(why));
        let went = go(&rig, &mut script).await;
        assert_eq!(went.ending, paused, "during call {n}");
        assert_eq!(sent(&rig), KEYS[..=n], "it is the last one");
        paid += cost;
        rig.assert_spent("its answer is paid for and settled", N22, paid);
        rig.checks.clear();
    }
    go(&rig, &mut script)
        .await
        .assert("nothing is left to ask", "Applied", 7);
    assert_eq!(sent(&rig), KEYS);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t18_a_fact_that_is_over_by_the_next_step_still_pauses() {
    for (n, step) in [(0, 2), (1, 4), (3, 5)] {
        let rig = answering("t18short");
        let mut script = Script::new(&rig);
        for _ in 0..n {
            let checks = Arc::clone(&rig.checks);
            rig.tf.at_request(move || checks.pause(Pause::Input));
            go(&rig, &mut script).await;
            rig.checks.clear();
        }
        let checks = Arc::clone(&rig.checks);
        rig.tf.at_count(move || {
            let mut once = Some(Pause::Task);
            checks.say(move |_| once.take().map_or(Ok(()), Err));
        });
        let went = go(&rig, &mut script).await;
        went.assert("a task of a moment", "Paused(Task)", step);
        assert_eq!(rig.checks_say(), Ok(()), "it is over");
        assert_eq!(sent(&rig), KEYS[..n], "its request doesn't leave");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t20_nothing_interrupts_the_build() {
    for why in PAUSES {
        let rig = answering("t20");
        let checks = Arc::clone(&rig.checks);
        rig.world.seam.on("built", move || checks.pause(why));
        let before = rig.world.at();
        let mut script = Script::new(&rig);
        let went = go(&rig, &mut script).await;
        went.assert("t20", "Applied", 7);
        assert_eq!(rig.checks_say(), Err(why), "it did turn true");
        let does = went.order.iter().position(|line| line == "does build");
        let rest = &went.order[does.expect("the build")..];
        assert!(
            !rest.iter().any(|line| line.starts_with("check")),
            "{rest:?}"
        );
        assert_ne!(rig.world.at(), before, "memory has the night's change");
    }
}

#[tokio::test(start_paused = true)]
async fn t20_memory_is_held_inside_the_build() {
    let rig = answering("t20held");
    let mut script = Script::new(&rig);
    let outside = rig.home.lab.outside();
    let live = rig.home.lab.live_file();
    rig.world
        .seam
        .on("checked", move || put(&live, format!("{outside}\n")));
    let went = go(&rig, &mut script).await;
    went.assert("held", "Paused(Memory)", 7);
    rig.world.seam.drop_acts();
    assert_eq!(rig.world.mem.status().state, StateName::Held);

    let waits = go(&rig, &mut script).await;
    waits.assert("still held", "Paused(Memory)", 0);
    rig.world.put_back();
    let again = go(&rig, &mut script).await;
    again.assert("after the user's answer", "Applied", 7);
    assert_eq!((again.id(), again.resumed()), (went.id(), true));
    assert_eq!(sent(&rig), KEYS, "no answer is paid for again");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t26_a_cap_of_0() {
    let mut rig = answering("t26");
    rig.cap = 0;
    let mut script = Script::new(&rig);
    go(&rig, &mut script).await.assert("cap 0", "Applied", 7);
    assert_eq!(rig.tf.all().len(), 0, "no request and no count");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t09_an_open_run_is_carried_on_for_seven_days() {
    let rig = answering("t09");
    let mut script = Script::new(&rig);
    script.breaks = Some(Build);
    let failed = "Failed(Some(NotAllowed))";
    let first = go(&rig, &mut script).await;
    first.assert("Tue 22:05", failed, 7);
    let week = Duration::from_hours(7 * 24);
    tokio::time::advance(week.saturating_sub(rig.wall.elapsed())).await;
    let last = go(&rig, &mut script).await;
    last.assert("exactly 7 days", failed, 7);
    assert_eq!((last.id(), last.resumed()), (first.id(), true));
    assert_eq!(sent(&rig), KEYS, "nothing is asked again");

    tokio::time::advance(Duration::from_millis(1)).await;
    let new = go(&rig, &mut script).await;
    new.assert("a moment more", failed, 7);
    assert_ne!(new.id(), first.id());
    assert!(!new.resumed());
    assert!(meta(&rig, first.id()).contains("cancelled"));
    assert!(!meta(&rig, new.id()).contains("cancelled"));
    assert_eq!(folders(&rig).len(), 2);
    assert_eq!(
        sent(&rig),
        [KEYS, KEYS].concat(),
        "the new run asks for itself"
    );
    rig.assert_spent("N22", N22, 58_000);
    rig.assert_spent("N29", "2026-12-29", 58_000);
    let next = go(&rig, &mut script).await;
    assert_eq!(
        (next.id(), next.resumed()),
        (new.id(), true),
        "one open run"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn x14_a_run_that_cant_begin_does_nothing() {
    let rig = answering("x14");
    let ledger = rig.home.d().join("ledger.jsonl");
    put(&ledger, "not a line\nnot a line\n");
    let mut script = Script::new(&rig);
    listen();
    let went = go(&rig, &mut script).await;
    went.assert("damaged", "Failed(Unavailable)", 0);
    assert!(went.run.is_none());
    std::fs::remove_file(&ledger).expect("the damage");

    rig.home.lab.moved();
    rig.world.reader.check_live(far()).expect("a look");
    let went = go(&rig, &mut script).await;
    went.assert("held", "Paused(Memory)", 0);
    assert!(went.run.is_none());
    rig.world.put_back();
    put(&rig.home.lab.planted(), "x");
    assert_eq!(rig.world.mem.recheck(None).state, StateName::Unavailable);
    go(&rig, &mut script)
        .await
        .assert("unavailable", "Paused(Memory)", 0);
    std::fs::remove_file(rig.home.lab.planted()).expect("the plant");
    assert_eq!(rig.world.mem.recheck(None).state, StateName::Ok);
    assert_eq!(folders(&rig), [] as [&str; 0], "no run folder");
    assert_eq!(lines(&heard(), "were trimmed").len(), 0);

    let busy = rig.begin();
    let went = go(&rig, &mut script).await;
    went.assert("another one works", "Failed(Some(Busy))", 0);
    drop(busy);
    rig.checks.pause(Pause::Task);
    go(&rig, &mut script)
        .await
        .assert("a task came first", "Paused(Task)", 0);
    assert_eq!(rig.tf.all().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn t44_a_run_keeps_what_started_it() {
    for (trigger, word) in [(Trigger::Now, "now"), (Trigger::Schedule, "schedule")] {
        let rig = answering("t44");
        let mut script = Script::empty(&rig);
        script.breaks = Some(Labels);
        let went = go_as(&rig, &mut script, trigger).await;
        let field = format!("\"trigger\":\"{word}\"");
        assert!(meta(&rig, went.id()).contains(&field), "{word}");
        script.breaks = None;
        let other = if trigger == Trigger::Now {
            Trigger::Schedule
        } else {
            Trigger::Now
        };
        go_as(&rig, &mut script, other)
            .await
            .assert(word, "Empty", 7);
        assert!(
            meta(&rig, went.id()).contains(&field),
            "whoever finishes it (S1)"
        );
    }
}
