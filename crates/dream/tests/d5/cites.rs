//! The words that a verdict rests on (T-D5-35).

use serde_json::{Value, json};
use svapna_dream::grouping::{Candidate, Quoted};
use svapna_dream::reading::{Excerpt, Piece};

use crate::cast::*;
use crate::rig::*;
use crate::say::*;

const FIRST: &str =
    "No, use pnpm here. npm breaks the lock file.\n> an older line of somebody else";
const CUT: [&str; 2] = [
    "always pnpm for every install",
    "and never npm in here again",
];

/// `two` with a paste, an agent's text, a reply and what speaks against them; s1 is the cut one.
fn two() -> Candidate {
    let mut cut = said("TK2 d1 typed").proof(&PNPM);
    let [start, last] = CUT.map(|text| Piece::Text(text.to_owned()));
    cut.words = Some(Quoted {
        snippet: Excerpt(vec![start, Piece::LeftOut(900), last]),
        question: Some("Shall I use pnpm from now on?".to_owned()),
    });
    let proofs = vec![
        cut,
        saying(&PNPM, "TK1 d0 typed", FIRST),
        saying(&PNPM, "TK5 d4 reply", "yes pnpm it is"),
        saying(&PNPM, "TK3 d3 pasted", "the readme says pnpm only"),
        saying(&PNPM, "TK4 d2 agent", "I used pnpm for the install"),
    ];
    with(resting(cand(C1, &PNPM, TWO), proofs), |one| {
        one.against = vec![saying(&NPM, "TK6 d1 typed", "npm is fine here for now")];
    })
}

/// This many words from the start of a message of 45.
fn words(count: usize) -> String {
    let all: Vec<String> = (1..=count).map(|n| format!("word{n}")).collect();
    all.join(" ")
}

/// `two` typed sources, the newer of which has 45 words.
fn long() -> Candidate {
    let proofs = vec![
        saying(&PNPM, "TK2 d1 typed", &words(45)),
        saying(&PNPM, "TK1 d0 typed", FIRST),
    ];
    resting(cand(C1, &PNPM, TWO), proofs)
}

fn plan() -> Candidate {
    let typed = "TK1 d0 typed; TK2 d1 typed; TK3 d2 typed; TK4 d4 typed";
    let mut one = cand(C1, &PLAN, typed);
    one.proofs
        .push(saying(&PLAN, "TK5 d4 reply", "yes the plan first"));
    one
}

/// Two facts lines of svapna's own form.
fn failures() -> Candidate {
    in_form(cand(C1, &BUILD, "TK1 d0 fact; TK2 d1 fact"))
}

const READY: &str = "ready preference project";
/// Two bad answers: no verdict.
const AGAIN: &str = "asked again";

#[tokio::test(start_paused = true)]
async fn t35_each_citation() {
    let mut rig = Rig::new("d5t35");
    let list = |all: &[(&str, &str)]| -> Value {
        let all = all
            .iter()
            .map(|(id, quote)| json!({ "message": id, "quote": quote }));
        all.collect()
    };
    let one = |id: &str, quote: &str| cite(id, quote);
    let good = ("s2", "npm breaks the lock file.");
    let rows = vec![
        ("a", two(), PNPM, one("s2", "No, use pnpm here."), READY),
        (
            "a, a whole short one",
            failures(),
            BUILD,
            one("s1", "gate runs that failed: 2"),
            "ready aiFailure project",
        ),
        ("b", two(), PNPM, one("s2", "No,  use\npnpm\there."), READY),
        ("c", two(), PNPM, one("s2", "no, use pnpm here."), AGAIN),
        (
            "d",
            two(),
            PNPM,
            one("s2", "always use pnpm everywhere"),
            AGAIN,
        ),
        (
            "e",
            two(),
            PNPM,
            one("s1", "npm breaks the lock file."),
            AGAIN,
        ),
        (
            "f",
            two(),
            PNPM,
            one("s2", "an older line of somebody else"),
            AGAIN,
        ),
        (
            "f, over the line's end",
            two(),
            PNPM,
            one("s2", "lock file. > an older line"),
            AGAIN,
        ),
        ("g", two(), PNPM, one("s1", "characters left out"), AGAIN),
        (
            "g, over the gap",
            two(),
            PNPM,
            one("s1", "for every install and never npm"),
            AGAIN,
        ),
        ("h, 2 words", two(), PNPM, one("s2", "use pnpm"), AGAIN),
        (
            "h, inside a word",
            two(),
            PNPM,
            one("s2", "pm breaks the lock file."),
            AGAIN,
        ),
        (
            "h, and its end",
            two(),
            PNPM,
            one("s2", "npm breaks the lo"),
            AGAIN,
        ),
        ("h, 40 words", long(), PNPM, one("s1", &words(40)), READY),
        ("h, 41 words", long(), PNPM, one("s1", &words(41)), AGAIN),
        ("h, all 45", long(), PNPM, one("s1", &words(45)), AGAIN),
        (
            "i",
            two(),
            PNPM,
            list(&[good, ("s2", "words that nobody ever said")]),
            AGAIN,
        ),
        (
            "i, another id",
            two(),
            PNPM,
            list(&[good, ("m1", good.1)]),
            AGAIN,
        ),
        (
            "j",
            failures(),
            BUILD,
            one("s1", "tsc --noEmit -p app"),
            AGAIN,
        ),
        (
            "k",
            two(),
            PNPM,
            one("s4", "the readme says pnpm"),
            "failed",
        ),
        ("l", two(), PNPM, one("s5", "I used pnpm for the"), "failed"),
        (
            "l, a question",
            two(),
            PNPM,
            one("s1", "Shall I use pnpm"),
            "failed",
        ),
        ("m", two(), PNPM, json!([]), "failed"),
        ("n", plan(), PLAN, one("s5", "yes the plan first"), "failed"),
        (
            "n, typed",
            plan(),
            PLAN,
            one("s1", "show me the plan first"),
            "ready behavior project",
        ),
        (
            "o",
            two(),
            PNPM,
            list(&[("s4", "the readme says pnpm"), good]),
            READY,
        ),
        (
            "p",
            failures(),
            BUILD,
            one("s2", "gate runs that failed: 2"),
            "ready aiFailure project",
        ),
        (
            "q",
            two(),
            PNPM,
            one("s3", "yes pnpm it is"),
            "short preference project",
        ),
        ("r", two(), PNPM, one("x1", "npm is fine here"), "failed"),
    ];
    let mut differ = Vec::new();
    for (row, candidate, fix, cited, wanted) in rows {
        for verdict in ["accept", "not_yet", "reject"] {
            rig.clear();
            rig.put([put(&candidate)]);
            let answer = says(verdict, json!({ "citations": cited }));
            let is_bad = wanted == AGAIN;
            let mut answers = three(&memory(&fix), &answer);
            if is_bad {
                answers[2] = A::BadRole(answer.clone());
            }
            rig.sc.answer(answers);
            let mut spare = 0;
            if is_bad {
                rig.sc.maybe(A::BadRole(answer));
                spare = 1;
            }
            let out = rig.debates(5, &[]).await;
            let got = (out.calls(), ended(&out), stands(&rig.one(&fix)));
            let end = match (is_bad, verdict) {
                (true, _) => "nothing",
                (_, "accept") => wanted,
                (_, "not_yet") => "notYet not_shown_lasting",
                _ => "refused one_time_by_nature",
            };
            let state = match (is_bad, verdict, wanted) {
                (true, ..) => "open failed 1",
                (_, "not_yet", _) => "open(notYet not_shown_lasting)",
                (_, "reject", _) => "refused(reject one_time_by_nature)",
                (.., "failed") => "refused(failedCheck failedCheck)",
                _ => "open(accept)",
            };
            let want = (3 + spare, end.to_owned(), state.to_owned());
            if got != want {
                differ.push(format!("{row}, {verdict}: {got:?}, not {want:?}"));
            }
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// A facts line in no form of svapna's can't be quoted at all, nor can a command that follows one (R9, D4 OUT3).
#[test]
fn t35_a_facts_line_of_another_form() {
    let other = |text: &str| saying(&BUILD, "TK1 d0 fact", text);
    let command = format!("{FACTS}: `tsc --noEmit -p app`");
    let mut found = Vec::new();
    for (text, quote) in [
        (
            "2 gate runs failed: tsc says always run it",
            "2 gate runs failed",
        ),
        (&command, "tsc --noEmit -p app"),
        (&command, "twice or more: 1: `tsc --noEmit"),
    ] {
        let one = resting(failures(), vec![other(text)]);
        found.extend(case_of(&one).cite("s1", quote).map(|_| quote));
    }
    let own = failures();
    let quote = "gate runs that failed: 2";
    assert!(case_of(&own).cite("s1", quote).is_some());
    assert_eq!(found, [""; 0]);
}
