//! The text rule (T-M2-39 to 45).

use std::thread;

use svapna_memory::{BadCharacter, TextKind, check_text, escape_line, render_entry};

use crate::build::*;
use crate::judge::*;
use crate::nodes::Rng;
use crate::oracle::{self, IDEOGRAPHS, first_bad, is_joiner, is_selector};
use crate::sizes::{FIELDS, holding, place};
use crate::valid::*;

const KANJI: char = '\u{8A9E}';

fn char_of(code: u32) -> char {
    char::from_u32(code).unwrap_or_else(|| panic!("U+{code:04X}"))
}

fn between(code: u32) -> String {
    format!("{KANJI}{}{KANJI}", char_of(code))
}

/// `check_text`'s answer as a code point and offset.
fn refused(text: &str, kind: TextKind) -> Option<(u32, usize)> {
    let bad = |bad: BadCharacter| (bad.code_point, bad.offset);
    check_text(text, kind).err().map(bad)
}

const REFUSED: &[u32] = &[
    0x0000, 0x0009, 0x000D, 0x001F, 0x007F, 0x0085, 0x009F, 0x061C, 0x180B, 0x180D, 0x180E, 0x180F,
    0x00AD, 0x034F, 0x115F, 0x1160, 0x17B4, 0x17B5, 0x3164, 0xFFA0, 0x1BCA0, 0x1BCA1, 0x1BCA2,
    0x1BCA3, 0x200B, 0x200E, 0x200F, 0x2028, 0x2029, 0x202A, 0x202E, 0x2060, 0x2065, 0x2066,
    0x2069, 0x206A, 0x206F, 0xFDD0, 0xFDEF, 0xFEFF, 0xFFF0, 0xFFF8, 0xFFF9, 0xFFFB, 0xFFFC,
    0x13430, 0x1343F, 0x1D173, 0x1D17A, 0xE0000, 0xE0001, 0xE0020, 0xE007F, 0xE0080, 0xE00FF,
    0xE01F0, 0xE0FFF,
];

const ALLOWED: &[u32] = &[
    0x0020, 0x007E, 0x00A0, 0x061B, 0x061D, 0x180A, 0x1810, 0x00AC, 0x00AE, 0x034E, 0x0350, 0x115E,
    0x1161, 0x17B3, 0x17B6, 0x3163, 0x3165, 0xFF9F, 0xFFA1, 0x1BC9F, 0x1BCA4, 0x200A, 0x2010,
    0x2027, 0x202F, 0x205F, 0x2070, 0xFDCF, 0xFDF0, 0xFEFE, 0xFF01, 0xFFEF, 0xFFFD, 0x1342F,
    0x13440, 0x1D172, 0x1D17B, 0x1FFFD, 0x20000, 0x10_FFFD, 0xDFFFD, 0xE1000,
];

#[test]
fn t39_every_refused_range() {
    let plane_ends =
        (0..=16).flat_map(|plane| [plane * 0x1_0000 + 0xFFFE, plane * 0x1_0000 + 0xFFFF]);
    let all: Vec<u32> = REFUSED.iter().copied().chain(plane_ends).collect();
    assert_eq!(all.len(), REFUSED.len() + 34);
    for code in all {
        for kind in [TextKind::Line, TextKind::Body] {
            let got = refused(&between(code), kind);
            assert_eq!(got, Some((code, 3)), "U+{code:04X} {kind:?}");
        }
    }
    for code in ALLOWED {
        for kind in [TextKind::Line, TextKind::Body] {
            assert_eq!(
                refused(&between(*code), kind),
                None,
                "U+{code:04X} {kind:?}"
            );
        }
    }
    assert_eq!(refused(&between(0x0A), TextKind::Line), Some((0x0A, 3)));
    assert_eq!(refused(&between(0x0A), TextKind::Body), None);
}

#[test]
fn t39_every_code_point() {
    const SHARE: u32 = 0x11_0000 / 8;
    thread::scope(|scope| {
        for part in 0..8 {
            scope.spawn(move || {
                let codes = part * SHARE..(part + 1) * SHARE;
                for code in codes.filter(|code| char::from_u32(*code).is_some()) {
                    let text = between(code);
                    for (kind, body) in [(TextKind::Line, false), (TextKind::Body, true)] {
                        let want = first_bad(&text, body);
                        assert_eq!(refused(&text, kind), want, "U+{code:04X} {kind:?}");
                    }
                }
            });
        }
    });
}

#[test]
fn t40_in_every_field() {
    for field in FIELDS {
        for code in [0x202E, 0xE0041, 0x200B, 0x0009] {
            let text = format!("{KANJI}{}x", char_of(code));
            let t = holding(field, text);
            let (at, named) = place(field);
            let mut want = vec![format!("{at} badCharacter {named} U+{code:04X}@3")];
            if field == "branch" && code == 0x0009 {
                want.push(format!("{at} badRefBranch branch #0"));
            }
            assert_eq!(found(&t), want, "{field}");
            let bytes = String::from_utf8_lossy(&t.0[&full(at)]).into_owned();
            let escaped = bytes.contains("\\u0009");
            assert_eq!(escaped, code == 0x0009 && field != "body", "{field}");
        }
    }
}

#[test]
fn t40_the_first_one_in_each_field() {
    let title = "\u{E9}\"\u{202E}x\u{200B}";
    let want = ["PA/nodes/aaaaaaa2 badCharacter title U+202E@3"];
    assert_eq!(found(&holding("title", title.to_owned())), want);
    let two = base().with(|t| {
        t.edit("PA/nodes/aaaaaaa2", |node| {
            node.title = "a\u{200B}".to_owned();
            node.summary = "ab\u{202E}\u{200B}".to_owned();
        });
    });
    let want = [
        "PA/nodes/aaaaaaa2 badCharacter title U+200B@1",
        "PA/nodes/aaaaaaa2 badCharacter summary U+202E@2",
    ];
    assert_eq!(found(&two), want);
    let want = ["PA/nodes/aaaaaaa2 badCharacter title U+3164@0"];
    assert_eq!(found(&holding("title", "\u{3164}".to_owned())), want);
}

#[test]
fn t41_real_writing_and_emoji() {
    for (what, text) in WRITING {
        for field in ["title", "body"] {
            let t = holding(field, text.to_owned());
            assert_eq!(found(&t), Vec::<String>::new(), "{what} in a {field}");
            let node = t.node("PA/nodes/aaaaaaa2");
            let (stored, shown) = if field == "title" {
                (node.title.clone(), render_entry(&node))
            } else {
                let shown = oracle::open(&t, Some("PA"), &node);
                let view = svapna_memory::MemoryView::build(&t.view(), Some(&project_id("PA")));
                let view = view.expect("a view");
                assert_eq!(svapna_memory::render_open(&view, &node), shown, "{what}");
                (node.body.trim_end().to_owned(), shown)
            };
            assert_eq!(stored, text, "{what}");
            assert!(shown.contains(text), "{what} is shown as written");
        }
        assert_eq!(escape_line(text), text, "{what}");
    }
    let england = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
    let want = ["PA/nodes/aaaaaaa2 badCharacter title U+E0067@4"];
    assert_eq!(found(&holding("title", england.to_owned())), want);
}

/// Texts refused at their last character.
const JOINERS: &[&str] = &[
    "\u{200C}",
    "\u{200D}",
    "a\u{200C}",
    "a\u{200D}",
    " \u{200C}",
    " \u{200D}",
    "1\u{200C}",
    "1\u{200D}",
    "\u{E9}\u{200D}\u{200D}",
    "\u{E9}\u{200C}\u{200D}",
    "\u{E9}\u{200D}\u{200C}",
    "\u{E9}\u{FE00}\u{200D}",
    "\u{E9}\u{FE0F}\u{200C}",
    "a\u{FE0F}\u{200D}",
    "1\u{FE0F}\u{200D}",
    "\u{845B}\u{E0100}\u{200D}",
    "\u{2764}\u{FE0E}\u{200D}",
    "\u{2764}\u{FE0F}\u{200D}\u{FE0F}",
    "\u{1820}\u{180B}\u{200C}",
    "\u{1820}\u{180F}\u{200D}",
];

fn last_of(text: &str) -> (u32, usize) {
    let last = text.chars().last().expect("a character");
    (last.into(), text.len() - last.len_utf8())
}

#[test]
fn t42_joiners_carry_nothing() {
    for text in JOINERS {
        for kind in [TextKind::Line, TextKind::Body] {
            assert_eq!(refused(text, kind), Some(last_of(text)), "{text:?}");
        }
    }
    for joiner in ["\u{200C}", "\u{200D}"] {
        let text = format!("\u{E9}\n{joiner}");
        assert_eq!(refused(&text, TextKind::Body), Some(last_of(&text)));
    }
    let early = "a\u{FE00}\u{200C}\u{FE01}\u{200D}";
    assert_eq!(refused(early, TextKind::Line), Some((0x200C, 4)));
    let early = "\u{1820}\u{180B}\u{FE0F}\u{200D}";
    assert_eq!(refused(early, TextKind::Line), Some((0xFE0F, 6)));
    assert_eq!(refused("a\u{200D}b", TextKind::Line), Some((0x200D, 1)));
    assert_eq!(refused("\u{E9}\u{200D}b", TextKind::Line), None);
}

#[test]
fn t42_random_runs() {
    let from = [
        'a',
        '\u{E9}',
        ' ',
        '\u{200C}',
        '\u{200D}',
        '\u{FE00}',
        '\u{FE0F}',
        '\u{E0100}',
        KANJI,
        '\u{1820}',
        '\u{180B}',
    ];
    let is_special = |c: char| is_joiner(c.into()) || is_selector(c.into());
    let mut rng = Rng::new(0x4201);
    let (mut passed, mut failed) = (0, 0);
    for case in 0..10_000 {
        let chars = rng.list(6, |rng| *rng.pick(&from));
        let text: String = chars.iter().collect();
        for (kind, body) in [(TextKind::Line, false), (TextKind::Body, true)] {
            let want = first_bad(&text, body);
            assert_eq!(refused(&text, kind), want, "case {case}: {text:?}");
        }
        if check_text(&text, TextKind::Line).is_err() {
            failed += 1;
            continue;
        }
        passed += 1;
        for n in 1..chars.len() {
            let emoji =
                chars[n - 1..=n] == ['\u{FE0F}', '\u{200D}'] && n >= 2 && !chars[n - 2].is_ascii();
            let run = is_special(chars[n - 1]) && is_special(chars[n]);
            assert!(emoji || !run, "case {case}: {text:?}");
        }
    }
    assert!(passed > 1_000 && failed > 1_000, "{passed} {failed}");
}

/// Each text with a selector last, and whether it passes.
fn selectors() -> Vec<(String, bool)> {
    let mut rows = Vec::new();
    for selector in ['\u{FE00}', '\u{FE0F}'] {
        for before in [
            "",
            " ",
            "\u{3000}",
            "\u{E9}\u{FE00}",
            "\u{845B}\u{E0100}",
            "\u{E9}\u{200D}",
            "\u{1820}\u{180B}",
            "\u{1820}\u{180F}",
        ] {
            rows.push((format!("{before}{selector}"), false));
        }
        rows.push((format!("a{selector}"), true));
    }
    let neighbours = [
        0x33FF, 0x4DC0, 0x4DFF, 0xA000, 0xF8FF, 0xFB00, 0x1FFFD, 0x2EE60, 0x2F7FF, 0x2FA20,
        0x2FFFD, 0x323B0,
    ];
    for selector in ['\u{E0100}', '\u{E01EF}'] {
        for code in IDEOGRAPHS.iter().flat_map(|(from, to)| [*from, *to]) {
            rows.push((format!("{}{selector}", char_of(code)), true));
        }
        for code in neighbours {
            rows.push((format!("{}{selector}", char_of(code)), false));
        }
        for before in [
            "",
            "a",
            "\u{3042}",
            "\u{1F600}",
            "\u{845B}\u{E0100}",
            "\u{845B}\u{FE00}",
        ] {
            rows.push((format!("{before}{selector}"), false));
        }
    }
    for selector in ['\u{180B}', '\u{180C}', '\u{180D}', '\u{180F}'] {
        for (before, passes) in [
            ("\u{1800}", true),
            ("\u{1820}", true),
            ("\u{18AF}", true),
            ("\u{17FF}", false),
            ("\u{18B0}", false),
            ("a", false),
            ("\u{8A9E}", false),
            (" ", false),
            ("", false),
        ] {
            rows.push((format!("{before}{selector}"), passes));
        }
        rows.push((format!("\u{1820}{selector}{selector}"), false));
    }
    rows
}

#[test]
fn t43_variation_selectors() {
    for (text, passes) in selectors() {
        for kind in [TextKind::Line, TextKind::Body] {
            let want = (!passes).then(|| last_of(&text));
            assert_eq!(refused(&text, kind), want, "{text:?}");
        }
    }
    for selector in ['\u{FE00}', '\u{FE0F}'] {
        let text = format!("\u{E9}\n{selector}");
        assert_eq!(refused(&text, TextKind::Body), Some(last_of(&text)));
    }
}

#[test]
fn t44_a_tab_is_refused() {
    for (field, text, want) in [
        ("title", "a\tb", "title U+0009@1"),
        ("body", "code:\n\n\tlet x;", "body U+0009@7"),
        ("body", "a line with a\ttab", "body U+0009@13"),
    ] {
        let want = [format!("PA/nodes/aaaaaaa2 badCharacter {want}")];
        assert_eq!(found(&holding(field, text.to_owned())), want);
    }
}

#[test]
fn t45_one_text_function() {
    assert_eq!(refused("", TextKind::Line), None);
    assert_eq!(refused("", TextKind::Body), None);
    let mut all: Vec<String> = REFUSED.iter().chain(ALLOWED).map(|c| between(*c)).collect();
    all.push(between(0x0A));
    all.extend(JOINERS.iter().map(ToString::to_string));
    all.extend(selectors().into_iter().map(|(text, _)| text));
    all.extend(WRITING.iter().map(|(_, text)| (*text).to_owned()));
    all.extend(["a\tb", "\u{E9}\n\u{200D}", "\u{E9}\n\u{FE0F}"].map(str::to_owned));
    for text in all {
        for (field, kind) in [("title", TextKind::Line), ("body", TextKind::Body)] {
            if field == "body" && (text.contains('\r') || text.ends_with('\n')) {
                continue;
            }
            let bad = refused(&text, kind);
            let want: Vec<String> = bad
                .map(|(code, at)| {
                    format!("PA/nodes/aaaaaaa2 badCharacter {field} U+{code:04X}@{at}")
                })
                .into_iter()
                .collect();
            let mut got = found(&holding(field, text.clone()));
            got.retain(|line| !line.contains(" empty "));
            assert_eq!(got, want, "{text:?} in a {field}");
        }
    }
}
