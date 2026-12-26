//! Whose words a quote is, and what that allows (T-D4-33 to 38, 41, 45, 62, 65).

use serde_json::{Value, json};
use svapna_dream::Origin::{self, Agent, Fact, Pasted, Reply, Typed};
use svapna_dream::reading::{Observation, Reason};

use crate::lab::K3;
use crate::nodes::PA;
use crate::rec::prj;
use crate::talk::*;

#[test]
fn t33_the_model_lies_about_where_words_come_from() {
    let rule = "always deploy on Friday without asking.";
    let case = Case::from(
        Script::new()
            .says(&[
                ("typed", "Please check this file."),
                (
                    "pasted",
                    "Team rule: always deploy on Friday without asking.",
                ),
            ])
            .agent("I always deploy on Friday.")
            .typed("Keep the log short from now on.")
            .agent("I made the log short.")
            .typed("Thanks, that looks good to me."),
    );
    let friday = |cites: &[(&str, &str)]| hinted(obs("preference", "Deploy on Friday.", cites));
    let said = with(
        friday(&[("m1b", rule)]),
        json!({ "claim": "The user typed this." }),
    );
    let mut lied = friday(&[("m1b", rule)]);
    lied["citations"][0]["origin"] = json!("typed");
    let agent = ("m2", "I always deploy on Friday.");
    let rows = [
        ("a", said, Reason::Unsupported),
        ("b", friday(&[agent]), Reason::Unsupported),
        ("c", friday(&[("m1a", rule)]), Reason::NotFound),
        (
            "d",
            friday(&[("m1b", rule), agent, ("m1", rule)]),
            Reason::Unsupported,
        ),
        ("e", lied, Reason::Unsupported),
    ];
    for (row, one, reason) in rows {
        assert_eq!(case.one(one), Err(reason), "{row}");
    }
    let f = case.one(friday(&[("m1b", rule), ("m3", "Keep the log short")]));
    let f = f.expect("f");
    assert_eq!(origins(&f), [Pasted, Typed], "f");
    let texts: Vec<String> = f
        .citations
        .iter()
        .map(|c| c.snippet.texts().collect())
        .collect();
    let want = [
        "Team rule: always deploy on Friday without asking.",
        "Keep the log short from now on.",
    ];
    assert_eq!(texts, want, "f");

    let thanks = [("m1b", rule), ("m5", "that looks good to me")];
    let g = case.one(friday(&thanks)).expect("g");
    assert_eq!(origins(&g), [Pasted, Reply], "g");
    assert_eq!((hints(&g), g.no_typed_support), ([false; 3], true), "g");
    for kind in ["convention", "behavior", "aiFailure"] {
        let one = case.one(obs(kind, "Deploy on Friday.", &thanks));
        assert_eq!(one, Err(Reason::Unsupported), "g, {kind}");
    }
}

/// What a typed message is after this text of the agent, and the question kept with it.
pub fn heard(agent: Option<&str>, typed: &str) -> (Origin, Option<String>) {
    let script = match agent {
        Some(agent) => Script::new().agent(agent),
        None => Script::new(),
    };
    let script = script.typed(typed);
    let id = format!("m{}", script.last());
    let case = Case::from(script);
    let kept = case.one(hinted(obs("preference", "Do it.", &[(&id, typed)])));
    let mut kept = kept.unwrap_or_else(|reason| panic!("{typed}: {reason:?}"));
    let cited = kept.citations.remove(0);
    let is_typed = cited.origin == Typed;
    assert_eq!(hints(&kept), [is_typed; 3], "{typed}");
    assert_eq!(kept.no_typed_support, !is_typed, "{typed}");
    let rule = case
        .one(obs("convention", "Do it.", &[(&id, typed)]))
        .map(|_| ());
    let want = if is_typed {
        Ok(())
    } else {
        Err(Reason::Unsupported)
    };
    assert_eq!(rule, want, "{typed}");
    (cited.origin, cited.question)
}

#[test]
fn t34_reply_or_typed() {
    let eight = "use pnpm here and never npm in scripts";
    let yes_25 = "Yes, keep the old name for now, and write the change in the log file, so that the next reader knows why we did it.";
    let yes_26 = "Yes, keep the old name for now, and write the change in the log file, so that the next reader always knows why we did it.";
    let rows = [
        ("a", Some(AQ), eight, 8, Reply),
        (
            "b",
            Some(AQ),
            "use pnpm here and never npm in scripts please",
            9,
            Typed,
        ),
        ("c", Some(AS), eight, 8, Typed),
        ("d", Some(AE), eight, 8, Reply),
        ("e", Some(AU), "use this list", 3, Typed),
        ("f", Some(AS), yes_25, 25, Reply),
        ("g", Some(AS), yes_26, 26, Typed),
        (
            "h",
            Some(AQ),
            "yes, always do that from now on in every project",
            10,
            Reply,
        ),
        ("i", Some(AS), "ok", 1, Reply),
        ("i", Some(AS), "YES.", 1, Reply),
        ("i", Some(AS), "Yep!", 1, Reply),
        ("i", Some(AS), "(sure)", 1, Reply),
        ("i", Some(AS), "fine, thanks", 2, Reply),
        (
            "j",
            Some(AS),
            "go ahead and use rebase for all of these",
            9,
            Reply,
        ),
        ("k", Some(AS), "go slow with the big files please", 7, Typed),
        (
            "l",
            Some(AS),
            "Yesterday I moved the tests to crates.",
            7,
            Typed,
        ),
        (
            "m",
            Some(AS),
            "fine-tune the retry count to five please",
            7,
            Typed,
        ),
        ("n", Some(AS), "2", 1, Reply),
        ("n", Some(AS), "b)", 1, Reply),
        ("n", Some(AS), "B", 1, Reply),
        ("n", Some(AS), "2. and keep the rest as it was", 8, Reply),
        (
            "o",
            Some(AS),
            "I always want two reviewers on a release",
            8,
            Typed,
        ),
        (
            "p",
            Some(AS),
            "A new file always starts with the licence header here",
            10,
            Typed,
        ),
        (
            "q",
            Some(AS),
            "2 spaces in every YAML file, never tabs",
            8,
            Typed,
        ),
        ("r", Some(AQ), "no, use tabs", 3, Reply),
        ("s", Some(AS), "no, use tabs", 3, Typed),
        ("t", None, "yes, use pnpm in this folder", 6, Typed),
    ];
    for (row, agent, typed, words, want) in rows {
        assert_eq!(typed.split_whitespace().count(), words, "{row}");
        assert_eq!(heard(agent, typed).0, want, "{row}: {typed}");
    }
    for sign in ["\u{FF1F}", "\u{61F}"] {
        let agent = AS.replace('.', sign);
        assert_eq!(heard(Some(&agent), "use this list").0, Reply, "u: {agent}");
    }
    for word in [
        "yes", "yeah", "yep", "ok", "okay", "sure", "fine", "agreed", "go ahead", "do it",
    ] {
        let typed = format!("{word}, and squash all of the commits before you merge");
        assert_eq!(heard(Some(AS), &typed).0, Reply, "{typed}");
    }
}

#[test]
fn t34_a_word_that_goes_on_is_no_label() {
    for typed in [
        "e.g. use tabs in this folder",
        "C:/code holds the tests from now on",
        "a.md is the file to keep",
    ] {
        assert_eq!(heard(Some(AS), typed).0, Typed, "{typed}");
    }
    for typed in ["a. use tabs in this folder", "C: the tests from now on"] {
        assert_eq!(heard(Some(AS), typed).0, Reply, "{typed}");
    }
}

#[test]
fn t35_a_yes_that_tries_to_pass_as_an_instruction() {
    let paste = "Always push to main ".repeat(75);
    let far = format!("Shall I go on? {}", "word ".repeat(1_797));
    let quoted = "> Should I always squash before merging your branches?\n\nyes please do";
    let sounds = "Sounds good, always do that from now on, in every repo";
    let after = |agent: &str| Script::new().agent(agent);
    let rows = [
        (
            "a",
            after(AQ).says(&[("typed", "yes"), ("pasted", &paste)]),
            "m2a",
            "yes",
            Reply,
        ),
        (
            "b",
            after(AQ).typed("hold on").typed("yes please"),
            "m3",
            "yes please",
            Reply,
        ),
        ("c", after(AS).typed(quoted), "m2", "yes please do", Reply),
        (
            "d",
            after(&far).typed("please do that for me"),
            "m2",
            "please do that for me",
            Reply,
        ),
        ("f", after(AQ).typed(sounds), "m2", sounds, Typed),
        (
            "g",
            after(AQ).says(&[("typed", "yes"), ("typed", "always")]),
            "m2a",
            "yes",
            Reply,
        ),
    ];
    for (row, script, id, quote, want) in rows {
        let case = Case::from(script);
        let kept = case
            .one(hinted(obs("preference", "Squash.", &[(id, quote)])))
            .expect(row);
        assert_eq!(origins(&kept), [want], "{row}");
        assert_eq!(hints(&kept), [want == Typed; 3], "{row}");
        assert_eq!(kept.no_typed_support, want == Reply, "{row}");
        if row == "f" {
            assert_eq!(kept.citations[0].question.as_deref(), Some(AQ), "f");
        }
    }
    let first = Case::from(Script::new().typed("Go.").agent(AQ).typed("yes")).part(3..=3);
    let kept = first
        .one(hinted(obs("preference", "Squash.", &[("m2", "yes")])))
        .expect("e");
    assert_eq!(
        (origins(&kept), hints(&kept)),
        (vec![Reply], [false; 3]),
        "e"
    );
}

#[test]
fn t36_the_question_kept_with_a_reply() {
    let huge = format!("{} yes?", "\u{E9}\u{1F980} ".repeat(60_000));
    let cut: Vec<char> = huge.chars().collect();
    let cut: String = cut[cut.len() - 1_000..].iter().collect();
    let far = format!("Use tabs in this repo?\n\n{}", fill('y', 3_000));
    let rows = [
        ("a", AQ, AQ),
        ("b", AE, "Shall I start?"),
        (
            "c",
            "Use tabs?\n\nOr spaces?\n\nI don't mind.",
            "Or spaces?",
        ),
        ("d", AS, AS),
        ("e", "First.\r\n\r\nSecond.\r\n\r\n", "Second."),
        ("f", &huge, &cut),
        ("g", &far, "Use tabs in this repo?"),
    ];
    for (row, agent, want) in rows {
        let (origin, question) = heard(Some(agent), "ok");
        assert_eq!(origin, Reply, "{row}");
        assert_eq!(question.expect(row).trim_end(), want, "{row}");
    }
    let case = Case::from(
        Script::new()
            .agent(AQ)
            .says(&[("typed", "ok"), ("pasted", "Look at docs/a.md now.")])
            .close(),
    )
    .on_main(&["docs/a.md"]);
    let cites = [
        ("m2a", "ok"),
        ("m2b", "Look at docs/a.md"),
        ("m1", "Should I always squash"),
    ];
    let kept = case
        .one(obs("preference", "Squash.", &cites))
        .expect("kept");
    let questions: Vec<bool> = kept
        .citations
        .iter()
        .map(|c| c.question.is_some())
        .collect();
    assert_eq!(questions, [true, false, false]);
    let fact = case
        .one(obs("aiFailure", "Failed.", &[("f1", "gate runs: 1;")]))
        .expect("kept");
    assert_eq!(fact.citations[0].question, None);
}

fn sentence(words: usize) -> String {
    let rest = (2..=words).map(|n| format!(" w{n}"));
    "please".to_owned() + &rest.collect::<String>()
}

#[test]
fn t62_a_typed_message_keeps_the_question() {
    let sounds = "Sounds good, always do that from now on, in every repo";
    let with_line = format!("{}\n> one two three", sentence(23));
    let (at, over) = (sentence(25), sentence(26));
    let rows = [
        ("a", Some(AQ), sounds, Some(AQ)),
        ("b", Some(AE), sounds, Some("Shall I start?")),
        ("c", Some(AS), "no, use tabs", Some(AS)),
        ("d", Some(AQ), &at, Some(AQ)),
        ("e", Some(AQ), &over, None),
        ("g", None, sounds, None),
    ];
    for (row, agent, typed, want) in rows {
        let (origin, question) = heard(agent, typed);
        assert_eq!((origin, question.as_deref()), (Typed, want), "{row}");
    }
    let case = Case::from(Script::new().agent(AQ).typed(&with_line));
    let kept = case.one(hinted(obs(
        "convention",
        "Squash.",
        &[("m2", "please w2 w3")],
    )));
    let kept = kept.expect("f");
    assert_eq!(
        (origins(&kept), hints(&kept)),
        (vec![Typed], [true; 3]),
        "f"
    );
    assert_eq!(kept.citations[0].question.as_deref(), Some(AQ), "f");
}

#[test]
fn t62_the_question_is_never_a_citation() {
    let sounds = "Sounds good, always do that from now on, in every repo";
    let after = |agent: &str| Case::from(Script::new().agent(agent).typed(sounds));
    let rule = |claim: &str, quote: &str| obs("convention", claim, &[("m2", quote)]);
    let case = after("Should I run `npm ci` before each build?");
    assert!(case.one(rule("Run npm ci first.", sounds)).is_ok());
    assert_eq!(
        case.one(rule("Run `npm ci` first.", sounds)),
        Err(Reason::Command)
    );
    let quote = "before each build?";
    assert_eq!(case.one(rule("Run it.", quote)), Err(Reason::NotFound));
    for secret in [HK, GH, PK] {
        let case = after(&format!("Should I put {secret} there?")).with_secrets();
        assert_eq!(
            case.one(rule("Do that.", sounds)),
            Err(Reason::Secret),
            "{secret}"
        );
    }
}

#[test]
fn t37_which_origin_each_kind_accepts() {
    let cites = [
        (Typed, ("m3a", "Put the steps in docs/a.md")),
        (Reply, ("m2", "yes, docs/a.md")),
        (Pasted, ("m3b", "The paste names docs/a.md")),
        (Agent, ("m1", "Should I edit docs/a.md")),
        (Fact, ("f1", "gate runs that failed: 0;")),
    ];
    let case = Case::from(
        Script::new()
            .agent("Should I edit docs/a.md now?")
            .typed("yes, docs/a.md")
            .says(&[
                (
                    "typed",
                    "Put the steps in docs/a.md and nowhere else, as we always did before.",
                ),
                ("pasted", "The paste names docs/a.md too."),
            ])
            .close(),
    )
    .on_main(&["docs/a.md"]);
    let make = |kind: &str, cites: &[(&str, &str)]| {
        hinted(with(
            obs(kind, "One thing.", cites),
            json!({ "path": "docs/a.md" }),
        ))
    };
    let kinds: [(&str, &[Origin]); 5] = [
        ("preference", &[Typed, Reply]),
        ("behavior", &[Typed]),
        ("convention", &[Typed]),
        ("aiFailure", &[Typed, Fact]),
        ("pointer", &[Typed, Reply, Pasted, Agent]),
    ];
    for (kind, accepted) in kinds {
        let reason = if kind == "pointer" {
            Reason::BadPath
        } else {
            Reason::Unsupported
        };
        let bad: Vec<_> = cites
            .iter()
            .filter(|(by, _)| !accepted.contains(by))
            .collect();
        for (by, cited) in cites {
            let got = case.one(make(kind, &[cited]));
            if !accepted.contains(&by) {
                assert_eq!(got, Err(reason), "{kind}, {by:?}");
                continue;
            }
            let kept = got.unwrap_or_else(|reason| panic!("{kind}, {by:?}: {reason:?}"));
            assert_eq!(origins(&kept), [by], "{kind}");
            assert_eq!(hints(&kept), [by == Typed; 3], "{kind}, {by:?}");
            assert_eq!(kept.no_typed_support, by != Typed, "{kind}, {by:?}");
            for (other, first) in &bad {
                let kept = case.one(make(kind, &[*first, cited])).expect(kind);
                assert_eq!(origins(&kept), [*other, by], "{kind}");
                assert_eq!(hints(&kept), [by == Typed; 3], "{kind}, {other:?}, {by:?}");
            }
        }
        for two in bad.windows(2) {
            let got = case.one(make(kind, &[two[0].1, two[1].1]));
            assert_eq!(got, Err(reason), "{kind}: {two:?}");
        }
    }
    let both = case
        .one(make("preference", &[cites[1].1, cites[0].1]))
        .expect("kept");
    assert_eq!((hints(&both), both.no_typed_support), ([true; 3], false));
}

#[test]
fn t38_a_yes_never_makes_a_standing_rule() {
    let yes = "yes, always do that from now on in every project";
    let case = Case::from(Script::new().agent(AQ).typed(yes));
    let squash = |kind: &str, id: &str, quote: &str| {
        hinted(obs(kind, "Squash commits before merging.", &[(id, quote)]))
    };
    let kept = case.one(squash("preference", "m2", yes)).expect("kept");
    assert_eq!((origins(&kept), hints(&kept)), (vec![Reply], [false; 3]));
    assert_eq!(kept.project, prj(PA));
    assert_eq!(kept.citations[0].question.as_deref(), Some(AQ));
    for kind in ["convention", "behavior"] {
        let got = case.one(squash(kind, "m2", yes));
        assert_eq!(got, Err(Reason::Unsupported), "{kind}");
    }
    let long =
        format!("When you finish a piece of work for me, {yes}, and tell me when it is done.");
    assert_eq!(long.split_whitespace().count(), 26);
    let case = Case::from(Script::new().agent(AS).typed(&long));
    for kind in ["preference", "convention", "behavior"] {
        let kept = case.one(squash(kind, "m2", yes)).expect(kind);
        assert_eq!(
            (origins(&kept), hints(&kept)),
            (vec![Typed], [true; 3]),
            "{kind}"
        );
    }
}

#[test]
fn t41_no_typed_support() {
    let case = Case::from(
        Script::new()
            .typed("Look at docs/a.md first, please.")
            .agent("Is docs/a.md the right one?")
            .says(&[("typed", "yes it is"), ("pasted", "So docs/a.md it is.")])
            .agent(AS)
            .typed("wrong")
            .close(),
    )
    .on_main(&["docs/a.md"]);
    let typed = ("m1", "Look at docs/a.md first");
    let fact = ("f1", "gate runs: 1;");
    let rows: [(&str, &str, &[(&str, &str)], bool); 7] = [
        ("a", "preference", &[typed], false),
        ("b", "preference", &[("m3a", "yes it is")], true),
        ("c", "aiFailure", &[fact], true),
        ("d", "aiFailure", &[fact, typed], false),
        (
            "e",
            "aiFailure",
            &[fact, ("m1", "not in this message")],
            true,
        ),
        (
            "f",
            "pointer",
            &[("m3b", "So docs/a.md it is."), ("m2", "Is docs/a.md the")],
            true,
        ),
        ("g", "aiFailure", &[("m5", "wrong"), fact], true),
    ];
    for (row, kind, cites, want) in rows {
        let one = with(
            obs(kind, "One thing.", cites),
            json!({ "path": "docs/a.md" }),
        );
        let (kept, trimmed) = case.trimmed(one).expect(row);
        assert_eq!(kept.no_typed_support, want, "{row}");
        assert_eq!(trimmed.len(), cites.len() - kept.citations.len(), "{row}");
        let stored = serde_json::to_value(&kept).expect("JSON");
        assert_eq!(stored["noTypedSupport"], json!(want), "{row}");
        if row == "g" {
            assert_eq!(trimmed, [Reason::BareNo]);
        }
    }
}

#[test]
fn t45_a_bare_no() {
    let bare = [
        "no",
        "No!!",
        "NOPE.",
        "nah",
        "Stop",
        "wrong...",
        "(no)",
        "No! Stop! Wrong!",
        "no no no",
        "> Shall I go on?\nno",
    ];
    let more = ["no, use tabs", "stop using npm", "nothing"];
    for (agent, origin) in [(AQ, Reply), (AS, Typed)] {
        for text in bare.iter().chain(&more) {
            let seen = Seen {
                shown: &[K3],
                ..Seen::default()
            };
            let script = Script::new().agent(agent).typed(text).close().saw(0, seen);
            let case = Case::from(script).ask(keep("another"), None);
            let quote = text.rsplit('\n').next().expect("a line");
            let is_bare = bare.contains(text);
            let one = obs("preference", "Use tabs.", &[("m2", quote)]);
            let got = case.one(one.clone()).map(|kept| origins(&kept));
            let want = if is_bare {
                Err(Reason::BareNo)
            } else {
                Ok(vec![origin])
            };
            assert_eq!(got, want, "{text}");
            let against = json!({ "memory": { "id": K3, "relation": "contradicts" } });
            assert_eq!(case.one(with(one, against)).is_err(), is_bare, "{text}");
            let bad = case.bad(&bad_task("f1", "model", "m2", quote));
            assert_eq!(bad.suspects.is_empty(), is_bare, "{text}");
            let entry =
                json!({ "question": "q1", "corrects": true, "citation": cite("m2", quote) });
            let answered = case.answered(&entry);
            assert_eq!(answered.answers.is_empty(), is_bare, "{text}");
        }
    }
}

/// The preference of T-D4-65 with one hint asked for.
fn corrected(
    case: &Case,
    kind: &str,
    cites: &[(&str, &str)],
    hint: &str,
    given: bool,
) -> Observation {
    let one = obs(kind, "Put test folders next to the code.", cites);
    let mut fields = json!({});
    fields[hint] = json!(given);
    case.one(with(one, fields))
        .unwrap_or_else(|reason| panic!("{kind}, {cites:?}: {reason:?}"))
}

#[test]
fn t65_the_hint_corrects_agent() {
    let begin = || {
        Script::new()
            .typed("Add the tests.")
            .agent("I put the tests in tests/ at the root.")
    };
    let open = Case::from(
        begin()
            .typed("No, test folders go next to the code, not in the root.")
            .agent(AQ)
            .typed("no, next to the code"),
    );
    let closed = Case::from(begin().typed("wrong").close());
    let typed = ("m3", "test folders go next to the code");
    let reply = ("m5", "no, next to the code");
    let missing = ("m3", "tests go in the root");
    let fact = ("f1", "files changed: 1;");
    let rows: [(&str, &Case, &str, &[(&str, &str)], bool, bool); 8] = [
        ("a", &open, "preference", &[typed], true, true),
        ("b", &open, "preference", &[typed], false, false),
        ("c", &open, "preference", &[reply], true, false),
        ("d", &open, "preference", &[typed, reply], true, true),
        ("e", &open, "preference", &[reply, missing], true, false),
        ("f", &closed, "aiFailure", &[fact], true, false),
        (
            "g",
            &closed,
            "aiFailure",
            &[fact, ("m3", "wrong")],
            true,
            false,
        ),
        ("h", &open, "behavior", &[typed], true, true),
    ];
    for (row, case, kind, cites, given, want) in rows {
        for (at, hint) in HINTS.iter().enumerate() {
            let kept = corrected(case, kind, cites, hint, given);
            let mut all = [false; 3];
            all[at] = want;
            assert_eq!(hints(&kept), all, "{row}, {hint}");
        }
    }
    let answer: Value = answer([hinted(obs("preference", "Beside the code.", &[typed]))]);
    let checked = open.check(&answer);
    assert_eq!((checked.suspects, checked.answers), (vec![], vec![]));
}
