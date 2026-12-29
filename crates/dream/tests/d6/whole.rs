//! Whole nights on the fake laptop: T-D6-09, 11 to 15, 17, 19, 21, 45, 46 and 59.

use std::time::Duration;

use svapna_dream::{Failures, MemoryIs};

use crate::facts::*;
use crate::random::Draw;
use crate::sim::*;

const NONE: [&str; 0] = [];

/// Every day at 21:55 the user touches the keyboard for the last time.
fn evenings(mut sim: Sim) -> Sim {
    for day in 22..31 {
        sim = sim.key(&format!("{day} 21:55"));
    }
    sim
}

#[test]
fn t09_a_run_that_cant_be_built() {
    let sim = evenings(Sim::new("22 22:00"));
    let sim = sim.change(|sim| (sim.bad_build, sim.facts.input) = (true, tick("22 21:55")));
    let sim = sim.until("30 12:00");
    let mut want = vec![
        "22 22:05:00 new idle",
        "22 23:15:00 again idle",
        "23 02:15:00 again idle",
    ];
    let days: Vec<String> = (23..29)
        .flat_map(|day| {
            let line = |day: u32, time: &str| format!("{day} {time}:00 again idle");
            [
                line(day, "22:05"),
                line(day, "23:05"),
                line(day + 1, "02:05"),
            ]
        })
        .collect();
    want.extend(days.iter().map(String::as_str));
    want.push("29 22:05:00 again idle");
    assert_eq!(want.len(), 22);
    want.extend(["29 23:05:00 new idle", "30 02:15:00 again idle"]);
    assert_eq!(sim.starts(), want);
    let calls = sim.story.iter().filter(|line| line.ends_with(" r1"));
    assert_eq!(calls.count(), 2, "no answer is paid for again");
    let drop = sim.story.iter().position(|line| line == "29 23:05:00 drop");
    let new = sim
        .story
        .iter()
        .position(|line| line == "29 23:05:00 new idle");
    assert_eq!(new, drop.map(|at| at + 1), "in the same moment");
}

#[test]
fn t11_a_quiet_week() {
    let sim = Sim::new("21 22:00").change(|sim| sim.facts.ended = vec![at("20 22:30")]);
    let sim = evenings(sim).until("28 21:59:59");
    let want: Vec<String> = (21..28)
        .map(|day| format!("{day} 22:05:00 new idle"))
        .collect();
    assert_eq!(sim.starts(), want);
    assert!(sim.fired.len() <= 175, "{}", sim.fired.len());
    assert!(sim.fired.len() > 150, "the notes' 05:00 too");
    assert_eq!(sim.power, NONE);
}

#[test]
fn t11_a_busy_evening() {
    let sim = Sim::new("22 21:59:59").types("22 21:00", "23 02:00");
    let sim = sim.until("23 02:10:00");
    assert_eq!(sim.starts(), ["23 02:10:00 new idle"]);
    assert!(sim.fired.len() <= 26, "{}", sim.fired.len());
}

#[test]
fn t11_never_more_than_twice_in_ten_minutes() {
    let mut draw = Draw(0x5EED_0011);
    let mut started = 0;
    for night in 0..1_000 {
        let mut sim = Sim::new("22 21:50");
        for _ in 0..draw.below(40) {
            let from = tick("22 21:50") + MINUTE * u32::try_from(draw.below(720)).expect("small");
            let to = from + Duration::from_secs(draw.below(1_500));
            let text =
                |tick_at: Duration| say(at("22 21:50") + tick_at.saturating_sub(tick("22 21:50")));
            sim = sim.types(&text(from), &text(to));
        }
        let sim = sim.until("23 21:59");
        for three in sim.fired.windows(3) {
            assert!(
                three[2].saturating_sub(three[0]) >= 10 * MINUTE,
                "{night}: {three:?}"
            );
        }
        assert!(
            sim.starts().len() <= 1 + sim.outline().iter().filter(|l| l.contains("pause")).count()
        );
        started += usize::from(!sim.starts().is_empty());
    }
    assert!(started > 800, "{started}");
}

#[test]
fn t11_the_wall_clock_is_set() {
    let forward = Sim::new("22 15:00").change(|sim| sim.facts.input = tick("22 14:40"));
    let forward = forward.on("22 15:20", E::Clock(430)).until("22 17:00");
    assert_eq!(
        forward.starts(),
        ["22 23:10:00 new idle"],
        "an hour of real time at most"
    );

    let back = Sim::new("22 22:00").key("22 21:55").key("24 02:55");
    let back = back.on("23 02:00", E::Clock(-300)).until("24 03:30");
    assert_eq!(
        back.starts(),
        ["22 22:05:00 new idle", "23 22:05:00 new idle"],
        "no second run in the same night"
    );

    let far = Sim::new("22 22:00").key("22 21:55");
    let far = far.on("23 02:00", E::Clock(-8_040));
    let far = far.until("23 11:00");
    assert_eq!(far.starts().len(), 2, "{:?}", far.starts());
    assert!(far.starts()[1].starts_with("17 "), "{:?}", far.starts());
}

#[test]
fn t12_nights_that_fail() {
    let tries =
        |sim: Sim| evenings(sim.change(|sim| (sim.broken, sim.facts.keep_awake) = (true, true)));
    let plain = tries(Sim::new("22 22:00")).until("23 22:10");
    let want = [
        "22 22:05:00 new idle",
        "22 23:05:00 again idle",
        "23 02:05:00 again idle",
        "23 22:05:00 again idle",
    ];
    assert_eq!(plain.starts(), want);
    let power = [
        "22 22:00:00 on",
        "22 22:05:00 off",
        "23 22:00:00 on",
        "23 22:05:00 off",
    ];
    assert_eq!(plain.power, power, "nothing between the tries");

    let typed = tries(Sim::new("22 22:00"))
        .types("22 23:00", "22 23:45")
        .until("23 21:00");
    let want = [
        "22 22:05:00 new idle",
        "22 23:55:00 again idle",
        "23 02:55:00 again idle",
    ];
    assert_eq!(typed.starts(), want, "a");

    let now = tries(Sim::new("22 22:00"))
        .on("22 22:30", E::Now)
        .until("22 22:40");
    let want = ["22 22:05:00 new idle", "22 22:30:00 again wish"];
    assert_eq!(now.starts(), want, "b");

    let paused = evenings(Sim::new("22 22:00")).types("22 22:06", "23 02:06");
    let paused = paused.until("23 03:00");
    assert_eq!(paused.facts.failures, Failures::default(), "d");
    let want = [
        "22 22:05:00 new idle",
        "22 22:07:00 pause input",
        "23 02:16:00 again idle",
        "23 02:24:00 end",
    ];
    assert_eq!(paused.outline(), want, "d");

    let restart = tries(Sim::new("22 22:00"))
        .on("22 22:20", E::Restart)
        .until("22 23:29");
    let want = ["22 22:05:00 new idle", "22 22:30:00 again idle"];
    assert_eq!(restart.starts(), want, "e");
}

/// Plugged in, N21 done, and the user stops typing at 22:30.
fn sleeper(keep_awake: bool) -> Sim {
    let sim = Sim::new("22 21:00").types("22 20:00", "22 22:30");
    sim.change(|sim| (sim.sleeper, sim.facts.keep_awake) = (true, keep_awake))
}

#[test]
fn t13_a_laptop_that_svapna_may_keep_awake() {
    let sim = sleeper(true).until("23 12:00");
    let story = [
        "22 22:40:00 new idle",
        "22 22:40:00 r1",
        "22 22:42:00 g1",
        "22 22:44:00 a",
        "22 22:46:00 s",
        "22 22:48:00 v",
        "22 22:50:00 end",
        "22 22:55:00 sleeps",
    ];
    sim.assert_story("plugged in", &story, &["22 22:00:00 on", "22 22:50:00 off"]);

    let battery = sleeper(true)
        .change(|sim| sim.facts.mains = None)
        .until("23 12:00");
    battery.assert_story("a", &["22 22:35:00 sleeps"], &[]);
    let pulled = sleeper(true)
        .on("22 22:36", E::Mains(false))
        .until("23 12:00");
    let power = ["22 22:00:00 on", "22 22:36:00 off"];
    pulled.assert_story("b", &["22 22:41:00 sleeps"], &power);
    for on in [None, Some(false)] {
        let off = sleeper(true)
            .change(|sim| sim.facts.on = on)
            .until("23 12:00");
        off.assert_story("c", &["22 22:35:00 sleeps"], &[]);
    }
    let sim = sleeper(false).until("23 12:00");
    sim.assert_story("d", &["22 22:35:00 sleeps"], &[]);
}

/// The last input is at 21:40, and the user opens the laptop on Wednesday at 08:00.
fn closed_before_ten(keep_awake: bool, window: bool) -> Sim {
    let sim = Sim::new("22 21:00").types("22 20:00", "22 21:40");
    let sim = sim.types("23 08:00", "23 12:30").on("23 08:00", E::Wake);
    let sim = sim.change(|sim| {
        (sim.sleeper, sim.facts.keep_awake, sim.facts.window) = (true, keep_awake, window);
    });
    sim.until("23 22:00")
}

#[test]
fn t14_a_laptop_that_was_closed_before_ten() {
    let sim = closed_before_ten(true, true);
    let outline = [
        "22 21:45:00 sleeps",
        "23 08:00:00 wakes",
        "23 12:40:00 new idle",
        "23 12:50:00 end",
        "23 12:55:00 sleeps",
    ];
    assert_eq!(sim.outline(), outline);
    assert_eq!(sim.power, ["23 08:00:00 on", "23 12:50:00 off"]);

    let window = closed_before_ten(false, true);
    let outline = [
        "23 08:00:00 new window",
        "23 08:10:00 end",
        "23 12:35:00 sleeps",
    ];
    assert_eq!(window.outline()[2..], outline, "while the user types");
    assert_eq!(window.power, NONE);
    let none = closed_before_ten(false, false);
    let story = [
        "22 21:45:00 sleeps",
        "23 08:00:00 wakes",
        "23 12:35:00 sleeps",
    ];
    none.assert_story("no window", &story, &[]);

    let sim = Sim::new("22 21:00").types("22 20:00", "22 23:00");
    let sim = sim.on("22 23:02", E::Mains(true)).change(|sim| {
        (sim.sleeper, sim.facts.keep_awake, sim.facts.mains) = (true, true, None);
    });
    let sim = sim.until("23 08:00");
    assert_eq!(sim.starts(), ["22 23:12:00 new idle"]);
    assert_eq!(sim.power, ["22 23:02:00 on", "22 23:22:00 off"]);
}

/// The PC was off from Tue 15 Dec to Tue 22 Dec 09:00.
fn off_for_a_week(keep_awake: bool) -> Sim {
    let sim = Sim::new("22 09:00")
        .types("22 09:00", "22 12:30")
        .types("22 13:00", "22 21:50");
    sim.change(|sim| {
        sim.facts.ended = vec![at("14 22:15")];
        (sim.facts.up, sim.facts.keep_awake) = (tick("22 09:00"), keep_awake);
    })
}

#[test]
fn t15_a_pc_that_was_off_for_a_week() {
    let outline = [
        "22 12:40:00 new idle",
        "22 12:50:00 end",
        "22 22:00:00 new idle",
        "22 22:10:00 end",
    ];
    assert_eq!(off_for_a_week(true).until("23 12:00").outline(), outline);

    let old = off_for_a_week(true).change(|sim| {
        let begun = at("15 08:00");
        sim.open = Some(Open {
            begun,
            now: false,
            done: 2,
        });
    });
    let old = old.until("22 21:00");
    let story = ["22 12:40:00 drop", "22 12:40:00 new idle", "22 12:40:00 r1"];
    assert_eq!(old.story[..3], story);

    let window = off_for_a_week(false)
        .on("22 09:05", E::Window(true))
        .until("23 12:00");
    let outline = [
        "22 09:05:00 new window",
        "22 09:15:00 end",
        "22 22:00:00 new idle",
        "22 22:10:00 end",
    ];
    assert_eq!(window.outline(), outline);
}

#[test]
fn t17_the_user_comes_back_in_the_middle() {
    let sim = Sim::new("22 21:00").types("22 20:00", "22 22:50");
    let sim = sim
        .types("22 23:03", "22 23:30")
        .key("22 23:40:30")
        .change(|sim| {
            sim.calls = vec![("r1", 2), ("r2", 4), ("r3", 2), ("g1", 2)];
            (sim.sleeper, sim.facts.keep_awake) = (true, true);
        });
    let story = [
        "22 23:00:00 new idle",
        "22 23:00:00 r1",
        "22 23:02:00 r2",
        "22 23:06:00 pause input",
        "22 23:40:00 again idle",
        "22 23:40:00 r3",
        "22 23:42:00 g1",
        "22 23:44:00 end",
        "22 23:49:00 sleeps",
    ];
    let power = ["22 22:00:00 on", "22 23:44:00 off"];
    sim.until("23 12:00").assert_story("t17", &story, &power);
}

/// A run that paused at 23:00 after r1; everything else has held since 20:00.
fn paused() -> Sim {
    Sim::new("22 23:00").change(|sim| {
        let begun = at("22 22:58");
        sim.open = Some(Open {
            begun,
            now: false,
            done: 1,
        });
        sim.facts.input = tick("22 20:00");
    })
}

#[test]
fn t19_it_goes_on_by_itself() {
    let quiet = |sim: Sim| sim.key("22 23:00");
    let rows: [(&str, Sim, &str); 11] = [
        (
            "a",
            paused().types("22 22:59", "22 23:30"),
            "22 23:40:00 again idle",
        ),
        (
            "b",
            paused()
                .change(|sim| sim.facts.mains = None)
                .on("22 23:30", E::Mains(true)),
            "22 23:40:00 again idle",
        ),
        (
            "c",
            paused()
                .change(|sim| sim.facts.no_task = None)
                .on("22 23:30", E::Task(false)),
            "22 23:40:00 again idle",
        ),
        (
            "d",
            paused()
                .change(|sim| sim.facts.memory = MemoryIs::Held)
                .on("22 23:30", E::Memory(MemoryIs::Ok)),
            "22 23:30:00 again idle",
        ),
        (
            "e",
            quiet(paused())
                .on("22 23:05", E::Sleep)
                .on("23 07:00", E::Wake),
            "23 07:10:00 again idle",
        ),
        (
            "f",
            paused().types("22 22:59", "23 22:30"),
            "23 22:40:00 again idle",
        ),
        (
            "g",
            paused()
                .on("22 23:00", E::No)
                .on("28 12:00", E::Yes)
                .key("28 12:00")
                .change(|sim| sim.facts.on = Some(false)),
            "28 12:10:00 again idle",
        ),
        (
            "h",
            paused()
                .on("30 12:00", E::Yes)
                .key("30 12:00")
                .change(|sim| sim.facts.on = Some(false)),
            "30 12:10:00 new idle",
        ),
        (
            "i",
            quiet(paused())
                .on("22 23:05", E::Sleep)
                .on("23 07:00", E::Wake)
                .change(|sim| sim.facts.window = true),
            "23 07:00:00 again window",
        ),
        (
            "j",
            paused()
                .types("22 22:59", "23 09:00")
                .change(|sim| sim.facts.window = true),
            "23 05:00:00 again window",
        ),
        (
            "k",
            paused().types("22 22:59", "23 09:00").change(|sim| {
                (sim.facts.window, sim.facts.keep_awake) = (true, true);
            }),
            "23 09:10:00 again idle",
        ),
    ];
    for (row, sim, want) in rows {
        let sim = sim.until("30 12:15");
        assert_eq!(sim.starts().first(), Some(&want), "{row}");
        let asked = |call: &str| sim.story.iter().filter(|line| line[12..] == *call).count();
        assert_eq!(
            asked("r1"),
            sim.starts()
                .iter()
                .filter(|line| line.contains("new"))
                .count()
        );
        let dropped = sim.story.iter().any(|line| line.ends_with("drop"));
        assert_eq!(dropped, row == "h", "{row}");
    }
}

/// The timeline of T-D6-21.
fn timeline(keep_awake: bool) -> Sim {
    let sim = Sim::new("22 21:59")
        .types("22 20:00", "22 22:05")
        .key("22 23:50");
    let sim = sim
        .on("22 22:10", E::Task(true))
        .on("22 22:20", E::Task(false));
    let sim = sim
        .on("22 22:40", E::Mains(false))
        .on("22 22:50", E::Mains(true));
    let sim = sim.on("22 23:05", E::Sleep).on("22 23:50", E::Wake);
    sim.change(|sim| {
        sim.facts.keep_awake = keep_awake;
        sim.calls = vec![("1", 8), ("2", 4), ("3", 2), ("4", 4), ("5", 10)];
    })
}

const TIMELINE: [&str; 13] = [
    "22 22:30:00 new idle",
    "22 22:30:00 1",
    "22 22:38:00 2",
    "22 22:42:00 pause battery",
    "22 23:00:00 again idle",
    "22 23:00:00 3",
    "22 23:02:00 4",
    "22 23:05:00 sleeps",
    "22 23:50:00 wakes",
    "22 23:50:00 pause input",
    "23 00:00:00 again idle",
    "23 00:00:00 5",
    "23 00:10:00 end",
];

#[test]
fn t21_the_power_request_through_one_night() {
    let power = [
        "22 22:00:00 on",
        "22 22:10:00 off",
        "22 22:20:00 on",
        "22 22:40:00 off",
        "22 22:50:00 on",
        "22 23:05:00 off",
        "22 23:50:00 on",
        "23 00:10:00 off",
    ];
    timeline(true)
        .until("23 21:59")
        .assert_story("on", &TIMELINE, &power);
    timeline(false)
        .until("23 21:59")
        .assert_story("off", &TIMELINE, &[]);

    let switched = timeline(true).on("22 22:32", E::KeepAwake(false));
    let switched = switched
        .on("22 22:35", E::KeepAwake(true))
        .until("23 21:59");
    let more = ["22 22:32:00 off", "22 22:35:00 on"];
    assert_eq!(switched.story, TIMELINE);
    assert_eq!(switched.power[3..5], more, "in the middle of a call");
    assert_eq!(switched.power.len(), power.len() + 2);

    for (what, event) in [
        ("a task", E::Task(true)),
        ("held", E::Memory(MemoryIs::Held)),
        ("a no", E::No),
        ("battery", E::Mains(false)),
    ] {
        let sim = timeline(true).on("22 22:31", event).until("22 22:37:59");
        assert_eq!(
            sim.power[3..],
            ["22 22:31:00 off"],
            "{what}: before the answer"
        );
    }
}

/// `/dream now` on Tue at 15:00, on battery, while the user types all the time.
fn wished() -> Sim {
    let sim = Sim::new("22 14:59")
        .types("22 14:00", "22 21:00")
        .on("22 15:00", E::Now);
    sim.change(|sim| sim.facts.mains = None)
}

#[test]
fn t45_a_wished_run_pauses_only_for_a_task_or_memory() {
    let plain = ["22 15:00:00 new wish", "22 15:10:00 end"];
    let plug = wished()
        .on("22 15:03", E::Mains(true))
        .on("22 15:05", E::Mains(false));
    assert_eq!(plug.until("22 21:59").outline(), plain, "a");

    let task = wished()
        .on("22 15:05", E::Task(true))
        .on("22 15:09", E::Task(false));
    let want = [
        "22 15:00:00 new wish",
        "22 15:06:00 pause task",
        "22 15:09:00 again wish",
        "22 15:13:00 end",
    ];
    assert_eq!(task.until("22 21:59").outline(), want, "b");

    let held = wished().on("22 15:05", E::Memory(MemoryIs::Held));
    let held = held
        .on("22 15:20", E::Memory(MemoryIs::Ok))
        .until("22 21:59");
    let want = [
        "22 15:06:00 pause memory",
        "22 15:20:00 again wish",
        "22 15:24:00 end",
    ];
    assert_eq!(held.outline()[1..], want, "c");

    let already = wished().change(|sim| sim.facts.no_task = None);
    let already = already.on("22 15:07", E::Task(false)).until("22 21:59");
    assert_eq!(
        already.outline(),
        ["22 15:07:00 new wish", "22 15:17:00 end"],
        "d"
    );

    let restart = wished()
        .on("22 15:05", E::Restart)
        .on("22 20:00", E::Mains(true));
    let restart = restart.until("22 22:30");
    let want = [
        "22 15:00:00 new wish",
        "22 22:00:00 again idle",
        "22 22:06:00 new idle",
    ];
    assert_eq!(
        restart.starts(),
        want,
        "f: N21 is done, and N22 still owes its own run (S1)"
    );

    let off = wished().on("22 15:03", E::No).until("24 12:00");
    let want = ["22 15:00:00 new wish", "22 15:04:00 pause off"];
    assert_eq!(off.outline(), want, "g");
    for sim in [plug_free(), wished()] {
        assert_eq!(sim.until("22 21:59").power, NONE);
    }
}

/// The same on mains.
fn plug_free() -> Sim {
    wished().change(|sim| sim.facts.mains = Some(tick("20 12:00")))
}

#[test]
fn t44_n_and_x12_a_wished_run_holds_the_pc_on_mains_alone() {
    let on = |sim: Sim| sim.change(|sim| sim.facts.keep_awake = true);
    let sim = on(plug_free()).until("22 21:59");
    assert_eq!(sim.power, ["22 15:00:00 on", "22 15:10:00 off"], "n");
    assert_eq!(on(wished()).until("22 21:59").power, NONE, "a, on battery");
    let sim = on(plug_free())
        .on("22 15:03", E::Mains(false))
        .on("22 15:05", E::Mains(true));
    let want = [
        "22 15:00:00 on",
        "22 15:03:00 off",
        "22 15:05:00 on",
        "22 15:10:00 off",
    ];
    assert_eq!(sim.until("22 21:59").power, want, "x12");
}

#[test]
fn t46_a_wished_run_just_before_the_nights_own() {
    let sim = Sim::new("22 22:00")
        .types("22 21:00", "22 22:03")
        .on("22 22:03", E::Now);
    let sim = sim.until("23 21:59");
    let want = [
        "22 22:03:00 new wish",
        "22 22:13:00 end",
        "22 22:13:00 new idle",
        "22 22:23:00 end",
    ];
    assert_eq!(sim.outline(), want, "N22 still owes its own run");

    let full = Sim::new("22 23:30").change(|sim| sim.facts.ended.push(at("22 22:15")));
    let full = full.on("23 10:00", E::Now).until("23 22:01");
    let want = ["23 10:00:00 new wish", "23 22:00:00 new idle"];
    assert_eq!(full.starts(), want, "it doesn't move the next night's");
}

/// SHORT starts on Tue at 22:05, and the user types from 22:08 to 23:00.
fn working() -> Sim {
    let sim = Sim::new("22 22:00")
        .key("22 21:55")
        .types("22 22:08", "22 23:00");
    sim.change(|sim| sim.facts.keep_awake = true)
}

#[test]
fn t59_now_while_the_nights_run_works() {
    let sim = working().on("22 22:08", E::Now).until("23 21:59");
    assert_eq!(sim.outline(), ["22 22:05:00 new idle", "22 22:15:00 end"]);
    assert_eq!(sim.power, ["22 22:00:00 on", "22 22:15:00 off"]);

    let without = working().until("23 21:59");
    let want = [
        "22 22:05:00 new idle",
        "22 22:09:00 pause input",
        "22 23:10:00 again idle",
        "22 23:16:00 end",
    ];
    assert_eq!(without.outline(), want, "a");

    let pulled = working()
        .on("22 22:08", E::Now)
        .on("22 22:10", E::Mains(false));
    let pulled = pulled.until("23 21:59");
    assert_eq!(
        pulled.outline(),
        ["22 22:05:00 new idle", "22 22:15:00 end"],
        "b"
    );
    assert_eq!(pulled.power, ["22 22:00:00 on", "22 22:10:00 off"], "b");

    let task = working()
        .on("22 22:08", E::Now)
        .on("22 22:10", E::Task(true));
    let task = task.on("22 22:14", E::Task(false)).until("23 21:59");
    let want = [
        "22 22:05:00 new idle",
        "22 22:11:00 pause task",
        "22 22:14:00 again wish",
        "22 22:18:00 end",
    ];
    assert_eq!(task.outline(), want, "c");

    let killed = working().on("22 22:08", E::Now).on("22 22:10", E::Restart);
    let want = ["22 22:05:00 new idle", "22 23:10:00 again idle"];
    assert_eq!(killed.until("23 21:59").starts(), want, "d");
}

#[test]
fn t08_memory_is_ok_again_and_it_starts_at_once() {
    for memory in [MemoryIs::Held, MemoryIs::Unavailable] {
        let sim = Sim::new("22 21:50").types("22 21:00", "22 21:55");
        let sim = sim.on("22 23:30", E::Memory(MemoryIs::Ok)).change(|sim| {
            (sim.facts.memory, sim.facts.keep_awake) = (memory, true);
        });
        let sim = sim.until("22 23:35");
        assert_eq!(sim.starts(), ["22 23:30:00 new idle"], "{memory:?}");
        assert_eq!(sim.power, ["22 23:30:00 on"], "{memory:?}");
        assert!(sim.fired.is_empty(), "{memory:?}: no timer");
    }
}
