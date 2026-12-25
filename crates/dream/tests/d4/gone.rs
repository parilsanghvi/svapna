//! Chats deleted while the night reads them, and values that may leave svapna in no way (T-D4-55, IN8).

use std::collections::BTreeSet;

use serde_json::json;
use svapna_store::ChatId;

use crate::lab::{K3, TK1};
use crate::rig::*;
use crate::talk::*;

const WRONG: &str = "That is wrong, use tabs there.";

/// Two tasks: something to learn, and then a correction of it.
fn corrected(name: &str) -> Script {
    let shown = Seen {
        shown: &[K3],
        ..Seen::default()
    };
    lesson(name)
        .typed(WRONG)
        .agent("I see.")
        .close()
        .saw(0, shown)
}

/// What the model finds in each part, with the chat's name in the claim.
fn finds(sent: &Sent) -> A {
    if sent.form == 'B' {
        let cited = cite("f1", "gate runs that failed: 0");
        return A::Ok(json!({ "cause": "memory", "memory": K3, "citation": cited }));
    }
    let name = sent.brief()[2..].to_owned();
    let claim = format!("In {name} the user wants pnpm.");
    let mut given = answer([obs(
        "preference",
        &claim,
        &[(&id_in(&sent.text, RULE), RULE)],
    )]);
    let cited = id_in(&sent.text, WRONG);
    let entry = bad_task("f1", "model", &cited, "That is wrong, use tabs there");
    given["bad_tasks"] = json!([with(entry, json!({ "user_said_wrong": true }))]);
    A::Ok(given)
}

/// `alpha` with TK1 and TK2, and then `beta` with t11 and t12, neither of them read.
fn two_chats(label: &str) -> (Rig, ChatId, ChatId) {
    let rig = Rig::new(label);
    let one = rig.chat("alpha", 0, &corrected("alpha"));
    let two = rig.chat("beta", 10, &corrected("beta"));
    rig.sc.wild(finds);
    rig.at(0);
    (rig, one, two)
}

const BETA: [&str; 3] = ["cause t11 model", "correction t11 words", "mark beta 6"];
const ALPHA: [&str; 3] = ["cause TK1 model", "correction TK1 words", "mark alpha 6"];

/// D4's events and the corrections of the commit, and the claims of the candidates after it.
fn kept(rig: &Rig, tonight: Tonight) -> (Vec<String>, Vec<String>) {
    let changes = rig.commit(tonight);
    let mut events = rig.brief(&changes);
    events.retain(|line| !line.starts_with("label "));
    let claim = |item: &serde_json::Value| item["observation"]["claim"].as_str().map(str::to_owned);
    let claims = rig.candidates().iter().filter_map(claim).collect();
    (events, claims)
}

fn claim_of(name: &str) -> String {
    format!("In {name} the user wants pnpm.")
}

fn has_line(rig: &Rig, tonight: &Tonight, name: &str) -> bool {
    let key = format!(":{name}:");
    rig.keys(&tonight.run)
        .iter()
        .any(|known| known.contains(&key))
}

/// The control of every row below.
#[tokio::test(start_paused = true)]
async fn t55_two_chats_that_stay() {
    let (rig, ..) = two_chats("d4t55");
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha", "F beta"]);
    let (events, mut claims) = kept(&rig, tonight);
    let mut want = [ALPHA, BETA].concat();
    want.sort_unstable();
    assert_eq!(events, want);
    claims.sort();
    assert_eq!(claims, ["alpha", "beta"].map(claim_of));
}

#[tokio::test(start_paused = true)]
async fn t55_a_deleted_before_its_call() {
    let (rig, _, two) = two_chats("d4t55a");
    rig.sc.while_out(rig.delete_live(&two));
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha"]);
    assert!(!has_line(&rig, &tonight, "beta"));
    let (events, claims) = kept(&rig, tonight);
    assert_eq!(
        (events.as_slice(), claims),
        (&ALPHA.map(str::to_owned)[..], vec![claim_of("alpha")])
    );
}

#[tokio::test(start_paused = true)]
async fn t55_b_deleted_while_its_call_is_out() {
    let (rig, one, _) = two_chats("d4t55b");
    rig.sc.while_out(rig.delete_live(&one));
    let tonight = rig.read().await;
    assert_eq!(
        rig.sc.asked(),
        ["F alpha", "F beta"],
        "its answer isn't asked for again"
    );
    assert_eq!(rig.keys(&tonight.run), ["a:beta:1:1"]);
    let (events, claims) = kept(&rig, tonight);
    assert_eq!(
        (events.as_slice(), claims),
        (&BETA.map(str::to_owned)[..], vec![claim_of("beta")])
    );
    assert!(!rig.stored().contains(&claim_of("alpha")));
}

/// Rows c and d: its answer is stored, and it is deleted during the next call or before the commit.
#[tokio::test(start_paused = true)]
async fn t55_c_and_d_deleted_after_its_answer() {
    for is_after in [false, true] {
        let (rig, one, two) = two_chats("d4t55c");
        if !is_after {
            let delete = rig.delete_live(&one);
            rig.sc.wild(move |sent| {
                if sent.brief().ends_with("beta") {
                    delete();
                }
                finds(sent)
            });
        }
        let mut tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F alpha", "F beta"]);
        if is_after {
            rig.pc.delete(&one, &moment(0));
        }
        rig.changes(&mut tonight, &BTreeSet::new());
        let words = tonight.read.words.iter().map(|words| &words.chat);
        assert_eq!(words.collect::<Vec<_>>(), [&two], "{is_after}");
        let (events, claims) = kept(&rig, tonight);
        let want = BETA.map(str::to_owned);
        assert_eq!(
            (events.as_slice(), claims),
            (&want[..], vec![claim_of("beta")]),
            "{is_after}"
        );
        assert_eq!(rig.state().watermarks, [(two, 6)].into());
    }
}

/// Row f: `alpha` was read before, and TK1 is found undone.
#[tokio::test(start_paused = true)]
async fn t55_f_deleted_around_a_blame_call() {
    for (row, asked) in [
        ("before", vec!["F beta"]),
        ("during", vec!["F beta", "B alpha"]),
        ("after", vec!["F beta", "B alpha"]),
    ] {
        let mut rig = Rig::new("d4t55f");
        let shown = Seen {
            shown: &[K3],
            ..Seen::default()
        };
        let one = rig.chat("alpha", 0, &lesson("alpha").saw(0, shown));
        rig.sc.answer([A::nothing()]);
        rig.night(0).await;
        rig.sc.take();
        rig.undone.push(TK1.to_owned());
        rig.chat("beta", 10, &corrected("beta"));
        let delete = rig.delete_live(&one);
        let when = row;
        rig.sc.wild(move |sent| {
            if when == "before" && sent.form == 'F' || when == "during" && sent.form == 'B' {
                delete();
            }
            finds(sent)
        });
        rig.at(1);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), asked, "{row}");
        let has_answer = rig.keys(&tonight.run).iter().any(|key| key == "b:TK1:1");
        assert_eq!(has_answer, row == "after", "{row}");
        if row == "after" {
            rig.pc.delete(&one, &moment(1));
        }
        let (events, claims) = kept(&rig, tonight);
        // What git showed of the task stays (D2 W5).
        let want = [BETA[0], "correction TK1 undone", BETA[1], BETA[2]];
        assert_eq!(
            (events.as_slice(), claims),
            (&want.map(str::to_owned)[..], vec![claim_of("beta")]),
            "{row}"
        );
    }
}

/// Row g: its part fails for the third time, and then it is deleted.
#[tokio::test(start_paused = true)]
async fn t55_g_deleted_after_its_third_failure() {
    let rig = Rig::new("d4t55g");
    let one = rig.chat("alpha", 0, &lesson("alpha"));
    for night in 0..3 {
        rig.sc.answer([A::bad(), A::bad()]);
        rig.at(night);
        let tonight = rig.read().await;
        if night < 2 {
            rig.commit(tonight);
            continue;
        }
        assert_eq!(tonight.read.skipped.len(), 1);
        rig.pc.delete(&one, &moment(2));
        let mut tonight = tonight;
        let changes = rig.changes(&mut tonight, &BTreeSet::new());
        assert_eq!(tonight.read.skipped.len(), 0, "nothing for the note");
        assert_eq!(rig.own(&changes), [""; 0]);
    }
}

/// Deleted while the answer that fails is out: no failure is counted, and nothing more is asked about it.
#[tokio::test(start_paused = true)]
async fn t55_deleted_during_an_answer_that_fails() {
    for answer in [
        A::bad(),
        A::Cut("{".to_owned()),
        A::Blocked,
        A::Safety,
        A::Refused,
    ] {
        let rig = Rig::new("d4t55h");
        let one = rig.chat("alpha", 0, &lesson("alpha"));
        rig.at(0);
        rig.sc.while_out(rig.delete_live(&one));
        rig.sc.answer([answer]);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F alpha"]);
        assert_eq!(rig.keys(&tonight.run), [""; 0]);
        assert_eq!(rig.own(&rig.commit(tonight)), [""; 0]);
    }
}

/// Said in a message that holds no value.
const CLEAN: &str = "Please keep the tabs in every file here.";

/// Held values in every kind of text are hidden in what is sent, and nothing that rests on them is kept.
#[tokio::test(start_paused = true)]
async fn t23_held_values_leave_in_no_way() {
    let mut rig = Rig::new("d4t23");
    rig.secrets = vec![
        ("svapna key".to_owned(), HK.to_owned()),
        ("GITHUB_TOKEN".to_owned(), GH.to_owned()),
    ];
    let known = rig.memories.values_mut().next().expect("PA");
    let first = known.known.values_mut().next().expect("a memory");
    first.summary = format!("The key is {HK}.");
    let kept = Ended {
        kept: true,
        ..Ended::failing(&[(&format!("curl -H {GH}"), 2)])
    };
    let script = Script::new()
        .says(&[
            ("typed", &format!("alpha: always use {HK} as the key here")),
            ("pasted", &format!("the paste holds {GH} too")),
        ])
        .agent(&format!("I used {HK} as you said."))
        .ended(kept)
        .typed(&format!("{WRONG} And never print {GH} again."))
        .agent("I see.")
        .close()
        .typed(CLEAN)
        .agent("I will.")
        .close()
        .saw(
            0,
            Seen {
                shown: &[K3],
                ..Seen::default()
            },
        );
    let chat = rig.chat("alpha", 0, &script);
    rig.sc.wild(|sent| {
        // The model saw only the marks, and may write a value that it guessed.
        let claim = format!("The user wants {HK} as the key.");
        let clean = id_in(&sent.text, CLEAN);
        let mut given = answer([
            obs("preference", &claim, &[(&clean, CLEAN)]),
            obs(
                "preference",
                "The user wants tabs here.",
                &[(&clean, CLEAN)],
            ),
            obs(
                "preference",
                "The user always uses one key here.",
                &[("m1a", "always use")],
            ),
            obs(
                "preference",
                &claim,
                &[("m3", "That is wrong, use tabs there")],
            ),
        ]);
        if sent.form == 'F' {
            given["bad_tasks"] = json!([bad_task("f1", "model", "f1", "gate runs that failed: 0")]);
        }
        A::Ok(given)
    });
    // The whole text, and then the short one after a block.
    rig.sc.answer([A::Blocked]);
    let changes = rig.night(0).await;
    let sent = rig.sc.take();
    let forms: String = sent.iter().map(|one| one.form).collect();
    assert_eq!(forms, "FT");
    let all: String = sent.iter().map(|one| one.body.to_string()).collect();
    assert!(all.contains("[redacted:svapna key]"), "{all}");
    assert!(all.contains("[redacted:GITHUB_TOKEN]"), "{all}");
    let stored = rig.stored();
    for value in [HK, GH] {
        let pieces = (0..=value.len() - 8).map(|at| &value[at..at + 8]);
        for piece in pieces {
            assert!(!all.contains(piece), "{piece} was sent");
            assert!(!stored.contains(piece), "{piece} was stored");
        }
    }
    assert_eq!(rig.candidates().len(), 1, "only the one with no value");
    assert!(rig.own(&changes).contains(&"mark alpha 9".to_owned()));
    assert_eq!(rig.state().watermarks, [(chat, 9)].into());
}
