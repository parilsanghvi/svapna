//! The character rule: T-O7-58.

use serde_json::{Value, json};
use svapna_agent::tools::propose::{check, is_refused_char};

use crate::t_proposal::args;

const TABLE: &str = include_str!("../fixtures/o7/refused-chars.txt");

fn table() -> Vec<(u32, u32)> {
    let hex = |t: &str| u32::from_str_radix(t, 16).expect("hex");
    TABLE
        .lines()
        .skip(1)
        .map(|l| {
            let (a, b) = l.split_once("..").expect("a range");
            (hex(a), hex(b))
        })
        .collect()
}

fn scalars() -> impl Iterator<Item = char> {
    (0..=0x10_FFFF).filter_map(char::from_u32)
}

/// T-O7-58 (T4): over every scalar value, exactly the pinned table is refused.
#[test]
fn t58_the_pinned_table() {
    let version = TABLE.lines().next().expect("a version");
    assert_eq!(version, "Unicode 16.0");
    let source = include_str!("../../src/tools/propose.rs");
    assert!(source.contains(version), "the code names the same version");
    let ranges = table();
    let mut at = 0;
    for c in scalars() {
        let code = u32::from(c);
        while at < ranges.len() && ranges[at].1 < code {
            at += 1;
        }
        let listed = ranges.get(at).is_some_and(|(a, _)| *a <= code);
        assert_eq!(is_refused_char(c), listed, "U+{code:04X}");
    }
    for c in [
        ' ',
        '\u{A1}',
        '\u{378}',
        '\u{2027}',
        '\u{2030}',
        '\u{FDCF}',
        '\u{FDF0}',
        '\u{FE10}',
        '\u{F900}',
        '\u{E01F0}',
        '\u{EFFFD}',
        '\u{1F600}',
        '\u{FFFD}',
    ] {
        assert!(!is_refused_char(c), "U+{:04X}", u32::from(c));
    }
}

/// A proposal holding `text` in one place, with that place's path.
fn places(text: &str) -> Vec<(Value, &'static str)> {
    vec![
        (
            json!({ "test": [{ "name": text, "command": "x" }] }),
            "/test/0/name",
        ),
        (
            json!({ "constraint": [{ "name": "a", "command": text }] }),
            "/constraint/0/command",
        ),
        (json!({ "install": text }), "/install"),
        (json!({ "testFiles": [text] }), "/testFiles/0"),
        (json!({ "checkConfig": [text] }), "/checkConfig/0"),
        (json!({ "criticalPaths": [text] }), "/criticalPaths/0"),
        (json!({ "copyIgnored": [text] }), "/copyIgnored/0"),
    ]
}

/// T-O7-58, the property: wherever a refused character stands, its value's path is named; others pass.
#[test]
fn t58_every_place() {
    let (refused, accepted): (Vec<char>, Vec<char>) = scalars().partition(|c| is_refused_char(*c));
    let letters: Vec<char> = accepted
        .iter()
        .copied()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let edges = table()
        .into_iter()
        .flat_map(|(a, b)| [a, b])
        .filter_map(char::from_u32);
    let mut seed = 0x0058_u64;
    let mut pick = |from: &[char]| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from[usize::try_from(seed >> 33).expect("small") % from.len()]
    };
    let random: Vec<char> = (0..2_000).map(|_| pick(&refused)).collect();
    for (i, c) in edges.chain(random).enumerate() {
        let text = [format!("{c}ab"), format!("a{c}b"), format!("ab{c}")][i % 3].clone();
        for (value, at) in places(&text) {
            let problems = check(&args(&value)).expect_err("refused");
            let want = format!("at {at}: holds U+{:04X}", u32::from(c));
            assert!(problems[0].starts_with(&want), "{want}: {problems:?}");
        }
    }
    for i in 0..2_000 {
        let (any, letter) = (pick(&accepted), pick(&letters));
        for (value, at) in places(&format!("a{any}b")).into_iter().take(3) {
            let code = u32::from(any);
            assert!(check(&args(&value)).is_ok(), "U+{code:04X} at {at}");
        }
        let text = [format!("{letter}a"), format!("a{letter}")][i % 2].clone();
        for (value, at) in places(&text) {
            let code = u32::from(letter);
            assert!(check(&args(&value)).is_ok(), "U+{code:04X} at {at}");
        }
    }
}
