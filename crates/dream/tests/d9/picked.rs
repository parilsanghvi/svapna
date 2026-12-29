//! `/remember` picked from the app's list: the one form in which pasted letters pass (T-D9-50).

use svapna_dream::Refusal;
use svapna_protocol::UserMessageSpan;

use crate::lab::*;
use crate::nodes::PA;
use crate::x::*;

const WORD: &str = "remember ";

/// The spans of a call, `T` before a typed one and `P` before a pasted one.
fn spans(parts: &[&str]) -> Vec<UserMessageSpan> {
    let of = |part: &&str| match part.split_at(1) {
        ("T", text) => typed(text),
        (_, text) => pasted(text),
    };
    parts.iter().map(of).collect()
}

#[test]
fn t50_the_rows() {
    let l = L::new("t50");
    for text in ["TUse tabs.", "T   Use tabs.   "] {
        let added = l.say(CH1, &spans(&["T/", "Premember ", text]));
        assert_eq!(added.expect(text).text, "Use tabs.", "{text:?}");
    }
    for one in &l.records().said {
        assert_eq!(one.spans[..2], [typed("/"), pasted(WORD)], "as sent");
    }
    let file = l.home.text("pending/PA.json");
    assert!(file.contains("\"span\":2"), "{file}");
    l.told();
    let before = (l.said(), l.files());
    let rows: [(&str, &[&str]); 16] = [
        ("c", &["P/", "Premember ", "TUse tabs."]),
        ("c2", &["P/", "Tremember Use tabs."]),
        ("d", &["T/", "Premember ", "PUse tabs."]),
        ("d2", &["T/", "Premember ", "TUse ", "Ptabs."]),
        ("d3", &["T/", "Premember ", "TUse tabs.", "P "]),
        ("e", &["T/", "Premember Use ", "Ttabs."]),
        ("e2", &["T/", "Premember U", "Tse tabs."]),
        ("e3", &["T/", "Premember  ", "TUse tabs."]),
        ("f", &["T/", "PRemember ", "TUse tabs."]),
        ("f2", &["T/", "Premembers ", "TUse tabs."]),
        ("f3", &["T/", "Premember\u{a0}", "TUse tabs."]),
        ("f4", &["T/", "Premember\n", "TUse tabs."]),
        ("f5", &["T/", "Premember", "T Use tabs."]),
        ("g", &["T/rem", "Pember ", "TUse tabs."]),
        ("g2", &["T/", "Prem", "Tember Use tabs."]),
        ("i", &["T/", "Premember ", "T> Use tabs."]),
    ];
    for (row, parts) in rows {
        let got = refusal(row, l.say(CH1, &spans(parts)));
        assert_eq!(got, Refusal::Pasted, "{row}");
    }
    let nothing: [&[&str]; 2] = [&["T/", "Premember "], &["T/", "Premember ", "T   "]];
    for parts in nothing {
        let got = refusal("h", l.say(CH1, &spans(parts)));
        assert_eq!(got, Refusal::Empty, "h");
    }
    assert_eq!((l.said(), l.files()), before);
    assert_eq!(l.told(), Vec::<String>::new());
    l.check("t50");
}

#[test]
fn t50_a_start_finds_it_again() {
    let mut l = L::new("t50b");
    l.say(CH1, &spans(&["T/", "Premember ", "TUse tabs."]))
        .expect("added");
    let items = l.items();
    l.restart();
    assert_eq!(l.items(), items);
    l.stop();
    std::fs::remove_file(l.pending_file(PA)).expect("the file");
    l.start();
    assert_eq!(l.items(), items, "with the same id");
}

/// The next number below this one, from a fixed row of them (splitmix64).
fn draw(seed: &mut u64, below: usize) -> usize {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    usize::try_from((z ^ (z >> 31)) % below as u64).expect("small")
}

/// An edge of a pasted part: often one of the two that the app's own form has.
fn edge(seed: &mut u64, len: usize) -> usize {
    match draw(seed, 4) {
        0 => 1,
        1 => 10,
        _ => draw(seed, len + 1),
    }
}

#[test]
fn t50_random_splits() {
    let whole = "/remember Use tabs.";
    let l = L::new("t50p");
    let (mut seed, mut passed) = (50, 0);
    for n in 0..500 {
        let mut own = vec![true; whole.len()];
        for _ in 0..draw(&mut seed, 3) {
            let (a, b) = (edge(&mut seed, whole.len()), edge(&mut seed, whole.len()));
            own[a.min(b)..a.max(b)].fill(false);
        }
        let mut parts: Vec<(bool, String)> = Vec::new();
        for (letter, is_own) in whole.chars().zip(&own) {
            match parts.last_mut() {
                Some((last, text)) if *last == *is_own => text.push(letter),
                _ => parts.push((*is_own, letter.to_string())),
            }
        }
        let made: Vec<_> = parts
            .iter()
            .map(|(is_own, text)| if *is_own { typed(text) } else { pasted(text) })
            .collect();
        let theirs: Vec<usize> = (0..whole.len()).filter(|at| !own[*at]).collect();
        let is_apps = theirs == (1..10).collect::<Vec<_>>();
        let got = l.say(CH1, &made);
        assert_eq!(got.is_ok(), theirs.is_empty() || is_apps, "{n}: {parts:?}");
        passed += usize::from(is_apps);
    }
    assert!(passed > 5, "the app's form came up {passed} times");
}
