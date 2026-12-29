//! T-D6-05 to 08 and 09's age: whether a run may start, from one set of facts.

use std::time::Duration;

use svapna_dream::{
    DreamFacts as Facts, Due, MemoryIs, Pause, WaitingFor as Why, Way, due, go_on, is_too_old,
    stay_awake, timer,
};

use crate::facts::*;
use crate::lab::time;

const IDLE: Due = Due::Start(Way::Idle);

fn done(until: &str) -> Due {
    Due::Done { until: tick(until) }
}

fn wait(until: &str, why: Why) -> Due {
    Due::Wait {
        until: Some(tick(until)),
        why,
    }
}

const fn stuck(why: Why) -> Due {
    Due::Wait { until: None, why }
}

#[test]
fn t05_due_or_not() {
    let rows: [(&str, &str, &[&str], Due); 15] = [
        ("a", "22 21:59:59", &["21 22:30"], done("22 22:00")),
        ("b", "22 22:00:00", &["21 22:30"], IDLE),
        ("c", "23 08:00", &["21 22:30"], IDLE),
        ("d", "23 12:51", &["21 22:30", "23 12:50"], done("23 22:00")),
        ("e", "23 03:00", &["21 22:30", "22 22:15"], done("23 22:00")),
        ("f", "22 22:07", &["21 22:30", "22 22:06"], done("23 22:00")),
        ("g", "22 21:00", &[], IDLE),
        ("h", "22 22:00", &["22 21:20"], IDLE),
        ("i", "22 23:00", &[], IDLE),
        ("j, l and m", "22 22:40", &["21 22:30"], IDLE),
        ("k", "22 22:11", &["21 22:30", "22 22:10"], done("23 22:00")),
        ("n", "22 23:00", &["21 22:30", "22 22:15"], done("23 22:00")),
        (
            "exactly ten o'clock",
            "23 03:00",
            &["22 22:00:00"],
            done("23 22:00"),
        ),
        ("a second before", "23 03:00", &["22 21:59:59"], IDLE),
        (
            "X5, an end in the future",
            "22 23:00",
            &["23 01:00"],
            done("23 22:00"),
        ),
    ];
    for (row, now, ended, want) in rows {
        for keep_awake in [false, true] {
            let facts = with(now, |f| {
                f.ended = ended.iter().map(|text| at(text)).collect();
                f.keep_awake = keep_awake;
            });
            assert_eq!(due(&HOME, &facts), want, "{row}");
        }
    }
    for on in [None, Some(false)] {
        let facts = with("22 23:00", |f| f.on = on);
        assert_eq!(due(&HOME, &facts), Due::Off, "{on:?}");
    }
}

type Change = fn(&mut Facts);

#[test]
fn t06_each_condition_alone() {
    let rows: [(&str, Change, Why); 6] = [
        ("a and b, input", |f| f.input = tick("22 23:00"), Why::Input),
        (
            "c, a task",
            |f| f.no_task = Some(tick("22 23:00")),
            Why::Task,
        ),
        (
            "d, mains",
            |f| f.mains = Some(tick("22 23:00")),
            Why::Battery,
        ),
        (
            "e, the PC wakes",
            |f| (f.up, f.input) = (tick("22 23:00"), tick("22 14:55")),
            Why::Input,
        ),
        (
            "f, the daemon starts",
            |f| f.up = tick("22 23:00"),
            Why::Input,
        ),
        (
            "all at once",
            |f| {
                let now = tick("22 23:00");
                (f.input, f.no_task, f.mains, f.up) = (now, Some(now), Some(now), now);
            },
            Why::Input,
        ),
    ];
    for (row, change, why) in rows {
        for keep_awake in [false, true] {
            for (now, want) in [
                ("22 23:00:00", wait("22 23:10", why)),
                ("22 23:09:59", wait("22 23:10", why)),
                ("22 23:10:00", IDLE),
            ] {
                let mut facts = with(now, |f| f.keep_awake = keep_awake);
                change(&mut facts);
                assert_eq!(due(&HOME, &facts), want, "{row}, {now}");
            }
        }
    }
}

#[test]
fn t06_more_rows() {
    let two = |now| {
        let facts = with(now, |f| {
            (f.input, f.mains) = (tick("22 23:00"), Some(tick("22 23:04")));
        });
        due(&HOME, &facts)
    };
    assert_eq!(two("22 23:13:59"), wait("22 23:14", Why::Battery));
    assert_eq!(two("22 23:14:00"), IDLE);

    let blink = |now| {
        let facts = with(now, |f| {
            (f.input, f.mains) = (tick("22 23:00"), Some(tick("22 23:05:01")));
        });
        due(&HOME, &facts)
    };
    assert_eq!(blink("22 23:15:00"), wait("22 23:15:01", Why::Battery));
    assert_eq!(blink("22 23:15:01"), IDLE);

    let unknown = with("23 21:00", |f| f.mains = None);
    assert_eq!(due(&HOME, &unknown), stuck(Why::Battery));
    assert_eq!(timer(&HOME, &unknown), Some(HOUR));

    for (now, want) in [
        ("22 23:09:59", wait("22 23:10", Why::Input)),
        ("22 23:10:00", IDLE),
    ] {
        let mut facts = with(now, |f| f.input = tick("22 23:00"));
        facts.now += 3 * HOUR;
        assert_eq!(due(&HOME, &facts), want, "the clock set forward, {now}");
    }
}

#[test]
fn t07_a_task_or_a_queued_message_blocks() {
    for window in [false, true] {
        let facts = with("23 09:00", |f| (f.no_task, f.window) = (None, window));
        assert_eq!(due(&HOME, &facts), stuck(Why::Task));
        assert_eq!(timer(&HOME, &facts), Some(HOUR), "at most an hour (S6)");
        for way in WAYS {
            assert_eq!(go_on(&HOME, &facts, way), Err(Pause::Task), "{way:?}");
        }
        let wished = with("23 09:00", |f| (f.no_task, f.wish) = (None, true));
        assert_eq!(due(&HOME, &wished), stuck(Why::Task));
    }
}

#[test]
fn t08_memory_a_waiting_cleaning_and_the_provider_come_first() {
    let rows: [(&str, Change, Why, Option<Duration>); 4] = [
        ("held", |f| f.memory = MemoryIs::Held, Why::Memory, None),
        (
            "unavailable",
            |f| f.memory = MemoryIs::Unavailable,
            Why::Memory,
            None,
        ),
        ("purge", |f| f.purge = true, Why::Purge, Some(HOUR)),
        (
            "provider",
            |f| f.provider_agreed = false,
            Why::Provider,
            Some(HOUR),
        ),
    ];
    for (row, change, why, next) in rows {
        for (now, window, wish) in [
            ("22 23:30", false, false),
            ("23 09:00", true, false),
            ("22 15:00", false, true),
        ] {
            for keep_awake in [false, true] {
                let mut facts = with(now, |f| {
                    (f.window, f.wish, f.keep_awake) = (window, wish, keep_awake);
                });
                assert!(
                    matches!(due(&HOME, &facts), Due::Start(_)),
                    "{row}: it starts at once without it"
                );
                change(&mut facts);
                assert_eq!(due(&HOME, &facts), stuck(why), "{row}, {now}");
                assert_eq!(timer(&HOME, &facts), next, "{row}, {now}");
                for working in [false, true] {
                    assert!(!stay_awake(&HOME, &facts, working), "{row}, {now}");
                }
            }
        }
    }
}

#[test]
fn t09_an_open_run_lives_seven_days() {
    let begun = at("22 22:05");
    for (now, want) in [
        (begun, false),
        (at("29 22:04:59"), false),
        (at("29 22:05:00"), false),
        (at("29 22:05:00") + Duration::from_millis(1), true),
        (at("30 12:00"), true),
        (at("17 12:00"), false),
    ] {
        assert_eq!(is_too_old(begun, now), want, "{}", say(now));
    }
}

/// The time at which each of these cases takes place in Berlin, in UTC, and the wait until the next 22:00.
#[test]
fn x10_ten_o_clock_across_a_change_of_the_clocks() {
    let mins = Duration::from_mins;
    for (now, left) in [
        ("2026-10-24T19:59:59.000Z", Duration::from_secs(1)),
        ("2026-10-24T20:00:00.000Z", 25 * HOUR),
        ("2026-10-24T20:30:00.000Z", mins(24 * 60 + 30)),
        ("2026-10-25T00:30:00.000Z", mins(20 * 60 + 30)),
        ("2026-10-25T01:30:00.000Z", mins(19 * 60 + 30)),
        ("2026-10-25T20:59:59.000Z", Duration::from_secs(1)),
        ("2026-10-25T21:00:00.000Z", 24 * HOUR),
        ("2027-03-27T20:59:59.000Z", Duration::from_secs(1)),
        ("2027-03-27T21:00:00.000Z", 23 * HOUR),
        (
            "2027-03-28T00:59:59.000Z",
            19 * HOUR + Duration::from_secs(1),
        ),
        ("2027-03-28T01:00:00.000Z", 19 * HOUR),
        ("2027-03-28T19:59:59.500Z", Duration::from_millis(500)),
        ("2027-03-28T20:00:00.000Z", 24 * HOUR),
    ] {
        let facts = with("22 12:00", |f| {
            f.now = time(now);
            f.ended = vec![time(now)];
        });
        let until = facts.tick + left;
        assert_eq!(due(&BERLIN, &facts), Due::Done { until }, "{now}");
        assert_eq!(timer(&BERLIN, &facts), Some(left.min(HOUR)), "{now}");
    }
    let facts = with("22 12:00", |f| {
        f.now = time("2026-12-22T02:30:00.000Z");
        f.ended = vec![f.now];
    });
    let until = facts.tick + HOUR / 2;
    assert_eq!(due(&NEW_YORK, &facts), Due::Done { until }, "21:30");
}

#[test]
fn x10_five_o_clock_across_a_change_of_the_clocks() {
    let window = Due::Start(Way::Window);
    for (now, starts, note) in [
        ("2026-10-24T02:59:59.000Z", false, Duration::from_secs(1)),
        ("2026-10-24T03:00:00.000Z", true, HOUR),
        ("2026-10-25T03:00:00.000Z", false, HOUR),
        ("2026-10-25T03:20:00.000Z", false, Duration::from_mins(40)),
        ("2026-10-25T03:59:59.000Z", false, Duration::from_secs(1)),
        ("2026-10-25T04:00:00.000Z", true, HOUR),
        ("2027-03-28T02:20:00.000Z", false, Duration::from_mins(40)),
        ("2027-03-28T02:59:59.000Z", false, Duration::from_secs(1)),
        ("2027-03-28T03:00:00.000Z", true, HOUR),
        ("2027-03-28T19:59:59.000Z", true, HOUR),
        ("2027-03-28T20:00:00.000Z", false, HOUR),
    ] {
        let facts = typing("22 12:00", |f| {
            f.now = time(now);
            (f.agreed_at, f.ended, f.window) = (None, Vec::new(), true);
        });
        assert_eq!(due(&BERLIN, &facts) == window, starts, "{now}");
        let noted = typing("22 12:00", |f| {
            (f.now, f.note_waits, f.on) = (time(now), true, None);
        });
        assert_eq!(timer(&BERLIN, &noted), Some(note), "{now}: the note");
    }
}

/// A run that a stopped night left open is brought to its end whether the user is there or not, and nothing new begins (V11, SM1).
#[test]
fn a_stopped_night_ends_its_open_run() {
    let stopped = |now, change: fn(&mut Facts)| {
        typing(now, |f| {
            f.stopped = true;
            change(f);
        })
    };
    let rows: [(&str, Change, Due); 6] = [
        ("open", |f| f.finish = true, Due::Start(Way::Wish)),
        (
            "open, on battery",
            |f| (f.finish, f.mains) = (true, None),
            Due::Start(Way::Wish),
        ),
        (
            "open, with a task",
            |f| (f.finish, f.no_task) = (true, None),
            stuck(Why::Task),
        ),
        (
            "open, the window",
            |f| (f.finish, f.window) = (true, true),
            Due::Start(Way::Wish),
        ),
        ("none", |_| {}, done("23 22:00")),
        ("none, and a wish", |f| f.wish = true, Due::Start(Way::Wish)),
    ];
    for (row, change, want) in rows {
        for now in ["22 23:00", "23 09:00"] {
            assert_eq!(due(&HOME, &stopped(now, change)), want, "{row}, {now}");
        }
    }
    for way in WAYS {
        let open = stopped("23 09:00", |f| (f.finish, f.mains) = (true, None));
        assert_eq!(go_on(&HOME, &open, way), Ok(Way::Wish), "{way:?}");
    }
    let quiet = with("22 23:00", |f| f.stopped = true);
    assert_eq!(due(&HOME, &quiet), done("23 22:00"), "nobody at the PC");
}
