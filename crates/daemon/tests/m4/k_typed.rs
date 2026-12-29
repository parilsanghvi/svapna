//! The text the user types (NT), cleaned with no daemon: T-M4-125 to 130.

use svapna_daemon_lib::memory_typed::{Draft, clean_body, clean_line};
use svapna_memory::{CodeRef, Kind};

use crate::build::named_ref;
use crate::nodes::Rng;

/// A body as it is stored; `None` is `badBody`.
fn assert_bodies(rows: &[(&str, Option<&str>)]) {
    for (typed, stored) in rows {
        assert_eq!(clean_body(typed).as_deref(), *stored, "{typed:?}");
    }
}

/// T-M4-125 (NT1): line breaks become LF, and exactly one ends a body.
#[test]
fn t125_line_breaks() {
    assert_bodies(&[
        ("a\r\nb\r\n", Some("a\nb\n")),
        ("a\rb", Some("a\nb\n")),
        ("a\r\r\nb", Some("a\n\nb\n")),
        ("a\n\n\n", Some("a\n")),
        ("a\r\n\r\n", Some("a\n")),
        ("a", Some("a\n")),
        ("a\n", Some("a\n")),
        ("\n\na\n", Some("\n\na\n")),
        ("\n\n\n", Some("")),
        ("\r", Some("")),
        ("", Some("")),
        ("  \n", Some("  \n")),
        ("a\n\r", Some("a\n")),
        ("a  \n\n", Some("a  \n")),
    ]);
}

/// T-M4-125 [P]: random bodies keep everything but their line breaks' form, and are clean once cleaned.
#[test]
fn t125_random_bodies() {
    let mut random = Rng::new(125);
    let parts = ["\r", "\n", "\r\n", "a", "é", "+", "  ", "\u{ad}", "\t"];
    for _ in 0..5_000 {
        let typed: String = (0..random.below(12))
            .map(|_| *random.pick(&parts))
            .collect();
        let Some(stored) = clean_body(&typed) else {
            let start = typed.replace('\u{ad}', "");
            assert!(start.starts_with("+++"), "{typed:?}");
            continue;
        };
        assert!(!stored.contains(['\r', '\u{ad}', '\t']), "{typed:?}");
        assert!(
            stored.is_empty() || (stored.ends_with('\n') && !stored.ends_with("\n\n")),
            "{typed:?}: {stored:?}"
        );
        let mut want = String::new();
        let mut before = ' ';
        for c in typed.chars().filter(|c| *c != '\u{ad}') {
            match c {
                '\n' if before == '\r' => {}
                '\r' | '\n' => want.push('\n'),
                '\t' => want.push_str("    "),
                c => want.push(c),
            }
            before = c;
        }
        assert_eq!(
            stored.trim_end_matches('\n'),
            want.trim_end_matches('\n'),
            "{typed:?}"
        );
        assert_eq!(clean_body(&stored), Some(stored.clone()), "{typed:?}");
    }
}

/// T-M4-126 (NT2): only a body whose first line is `+++` is refused.
#[test]
fn t126_a_header_fence() {
    assert_bodies(&[
        ("+++", None),
        ("+++\ntext", None),
        ("+++\r\ntext", None),
        ("+++\rtext", None),
        ("+++ ", Some("+++ \n")),
        ("++++", Some("++++\n")),
        (" +++", Some(" +++\n")),
        ("\n+++", Some("\n+++\n")),
        ("text\n+++", Some("text\n+++\n")),
    ]);
    assert_eq!(clean_line("+++"), "+++");
}

/// T-M4-127 (NT3): soft hyphens go, and tabs become spaces.
#[test]
fn t127_soft_hyphens_and_tabs() {
    assert_bodies(&[
        ("\u{ad}so\u{ad}\u{ad}ft\u{ad}", Some("soft\n")),
        ("\ta\tb", Some("    a    b\n")),
        ("\u{ad}\n\u{ad}\n", Some("")),
    ]);
    for (typed, stored) in [
        ("\u{ad}so\u{ad}\u{ad}ft\u{ad}", "soft"),
        ("\ta\t\tb", " a  b"),
        ("\u{ad}\u{ad}", ""),
    ] {
        assert_eq!(clean_line(typed), stored, "{typed:?}");
    }
}

fn draft() -> Draft {
    Draft {
        title: "ti\u{ad}\ttle".to_owned(),
        kind: Kind::ProjectPointer,
        summary: "sum\u{ad}\tmary".to_owned(),
        open_when: "wh\u{ad}\ten".to_owned(),
        links: crate::build::conflicts(["k3m9q2xa"]),
        code_refs: Vec::new(),
        pinned: true,
        body: "bo\u{ad}\tdy\r\n\r\n".to_owned(),
    }
}

/// T-M4-127: a draft's four texts are cleaned, and nothing else of it.
#[test]
fn t127_a_whole_draft() {
    let want = Draft {
        title: "ti tle".to_owned(),
        summary: "sum mary".to_owned(),
        open_when: "wh en".to_owned(),
        body: "bo    dy\n".to_owned(),
        ..draft()
    };
    assert_eq!(draft().clean(), Some(want));
    let fence = Draft {
        body: "+\u{ad}++".to_owned(),
        ..draft()
    };
    assert_eq!(fence.clean(), None);
}

/// T-M4-128 (NT4): every other character stays, one line or body.
#[test]
fn t128_nothing_else_changes() {
    let double = format!("{}  {}", "a".repeat(38), "b".repeat(39));
    for text in [
        "  both ends  ",
        "e\u{301} beside é",
        &double,
        "می\u{200c}خواهم",
        "zero\u{200b}width",
        "bidi\u{202e}",
        "bell\u{7}",
        "line\u{2028}separator",
        "next\u{85}line",
    ] {
        assert_eq!(clean_line(text), text);
        assert_eq!(clean_body(text), Some(format!("{text}\n")));
    }
    assert_eq!(clean_line("two\r\nlines\n"), "two\r\nlines\n");
}

/// T-M4-129 (NT4): of a code reference, only a symbol's soft hyphens go.
#[test]
fn t129_code_references() {
    let typed = CodeRef {
        commit: "c\u{ad}\t".to_owned(),
        ..named_ref("a\u{ad}\t.rs", "sy\u{ad}m\tbol ", "br\u{ad}\tanch")
    };
    let given = Draft {
        code_refs: vec![typed.clone(), named_ref("b.rs", "plain", "main")],
        ..draft()
    };
    let cleaned = given.clean().expect("a draft").code_refs;
    let first = CodeRef {
        symbol: Some("sym\tbol ".to_owned()),
        ..typed
    };
    assert_eq!(cleaned, [first, named_ref("b.rs", "plain", "main")]);
}

/// T-M4-130 (NT6): characters, then line breaks, then the fence.
#[test]
fn t130_the_order() {
    assert_bodies(&[
        ("\u{ad}+++\nx", None),
        ("+\u{ad}++", None),
        ("\t+++", Some("    +++\n")),
        ("a\n\u{ad}\n", Some("a\n")),
        ("a\u{ad}\r", Some("a\n")),
        ("a\r\u{ad}\n", Some("a\n")),
    ]);
}
