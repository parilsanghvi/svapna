//! A failed check's last output for its card (UI-2 GC4): U2-18 to U2-20, and U2-21's rows with nothing to show.

use svapna_protocol::GateOutput;

use crate::env::Redaction;
use crate::output::{Copies, OutputSink};

fn copies(parts: &[&[u8]], list: &[Redaction]) -> Copies {
    let mut sink = OutputSink::new(list);
    for part in parts {
        sink.push(part);
    }
    sink.finish_check()
}

fn end(text: &str) -> Option<GateOutput> {
    copies(&[text.as_bytes()], &[]).end
}

fn redacted_end(text: &str, list: &[Redaction]) -> String {
    copies(&[text.as_bytes()], list).end.expect("an end").text
}

fn entry(value: &str, name: &str) -> Redaction {
    Redaction {
        value: value.to_owned(),
        placeholder: format!("[redacted:{name}]"),
    }
}

/// Lines `from` to `to`, joined, with no last line break.
fn lines(from: usize, to: usize) -> String {
    let all: Vec<String> = (from..=to).map(|n| format!("line {n}")).collect();
    all.join("\n")
}

fn last_chars(text: &str, n: usize) -> String {
    let all: Vec<char> = text.chars().collect();
    all[all.len().saturating_sub(n)..].iter().collect()
}

/// GC4 written the slow way over the whole cleaned and redacted text.
fn plainly(clean: &str) -> Option<GateOutput> {
    let kept = clean.trim_end();
    if kept.is_empty() {
        return None;
    }
    let all: Vec<&str> = kept.split('\n').collect();
    let twenty = all[all.len().saturating_sub(20)..].join("\n");
    let text = last_chars(&twenty, 2_000);
    Some(GateOutput {
        cut: (text != kept).then_some(true),
        text,
    })
}

#[track_caller]
fn check(what: &str, output: &str, text: &str, cut: bool) {
    let got = end(output).unwrap_or_else(|| panic!("{what}: nothing"));
    assert_eq!(got.text, text, "{what}");
    assert_eq!(got.cut, cut.then_some(true), "{what}");
}

/// U2-18 (GC4, Q1): the last 20 lines, blank ones at the end dropped first.
#[test]
fn u18_the_twenty_lines() {
    let twenty = lines(1, 20);
    let last = lines(2, 21);
    let many = lines(1, 21);
    for tail in ["", "\n", "\n\n", &"\n".repeat(25), &" \t\n".repeat(25)] {
        check("20 lines", &format!("{twenty}{tail}"), &twenty, false);
        check("21 lines", &format!("{many}{tail}"), &last, true);
    }
    let gap = format!("{}\n\n{}", lines(1, 10), lines(11, 20));
    let want = format!("{}\n\n{}", lines(2, 10), lines(11, 20));
    check("an empty line in the middle", &gap, &want, true);
    for n in [25, 3_000] {
        let text = format!("an error{}", "\n".repeat(n));
        check("an error, then empty lines", &text, "an error", false);
    }
    let long = "x".repeat(1_990);
    let text = format!("{long}{}", "\n".repeat(50));
    check("1,990 characters", &text, &long, false);
}

/// U2-18 (GC4): of those lines the last 2,000 characters, none of them split.
#[test]
fn u18_the_two_thousand() {
    let letters = |n: u32| -> String {
        (0..n)
            .map(|i| char::from_digit(10 + i % 26, 36).expect("a letter"))
            .collect()
    };
    check("2,000", &letters(2_000), &letters(2_000), false);
    for n in [2_001, 5_000] {
        let text = letters(n);
        check("a long line", &text, &last_chars(&text, 2_000), true);
    }
    let rows: Vec<String> = (0..20).map(|n| format!("{n:0150}")).collect();
    let rows = rows.join("\n");
    check("20 of 150", &rows, &last_chars(&rows, 2_000), true);
    let text = format!("{}🙂b", "a".repeat(1_999));
    let want = format!("{}🙂b", "a".repeat(1_998));
    check("an emoji near the end", &text, &want, true);
    let want = "🙂".repeat(2_000);
    check("emoji", &"🙂".repeat(2_100), &want, true);
}

/// U2-18 (GC4): of a megabyte, the true last lines, with no marker of the agent's copy.
#[test]
fn u18_a_megabyte() {
    let rows: Vec<String> = (0..21_000).map(|n| format!("row {n:045}")).collect();
    let text = rows.join("\n") + "\n";
    assert!(text.len() > 1_000_000);
    let got = copies(&[text.as_bytes()], &[]);
    assert!(got.model.contains("characters left out"));
    let got = got.end.expect("an end");
    assert_eq!(got.text, rows[20_980..].join("\n"));
    assert_eq!(got.cut, Some(true));
}

/// U2-18 (GC4): a long line taken back by a carriage return was never shown, so nothing was cut.
#[test]
fn u18_a_long_line_taken_back() {
    let text = format!("hello\n{}\rdone", "x".repeat(120_000));
    let got = copies(&[text.as_bytes()], &[]);
    assert_eq!(got.model, "hello\ndone");
    let got = got.end.expect("an end");
    assert_eq!((got.text.as_str(), got.cut), ("hello\ndone", None));
}

/// U2-18 (GC4): white space at the end is dropped before the cut, however much there is.
#[test]
fn u18_much_white_space_at_the_end() {
    let text = format!("an error{}", "\n".repeat(200_000));
    check("200,000 empty lines", &text, "an error", false);
}

/// U2-19 (GC4, N1): redacted before the cut, so no part of a key is left at its edge.
#[test]
fn u19_redacted_first() {
    let key = "Kq7-Zr2-Lw9-Tb4-Xc6-Vn8-Hm3-Pd5-Gs1-Yf0-";
    assert_eq!(key.len(), 40);
    let list = [entry(key, "K")];
    let split = format!("{}\u{1b}[31m{}", &key[..20], &key[20..]);
    for (what, output) in [
        ("the last line", format!("{}\nsaid {key}\n", lines(1, 30))),
        ("over the cut", format!("{key}{}", "x".repeat(1_980))),
        ("a colour code in it", format!("said {split}\n")),
    ] {
        let got = redacted_end(&output, &list);
        for part in key.as_bytes().windows(6) {
            let part = std::str::from_utf8(part).expect("ASCII");
            assert!(!got.contains(part), "{what}: {part} in {got}");
        }
    }
    let got = redacted_end(&format!("said {key}\n"), &list);
    assert_eq!(got, "said [redacted:K]");
}

/// U2-19 (GC4, O3 F2): cleaned as `finish_task`'s copy is, which a short output shows in full.
#[test]
fn u19_cleaned_as_the_agents_copy() {
    let twenty = lines(1, 20);
    let crlf = twenty.replace('\n', "\r\n");
    let key = "Kq7-Zr2-Lw9-Tb4-Xc6-Vn8";
    let list = [entry(key, "K")];
    let broken = format!("{}\r{}", &key[..11], &key[11..]);
    let rows: [(&str, &[u8], Option<&str>); 6] = [
        ("colours", b"\x1b[31mred\x1b[0m", Some("red")),
        ("a title", b"\x1b]0;title\x07text", Some("text")),
        ("progress", b"10%\r50%\r100%", Some("100%")),
        ("CR LF", crlf.as_bytes(), Some(&twenty)),
        (
            "odd characters",
            b"a\xe2\x80\xaeb\xe2\x80\x8bc\0d\xffe",
            None,
        ),
        ("a key broken by a carriage return", broken.as_bytes(), None),
    ];
    for (what, output, text) in rows {
        let got = copies(&[output], &list);
        let end = got.end.expect(what);
        assert_eq!(end.text, got.model, "{what}");
        assert_eq!(end.cut, None, "{what}");
        if let Some(text) = text {
            assert_eq!(end.text, text, "{what}");
        }
        assert!(!end.text.contains(['\r', '\u{1b}']), "{what}");
        assert!(!end.text.contains(key), "{what}");
    }
}

/// U2-21 (GC4): nothing left is no field.
#[test]
fn u21_nothing_to_show() {
    for output in [
        "",
        "\u{1b}[31m\u{1b}[0m\u{1b}[2K",
        "\n",
        "\r\n\r\n",
        " \t \n\n\t",
        &"\n".repeat(200_000),
    ] {
        assert_eq!(end(output), None, "{:?}", &output[..output.len().min(9)]);
    }
}

/// A small deterministic generator for the property case.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let next = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        usize::try_from(next >> 33).expect("31 bits") % n
    }
}

/// The output as it was written, and as it reads once cleaned and redacted.
fn made(rng: &mut Rng, secrets: &[Redaction]) -> (String, String) {
    let (mut raw, mut clean) = (String::new(), String::new());
    let rows = rng.below(61);
    let width = [6, 40, 160, 400][rng.below(4)];
    for _ in 0..rows {
        let words = rng.below(width);
        if words > 0 && rng.below(15) == 0 {
            raw.push_str("10%\r\u{1b}[32m");
        }
        for _ in 0..words {
            let word = ["a", "é", "🙂", " ", "w-"][rng.below(5)];
            raw.push_str(word);
            clean.push_str(word);
        }
        if rng.below(4) == 0 {
            let s = &secrets[rng.below(secrets.len())];
            let half = s.value.len() / 2;
            raw.push_str(&s.value[..half]);
            if rng.below(2) == 0 {
                raw.push_str("\u{1b}[0m");
            }
            raw.push_str(&s.value[half..]);
            clean.push_str(&s.placeholder);
        }
        raw.push_str(["\n", "\r\n"][rng.below(2)]);
        clean.push('\n');
    }
    for _ in 0..rng.below(41) {
        let blank = ["", " ", "\t", " \t "][rng.below(4)];
        raw.push_str(blank);
        raw.push('\n');
        clean.push_str(blank);
        clean.push('\n');
    }
    (raw, clean)
}

/// U2-20 (GC4): over 2,000 random outputs, however they arrive, the end is the rule written plainly over the whole redacted text.
#[test]
fn u20_against_a_plain_model() {
    let seed = 0x0202_2026_1223_0020;
    let mut rng = Rng(seed);
    let secrets: Vec<Redaction> = (0..3)
        .map(|n| entry(&format!("Zq9x{n}Lw4v-Tr7k"), &format!("S{n}")))
        .collect();
    let (mut absent, mut cut) = (0, 0);
    for case in 0..2_000 {
        let (raw, clean) = made(&mut rng, &secrets);
        let bytes = raw.as_bytes();
        let mut parts = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let to = (at + 1 + rng.below(900)).min(bytes.len());
            parts.push(&bytes[at..to]);
            at = to;
        }
        let got = copies(&parts, &secrets).end;
        assert_eq!(got, plainly(&clean), "case {case}, seed {seed:#x}");
        let Some(got) = got else {
            absent += 1;
            continue;
        };
        cut += usize::from(got.cut.is_some());
        assert!(got.text.split('\n').count() <= 20, "case {case}");
        assert!(got.text.chars().count() <= 2_000, "case {case}");
        assert_ne!(got.cut, Some(false), "case {case}");
    }
    assert!(absent > 0 && cut > 100 && cut + absent < 2_000);
}
