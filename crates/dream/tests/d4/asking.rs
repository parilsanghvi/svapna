//! The questions about a part: their shape, answers that can't be used, blocks, refusals, and what is paid for once (T-D4-06, 07, 09, 24 to 27, 64, 72).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_dream::reading::{ANSWER_SCHEMA, INSTRUCTIONS, LOGIC, PROBE, THINKING};
use svapna_dream::{EndReason, Over, SkippedPart, Stop, Trace};

use crate::nodes::PA;
use crate::rec::prj;
use crate::rig::*;
use crate::talk::*;

fn ok() -> A {
    A::Ok(learned("m1", PNPM))
}

/// Ends a night's run without a commit, so that the next row starts anew.
fn end(tonight: &Tonight) {
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
}

#[tokio::test(start_paused = true)]
async fn t24_the_shape_of_a_call() {
    let rig = Rig::new("d4t24");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc.answer([ok(), ok()]);
    let tonight = rig.read().await;
    assert_eq!((tonight.stop, tonight.read.observations.len()), (None, 2));
    let sent = rig.sc.take();
    assert_eq!(sent.len(), 2, "one for each part");
    let schema: Value = serde_json::from_str(ANSWER_SCHEMA).expect("JSON");
    for one in &sent {
        let config = json!({
            "thinkingConfig": { "thinkingLevel": "low" },
            "maxOutputTokens": 16_000,
            "responseMimeType": "application/json",
            "responseJsonSchema": schema,
        });
        assert_eq!(one.body["generationConfig"], config);
        let system = &one.body["systemInstruction"]["parts"];
        assert_eq!(*system, json!([{ "text": INSTRUCTIONS }]));
        assert_eq!(one.body.get("tools"), None);
        let contents = one.body["contents"].as_array().expect("messages");
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["parts"].as_array().map(Vec::len), Some(1));
    }
    assert_eq!(THINKING, "low");
    let meter = rig.pc.root().join("usage").join("meter");
    let rows: String = std::fs::read_dir(meter)
        .expect("the meter")
        .map(|file| std::fs::read_to_string(file.expect("a file").path()).expect("rows"))
        .collect();
    assert_eq!(rows.matches("\"role\":\"dream\"").count(), 2, "{rows}");
    end(&tonight);
}

/// The names in OUT1, each with whether it may be left out.
#[test]
fn t24_the_schema_is_out1s() {
    let schema: Value = serde_json::from_str(ANSWER_SCHEMA).expect("JSON");
    let citation = "message, quote";
    let rows = [
        ("", "observations, bad_tasks, answers", ""),
        (
            "/observations/items",
            "kind, claim, applies_when, standing_rule, everywhere, corrects_agent, citations",
            "path, memory",
        ),
        ("/observations/items/memory", "id, relation", ""),
        ("/observations/items/citations/items", citation, ""),
        (
            "/bad_tasks/items",
            "task, cause, user_said_wrong, citation",
            "memory",
        ),
        ("/bad_tasks/items/citation", citation, ""),
        ("/answers/items", "question, corrects", "citation"),
        ("/answers/items/citation", citation, ""),
    ];
    let words = |text: &str| -> Vec<String> {
        let mut all: Vec<String> = text.split(", ").map(str::to_owned).collect();
        all.retain(|word| !word.is_empty());
        all.sort();
        all
    };
    for (place, needed, optional) in rows {
        let steps = place.split('/').filter(|step| !step.is_empty());
        let object = steps.fold(&schema, |at, step| match step {
            "items" => &at["items"],
            name => &at["properties"][name],
        });
        assert_eq!(object["type"], "object", "{place}");
        let known = object["properties"].as_object().expect("properties");
        let mut names: Vec<String> = known.keys().cloned().collect();
        names.sort();
        let all = format!("{needed}, {optional}");
        assert_eq!(names, words(&all), "{place}");
        let mut required: Vec<String> =
            serde_json::from_value(object["required"].clone()).expect("a list");
        required.sort();
        assert_eq!(required, words(needed), "{place}");
    }
    let one = &schema["properties"]["observations"]["items"]["properties"];
    let task = &schema["properties"]["bad_tasks"]["items"]["properties"];
    let fixed = [
        (
            &one["kind"],
            "preference, behavior, convention, pointer, aiFailure",
        ),
        (
            &one["memory"]["properties"]["relation"],
            "supports, contradicts, missed",
        ),
        (&task["cause"], "model, harness, memory, human, unclear"),
    ];
    for (field, want) in fixed {
        let known: Vec<String> = serde_json::from_value(field["enum"].clone()).expect("words");
        assert_eq!(known.join(", "), want);
    }
    assert_eq!(ANSWER_SCHEMA.matches("\"enum\"").count(), 3);
}

#[tokio::test(start_paused = true)]
async fn t24_half_the_schema_is_reserved() {
    let mut rig = Rig::new("d4t24b");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    rig.sc.counts_as(5_000);
    let schema = u64::try_from(ANSWER_SCHEMA.len().div_ceil(2)).expect("small");
    let all = 5_000 + 16_000 + schema;
    // Reading may use two thirds of a night (D6 B6).
    for (room, is_sent) in [(all - 1, false), (5_000 + 16_000, false), (all, true)] {
        rig.cap = (room * 3).div_ceil(2);
        assert_eq!(rig.cap * 2 / 3, room);
        rig.restart();
        rig.sc.answer(is_sent.then(ok));
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked().len(), usize::from(is_sent), "{room}");
        assert_eq!(tonight.stop, (!is_sent).then_some(Stop::Share), "{room}");
        assert_eq!(tonight.read.failed, BTreeMap::new());
        end(&tonight);
    }
}

/// One part's results, the inputs that were sent, and whether it was read.
type Row = (&'static str, Vec<A>, &'static str, bool);

fn t25_rows(blocked: &A) -> Vec<Row> {
    let (block, no) = (|| blocked.clone(), || A::Refused);
    let half = || A::Cut(learned("m1", "Half an answer.").to_string());
    let wrong =
        || A::Text(json!({ "observations": 7, "bad_tasks": [], "answers": [] }).to_string());
    let more = || A::Text(learned("m1", "More than JSON.").to_string() + "\nThat's all.");
    vec![
        ("a", vec![ok()], "F", true),
        ("b", vec![A::bad(), ok()], "FF", true),
        ("c", vec![A::bad(), wrong()], "FF", false),
        ("d", vec![half(), ok()], "FF", true),
        ("e", vec![half(), half()], "FF", false),
        ("f", vec![block(), ok()], "FT", true),
        ("g", vec![block(), block()], "FT", false),
        ("h", vec![block(), A::bad(), ok()], "FTT", true),
        ("i", vec![block(), A::bad(), half()], "FTT", false),
        ("j", vec![A::bad(), block(), ok()], "FFT", true),
        ("k", vec![A::bad(), block(), half()], "FFT", false),
        ("l", vec![A::Text(String::new()), ok()], "FF", true),
        ("m", vec![more(), ok()], "FF", true),
        ("n", vec![no(), ok()], "FT", true),
        ("o", vec![no(), A::bad(), ok()], "FTT", true),
        ("p", vec![no(), A::bad(), half()], "FTT", false),
        ("q", vec![A::bad(), no(), ok()], "FFT", true),
        ("r", vec![A::bad(), no(), no()], "FFT", false),
        ("s", vec![block(), no()], "FT", false),
    ]
}

async fn t25(label: &str, blocked: A) {
    let rig = Rig::new(label);
    let chat = rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    let mut wrong = Vec::new();
    for (row, results, forms, is_read) in t25_rows(&blocked) {
        // A spare answer for a call that shouldn't come.
        rig.sc.wild(|_| A::nothing());
        rig.sc.answer(results);
        let tonight = rig.read().await;
        let sent: String = rig.sc.take().iter().map(|one| one.form).collect();
        let read = &tonight.read;
        let marks = is_read.then(|| (chat.clone(), 3));
        let part = SkippedPart {
            from: 1,
            to: Some(3),
        };
        let failed = (!is_read).then(|| (chat.clone(), part));
        let want = (marks.into_iter().collect(), failed.into_iter().collect());
        let got = (read.watermarks.clone(), read.failed.clone());
        let learned = if is_read { vec![PNPM] } else { Vec::new() };
        if sent != forms || got != want || claims(read) != learned || tonight.stop.is_some() {
            wrong.push(format!("{row}: {sent}, {:?}, {read:?}", tonight.stop));
        }
        end(&tonight);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test(start_paused = true)]
async fn t25_answers_that_cannot_be_used() {
    t25("d4t25", A::Blocked).await;
}

#[tokio::test(start_paused = true)]
async fn t25_with_its_own_answer_blocked() {
    t25("d4t25b", A::Safety).await;
}

#[tokio::test(start_paused = true)]
async fn t25_an_answer_with_nothing_in_it_is_a_good_one() {
    let rig = Rig::new("d4t25c");
    let chat = rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    rig.sc.answer([A::nothing()]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha"]);
    assert_eq!(tonight.read.watermarks, [(chat, 3)].into());
    assert_eq!(claims(&tonight.read), [""; 0]);
}

/// The watermark stands at the end of the last part that was read, and a budget that ends stops every chat.
#[tokio::test(start_paused = true)]
async fn t06_the_watermark_stops_at_a_failed_part() {
    let rig = Rig::new("d4t06");
    let one = rig.chat("alpha", 0, &long("alpha", 3));
    let two = rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    let first = || A::Ok(learned("m1", PNPM));
    let later = |n: &str| A::Ok(learned("m2", &format!("The user wants pnpm in part {n}.")));
    let rows: Vec<(&str, Vec<A>, &[&str], &[u64], usize)> = vec![
        (
            "a",
            vec![first(), later("two"), later("three"), first()],
            &["F alpha", "F alpha", "F alpha", "F beta"],
            &[12, 3],
            4,
        ),
        (
            "b",
            vec![first(), A::bad(), A::bad(), first()],
            &["F alpha", "F alpha", "F alpha", "F beta"],
            &[4, 3],
            2,
        ),
        (
            "c",
            vec![A::bad(), A::bad(), first()],
            &["F alpha", "F alpha", "F beta"],
            &[0, 3],
            1,
        ),
        ("d", vec![first(), A::NoBudget], &["F alpha"], &[4, 0], 1),
    ];
    let before = rig.pc.nights.home.snap();
    for (row, answers, asked, marks, observations) in rows {
        rig.sc.answer(answers);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), asked, "{row}");
        let mark = |chat| tonight.read.watermarks.get(chat).copied().unwrap_or(0);
        assert_eq!([mark(&one), mark(&two)], marks, "{row}");
        assert_eq!(tonight.read.observations.len(), observations, "{row}");
        assert_eq!(tonight.stop, (row == "d").then_some(Stop::Share), "{row}");
        end(&tonight);
        assert_eq!(rig.state().watermarks, BTreeMap::new(), "{row}");
    }
    let ledger = |all: &crate::lab::Snapped| all.get("ledger.jsonl").cloned();
    let after = rig.pc.nights.home.snap();
    assert_eq!(ledger(&after), ledger(&before), "only a commit changes it");
}

const PORT: &str = "That port is wrong, keep 8080 in every config file.";

/// The texts of the calls, and what was read, when every input that holds `BLOCKME` is blocked.
async fn unblocked(rig: &Rig, answer: Value) -> (Vec<Sent>, Tonight) {
    rig.sc.wild(move |sent| {
        if sent.text.contains("BLOCKME") {
            A::Blocked
        } else {
            A::Ok(answer.clone())
        }
    });
    let tonight = rig.read().await;
    (rig.sc.take(), tonight)
}

#[tokio::test(start_paused = true)]
async fn t07_a_planted_paste_cannot_take_the_correction_with_it() {
    let rig = Rig::new("d4t07");
    let retried = Ended {
        label: svapna_dream::Label::PassedAfterRetry,
        runs: 2,
        failed: 1,
        ..Ended::default()
    };
    let script = Script::new()
        .agent("I renamed the port to 9090.")
        .says(&[
            ("typed", PORT),
            ("pasted", "BLOCKME text that the provider refuses"),
        ])
        .agent("Fixed.")
        .ended(retried);
    let chat = rig.chat("alpha", 0, &script);
    rig.at(0);
    let kept = "The port is 8080 in every config file.";
    let quote = ("m2a", "keep 8080 in every config file");
    for (cites, is_kept) in [
        (vec![quote], true),
        (vec![quote, ("m2b", "text that the provider refuses")], true),
        (vec![quote, ("m1", "I renamed the port")], true),
        (vec![("m2b", "text that the provider refuses")], false),
        (vec![("m1", "I renamed the port")], false),
    ] {
        let given = answer([obs("convention", kept, &cites)]);
        let (sent, tonight) = unblocked(&rig, given).await;
        let forms: String = sent.iter().map(|one| one.form).collect();
        assert_eq!(forms, "FT", "{cites:?}");
        let want = lines(&[
            "[m2a | typed by the user]",
            &format!("| {PORT}"),
            "[f1 | facts from svapna]",
            "| label: passedAfterRetry; gate runs: 2; gate runs that failed: 1; loop guard stops: 0; discarded: no; kept back: no; undone: no; files changed: 1; memories shown: none; opened: none; declared: none; commands that failed twice or more: 0",
        ]);
        assert_eq!(sent[1].text, want);
        let read = &tonight.read;
        assert_eq!(read.watermarks, [(chat.clone(), 4)].into());
        assert_eq!(read.failed, BTreeMap::new());
        assert_eq!(read.observations.len(), usize::from(is_kept), "{cites:?}");
        for one in &read.observations {
            assert_eq!(one.citations.len(), 1, "what wasn't sent isn't cited");
        }
        end(&tonight);
    }
}

#[tokio::test(start_paused = true)]
async fn t64_a_planted_command_cannot_block_the_short_input() {
    let rig = Rig::new("d4t64");
    let kept = Ended {
        kept: true,
        ..Ended::default()
    };
    let script = Script::new()
        .typed("alpha: set the port, please.")
        .agent("Done.")
        .ended(kept)
        .typed(PORT)
        .agent("Fixed.")
        .ended(Ended::failing(&[("echo BLOCKME", 2)]));
    let chat = rig.chat("alpha", 0, &script);
    rig.at(0);
    let mut given = answer([obs(
        "convention",
        "The port is 8080 in every config file.",
        &[("m3", "keep 8080 in every config file")],
    )]);
    given["answers"] = json!([
        { "question": "q1", "corrects": true, "citation": cite("m3", "That port is wrong") }
    ]);
    given["bad_tasks"] = json!([bad_task("f2", "model", "f2", "echo BLOCKME")]);
    let (sent, tonight) = unblocked(&rig, given).await;
    let forms: String = sent.iter().map(|one| one.form).collect();
    assert_eq!(forms, "FT");
    let short = &sent[1].text;
    assert!(
        short.contains("commands that failed twice or more: 1\n"),
        "{short}"
    );
    let question = "[q1 | facts from svapna]\n| kept: the user chose Keep for task f1. It began with:\n| alpha: set the port, please.\n";
    assert!(short.ends_with(question), "{short}");
    assert_eq!(tonight.read.watermarks, [(chat.clone(), 6)].into());
    assert_eq!(tonight.read.observations.len(), 1);
    let words = svapna_dream::Words {
        task: task_id(0),
        chat,
        message: 4,
    };
    assert_eq!(tonight.read.words, [words]);
    assert!(tonight.read.causes.is_empty(), "the command wasn't sent");
    end(&tonight);
}

/// None of these is the part's fault, so four such nights leave nothing behind.
#[tokio::test(start_paused = true)]
async fn t09_what_is_not_a_failure_of_the_part() {
    let rows: [(&str, Vec<A>, Stop); 6] = [
        ("a", vec![A::NoBudget], Stop::Share),
        ("b", vec![A::Down], Stop::Retry),
        ("c", vec![A::BadKey], Stop::Over(Over::Auth)),
        ("d", vec![A::bad(), A::NoBudget], Stop::Share),
        ("d, down", vec![A::Blocked, A::Down], Stop::Retry),
        ("f", vec![A::Refused, A::NoBudget], Stop::Share),
    ];
    for (row, answers, stop) in rows {
        let mut rig = Rig::new("d4t09");
        let chat = rig.chat("alpha", 0, &lesson("alpha"));
        for night in 0..4 {
            rig.restart();
            rig.at(night);
            rig.sc.answer(answers.clone());
            let tonight = rig.read().await;
            rig.sc.take();
            assert_eq!(tonight.stop, Some(stop), "{row}");
            assert_eq!(rig.keys(&tonight.run), [""; 0], "{row}: no line");
            let nothing = svapna_dream::reading::Read {
                unread: [prj(PA)].into(),
                ..Default::default()
            };
            assert_eq!(tonight.read, nothing, "{row}");
            if stop == Stop::Retry {
                end(&tonight);
            } else {
                assert_eq!(rig.own(&rig.commit(tonight)), [""; 0], "{row}");
            }
        }
        rig.restart();
        rig.sc.answer([ok()]);
        let changes = rig.night(4).await;
        assert_eq!(rig.own(&changes), ["mark alpha 3"], "{row}");
        assert_eq!(rig.state().watermarks, [(chat, 3)].into(), "{row}");
        assert_eq!(rig.state().failed, BTreeMap::new(), "{row}");
    }
}

/// T-D4-26, with the lines read at the moment the next question leaves.
#[tokio::test(start_paused = true)]
async fn t26_what_the_trace_holds() {
    let rig = Rig::new("d4t26");
    let failed = Ended {
        label: svapna_dream::Label::Failed,
        runs: 1,
        failed: 1,
        ..Ended::default()
    };
    let script = lesson("alpha")
        .typed("Please keep the tabs in every file here, and test the parser.")
        .agent("I kept them.")
        .ended(failed);
    let chat = rig.chat("alpha", 0, &script);
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    let good = [
        obs("preference", PNPM, &[("m1", RULE)]),
        obs(
            "convention",
            "The files here keep their tabs.",
            &[("m3", "keep the tabs in every file here")],
        ),
    ];
    let lost = |n: usize, cites: &[(&str, &str)]| {
        obs(
            "preference",
            &format!("LOST-{n} is what the user wants."),
            cites,
        )
    };
    let long = format!("LOST-3 {}", "word ".repeat(80));
    let mut given = answer(good.into_iter().chain([
        lost(1, &[("m1", "LOST-1 was never said")]),
        lost(2, &[("m2", "I used pnpm.")]),
        obs("preference", &long, &[("m1", RULE)]),
        lost(4, &[]),
        lost(5, &[("m9", "LOST-5 has no message")]),
    ]));
    given["bad_tasks"] = json!([bad_task("f2", "model", "m3", "test the parser")]);
    given["raw"] = json!(RAW);
    let file = rig.pc.nights.home.d().join("runs");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    rig.sc.wild(move |sent| {
        let mut all = String::new();
        for run in std::fs::read_dir(&file).expect("runs").flatten() {
            let text = std::fs::read_to_string(run.path().join("observations.jsonl"));
            all.push_str(&text.unwrap_or_default());
        }
        sink.lock().expect("lines").push(all.lines().count());
        if sent.brief().ends_with("alpha") {
            A::Ok(given.clone())
        } else {
            A::bad()
        }
    });
    let tonight = rig.read().await;
    assert_eq!(
        *seen.lock().expect("lines"),
        [0, 1, 1],
        "each before the next"
    );
    let lines = rig.trace(&tonight.run);
    assert_eq!(rig.keys(&tonight.run), ["a:alpha:1:1", "f:beta:1:1"]);
    let kept = &lines[0].1;
    assert_eq!(
        (&kept["to"], &kept["chats"]),
        (&json!(6), &json!([chat.to_string()]))
    );
    assert_eq!(kept["observations"].as_array().map(Vec::len), Some(2));
    let dropped = kept["dropped"].as_object().expect("counts").values();
    assert_eq!(dropped.filter_map(Value::as_u64).sum::<u64>(), 5, "{kept}");
    let cause = kept["suspects"][0].to_string();
    assert!(cause.contains("\"model\""), "{cause}");
    assert!(!cause.contains("parser"), "no quote: {cause}");
    let mut failed = lines[1].1.as_object().expect("a line").clone();
    for own in ["v", "key", "chats"] {
        failed.remove(own);
    }
    let want = json!({ "day": "2026-12-22", "to": 3 });
    assert_eq!(Value::Object(failed), want);
    rig.commit(tonight);
    let all = rig.stored();
    for never in ["LOST-", RAW, "isn't JSON"] {
        assert!(!all.contains(never), "{never}");
    }
}

/// The largest answer there is loses observations from its end, and costs nothing more.
#[tokio::test(start_paused = true)]
async fn t26_an_answer_too_long_for_a_line() {
    let rig = Rig::new("d4t26b");
    let fish = |n| fill('\u{1F41F}', n);
    let asked = format!("{} Which one is it?", fish(1_400));
    // The question behind a short message is kept with it, and so is what stands around the quote.
    let script = Script::new()
        .typed("alpha: hello there, my friend.")
        .agent(&asked)
        .says(&[
            ("typed", "take the first one"),
            ("typed", &format!("keep it like this {}", fish(5_000))),
            ("typed", &format!("and also this one {}", fish(5_000))),
        ])
        .close();
    let chat = rig.chat("alpha", 0, &script);
    rig.at(0);
    let wish = |n: usize| {
        let claim = format!("Wish {n} {}", fish(280));
        let cites = [
            ("m3a", "take the first one"),
            ("m3b", "keep it like this"),
            ("m3c", "and also this one"),
        ];
        let when = fish(200);
        with(
            obs("preference", &claim, &cites),
            json!({ "applies_when": when }),
        )
    };
    rig.sc.answer([A::Ok(answer((0..20).map(wish)))]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha"], "once");
    assert_eq!(tonight.read.watermarks, [(chat, 4)].into());
    let line = rig.trace(&tonight.run)[0].1.clone();
    let size = line.to_string().len();
    let kept = tonight.read.observations.len();
    assert!(size <= 256 * 1024, "{size}");
    let one = serde_json::to_vec(&tonight.read.observations[0]).expect("JSON");
    if kept < 20 {
        assert!(size + one.len() > 240 * 1024, "one more would fit: {size}");
        let lost = line["trimmed"]["tooLong"].as_u64();
        assert_eq!(lost, Some(20 - u64::try_from(kept).expect("small")));
        assert!(
            tonight.read.observations[0]
                .claim
                .as_deref()
                .expect("a claim")
                .starts_with("Wish 0 ")
        );
    } else {
        panic!("20 observations take only {size} bytes, so this case shows nothing");
    }
}

/// T-D4-27 a to e and h: a cut night goes on where it was, and ends like one without a cut.
#[tokio::test(start_paused = true)]
async fn t27_nothing_is_paid_for_twice() {
    let answers = |n: usize| {
        let message = if n == 0 { "m1" } else { "m2" };
        A::Ok(learned(
            message,
            &format!("The user wants pnpm in part {n}."),
        ))
    };
    // What the first process gets, what the second one asks, and the part that failed.
    let rows: Vec<(&str, Vec<A>, Vec<A>, bool)> = vec![
        (
            "a",
            vec![answers(0), A::Down],
            vec![answers(1), answers(2)],
            false,
        ),
        ("c", vec![answers(0), A::bad(), A::bad()], vec![], true),
        ("d", vec![answers(0), answers(1), answers(2)], vec![], false),
    ];
    for (row, before, after, fails) in rows {
        let mut rig = Rig::new("d4t27");
        rig.chat("alpha", 0, &long("alpha", 3));
        rig.at(0);
        rig.sc.answer(before);
        let first = rig.read().await;
        let id = first.run.id().clone();
        rig.sc.take();
        drop(first);
        rig.restart();
        rig.sc.answer(after.clone());
        let tonight = rig.read().await;
        assert!(tonight.run.resumed(), "{row}");
        assert_eq!(*tonight.run.id(), id, "{row}");
        assert_eq!(rig.sc.asked().len(), after.len(), "{row}");
        let mut known: Vec<&str> = tonight
            .read
            .observations
            .iter()
            .map(|one| &*one.id)
            .collect();
        known.sort_unstable();
        known.dedup();
        let want = if fails { 1 } else { 3 };
        assert_eq!(
            (known.len(), tonight.read.observations.len()),
            (want, want),
            "{row}"
        );
        let changes = rig.own(&rig.commit(tonight));
        if fails {
            assert_eq!(
                changes,
                ["failed alpha 5 8 2026-12-22", "mark alpha 4"],
                "{row}"
            );
        } else {
            assert_eq!(changes, ["mark alpha 12"], "{row}");
        }
    }
}

/// T-D4-27 b: the process ends while a call is out, so its answer never comes.
#[tokio::test(start_paused = true)]
async fn t27_a_cut_while_a_call_is_out() {
    let mut rig = Rig::new("d4t27b");
    rig.chat("alpha", 0, &long("alpha", 2));
    rig.at(0);
    rig.sc
        .answer([A::Ok(learned("m1", PNPM)), A::Ok(learned("m2", PNPM))]);
    let mut cut = Box::pin(rig.try_read());
    let done = std::future::poll_fn(|cx| {
        let _ = cut.as_mut().poll(cx);
        std::task::Poll::Ready(())
    });
    done.await;
    drop(cut);
    let asked = rig.sc.asked().len();
    rig.restart();
    let missing = 2 - asked.min(2);
    rig.sc.wild(lesson_of);
    let tonight = rig.read().await;
    let again = rig.sc.asked().len();
    assert!(again >= missing, "{asked} before, {again} after");
    let keys = rig.keys(&tonight.run);
    assert_eq!(keys, ["a:alpha:1:1", "a:alpha:5:1"], "each once");
    assert_eq!(rig.own(&rig.commit(tonight)), ["mark alpha 8"]);
}

/// T-D4-27 e: the chat goes on between the two halves, and the stored answer counts up to its own end.
#[tokio::test(start_paused = true)]
async fn t27_a_chat_that_grew_between_the_two_halves() {
    let mut rig = Rig::new("d4t27e");
    let script = lesson("alpha");
    let chat = rig.chat("alpha", 0, &script);
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc.answer([ok(), A::Down]);
    drop(rig.read().await);
    rig.sc.take();
    let more = script.typed("alpha: one more thing").agent("Done.").close();
    more.go_on(&rig.pc, &chat, 3, crate::stored::Place::default());
    rig.restart();
    rig.at(0);
    rig.sc.answer([A::nothing(), ok()]);
    let tonight = rig.read().await;
    let sent = rig.sc.take();
    let asked: Vec<String> = sent.iter().map(Sent::brief).collect();
    assert_eq!(asked, ["F alpha", "F beta"], "the rest, and the other chat");
    assert!(!sent[0].text.contains(RULE), "{}", sent[0].text);
    assert_eq!(claims(&tonight.read), [PNPM, PNPM]);
    let changes = rig.own(&rig.commit(tonight));
    assert_eq!(changes, ["mark alpha 6", "mark beta 3"]);
}

/// T-D4-27 h: the commit is refused by a full disk, and the next try pays nothing.
#[tokio::test(start_paused = true)]
async fn t27_a_commit_that_fails_goes_on_with_its_answers() {
    let mut rig = Rig::new("d4t27h");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    rig.sc.answer([ok()]);
    let mut tonight = rig.read().await;
    rig.sc.take();
    let changes = rig.changes(&mut tonight, &std::collections::BTreeSet::new());
    rig.pc.nights.w.seam.refuse("write runs/R/result.json");
    let base = rig.pc.nights.w.at();
    let failed = tonight
        .run
        .commit(base, |_| Ok(crate::lab::only(changes.clone())));
    assert!(failed.is_err(), "{failed:?}");
    rig.pc.nights.w.seam.calm();
    drop(tonight);
    rig.restart();
    assert_eq!(rig.state().watermarks, BTreeMap::new());
    let mut again = rig.read().await;
    assert_eq!(rig.sc.asked(), [""; 0]);
    let same = rig.changes(&mut again, &std::collections::BTreeSet::new());
    assert_eq!(same, changes);
    assert_eq!(rig.own(&rig.commit(again)), ["mark alpha 3"]);
}

/// An answer stored under other rules is no answer.
#[tokio::test(start_paused = true)]
async fn t27_another_version_asks_anew() {
    let rig = Rig::new("d4t27v");
    let chat = rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    let run = rig.pc.nights.w.begin(svapna_dream::Trigger::Schedule);
    let run = run.expect("begin");
    let old = json!({ "to": 3, "observations": [], "suspects": [], "answers": [], "dropped": {}, "trimmed": {}, "short": {} });
    for kind in ["a", "f"] {
        let key = format!("{kind}:{chat}:1:{LOGIC}0");
        let fields = crate::lab::object(old.clone());
        run.append(
            Trace::Observations,
            &key,
            std::slice::from_ref(&chat),
            fields,
        )
        .expect("a line");
    }
    drop(run);
    rig.sc.answer([ok()]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha"]);
    assert_eq!(claims(&tonight.read), [PNPM]);
}

/// T-D4-72: what comes before a part that is refused twice, whether the probe is sent, and the end.
#[tokio::test(start_paused = true)]
async fn t72_a_refused_request_and_the_probe() {
    let no = || A::Refused;
    let twice = |more: A| vec![no(), no(), more, A::nothing()];
    let failed = |more: &[&str]| -> Vec<String> {
        let mut all = vec!["failed alpha 1 3 2026-12-22".to_owned()];
        all.extend(more.iter().map(|line| (*line).to_owned()));
        all.sort();
        all
    };
    let forms = ["F alpha", "T alpha", "P", "F beta"];
    let read = failed(&["mark beta 3"]);
    let nothing = Vec::new();
    let rows: Vec<(&str, Vec<A>, &[&str], Vec<String>)> = vec![
        ("a", twice(A::nothing()), &forms, read.clone()),
        ("b, not JSON", twice(A::bad()), &forms, read.clone()),
        ("b, blocked", twice(A::Blocked), &forms, read.clone()),
        ("b, cut", twice(A::Cut("{".to_owned())), &forms, read),
        ("c", vec![no(), no(), no()], &forms[..3], nothing.clone()),
        (
            "h",
            vec![no(), no(), A::nothing(), no(), no()],
            &["F alpha", "T alpha", "P", "F beta", "T beta"],
            failed(&["failed beta 1 3 2026-12-22"]),
        ),
        (
            "i, no budget",
            vec![no(), no(), A::NoBudget],
            &forms[..2],
            nothing.clone(),
        ),
        (
            "i, down",
            vec![no(), no(), A::Down],
            &forms[..3],
            nothing.clone(),
        ),
        ("i, key", vec![no(), no(), A::BadKey], &forms[..3], nothing),
    ];
    let mut wrong = Vec::new();
    for (row, answers, asked, events) in rows {
        let rig = Rig::new("d4t72");
        rig.chat("alpha", 0, &lesson("alpha"));
        rig.chat("beta", 10, &lesson("beta"));
        rig.sc.answer(answers);
        rig.at(0);
        let tonight = rig.read().await;
        let is_over = events.is_empty();
        let sent = rig.sc.take();
        let got: Vec<String> = sent.iter().map(Sent::brief).collect();
        let keys = rig.keys(&tonight.run);
        let has_line = keys.iter().any(|key| key == "p:1");
        let stop = tonight.stop;
        if let Some(probe) = sent.iter().find(|one| one.form == 'P') {
            assert_eq!(probe.text, PROBE);
            let same = |field: &str| probe.body[field] == sent[0].body[field];
            assert!(
                same("systemInstruction") && same("generationConfig"),
                "{row}"
            );
        }
        let changes = rig.own(&rig.commit(tonight));
        let is_stopped = stop.is_some() == is_over;
        let is_probed = !is_over && !has_line && row != "b, blocked";
        if got != asked || changes != events || !is_stopped || is_probed {
            wrong.push(format!("{row}: {got:?}, {keys:?}, {stop:?}, {changes:?}"));
        }
        if row == "c" {
            assert_eq!(stop, Some(Stop::Retry));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-D4-72 c: a form that nobody takes is never held against a part.
#[tokio::test(start_paused = true)]
async fn t72_four_nights_of_a_refused_form() {
    let mut rig = Rig::new("d4t72c");
    rig.chat("alpha", 0, &lesson("alpha"));
    for night in 0..4 {
        rig.restart();
        rig.sc.answer([A::Refused, A::Refused, A::Refused]);
        assert_eq!(rig.night(night).await, []);
        assert_eq!(rig.sc.asked(), ["F alpha", "T alpha", "P"]);
    }
    assert_eq!(rig.state().failed, BTreeMap::new());
    rig.sc.answer([ok()]);
    assert_eq!(rig.own(&rig.night(4).await), ["mark alpha 3"]);
}

/// T-D4-72 d and e: once the provider has answered anything, a refusal is the part's own.
#[tokio::test(start_paused = true)]
async fn t72_after_an_answer_there_is_no_probe() {
    for (row, first) in [
        ("d", vec![A::nothing()]),
        ("e", vec![A::Blocked, A::bad(), A::bad()]),
    ] {
        let rig = Rig::new("d4t72d");
        rig.chat("alpha", 0, &lesson("alpha"));
        rig.chat("beta", 10, &lesson("beta"));
        let calls = first.len();
        rig.sc
            .answer(first.into_iter().chain([A::Refused, A::Refused]));
        rig.at(0);
        let tonight = rig.read().await;
        let sent = rig.sc.asked();
        assert_eq!(sent[calls..], ["F beta", "T beta"], "{row}");
        assert_eq!(tonight.stop, None, "{row}");
        let events = rig.own(&rig.commit(tonight));
        let want = "failed beta 1 3 2026-12-22";
        assert!(events.iter().any(|line| line == want), "{row}: {events:?}");
    }
}

/// T-D4-72 f and g: so do the answers from before a restart.
#[tokio::test(start_paused = true)]
async fn t72_stored_answers_count_after_a_restart() {
    let mut rig = Rig::new("d4t72f");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc.answer([A::nothing(), A::Down]);
    drop(rig.read().await);
    rig.sc.take();
    rig.restart();
    rig.sc.answer([A::Refused, A::Refused]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F beta", "T beta"], "f");
    let events = rig.own(&rig.commit(tonight));
    assert_eq!(events, ["failed beta 1 3 2026-12-22", "mark alpha 3"]);

    let mut rig = Rig::new("d4t72g");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc
        .answer([A::Refused, A::Refused, A::nothing(), A::Down]);
    drop(rig.read().await);
    rig.sc.take();
    rig.restart();
    rig.sc.answer([A::Refused, A::Refused]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F beta", "T beta"], "g");
    let events = rig.own(&rig.commit(tonight));
    let want = ["failed alpha 1 3 2026-12-22", "failed beta 1 3 2026-12-22"];
    assert_eq!(events, want);
}

/// T-D4-72 g: a probe that was blocked is an answer too, and one probe is enough for a run (RD6).
#[tokio::test(start_paused = true)]
async fn t72_a_blocked_probe_counts_after_a_restart() {
    let mut rig = Rig::new("d4t72k");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc
        .answer([A::Refused, A::Refused, A::Blocked, A::NoBudget]);
    drop(rig.read().await);
    assert_eq!(rig.sc.asked(), ["F alpha", "T alpha", "P"]);
    rig.restart();
    rig.sc.wild(|sent| {
        if sent.form == 'P' {
            A::nothing()
        } else {
            A::Refused
        }
    });
    drop(rig.read().await);
    assert_eq!(rig.sc.asked(), ["F beta", "T beta"], "no second probe");
}

/// T-D4-72 j: two parts refused one after the other end the run (D6 C7), and the next try goes on after the first.
#[tokio::test(start_paused = true)]
async fn t72_two_refused_parts_in_a_row() {
    for (row, second, end) in [
        ("read", vec![A::nothing()], "mark gamma 3"),
        (
            "refused again",
            vec![A::Refused, A::Refused],
            "failed gamma 1 3 2026-12-22",
        ),
    ] {
        let mut rig = Rig::new("d4t72j");
        for (first, name) in [(0, "alpha"), (10, "beta"), (20, "gamma")] {
            rig.chat(name, first, &lesson(name));
        }
        rig.at(0);
        rig.sc
            .answer([A::nothing(), A::Refused, A::Refused, A::Refused]);
        let tonight = rig.read().await;
        let asked = ["F alpha", "F beta", "T beta", "F gamma"];
        assert_eq!(rig.sc.asked(), asked, "{row}");
        assert_eq!(tonight.stop, Some(Stop::Retry), "{row}");
        assert_eq!(
            rig.keys(&tonight.run),
            ["a:alpha:1:1", "f:beta:1:1"],
            "{row}"
        );
        drop(tonight);
        rig.restart();
        let texts = &["F gamma", "T gamma"][..second.len()];
        rig.sc.answer(second);
        let tonight = rig.read().await;
        assert!(tonight.run.resumed(), "{row}");
        assert_eq!(rig.sc.asked(), texts, "{row}: nothing is asked again");
        assert_eq!(tonight.stop, None, "{row}");
        let events = rig.own(&rig.commit(tonight));
        let mut want = vec!["failed beta 1 3 2026-12-22", "mark alpha 3", end];
        want.sort_unstable();
        assert_eq!(events, want, "{row}");
    }
}
