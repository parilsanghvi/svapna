//! 10,000 random sets of facts against the spec's own words, worked out here without svapna's rules.

use std::time::Duration;

use svapna_dream::{
    DreamFacts as Facts, Due, Failures, MemoryIs, Pause, Way, due, go_on, night_of, stay_awake,
    timer,
};

use crate::facts::*;
use crate::random::Draw;

const ROUNDS: usize = 10_000;

/// The failed tries as the oracle keeps them.
#[derive(Debug, Clone, Copy)]
struct Tries {
    count: usize,
    at: Duration,
}

fn seconds(draw: &mut Draw, most: u64) -> Duration {
    Duration::from_secs(draw.below(most))
}

/// Since when something has held: often about ten minutes, or not at all.
fn since(draw: &mut Draw, now: Duration) -> Option<Duration> {
    let ago = match draw.below(8) {
        0 => return None,
        1 => Duration::ZERO,
        2 => Duration::from_secs(599 + draw.below(3)),
        3 => seconds(draw, 700),
        _ => 10 * MINUTE + seconds(draw, 90_000),
    };
    Some(now.saturating_sub(ago))
}

fn any(draw: &mut Draw) -> (Facts, Tries) {
    let into = seconds(draw, 3 * 86_400);
    let now = tick("21 10:00") + into;
    let wall = at("21 10:00") + into;
    let mostly = |draw: &mut Draw| !draw.one_in(8);
    let tries = Tries {
        count: usize::try_from(draw.below(8))
            .expect("small")
            .saturating_sub(4),
        at: now.saturating_sub(seconds(draw, 5 * 3_600)),
    };
    let mut failures = Failures::default();
    for _ in 0..tries.count {
        failures.add(
            tries.at,
            night_of(&HOME, wall - now.saturating_sub(tries.at)),
        );
    }
    let ended = (0..draw.below(3)).map(|_| wall - seconds(draw, 3 * 86_400));
    let ended = ended.collect();
    let facts = Facts {
        now: wall,
        tick: now,
        on: draw.of(&[
            Some(true),
            Some(true),
            Some(true),
            Some(true),
            Some(true),
            Some(false),
            None,
        ]),
        agreed_at: (!draw.one_in(4)).then(|| wall - seconds(draw, 4 * 86_400)),
        keep_awake: draw.one_in(2),
        ended,
        failures,
        wish: draw.one_in(6),
        input: since(draw, now).unwrap_or(now),
        up: since(draw, now).unwrap_or(now),
        no_task: since(draw, now),
        mains: since(draw, now),
        memory: draw.of(&[
            MemoryIs::Ok,
            MemoryIs::Ok,
            MemoryIs::Ok,
            MemoryIs::Ok,
            MemoryIs::Held,
            MemoryIs::Unavailable,
        ]),
        provider_agreed: mostly(draw),
        purge: draw.one_in(8),
        window: draw.one_in(2),
        note_waits: draw.one_in(3),
        stopped: false,
        finish: false,
        daily: None,
    };
    (facts, tries)
}

/// The number of the night: a local day from 22:00 to 22:00.
fn night(at: std::time::SystemTime) -> u64 {
    (local_seconds(at) + 2 * 3_600) / 86_400
}

/// S4 and O1: what no run ever does without.
fn allowed(f: &Facts) -> bool {
    f.on == Some(true) && f.provider_agreed && !f.purge && f.memory == MemoryIs::Ok
}

/// S3.
fn quiet(f: &Facts) -> bool {
    let held = |since: Duration| f.tick.saturating_sub(since) >= 10 * MINUTE;
    held(f.input) && held(f.up) && f.no_task.is_some_and(held) && f.mains.is_some_and(held)
}

/// S8.
fn by_day(f: &Facts) -> bool {
    let hour = local_seconds(f.now) % 86_400 / 3_600;
    let of_the_yes = f.agreed_at.is_some_and(|yes| night(yes) == night(f.now));
    let free = f.no_task.is_some() && f.mains.is_some();
    !f.keep_awake && f.window && free && (5..22).contains(&hour) && !of_the_yes
}

/// S7.
fn held_back(f: &Facts, tries: Tries) -> bool {
    let ago = f.tick.saturating_sub(tries.at);
    match tries.count {
        0 => false,
        1 => ago < HOUR,
        2 => ago < 3 * HOUR,
        _ => night(f.now - ago) == night(f.now),
    }
}

fn had(f: &Facts) -> bool {
    f.ended.iter().any(|at| night(*at) == night(f.now))
}

#[test]
fn p1_p4_a_run_starts_only_when_the_spec_says_so() {
    let mut draw = Draw(0x5EED_D601);
    let mut starts = [0; 3];
    for round in 0..ROUNDS {
        let (f, tries) = any(&mut draw);
        let got = due(&HOME, &f);
        let free = allowed(&f) && f.no_task.is_some();
        let own = free && !had(&f) && !held_back(&f, tries);
        let want = if f.wish {
            free.then_some(Way::Wish)
        } else if own && by_day(&f) {
            Some(Way::Window)
        } else {
            (own && quiet(&f)).then_some(Way::Idle)
        };
        let way = if let Due::Start(way) = got {
            Some(way)
        } else {
            None
        };
        assert_eq!(way, want, "{round}: {f:?}, {tries:?}");
        if let Some(way) = way {
            assert!(f.on == Some(true) && f.memory == MemoryIs::Ok && f.no_task.is_some());
            assert!(way == Way::Wish || f.mains.is_some(), "{round}: on battery");
            assert_eq!(go_on(&HOME, &f, way), Ok(way), "{round}: p6");
            starts[way as usize] += 1;
        }
        assert_eq!(got == Due::Off, f.on != Some(true), "{round}");
        let done = f.on == Some(true) && !f.wish && had(&f);
        assert_eq!(matches!(got, Due::Done { .. }), done, "{round}: {f:?}");
    }
    assert!(starts.iter().all(|count| *count > 100), "{starts:?}");
}

#[test]
fn p1_p4_a_run_goes_on_only_when_the_spec_says_so() {
    let mut draw = Draw(0x5EED_D602);
    let mut goes = 0;
    for round in 0..ROUNDS {
        let (f, _) = any(&mut draw);
        for way in WAYS {
            let away = f.tick.saturating_sub(f.input) >= MINUTE;
            let want = if !allowed(&f) || f.no_task.is_none() {
                None
            } else if f.wish {
                Some(Way::Wish)
            } else if f.mains.is_none() {
                None
            } else if by_day(&f) {
                Some(Way::Window)
            } else if way == Way::Idle {
                away.then_some(Way::Idle)
            } else {
                quiet(&f).then_some(Way::Idle)
            };
            let got = go_on(&HOME, &f, way);
            assert_eq!(got.ok(), want, "{round}, {way:?}: {f:?}");
            if let Err(why) = got {
                let holds = match why {
                    Pause::Input => allowed(&f) && f.no_task.is_some() && f.mains.is_some(),
                    Pause::Task => f.no_task.is_none(),
                    Pause::Battery => f.mains.is_none() && !f.wish,
                    Pause::Memory => f.memory != MemoryIs::Ok,
                    Pause::Off => f.on != Some(true),
                    Pause::Provider => !f.provider_agreed,
                    Pause::Purge => f.purge,
                    Pause::DailyLimit => f.daily.is_some(),
                };
                assert!(holds, "{round}, {way:?}: {why:?} isn't so: {f:?}");
            }
            goes += usize::from(got.is_ok());
        }
    }
    assert!(goes > 3_000, "{goes}");
}

#[test]
fn p2_the_pc_is_kept_awake_only_when_the_spec_says_so() {
    let mut draw = Draw(0x5EED_D603);
    let mut held = [0; 2];
    for round in 0..ROUNDS {
        let (f, tries) = any(&mut draw);
        for working in [false, true] {
            let may = f.keep_awake && allowed(&f) && f.no_task.is_some() && f.mains.is_some();
            let is_due = f.wish || (!had(&f) && !held_back(&f, tries));
            let got = stay_awake(&HOME, &f, working);
            assert_eq!(got, may && (working || is_due), "{round}, {working}: {f:?}");
            assert!(!got || (f.mains.is_some() && f.keep_awake && f.on == Some(true)));
            held[usize::from(working)] += usize::from(got);
        }
    }
    assert!(held.iter().all(|count| *count > 200), "{held:?}");
}

#[test]
fn p3_the_timer_never_waits_more_than_an_hour() {
    let mut draw = Draw(0x5EED_D604);
    let mut set = 0;
    for round in 0..ROUNDS {
        let (f, _) = any(&mut draw);
        let got = timer(&HOME, &f);
        assert!(got.is_none_or(|wait| wait <= HOUR), "{round}: {got:?}");
        let none = !f.note_waits && (f.on != Some(true) || f.memory != MemoryIs::Ok);
        assert_eq!(got.is_none(), none, "{round}: {f:?}");
        if let (Some(wait), true) = (got, f.note_waits) {
            let since = (local_seconds(f.now) + 19 * 3_600) % 86_400;
            assert!(
                wait <= Duration::from_secs(86_400 - since),
                "{round}: past the note's 05:00"
            );
        }
        set += usize::from(got.is_some());
    }
    assert!(set > 5_000, "{set}");
}

#[test]
fn p5_a_run_starts_at_the_very_moment_it_was_promised() {
    let mut draw = Draw(0x5EED_D605);
    let mut waited = 0;
    for round in 0..ROUNDS {
        let (f, _) = any(&mut draw);
        let (Due::Wait {
            until: Some(until), ..
        }
        | Due::Done { until }) = due(&HOME, &f)
        else {
            continue;
        };
        assert!(until > f.tick, "{round}: {f:?}");
        let later = |tick: Duration| {
            let mut later = f.clone();
            later.now += tick.abs_diff(f.tick);
            later.tick = tick;
            later
        };
        let before = due(
            &HOME,
            &later(until.saturating_sub(Duration::from_millis(1))),
        );
        assert!(
            !matches!(before, Due::Start(_)),
            "{round}: too early: {f:?}"
        );
        let then = due(&HOME, &later(until));
        if matches!(due(&HOME, &f), Due::Wait { .. }) {
            assert!(matches!(then, Due::Start(_)), "{round}: {then:?}, {f:?}");
        } else {
            assert!(!matches!(then, Due::Done { .. }), "{round}: a new night");
        }
        waited += 1;
    }
    assert!(waited > 1_000, "{waited}");
}
