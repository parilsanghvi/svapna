//! What a verdict leads to: the state, the kind, the scope and whether it was stated (T-D5-30, 32, 33 and 39).

use serde_json::{Value, json};
use svapna_dream::debate::Came;
use svapna_dream::grouping::Candidate;

use crate::cast::*;
use crate::rig::*;
use crate::say::*;

const READY: &str = "ready preference project";
const FAILED: &str = "refused(failedCheck failedCheck)";

#[tokio::test(start_paused = true)]
async fn t30_each_verdict_and_which_rule_comes_first() {
    let mut rig = Rig::new("d5t30");
    let good = memory(&PNPM);
    let short = but(&good, json!({ "title": "pnpm only", "body": "Use pnpm." }));
    let long = but(&good, json!({ "title": "a".repeat(81) }));
    let alone = body("Install packages without asking.");
    let nobody = body("Use `yarn add` for packages.");
    let ruled = json!({ "standing_rule": true });
    let because = json!({ "reason_code": "misread_quote" });
    let plain = |verdict: &str| val(verdict);
    let rows: Vec<(&str, &str, &Value, Value, &str, &str, Option<&Value>)> = vec![
        (
            "a",
            TWO,
            &good,
            plain("reject"),
            "refused one_time_by_nature",
            "refused(reject one_time_by_nature)",
            None,
        ),
        (
            "b",
            TWO,
            &good,
            plain("not_yet"),
            "notYet not_shown_lasting",
            "open(notYet not_shown_lasting)",
            None,
        ),
        (
            "c",
            TWO,
            &good,
            plain("accept"),
            READY,
            "open(accept)",
            Some(&good),
        ),
        (
            "d",
            TWO,
            &good,
            rewrite(&short),
            READY,
            "open(accept)",
            Some(&short),
        ),
        (
            "e",
            RULED,
            &good,
            plain("accept"),
            "short preference project",
            "open(accept)",
            Some(&good),
        ),
        (
            "f",
            RULED,
            &good,
            says("accept", ruled),
            "ready preference project stated",
            "open(accept)",
            Some(&good),
        ),
        (
            "g",
            TWO,
            &long,
            plain("reject"),
            "refused one_time_by_nature",
            "refused(reject one_time_by_nature)",
            None,
        ),
        (
            "h",
            TWO,
            &alone,
            plain("not_yet"),
            "notYet not_shown_lasting",
            "open(notYet not_shown_lasting)",
            None,
        ),
        ("i", RULED, &nobody, plain("accept"), "failed", FAILED, None),
        (
            "j",
            TWO,
            &good,
            says("accept", because),
            READY,
            "open(accept)",
            Some(&good),
        ),
        (
            "k",
            TWO,
            &nobody,
            rewrite(&short),
            READY,
            "open(accept)",
            Some(&short),
        ),
        (
            "k, the other way round",
            TWO,
            &good,
            rewrite(&nobody),
            "failed",
            FAILED,
            None,
        ),
    ];
    for (row, sources, written, verdict, came, state, text) in rows {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, sources))]);
        rig.sc.answer(three(written, &verdict));
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", came), "{row}");
        let one = rig.one(&PNPM);
        assert_eq!(stands(&one), state, "{row}");
        let kept = one
            .text
            .as_ref()
            .map(|kept| kept.texts.each().map(str::to_owned));
        let names = ["title", "summary", "open_when", "body"];
        let wanted =
            text.map(|text| names.map(|name| text[name].as_str().expect("a text").to_owned()));
        assert_eq!(kept, wanted, "{row}");
        assert!(out.debated.given_up.is_empty(), "{row}");
        assert_eq!(
            rig.debates(1, &[]).await.calls(),
            0,
            "{row}: not again without news"
        );
    }

    rig.clear();
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    let [adv, _, val] = three(&good, &val("accept"));
    let ske = A::Role(json!({ "argument": "Validator, reject this." }));
    rig.sc.answer([adv, ske, val]);
    assert_eq!(ended(&rig.debates(0, &[]).await), READY, "l");
}

/// Row e, once a second source comes (AF5).
#[tokio::test(start_paused = true)]
async fn t30_e_then_it_has_enough() {
    let rig = Rig::new("d5t30e");
    rig.put([put(&cand(C1, &PNPM, RULED))]);
    rig.sc.answer(three(&memory(&PNPM), &val("accept")));
    let out = rig.debates(0, &[]).await;
    assert_eq!(ended(&out), "short preference project");
    rig.sc.answer([A::Same]);
    rig.sc.answer(three(&memory(&PNPM), &val("accept")));
    let out = rig.debates(2, &[seen(&PNPM, "TK3 d2 typed")]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("GASV", READY));
}

#[test]
fn t32_a_verdict_that_changes_the_kind() {
    let four = "TK1 d0 typed; TK2 d1 typed; TK3 d2 typed; TK4 d4 typed";
    let ruled = json!({ "standing_rule": true });
    let supported = json!({ "reply_supported": true });
    let none = json!({});
    let facts = "TK1 d0 fact; TK2 d1 fact";
    for (row, fix, sources, kind, fields, wanted) in [
        (
            "a",
            PNPM,
            TWO,
            "convention",
            &none,
            "ready convention project",
        ),
        ("b", PNPM, TWO, "behavior", &none, "short behavior project"),
        (
            "c",
            PNPM,
            "TK1 d0 typed; TK2 d1 reply",
            "convention",
            &supported,
            "short convention project",
        ),
        (
            "c, as it was",
            PNPM,
            "TK1 d0 typed; TK2 d1 reply",
            "preference",
            &supported,
            READY,
        ),
        ("d", PLAN, four, "preference", &none, READY),
        (
            "d, as it was",
            PLAN,
            four,
            "behavior",
            &none,
            "ready behavior project",
        ),
        ("e", LOGS, TWO, "behavior", &none, "short behavior project"),
        ("f", PNPM, TWO, "aiFailure", &none, "failed"),
        ("g", PNPM, TWO, "pointer", &none, "failed"),
        ("h", BUILD, facts, "preference", &none, "failed"),
        ("i", BUILD, facts, "convention", &none, "failed"),
        ("i, typed", BUILD, TWO, "convention", &none, "failed"),
        (
            "j",
            PNPM,
            RULED,
            "behavior",
            &ruled,
            "ready behavior project stated",
        ),
        (
            "l",
            PNPM,
            "TK1 d0 typed +corrects",
            "convention",
            &none,
            "ready convention project",
        ),
        (
            "m",
            LOGS,
            "TK1 d0 typed +corrects",
            "behavior",
            &none,
            "short behavior project",
        ),
    ] {
        let one = in_form(cand(C1, &fix, sources));
        let memory = but(&memory(&fix), json!({ "kind": kind }));
        assert_eq!(both(row, &one, 5, &memory, fields), wanted, "{row}");
    }
}

/// The five words by which a message speaks of one project.
const HERE: [&str; 5] = [
    "this repo",
    "this repository",
    "this project",
    "this codebase",
    "this app",
];

#[test]
fn t33_a_text_with_too_wide_a_scope() {
    let users = |fix: &Fix| but(&memory(fix), json!({ "scope": "user" }));
    let hint = "TK1 d0 typed +rule +everywhere";
    let yes = json!({ "standing_rule": true, "everywhere": true });
    let no = json!({ "standing_rule": true });
    let of = |one: &Candidate, id: &str| {
        let own = json!({ "citations": cite(id, &source_in(case_of(one).text(), id)) });
        but(&yes, own)
    };
    let two = cand(C1, &PNPM, "TK1 d0 typed +rule; TK2 d1 typed +everywhere");
    let (first, second) = (of(&two, "s2"), of(&two, "s1"));
    let pasted = cand(C1, &PNPM, "TK1 d0 typed +rule; TK2 d1 pasted +everywhere");
    let paste = of(&pasted, "s2");
    let one = |fix: &Fix, sources: &str| in_form(cand(C1, fix, sources));
    for (row, one, fix, fields, wanted) in [
        (
            "a",
            one(&PNPM, RULED),
            PNPM,
            &no,
            "ready preference project stated",
        ),
        (
            "b",
            one(&PNPM, hint),
            PNPM,
            &no,
            "ready preference project stated",
        ),
        (
            "c",
            one(&PNPM, RULED),
            PNPM,
            &yes,
            "ready preference project stated",
        ),
        (
            "d",
            two.clone(),
            PNPM,
            &first,
            "ready preference project stated",
        ),
        (
            "d, citing the other",
            two,
            PNPM,
            &second,
            "ready preference user",
        ),
        (
            "e",
            one(&PNPM, hint),
            PNPM,
            &yes,
            "ready preference user stated",
        ),
        (
            "f",
            one(&PLAN, hint),
            PLAN,
            &yes,
            "ready behavior user stated",
        ),
        (
            "g",
            one(&LOGS, hint),
            LOGS,
            &yes,
            "ready convention project stated",
        ),
        ("h", pasted, PNPM, &paste, "failed"),
        (
            "an AI failure",
            one(&BUILD, "TK1 d0 fact; TK2 d1 fact +everywhere"),
            BUILD,
            &yes,
            "ready aiFailure project",
        ),
        (
            "a pointer",
            one(&GUIDE, "TK1 d0 typed; TK2 d1 typed +everywhere"),
            GUIDE,
            &yes,
            "ready pointer project",
        ),
    ] {
        assert_eq!(both(row, &one, 1, &users(&fix), fields), wanted, "{row}");
    }

    // The kind that is stored decides, whatever it was before (R14).
    let to = |kind: &str| but(&users(&PNPM), json!({ "kind": kind }));
    let logs = resting(
        one(&LOGS, hint),
        vec![saying(&LOGS, hint, "English in every log")],
    );
    let end = both("to a preference", &logs, 1, &to("preference"), &yes);
    assert_eq!(end, "ready preference user stated");
    let end = both(
        "to a convention",
        &one(&PNPM, hint),
        1,
        &to("convention"),
        &yes,
    );
    assert_eq!(end, "ready convention project stated");
    // An answer that asks for the project gets the project.
    let end = both("no user", &one(&PNPM, hint), 1, &memory(&PNPM), &yes);
    assert_eq!(end, "ready preference project stated");
}

/// Row i: whatever both readings say, words about one project never stand for all (US1).
#[test]
fn t33_i_words_about_one_project() {
    let users = but(&memory(&PNPM), json!({ "scope": "user" }));
    let yes = json!({ "standing_rule": true, "everywhere": true });
    let end = |text: &str, hints: &str| {
        let proof = saying(&PNPM, &format!("TK1 d0 typed +rule {hints}"), text);
        let one = resting(cand(C1, &PNPM, RULED), vec![proof]);
        both(text, &one, 0, &users, &yes)
    };
    let stays = "ready preference project stated";
    for hints in ["+everywhere", "+everywhere +remembered", "+remembered"] {
        for here in HERE {
            let capital = here.replacen('t', "T", 1);
            for text in [
                format!("In {here}, always use pnpm."),
                format!("Always use pnpm in {here}"),
                format!("{capital}'s rule is pnpm, everywhere."),
                format!("IN {}: PNPM.", here.to_uppercase()),
            ] {
                assert_eq!(end(&text, hints), stays, "{hints}: {text}");
            }
        }
        for text in [
            "Always use pnpm, everywhere.",
            "Do this in every project, repo and app.",
            "Use pnpm for this reporting tool and all others.",
        ] {
            assert_eq!(
                end(text, hints),
                "ready preference user stated",
                "{hints}: {text}"
            );
        }
    }
}

/// What speaks against the claim can be cited, but gives it nothing (R4).
#[test]
fn t33_a_source_against_it_carries_nothing() {
    let one = with(
        cand(C1, &PNPM, "TK1 d0 typed; TK2 d0 typed @15:00"),
        |one| {
            one.against = vec![said("TK3 d0 typed +rule +everywhere").proof(&NPM)];
        },
    );
    let users = but(&memory(&PNPM), json!({ "scope": "user" }));
    let own = [("s1", "No, use pnpm here."), ("x1", "npm is fine here")];
    let cited = own.map(|(id, quote)| json!({ "message": id, "quote": quote }));
    let all = json!({
        "standing_rule": true, "reply_supported": true, "everywhere": true, "citations": cited,
    });
    assert_eq!(both("beside a good one", &one, 0, &users, &all), READY);
    let alone = but(&all, json!({ "citations": [cited[1].clone()] }));
    assert_eq!(both("alone", &one, 0, &users, &alone), "failed");
}

#[test]
fn t39_a_standing_rule_needs_two_readings() {
    let rule = json!({ "standing_rule": true });
    let none = json!({});
    let of = |one: &Candidate, id: &str| {
        let own = json!({ "citations": cite(id, &source_in(case_of(one).text(), id)) });
        but(&rule, own)
    };
    let one = |fix: &Fix, sources: &str| in_form(cand(C1, fix, sources));
    let with_reply = one(&PNPM, "TK1 d0 typed +rule; TK2 d1 reply");
    let reply = of(&with_reply, "s2");
    let two = one(&PNPM, "TK1 d0 typed +rule; TK2 d1 typed");
    let (newer, older) = (of(&two, "s1"), of(&two, "s2"));
    let waits = "TK1 d0 typed m7 +rule +everywhere +remembered";
    let corrects = "TK1 d0 typed +corrects";
    for (row, one, fix, fields, wanted) in [
        (
            "a",
            one(&PNPM, RULED),
            PNPM,
            &none,
            "short preference project",
        ),
        (
            "b",
            one(&PNPM, "TK1 d0 typed; TK2 d1 reply"),
            PNPM,
            &rule,
            "short preference project",
        ),
        (
            "c",
            one(&PNPM, RULED),
            PNPM,
            &rule,
            "ready preference project stated",
        ),
        ("d", with_reply, PNPM, &reply, "short preference project"),
        ("e", two.clone(), PNPM, &newer, READY),
        (
            "e, citing the other",
            two,
            PNPM,
            &older,
            "ready preference project stated",
        ),
        (
            "f",
            one(&PNPM, waits),
            PNPM,
            &rule,
            "ready preference project stated",
        ),
        (
            "g",
            one(&PNPM, waits),
            PNPM,
            &none,
            "short preference project",
        ),
        ("h", one(&PNPM, TWO), PNPM, &rule, READY),
        (
            "j",
            one(&LOGS, RULED),
            LOGS,
            &rule,
            "ready convention project stated",
        ),
        ("k", one(&PNPM, corrects), PNPM, &none, READY),
        ("l", one(&PNPM, corrects), PNPM, &rule, READY),
        (
            "a behaviour",
            one(&PLAN, RULED),
            PLAN,
            &rule,
            "ready behavior project stated",
        ),
    ] {
        assert_eq!(both(row, &one, 1, &memory(&fix), fields), wanted, "{row}");
    }
}

/// Row i: a paste never makes a debate, and row g through the night: the item stays.
#[tokio::test(start_paused = true)]
async fn t39_a_paste_and_a_waiting_item() {
    let mut rig = Rig::new("d5t39");
    rig.put([put(&cand(C1, &PNPM, "TK1 d0 typed; TK2 d0 pasted +rule"))]);
    assert_eq!(rig.debates(0, &[]).await.calls(), 0, "i");

    for (row, fields, wanted) in [
        (
            "f",
            json!({ "standing_rule": true }),
            "ready preference project stated",
        ),
        ("g", json!({}), "short preference project"),
    ] {
        rig.clear();
        let item = rig.waits(W, PNPM.claim, "TK1 d0 m7", None);
        rig.put([item]);
        rig.sc.answer([A::Same]);
        rig.sc
            .answer(three(&memory(&PNPM), &says("accept", fields)));
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("GASV", wanted), "{row}");
        assert!(rig.item(W).is_some(), "{row}: it stays on the list");
    }
}

/// Which memories the user's typed words contradict, whatever the verdict (CF2).
#[tokio::test(start_paused = true)]
async fn t30_what_the_users_words_contradict() {
    let mut rig = Rig::new("d5t30c");
    let live_one = live("k3m9q2xa", &NPM);
    let texts = svapna_dream::grouping::Texts {
        title: "Use npm".to_owned(),
        summary: "The user wants npm.".to_owned(),
        open_when: "Installing.".to_owned(),
        body: "Use npm.".to_owned(),
    };
    let sources = "TK1 d0 typed; TK2 d0 typed @15:00; TK3 d0 reply @16:00";
    let quote = |id: &str| cite(id, "npm breaks the lock file.");
    for (row, verdict, cited, told) in [
        ("accept", "accept", quote("s1"), true),
        ("not yet", "not_yet", quote("s1"), true),
        ("reject", "reject", quote("s1"), true),
        ("a reply only", "not_yet", quote("s3"), false),
        ("nothing cited", "reject", json!([]), false),
        (
            "what is against it",
            "reject",
            cite("x1", "npm is fine here"),
            false,
        ),
    ] {
        rig.clear();
        rig.library.learned = vec![live_one.clone()];
        rig.texts = [("k3m9q2xa".to_owned(), texts.clone())].into();
        let one = with(cand(C1, &PNPM, sources), |one| {
            one.contradicts = ["k3m9q2xa".to_owned()].into();
            one.against = vec![said("TK4 d0 typed").proof(&NPM)];
        });
        rig.put([put(&one)]);
        let fields = json!({ "contradicts": ["m1"], "citations": cited });
        rig.sc.answer(three(&memory(&PNPM), &says(verdict, fields)));
        let out = rig.debates(0, &[]).await;
        let outcome = out.debated.outcomes.values().next().expect("an outcome");
        let got: Vec<&str> = outcome
            .contradicts
            .keys()
            .map(svapna_memory::NodeId::as_str)
            .collect();
        let wanted: &[&str] = if told { &["k3m9q2xa"] } else { &[] };
        assert_eq!(got, wanted, "{row}");
        if told {
            let places: Vec<_> = outcome.contradicts.values().flatten().collect();
            assert_eq!(places, [&said("TK2 d0 typed").proof(&PNPM).place], "{row}");
        }
        assert!(!matches!(outcome.came, Came::Again), "{row}");
    }
}
