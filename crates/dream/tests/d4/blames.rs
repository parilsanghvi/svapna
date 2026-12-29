//! One more question about a task that turned out wrong after it was read (T-D4-54).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use svapna_dream::reading::{BLAME, BLAME_SCHEMA, Cause};
use svapna_dream::{Label, Over, Stop};
use svapna_store::ChatId;

use crate::lab::{K3, P8, TK1};
use crate::rig::*;
use crate::stored::Place;
use crate::talk::*;

const SHOWN: Seen = Seen {
    shown: &[K3],
    opened: &[],
    declared: &[],
};

fn task_with(seen: Seen, ended: Ended) -> Script {
    Script::new()
        .typed("alpha: set the port to 9090, please.")
        .agent("The port is 9090 now.")
        .ended(ended)
        .saw(0, seen)
}

fn blame(cause: &str, memory: Option<&str>) -> Value {
    let mut blame = json!({ "cause": cause, "citation": cite("f1", "gate runs that failed: 0") });
    if let Some(memory) = memory {
        blame["memory"] = json!(memory);
    }
    blame
}

/// The chat is read on NIGHT(0) with nothing found; then git shows that TK1 was undone.
async fn read_then_undone(label: &str, script: &Script) -> (Rig, ChatId) {
    let mut rig = Rig::new(label);
    let chat = rig.chat("alpha", 0, script);
    rig.sc.wild(|_| A::nothing());
    let mark = format!("mark alpha {}", script.last());
    assert_eq!(rig.own(&rig.night(0).await), [mark]);
    rig.sc.take();
    rig.undone.push(TK1.to_owned());
    (rig, chat)
}

#[tokio::test(start_paused = true)]
async fn t54_a_the_call() {
    let (mut rig, _) = read_then_undone("d4t54a", &task_with(SHOWN, Ended::default())).await;
    let mut given = blame("memory", Some(K3));
    given["observations"] = json!([obs("preference", PNPM, &[("m1", "set the port to 9090")])]);
    rig.at(1);
    rig.sc.answer([A::Ok(given)]);
    let tonight = rig.read().await;
    let sent = rig.sc.take();
    assert_eq!(
        sent.iter().map(Sent::brief).collect::<Vec<_>>(),
        ["B alpha"]
    );
    let schema: Value = serde_json::from_str(BLAME_SCHEMA).expect("JSON");
    let config = json!({
        "thinkingConfig": { "thinkingLevel": "low" },
        "maxOutputTokens": 4_000,
        "responseMimeType": "application/json",
        "responseJsonSchema": schema,
    });
    assert_eq!(sent[0].body["generationConfig"], config);
    let system = &sent[0].body["systemInstruction"]["parts"];
    assert_eq!(*system, json!([{ "text": BLAME }]));
    let known: Vec<&String> = schema["properties"]
        .as_object()
        .expect("fields")
        .keys()
        .collect();
    assert_eq!(known, ["cause", "citation", "memory"]);
    let text = &sent[0].text;
    for part in [
        "[m1 | typed by the user]\n| alpha: set the port to 9090, please.\n",
        "[m2 | the agent]\n| The port is 9090 now.\n",
        "label: corrected;",
        "undone: yes;",
        K3,
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(rig.keys(&tonight.run), ["b:TK1:1"]);
    assert_eq!(
        claims(&tonight.read),
        [""; 0],
        "it isn't asked what to learn"
    );

    // Nothing is paid for twice.
    drop(tonight);
    rig.restart();
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), [""; 0]);
    let changes = rig.commit(tonight);
    assert_eq!(rig.own(&changes), ["cause TK1 memory k3m9q2xa"]);
    // f: nor on another night.
    assert_eq!(rig.own(&rig.night(2).await), [""; 0]);
    assert_eq!(rig.sc.asked(), [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn t54_h_every_memory_in_front_of_the_task_counts() {
    let none = Seen::default();
    let rows = [
        ("b", none, 0),
        (
            "opened",
            Seen {
                opened: &[K3],
                ..none
            },
            1,
        ),
        (
            "declared",
            Seen {
                declared: &[K3],
                ..none
            },
            1,
        ),
    ];
    for (row, seen, calls) in rows {
        let (rig, _) = read_then_undone("d4t54h", &task_with(seen, Ended::default())).await;
        rig.sc
            .answer((calls > 0).then(|| A::Ok(blame("memory", Some(K3)))));
        let events = rig.own(&rig.night(1).await);
        assert_eq!(rig.sc.asked().len(), calls, "{row}");
        assert_eq!(events.len(), calls, "{row}: {events:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t54_tasks_without_a_call() {
    // c: its part is read tonight and gives the cause.
    let mut rig = Rig::new("d4t54c");
    rig.chat("alpha", 0, &task_with(SHOWN, Ended::default()));
    rig.undone.push(TK1.to_owned());
    let mut given = answer([]);
    given["bad_tasks"] = json!([bad_task("f1", "harness", "f1", "gate runs that failed: 0")]);
    rig.sc.answer([A::Ok(given)]);
    let events = rig.own(&rig.night(0).await);
    assert_eq!(events, ["cause TK1 harness", "mark alpha 3"]);
    assert_eq!(rig.sc.asked(), ["F alpha"]);

    // d: other bad labels.
    for (label, runs) in [(Label::Failed, 1), (Label::PassedAfterRetry, 2)] {
        let ended = Ended {
            label,
            runs,
            failed: 1,
            ..Ended::default()
        };
        let (mut rig, _) = read_then_undone("d4t54d", &task_with(SHOWN, ended)).await;
        rig.undone.clear();
        assert_eq!(rig.own(&rig.night(1).await), [""; 0], "{label:?}");
        assert_eq!(rig.sc.asked(), [""; 0], "{label:?}");
    }

    // e: its chat is deleted.
    let (rig, chat) = read_then_undone("d4t54e", &task_with(SHOWN, Ended::default())).await;
    rig.pc.delete(&chat, &moment(0));
    assert_eq!(rig.own(&rig.night(1).await), [""; 0]);
    assert_eq!(rig.sc.asked(), [""; 0]);

    // j: the ledger has a cause.
    let (rig, _) = read_then_undone("d4t54j", &task_with(SHOWN, Ended::default())).await;
    blamed(&rig, TK1, Cause::Human, None);
    assert_eq!(rig.own(&rig.night(1).await), [""; 0]);
    assert_eq!(rig.sc.asked(), [""; 0]);
}

/// T-D4-54 g: the user's words of tonight are the reason, and stand at the end.
#[tokio::test(start_paused = true)]
async fn t54_g_corrected_by_tonights_words() {
    let script = task_with(SHOWN, Ended::default());
    let mut rig = Rig::new("d4t54g");
    rig.secrets = vec![("svapna key".to_owned(), HK.to_owned())];
    let chat = rig.chat("alpha", 0, &script);
    rig.sc.answer([A::nothing()]);
    rig.night(0).await;
    rig.sc.take();
    let words = format!("That is wrong, the port is 8080 and the key is {HK}, as I said.");
    let more = script
        .says(&[("typed", &words), ("pasted", "PASTE of a log file")])
        .agent("I see.")
        .close();
    more.go_on(&rig.pc, &chat, 3, Place::default());
    let mut given = answer([]);
    let entry = bad_task("f1", "human", "m2a", "That is wrong, the port is 8080");
    given["bad_tasks"] = json!([with(entry, json!({ "user_said_wrong": true }))]);
    rig.sc
        .answer([A::Ok(given), A::Ok(blame("memory", Some(K3)))]);
    let changes = rig.night(1).await;
    let sent = rig.sc.take();
    let forms: String = sent.iter().map(|one| one.form).collect();
    assert_eq!(forms, "FB");
    let text = &sent[1].text;
    assert!(text.contains("The port is 9090 now."), "{text}");
    let end =
        "| That is wrong, the port is 8080 and the key is [redacted:svapna key], as I said.\n";
    assert!(text.ends_with(end), "{text}");
    for never in ["PASTE", HK, "I see."] {
        assert!(!text.contains(never), "{never}: {text}");
    }
    let events = rig.own(&changes);
    assert_eq!(events, ["cause TK1 memory k3m9q2xa", "mark alpha 6"]);
}

/// The last piece of a long task has its facts, and only that is sent.
#[tokio::test(start_paused = true)]
async fn t54_the_last_piece_of_a_long_task() {
    let fish = |n| fill('\u{1F41F}', n);
    let script = Script::new()
        .typed(&format!("alpha: THE-START {}", fish(5_800)))
        .typed(&fish(5_800))
        .typed(&format!("alpha: THE-END {}", fish(5_800)))
        .agent("Done.")
        .close()
        .saw(0, SHOWN);
    let (rig, _) = read_then_undone("d4t54p", &script).await;
    rig.sc.answer([A::Ok(blame("memory", Some(K3)))]);
    let events = rig.own(&rig.night(1).await);
    let sent = rig.sc.take();
    assert_eq!(sent.len(), 1);
    let text = &sent[0].text;
    assert!(
        text.contains("THE-END") && text.contains("label: corrected"),
        "{text}"
    );
    assert!(!text.contains("THE-START"), "{text}");
    assert_eq!(events, ["cause TK1 memory k3m9q2xa"]);
}

/// Answers that name no usable cause blame nobody, and nobody asks again.
#[tokio::test(start_paused = true)]
async fn t54_answers_that_give_unclear() {
    let one = |answer: A| vec![answer];
    let without = json!({ "cause": "model" });
    let nowhere = json!({ "cause": "model", "citation": cite("m1", "words that nobody said") });
    let rows: Vec<(&str, Vec<A>, &[&str])> = vec![
        ("not JSON", one(A::bad()), &["B alpha"]),
        (
            "cut",
            one(A::Cut(blame("model", None).to_string())),
            &["B alpha"],
        ),
        ("blocked", one(A::Blocked), &["B alpha"]),
        ("its answer blocked", one(A::Safety), &["B alpha"]),
        (
            "another task's memory",
            one(A::Ok(blame("memory", Some(P8)))),
            &["B alpha"],
        ),
        ("no memory", one(A::Ok(blame("memory", None))), &["B alpha"]),
        ("no citation", one(A::Ok(without)), &["B alpha"]),
        ("a wrong quote", one(A::Ok(nowhere)), &["B alpha"]),
        ("unclear", one(A::Ok(blame("unclear", None))), &["B alpha"]),
        ("refused", vec![A::Refused, A::nothing()], &["B alpha", "P"]),
    ];
    let mut wrong = Vec::new();
    for (row, answers, asked) in rows {
        let (rig, _) = read_then_undone("d4t54u", &task_with(SHOWN, Ended::default())).await;
        rig.sc.answer(answers);
        let events = rig.own(&rig.night(1).await);
        let got = rig.sc.asked();
        let later = rig.own(&rig.night(2).await);
        let again = rig.sc.asked();
        let state = rig.state();
        let is_quiet = later.is_empty() && again.is_empty() && state.failed.is_empty();
        if events != ["cause TK1 unclear"] || got != asked || !is_quiet {
            wrong.push(format!("{row}: {events:?}, {got:?}, {later:?}, {again:?}"));
        }
        assert_eq!(state.nodes, BTreeMap::new(), "{row}: no strike");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What isn't about the task leaves it open for another night.
#[tokio::test(start_paused = true)]
async fn t54_what_leaves_the_task_open() {
    let rows: Vec<(&str, Vec<A>, Stop)> = vec![
        ("no budget", vec![A::NoBudget], Stop::Share),
        ("down", vec![A::Down], Stop::Retry),
        ("bad key", vec![A::BadKey], Stop::Over(Over::Auth)),
        ("the form", vec![A::Refused, A::Refused], Stop::Retry),
    ];
    for (row, answers, stop) in rows {
        let (mut rig, _) = read_then_undone("d4t54s", &task_with(SHOWN, Ended::default())).await;
        rig.at(1);
        rig.sc.answer(answers);
        let tonight = rig.read().await;
        rig.sc.take();
        assert_eq!(tonight.stop, Some(stop), "{row}");
        assert!(tonight.read.causes.is_empty(), "{row}");
        assert_eq!(rig.keys(&tonight.run), [""; 0], "{row}");
        tonight
            .run
            .drop_run(svapna_dream::EndReason::Cancelled)
            .expect("drop");
        rig.restart();
        rig.sc.answer([A::Ok(blame("memory", Some(K3)))]);
        let events = rig.own(&rig.night(2).await);
        assert_eq!(rig.sc.asked(), ["B alpha"], "{row}");
        assert_eq!(events, ["cause TK1 memory k3m9q2xa"], "{row}");
    }
}

/// Twelve tasks: ten questions, the oldest task first, after every part; two wait.
#[tokio::test(start_paused = true)]
async fn t54_at_most_ten_a_night() {
    let script = (0..12).fold(Script::new(), |script, n| {
        script
            .typed(&format!("alpha: do thing {n:02}, please."))
            .agent("Done.")
            .close()
            .saw(n, SHOWN)
    });
    let mut rig = Rig::new("d4t54n");
    rig.chat("alpha", 0, &script);
    rig.sc.wild(|sent| {
        if sent.form == 'B' {
            A::Ok(blame("memory", Some(K3)))
        } else {
            A::nothing()
        }
    });
    rig.night(0).await;
    rig.sc.take();
    rig.undone = (0..12).map(task_id).collect();
    rig.chat("beta", 50, &lesson("beta"));
    let thing = |one: &Sent| {
        let at = one.text.find("do thing ").expect("a thing") + 9;
        assert_eq!(one.text.matches("do thing ").count(), 1, "{}", one.text);
        one.text[at..at + 2].to_owned()
    };
    let changes = rig.night(1).await;
    let sent = rig.sc.take();
    assert_eq!(sent[0].brief(), "F beta");
    let things: Vec<String> = sent[1..].iter().map(thing).collect();
    let numbers =
        |all: std::ops::Range<usize>| -> Vec<String> { all.map(|n| format!("{n:02}")).collect() };
    assert_eq!(things, numbers(0..10));
    let causes = rig.own(&changes);
    assert_eq!(
        causes
            .iter()
            .filter(|line| line.starts_with("cause "))
            .count(),
        10
    );
    rig.night(2).await;
    let things: Vec<String> = rig.sc.take().iter().map(thing).collect();
    assert_eq!(things, numbers(10..12));
    rig.night(3).await;
    assert_eq!(rig.sc.asked(), [""; 0]);
}
