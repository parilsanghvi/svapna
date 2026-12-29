//! The two rates, too few tasks, and exactly 25 points (T-D8-11, 16, 22).

use crate::led::{Led, Report};

/// Both rates of PA over all its tasks, as svapna prints them.
fn over_all(tasks: &str) -> [String; 2] {
    Led::ser(tasks).report(tasks).project("PA")
}

/// T-D8-11: the counts, from a window whose 20 after hold the tasks; a rate over all tasks hides them under 20.
#[test]
fn t11_two_rates() {
    const NONE: &str = "none counts";
    let rows = [
        ("a", "PPPPPPPRCF", "7 of 10", "9 of 10"),
        ("b", "PPRRCCFFkkaad", "2 of 8", "8 of 10"),
        ("c", "nnnnnnnnnc", NONE, "9 of 10"),
        ("d", "vvvvc", NONE, "4 of 5"),
        ("e", "PPu", "2 of 2", "2 of 2"),
        ("e2", "PPw", "2 of 2", "2 of 2"),
        ("f", "PPCCfk", "2 of 4", "3 of 5"),
        ("f2", "PPCCFk", "2 of 5", "4 of 6"),
        ("g", "nnnnnPPPPR", "4 of 5", "10 of 10"),
        ("h", "kkaadw", NONE, "2 of 2"),
        ("i", "aadu", NONE, NONE),
    ];
    for (row, tasks, passed, not_corrected) in rows {
        // Twenty times the same tasks have the same share, and enough of them to be shown.
        let said = over_all(&format!("({tasks})*20"));
        for (said, one) in said.iter().zip([passed, not_corrected]) {
            let Some((good, all)) = one.split_once(" of ") else {
                let is_none = said == "no tests to compare" || said == "too few to tell (0 tasks)";
                assert!(is_none, "{row}: {said}");
                continue;
            };
            let twenty = |text: &str| 20 * text.parse::<usize>().expect("a count");
            let start = format!("{} of {} (", twenty(good), twenty(all));
            assert!(said.starts_with(&start), "{row}: {said}, not {start}");
        }
    }
    assert_eq!(over_all("(nnnnnnnnnc)*20")[1], "180 of 200 (90%)", "D8-A1");
}

/// T-D8-11: neither rate rises when a good task turns out to be a corrected one.
#[test]
fn t11_a_correction_never_raises_a_rate() {
    let share = |said: &str| {
        let (good, rest) = said.split_once(" of ").expect("counts");
        let all = rest.split_once(' ').expect("counts").0;
        [good, all].map(|n| n.parse::<usize>().expect("a count"))
    };
    let base = "PPRFkPPnvPPRPPkFPPPPnnvPPRPPPPPP";
    let before = over_all(base).map(|said| share(&said));
    for (place, letter) in base.char_indices() {
        let corrected = if "nv".contains(letter) { "c" } else { "C" };
        let mut changed = base.to_owned();
        changed.replace_range(place..=place, corrected);
        let after = over_all(&changed).map(|said| share(&said));
        for ([good, all], [good_now, all_now]) in before.iter().zip(after) {
            assert!(good_now * all <= good * all_now, "{letter} at {place}");
        }
    }
}

/// T-D8-22: a project's block.
#[test]
fn t22_too_few_and_nothing_to_compare() {
    let rows = [
        ("a", "P*19 F", "19 of 20 (95%)", "20 of 20 (100%)"),
        (
            "b",
            "P*18 F",
            "too few to tell (19 tasks)",
            "too few to tell (19 tasks)",
        ),
        ("c", "n*19 c", "no tests to compare", "19 of 20 (95%)"),
        (
            "d",
            "n*19 c P",
            "too few to tell (1 tasks)",
            "20 of 21 (95%)",
        ),
        (
            "e",
            "n*10 k",
            "too few to tell (0 tasks)",
            "too few to tell (11 tasks)",
        ),
        (
            "f",
            "aaddd",
            "too few to tell (0 tasks)",
            "too few to tell (0 tasks)",
        ),
    ];
    for (row, tasks, passed, not_corrected) in rows {
        assert_eq!(over_all(tasks), [passed, not_corrected], "{row}");
    }
    let zeros = "dreams that changed memory: 0, that promoted something: 0; tasks with a final label: 0\n\nin all\n  passed the first time: 0 full, 0 cut short, 0 not full\n  not corrected: 0 full, 0 cut short, 0 not full\n  a drop of 25 points: after a dream 0 of 0, after a day without a promotion 0 of 0\n";
    assert_eq!(Report::of("empty", "").text, zeros);
    let home = crate::lab::Home::bare("no-dreams");
    assert!(!home.d().exists());
    assert_eq!(crate::led::read(&home).report(), zeros, "no dreams folder");
    assert!(!home.d().exists(), "it made one");
}

/// T-D8-22: a project without tests has no first rate after a dream either, and none in the sums.
#[test]
fn t22_no_tests_after_a_dream() {
    let said = Led::ser("n*30 |D| n*20").report("no tests");
    assert_eq!(said.rates(1)[0], "no tests to compare");
    let sums = "\n  passed the first time: 0 full, 0 cut short, 0 not full\n  not corrected: 1 full, 0 cut short, 0 not full\n";
    assert!(said.text.contains(sums), "{}", said.text);
    for before in 20..30 {
        let said = Led::ser(&format!("P*{before} |D| P*20")).report("20 to 29");
        let line = format!("not full: before {before} of 30, after 20 of 20");
        assert_eq!(said.rates(1), [line.clone(), line]);
    }
}

/// T-D8-16: `before` good ones of 30 and `after` of 20, the bad ones last before the dream and first after it.
fn fall(before: usize, after: usize) -> Report {
    let times = |letter: char, n: usize| letter.to_string().repeat(n);
    let text = format!(
        "{}{} |D| {}{}",
        times('P', before),
        times('R', 30 - before),
        times('R', 20 - after),
        times('P', after)
    );
    Led::ser(&text).report(&format!("{before} then {after}"))
}

#[test]
fn t16_exactly_25_points() {
    let rows = [
        (
            24,
            11,
            "before 24 of 30 (80%), after 11 of 20 (55%), drop 25.0, would have fired",
        ),
        (
            24,
            12,
            "before 24 of 30 (80%), after 12 of 20 (60%), drop 20.0",
        ),
        (
            25,
            12,
            "before 25 of 30 (83%), after 12 of 20 (60%), drop 23.3",
        ),
        (
            21,
            9,
            "before 21 of 30 (70%), after 9 of 20 (45%), drop 25.0, would have fired",
        ),
        (
            20,
            20,
            "before 20 of 30 (67%), after 20 of 20 (100%), drop -33.3",
        ),
    ];
    for (before, after, line) in rows {
        let said = fall(before, after);
        assert_eq!(said.rates(1)[0], line);
        let fired = usize::from(line.ends_with("fired"));
        assert_eq!(said.drops().0, format!("{fired} of 1"), "{line}");
    }
    for (before, after) in [(9, 1), (12, 3), (15, 5), (18, 7), (27, 13), (30, 15)] {
        let line = fall(before, after).rates(1)[0].clone();
        let is_so = line.ends_with(", drop 25.0, would have fired");
        assert!(is_so, "{before} and {after}: {line}");
    }
    let said = Led::ser("n*30 |D| c*5 n*15").report("g");
    let line = "before 30 of 30 (100%), after 15 of 20 (75%), drop 25.0, would have fired";
    assert_eq!(said.rates(1)[1], line, "g");
    let said = Led::ser("n*30 |D| c*4 n*16").report("h");
    let line = "before 30 of 30 (100%), after 16 of 20 (80%), drop 20.0";
    assert_eq!(said.rates(1)[1], line, "h");
    let both = Led::ser("P*30 |D| C*5 P*15").report("both");
    assert!(both.rates(1).iter().all(|line| line.ends_with("fired")));
    assert_eq!(both.drops().0, "1 of 1", "a dream counts once");
}

/// T-D8-16 [P]: every pair there is.
#[test]
fn t16_all_651_pairs() {
    for before in 0..=30 {
        for after in 0..=20 {
            let line = fall(before, after).rates(1)[0].clone();
            let has_to = 2 * before >= 15 + 3 * after;
            assert_eq!(line.ends_with("would have fired"), has_to, "{line}");
        }
    }
}
