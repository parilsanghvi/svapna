//! T-D6-18's rule, 21's rows with no request, 44 and the order of answers: `go_on`, `stay_awake` and `answer_now` from one set of facts.

use std::time::Duration;

use svapna_dream::{
    DreamFacts as Facts, MemoryIs, NowAnswer, Pause, Way, answer_now, go_on, stay_awake,
};

use crate::facts::*;

type Change = fn(&mut Facts);

const STOPS: [(&str, Change, Pause); 7] = [
    ("no", |f| f.on = Some(false), Pause::Off),
    ("no answer", |f| f.on = None, Pause::Off),
    ("provider", |f| f.provider_agreed = false, Pause::Provider),
    ("purge", |f| f.purge = true, Pause::Purge),
    ("held", |f| f.memory = MemoryIs::Held, Pause::Memory),
    (
        "unavailable",
        |f| f.memory = MemoryIs::Unavailable,
        Pause::Memory,
    ),
    ("a task", |f| f.no_task = None, Pause::Task),
];

#[test]
fn t18_input_in_the_last_minute() {
    for (ago, want) in [
        (0, Err(Pause::Input)),
        (30_000, Err(Pause::Input)),
        (59_000, Err(Pause::Input)),
        (59_999, Err(Pause::Input)),
        (61_000, Ok(Way::Idle)),
        (5 * 60_000, Ok(Way::Idle)),
    ] {
        let facts = with("22 23:00", |f| {
            f.input = f.tick.saturating_sub(Duration::from_millis(ago));
        });
        assert_eq!(go_on(&HOME, &facts, Way::Idle), want, "{ago} ms");
    }
    let ahead = with("22 23:00", |f| f.input = f.tick + Duration::from_millis(20));
    assert_eq!(
        go_on(&HOME, &ahead, Way::Idle),
        Err(Pause::Input),
        "an input just now"
    );
}

#[test]
fn t18_each_fact_stops_a_run_whatever_it_works_by() {
    for way in WAYS {
        for (row, change, why) in STOPS {
            for (now, window, wish) in [
                ("22 23:00", false, false),
                ("23 09:00", true, false),
                ("23 09:00", true, true),
            ] {
                let mut facts = with(now, |f| (f.window, f.wish) = (window, wish));
                change(&mut facts);
                assert_eq!(go_on(&HOME, &facts, way), Err(why), "{row}, {way:?}");
            }
        }
        let battery = with("23 09:00", |f| (f.window, f.mains) = (true, None));
        assert_eq!(go_on(&HOME, &battery, way), Err(Pause::Battery), "{way:?}");
        let wished = with("23 09:00", |f| {
            (f.wish, f.mains, f.input) = (true, None, f.tick);
        });
        assert_eq!(go_on(&HOME, &wished, way), Ok(Way::Wish), "{way:?}");
    }
}

#[test]
fn x11_a_no_comes_first_and_memory_before_the_battery() {
    let mut facts = typing("22 23:00", |f| {
        (f.no_task, f.mains, f.memory) = (None, None, MemoryIs::Held);
    });
    assert_eq!(go_on(&HOME, &facts, Way::Idle), Err(Pause::Memory));
    facts.on = Some(false);
    assert_eq!(go_on(&HOME, &facts, Way::Idle), Err(Pause::Off));
    facts.wish = true;
    assert_eq!(go_on(&HOME, &facts, Way::Wish), Err(Pause::Off));
}

#[test]
fn t62_day_work_needs_ten_quiet_minutes_once_its_day_is_over() {
    let rows: [(&str, &str, Change, Result<Way, Pause>); 8] = [
        (
            "by day",
            "23 21:59:59",
            |f| f.input = f.tick,
            Ok(Way::Window),
        ),
        (
            "at ten",
            "23 22:00:00",
            |f| f.input = f.tick,
            Err(Pause::Input),
        ),
        (
            "9:59",
            "23 22:00:00",
            |f| f.input = tick("23 21:50:01"),
            Err(Pause::Input),
        ),
        (
            "10:00",
            "23 22:00:00",
            |f| f.input = tick("23 21:50:00"),
            Ok(Way::Idle),
        ),
        (
            "no window",
            "23 12:00",
            |f| (f.window, f.input) = (false, tick("23 11:55")),
            Err(Pause::Input),
        ),
        (
            "kept awake",
            "23 12:00",
            |f| (f.keep_awake, f.input) = (true, tick("23 11:55")),
            Err(Pause::Input),
        ),
        (
            "just plugged in",
            "23 22:00",
            |f| f.mains = Some(tick("23 21:55")),
            Err(Pause::Input),
        ),
        (
            "a yes of tonight",
            "23 12:00",
            |f| (f.agreed_at, f.input) = (Some(at("23 11:58")), f.tick),
            Err(Pause::Input),
        ),
    ];
    for (row, now, change, want) in rows {
        let mut facts = with(now, |f| f.window = true);
        change(&mut facts);
        assert_eq!(go_on(&HOME, &facts, Way::Window), want, "{row}");
    }
}

#[test]
fn t21_when_the_pc_may_fall_asleep() {
    let held = |now: &str, change: Change, working: bool| {
        let mut facts = with(now, |f| f.keep_awake = true);
        change(&mut facts);
        stay_awake(&HOME, &facts, working)
    };
    for working in [false, true] {
        assert!(
            held("22 22:00", |f| f.input = f.tick, working),
            "due, or at work"
        );
        assert!(held("22 15:00", |f| f.wish = true, working), "for the user");
        for (row, change, _) in STOPS {
            assert!(!held("22 23:00", change, working), "{row}");
        }
        let more: [(&str, Change); 4] = [
            ("battery", |f| f.mains = None),
            ("battery, for the user", |f| {
                (f.mains, f.wish) = (None, true);
            }),
            ("the setting", |f| f.keep_awake = false),
            ("the setting, for the user", |f| {
                (f.keep_awake, f.wish) = (false, true);
            }),
        ];
        for (row, change) in more {
            assert!(!held("22 23:00", change, working), "{row}, {working}");
        }
    }
    let idle: [(&str, &str, Change, bool); 6] = [
        ("N21 is done", "22 21:59:59", |_| {}, false),
        (
            "the hour after a failure",
            "22 22:30",
            |f| f.failures = failed(&["22 22:20"]),
            false,
        ),
        (
            "its last second",
            "22 23:19:59",
            |f| f.failures = failed(&["22 22:20"]),
            false,
        ),
        (
            "the hour is over",
            "22 23:20",
            |f| {
                (f.failures, f.input) = (failed(&["22 22:20"]), f.tick);
            },
            true,
        ),
        (
            "after a task",
            "22 23:00",
            |f| f.no_task = Some(f.tick),
            true,
        ),
        (
            "after the battery",
            "22 23:00",
            |f| f.mains = Some(f.tick),
            true,
        ),
    ];
    for (row, now, change, want) in idle {
        assert_eq!(held(now, change, false), want, "{row}");
    }
    assert!(
        held("22 15:00", |_| {}, true),
        "the night is over, but the run still works"
    );
}

/// What is wrong, in N3's order; `works` and the last two aren't facts of the rules.
#[derive(Debug, Clone, Copy, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is wrong or isn't")]
struct Wrong {
    on: Option<bool>,
    works: bool,
    provider: bool,
    purge: bool,
    memory: Option<MemoryIs>,
    cap: bool,
    damaged: bool,
}

fn answers(wrong: Wrong) -> NowAnswer {
    let facts = typing("22 15:00", |f| {
        (f.on, f.mains, f.no_task) = (wrong.on, None, None);
        (f.provider_agreed, f.purge) = (!wrong.provider, wrong.purge);
        f.memory = wrong.memory.unwrap_or(MemoryIs::Ok);
    });
    answer_now(&facts, wrong.works, wrong.cap, !wrong.damaged)
}

#[test]
fn t44_the_first_answer_that_fits_counts() {
    let mut seen = std::collections::HashSet::new();
    for bits in 0_u32..256 {
        for memory in [MemoryIs::Held, MemoryIs::Unavailable] {
            let has = |bit: u32| bits & (1 << bit) != 0;
            let on = match (has(0), has(1)) {
                (true, _) => None,
                (false, no) => Some(!no),
            };
            let wrong = Wrong {
                on,
                works: has(2),
                provider: has(3),
                purge: has(4),
                memory: has(5).then_some(memory),
                cap: has(6),
                damaged: has(7),
            };
            let held = if memory == MemoryIs::Held {
                NowAnswer::MemoryHeld
            } else {
                NowAnswer::MemoryUnavailable
            };
            let order = [
                NowAnswer::NotAnswered,
                NowAnswer::Off,
                NowAnswer::AlreadyRunning,
                NowAnswer::ProviderNotAgreed,
                NowAnswer::PurgeWaiting,
                held,
                NowAnswer::CapUsed,
                NowAnswer::DreamStateUnavailable,
            ];
            let first = (0_u32..).zip(order).find(|(bit, _)| has(*bit));
            let want = first.map_or(NowAnswer::Started, |(_, answer)| answer);
            assert_eq!(answers(wrong), want, "{wrong:?}");
            seen.insert(want);
        }
    }
    assert_eq!(seen.len(), 10, "each answer was given");
}

#[test]
fn t44_l_the_rows_of_the_document() {
    let ok = Wrong {
        on: Some(true),
        ..Wrong::default()
    };
    let (held, gone) = (Some(MemoryIs::Held), Some(MemoryIs::Unavailable));
    for (row, wrong, want) in [
        ("a", ok, NowAnswer::Started),
        (
            "b, f and h",
            Wrong {
                memory: held,
                cap: true,
                ..Wrong::default()
            },
            NowAnswer::NotAnswered,
        ),
        (
            "c and d",
            Wrong {
                on: Some(false),
                works: true,
                ..ok
            },
            NowAnswer::Off,
        ),
        (
            "j, k and f",
            Wrong {
                provider: true,
                purge: true,
                memory: held,
                ..ok
            },
            NowAnswer::ProviderNotAgreed,
        ),
        (
            "k and i",
            Wrong {
                purge: true,
                damaged: true,
                ..ok
            },
            NowAnswer::PurgeWaiting,
        ),
        (
            "g and h",
            Wrong {
                memory: gone,
                cap: true,
                ..ok
            },
            NowAnswer::MemoryUnavailable,
        ),
    ] {
        assert_eq!(answers(wrong), want, "{row}");
    }
}
