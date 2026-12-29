//! What becomes of the user's words about earlier work, and of the causes the model names (T-D4-51 to 53).

use serde_json::{Value, json};
use svapna_dream::reading::Cause;
use svapna_dream::{EndReason, Label};

use crate::lab::{C1, K3, P8, TK1, node_id};
use crate::rig::*;
use crate::stored::Place;
use crate::talk::*;

/// A `bad_tasks` entry in which the user said that the work was wrong.
fn said(task: &str, message: &str, quote: &str) -> Value {
    with(
        bad_task(task, "model", message, quote),
        json!({ "user_said_wrong": true }),
    )
}

fn found(bad: &[Value], answers: &[Value]) -> Value {
    json!({ "observations": [], "bad_tasks": bad, "answers": answers })
}

fn corrections(rig: &Rig, changes: &[svapna_dream::Change]) -> Vec<String> {
    let mut all = rig.brief(changes);
    all.retain(|line| line.starts_with("correction "));
    all
}

const OLD: &str = "The old lines were wrong, please leave the new ones.";

#[tokio::test(start_paused = true)]
async fn t51_corrections_from_answers() {
    let kept = Ended {
        kept: true,
        ..Ended::default()
    };
    let script = Script::new()
        .typed("alpha: set the port, please.")
        .agent("Done.")
        .ended(kept)
        .says(&[("typed", OLD), ("pasted", "The old lines were wrong.")])
        .agent(AQ)
        .typed("yes, that was wrong")
        .agent("I see. That was wrong.")
        .typed("wrong")
        .close();
    let rig = Rig::new("d4t51");
    rig.chat("alpha", 0, &script);
    rig.at(0);
    let entry = |corrects: bool, cited: Option<(&str, &str)>| {
        let mut entry = json!({ "question": "q1", "corrects": corrects });
        if let Some((message, quote)) = cited {
            entry["citation"] = cite(message, quote);
        }
        entry
    };
    let good = Some(("m3a", "The old lines were wrong"));
    let other = entry(true, good);
    let rows = [
        ("a", vec![entry(true, good)], true),
        ("b", vec![entry(false, good)], false),
        ("c", vec![entry(true, None)], false),
        (
            "d",
            vec![entry(true, Some(("m3b", "The old lines were wrong.")))],
            false,
        ),
        (
            "e, agent",
            vec![entry(true, Some(("m6", "That was wrong.")))],
            false,
        ),
        (
            "e, facts",
            vec![entry(true, Some(("f1", "gate runs that failed: 0")))],
            false,
        ),
        (
            "f",
            vec![entry(true, Some(("m5", "yes, that was wrong")))],
            false,
        ),
        (
            "g",
            vec![entry(true, Some(("m3a", "The old lines were bad")))],
            false,
        ),
        ("h", vec![with(other, json!({ "question": "q2" }))], false),
        ("i", vec![entry(true, Some(("m7", "wrong")))], false),
        ("j", vec![], false),
    ];
    let mut wrong = Vec::new();
    for (row, answers, corrects) in rows {
        rig.sc.answer([A::Ok(found(&[], &answers))]);
        let mut tonight = rig.read().await;
        let sent = rig.sc.take();
        assert!(sent[0].text.contains("[q1 | "), "{}", sent[0].text);
        let changes = rig.changes(&mut tonight, &std::collections::BTreeSet::new());
        let got = corrections(&rig, &changes);
        let words: Vec<(String, u64)> = tonight
            .read
            .words
            .iter()
            .map(|words| (words.task.clone(), words.message))
            .collect();
        let want = if corrects {
            vec!["correction TK1 words"]
        } else {
            vec![]
        };
        let want_words = if corrects {
            vec![(TK1.to_owned(), 4)]
        } else {
            vec![]
        };
        if got != want || words != want_words {
            wrong.push(format!("{row}: {got:?}, {words:?}"));
        }
        tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const PORT: &str = "That is wrong, the port is 8080 now.";
const STILL: &str = "Still wrong, the port is 8080.";

/// T-D4-52: each row's chat, the answer, and the tasks that are corrected.
#[tokio::test(start_paused = true)]
async fn t52_corrections_from_bad_tasks() {
    let first = |ended: Ended| {
        Script::new()
            .typed("alpha: set the port, please.")
            .agent("I set it to 9090.")
            .ended(ended)
    };
    let usual = || first(Ended::default());
    let second = |script: Script, text: &str| {
        script
            .typed(PORT)
            .agent("I put 8080 back.")
            .done()
            .typed(text)
            .agent("You are right, that was wrong.")
            .close()
    };
    let a = || second(usual(), STILL);
    let kept = Ended {
        kept: true,
        ..Ended::default()
    };
    let discarded = Ended {
        label: Label::Discarded,
        runs: 0,
        files: 0,
        ..Ended::default()
    };
    let reply = "no, that port is wrong";
    let b = said("f1", "m3", "That is wrong, the port is 8080 now");
    let contradicts = with(
        obs(
            "convention",
            "The port is 8080 here.",
            &[("m5", "the port is 8080")],
        ),
        json!({ "memory": { "id": K3, "relation": "contradicts" } }),
    );
    let early = usual()
        .typed("alpha: go on, please.")
        .agent("I put 8080 back.")
        .typed("That is still wrong, the port is 8080.")
        .agent("Done.")
        .close();
    let rows: Vec<(&str, Script, Value, &[&str])> = vec![
        (
            "a",
            a(),
            found(&[said("f2", "m5", "Still wrong, the port is 8080")], &[]),
            &["TK2"],
        ),
        ("b", a(), found(std::slice::from_ref(&b), &[]), &["TK1"]),
        (
            "c",
            a(),
            found(&[with(b.clone(), json!({ "task": "f2" }))], &[]),
            &["TK1"],
        ),
        (
            "d",
            Script::new()
                .typed(&format!("alpha: {PORT}"))
                .agent("Done.")
                .close(),
            found(&[said("f1", "m1", "the port is 8080 now")], &[]),
            &[],
        ),
        (
            "e",
            a(),
            found(
                &[bad_task(
                    "f2",
                    "model",
                    "m5",
                    "Still wrong, the port is 8080",
                )],
                &[],
            ),
            &[],
        ),
        (
            "f 1",
            Script::new()
                .typed("alpha: set the port, please.")
                .agent(AQ)
                .close()
                .typed(reply)
                .agent("Done.")
                .close(),
            found(&[said("f1", "m3", reply)], &[]),
            &["TK1"],
        ),
        (
            "f 2",
            usual()
                .typed("alpha: go on, please.")
                .agent(AQ)
                .typed(reply)
                .agent("Done.")
                .close(),
            found(&[said("f2", "m5", reply)], &[]),
            &[],
        ),
        (
            "f 3",
            usual()
                .typed("alpha: go on, please.")
                .done()
                .agent(AQ)
                .typed(reply)
                .agent("Done.")
                .close(),
            found(&[said("f2", "m5", reply)], &[]),
            &["TK2"],
        ),
        (
            "g",
            second(usual(), "Still wrong"),
            found(&[said("f2", "m5", "Still wrong")], &[]),
            &[],
        ),
        (
            "h, yes",
            second(usual(), "yes ok sure"),
            found(&[said("f2", "m5", "yes ok sure")], &[]),
            &[],
        ),
        (
            "h, no",
            second(usual(), "No! Stop! Wrong!"),
            found(&[said("f2", "m5", "No! Stop! Wrong!")], &[]),
            &[],
        ),
        (
            "i",
            usual()
                .typed("alpha: go on.")
                .agent("Done.")
                .done()
                .pasted(PORT)
                .agent("Fine.")
                .close(),
            found(&[said("f2", "m5", "That is wrong, the port is 8080")], &[]),
            &[],
        ),
        (
            "j",
            a(),
            found(&[said("f2", "m6", "You are right, that was wrong")], &[]),
            &[],
        ),
        (
            "k",
            a().saw(
                1,
                Seen {
                    shown: &[K3],
                    ..Seen::default()
                },
            ),
            answer([contradicts]),
            &[],
        ),
        (
            "l",
            second(first(discarded), STILL),
            found(std::slice::from_ref(&b), &[]),
            &[],
        ),
        (
            "m",
            early,
            found(
                &[said("f2", "m5", "That is still wrong, the port is 8080")],
                &[],
            ),
            &[],
        ),
        (
            "n",
            usual()
                .typed("alpha: go on, please.")
                .typed(PORT)
                .agent("Done.")
                .close(),
            found(
                &[said("f2", "m4", "That is wrong, the port is 8080 now")],
                &[],
            ),
            &["TK1"],
        ),
        (
            "o",
            second(first(kept), STILL),
            found(
                &[said("f2", "m5", "Still wrong, the port is 8080")],
                &[
                    json!({ "question": "q1", "corrects": true, "citation": cite("m3", "That is wrong, the port is 8080 now") }),
                ],
            ),
            &["TK1", "TK2"],
        ),
        (
            "p",
            usual()
                .typed("alpha: go on.")
                .agent("Done.")
                .gate()
                .typed(STILL)
                .agent("Fine.")
                .close(),
            found(&[said("f2", "m5", "Still wrong, the port is 8080")], &[]),
            &["TK2"],
        ),
    ];
    let mut wrong = Vec::new();
    for (row, script, given, tasks) in rows {
        let rig = Rig::new("d4t52");
        rig.chat("alpha", 0, &script);
        rig.sc.answer([A::Ok(given)]);
        let changes = rig.night(0).await;
        rig.sc.take();
        let got = corrections(&rig, &changes);
        let want: Vec<String> = tasks
            .iter()
            .map(|task| format!("correction {task} words"))
            .collect();
        let kept = usize::from(row == "k");
        if got != want || rig.candidates().len() != kept {
            wrong.push(format!("{row}: {got:?}, {:?}", rig.candidates()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-D4-52 m: the observation that cites the message stays, though it corrects no task.
#[tokio::test(start_paused = true)]
async fn t52_words_that_correct_nothing_still_teach() {
    let rig = Rig::new("d4t52m");
    let script = lesson("alpha")
        .typed("alpha: go on, please.")
        .agent("I put 8080 back.")
        .typed("That is still wrong, the port is 8080.")
        .agent("Done.")
        .close();
    rig.chat("alpha", 0, &script);
    let quote = "That is still wrong, the port is 8080";
    let one = with(
        obs(
            "aiFailure",
            "The agent used the wrong port.",
            &[("m5", quote)],
        ),
        json!({ "corrects_agent": true }),
    );
    let given =
        json!({ "observations": [one], "bad_tasks": [said("f2", "m5", quote)], "answers": [] });
    rig.sc.answer([A::Ok(given)]);
    let changes = rig.night(0).await;
    assert_eq!(corrections(&rig, &changes), [""; 0]);
    let kept = rig.candidates();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["observation"]["correctsAgent"], true, "{}", kept[0]);
}

/// T-D4-52 q: the agent said it was done in the part before.
#[tokio::test(start_paused = true)]
async fn t52_q_done_in_the_part_before() {
    let rig = Rig::new("d4t52q");
    let fish = |n| fill('\u{1F41F}', n);
    let script = lesson("alpha")
        .typed(&fish(5_900))
        .typed(&fish(5_900))
        .done()
        .typed(&format!("{STILL} {}", fish(5_900)))
        .agent("Fine.")
        .close();
    rig.chat("alpha", 0, &script);
    rig.sc.wild(|sent| {
        if !sent.text.contains(STILL) {
            return A::nothing();
        }
        let message = id_in(&sent.text, STILL);
        let task = id_in(&sent.text, "label: ");
        A::Ok(found(
            &[said(&task, &message, "Still wrong, the port is 8080")],
            &[],
        ))
    });
    let changes = rig.night(0).await;
    let sent = rig.sc.take();
    assert!(sent.len() > 1, "the task is split");
    assert!(!sent[0].text.contains(STILL), "{}", sent[0].text);
    assert_eq!(corrections(&rig, &changes), ["correction TK2 words"]);
}

/// D2 has the last word: a task whose window is over is no longer corrected.
#[tokio::test(start_paused = true)]
async fn t51_words_after_the_window_correct_nothing() {
    let rig = Rig::new("d4t51w");
    let script = lesson("alpha");
    let chat = rig.chat("alpha", 0, &script);
    rig.past_the_window();
    let more = script
        .typed(&format!("alpha: {PORT}"))
        .agent("Done.")
        .close();
    let place = Place {
        late: 6 * 24 * 60 * 60,
        ..Place::default()
    };
    more.go_on(&rig.pc, &chat, 3, place);
    rig.sc.answer([A::Ok(found(
        &[said("f1", "m3", "the port is 8080 now")],
        &[],
    ))]);
    rig.at(0);
    let mut tonight = rig.read().await;
    assert_eq!(tonight.read.words.len(), 1, "it goes to D2");
    let changes = rig.changes(&mut tonight, &std::collections::BTreeSet::new());
    assert_eq!(corrections(&rig, &changes), [""; 0]);
}

/// The four tasks of T-D4-53; the third was undone, as git shows.
fn four_tasks() -> Script {
    let retried = Ended {
        label: Label::PassedAfterRetry,
        runs: 2,
        failed: 1,
        ..Ended::failing(&[("echo the port is fine", 2)])
    };
    let corrected = Ended {
        label: Label::Corrected,
        ..Ended::default()
    };
    let failed = Ended {
        label: Label::Failed,
        failed: 1,
        ..Ended::default()
    };
    Script::new()
        .typed("alpha: set the port, please.")
        .agent(AQ)
        .says(&[
            ("typed", "no, that port is wrong"),
            ("pasted", "the port was left alone"),
        ])
        .agent("I fixed the port.")
        .ended(retried)
        .typed("That was the wrong port again.")
        .agent("Done with it.")
        .close()
        .typed("That second thing is wrong.")
        .agent("Done with it.")
        .ended(corrected)
        .typed("Now do the fourth thing.")
        .agent("Done with it.")
        .done()
        .typed("That went badly from the start.")
        .agent("I am sorry.")
        .ended(failed)
        .saw(
            0,
            Seen {
                shown: &[K3],
                ..Seen::default()
            },
        )
        .saw(
            3,
            Seen {
                opened: &[P8],
                ..Seen::default()
            },
        )
}

#[tokio::test(start_paused = true)]
async fn t53_causes() {
    let mut rig = Rig::new("d4t53");
    rig.chat("alpha", 0, &four_tasks());
    rig.undone.push(task_id(2));
    rig.at(0);
    let facts = |task: &str| match task {
        "f1" => (task.to_owned(), "gate runs that failed: 1"),
        _ => (task.to_owned(), "gate runs that failed: 0"),
    };
    let entry = |task: &str, cause: &str, memory: Option<&str>, cited: (&str, &str)| {
        let mut entry = bad_task(task, cause, cited.0, cited.1);
        if let Some(memory) = memory {
            entry["memory"] = json!(memory);
        }
        entry
    };
    let by_facts = |task: &str, cause: &str, memory: Option<&str>| {
        let (id, quote) = facts(task);
        entry(task, cause, memory, (&id, quote))
    };
    let typed = ("m11", "That went badly from the start");
    let own = "cause t3 unclear";
    let rows: Vec<(&str, Vec<Value>, Vec<&str>)> = vec![
        (
            "a",
            vec![by_facts("f1", "model", None)],
            vec!["cause TK1 model", own],
        ),
        ("b", vec![by_facts("f2", "model", None)], vec![own]),
        (
            "c",
            vec![by_facts("f1", "memory", Some(K3))],
            vec!["cause TK1 memory k3m9q2xa", own],
        ),
        ("d", vec![by_facts("f1", "memory", Some(P8))], vec![own]),
        ("e", vec![by_facts("f3", "memory", Some(K3))], vec![own]),
        ("f", vec![by_facts("f1", "memory", None)], vec![own]),
        (
            "g, paste",
            vec![entry(
                "f1",
                "memory",
                Some(K3),
                ("m3b", "the port was left alone"),
            )],
            vec![own],
        ),
        (
            "g, agent",
            vec![entry("f1", "memory", Some(K3), ("m4", "I fixed the port."))],
            vec![own],
        ),
        (
            "g, reply",
            vec![entry(
                "f1",
                "memory",
                Some(K3),
                ("m3a", "no, that port is wrong"),
            )],
            vec![own],
        ),
        (
            "h",
            vec![entry("f4", "memory", Some(P8), typed)],
            vec![own, "cause t4 memory p8d2r7wc"],
        ),
        (
            "i",
            vec![entry(
                "f1",
                "memory",
                Some(K3),
                ("f1", "echo the port is fine"),
            )],
            vec![own],
        ),
        (
            "j",
            vec![by_facts("f1", "human", Some(K3))],
            vec!["cause TK1 human", own],
        ),
        (
            "k",
            vec![with(
                entry("f2", "model", None, ("m7", "That second thing is wrong")),
                json!({ "user_said_wrong": true }),
            )],
            vec!["cause TK2 model", own],
        ),
        (
            "l",
            vec![with(
                entry("f4", "memory", Some(C1), typed),
                json!({ "user_said_wrong": true }),
            )],
            vec![own, "cause t4 unclear"],
        ),
        (
            "m",
            vec![by_facts("f1", "model", None), by_facts("f1", "human", None)],
            vec!["cause TK1 model", own],
        ),
        (
            "o",
            vec![by_facts("f3", "human", None)],
            vec!["cause t3 human"],
        ),
        ("o and p", vec![], vec![own]),
    ];
    let mut wrong = Vec::new();
    for (row, bad, want) in rows {
        rig.sc.answer([A::Ok(found(&bad, &[]))]);
        let mut tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), ["F alpha"], "{row}: no blame call");
        let changes = rig.changes(&mut tonight, &std::collections::BTreeSet::new());
        let mut got = rig.own(&changes);
        got.retain(|line| line.starts_with("cause "));
        if got != want {
            wrong.push(format!("{row}: {got:?}, not {want:?}"));
        }
        if row == "l" {
            assert_eq!(
                corrections(&rig, &changes).len(),
                2,
                "TK3 by git, t4 by the user"
            );
        }
        tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");

    // n: the first cause of a task stays.
    blamed(&rig, TK1, Cause::Memory, Some(K3));
    rig.sc
        .answer([A::Ok(found(&[by_facts("f1", "human", None)], &[]))]);
    rig.night(0).await;
    let known = &rig.state().causes[TK1];
    assert_eq!(
        (known.cause, &known.node),
        (Cause::Memory, &Some(node_id(K3)))
    );
}
