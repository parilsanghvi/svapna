//! T-D6-34: never past the cap, whatever happens; TRUE is added up from the transport's log alone.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use svapna_dream::{EndReason, Fault, Pause};

use crate::lab::full;
use crate::rig::*;
use crate::tf::*;

const LINES: &str = "append runs/R/debates.jsonl";
const DAY_LONG: Duration = Duration::from_hours(24);

/// A xorshift generator with a fixed seed.
#[derive(Clone)]
pub struct Draw(pub u64);

impl Draw {
    pub fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    pub fn one_in(&mut self, times: u64) -> bool {
        self.below(times) == 0
    }

    pub fn of<T: Copy>(&mut self, all: &[T]) -> T {
        let count = u64::try_from(all.len()).expect("small");
        all[usize::try_from(self.below(count)).expect("small")]
    }
}

/// Any answer; one that reports more than was set aside only when `may_pass`.
fn any_answer(draw: &mut Draw, seen: &Seen, may_pass: bool) -> A {
    let input = seen.reserved - seen.limit;
    let output = draw.below(seen.limit + 1);
    match draw.below(40) {
        0 if may_pass => A::Ok(input + 1, seen.limit),
        1 if may_pass => A::Cut(input, seen.limit + 1 + draw.below(50_000)),
        2 | 3 => A::Full,
        4 => A::Full429,
        5 | 6 => A::Fails(500, None),
        7 => A::Fails(503, None),
        8 => A::Offline,
        9 | 10 => A::Never,
        11 => A::Cut(input, 0),
        12 => A::NoUsage,
        13 => A::Blocked(input),
        14 | 15 => BAD,
        16 if draw.one_in(9) => DAY,
        16 if draw.one_in(9) => BAD_KEY,
        16 if draw.one_in(9) => NO_MODEL,
        17 => A::Minute("20s"),
        18 => A::Useless(input, output),
        19 | 20 => A::Limit(input, seen.limit),
        21 => A::After(Duration::from_mins(9), Box::new(A::Ok(input, output))),
        22 => A::Ok(input / 2, output),
        _ => A::Ok(input, output),
    }
}

fn any_question(draw: &mut Draw, n: u64) -> Q {
    let key = format!(
        "q{}",
        if draw.one_in(6) {
            n.saturating_sub(1)
        } else {
            n
        }
    );
    let more = draw.below(60_000);
    let input = draw.of(&[0, 1, 10, 300, 3_000, 20_000, 90_000, more]);
    let limit = draw.of(&[1, 100, 300, 8_000, 16_000, 65_000]);
    match draw.below(5) {
        0 | 1 => Q::read(&key, input, limit),
        2 | 3 => Q::debate(&key, input, limit),
        _ => Q::skeptic(&key, input, limit),
    }
}

/// What a history adds to the counts that show it wasn't empty.
#[derive(Default)]
struct Made {
    requests: usize,
    passed: usize,
    kills: usize,
}

/// Fails if a request broke the rules at the moment it was sent.
fn check_log(what: &str, rig: &Rig, made: &mut Made) {
    let mut nights = BTreeMap::<String, (u64, u64, bool)>::new();
    let share = rig.cap - rig.cap.div_ceil(3);
    if rig.cap == 0 {
        assert_eq!(rig.tf.all().len(), 0, "{what}: a cap of 0");
    }
    for seen in rig.tf.requests() {
        let (reading, all, over) = nights.entry(seen.night.clone()).or_default();
        assert!(
            !*over,
            "{what}: a request after the night was over: {seen:?}"
        );
        assert!(
            *all + seen.reserved <= rig.cap,
            "{what}: {all} and {}",
            seen.reserved
        );
        *all += seen.cost;
        if seen.reading {
            assert!(
                *reading + seen.reserved <= share,
                "{what}: {reading} and {}",
                seen.reserved
            );
            *reading += seen.cost;
        }
        *over = seen.cost > seen.reserved;
        made.requests += 1;
        made.passed += usize::from(*over);
    }
    for (night, (_, all, _)) in nights {
        assert!(
            rig.spent(&night) >= all,
            "{what}: SPENT of {night} is below {all}"
        );
    }
}

/// How the daemon ends, or what goes wrong at a line of spending.
#[derive(Clone, Copy)]
enum Cut {
    Between,
    InCount,
    InFlight,
    InWait,
    Line(fn() -> Fault),
    Done(fn() -> Fault),
}

fn refused() -> Fault {
    Fault::Refuse(full())
}
fn reported() -> Fault {
    Fault::Report(full())
}
fn half() -> Fault {
    Fault::Keep(25)
}

const CUTS: [Cut; 9] = [
    Cut::Between,
    Cut::InCount,
    Cut::InFlight,
    Cut::InWait,
    Cut::Line(refused),
    Cut::Line(reported),
    Cut::Line(half),
    Cut::Done(refused),
    Cut::Done(half),
];

/// One question that is cut or meets a fault.
async fn cut(rig: &Rig, caller: &mut svapna_dream::Caller<'_>, q: &Q, at: Cut) {
    let seam = rig.world.seam.clone();
    match at {
        Cut::Between => return,
        Cut::InCount => rig.tf.count([N::Never]),
        Cut::InFlight => rig.tf.answer([A::Never]),
        Cut::InWait => rig.tf.answer([A::Full]),
        Cut::Line(fault) => seam.fault(LINES, fault),
        Cut::Done(fault) => rig.tf.at_request(move || seam.fault(LINES, fault)),
    }
    let _ = tokio::time::timeout(Duration::from_secs(10), try_ask(caller, q)).await;
    rig.tf.drop_script();
    rig.world.seam.calm();
}

async fn history(what: &str, rig: &mut Rig, draw: &mut Draw, made: &mut Made) {
    let _ = std::fs::remove_dir_all(rig.home.d());
    rig.drop_meter();
    rig.restart();
    rig.tf.drop_log();
    rig.cap = draw.of(&[0, 1, 999, 100_000, 150_000, 5_000_000]);
    tokio::time::advance(DAY_LONG + Duration::from_mins(draw.below(24 * 60))).await;
    // An overrun whose `done` is lost can't be known afterwards, so the two never meet.
    let may_pass = Arc::new(AtomicBool::new(true));
    rig.tf.wild({
        let (mut draw, may_pass) = (Draw(draw.below(u64::MAX) | 1), Arc::clone(&may_pass));
        move |seen| any_answer(&mut draw, seen, may_pass.load(Ordering::Relaxed))
    });
    rig.tf.wild_count({
        let mut draw = Draw(draw.below(u64::MAX) | 1);
        move || match draw.below(12) {
            0 => N::Status(500),
            1 => N::Is(draw.below(5_000)),
            2 => N::Late(draw.below(200)),
            _ => N::True,
        }
    });
    rig.checks.say({
        let mut draw = Draw(draw.below(u64::MAX) | 1);
        move |model| match draw.below(60) {
            0 | 1 => Err(Pause::Input),
            2 if model == SKEPTIC => Err(Pause::Provider),
            _ => Ok(()),
        }
    });
    let calls = 1 + draw.below(60);
    let mut n = 0;
    while n < calls {
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let mut killed = false;
        for _ in 0..=draw.below(15) {
            n += 1;
            let q = any_question(draw, n);
            if draw.one_in(12) {
                let at = draw.of(&CUTS);
                may_pass.store(!matches!(at, Cut::Done(_)), Ordering::Relaxed);
                cut(rig, &mut caller, &q, at).await;
                may_pass.store(true, Ordering::Relaxed);
                killed = !matches!(at, Cut::Line(_) | Cut::Done(_)) || draw.one_in(2);
                if killed {
                    break;
                }
            } else {
                let _ = ask(&mut caller, &q).await;
            }
            if draw.one_in(25) {
                tokio::time::advance(DAY_LONG).await;
            }
        }
        if !killed && draw.one_in(4) {
            run.drop_run(EndReason::Cancelled).expect("drop");
        }
        drop(run);
        if killed {
            made.kills += 1;
            let mut nights: Vec<String> = rig.tf.all().into_iter().map(|seen| seen.night).collect();
            nights.dedup();
            let spent = |rig: &Rig| {
                nights
                    .iter()
                    .map(|night| rig.spent(night))
                    .collect::<Vec<_>>()
            };
            let before = spent(rig);
            rig.restart();
            assert_eq!(spent(rig), before, "{what}: a restart changed SPENT");
        }
    }
    check_log(what, rig, made);
}

async fn histories(seed: u64) {
    let mut rig = Rig::at(&format!("t34-{seed}"), TUE_2205, 0.5);
    let mut draw = Draw(0x5EED_0000 + seed);
    let mut made = Made::default();
    for n in 0..500 {
        let what = format!("seed {seed}, history {n}");
        history(&what, &mut rig, &mut draw, &mut made).await;
    }
    rig.tf.assert_done();
    let Made {
        requests,
        passed,
        kills,
    } = made;
    println!("seed {seed}: {requests} requests, {passed} past their reservation, {kills} kills");
    assert!(
        requests > 2_000 && passed > 20 && kills > 200,
        "{requests} {passed} {kills}"
    );
}

#[tokio::test(start_paused = true)]
async fn t34_random_histories_1() {
    histories(1).await;
}

#[tokio::test(start_paused = true)]
async fn t34_random_histories_2() {
    histories(2).await;
}

#[tokio::test(start_paused = true)]
async fn t34_random_histories_3() {
    histories(3).await;
}

#[tokio::test(start_paused = true)]
async fn t34_random_histories_4() {
    histories(4).await;
}
