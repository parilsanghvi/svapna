//! A check's output as the agent gets it (F2, S11, N7): T-O3-23.

use crate::env::Redaction;
use crate::output::{OutputSink, cut_marker};

fn copy_of(parts: &[&[u8]], list: &[Redaction]) -> String {
    let mut sink = OutputSink::new(list);
    for part in parts {
        sink.push(part);
    }
    sink.finish_check().model
}

fn whole(text: &str) -> String {
    copy_of(&[text.as_bytes()], &[])
}

/// What F2 asks of `text` once it is cleaned and redacted: whole up to 8,000 characters, else 4,000 at each end round the marker line.
fn cut(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return "(no output)".to_owned();
    }
    if chars.len() <= 8_000 {
        return text.to_owned();
    }
    let head: String = chars[..4_000].iter().collect();
    let tail: String = chars[chars.len() - 4_000..].iter().collect();
    let gap = if head.ends_with('\n') { "" } else { "\n" };
    format!("{head}{gap}{}\n{tail}", cut_marker(chars.len() - 8_000))
}

/// T-O3-23 (F2, S11): whole to 8,000 characters, one more is cut, and a megabyte keeps 4,000 and 4,000.
#[test]
fn t23_the_edges() {
    for n in [1, 7_999, 8_000, 8_001, 9_000, 1_000_000] {
        let text: String = (0..n)
            .map(|i| char::from(b'a' + u8::try_from(i % 26).expect("a letter")))
            .collect();
        assert_eq!(whole(&text), cut(&text), "{n}");
    }
    assert!(whole(&"x".repeat(8_001)).contains("[… 1 characters left out."));
    assert!(whole(&"x".repeat(1_000_000)).contains("[… 992,000 characters left out."));
}

/// T-O3-23 (F2): characters are Unicode scalar values, and none is split.
#[test]
fn t23_characters_not_bytes() {
    let text = "🙂".repeat(8_000);
    assert_eq!(whole(&text), text);
    let text = "🙂".repeat(8_001);
    assert_eq!(whole(&text), cut(&text));
}

/// T-O3-23 (Z25): what is empty once cleaned reads `(no output)`; spaces and a lone redacted value aren't empty.
#[test]
fn t23_empty_output() {
    for empty in ["", "\u{1b}[31m\u{1b}[0m\u{1b}[2K", "\r\r\r"] {
        assert_eq!(whole(empty), "(no output)", "{empty:?}");
    }
    assert_eq!(whole("   "), "   ");
    let list = [entry("sekret-value-1", "K1")];
    assert_eq!(
        copy_of(&[b"sekret-value-1"], &list),
        "[redacted:K1]",
        "not empty"
    );
}

fn entry(value: &str, name: &str) -> Redaction {
    Redaction {
        value: value.to_owned(),
        placeholder: format!("[redacted:{name}]"),
    }
}

/// A small deterministic generator for the property case.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() >> 33).expect("31 bits") % n
    }
}

/// One output as it was written, and as it reads once redacted, cleaned and redacted again.
struct Made {
    raw: String,
    clean: String,
}

/// Lines of plain text, escape codes inside them, secrets whole and split by a colour code, and progress lines taken back by a carriage return.
fn made(rng: &mut Rng, secrets: &[Redaction], target: usize) -> Made {
    let (mut raw, mut clean) = (String::new(), String::new());
    while clean.chars().count() < target {
        if rng.below(12) == 0 {
            raw.push_str("\u{1b}[31m");
        }
        let words = rng.below(12);
        if words > 0 && rng.below(20) == 0 {
            raw.push_str("10%\r");
        }
        for _ in 0..words {
            let word = ["abc", "é", "🙂 ", "0 ", "w-"][rng.below(5)];
            raw.push_str(word);
            clean.push_str(word);
        }
        if !secrets.is_empty() && rng.below(6) == 0 {
            let s = &secrets[rng.below(secrets.len())];
            let half = s.value.len() / 2;
            if rng.below(2) == 0 {
                raw.push_str(&s.value);
            } else {
                raw.push_str(&s.value[..half]);
                raw.push_str("\u{1b}[0m");
                raw.push_str(&s.value[half..]);
            }
            clean.push_str(&s.placeholder);
        }
        raw.push('\n');
        clean.push('\n');
    }
    Made { raw, clean }
}

/// T-O3-23 (F2, N7, O3-A7): over 2,000 random outputs round the edge, however they arrive, the copy is the cleaned and redacted text cut at 4,000 and 4,000, with no secret in it.
#[test]
fn t23_random_outputs() {
    let seed = 0x0301_2026_1219_0023;
    let mut rng = Rng(seed);
    let secrets: Vec<Redaction> = (0..3)
        .map(|n| entry(&format!("{}{n}{}", "Zq9x", "Lw4v-Tr7k"), &format!("S{n}")))
        .collect();
    for case in 0..2_000 {
        let list = &secrets[..rng.below(4)];
        let target = match rng.below(4) {
            0 => rng.below(300),
            1 => 40_000,
            _ => 7_900 + rng.below(200),
        };
        let m = made(&mut rng, list, target);
        let bytes = m.raw.as_bytes();
        let mut parts = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let to = (at + 1 + rng.below(9_000)).min(bytes.len());
            parts.push(&bytes[at..to]);
            at = to;
        }
        let got = copy_of(&parts, list);
        for s in list {
            assert!(!got.contains(&s.value), "case {case}, seed {seed:#x}");
        }
        let want = cut(&m.clean);
        assert!(
            got == want,
            "case {case}, seed {seed:#x}: {} characters, want {}",
            got.chars().count(),
            want.chars().count()
        );
    }
}
