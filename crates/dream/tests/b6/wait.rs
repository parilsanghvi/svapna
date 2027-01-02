//! T-USE-41 and 46: the one wait for midnight, and limits that can't be read.

use std::time::Duration;

use svapna_dream::note::NotDoneWhy;
use svapna_dream::{Due, NowAnswer, Pause, WaitingFor, stay_awake, timer};
use svapna_store::Clock as _;

use crate::facts::{HOME, HOUR, at, tick};
use crate::pc::*;

/// T-USE-41, the first table: what is used at 22:05, and what goes out before midnight.
#[tokio::test(start_paused = true)]
async fn t41_the_day_is_used_up() {
    type Used = (u64, u64);
    type Sent = (usize, usize);
    const CALLS: [Option<u64>; 2] = [Some(500), None];
    const TOKENS: [Option<u64>; 2] = [None, Some(2_000_000)];
    let rows: [([Option<u64>; 2], Used, Sent, bool); 8] = [
        (CALLS, (449, 1), (1, 1), true),
        (CALLS, (450, 1), (0, 0), false),
        (CALLS, (451, 1), (0, 0), false),
        (TOKENS, (1, 1_780_000), (0, 1), true),
        (TOKENS, (1, 1_799_999), (0, 1), true),
        (TOKENS, (1, 1_800_000), (0, 0), false),
        (TOKENS, (1, 1_800_001), (0, 0), false),
        ([Some(500), Some(2_000_000)], (10, 1_800_001), (0, 0), false),
    ];
    for provider in BOTH {
        let mut pc = Pc::new("use41", provider);
        for (row, (limit, used, sent, has_begun)) in rows.into_iter().enumerate() {
            let what = format!("{provider:?}, {used:?}");
            pc.limit(provider, limit);
            pc.others(used.0, used.1);
            let work = (0..4).map(|n| Job::One(format!("w{row}-{n}"), BIG));
            pc.work = work.collect();
            pc.work_on().await;
            assert_eq!(pc.sent(provider), sent, "{what}");
            assert_eq!(pc.held(), Some(has_begun), "{what}");
            pc.until_midnight().await;
            assert_eq!(pc.requests(), 4, "{what}");
            assert_eq!(pc.held(), None, "{what}");
            assert_eq!(pc.facts.ended.last(), Some(&pc.now()), "{what}");
            assert_eq!(pc.not_done, [], "{what}");
            pc.assert_asked_once();
            // The day after the midnight just past has use of its own.
            pc.tomorrow().await;
            pc.tomorrow().await;
        }
    }
}

/// A PC at 22:05 with 451 of 500 calls used.
fn full(provider: svapna_provider::ProviderId) -> Pc {
    let mut pc = Pc::new("use41w", provider);
    pc.lim(500, None);
    pc.others(451, 1);
    pc.work = ones(4, BIG);
    pc
}

/// T-USE-41: what ends the wait.
#[tokio::test(start_paused = true)]
async fn t41_when_it_begins() {
    for provider in BOTH {
        let mut pc = full(provider);
        pc.typed = at("22 23:55");
        pc.until("23 01:00").await;
        assert_eq!((pc.requests(), pc.nights), (4, 1));
        assert_eq!(pc.facts.ended.last(), Some(&at("23 00:05")));

        for limit in [Some(1_000), None] {
            let mut pc = full(provider);
            pc.until("22 22:30").await;
            assert_eq!((pc.sent(provider), pc.held()), ((0, 0), Some(false)));
            pc.lim(limit, None);
            pc.work_on().await;
            assert_eq!((pc.requests(), pc.nights), (4, 1), "{limit:?}");
        }
    }
}

/// T-USE-41: a missed night that is made up by day is one run, and the night's.
#[tokio::test(start_paused = true)]
async fn t41_a_missed_night_by_day() {
    for provider in BOTH {
        let mut pc = Pc::new("use41d", provider);
        pc.asleep_until("23 14:00").await;
        pc.lim(500, None);
        pc.others(451, 1);
        pc.work = ones(4, BIG);
        pc.until("23 23:55").await;
        assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 0));
        assert_eq!(pc.held(), Some(false));
        pc.until("24 00:00").await;
        assert_eq!((pc.requests(), pc.nights), (4, 1));
        assert!(
            pc.two.rig.spent(crate::rig::N23) > 0,
            "the night of the 23rd"
        );
        let until = tick("24 22:00");
        assert_eq!(pc.due(), Due::Done { until }, "{provider:?}");
        pc.until("24 21:55").await;
        assert_eq!(pc.nights, 1);
    }
}

/// T-USE-41: used up again after midnight.
#[tokio::test(start_paused = true)]
async fn t41_used_up_twice() {
    for provider in BOTH {
        for is_restarted in [false, true] {
            let mut pc = full(provider);
            pc.until("22 23:55").await;
            let checks = pc.two.rig.checks.clone();
            let store = pc.store().clone();
            pc.at_request(move || {
                others(&store, provider, 451, 1);
                if is_restarted {
                    checks.pause(Pause::Input);
                }
            });
            pc.until("23 00:00").await;
            assert_eq!(pc.requests(), 1);
            if is_restarted {
                pc.restart();
                pc.two.rig.checks.clear();
                pc.until("23 23:55").await;
                assert_eq!((pc.requests(), pc.nights), (1, 0));
                assert!(pc.held().is_some(), "one more wait");
                pc.asleep_until("24 00:00").await;
                pc.others(451, 1);
                pc.work_on().await;
            }
            assert_eq!((pc.requests(), pc.nights, pc.held()), (1, 1, None));
            assert_eq!(pc.not_done, [NotDoneWhy::DailyLimit { provider }]);
        }
    }
}

/// T-USE-41: a press, the power request and the timer while a run waits.
#[tokio::test(start_paused = true)]
async fn t41_while_it_waits() {
    for provider in BOTH {
        let mut pc = full(provider);
        pc.facts.keep_awake = true;
        pc.lim(503, None);
        let store = pc.store().clone();
        pc.at_count(move || others(&store, provider, 1, 1));
        pc.work_on().await;
        assert_eq!((pc.sent(provider), pc.held()), ((0, 1), Some(true)));
        for _ in 0..2 {
            assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
        }
        assert_eq!(pc.sent(provider), (0, 1));
        let mut facts = pc.look();
        assert!(!stay_awake(&HOME, &facts, false));
        assert!(stay_awake(&HOME, &facts, true), "a call is under way");
        assert_eq!(timer(&HOME, &facts), Some(HOUR));
        facts.daily = None;
        assert!(stay_awake(&HOME, &facts, false));

        pc.until("22 23:30").await;
        assert_eq!(timer(&HOME, &pc.look()), Some(HOUR / 2));
        let midnight = Some(tick("23 00:00"));
        let why = WaitingFor::DailyLimit;
        assert_eq!(
            pc.due(),
            Due::Wait {
                until: midnight,
                why
            }
        );
    }
}

/// T-USE-41: the PC sleeps over midnight, and the night is made up as any other.
#[tokio::test(start_paused = true)]
async fn t41_the_pc_sleeps() {
    for provider in BOTH {
        let mut pc = full(provider);
        pc.until("22 22:20").await;
        pc.asleep_until("23 08:30").await;
        pc.facts.up = tick("23 08:30");
        pc.until("23 09:00").await;
        assert_eq!((pc.requests(), pc.nights), (4, 1), "{provider:?}");
        assert_eq!(pc.facts.ended.last(), Some(&at("23 08:40")));
    }
}

/// T-USE-46: a limit that can't be kept ends the model steps at once.
#[tokio::test(start_paused = true)]
async fn t46_a_limit_that_cannot_be_read() {
    for provider in BOTH {
        let name = provider.as_str();
        for is_meter in [false, true] {
            let mut pc = Pc::new("use46", provider);
            let mut meter = None;
            if is_meter {
                pc.lim(400, None);
                meter = Some(pc.break_meter(provider));
            } else {
                pc.start_with(&format!("[daily_limits]\n{name}_calls = -1\n"));
            }
            pc.work = ones(4, BIG);
            let begun = pc.now();
            pc.work_on().await;
            assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 1), "{name}");
            assert_eq!((pc.held(), pc.facts.ended.last()), (None, Some(&begun)));
            assert_eq!(pc.not_done, [NotDoneWhy::LimitUnreadable { provider }]);
            assert_eq!(pc.press().await, NowAnswer::LimitUnreadable(provider));

            if let Some(meter) = meter {
                std::fs::remove_dir(meter).expect("the folder");
                tokio::time::advance(Duration::from_secs(5)).await;
            } else {
                pc.lim(500, None);
            }
            assert_eq!(pc.press().await, NowAnswer::Started, "{name}");
            assert_eq!(pc.requests(), 4);
            assert!(pc.two.rig.wall.now() >= begun);
        }
    }
}
