//! What the user gets: the same numbers as the program's, ten windows at most, and drops only when there are enough (T-D8-26, 27, and T-D10a-62), by the pure part; the daemon's `dream.report` comes with D10a.

use crate::lab::Home;
use crate::led::{Led, On, at, read, said};
use crate::nodes::{PA, PB};
use crate::whole::{eight_weeks, two_projects};

/// The table as words, its runs by the dream's place; that each number is REPORT's is held by MODEL in every report.
fn answer(led: &Led, label: &str) -> (Vec<String>, String) {
    let table = led.report(label).table;
    let mut text = said(&table);
    for dream in 0..led.dreams.len() {
        text = text.replace(&led.run_of(dream), &format!("D{}", dream + 1));
    }
    let text = text.replace(PA, "PA").replace(PB, "PB");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let sums = lines.pop().expect("the sums");
    (lines, sums)
}

const ALL: &str = "30/30 100% then 20/20 100%";

#[test]
fn t26_what_the_user_gets() {
    let ten = "PPPPPPPRCF";
    let rows: [(&str, Led, &[String], &str); 9] = [
        (
            "11 a, twice",
            Led::ser(&format!("P*30 |D| {ten}{ten}")),
            &["D1 2026-12-06T17:10:00Z PA: 30/30 100% then 14/20 70% | 30/30 100% then 18/20 90%".to_owned()],
            "compared 1, cut 0, filling 0, drops none",
        ),
        (
            "12 a",
            Led::ser("P*30 |D| P*19"),
            &[],
            "compared 0, cut 0, filling 1, drops none",
        ),
        (
            "12 k",
            Led::ser("(Pn)*20 |D| (Pn)*12"),
            &[format!("D1 2026-12-08T17:10:00Z PA: tooFew | {ALL}")],
            "compared 1, cut 0, filling 0, drops none",
        ),
        (
            "cut for one rate",
            Led::ser("P*30 |D| (Pn)*10 |D| P*20"),
            &[
                "D2 2026-12-10T17:10:00Z PA: 30/30 100% then 20/20 100% | 30/30 100% then 20/20 100%".to_owned(),
                format!("D1 2026-12-06T17:10:00Z PA: tooFew | {ALL}"),
            ],
            "compared 2, cut 0, filling 0, drops none",
        ),
        (
            "13 b",
            Led::ser("P*30 |D user| P*20").and("PB", "n*50"),
            &[
                format!("D1 2026-12-06T17:10:00Z PA: {ALL} | {ALL}"),
                format!("D1 2026-12-06T17:10:00Z PB: noTests | {ALL}"),
            ],
            "compared 1, cut 0, filling 0, drops none",
        ),
        (
            "14 a",
            Led::ser("P*30 |D| P*12 |D| P*20"),
            &[format!("D2 2026-12-09T17:10:00Z PA: {ALL} | {ALL}")],
            "compared 1, cut 1, filling 0, drops none",
        ),
        (
            "16 a",
            Led::ser("P*24 R*6 |D| R*9 P*11"),
            &[format!("D1 2026-12-06T17:10:00Z PA: 24/30 80% then 11/20 55% | {ALL}")],
            "compared 1, cut 0, filling 0, drops none",
        ),
        (
            "21",
            two_projects(),
            &["D1 2026-12-10T17:10:00Z PA: 24/30 80% then 11/20 55% | 30/30 100% then 18/20 90%".to_owned()],
            "compared 1, cut 0, filling 2, drops none",
        ),
        ("no task", Led::default(), &[], "compared 0, cut 0, filling 0, drops none"),
    ];
    for (row, led, windows, sums) in rows {
        assert_eq!(
            answer(&led, row),
            (windows.to_vec(), sums.to_owned()),
            "{row}"
        );
    }
}

#[test]
fn t26_eight_weeks() {
    let (windows, sums) = answer(&eight_weeks(), "eight weeks");
    let starts: Vec<&str> = windows.iter().map(|line| &line[..23]).collect();
    let days = [
        "D6 2026-12-30T17:10:00Z",
        "D5 2026-12-20T17:10:00Z",
        "D4 2026-12-14T17:10:00Z",
    ];
    assert_eq!(starts, days);
    assert_eq!(sums, "compared 3, cut 4, filling 0, drops none");
}

/// T-D8-26: `at` is the commit's, from which the day comes, also right after midnight.
#[test]
fn t26_a_dream_after_midnight() {
    let mut led = Led::ser("P*50");
    led.dream(at(7, "00:30"), "D");
    let (windows, _) = answer(&led, "midnight");
    assert_eq!(
        windows,
        [format!("D1 2026-12-06T19:00:00Z PA: {ALL} | {ALL}")]
    );
}

/// T-D8-27: `n` dreams in PA with a full window each, and PB without one.
fn many(n: usize, pb: usize) -> Led {
    let mut led = Led::ser(&format!("P*30 {}", "|D| P*20".repeat(n)));
    if n > 0 {
        led.change_after(1..6, |task| task.letter = 'R');
    } else {
        led.tasks.clear();
    }
    led = led.and("PB", &format!("P*30 R*5 P*{}", pb - 35));
    led.nightly = true;
    led
}

#[test]
fn t27_ten_windows_and_when_the_drops_are_shown() {
    let rows = [
        (
            "a",
            9,
            130,
            9,
            "compared 9, cut 0, filling 0, drops 1 of 9, 1 of 5",
        ),
        (
            "b",
            10,
            130,
            10,
            "compared 10, cut 0, filling 0, drops 1 of 10, 1 of 5",
        ),
        (
            "c",
            11,
            130,
            10,
            "compared 11, cut 0, filling 0, drops 1 of 11, 1 of 5",
        ),
        (
            "d",
            5,
            130,
            5,
            "compared 5, cut 0, filling 0, drops 1 of 5, 1 of 5",
        ),
        ("e", 4, 130, 4, "compared 4, cut 0, filling 0, drops none"),
        ("f", 5, 110, 5, "compared 5, cut 0, filling 0, drops none"),
        ("g", 0, 130, 0, "compared 0, cut 0, filling 0, drops none"),
    ];
    for (row, n, pb, shown, sums) in rows {
        let (windows, own) = answer(&many(n, pb), row);
        assert_eq!(own, sums, "{row}");
        let runs = windows
            .iter()
            .map(|line| line.split(' ').next().expect("a run"));
        let runs: Vec<String> = runs.map(str::to_owned).collect();
        let wanted = (0..n).rev().take(shown).map(|n| format!("D{}", n + 1));
        assert_eq!(runs, wanted.collect::<Vec<_>>(), "{row}: newest first");
    }
    let home = Home::bare("nothing");
    let empty = said(&read(&home).table());
    assert_eq!(empty, "compared 0, cut 0, filling 0, drops none\n");
}

/// T-D10a-62 g2: a window counts once.
#[test]
fn t26_cut_for_one_rate_and_filling_for_the_other() {
    // The model changes after the first rate's 12th; the 13th of the second rate still waits for its label.
    let mut led = Led::ser("P*30 |D| P*12 |D| P*3");
    led.tasks[0].on = On::None;
    let (windows, sums) = answer(&led, "cut");
    assert_eq!(
        (windows.len(), sums.as_str()),
        (0, "compared 0, cut 1, filling 1, drops none")
    );
}
