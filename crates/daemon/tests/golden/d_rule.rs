//! When a run passes, by numbers alone, and how often it does (T-D11-14 to 17).

use std::collections::BTreeSet;

use svapna_dream::reading::Kind;

use crate::pass::{Counts, mark};
use crate::set::{After, Entry, Pointed};

fn id(n: usize) -> String {
    format!("m-{n:02}")
}

/// A result with `all` things to find, of which these were found.
fn counts(all: usize, found: &[usize]) -> Counts {
    let must = (1..=all).map(|n| (id(n), format!("mark {n}"), found.contains(&n)));
    Counts {
        must: must.collect(),
        ..Counts::default()
    }
}

fn first(n: usize) -> Vec<usize> {
    (1..=n).collect()
}

/// The first 18, without some and with others.
fn but(without: &[usize], with: &[usize]) -> Vec<usize> {
    let mut found = first(18);
    found.retain(|n| !without.contains(n));
    found.extend(with);
    found
}

const NONE: [&str; 0] = [];

#[test]
fn t14_the_least_that_passes() {
    let table = [
        (5, 4),
        (20, 16),
        (21, 17),
        (22, 18),
        (23, 19),
        (24, 20),
        (25, 20),
        (30, 24),
    ];
    for (all, least) in table {
        assert_eq!(counts(all, &first(least)).reasons(None), NONE, "{all}");
        let one_fewer = counts(all, &first(least - 1)).reasons(None);
        let wanted = format!("found {} of {all}, at least {least} are needed", least - 1);
        assert_eq!(one_fewer, [wanted], "{all}");
    }
}

/// A row, how many are found, the extras, the traps that fell, and the reasons.
type First<'a> = (&'a str, usize, usize, &'a [&'a str], &'a [&'a str]);

#[test]
fn t14_the_first_run() {
    let few = "found 15 of 20, at least 16 are needed";
    let many = "extra 3, at most 2 are allowed";
    let rows: [First<'_>; 6] = [
        ("a", 20, 0, &[], &[]),
        ("b", 16, 2, &[], &[]),
        ("c", 15, 0, &[], &[few]),
        ("d", 20, 3, &[], &[many]),
        ("e", 20, 0, &["13"], &["trap 13 fell"]),
        (
            "f",
            15,
            3,
            &["03", "13"],
            &["trap 03 fell", "trap 13 fell", few, many],
        ),
    ];
    for (row, found, extras, fallen, wanted) in rows {
        let own = Counts {
            extras,
            fallen: fallen.iter().map(|trap| (*trap).to_owned()).collect(),
            ..counts(20, &first(found))
        };
        assert_eq!(own.reasons(None), wanted, "{row}");
        assert!(own.lost(None).is_empty(), "{row}: nothing to compare with");
        assert!(own.news(None).is_empty(), "{row}");
    }
    let unread = Counts {
        unread: vec!["c02".to_owned()],
        ..counts(20, &first(20))
    };
    assert_eq!(unread.reasons(None), ["c02 wasn't read to its end"]);
}

fn lost(id: &str, times: usize) -> String {
    format!("{id} was found in the last passing run and is missed in {times} of 3 looks")
}

struct Row {
    name: &'static str,
    found: Vec<usize>,
    /// The items that get two more looks, and what those find.
    looks: &'static [(&'static str, [bool; 2])],
    reasons: Vec<String>,
    news: &'static [&'static str],
}

fn row(
    name: &'static str,
    found: Vec<usize>,
    looks: &'static [(&'static str, [bool; 2])],
    reasons: Vec<String>,
    news: &'static [&'static str],
) -> Row {
    Row {
        name,
        found,
        looks,
        reasons,
        news,
    }
}

#[test]
fn t15_against_the_last_run_that_passed() {
    let rows = [
        row("a", first(18), &[], vec![], &[]),
        row("b", but(&[4], &[]), &[("m-04", [true, true])], vec![], &[]),
        row(
            "c",
            but(&[4], &[]),
            &[("m-04", [true, false])],
            vec![lost("m-04", 2)],
            &[],
        ),
        row(
            "d",
            but(&[4], &[]),
            &[("m-04", [false, true])],
            vec![lost("m-04", 2)],
            &[],
        ),
        row(
            "e",
            but(&[4], &[]),
            &[("m-04", [false, false])],
            vec![lost("m-04", 3)],
            &[],
        ),
        row("f", but(&[], &[19]), &[], vec![], &["gained m-19"]),
        row(
            "g",
            but(&[4], &[19, 20]),
            &[("m-04", [false, true])],
            vec![lost("m-04", 2)],
            &["gained m-19", "gained m-20"],
        ),
        row(
            "h",
            but(&[4, 5], &[]),
            &[("m-04", [true, true]), ("m-05", [true, true])],
            vec![],
            &[],
        ),
        row("i", but(&[], &[20]), &[], vec![], &["gained m-20"]),
    ];
    let base = counts(20, &first(18)).base();
    for Row {
        name,
        found,
        looks,
        reasons,
        news,
    } in rows
    {
        let mut own = counts(20, &found);
        let asked: Vec<&str> = looks.iter().map(|(id, _)| *id).collect();
        assert_eq!(own.lost(Some(&base)), asked, "{name}");
        for id in &asked {
            let still = own.reasons(Some(&base));
            assert!(
                still.contains(&lost(id, 1)),
                "{name}: it passes before the looks: {still:?}"
            );
        }
        let more = looks.iter();
        own.looks = more
            .map(|(id, found)| ((*id).to_owned(), found.to_vec()))
            .collect();
        assert_eq!(own.reasons(Some(&base)), reasons, "{name}");
        assert_eq!(own.news(Some(&base)), news, "{name}");
    }
    let base = counts(20, &first(16)).base();
    let same = counts(20, &first(16));
    assert_eq!(same.reasons(Some(&base)), NONE, "j");
    assert!(same.lost(Some(&base)).is_empty(), "j");
}

/// A run that misses `m-04` in the main look, and what its further looks find.
fn without_the_fourth(looks: [bool; 2]) -> Counts {
    let mut own = counts(20, &but(&[4], &[]));
    own.looks.insert(id(4), looks.to_vec());
    own
}

#[test]
fn t16_a_chain_of_runs() {
    let first_run = counts(20, &first(18));
    assert_eq!(first_run.reasons(None), NONE);
    let base = first_run.base();

    let second = without_the_fourth([true, true]);
    assert_eq!(second.reasons(Some(&base)), NONE);
    assert_eq!(second.found(), 18, "found by most of its looks");
    let base = second.base();
    assert!(base.items["m-04"].1, "2 of 3 is written as found");

    let third = without_the_fourth([false, true]);
    assert_eq!(third.reasons(Some(&base)), [lost("m-04", 2)]);
    assert_eq!(third.found(), 17);
    let fourth = without_the_fourth([false, false]);
    assert_eq!(fourth.reasons(Some(&base)), [lost("m-04", 3)]);

    let gained = counts(20, &first(19));
    assert_eq!(gained.reasons(Some(&base)), NONE);
    let base = gained.base();
    let again = counts(20, &first(18));
    assert_eq!(
        again.lost(Some(&base)),
        ["m-19"],
        "a gain is part of the next base"
    );
}

#[test]
fn t16_the_set_grows() {
    let base = counts(20, &first(18)).base();
    let grown = counts(22, &first(18));
    assert_eq!(grown.lost(Some(&base)), NONE);
    assert_eq!(grown.reasons(Some(&base)), NONE, "18 of 22");
    assert_eq!(grown.news(Some(&base)), ["new m-21", "new m-22"]);

    let base = counts(20, &first(17)).base();
    let grown = counts(22, &first(17));
    assert_eq!(
        grown.reasons(Some(&base)),
        ["found 17 of 22, at least 18 are needed"]
    );

    let base = counts(20, &first(18)).base();
    let mut changed = counts(20, &but(&[4], &[]));
    changed.must[3].1 = "another mark".to_owned();
    assert!(
        changed.lost(Some(&base)).is_empty(),
        "a changed entry is new"
    );
    assert_eq!(changed.news(Some(&base)), ["new m-04"]);
    assert_eq!(changed.reasons(Some(&base)), NONE);

    let mut fewer = counts(20, &first(18));
    fewer.must.remove(6);
    assert_eq!(fewer.news(Some(&base)), ["gone m-07"]);
}

/// Everything about an entry that a comparison rests on is in its mark, and nothing else.
#[test]
fn t16_what_makes_an_entry_a_new_one() {
    let entry = Entry {
        id: id(1),
        kinds: vec![Kind::Preference],
        messages: vec!["c01.u2".to_owned()],
        scope: "fern".to_owned(),
        means: "Amounts have two decimals.".to_owned(),
        after: Some(After::Live),
        ..Entry::default()
    };
    let with = |change: fn(&mut Entry)| {
        let mut own = entry.clone();
        change(&mut own);
        mark(&own)
    };
    let place = |means: &str, after: After| {
        let means = means.to_owned();
        let pointer = Some(Pointed { means, after });
        mark(&Entry {
            pointer,
            ..entry.clone()
        })
    };
    let marks = [
        mark(&entry),
        place("There.", After::Waiting),
        place("There.", After::Live),
        place("Not there.", After::Waiting),
        with(|own| own.also.push("Amounts have two places.".to_owned())),
        with(|own| own.also = ["One.", "Two."].map(str::to_owned).into()),
        with(|own| own.habit = Some(After::Benched)),
        with(|own| own.kinds.push(Kind::Convention)),
        with(|own| own.messages.push("c01.u5".to_owned())),
        with(|own| own.scope = "user".to_owned()),
        with(|own| own.means = "Amounts have no decimals.".to_owned()),
        with(|own| own.after = Some(After::Benched)),
    ];
    let different: BTreeSet<&String> = marks.iter().collect();
    assert_eq!(different.len(), marks.len(), "{marks:?}");
    assert_eq!(with(|own| own.why = Some("So.".to_owned())), marks[0]);
}

/// How often the comparison counts an item as lost that each look finds with the chance `p`.
fn chance_to_lose(p: f64) -> f64 {
    let base = counts(20, &first(20)).base();
    let chance = |found: bool| if found { p } else { 1.0 - p };
    let mut all = 0.0;
    for main in [true, false] {
        for looks in [[true, true], [true, false], [false, true], [false, false]] {
            let mut own = counts(20, &if main { first(20) } else { first(19) });
            if !own.lost(Some(&base)).is_empty() {
                own.looks.insert(id(20), looks.to_vec());
            }
            if !own.reasons(Some(&base)).is_empty() {
                all += chance(main) * chance(looks[0]) * chance(looks[1]);
            }
        }
    }
    all
}

/// How often a first run over 20 items passes.
fn chance_to_pass(p: f64) -> f64 {
    let (mut all, mut ways) = (0.0, 1.0);
    for found in 0..=20_u8 {
        let missed = 20 - found;
        if counts(20, &first(usize::from(found))).reasons(None) == NONE {
            all += ways * p.powi(i32::from(found)) * (1.0 - p).powi(i32::from(missed));
        }
        ways *= f64::from(missed) / f64::from(found + 1);
    }
    all
}

/// The table of T-D11-17, worked out from the rule itself, so that another rule gives other numbers.
#[test]
fn t17_what_the_numbers_mean() {
    let table = [
        (0.99, "1.000 0.003 0.004"),
        (0.95, "0.997 0.075 0.093"),
        (0.90, "0.957 0.264 0.319"),
        (0.80, "0.630 0.697 0.776"),
    ];
    for (p, wanted) in table {
        let kept = 1.0 - chance_to_lose(p);
        let passes = chance_to_pass(p);
        let (some, all) = (1.0 - kept.powi(16), 1.0 - kept.powi(20));
        let own = format!("{passes:.3} {some:.3} {all:.3}");
        assert_eq!(own, wanted, "each look finds an item with the chance {p}");
    }
}
