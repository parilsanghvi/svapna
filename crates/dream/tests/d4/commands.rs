//! Commands that the user typed and commands that nobody did (T-D4-42, 43), and the words that D5 asks about.

use serde_json::json;
use svapna_dream::Origin;
use svapna_dream::reading::{Advice, Reason, reads_as_rule, signs_outside, stands_in, ticked};

use crate::talk::*;

const TYPED: &str = "Before you push, run `cargo test --workspace --locked` and nothing else. git push --force-with-lease is fine. Never run `npm publish`.";

#[test]
fn t42_commands_in_backticks() {
    let case = Case::from(
        Script::new()
            .says(&[("typed", TYPED), ("pasted", "Run `make deploy`.")])
            .agent("I ran `cargo clean`.")
            .typed("Use `just ci` too."),
    );
    let typed = ("m1a", "Before you push, run");
    let pasted = ("m1b", "Run `make deploy`.");
    let agent = ("m2", "I ran `cargo clean`.");
    let rows: [(&str, &str, Option<(&str, &str)>, bool); 13] = [
        (
            "a",
            "Run `cargo test --workspace --locked` before pushing.",
            None,
            true,
        ),
        (
            "b",
            "Run `cargo  test --workspace --locked` before pushing.",
            None,
            true,
        ),
        (
            "c",
            "Run `cargo test --workspace --release` before pushing.",
            None,
            false,
        ),
        (
            "d",
            "Run `Cargo test --workspace --locked` before pushing.",
            None,
            false,
        ),
        (
            "e",
            "Run `make deploy` before pushing.",
            Some(pasted),
            false,
        ),
        ("f", "Run `cargo clean` before pushing.", Some(agent), false),
        ("g", "Run `just ci` before pushing.", None, false),
        ("h", "Push with `git push --force`.", None, false),
        ("i", "Push with `git push --force-with-lease`.", None, true),
        ("j", "Run `npm publish` after a merge.", None, true),
        (
            "k",
            "Run `cargo test --workspace` before pushing.",
            None,
            true,
        ),
        (
            "l",
            "Run `cargo test --workspace --locked before pushing.",
            None,
            false,
        ),
        ("m", "Run `` before pushing.", None, false),
    ];
    for (row, claim, more, is_kept) in rows {
        let cites: Vec<_> = [typed].into_iter().chain(more).collect();
        let got = case
            .one(obs("convention", claim, &cites))
            .map(|kept| kept.claim);
        let want = if is_kept {
            Ok(Some(claim.to_owned()))
        } else {
            Err(Reason::Command)
        };
        assert_eq!(got, want, "{row}");
    }
    let when = json!({ "applies_when": "When `make deploy` fails." });
    let n = with(obs("convention", "Test first.", &[typed]), when);
    assert_eq!(case.one(n), Err(Reason::Command), "n");
    let j = case.one(obs(
        "convention",
        "Run `npm publish` after a merge.",
        &[typed],
    ));
    let snippet: String = j.expect("j").citations[0].snippet.texts().collect();
    assert!(snippet.contains("Never run `npm publish`"), "j");
}

#[test]
fn t42_only_what_was_typed_of_their_own_accord() {
    let test = "Run `cargo test` first.";
    let case = Case::from(Script::new().agent(AQ).typed("yes, run `cargo test`"));
    let reply = [("m2", "yes, run `cargo test`")];
    let plain = case.one(obs("preference", "Run the tests first.", &reply));
    assert_eq!(origins(&plain.expect("kept")), [Origin::Reply]);
    let got = case.one(obs("preference", test, &reply));
    assert_eq!(got, Err(Reason::Command), "a reply");

    let ended = Ended::failing(&[("npm test", 2)]);
    let case = Case::from(Script::new().typed("Go on, please.").ended(ended));
    let failed = |claim: &str| case.one(obs("aiFailure", claim, &[("f1", "gate runs: 1;")]));
    assert!(failed("The tests failed twice.").is_ok());
    assert_eq!(failed("Ran `npm test` twice."), Err(Reason::Command));

    let case = Case::from(Script::new().typed("The steps are in docs/setup.md now."))
        .on_main(&["docs/setup.md"]);
    let when = |text: &str| {
        let one = obs("pointer", "x", &[("m1", "The steps are in")]);
        let fields = json!({ "path": "docs/setup.md", "applies_when": text });
        case.one(with(one, fields)).map(|_| ())
    };
    assert_eq!(when("When `docs/setup.md` is out of date."), Ok(()));
    assert_eq!(
        when("When `docs/other.md` is out of date."),
        Err(Reason::Command)
    );

    let long = format!(
        "Take care now. {} run `cargo test` {}",
        fill('a', 3_500),
        fill('b', 3_500)
    );
    let case = Case::from(Script::new().typed(&long));
    assert!(!case.text().contains("cargo test"));
    let left_out = case.one(obs("convention", test, &[("m1", "Take care now.")]));
    assert!(
        left_out.is_ok(),
        "typed, though it wasn't sent: {left_out:?}"
    );
}

#[test]
fn t43_command_signs_outside_backticks() {
    let dropped = [
        "Run cargo test --workspace first.",
        "Build && test first.",
        "Build || stop.",
        "Use tabs; never spaces.",
        "Set it to $(date).",
        "Send the log | to the user.",
        "Write the log > out.txt.",
        "Read it < in.txt.",
        "Run the tests (-v).",
        "Use pnpm - not npm.",
    ];
    let kept = [
        "Run the well-known checks first.",
        "Build and test first.",
        "Publish with npm publish after a merge.",
        "Use tabs, never spaces.",
        "Prices are in $ or (rarely) in euros.",
        "Use pnpm \u{2013} not npm.",
        "Run `cargo test --workspace --locked` first.",
        "Keep R&D notes in English.",
    ];
    let case = Case::from(Script::new().typed(TYPED));
    let cited = [("m1", "Before you push, run")];
    for (list, want) in [(&dropped[..], Err(Reason::Command)), (&kept[..], Ok(()))] {
        for text in list {
            let claim = case.one(obs("convention", text, &cited)).map(|_| ());
            assert_eq!(claim, want, "{text}");
            let when = json!({ "applies_when": text });
            let one = with(obs("convention", "Take care.", &cited), when);
            assert_eq!(case.one(one).map(|_| ()), want, "{text}");
            // The same functions as D5 will call.
            let is_sign = signs_outside(text);
            assert_eq!(is_sign, want.is_err(), "{text}");
            let commands = ticked(text).expect("closed backticks");
            assert!(
                commands.iter().all(|command| stands_in(command, TYPED)),
                "{text}"
            );
        }
    }
}

#[test]
fn d5_words_of_advice() {
    let both = [
        "ALWAYS before a task.",
        "It must be first.",
        "It should be first.",
        "Never skip it.",
        "Don't skip it.",
        "Don\u{2019}t skip it.",
    ];
    for text in both {
        for advice in [Advice::Hint, Advice::Failure] {
            assert!(reads_as_rule(text, advice), "{text}, {advice:?}");
        }
    }
    for text in ["Make sure it is there.", "Do not skip it."] {
        assert!(reads_as_rule(text, Advice::Failure), "{text}");
        assert!(!reads_as_rule(text, Advice::Hint), "{text}");
    }
    let run = "The first run failed.";
    assert!(reads_as_rule(run, Advice::Hint) && !reads_as_rule(run, Advice::Failure));
    for text in [
        "It was running on a mustard page.",
        "Nevertheless it failed.",
    ] {
        for advice in [Advice::Hint, Advice::Failure] {
            assert!(!reads_as_rule(text, advice), "{text}, {advice:?}");
        }
    }
}
