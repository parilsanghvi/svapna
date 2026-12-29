//! T-D6-61 to 63: a dream by day, while svapna is open.

use svapna_dream::MemoryIs;

use crate::facts::*;
use crate::sim::*;

const NONE: [&str; 0] = [];

/// N22 is due since Tue 22:00, and the user types all the time.
fn typed() -> Sim {
    Sim::new("22 20:00").types("22 19:00", "26 12:00")
}

fn open(sim: Sim, when: &str) -> Sim {
    sim.on(when, E::Window(true))
}

fn first(row: &str, sim: Sim, want: Option<&str>) {
    let sim = sim.until("25 21:00");
    assert_eq!(sim.starts().first().copied(), want, "{row}");
    if row != "o" {
        assert_eq!(sim.power, NONE, "{row}");
    }
}

#[test]
fn t61_by_day_while_svapna_is_open() {
    let nine = || open(typed(), "23 09:00");
    let rows: [(&str, Sim, Option<&str>); 16] = [
        (
            "a",
            open(typed(), "22 20:00"),
            Some("23 05:00:00 new window"),
        ),
        (
            "b",
            open(typed(), "23 04:59"),
            Some("23 05:00:00 new window"),
        ),
        (
            "c",
            open(typed(), "23 05:00"),
            Some("23 05:00:00 new window"),
        ),
        ("d", nine(), Some("23 09:00:00 new window")),
        (
            "e",
            open(typed(), "23 21:59"),
            Some("23 21:59:00 new window"),
        ),
        (
            "f",
            open(typed(), "23 22:00"),
            Some("24 05:00:00 new window"),
        ),
        (
            "g",
            nine()
                .change(|sim| sim.facts.mains = None)
                .on("23 09:20", E::Mains(true)),
            Some("23 09:20:00 new window"),
        ),
        (
            "h",
            nine()
                .change(|sim| sim.facts.no_task = None)
                .on("23 09:20", E::Task(false)),
            Some("23 09:20:00 new window"),
        ),
        (
            "j",
            nine()
                .change(|sim| sim.facts.memory = MemoryIs::Held)
                .on("23 09:20", E::Memory(MemoryIs::Ok)),
            Some("23 09:20:00 new window"),
        ),
        ("k", nine().change(|sim| sim.facts.mains = None), None),
        (
            "l",
            open(Sim::new("22 20:00"), "22 20:00")
                .types("22 19:00", "22 22:05")
                .types("23 09:00", "25 21:00")
                .on("22 22:06", E::Sleep)
                .on("23 09:00", E::Wake),
            Some("23 09:00:00 new window"),
        ),
        (
            "m",
            open(typed(), "23 08:00")
                .on("23 08:30", E::Window(false))
                .change(|sim| sim.facts.mains = None)
                .on("23 08:40", E::Mains(true)),
            None,
        ),
        ("n and y", typed(), None),
        ("o", nine().change(|sim| sim.facts.keep_awake = true), None),
        (
            "p",
            nine().change(|sim| sim.facts.ended.push(at("23 02:00"))),
            Some("24 05:00:00 new window"),
        ),
        (
            "the time of the yes is missing",
            nine().change(|sim| sim.facts.agreed_at = None),
            Some("23 09:00:00 new window"),
        ),
    ];
    for (row, sim, want) in rows {
        first(row, sim, want);
    }
}

#[test]
fn t61_the_night_of_the_yes() {
    let asked = |yes: &str| {
        let sim = open(typed(), "22 20:00").change(|sim| {
            (sim.facts.on, sim.facts.agreed_at) = (None, None);
        });
        sim.on(yes, E::Yes)
    };
    let mut fresh = asked("23 14:00");
    fresh.facts.ended.clear();
    let paused = Sim::new("22 20:00")
        .types("22 19:00", "23 15:00")
        .types("23 15:20", "26 12:00");
    let paused = open(paused, "22 20:00")
        .on("23 14:00", E::Yes)
        .change(|sim| {
            (sim.facts.on, sim.facts.agreed_at) = (None, None);
        });
    let old = || open(typed(), "22 20:00");
    let thursday = Some("24 05:00:00 new window");
    let rows = [
        ("q", asked("22 21:00"), Some("23 05:00:00 new window")),
        (
            "X4, a second before ten",
            asked("22 21:59:59"),
            Some("23 05:00:00 new window"),
        ),
        ("X4, at ten", asked("22 22:00"), thursday),
        ("r", asked("22 23:00"), thursday),
        ("s", asked("23 03:00"), thursday),
        ("t", asked("23 14:00"), thursday),
        ("t, never dreamt", fresh, thursday),
        ("u", asked("23 14:00").on("23 16:00", E::Restart), thursday),
        ("v", paused, Some("23 15:10:00 new idle")),
        (
            "w",
            old().on("23 04:00", E::No).on("23 04:10", E::Yes),
            thursday,
        ),
        ("x", old().on("23 04:00", E::Yes), thursday),
    ];
    for (row, sim, want) in rows {
        first(row, sim, want);
    }
}

/// Four calls of two minutes on Wed from 09:00, while the user types until then.
fn day_run(window: &str, last_input: &str) -> Sim {
    let sim = Sim::new("23 08:00")
        .types("23 07:00", last_input)
        .on(window, E::Window(true));
    sim.change(|sim| sim.calls = vec![("r1", 2), ("r2", 2), ("r3", 2), ("g1", 2)])
}

#[test]
fn t62_a_run_by_day_steps_aside_for_a_task_not_for_the_user() {
    let all_day = || day_run("23 09:00", "24 12:00");
    let mut rows: Vec<(&str, Sim, Vec<&str>)> = Vec::new();
    let begins = "23 09:00:00 new window";
    rows.push(("a and e", all_day(), vec![begins, "23 09:08:00 end"]));
    let resumed = ["23 09:20:00 again window", "23 09:24:00 end"];
    for (row, stop, go, pause) in [
        ("b", E::Task(true), E::Task(false), "23 09:04:00 pause task"),
        (
            "c",
            E::Mains(false),
            E::Mains(true),
            "23 09:04:00 pause battery",
        ),
        (
            "d",
            E::Memory(MemoryIs::Held),
            E::Memory(MemoryIs::Ok),
            "23 09:04:00 pause memory",
        ),
        (
            "f",
            E::Window(false),
            E::Window(true),
            "23 09:04:00 pause input",
        ),
    ] {
        let sim = all_day().on("23 09:03", stop).on("23 09:20", go);
        rows.push((row, sim, vec![begins, pause, resumed[0], resumed[1]]));
    }
    let gone = |last| day_run("23 09:00", last).on("23 09:03", E::Window(false));
    let pause = "23 09:04:00 pause input";
    let noon = ["23 12:10:00 again idle", "23 12:14:00 end"];
    rows.push(("g", gone("23 12:00"), vec![begins, pause, noon[0], noon[1]]));
    let late = "23 21:57:00 new window";
    let ten = "23 22:01:00 pause input";
    rows.push((
        "h",
        day_run("23 21:57", "23 22:30"),
        vec![late, ten, "23 22:40:00 again idle", "23 22:44:00 end"],
    ));
    rows.push((
        "k",
        gone("23 09:01:30"),
        vec![begins, pause, "23 09:11:30 again idle", "23 09:15:30 end"],
    ));
    rows.push((
        "l",
        day_run("23 21:57", "23 21:56"),
        vec![late, ten, "23 22:06:00 again idle", "23 22:10:00 end"],
    ));
    for (row, sim, want) in rows {
        let sim = sim.until("24 04:00");
        assert_eq!(sim.outline()[..want.len()], want, "{row}");
        assert_eq!(sim.power, NONE, "{row}");
        let calls = sim
            .story
            .iter()
            .filter(|line| line.ends_with(" r2"))
            .count();
        assert_eq!(
            calls,
            sim.starts()
                .iter()
                .filter(|line| line.contains("new"))
                .count(),
            "{row}"
        );
    }
    let kept = day_run("23 09:00", "23 12:00").on("23 09:03", E::KeepAwake(true));
    let kept = kept.until("23 21:00");
    assert_eq!(kept.outline(), [begins, pause, noon[0], noon[1]], "m");
    assert_eq!(kept.power, ["23 09:03:00 on", "23 12:14:00 off"], "m");
}

#[test]
fn t62_j_tries_by_day() {
    let sim = day_run("23 09:00", "24 12:00").change(|sim| sim.broken = true);
    let want = [
        "23 09:00:00 new window",
        "23 10:00:00 again window",
        "23 13:00:00 again window",
        "24 05:00:00 again window",
    ];
    assert_eq!(sim.until("24 05:59").starts(), want);
}

#[test]
fn x1_x2_x3_between_day_and_night() {
    let sim = day_run("23 09:00", "23 08:51").on("23 09:03", E::Window(false));
    let want = ["23 09:00:00 new window", "23 09:08:00 end"];
    assert_eq!(
        sim.until("23 21:00").outline(),
        want,
        "x1, ten minutes are over at 09:04"
    );

    let night = |back: &str| {
        let sim = Sim::new("23 04:00")
            .types("23 03:40", "23 04:46")
            .types(back, "23 12:00");
        open(sim, "23 04:00").until("23 21:00")
    };
    let want = ["23 04:56:00 new idle", "23 05:06:00 end"];
    assert_eq!(night("23 05:01").outline(), want, "x2, it goes on by day");
    let want = [
        "23 04:56:00 new idle",
        "23 04:58:00 pause input",
        "23 05:00:00 again window",
        "23 05:08:00 end",
    ];
    assert_eq!(night("23 04:57").outline(), want, "x3");
}

/// Plugged in, may not be kept awake; the user is back on Wed at 08:00, and svapna's window at 08:05.
fn back_at_eight(until: &str) -> Sim {
    let sim = Sim::new("22 21:00")
        .types("22 20:00", "22 22:30")
        .types("23 08:00", until);
    let sim = sim.on("23 08:00", E::Wake).on("23 08:05", E::Window(true));
    sim.change(|sim| sim.sleeper = true)
}

#[test]
fn t63_a_laptop_that_sleeps_and_may_not_be_kept_awake() {
    let night = ["22 22:35:00 sleeps", "23 08:00:00 wakes"];
    let sim = back_at_eight("23 12:30").until("23 22:00");
    let story = [
        night[0],
        night[1],
        "23 08:05:00 new window",
        "23 08:05:00 r1",
        "23 08:07:00 g1",
        "23 08:09:00 a",
        "23 08:11:00 s",
        "23 08:13:00 v",
        "23 08:15:00 end",
        "23 12:35:00 sleeps",
    ];
    sim.assert_story("t63", &story, &[]);

    let task = back_at_eight("23 12:30").on("23 08:06", E::Task(true));
    let task = task.on("23 08:30", E::Task(false)).until("23 12:00");
    let want = [
        "23 08:05:00 new window",
        "23 08:07:00 pause task",
        "23 08:30:00 again window",
        "23 08:38:00 end",
    ];
    assert_eq!(task.outline()[2..], want, "a");

    let left = back_at_eight("23 08:07")
        .types("23 09:00", "23 12:00")
        .on("23 09:00", E::Wake);
    let left = left.until("23 11:00");
    let story = [
        "23 08:11:00 s",
        "23 08:12:00 sleeps",
        "23 09:00:00 wakes",
        "23 09:00:00 v",
        "23 09:02:00 end",
    ];
    assert_eq!(left.story[6..], story, "b");

    let closed = Sim::new("22 21:00")
        .types("22 20:00", "22 22:30")
        .types("23 08:00", "23 17:00");
    let closed = closed.on("23 08:00", E::Wake).on("23 17:00", E::Sleep);
    let closed = closed
        .on("24 08:00", E::Wake)
        .on("24 08:01", E::Now)
        .types("24 08:00", "24 09:00");
    let closed = closed.change(|sim| sim.sleeper = true).until("24 08:30");
    assert_eq!(closed.starts(), ["24 08:01:00 new wish"], "c");

    let battery = back_at_eight("23 12:30").change(|sim| sim.facts.mains = None);
    assert_eq!(battery.until("23 22:00").starts(), NONE, "d");
}
