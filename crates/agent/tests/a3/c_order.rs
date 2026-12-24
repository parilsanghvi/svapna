//! The order of a diff's lines, removed before added, and of a cut one (T-A3-90, 91).

use svapna_agent::auto::scripts::{VIEW_BYTES, VIEW_LINES, cut_diff, diff_entries};
use svapna_protocol::DiffEntry;

fn text(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn letters(row: &str) -> String {
    text(
        &row.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>(),
    )
}

/// `=a -b +c ~3`: a line kept, one removed, one added, three left out.
fn short(entries: &[DiffEntry]) -> String {
    let words = entries.iter().map(|entry| match entry {
        DiffEntry::Same { text } => format!("={text}"),
        DiffEntry::Del { text } => format!("-{text}"),
        DiffEntry::Add { text } => format!("+{text}"),
        DiffEntry::Skip { count } => format!("~{count}"),
    });
    words.collect::<Vec<_>>().join(" ")
}

const fn is_add(entry: &DiffEntry) -> bool {
    matches!(entry, DiffEntry::Add { .. })
}

const fn is_del(entry: &DiffEntry) -> bool {
    matches!(entry, DiffEntry::Del { .. })
}

fn runs(entries: &[DiffEntry]) -> Vec<&[DiffEntry]> {
    let runs = entries.split(|entry| !is_add(entry) && !is_del(entry));
    runs.filter(|run| !run.is_empty()).collect()
}

fn assert_removed_first(what: &str, entries: &[DiffEntry]) {
    for run in runs(entries) {
        assert!(run.is_sorted_by_key(is_add), "{what}: {}", short(run));
    }
}

fn assert_added_first(what: &str, entries: &[DiffEntry]) {
    for run in runs(entries) {
        assert!(run.is_sorted_by_key(is_del), "{what}: {}", short(run));
    }
}

const fn len(entry: &DiffEntry) -> usize {
    match entry {
        DiffEntry::Same { text } | DiffEntry::Add { text } | DiffEntry::Del { text } => text.len(),
        DiffEntry::Skip { .. } => 0,
    }
}

/// What a cut diff must show, worked out from the whole one.
fn first_of(whole: &[DiffEntry]) -> Vec<DiffEntry> {
    let mut moved: Vec<DiffEntry> = Vec::new();
    for part in whole.split_inclusive(|entry| !is_add(entry) && !is_del(entry)) {
        moved.extend(part.iter().filter(|e| is_add(e)).cloned());
        moved.extend(part.iter().filter(|e| is_del(e)).cloned());
        moved.extend(part.iter().filter(|e| !is_add(e) && !is_del(e)).cloned());
    }
    moved
}

/// Cuts this change, and checks the cut against the whole diff.
fn cut(what: &str, old: &str, new: &str) -> (Vec<DiffEntry>, bool) {
    let whole = diff_entries(old, new);
    assert_removed_first(what, &whole);
    let bytes: usize = whole.iter().map(len).sum();
    let (kept, truncated) = cut_diff(whole.clone());
    let too_much = whole.len() > VIEW_LINES || bytes > VIEW_BYTES;
    assert_eq!(truncated, too_much, "{what}");
    if !truncated {
        assert_eq!(kept, whole, "{what}");
        return (kept, truncated);
    }
    assert_added_first(what, &kept);
    assert!(kept.len() <= VIEW_LINES, "{what}");
    assert!(kept.iter().map(len).sum::<usize>() <= VIEW_BYTES, "{what}");
    let want = first_of(&whole);
    let last = kept.len() - 1;
    assert_eq!(kept[..last], want[..last], "{what}");
    let (cut, whole) = (short(&kept[last..]), short(&want[last..=last]));
    assert!(whole.starts_with(&cut), "{what}: the last one shown");
    (kept, truncated)
}

fn lines(word: &str, count: usize) -> Vec<String> {
    (0..count).map(|n| format!("{word}{n}")).collect()
}

fn count(entries: &[DiffEntry], of: fn(&DiffEntry) -> bool) -> usize {
    entries.iter().filter(|entry| of(entry)).count()
}

/// T-A3-90 [U]: in each run of changed lines the removed ones stand first (S6).
#[test]
fn t90_removed_lines_first() {
    for (old, new, want) in [
        ("a b c", "a X c", "=a -b +X =c"),
        ("a b c d e", "a X Y Z e", "=a -b -c -d +X +Y +Z =e"),
        ("a b c", "X Y Z", "-a -b -c +X +Y +Z"),
        ("a b c d e", "a X c Y e", "=a -b +X =c -d +Y =e"),
        ("a b c d e f", "a X c d e", "=a -b +X =c =d =e -f"),
        ("a b", "a X Y b", "=a +X +Y =b"),
        ("a X Y b", "a b", "=a -X -Y =b"),
        ("a b", "a b X", "=a =b +X"),
        ("", "a b", "+a +b"),
        ("a b", "", "-a -b"),
    ] {
        let (got, truncated) = cut(old, &letters(old), &letters(new));
        assert_eq!((short(&got).as_str(), truncated), (want, false), "{old}");
    }
    let crlf = diff_entries("a\nb\nc\n", "a\r\nX\r\nc\r\n");
    assert_eq!(short(&crlf), "=a -b +X =c");

    let old = lines("l", 60);
    let mut new = old.clone();
    new[5] = "changed".to_owned();
    new.insert(30, "added".to_owned());
    new.remove(51);
    let got = short(&diff_entries(&text(&old), &text(&new)));
    assert_eq!(
        got,
        "~2 =l2 =l3 =l4 -l5 +changed =l6 =l7 =l8 ~18 =l27 =l28 =l29 +added =l30 =l31 =l32 ~14 =l47 =l48 =l49 -l50 =l51 =l52 =l53 ~6"
    );

    let partly = diff_entries(&letters("p q r s"), &letters("q P r S"));
    assert_removed_first("partly", &partly);
    for kept in ["=q", "=r"] {
        let times = short(&partly).split(' ').filter(|w| *w == kept).count();
        assert_eq!(times, 1, "{}", short(&partly));
    }
}

/// The same numbers on every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % most as u64).expect("below most")
    }
}

/// The lines of one side, with those a `skip` left out taken from `whole`.
fn side(entries: &[DiffEntry], whole: &[String], not: fn(&DiffEntry) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in entries.iter().filter(|entry| !not(entry)) {
        match entry {
            DiffEntry::Skip { count } => {
                let end = out.len() + *count as usize;
                out.extend_from_slice(&whole[out.len()..end]);
            }
            DiffEntry::Same { text } | DiffEntry::Add { text } | DiffEntry::Del { text } => {
                out.push(text.clone());
            }
        }
    }
    out
}

/// T-A3-90 [P]: the order holds for any change, and the entries still give both texts (S6).
#[test]
fn t90_any_change() {
    let mut random = Rng(90);
    for row in 0..1_000 {
        let mut any = || -> Vec<String> {
            let count = random.below(61);
            (0..count)
                .map(|_| ["a", "b", "c", "d", "e"][random.below(5)].to_owned())
                .collect()
        };
        let (old, new) = (any(), any());
        let got = diff_entries(&text(&old), &text(&new));
        assert_removed_first(&format!("seed 90, row {row}"), &got);
        assert_eq!(side(&got, &old, is_add), old, "seed 90, row {row}");
        assert_eq!(side(&got, &new, is_del), new, "seed 90, row {row}");
    }
}

/// T-A3-91 [U]: a cut diff shows the added lines of each run first (S6).
#[test]
fn t91_a_cut_diff() {
    let of = |old: usize, new: usize| (text(&lines("o", old)), text(&lines("n", new)));
    let (old, new) = of(200, 200);
    let (kept, truncated) = cut("a", &old, &new);
    assert_eq!((kept.len(), truncated), (400, false));
    assert!(kept[..200].iter().all(is_del));

    let (old, new) = of(200, 201);
    let (kept, truncated) = cut("b", &old, &new);
    assert_eq!((kept.len(), truncated), (400, true));
    assert_eq!((count(&kept, is_add), count(&kept, is_del)), (201, 199));
    assert!(kept[..201].iter().all(is_add));
    assert_eq!(short(&kept[399..]), "-o198");

    let (old, new) = of(300, 500);
    let (kept, _) = cut("c", &old, &new);
    let want = lines("+n", 400).join(" ");
    assert_eq!(short(&kept), want);

    let mut old = lines("same", 34);
    let mut new = old.clone();
    old[2] = "small".to_owned();
    new[2] = "SMALL".to_owned();
    old.extend(lines("o", 300));
    new.extend(lines("n", 300));
    let (kept, truncated) = cut("d", &text(&old), &text(&new));
    assert!(truncated);
    let start = "=same0 =same1 +SMALL -small =same3 =same4 =same5 ~25 =same31 =same32 =same33 +n0";
    assert_eq!(short(&kept[..12]), start);

    let (old, new) = ("o".repeat(40 * 1024), "n".repeat(40 * 1024));
    let (kept, truncated) = cut("e", &old, &new);
    assert!(truncated);
    assert_eq!(
        kept,
        [DiffEntry::Add {
            text: "n".repeat(VIEW_BYTES)
        }]
    );

    let half = VIEW_BYTES / 2;
    let (kept, truncated) = cut("f", &"o".repeat(half), &"n".repeat(half));
    assert!(!truncated && is_del(&kept[0]) && is_add(&kept[1]));
    let (kept, truncated) = cut("f, one more", &"o".repeat(half), &"n".repeat(half + 1));
    assert!(truncated && is_add(&kept[0]) && is_del(&kept[1]));

    for (what, old, new, word) in [("g, removed", 401, 0, "-o"), ("g, added", 0, 401, "+n")] {
        let (old, new) = of(old, new);
        let (kept, truncated) = cut(what, &old, &new);
        assert!(truncated);
        assert_eq!(short(&kept), lines(word, 400).join(" "));
    }

    let same = lines("same", 10);
    for (added, truncated) in [(200, false), (201, true)] {
        let mut old = same.clone();
        let mut new = same.clone();
        old.extend(lines("o", 196));
        new.extend(lines("n", added));
        let whole = diff_entries(&text(&old), &text(&new));
        assert_eq!(whole.len(), 200 + added, "h");
        let (kept, was) = cut("h", &text(&old), &text(&new));
        assert_eq!(was, truncated, "h");
        assert_eq!(short(&kept[..1]), "~7");
        assert_eq!(is_add(&kept[4]), truncated, "h");
    }
}

/// T-A3-91 [P]: whether it is cut decides the order, for any change around the limit (S6).
#[test]
fn t91_any_change_near_the_cut() {
    let mut random = Rng(91);
    let (mut whole, mut short_of) = (0, 0);
    while whole < 100 || short_of < 100 {
        let mut old = Vec::new();
        let mut new = Vec::new();
        for n in 0..100 + random.below(80) {
            for _ in 0..random.below(4) {
                old.push(format!("o{n}"));
            }
            for _ in 0..random.below(4) {
                new.push(format!("n{n}"));
            }
            old.push(format!("same{n}"));
            new.push(format!("same{n}"));
        }
        let entries = diff_entries(&text(&old), &text(&new)).len();
        if !(300..=500).contains(&entries) {
            continue;
        }
        let (_, truncated) = cut("seed 91", &text(&old), &text(&new));
        if truncated {
            short_of += 1;
        } else {
            whole += 1;
        }
    }
}
