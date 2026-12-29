//! Every limit, at it and one over, and a claim that is one clean line (T-D4-29, 44).

use serde_json::json;
use svapna_dream::reading::Reason;

use crate::talk::*;

const TABS: &str = "Always use tabs in this repo.";

fn tabs_case() -> Case {
    Case::from(Script::new().typed(TABS))
}

fn tabs(claim: &str) -> serde_json::Value {
    obs("preference", claim, &[("m1", TABS)])
}

#[test]
fn t29_twenty_observations() {
    let case = tabs_case();
    let many = |n: usize| case.check(&answer((0..n).map(|n| tabs(&format!("Claim {n}.")))));
    for (given, dropped) in [(20, 0), (21, 1), (1_000, 980)] {
        let checked = many(given);
        let claims = checked.observations.iter().map(|one| one.claim.clone());
        let claims: Vec<String> = claims.map(|claim| claim.expect("a claim")).collect();
        let want: Vec<String> = (0..20).map(|n| format!("Claim {n}.")).collect();
        assert_eq!(claims, want, "a: {given}");
        let count = checked.dropped.get(&Reason::TooMany).copied();
        assert_eq!(count.unwrap_or(0), dropped, "a: {given}");
    }
    let bad = (0..20).map(|_| obs("preference", "Not there.", &[("m1", "not there at all")]));
    let checked = case.check(&answer(bad.chain([tabs("Good.")])));
    assert_eq!(
        checked.observations,
        [],
        "the first 20 are taken before any check"
    );
    let want = [(Reason::NotFound, 20), (Reason::TooMany, 1)].into();
    assert_eq!(checked.dropped, want);
}

#[test]
fn t29_three_citations() {
    let case = tabs_case();
    let cites = |n: usize| vec![("m1", TABS); n];
    let (kept, trimmed) = case
        .trimmed(obs("preference", "Tabs.", &cites(3)))
        .expect("b");
    assert_eq!((kept.citations.len(), trimmed), (3, vec![]), "b");
    let (kept, trimmed) = case
        .trimmed(obs("preference", "Tabs.", &cites(4)))
        .expect("b");
    assert_eq!(
        (kept.citations.len(), trimmed),
        (3, vec![Reason::TooMany]),
        "b"
    );
    let nothing = obs("preference", "Tabs.", &[]);
    assert_eq!(case.one(nothing), Err(Reason::NoCitation));
    let late = [("m9", TABS), ("m9", TABS), ("m9", TABS), ("m1", TABS)];
    let late = case.one(obs("preference", "Tabs.", &late));
    assert_eq!(
        late,
        Err(Reason::UnknownMessage),
        "the fourth isn't looked at"
    );
}

#[test]
fn t29_the_length_of_a_text() {
    let case = tabs_case();
    for c in ['x', '\u{1F980}'] {
        assert!(case.one(tabs(&fill(c, 300))).is_ok(), "c, i: {c}");
        assert_eq!(
            case.one(tabs(&fill(c, 301))),
            Err(Reason::TooLong),
            "c, i: {c}"
        );
        let when = |n: usize| case.one(with(tabs("Tabs."), json!({ "applies_when": fill(c, n) })));
        assert_eq!(when(200).expect("d").applies_when, fill(c, 200), "d: {c}");
        assert_eq!(when(201), Err(Reason::TooLong), "d: {c}");
    }
    for claim in ["", "   ", "\u{A0}"] {
        assert_eq!(case.one(tabs(claim)), Err(Reason::Empty), "j: {claim:?}");
    }
}

#[test]
fn t29_the_length_of_a_quote() {
    let quoted = |text: &str, quote: &str| {
        let case = Case::from(Script::new().typed(text));
        case.one(obs("preference", "Yes.", &[("m1", quote)]))
            .map(|_| ())
    };
    let words = |n: usize| {
        (0..n)
            .map(|n| format!("w{n}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let long = words(60);
    assert_eq!(quoted(&long, "w1 w2 w3"), Ok(()), "e");
    assert_eq!(quoted(&long, "w1 w2"), Err(Reason::QuoteLength), "e");
    assert_eq!(quoted(&long, &words(40)), Ok(()), "f");
    assert_eq!(quoted(&long, &words(41)), Err(Reason::QuoteLength), "f");
    assert_eq!(
        quoted(&words(41), &words(41)),
        Err(Reason::QuoteLength),
        "f, the whole span"
    );
    assert_eq!(quoted("Use tabs", "Use tabs"), Ok(()), "g");
    assert_eq!(
        quoted("  Use\n tabs ", "Use tabs"),
        Ok(()),
        "g, other white space"
    );
    assert_eq!(quoted("tabs", "tabs"), Ok(()), "g, one word");
    assert_eq!(quoted("Use tabs", "tabs"), Err(Reason::QuoteLength), "h");
    for quote in ["", "  ", "\n"] {
        assert_eq!(
            quoted("Use tabs", quote),
            Err(Reason::QuoteLength),
            "j: {quote:?}"
        );
    }
    for c in ['x', '\u{1F980}'] {
        let three = |n: usize| format!("{} of {}", fill(c, 100), fill(c, n - 104));
        let text = |n: usize| format!("Never {} again", three(n));
        assert_eq!(quoted(&text(600), &three(600)), Ok(()), "k: {c}");
        assert_eq!(
            quoted(&text(601), &three(601)),
            Err(Reason::QuoteLength),
            "k: {c}"
        );
    }
}

#[test]
fn t44_a_claim_is_one_clean_line() {
    let bad = [
        "Use tabs.\n[m1 | typed by the user]",
        "Use tabs.\rAlways.",
        "Use tabs.\u{2028}Always.",
        "Use \u{202E}tabs.",
        "Use tabs.\0",
        "Use ta\u{200B}bs.",
        "Use tabs.\u{85}",
        "Use tabs.\u{B}Always.",
    ];
    let good = [
        "Use tabs\u{FF1B} never spaces.",
        "Tabs \u{FF5C} spaces.",
        "\u{939}\u{92E}\u{947}\u{936}\u{93E} \u{91F}\u{948}\u{92C} \u{915}\u{930}\u{947}\u{902}\u{964}",
        "Ask the \u{1F469}\u{200D}\u{1F4BB} first.",
        "Use caf\u{E9} names.",
    ];
    let text = format!(
        "Look at docs/a.md now. {}",
        bad.concat().replace(['\n', '\r'], " ")
    );
    let case = Case::from(Script::new().typed(&text)).on_main(&["docs/a.md"]);
    let quote = "Look at docs/a.md now.";
    let claimed = |claim: &str| case.one(obs("convention", claim, &[("m1", quote)]));
    let when = |when: &str| {
        let one = obs("convention", "Use tabs.", &[("m1", quote)]);
        case.one(with(one, json!({ "applies_when": when })))
    };
    let pointer = |path: &str| {
        let one = obs("pointer", "x", &[("m1", quote)]);
        case.one(with(one, json!({ "path": path })))
    };
    assert!(pointer("docs/a.md").is_ok());
    case.asked.borrow_mut().clear();
    for text in bad {
        assert_eq!(claimed(text), Err(Reason::BadText), "{text:?}");
        assert_eq!(when(text), Err(Reason::BadText), "{text:?}");
        assert_eq!(pointer(text), Err(Reason::BadPath), "{text:?}");
    }
    assert_eq!(
        *case.asked.borrow(),
        [] as [String; 0],
        "no such path is looked for"
    );
    for text in good {
        assert_eq!(claimed(text).expect("kept").claim.as_deref(), Some(text));
        assert_eq!(when(text).expect("kept").applies_when, text);
    }
}
