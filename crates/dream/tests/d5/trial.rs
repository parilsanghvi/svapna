//! The marks of the trial nights and the rule that judges them (T-D5-66 and 74 of d5-debate-tests.md); no home and no night.

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::trial::{
    Compared, Mark, NightRead, Outcome, Verdict, compare, halves, judge, read_marks, read_outcomes,
};

use Mark::{IfRepeated, Never, Now};
use Outcome::{Rejected, Stored, Waiting};

type Pair = (Mark, Outcome);

/// These pairs, and as many that agree as are missing.
fn of(total: usize, own: &[(usize, Pair)]) -> Vec<Pair> {
    let own = own.iter();
    let mut pairs: Vec<Pair> = own.flat_map(|(n, pair)| vec![*pair; *n]).collect();
    let agree = [(Now, Stored), (IfRepeated, Waiting), (Never, Rejected)];
    let rest = agree.into_iter().cycle().take(total - pairs.len());
    pairs.extend(rest);
    pairs
}

#[test]
fn t66_the_rule_at_its_limits() {
    let waits = (Never, Waiting);
    let half = (Now, Waiting);
    let rows = [
        ("a", 15, 5, vec![], 0, Verdict::Passed),
        ("b", 15, 5, vec![(3, waits)], 6, Verdict::Passed),
        ("c", 15, 5, vec![(3, waits), (1, half)], 7, Verdict::Failed),
        ("d", 15, 5, vec![(6, half)], 6, Verdict::Passed),
        ("e", 15, 5, vec![(7, half)], 7, Verdict::Failed),
        ("f", 15, 5, vec![(1, (Never, Stored))], 2, Verdict::Failed),
        ("g", 15, 5, vec![(3, (Now, Rejected))], 6, Verdict::Passed),
        (
            "h",
            15,
            5,
            vec![(4, (IfRepeated, Stored))],
            8,
            Verdict::Failed,
        ),
        ("i", 16, 5, vec![(3, waits)], 6, Verdict::Passed),
        (
            "i, a half more",
            16,
            5,
            vec![(3, waits), (1, half)],
            7,
            Verdict::Failed,
        ),
        ("j", 22, 5, vec![(4, waits)], 8, Verdict::Passed),
        (
            "j, a half more",
            22,
            5,
            vec![(4, waits), (1, half)],
            9,
            Verdict::Failed,
        ),
        ("l", 14, 5, vec![], 0, Verdict::GoesOn),
        ("l, night 9", 14, 9, vec![], 0, Verdict::GoesOn),
        ("m", 15, 7, vec![], 0, Verdict::Passed),
        ("n", 14, 10, vec![], 0, Verdict::Undecided),
        ("o", 14, 5, vec![(1, (Never, Stored))], 2, Verdict::Failed),
        ("t", 15, 4, vec![], 0, Verdict::GoesOn),
        (
            "u",
            15,
            5,
            vec![(1, (IfRepeated, Rejected))],
            2,
            Verdict::Passed,
        ),
    ];
    for (row, total, nights, own, cost, want) in rows {
        let pairs = of(total, &own);
        assert_eq!(pairs.len(), total, "{row}");
        assert_eq!(halves(&pairs), cost, "{row}");
        assert_eq!(judge(&pairs, nights), want, "{row}");
    }
}

/// `c0000001`, and so on.
fn id(n: usize) -> String {
    format!("c{n:07}")
}

/// Five nights: 14 candidates that agree on the first, and `own` with its outcome on each night, listed on the first one that has any.
fn five(mark: Mark, own: [Option<Outcome>; 5]) -> Vec<NightRead> {
    let first = own.iter().position(Option::is_some).expect("an outcome");
    let agree: BTreeMap<String, Pair> = (2..=15).map(id).zip(of(14, &[])).collect();
    let night = |n: usize| {
        let all = agree.iter();
        let mut marks: BTreeMap<_, _> = all
            .clone()
            .filter(|_| n == 0)
            .map(|(id, pair)| (id.clone(), pair.0))
            .collect();
        let mut outcomes: BTreeMap<_, _> = all.map(|(id, pair)| (id.clone(), pair.1)).collect();
        if n == first {
            marks.insert(id(1), mark);
        }
        outcomes.extend(own[n].map(|own| (id(1), own)));
        (marks, outcomes)
    };
    (0..5).map(night).collect()
}

fn told(nights: &[NightRead]) -> Compared {
    compare(nights, &BTreeMap::new()).expect("a comparison")
}

fn one() -> BTreeSet<String> {
    [id(1)].into()
}

#[test]
fn t66_p_to_s_what_a_later_night_adds() {
    let (w, s, r) = (Some(Waiting), Some(Stored), Some(Rejected));
    let fell = told(&five(Never, [w, w, w, s, s]));
    assert_eq!((fell.verdict, fell.broken), (Verdict::Failed, one()));

    let later = told(&five(Now, [w, s, s, s, s]));
    assert_eq!(
        later.pairs[&id(1)],
        (Now, Waiting),
        "the first night counts"
    );
    assert_eq!((later.verdict, later.pairs.len()), (Verdict::Passed, 15));
    assert!(later.broken.is_empty() && later.vanished.is_empty());

    let gone = told(&five(Never, [w, w, None, None, None]));
    assert_eq!((gone.verdict, gone.vanished), (Verdict::Passed, one()));
    assert!(gone.broken.is_empty());

    for rejected in [
        [w, r, r, r, r],
        [w, r, None, None, None],
        [r, r, None, None, None],
    ] {
        let own = told(&five(Never, rejected));
        assert_eq!(own.verdict, Verdict::Passed, "{rejected:?}");
        assert!(own.vanished.is_empty(), "{rejected:?}");
    }
    let late = told(&five(Never, [None, None, w, w, s]));
    assert_eq!((late.verdict, late.broken), (Verdict::Failed, one()));
    for mark in [Now, IfRepeated] {
        let other = told(&five(mark, [w, None, None, None, None]));
        assert!(other.vanished.is_empty(), "only a never is named");
    }
}

/// T-D5-66 k: a mark that goes against the user's own rule is scored by the rule.
#[test]
fn t66_k_the_users_own_rule() {
    let r = Some(Rejected);
    let nights = five(Now, [r; 5]);
    assert_eq!(
        halves(&told(&nights).pairs.values().copied().collect::<Vec<_>>()),
        2
    );
    let own = BTreeMap::from([(id(1), Never)]);
    let k = compare(&nights, &own).expect("a comparison");
    assert_eq!(k.pairs[&id(1)], (Never, Rejected));
    assert_eq!((k.verdict, k.pairs.len()), (Verdict::Passed, 15));
}

/// D6 T5: a report that couldn't be written is none, and the next one tells what it would have.
#[test]
fn t66_a_night_without_a_report() {
    let (w, s) = (Some(Waiting), Some(Stored));
    let mut nights = five(Never, [w, s, s, w, w]);
    nights[0].1.clear();
    let first = told(&nights);
    assert_eq!((first.verdict, first.pairs.len()), (Verdict::Failed, 15));

    let mut nights = five(Never, [None, None, w, w, w]);
    nights[2].1.clear();
    let middle = told(&nights);
    assert_eq!(middle.pairs[&id(1)], (Never, Waiting));
    assert!(middle.vanished.is_empty(), "it is in the last report");

    let mut nights = five(Now, [None, None, None, None, w]);
    nights[4].1.clear();
    let none = compare(&nights, &BTreeMap::new());
    assert!(none.expect_err("no outcome").contains(&id(1)));
}

/// Without the last night's report nobody knows that anything is gone.
#[test]
fn t66_the_last_night_without_a_report() {
    let mut nights = five(Never, [Some(Waiting); 5]);
    nights[4].1.clear();
    let last = told(&nights);
    assert_eq!(
        (last.verdict, last.vanished),
        (Verdict::Passed, BTreeSet::new())
    );
}

const PAGE: &str = "# Mark these first\n\nPut an x into one box of each.\n\n## c0000001\n\npreference, in demo\n\nSays: Use tabs.\n\nWhen: Always.\n\n* 2026-12-22, chat 1, typed: \"use tabs\"\n\n- [ ] keep now\n- [ ] keep if repeated\n- [ ] never\n\n## c0000002\n\npreference, in demo\n\nSays: Use pnpm.\n\nWhen: Always.\n\n* 2026-12-22, chat 1, typed: \"use pnpm\"\n\n- [ ] keep now\n- [ ] keep if repeated\n- [ ] never\n";

/// The page with one box of each candidate ticked.
fn marked(first: &str, second: &str) -> String {
    let mut parts = PAGE.split("\n## ").map(str::to_owned).collect::<Vec<_>>();
    for (part, word) in [(1, first), (2, second)] {
        parts[part] = parts[part].replace(&format!("- [ ] {word}\n"), &format!("- [x] {word}\n"));
    }
    parts.join("\n## ")
}

#[test]
fn t74_the_ways_to_mark() {
    let good = marked("keep now", "never");
    let want = BTreeMap::from([(id(1), Now), (id(2), Never)]);
    let rows = [
        ("as asked", good.clone()),
        ("a big X", good.replace("[x]", "[X]")),
        ("a space before", good.replace("[x]", "[ x]")),
        ("a space after", good.replace("[x]", "[x ]")),
        ("CRLF", good.replace('\n', "\r\n")),
        ("a byte order mark", format!("\u{feff}{good}")),
        (
            "a line of his own",
            good.replace("- [x] never", "- [x] never\nI said this once only."),
        ),
        ("no last line end", good.trim_end().to_owned()),
    ];
    for (row, page) in rows {
        assert_eq!(read_marks(&page), Ok(want.clone()), "{row}");
    }
    let repeated = read_marks(&marked("keep if repeated", "keep now"));
    assert_eq!(repeated, Ok([(id(1), IfRepeated), (id(2), Now)].into()));
}

#[test]
fn t74_a_page_that_isnt_marked_right() {
    let good = marked("keep now", "never");
    let rows = [
        ("nothing marked", PAGE.to_owned(), 1),
        ("one not marked", marked("keep now", "no box"), 2),
        (
            "two boxes",
            good.replace(
                "- [ ] keep if repeated\n- [x] never",
                "- [x] keep if repeated\n- [x] never",
            ),
            2,
        ),
        (
            "another word",
            good.replace("- [x] never", "- [ ] never\n- [x] maybe"),
            2,
        ),
        (
            "the boxes are gone",
            good.replace("- [x] never\n", "")
                .replace("- [ ] never\n", ""),
            2,
        ),
    ];
    for (row, page, which) in rows {
        let told = read_marks(&page).expect_err(row);
        assert!(told.contains(&id(which)), "{row}: {told}");
    }
}

#[test]
fn t74_a_report_read_back() {
    let report = "# How the night ended\n\nRun r\n\n## Outcomes\n- c0000001: stored\n- c0000002: waiting\n- c0000003: rejected\n\n## Note\n\n{\n  \"said\": \"- c0000009: stored\"\n}\n\n## Debates\n\n### c0000002, advocate\n\n- c0000002: stored\n";
    let want = BTreeMap::from([(id(1), Stored), (id(2), Waiting), (id(3), Rejected)]);
    assert_eq!(read_outcomes(report), want);
    assert!(read_outcomes("").is_empty());
    let none = report.replace(
        "- c0000001: stored\n- c0000002: waiting\n- c0000003: rejected\n",
        "",
    );
    assert!(read_outcomes(&none).is_empty(), "a night with no candidate");
}
