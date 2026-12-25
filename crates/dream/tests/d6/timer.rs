//! T-D6-10: where the timer is set, right after an event.

use std::time::Duration;

use svapna_dream::{DreamFacts as Facts, MemoryIs, timer};

use crate::facts::*;

type Change = fn(&mut Facts);

fn check(rows: &[(&str, &str, Change, Option<&str>)]) {
    for (row, now, change, want) in rows {
        let facts = with(now, change);
        let next = timer(&HOME, &facts).map(|wait| say(at(now) + wait));
        let want = want.map(|text| say(at(text)));
        assert_eq!(next, want, "{row}");
    }
}

fn n22_done(f: &mut Facts) {
    f.ended.push(at("22 22:15"));
}

/// N22 is still due on Wednesday, a window is there, and the last input was at 04:54:50.
fn early(f: &mut Facts) {
    (f.window, f.input) = (true, tick("23 04:54:50"));
}

/// N22 is still due on Wednesday, a window is there, and the user types.
fn typed(f: &mut Facts) {
    (f.window, f.input) = (true, f.tick);
}

#[test]
fn t10_by_night() {
    check(&[
        ("a", "22 15:00", |_| {}, Some("22 16:00")),
        ("b", "22 21:30", |_| {}, Some("22 22:00")),
        (
            "c",
            "22 22:00",
            |f| f.input = tick("22 21:55"),
            Some("22 22:05"),
        ),
        (
            "d",
            "22 22:05",
            |f| f.input = tick("22 22:03:20"),
            Some("22 22:13:20"),
        ),
        ("e", "22 22:05", |f| f.mains = None, Some("22 23:05")),
        (
            "f",
            "22 22:30",
            |f| f.mains = Some(f.tick),
            Some("22 22:40"),
        ),
        ("g", "22 23:00", |f| f.no_task = None, Some("23 00:00")),
        (
            "h",
            "22 23:12",
            |f| f.no_task = Some(f.tick),
            Some("22 23:22"),
        ),
        (
            "i",
            "22 22:20",
            |f| f.failures = failed(&["22 22:20"]),
            Some("22 23:20"),
        ),
        ("k", "22 23:00", |f| f.memory = MemoryIs::Held, None),
        (
            "k too",
            "22 15:00",
            |f| f.memory = MemoryIs::Unavailable,
            None,
        ),
        ("l", "23 07:00", |f| f.up = f.tick, Some("23 07:10")),
        ("m", "22 23:00", |f| f.on = Some(false), None),
        ("m too", "22 23:00", |f| f.on = None, None),
        (
            "n",
            "22 23:00",
            |f| f.input = tick("22 22:59:50"),
            Some("22 23:09:50"),
        ),
        ("o", "22 04:20", |f| f.note_waits = true, Some("22 05:00")),
        ("p", "22 04:20", |_| {}, Some("22 05:20")),
        (
            "X9, a note far away",
            "22 02:00",
            |f| f.note_waits = true,
            Some("22 03:00"),
        ),
        ("done", "22 22:15", n22_done, Some("22 23:15")),
        ("ready", "22 23:00", |_| {}, Some("22 23:00")),
    ]);
}

#[test]
fn t10_a_third_failure_and_the_clock_over_ten() {
    let second = |f: &mut Facts| f.failures = failed(&["22 22:20", "22 23:30"]);
    let third = |f: &mut Facts| f.failures = failed(&["22 22:20", "22 23:30", "23 02:30"]);
    check(&[
        ("j", "22 23:30", second, Some("23 00:30")),
        ("j", "23 00:30", second, Some("23 01:30")),
        ("j", "23 01:30", second, Some("23 02:30")),
        ("j, a minute before", "23 02:29", second, Some("23 02:30")),
        ("j starts", "23 02:30", second, Some("23 02:30")),
        ("the third", "23 02:30", third, Some("23 03:30")),
        ("the third", "23 21:40", third, Some("23 22:00")),
        ("X7, a new night", "23 22:00", third, Some("23 22:00")),
        (
            "X7, three hours over ten",
            "23 21:50",
            |f| f.failures = failed(&["23 18:00", "23 19:30"]),
            Some("23 22:30"),
        ),
        (
            "X7, a fourth is a first again",
            "23 22:06",
            |f| f.failures = failed(&["22 22:20", "22 23:30", "23 02:30", "23 22:05"]),
            Some("23 23:05"),
        ),
    ]);
}

#[test]
fn t10_by_day() {
    check(&[
        ("q", "23 04:55", early, Some("23 05:00")),
        (
            "r and x",
            "23 04:55",
            |f| {
                early(f);
                f.keep_awake = true;
            },
            Some("23 05:04:50"),
        ),
        ("s and w", "23 09:00", typed, Some("23 09:00")),
        (
            "t",
            "23 09:00",
            |f| {
                typed(f);
                f.mains = None;
            },
            Some("23 10:00"),
        ),
        (
            "t, mains",
            "23 09:20",
            |f| {
                typed(f);
                f.mains = Some(f.tick);
            },
            Some("23 09:20"),
        ),
        (
            "u",
            "23 09:00",
            |f| {
                typed(f);
                f.no_task = None;
            },
            Some("23 10:00"),
        ),
        (
            "u, it ends",
            "23 09:20",
            |f| {
                typed(f);
                f.no_task = Some(f.tick);
            },
            Some("23 09:20"),
        ),
        (
            "X8, a failure by day",
            "23 09:20",
            |f| {
                typed(f);
                f.failures = failed(&["23 09:00"]);
            },
            Some("23 10:00"),
        ),
        (
            "the night of the yes",
            "23 04:58",
            |f| {
                early(f);
                f.agreed_at = Some(at("22 23:00"));
            },
            Some("23 05:04:50"),
        ),
    ]);
}

#[test]
fn t10_v_and_x9_a_note_needs_nothing_else() {
    let rows: [(&str, Change); 5] = [
        ("off", |f| f.on = Some(false)),
        ("unanswered", |f| f.on = None),
        ("held", |f| f.memory = MemoryIs::Held),
        ("unavailable", |f| f.memory = MemoryIs::Unavailable),
        ("held on battery, a task", |f| {
            (f.memory, f.mains, f.no_task) = (MemoryIs::Held, None, None);
        }),
    ];
    for (row, change) in rows {
        let mut facts = with("23 04:30", |f| f.note_waits = true);
        change(&mut facts);
        assert_eq!(timer(&HOME, &facts), Some(30 * MINUTE), "{row}");
        facts.note_waits = false;
        assert_eq!(timer(&HOME, &facts), None, "{row}, no note");
    }
    let past = with("23 05:00", |f| {
        (f.on, f.note_waits) = (None, true);
    });
    assert_eq!(timer(&HOME, &past), Some(HOUR), "the next one is tomorrow");
    let half = with("23 04:59:59", |f| {
        (f.on, f.note_waits) = (None, true);
        f.now += Duration::from_millis(750);
    });
    assert_eq!(timer(&HOME, &half), Some(Duration::from_millis(250)));
}
