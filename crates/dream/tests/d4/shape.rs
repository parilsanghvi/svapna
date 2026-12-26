//! Answers in the wrong shape, and what one answer leaves in the diagnostics (T-D4-28, 57).

use serde_json::{Value, json};
use svapna_dream::Question;
use svapna_dream::reading::{Cause, Checked, Reason, Unusable};

use crate::h::log_lines;
use crate::lab::{K3, TK1};
use crate::talk::*;

fn case() -> Case {
    let script = Script::new()
        .says(&[
            ("typed", "Always use tabs in this folder."),
            ("pasted", "Use spaces in this folder."),
        ])
        .agent("Done.")
        .typed("Never push without my word.")
        .close();
    let question: Question = overlap(TK1, None);
    Case::from(script).ask(question, None)
}

fn tabs() -> Value {
    let cites = [("m1a", "Always use tabs in this folder.")];
    obs("preference", "Use tabs.", &cites)
}

/// The object without one of its fields.
fn without(mut object: Value, name: &str) -> Value {
    let fields = object.as_object_mut().expect("an object");
    assert!(fields.remove(name).is_some(), "{name}");
    object
}

fn whole(observation: Value) -> Value {
    answer([tabs(), observation])
}

#[test]
fn t28_a_wrong_type_makes_the_whole_answer_invalid() {
    let bad = |cause: &str| {
        let entry = bad_task("f1", cause, "m1a", "Always use tabs");
        json!({ "observations": [tabs()], "bad_tasks": [entry], "answers": [] })
    };
    let good_bad = || bad("model")["bad_tasks"][0].clone();
    let in_bad = |entry: Value| json!({ "observations": [], "bad_tasks": [entry], "answers": [] });
    let in_answers =
        |entry: Value| json!({ "observations": [], "bad_tasks": [], "answers": [entry] });
    let related = |relation: Value| {
        with(
            tabs(),
            json!({ "memory": { "id": K3, "relation": relation } }),
        )
    };
    let rows = [
        ("b", whole(with(tabs(), json!({ "kind": "rule" })))),
        ("b", whole(with(tabs(), json!({ "kind": "Preference" })))),
        ("c", whole(with(tabs(), json!({ "standing_rule": "true" })))),
        ("c", whole(with(tabs(), json!({ "standing_rule": null })))),
        ("c", whole(with(tabs(), json!({ "everywhere": 1 })))),
        (
            "l",
            whole(with(tabs(), json!({ "corrects_agent": "true" }))),
        ),
        ("l", whole(without(tabs(), "corrects_agent"))),
        ("d", whole(without(tabs(), "citations"))),
        (
            "d",
            whole(with(
                tabs(),
                json!({ "citations": cite("m1a", "Always use tabs") }),
            )),
        ),
        (
            "d",
            whole(with(tabs(), json!({ "citations": [{ "message": "m1a" }] }))),
        ),
        (
            "d",
            whole(with(
                tabs(),
                json!({ "citations": [{ "message": 1, "quote": "Always use tabs" }] }),
            )),
        ),
        ("e", whole(related(json!("proves")))),
        ("e", whole(related(json!(null)))),
        ("e", whole(with(tabs(), json!({ "memory": K3 })))),
        ("e", bad("user")),
        ("f", without(answer([tabs()]), "observations")),
        ("f", without(answer([tabs()]), "bad_tasks")),
        ("f", without(answer([tabs()]), "answers")),
        (
            "f",
            with(answer([]), json!({ "observations": { "0": tabs() } })),
        ),
        (
            "a claim that is a number",
            whole(with(tabs(), json!({ "claim": 5 }))),
        ),
        ("no claim", whole(without(tabs(), "claim"))),
        ("no applies_when", whole(without(tabs(), "applies_when"))),
        (
            "no user_said_wrong",
            in_bad(without(good_bad(), "user_said_wrong")),
        ),
        ("no citation", in_bad(without(good_bad(), "citation"))),
        (
            "corrects is a word",
            in_answers(json!({ "question": "q1", "corrects": "yes" })),
        ),
        ("no corrects", in_answers(json!({ "question": "q1" }))),
        ("a list", json!([answer([tabs()])])),
        ("null", json!(null)),
    ];
    let case = case();
    for (row, answer) in rows {
        assert_eq!(
            case.check_text(&answer.to_string()),
            Err(Unusable),
            "{row}: {answer}"
        );
    }
    let good = answer([tabs()]).to_string();
    let texts = [
        String::new(),
        "Use tabs.".to_owned(),
        format!("{good} And that is all."),
        format!("{good}{good}"),
        format!("```json\n{good}\n```"),
        good[..good.len() - 1].to_owned(),
    ];
    for text in texts {
        assert_eq!(case.check_text(&text), Err(Unusable), "{text}");
    }
    let spaced = case.check_text(&format!("\n {good}\n"));
    assert_eq!(spaced.map(|checked| checked.observations.len()), Ok(1));
}

#[test]
fn t28_what_is_ignored_and_what_may_be_missing() {
    let case = case();
    let want = case.one(tabs());
    assert!(want.is_ok());
    let unknown = json!({ "origin": "typed", "source": "user", "scope": "user", "noTypedSupport": false, "snippet": "x" });
    assert_eq!(case.one(with(tabs(), unknown.clone())), want, "a");
    let spaces = |more: Value| {
        let cited = with(cite("m1b", "Use spaces in this folder."), more);
        case.one(with(tabs(), json!({ "citations": [cited] })))
    };
    assert_eq!(spaces(unknown), Err(Reason::Unsupported), "a");
    assert_eq!(spaces(json!({})), Err(Reason::Unsupported), "a");
    for fields in [
        json!({ "path": null }),
        json!({ "memory": null }),
        json!({ "path": null, "memory": null }),
        json!({ "path": "docs/setup.md" }),
    ] {
        let got = case.one(with(tabs(), fields.clone()));
        assert_eq!(got, want, "g: {fields}");
    }
    let empty = case.check(&answer([]));
    assert_eq!(empty, Checked::default(), "three empty lists");
}

#[test]
fn t28_unknown_ids() {
    let case = case();
    let words = "Always use tabs in this folder.";
    for id in [
        "m99", "M1", "M1a", "m1", "m1 ", "m1a ", " m1a", "1", "1a", "m01a", "", TK1,
    ] {
        let one = obs("preference", "Use tabs.", &[(id, words)]);
        assert_eq!(case.one(one), Err(Reason::UnknownMessage), "h: {id}");
        let both = obs("preference", "Use tabs.", &[(id, words), ("m1a", words)]);
        let (kept, trimmed) = case.trimmed(both).expect("kept");
        assert_eq!(
            (kept.citations.len(), trimmed),
            (1, vec![Reason::UnknownMessage]),
            "h: {id}"
        );
    }
    for id in ["f9", "F1", TK1, "m1a", "q1", ""] {
        let checked = case.bad(&bad_task(id, "model", "m1a", words));
        assert_eq!(checked.suspects, [], "i: {id}");
        assert_eq!(
            checked.dropped,
            [(Reason::UnknownTask, 1)].into(),
            "i: {id}"
        );
    }
    for id in ["q9", "Q1", TK1, "f1", "m1a", ""] {
        let entry = json!({ "question": id, "corrects": true, "citation": cite("m1a", words) });
        let checked = case.answered(&entry);
        assert_eq!(checked.answers, [], "i: {id}");
        assert_eq!(
            checked.dropped,
            [(Reason::UnknownQuestion, 1)].into(),
            "i: {id}"
        );
    }
}

#[test]
fn t28_the_first_of_two_entries_counts() {
    let case = case();
    let words = "Always use tabs in this folder.";
    let ask = |corrects: bool, quote: &str| json!({ "question": "q1", "corrects": corrects, "citation": cite("m1a", quote) });
    let bad = |cause: &str, quote: &str| bad_task("f1", cause, "m1a", quote);
    let two = json!({
        "observations": [],
        "bad_tasks": [bad("model", words), bad("human", words)],
        "answers": [ask(true, words), ask(false, words)],
    });
    let checked = case.check(&two);
    let causes: Vec<Option<Cause>> = checked.suspects.iter().map(|s| s.cause).collect();
    assert_eq!(causes, [Some(Cause::Model)]);
    let corrects: Vec<bool> = checked.answers.iter().map(|a| a.corrects).collect();
    assert_eq!(corrects, [true]);
    assert_eq!(checked.dropped, [(Reason::Repeated, 2)].into());

    let first_is_bad = json!({
        "observations": [],
        "bad_tasks": [bad("model", "not in the text"), bad("human", words)],
        "answers": [ask(true, "not in the text"), ask(true, words)],
    });
    let checked = case.check(&first_is_bad);
    assert_eq!(
        (checked.suspects.len(), checked.answers.len()),
        (0, 0),
        "the second never counts"
    );
}

#[test]
fn t28_two_equal_observations() {
    let case = Case::from(
        Script::new()
            .says(&[
                (
                    "typed",
                    "Always use tabs in this folder, and never use spaces.",
                ),
                ("typed", "Always use tabs, please."),
            ])
            .close()
            .saw(
                0,
                Seen {
                    shown: &[K3],
                    ..Seen::default()
                },
            ),
    );
    let quote = ("m1a", "Always use tabs in this folder");
    let one = obs("preference", "Use tabs.", &[quote]);
    let claims = |others: [Value; 2]| {
        let [second, third] = others;
        let checked = case.check(&answer([one.clone(), second, third]));
        let ids = checked.observations.iter().map(|one| one.id.clone());
        let places = ids.map(|id| id.rsplit(':').next().expect("a place").to_owned());
        (places.collect::<Vec<_>>(), checked.dropped)
    };
    let (places, dropped) = claims([one.clone(), obs("preference", "Use two.", &[quote])]);
    assert_eq!(places, ["0", "2"], "m: each id is the entry's place");
    assert_eq!(dropped, [(Reason::Repeated, 1)].into(), "m");
    let (places, dropped) = claims([one.clone(), one.clone()]);
    assert_eq!(
        (places.len(), dropped),
        (1, [(Reason::Repeated, 2)].into()),
        "m"
    );

    let others = [
        with(one.clone(), json!({ "kind": "convention" })),
        with(one.clone(), json!({ "claim": "Use tabs!" })),
        with(one.clone(), json!({ "applies_when": "When editing." })),
        with(one.clone(), json!({ "standing_rule": true })),
        with(one.clone(), json!({ "everywhere": true })),
        with(one.clone(), json!({ "corrects_agent": true })),
        with(
            one.clone(),
            json!({ "memory": { "id": K3, "relation": "supports" } }),
        ),
        obs("preference", "Use tabs.", &[quote, quote]),
        obs(
            "preference",
            "Use tabs.",
            &[("m1b", "Always use tabs, please.")],
        ),
    ];
    for other in others {
        let checked = case.check(&answer([one.clone(), other.clone()]));
        assert_eq!(checked.observations.len(), 2, "n: {other}");
        assert_eq!(
            checked.dropped,
            std::collections::BTreeMap::new(),
            "n: {other}"
        );
    }
}

#[test]
fn t28_an_answer_that_is_far_too_big() {
    let case = case();
    let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
    let good = answer([tabs()]).to_string();
    let inside = |field: &str, value: &str| {
        let mark = json!({ field: "HERE" });
        let text = whole(with(tabs(), mark)).to_string();
        text.replace("\"HERE\"", value)
    };
    let long = "x".repeat(5 * 1024 * 1024);
    for (row, text) in [
        ("lists", deep(10_000)),
        ("open lists", "[".repeat(1_000_000)),
        ("a claim", inside("claim", &deep(10_000))),
        ("citations", inside("citations", &deep(10_000))),
        ("a long claim", inside("claim", &format!("\"{long}\""))),
        (
            "much white space",
            format!("{good}{}", " ".repeat(5 * 1024 * 1024)),
        ),
    ] {
        assert_eq!(case.check_text(&text), Err(Unusable), "{row}");
    }
    // Nothing is asked of a field that no rule names, but that it does no harm.
    let _ = case.check_text(&inside("raw", &deep(10_000)));
}

#[test]
fn t57_the_same_bytes_each_time() {
    let run = || {
        let case = case();
        let bad = bad_task("f1", "model", "m1a", "Always use tabs in this folder.");
        let answer = json!({ "observations": [tabs(), tabs()], "bad_tasks": [bad], "answers": [] });
        let checked = serde_json::to_string(&case.check(&answer)).expect("JSON");
        let parts = case.reading(|reading| reading.parts(1, 4, 100));
        (case.text(), checked, parts)
    };
    let first = run();
    for _ in 0..100 {
        assert_eq!(run(), first);
    }
    let elsewhere = std::thread::spawn(run).join().expect("the thread");
    assert_eq!(elsewhere, first);
}

/// A text for each place that a person, the agent or the model fills.
#[test]
fn t57_quiet_diagnostics() {
    let word = |n: usize| format!("MARKER{n}");
    let seen = Seen {
        shown: &[K3],
        ..Seen::default()
    };
    let script = Script::new()
        .says(&[
            ("typed", &format!("Always {} in this folder.", word(1))),
            ("pasted", &format!("Never {} in this folder.", word(2))),
        ])
        .agent(&format!("I did {} today.", word(3)))
        .ended(Ended::failing(&[(&format!("run {}", word(4)), 2)]))
        .saw(0, seen);
    let mut case = Case::from(script).ask(overlap(TK1, None), Some(&word(5)));
    let known = case.memories.known.values_mut().next().expect("a memory");
    known.summary = word(6);
    let quote = format!("Always {} in this folder.", word(1));
    let good = obs("preference", &word(7), &[("m1a", &quote)]);
    let entries = vec![
        with(good.clone(), json!({ "applies_when": word(8) })),
        with(
            good.clone(),
            json!({ "memory": { "id": word(9), "relation": "supports" } }),
        ),
        obs(
            "pointer",
            &word(10),
            &[("m1a", &quote), (&word(11), &quote)],
        ),
        with(good.clone(), json!({ "kind": "pointer", "path": word(1) })),
        with(
            good.clone(),
            json!({ "path": word(12), "claim": format!("`{}`", word(13)) }),
        ),
        obs("preference", &word(14), &[("m1a", &word(15))]),
        with(good, json!({ "claim": format!("{}\n", word(16)) })),
    ];
    let bad = bad_task(&word(17), "model", "m1a", &quote);
    let answers = json!([{ "question": word(18), "corrects": false }]);
    let answer = json!({ "observations": entries, "bad_tasks": [bad], "answers": answers });
    let (checked, lines) = log_lines(|| {
        let _ = case.reading(|reading| reading.parts(1, 3, 100));
        case.check(&answer)
    });
    assert!(
        lines.iter().all(|line| !line.contains("MARKER")),
        "{lines:?}"
    );
    assert_eq!(checked.observations.len(), 2, "{checked:?}");
    let counts = (
        checked.dropped.values().sum::<u32>(),
        checked.trimmed.values().sum::<u32>(),
    );
    assert_eq!(counts, (7, 1), "{checked:?}");
}

/// Words about one project anywhere in the message keep it there, also those the quote leaves out (D5 US1).
#[test]
fn what_is_said_of_one_project_is_not_said_of_all() {
    let words = "Always use tabs, please.";
    let is_everywhere = |spans: &[(&str, &str)]| {
        let case = Case::from(Script::new().says(spans).close());
        let id = if spans.len() == 1 { "m1" } else { "m1a" };
        let one = hinted(obs("preference", "Use tabs.", &[(id, words)]));
        case.one(one).expect("kept").everywhere
    };
    assert!(is_everywhere(&[("typed", words)]));
    let mut differ = Vec::new();
    for here in ["repo", "repository", "project", "codebase", "app"] {
        for text in [
            format!("{words} I mean in this {here}."),
            format!("In THIS {}: {words}", here.to_uppercase()),
        ] {
            assert!(!is_everywhere(&[("typed", &text)]), "{text}");
        }
        let rest = format!("I mean in this {here}.");
        let spans = [("typed", words), ("pasted", "a paste"), ("typed", &*rest)];
        if is_everywhere(&spans) {
            differ.push(rest);
        }
    }
    assert_eq!(differ, [""; 0], "after a paste in the same message");
}
