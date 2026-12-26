//! The same look at days without a promotion (T-D8-17).

use crate::led::{HYDROGEN, Led, Report, at};

/// Each day of PA that counts, as `6 Dec: 30 then 15`, by the first rate that has a full window.
fn days(report: &Report) -> Vec<String> {
    // 1 Dec 2026 is the 20,788th day after the first of 1970.
    const BEFORE_FIRST: i64 = 20_787;
    let days = report.numbers.quiet_days.iter().map(|day| {
        let full = day.rates.iter().flatten().next().expect("a full window");
        let (before, after) = (full.before.0, full.after.0);
        format!("{} Dec: {before} then {after}", day.day - BEFORE_FIRST)
    });
    days.collect()
}

#[test]
fn t17_days_without_a_promotion() {
    let then = "(PPPR)*5 P*10 R*10 P*45";
    let own = ["12 Dec: 25 then 10", "16 Dec: 20 then 20"];
    let all = [
        "6 Dec: 30 then 15",
        "10 Dec: 25 then 10",
        "14 Dec: 17 then 20",
        "18 Dec: 20 then 20",
    ];
    let rows: [(&str, String, &[&str], &str, &str); 8] = [
        (
            "a",
            "R*5 P*45".to_owned(),
            &["6 Dec: 30 then 15", "10 Dec: 25 then 20"],
            "0 of 0",
            "1 of 2",
        ),
        (
            "b",
            "R*5 P*25".to_owned(),
            &["6 Dec: 30 then 15"],
            "0 of 0",
            "1 of 1",
        ),
        ("c", format!("|D| {then}"), &own, "1 of 1", "1 of 2"),
        ("d", format!("|D user| {then}"), &own, "1 of 1", "1 of 2"),
        ("e", format!("|D none| {then}"), &all, "0 of 0", "2 of 4"),
        ("e2", format!("|D PB| {then}"), &all, "", "2 of 4"),
        (
            "f",
            "n*20".to_owned(),
            &["6 Dec: 30 then 20"],
            "0 of 0",
            "0 of 1",
        ),
        ("no task", String::new(), &[], "0 of 0", "0 of 0"),
    ];
    for (row, then, counted, after_dream, after_day) in rows {
        let said = Led::ser(&format!("P*30 {then}")).report(row);
        assert_eq!(days(&said), counted, "{row}");
        let (dreams, quiet) = said.drops();
        assert_eq!(quiet, after_day, "{row}");
        if row != "e2" {
            assert_eq!(dreams, after_dream, "{row}");
        }
        assert!(!said.text.contains("Dec"), "{row}: no day stands by itself");
    }
}

/// T-D8-17 f: the first rate never has 20 after.
#[test]
fn t17_by_the_second_rate() {
    let said = Led::ser("P*30 n*50").report("f");
    assert_eq!(days(&said), ["6 Dec: 30 then 20", "10 Dec: 30 then 20"]);
    assert_eq!(said.drops().1, "0 of 2");
    let first = &said.numbers.quiet_days[0].rates[0];
    assert!(first.is_none(), "the first rate has no window");
}

/// T-D8-17: a dream after midnight lies between the tasks of two days.
#[test]
fn t17_a_dream_after_midnight() {
    let mut led = Led::ser("P*80");
    led.dream(at(7, "00:30"), "D");
    let said = led.report("after midnight");
    assert_eq!(days(&said), ["12 Dec: 30 then 20"]);
    assert_eq!(said.drops(), ("0 of 1".to_owned(), "0 of 1".to_owned()));
}

/// T-D8-17: only a day that svapna wrote down is looked at.
#[test]
fn t17_only_days_with_a_line() {
    let led = Led::ser("P*30 R*5 P*45");
    let text = led.text();
    let lines = text
        .lines()
        .filter(|line| !line.contains("\"day\":\"2026-12-06\""));
    let text: String = lines.map(|line| format!("{line}\n")).collect();
    let said = Report::of("no line", &text);
    assert_eq!(days(&said), ["7 Dec: 25 then 20", "11 Dec: 25 then 20"]);
}

/// T-D8-17: what cuts a window after a dream also keeps a day from counting.
#[test]
fn t17_a_day_that_is_cut_does_not_count() {
    type Set = fn(&mut Led);
    assert_eq!(Led::ser("P*50").report("as it is").drops().1, "0 of 1");
    let rows: [(&str, Set); 4] = [
        ("the user", |led| {
            led.edits.push((at(9, "08:30"), vec!["user".to_owned()]));
        }),
        ("model", |led| {
            led.tasks[40..]
                .iter_mut()
                .for_each(|task| task.model = HYDROGEN);
        }),
        ("prompt", |led| {
            led.tasks[40..].iter_mut().for_each(|task| task.prompt = 7);
        }),
        ("level", |led| {
            led.tasks[40..]
                .iter_mut()
                .for_each(|task| task.thinking = None);
        }),
    ];
    for (row, set) in rows {
        let mut led = Led::ser("P*50");
        set(&mut led);
        assert_eq!(led.report(row).drops().1, "0 of 0", "{row}");
    }
    let mut late = Led::ser("P*55");
    late.tasks[50..].iter_mut().for_each(|task| task.prompt = 7);
    assert_eq!(late.report("after the 20th").drops().1, "0 of 1");
    for (logic, count) in [(1, "0 of 1"), (2, "0 of 0")] {
        let text = format!("P*5 |D none| P*35 |D none logic{logic}| P*10");
        assert_eq!(Led::ser(&text).report("logic").drops().1, count, "{logic}");
    }
}
