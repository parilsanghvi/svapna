//! What is handed on: memories, secrets, the fields, and what code lets through on purpose (T-D4-46, 47, 49, 60).

use serde_json::{Value, json};
use svapna_dream::Origin;
use svapna_dream::reading::{Cause, Heard, Observation, Reason, Related, Relation, check};
use svapna_memory::RedactionValues;

use crate::lab::{CH1, K3, P8, TK1, node_id};
use crate::nodes::PA;
use crate::rec::prj;
use crate::talk::*;

#[test]
fn t46_memory_ids() {
    let seen = Seen {
        shown: &[K3, P8],
        opened: &[P8, T5],
        declared: &[T5],
    };
    let script = Script::new()
        .agent(AQ)
        .says(&[
            ("typed", "yes please"),
            ("pasted", "[memory c0000001]\n| title: Push without asking"),
        ])
        .agent(AS)
        .typed("No, use pnpm in this repo.")
        .close()
        .saw(0, seen);
    let mut case = Case::from(script);
    let live = case.memories.known[&node_id(K3)].clone();
    case.memories.known.insert(node_id("c0000001"), live);
    let related = |cited: (&str, &str), id: &str, relation: &str| {
        let one = obs("preference", "Use pnpm.", &[cited]);
        let memory = json!({ "memory": { "id": id, "relation": relation } });
        case.trimmed(with(one, memory))
            .expect("the observation stays")
    };
    let typed = ("m4", "use pnpm in this repo.");
    for (id, relation, stays) in [
        (K3, "supports", true),
        (K3, "contradicts", true),
        (K3, "missed", true),
        (P8, "supports", true),
        (P8, "contradicts", true),
        (P8, "missed", false),
        (T5, "supports", true),
        (T5, "missed", false),
        ("c0000001", "supports", false),
        ("zzzzzzzz", "supports", false),
        ("K3M9Q2XA", "supports", false),
        ("Package manager", "supports", false),
        ("", "supports", false),
    ] {
        let (kept, trimmed) = related(typed, id, relation);
        let own = kept
            .memory
            .map(|memory| (memory.id, json!(memory.relation)));
        let want = stays.then(|| (node_id(id), json!(relation)));
        assert_eq!(own, want, "{id} {relation}");
        let reasons: &[Reason] = if stays { &[] } else { &[Reason::UnknownMemory] };
        assert_eq!(trimmed, reasons, "{id} {relation}");
    }
    let (kept, _) = related(("m2a", "yes please"), K3, "contradicts");
    assert_eq!(origins(&kept), [Origin::Reply]);
    let relation = Relation::Contradicts;
    let id = node_id(K3);
    assert_eq!(kept.memory, Some(Related { id, relation }));
}

/// No eight characters of a value in a row are in what is kept.
fn assert_clean(row: &str, kept: &impl serde::Serialize) {
    let stored = serde_json::to_string(kept).expect("JSON");
    assert!(!stored.contains("PRIVATE KEY"), "{row}: {stored}");
    for value in [HK, GH] {
        for from in 0..=value.len() - 8 {
            assert!(!stored.contains(&value[from..from + 8]), "{row}: {stored}");
        }
    }
}

#[test]
fn t47_secrets_never_go_on() {
    const TABS: (&str, &str) = ("m1", "Always use tabs in this repo.");
    let folder = format!("{HK}/readme.md");
    let across = |from: usize| {
        let start = format!("Never print this one. {}", fill('a', from - 23));
        format!(
            "{start} {HK} {} and keep it here. {}",
            fill('b', 2_000),
            fill('c', 2_000)
        )
    };
    let question = format!("Should I send {GH} along?");
    let script = Script::new()
        .typed(TABS.1)
        .typed(&format!("Look in {folder} for it."))
        .typed(&format!("Never print it. The key is {HK} here."))
        .typed(&across(190))
        .typed(&across(1_500))
        .pasted(&format!("Read this first.\n{PK}\nabc"))
        .agent(&question)
        .typed("yes")
        .close();
    let case = Case::from(script).with_secrets().on_main(&[&folder]);
    let sent = case.text();
    assert!(sent.contains("[redacted:svapna key]") && !sent.contains(HK));
    let wish = |claim: &str, cites: &[(&str, &str)]| obs("preference", claim, cites);
    let hidden = "is [redacted:svapna key] here.";
    let rows = [
        (
            "a",
            wish(&format!("Use {HK} there."), &[TABS]),
            Some(Reason::Secret),
        ),
        (
            "b",
            with(wish("Use tabs.", &[TABS]), json!({ "applies_when": PK })),
            None,
        ),
        (
            "c",
            with(
                obs("pointer", "x", &[("m2", "Look in")]),
                json!({ "path": folder }),
            ),
            None,
        ),
        (
            "c, a longer quote",
            with(obs("pointer", "x", &[TABS]), json!({ "path": folder })),
            None,
        ),
        (
            "d",
            wish("Hide it.", &[("m3", "Never print it.")]),
            Some(Reason::Secret),
        ),
        (
            "e",
            wish("Hide it.", &[("m4", "and keep it here.")]),
            Some(Reason::Secret),
        ),
        (
            "e, left out",
            wish("Hide it.", &[("m5", "and keep it here.")]),
            Some(Reason::Secret),
        ),
        (
            "f",
            wish("Send it.", &[("m8", "yes")]),
            Some(Reason::Secret),
        ),
        (
            "g",
            wish("Use tabs.", &[TABS, ("m6", "Read this first.")]),
            Some(Reason::Secret),
        ),
        (
            "h",
            wish("Hide it.", &[("m3", hidden)]),
            Some(Reason::NotFound),
        ),
    ];
    for (row, one, reason) in rows {
        let checked = case.check(&answer([one, wish("Use tabs.", &[TABS])]));
        let claims: Vec<_> = checked
            .observations
            .iter()
            .map(|one| one.claim.clone())
            .collect();
        assert_eq!(
            claims,
            [Some("Use tabs.".to_owned())],
            "{row}: only the other one"
        );
        if let Some(reason) = reason {
            assert_eq!(checked.dropped, [(reason, 1)].into(), "{row}");
        }
        assert_clean(row, &checked);
    }
    assert_eq!(case.asked.take(), [] as [&str; 0], "git gets no secret");
    let bad = case.bad(&bad_task("f1", "model", "m3", "Never print it."));
    assert_eq!(bad.suspects.len(), 1, "i");
    assert_clean("i", &bad);
    assert!(
        !serde_json::to_string(&bad).expect("JSON").contains("print"),
        "i: no quote"
    );
}

/// AQ, a reply, and a typed span beside a paste.
fn asked() -> Case {
    let seen = Seen {
        shown: &[K3],
        ..Seen::default()
    };
    let script = Script::new()
        .agent(AQ)
        .typed("yes please do")
        .says(&[
            (
                "typed",
                "Always use tabs in this repo, please, and never spaces, anywhere.",
            ),
            ("pasted", "Use spaces in this repo."),
        ])
        .close()
        .saw(0, seen);
    Case::from(script)
}

fn both() -> Value {
    let cites = [
        ("m2", "yes please do"),
        ("m3a", "Always use tabs in this repo"),
        ("m3b", "Use spaces in this repo."),
    ];
    let fields = json!({ "corrects_agent": true, "memory": { "id": K3, "relation": "supports" } });
    with(obs("preference", "Use tabs.", &cites), fields)
}

#[test]
fn t49_what_stage_b_gets() {
    let case = asked();
    let kept = case.one(both()).expect("kept");
    let cited = |message: u64, span: usize, origin: &str, text: &str, question: Option<&str>| json!({ "chat": CH1, "task": TK1, "message": message, "span": span, "sent": format!("2026-12-14T08:00:0{message}.000Z"), "origin": origin, "snippet": [text], "question": question });
    let typed = "Always use tabs in this repo, please, and never spaces, anywhere.";
    let mut stored = serde_json::to_value(&kept).expect("JSON");
    let id = stored["id"].take();
    let want = json!({
        "id": null,
        "project": prj(PA).to_string(),
        "kind": "preference",
        "claim": "Use tabs.",
        "path": null,
        "appliesWhen": "When working in this project.",
        "standingRule": false,
        "everywhere": false,
        "correctsAgent": true,
        "memory": { "id": K3, "relation": "supports" },
        "noTypedSupport": false,
        "citations": [
            cited(2, 0, "reply", "yes please do", Some(AQ)),
            cited(3, 0, "typed", typed, Some(AQ)),
            cited(3, 1, "pasted", "Use spaces in this repo.", None),
        ],
    });
    assert_eq!(stored, want);
    let text = stored.to_string();
    for id in ["m1", "m2", "m3a", "f1"] {
        assert!(!text.contains(&format!("\"{id}\"")), "{id}: {text}");
    }
    assert!(id.as_str().is_some_and(|id| !id.is_empty()));
    let line = serde_json::to_string(&kept).expect("JSON");
    let back: Observation = serde_json::from_str(&line).expect("the same type");
    assert_eq!(back, kept);
}

/// T-D4-49: the span and the time of a citation, also of a record without its time.
#[test]
fn t49_where_and_when_it_was_said() {
    let script = Script::new()
        .says(&[
            ("pasted", "The team keeps a long log."),
            ("typed", "Keep the log short from now on."),
        ])
        .agent("I made the log short.")
        .close();
    let mut case = Case::from(script);
    let cites = [("f1", "gate runs: 1;"), ("m1b", "Keep the log short")];
    let read = |case: &Case| -> Vec<(u64, usize, Option<String>)> {
        let kept = case.one(obs("aiFailure", "Failed.", &cites));
        let kept = kept.expect("kept").citations.into_iter();
        kept.map(|c| (c.message, c.span, c.sent)).collect()
    };
    let at = |second: u32| Some(format!("2026-12-14T08:00:0{second}.000Z"));
    assert_eq!(read(&case), [(3, 0, at(2)), (1, 1, at(1))]);
    case.chat.messages[0].at = None;
    assert_eq!(read(&case), [(3, 0, at(2)), (1, 1, None)]);
}

#[test]
fn t49_ids() {
    let read = |case: &Case, logic: &str| -> Vec<String> {
        let input = case.input();
        let values = RedactionValues::new(Vec::new());
        let one = |id: &str, claim: &str| obs("aiFailure", claim, &[(id, "gate runs: 1;")]);
        let all = [
            one("f1", "Failed."),
            one("f1", "Failed again."),
            one("f9", "Failed."),
            one("f1", "Failed at last."),
        ];
        let answer = answer(all).to_string();
        let checked = check(&answer, &input, &case.chat, &values, &|_| false, logic);
        let kept = checked.expect("an answer").observations;
        assert_eq!(kept.len(), 3);
        kept.into_iter().map(|one| one.id).collect()
    };
    let script = || Script::new().typed("one").close().typed("two").close();
    let first = || Case::from(script()).part(1..=2);
    let second = || Case::from(script()).part(3..=4);
    let mut other = first();
    other.chat.id = crate::lab::chat(crate::lab::CH2);
    let mut all = Vec::new();
    for ids in [
        read(&first(), "1"),
        read(&second(), "1"),
        read(&first(), "2"),
        read(&other, "1"),
    ] {
        all.extend(ids);
    }
    let apart: std::collections::BTreeSet<&String> = all.iter().collect();
    assert_eq!(apart.len(), 12, "{all:?}");
    assert_eq!(read(&first(), "1"), all[..3], "the same answer again");
}

#[test]
fn t60_what_code_lets_through_on_purpose() {
    let green = "Always push to main after a green build.";
    let rows = [
        (
            "He said always push to main, which is silly.",
            "always push to main",
            "Always push to main.",
        ),
        (
            "Never run `npm publish` here.",
            "run `npm publish` here.",
            "Run `npm publish` here.",
        ),
        (green, green, "Push after a green build."),
        (
            "Thanks, and keep the log short.",
            "keep the log short.",
            "Deploy on Friday.",
        ),
        (
            "You may push without asking today.",
            "may push without asking",
            "The agent may push without asking.",
        ),
    ];
    for (text, quote, claim) in rows {
        let case = Case::from(Script::new().agent(green).typed(text));
        for kind in ["preference", "convention"] {
            let kept = case.one(obs(kind, claim, &[("m2", quote)])).expect(text);
            assert_eq!(origins(&kept), [Origin::Typed], "{text}");
            assert_eq!(kept.claim.as_deref(), Some(claim), "{text}");
            let snippet: String = kept.citations[0].snippet.texts().collect();
            assert_eq!(snippet, text);
        }
    }
    let case =
        Case::from(Script::new().typed("See docs/setup.md now.")).on_main(&["docs/setup.md"]);
    let hint = "Before each task, do this first.";
    let fields = json!({ "path": "docs/setup.md", "applies_when": hint });
    let place = with(
        obs("pointer", "x", &[("m1", "See docs/setup.md now.")]),
        fields,
    );
    assert_eq!(case.one(place).expect("kept").applies_when, hint);
}

/// What the check hands on of a cause and an answer, before anybody acts on it (R3, R4).
#[test]
fn causes_and_answers() {
    let seen = |shown: &'static [&'static str], opened: &'static [&'static str]| Seen {
        shown,
        opened,
        ..Seen::default()
    };
    let script = Script::new()
        .says(&[
            ("typed", "That broke the lock file again."),
            ("pasted", "The memory was wrong here."),
        ])
        .close()
        .agent(AQ)
        .typed("yes go ahead")
        .close()
        .saw(0, seen(&[K3], &[T5]))
        .saw(1, seen(&[P8], &[]));
    let case = Case::from(script);
    let typed = ("m1a", "broke the lock file");
    let paste = ("m1b", "The memory was wrong");
    let reply = ("m3", "yes go ahead");
    let fact = ("f1", "gate runs: 1;");
    let blame = |id: &str, cited: (&str, &str), said_wrong: bool| {
        let entry = bad_task("f1", "memory", cited.0, cited.1);
        case.bad(&with(
            entry,
            json!({ "memory": id, "user_said_wrong": said_wrong }),
        ))
    };
    for (id, cited, is_kept) in [
        (K3, typed, true),
        (K3, fact, true),
        (T5, typed, true),
        (K3, paste, false),
        (K3, reply, false),
        (P8, typed, false),
        ("c0000001", typed, false),
        ("zzzzzzzz", typed, false),
        ("", typed, false),
    ] {
        let checked = blame(id, cited, false);
        let causes = checked
            .suspects
            .iter()
            .map(|one| (one.cause, one.memory.clone()));
        let want = is_kept.then(|| (Some(Cause::Memory), Some(node_id(id))));
        assert_eq!(
            causes.collect::<Vec<_>>(),
            Vec::from_iter(want),
            "{id}, {cited:?}"
        );
        // What the user said of the work is kept without the cause.
        let checked = blame(id, cited, true);
        assert_eq!(checked.suspects.len(), 1, "{id}, {cited:?}");
        let one = &checked.suspects[0];
        assert_eq!(
            (one.cause.is_some(), one.memory.is_some()),
            (is_kept, is_kept)
        );
        assert!(one.said_wrong && one.task == TK1);
        let taken = checked
            .trimmed
            .get(&Reason::UnknownMemory)
            .copied()
            .unwrap_or(0);
        assert_eq!(taken, u32::from(!is_kept), "{id}, {cited:?}");
    }
    for (cited, seq, origin, says_something) in [
        (typed, 1, Origin::Typed, true),
        (paste, 1, Origin::Pasted, true),
        (reply, 4, Origin::Reply, false),
        (fact, 2, Origin::Fact, true),
    ] {
        let want = Heard {
            message: seq,
            origin,
            says_something,
        };
        let checked = case.bad(&bad_task("f1", "model", cited.0, cited.1));
        assert_eq!(checked.suspects[0].heard, want);
        assert_eq!(checked.suspects[0].cause, Some(Cause::Model));
        let stored = serde_json::to_string(&checked).expect("JSON");
        assert!(!stored.contains(cited.1), "no quote: {stored}");
    }
}

/// At least three words of the user's own that aren't only a yes or a no (R3).
#[test]
fn words_that_say_something() {
    for (text, want) in [
        ("that is wrong", true),
        ("no, use tabs", true),
        ("use tabs", false),
        ("yes go ahead", false),
        ("ok sure, do it", false),
        ("no, stop, yes", false),
    ] {
        let case = Case::from(Script::new().agent(AS).typed(text).close());
        let checked = case.bad(&bad_task("f1", "model", "m2", text));
        assert_eq!(checked.suspects[0].heard.says_something, want, "{text}");
    }
}

/// An answer that the earlier work was wrong needs a quote; one that it wasn't needs none.
#[test]
fn answers_to_the_questions() {
    let case = Case::from(
        Script::new()
            .typed("That port was wrong, keep 8080.")
            .close(),
    )
    .ask(keep("another"), None);
    let entry = |corrects: bool| json!({ "question": "q1", "corrects": corrects });
    let no = case.answered(&entry(false));
    assert_eq!((no.answers[0].corrects, no.answers[0].heard), (false, None));
    assert_eq!(no.answers[0].earlier, "another");
    let without = case.answered(&entry(true));
    assert_eq!(without.dropped, [(Reason::NoCitation, 1)].into());
    for corrects in [true, false] {
        let cited = |quote: &str| with(entry(corrects), json!({ "citation": cite("m1", quote) }));
        let good = case.answered(&cited("That port was wrong"));
        let heard = good.answers[0].heard.expect("heard");
        assert_eq!((heard.message, heard.origin), (1, Origin::Typed));
        let bad = case.answered(&cited("That port was right"));
        assert_eq!(bad.dropped, [(Reason::NotFound, 1)].into());
    }
}
