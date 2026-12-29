//! Answers that can't be used, a skeptic without its model, and secrets (T-D5-24, 26 and 29).

use serde_json::{Value, json};
use svapna_dream::debate::{Came, Written};
use svapna_dream::grouping::{Candidate, Texts};
use svapna_dream::{Over, Stop};
use svapna_memory::RedactionValues;

use crate::cast::*;
use crate::rig::*;
use crate::say::*;

const SECRET: &str = "SECRET-9f21";
const READY: &str = "ready preference project";

fn text(answer: &Value) -> A {
    A::Text(answer.to_string())
}

fn without(mut answer: Value, name: &str) -> Value {
    let fields = answer.as_object_mut().expect("an object");
    fields.remove(name).expect("it was there");
    answer
}

/// Bytes of the run's own file of answers.
fn on_disk(rig: &Rig) -> String {
    let mut all = String::new();
    for file in files(&rig.pc.nights.home.d().join("runs")) {
        all.push_str(&String::from_utf8_lossy(&file.1));
    }
    all
}

fn files(folder: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten() {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            all.extend(files(&path));
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            all.push((path, bytes));
        }
    }
    all
}

#[tokio::test(start_paused = true)]
async fn t24_a_bad_answer_is_asked_again_once() {
    let mut rig = Rig::new("d5t24");
    let good = || three(&memory(&PNPM), &val("accept"));
    let [adv_ok, ske_ok, val_ok] = good();
    let (adv, ske, val) = (adv(&memory(&PNPM)), ske(), val("accept"));
    let cut = |answer: &Value| A::Cut(answer.to_string());
    let bad = |fields: Value| A::BadRole(but(&val, fields));
    let own = |fields: Value| {
        let memory = but(&memory(&PNPM), fields);
        text(&but(&adv, json!({ "memory": memory })))
    };
    let advocate = [
        A::bad(),
        cut(&adv),
        text(&without(adv.clone(), "argument")),
        text(&without(adv.clone(), "memory")),
        text(&but(&adv, json!({ "argument": " " }))),
        text(&but(&adv, json!({ "argument": 7 }))),
        text(&but(&adv, json!({ "memory": null }))),
        text(&but(
            &adv,
            json!({ "memory": without(memory(&PNPM), "scope") }),
        )),
        own(json!({ "kind": "index" })),
        own(json!({ "kind": "rule" })),
        own(json!({ "scope": "everywhere" })),
        own(json!({ "title": null })),
        A::Text(format!("```json\n{adv}\n```")),
        A::Text(format!("{adv}{adv}")),
        A::Text(String::new()),
    ];
    let skeptic = [
        A::bad(),
        cut(&ske),
        text(&json!({ "argument": "" })),
        text(&json!({ "argument": "\n\t " })),
        text(&json!({})),
        text(&json!({ "argument": ["No."] })),
    ];
    let validator = [
        bad(json!({ "verdict": "maybe" })),
        bad(json!({ "verdict": "Accept" })),
        bad(json!({ "reason_code": "because" })),
        bad(json!({ "reason_code": null })),
        A::BadRole(without(val.clone(), "standing_rule")),
        A::BadRole(without(val.clone(), "reply_supported")),
        A::BadRole(without(val.clone(), "everywhere")),
        A::BadRole(without(val.clone(), "action_habit")),
        A::BadRole(without(val.clone(), "contradicts")),
        A::BadRole(without(val.clone(), "memory")),
        A::BadRole(without(val.clone(), "reason_code")),
        text(&without(val.clone(), "citations")),
        bad(json!({ "standing_rule": "yes" })),
        bad(json!({ "action_habit": 1 })),
        bad(json!({ "contradicts": "m1" })),
        bad(json!({ "contradicts": ["m1"] })),
        bad(json!({ "contradicts": ["s1"] })),
        bad(json!({ "citations": null })),
        bad(json!({ "citations": cite("s9", "use pnpm here.") })),
        bad(json!({ "citations": cite("s1", "use pnpm there.") })),
        bad(json!({ "verdict": "accept_with_rewrite" })),
        bad(json!({ "verdict": "reject", "memory": memory(&PNPM) })),
        A::BadRole(rewrite(&without(memory(&PNPM), "body"))),
        A::BadRole(rewrite(&but(&memory(&PNPM), json!({ "kind": "index" })))),
        A::Cut(val.to_string()),
    ];
    let bad = [advocate.to_vec(), skeptic.to_vec(), validator.to_vec()];
    for (at, bad) in bad.into_iter().enumerate() {
        for bad in bad {
            let row = format!("{bad:?}");
            rig.clear();
            rig.put([put(&cand(C1, &PNPM, TWO))]);
            let mut answers = good().to_vec();
            answers.insert(at, bad);
            rig.sc.answer(answers);
            let out = rig.debates(0, &[]).await;
            assert_eq!(out.asked(), ["AASV", "ASSV", "ASVV"][at], "{row}");
            assert_eq!(out.sent[at].body, out.sent[at + 1].body, "{row}");
            assert_eq!(ended(&out), READY, "{row}");
            assert_eq!(out.told("d:").len(), 3, "{row}: only the good ones");
            assert_eq!(out.told("b:").len(), 0, "{row}");
        }
    }

    rig.clear();
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    rig.sc
        .answer([A::bad(), adv_ok, A::bad(), ske_ok, A::bad(), val_ok]);
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("AASSVV", READY), "f");

    rig.clear();
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    let more = json!({ "sources": 9, "state": "live", "node": "k3m9q2xa" });
    let mut answers = good();
    answers[2] = A::Role(but(&val, more));
    rig.sc.answer(answers);
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY), "j");
}

#[tokio::test(start_paused = true)]
async fn t24_two_bad_answers_wait_for_the_next_night() {
    let mut rig = Rig::new("d5t24b");
    let [adv_ok, ske_ok, _] = three(&memory(&PNPM), &val("accept"));
    let marker = "MARKER of a bad answer";
    let bad = || A::Text(format!("{marker}{{"));
    let unknown = says("reject", json!({ "citations": cite("s9", marker) }));
    let unknown = || A::BadRole(unknown.clone());
    for (row, answers, asked) in [
        ("b", vec![A::Cut(marker.to_owned()), bad()], "AA"),
        ("c", vec![adv_ok.clone(), bad(), bad()], "ASS"),
        ("e", vec![adv_ok, ske_ok, unknown(), unknown()], "ASVV"),
    ] {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, TWO))]);
        rig.sc.answer(answers);
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), (asked, "nothing"), "{row}");
        assert!(out.debated.given_up.is_empty(), "{row}");
        assert_eq!(stands(&rig.one(&PNPM)), "open failed 1", "{row}");
        let marks = out.told("b:");
        assert_eq!(marks.len(), 1, "{row}");
        assert!(
            !on_disk(&rig).contains(marker),
            "{row}: a bad answer is kept"
        );
        rig.sc.answer(three(&memory(&PNPM), &val("accept")));
        let out = rig.debates(1, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY), "{row}");
        assert_eq!(stands(&rig.one(&PNPM)), "open(accept)", "{row}");
    }
}

/// A command that the user typed, in what the debates about a text given back rest on.
fn tested() -> Candidate {
    let proofs = vec![
        saying(
            &PNPM,
            "TK2 d0 typed @15:00",
            "Run `pnpm test --run` before you finish.",
        ),
        saying(&PNPM, "TK1 d0 typed", "always the tests first"),
    ];
    resting(cand(C1, &PNPM, TWO), proofs)
}

fn with_command() -> Value {
    body("Run `pnpm test --run` before the end.")
}

/// The same memory without its backticks.
fn bare(memory: &Value) -> Value {
    let text = memory.to_string().replace('`', "");
    serde_json::from_str(&text).expect("JSON")
}

fn texts(memory: &Value) -> Texts {
    let written: Written = serde_json::from_value(memory.clone()).expect("a memory");
    written.texts()
}

/// The text that the only debate of a night accepted.
fn accepted(out: &Out) -> Texts {
    let mut all = out.debated.outcomes.values();
    match all.next().map(|one| &one.came) {
        Some(Came::Ready(ready) | Came::Short(ready)) => ready.texts.clone(),
        other => panic!("nothing was accepted: {other:?}"),
    }
}

/// The verdict and the memory that the run keeps of the validator's answer.
fn kept(out: &Out) -> (String, Value) {
    let mut own = out.trace.iter();
    let own = own.find(|(key, _)| key.starts_with("d:") && key.contains(":validator:"));
    let answer = &own.expect("the validator's line").1["kept"]["answer"];
    let verdict = answer["verdict"].as_str().expect("a verdict");
    (verdict.to_owned(), answer["memory"].clone())
}

/// The advocate's own text is a yes, whichever accepting word comes with it (DB7, rows k to n).
#[tokio::test(start_paused = true)]
async fn t24_a_text_given_back_is_a_yes() {
    let mut rig = Rig::new("d5t24k");
    let own = with_command();
    let now = at(0, "22:05");
    for (row, verdict, given) in [
        ("k", "accept", own.clone()),
        ("l", "accept", bare(&own)),
        ("m", "accept_with_rewrite", own.clone()),
        ("n", "accept_with_rewrite", bare(&own)),
    ] {
        rig.clear();
        rig.put([put(&tested())]);
        rig.sc
            .answer(three(&own, &says(verdict, json!({ "memory": given }))));
        let (run, first) = rig.try_debates(&now, 0, &[]).await;
        assert_eq!((&*first.asked(), &*ended(&first)), ("ASV", READY), "{row}");
        assert_eq!(accepted(&first), texts(&own), "{row}: byte for byte");
        assert_eq!(kept(&first), ("accept".to_owned(), Value::Null), "{row}");
        assert_eq!(first.told("b:").len(), 0, "{row}");

        drop(run);
        rig.restart();
        let (run, again) = rig.try_debates(&now, 0, &[]).await;
        assert!(run.resumed(), "{row}");
        assert_eq!(again.calls(), 0, "{row}: asked again after a restart");
        assert_eq!(again.debated, first.debated, "{row}");
        rig.end(run, again);
        assert_eq!(stands(&rig.one(&PNPM)), "open(accept)", "{row}");
    }
}

/// Any other memory beside a verdict that needs none is a bad answer (rows o to q).
#[tokio::test(start_paused = true)]
async fn t24_another_text_beside_a_yes_is_bad() {
    let mut rig = Rig::new("d5t24o");
    let own = with_command();
    let ready = |rig: &mut Rig, answers: Vec<A>| {
        rig.clear();
        rig.put([put(&tested())]);
        rig.sc.answer([A::Role(adv(&own)), A::Role(ske())]);
        rig.sc.answer(answers);
    };
    let mut others: Vec<Value> = ["title", "summary", "open_when", "body"]
        .map(|name| {
            let text = own[name].as_str().expect("a text");
            but(&own, json!({ name: format!("Always {text}") }))
        })
        .into();
    others.push(but(&own, json!({ "kind": "convention" })));
    others.push(but(&own, json!({ "scope": "user" })));
    others.push(but(&bare(&own), json!({ "kind": "convention" })));
    for other in &others {
        let bad = A::BadRole(says("accept", json!({ "memory": other })));
        ready(&mut rig, vec![bad, A::Role(val("accept"))]);
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("ASVV", READY), "{other}");
        assert_eq!(out.sent[2].body, out.sent[3].body, "{other}");
        assert_eq!(accepted(&out), texts(&own), "{other}");
    }

    for (verdict, wanted) in [
        ("not_yet", "notYet not_shown_lasting"),
        ("reject", "refused one_time_by_nature"),
    ] {
        for given in [own.clone(), bare(&own)] {
            let bad = A::BadRole(says(verdict, json!({ "memory": given })));
            ready(&mut rig, vec![bad, A::Role(val(verdict))]);
            let out = rig.debates(0, &[]).await;
            assert_eq!((&*out.asked(), &*ended(&out)), ("ASVV", wanted), "{given}");
        }
    }

    let bad = A::BadRole(says("accept", json!({ "memory": others[3] })));
    ready(&mut rig, vec![bad.clone(), bad]);
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASVV", "nothing"), "s");
    assert_eq!(out.told("b:").len(), 1, "s");
    assert_eq!(stands(&rig.one(&PNPM)), "open failed 1", "s");
}

/// One word or a narrower scope makes it a text of the validator's own (row r).
#[tokio::test(start_paused = true)]
async fn t24_a_rewrite_by_one_word_stays_one() {
    let mut rig = Rig::new("d5t24w");
    let own = with_command();
    let word = body("Run `pnpm test --run` before each end.");
    let wide = but(&own, json!({ "scope": "user" }));
    for (row, advocated, rewritten) in [("a word", &own, &word), ("a scope", &wide, &own)] {
        rig.clear();
        rig.put([put(&tested())]);
        rig.sc.answer(three(advocated, &rewrite(rewritten)));
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY), "{row}");
        assert_eq!(accepted(&out), texts(rewritten), "{row}");
        let wanted = ("accept_with_rewrite".to_owned(), rewritten.clone());
        assert_eq!(kept(&out), wanted, "{row}");
    }
}

/// Backticks that the validator adds make it another text, so a repaired command isn't lost (rows u and v).
#[tokio::test(start_paused = true)]
async fn t24_added_backticks_are_another_text() {
    let mut rig = Rig::new("d5t24u");
    let repaired = with_command();
    let own = bare(&repaired);
    rig.put([put(&tested())]);
    rig.sc.answer(three(&own, &rewrite(&repaired)));
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY), "u");
    assert_eq!(accepted(&out), texts(&repaired), "u");
    let wanted = ("accept_with_rewrite".to_owned(), repaired.clone());
    assert_eq!(kept(&out), wanted, "u");

    rig.clear();
    rig.put([put(&tested())]);
    let bad = A::BadRole(says("accept", json!({ "memory": repaired })));
    rig.sc.answer([A::Role(adv(&own)), A::Role(ske()), bad]);
    rig.sc.answer([A::Role(val("accept"))]);
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASVV", "again"), "v");
    assert_eq!(out.sent[2].body, out.sent[3].body, "v");
    assert_eq!(kept(&out), ("accept".to_owned(), Value::Null), "v");
}

/// A text given back says no more than the verdict beside it (row t).
#[tokio::test(start_paused = true)]
async fn t24_a_text_given_back_states_no_rule() {
    let mut rig = Rig::new("d5t24t");
    let own = with_command();
    let words = "Run `pnpm test --run` before you finish.";
    let once = saying(&PNPM, "TK1 d0 typed +rule", words);
    let once = resting(cand(C1, &PNPM, RULED), vec![once]);
    for verdict in ["accept", "accept_with_rewrite"] {
        for given in [own.clone(), bare(&own)] {
            rig.clear();
            rig.put([put(&once)]);
            rig.sc
                .answer(three(&own, &says(verdict, json!({ "memory": given }))));
            let out = rig.debates(0, &[]).await;
            let wanted = ("ASV", "short preference project");
            assert_eq!((&*out.asked(), &*ended(&out)), wanted, "{verdict}: {given}");
            assert_eq!(accepted(&out), texts(&own), "{verdict}: {given}");
        }
    }
}

/// The mark of the second bad answer holds for the night, also after a restart (DB6).
#[tokio::test(start_paused = true)]
async fn t24_a_restart_asks_no_bad_question_again() {
    let mut rig = Rig::new("d5t24r");
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    let [adv, ..] = three(&memory(&PNPM), &val("accept"));
    rig.sc.answer([adv, A::bad(), A::bad()]);
    let now = at(0, "22:05");
    let (run, first) = rig.try_debates(&now, 0, &[]).await;
    drop(run);
    rig.restart();
    let (run, out) = rig.try_debates(&now, 0, &[]).await;
    assert!(run.resumed());
    assert_eq!((out.calls(), &*ended(&out)), (0, "nothing"));
    let [(key, mark)] = &out
        .trace
        .iter()
        .filter(|(key, _)| key.starts_with("b:"))
        .collect::<Vec<_>>()[..]
    else {
        panic!("one mark: {:?}", out.trace);
    };
    assert!(key.starts_with(&format!("b:d:{C1}:")) && key.contains(":skeptic:"));
    let own = mark.as_object().expect("a line");
    let own: Vec<&str> = own.keys().map(String::as_str).collect();
    let advocate = first.told(&format!("d:{C1}:"));
    assert!(
        own.iter().all(|name| ["key", "chats", "v"].contains(name)),
        "more than a mark: {own:?}, an answer is {}",
        advocate[0]
    );
    rig.end(run, out);
    assert_eq!(stands(&rig.one(&PNPM)), "open failed 1");
}

#[tokio::test(start_paused = true)]
async fn t26_the_skeptics_own_model() {
    let mut rig = Rig::new("d5t26");
    rig.skeptic = OTHER;
    let ready = |rig: &mut Rig| {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, TWO))]);
    };
    let models = |out: &Out| -> Vec<String> {
        out.sent
            .iter()
            .map(|sent| format!("{} {}", sent.who, sent.model.trim_start_matches("gemini-")))
            .collect()
    };
    ready(&mut rig);
    let [adv, ske, val] = three(&memory(&PNPM), &val("accept"));
    let answers = [adv.clone(), A::Quota, ske.clone(), val.clone()];
    rig.sc.answer(answers);
    let out = rig.debates(0, &[]).await;
    assert_eq!(
        models(&out),
        ["A helium", "S other", "S helium", "V helium"],
        "a"
    );
    assert_eq!(out.sent[1].body, out.sent[2].body, "a");
    assert_eq!((&*ended(&out), out.replaced), (READY, true), "a");

    for (row, answers, stop) in [
        ("b", vec![A::Quota, A::Quota], Stop::Over(Over::Quota)),
        ("b, no answer at all", vec![A::Down], Stop::Retry),
    ] {
        ready(&mut rig);
        rig.sc.answer([adv.clone()]);
        rig.sc.answer(answers);
        let out = rig.debates(1, &[]).await;
        assert!(!out.asked().contains('V'), "{row}");
        assert_eq!((&*ended(&out), out.stop), ("nothing", Some(stop)), "{row}");
        assert_eq!(stands(&rig.one(&PNPM)), "open", "{row}: not a failed night");
    }

    ready(&mut rig);
    let none = A::Role(json!({ "argument": "No real objection." }));
    rig.sc.answer([adv, none, val]);
    let out = rig.debates(2, &[]).await;
    assert_eq!(models(&out), ["A helium", "S other", "V helium"], "c");
    assert_eq!((&*ended(&out), out.replaced), (READY, false), "c");
}

#[tokio::test(start_paused = true)]
async fn t29_a_secret_in_an_answer() {
    let key = "-----BEGIN PRIVATE KEY-----";
    let leaks = |rig: &Rig, value: &str| {
        let home = rig.pc.nights.home.lab.home.clone();
        let all = files(&home).into_iter();
        let has = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains(value);
        let all = all.filter(|(_, bytes)| has(bytes));
        all.map(|(path, _)| path).collect::<Vec<_>>()
    };
    let secret = body(&format!("Log in with {SECRET} first."));
    let marked = but(
        &memory(&PNPM),
        json!({ "summary": format!("The user has {key}") }),
    );
    let [good, ske, val] = three(&memory(&PNPM), &val("accept"));
    for (row, answers, asked, value) in [
        ("a", vec![A::Role(adv(&secret))], "A", SECRET),
        (
            "c",
            vec![good.clone(), ske.clone(), A::Role(rewrite(&secret))],
            "ASV",
            SECRET,
        ),
        ("e", vec![A::Role(adv(&marked))], "A", key),
    ] {
        let mut rig = Rig::new("d5t29");
        rig.values = RedactionValues::new(vec![("KEY".to_owned(), SECRET.to_owned())]);
        rig.put([put(&cand(C1, &PNPM, TWO))]);
        rig.sc.answer(answers);
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), (asked, "nothing"), "{row}");
        assert_eq!(out.debated.given_up.len(), 1, "{row}");
        assert_eq!(
            stands(&rig.one(&PNPM)),
            "refused(failedCheck failedCheck)",
            "{row}"
        );
        assert_eq!(rig.debates(1, &[]).await.calls(), 0, "{row}");
        assert_eq!(
            leaks(&rig, value),
            [""; 0].map(std::path::PathBuf::from),
            "{row}"
        );
    }

    // b: an argument goes on without its text, whichever role wrote it.
    let hot = json!({ "argument": format!("It says {SECRET} aloud.") });
    let both = but(&adv(&memory(&PNPM)), hot.clone());
    for (row, answers) in [
        ("b", [good, A::Role(hot), val.clone()]),
        ("b, the advocate's", [A::Role(both), ske, val]),
    ] {
        let mut rig = Rig::new("d5t29b");
        rig.values = RedactionValues::new(vec![("KEY".to_owned(), SECRET.to_owned())]);
        rig.put([put(&cand(C1, &PNPM, TWO))]);
        rig.sc.answer(answers);
        let out = rig.debates(0, &[]).await;
        assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY), "{row}");
        for sent in &out.sent {
            assert!(!sent.body.to_string().contains(SECRET), "{row}");
        }
        assert_eq!(
            leaks(&rig, SECRET),
            [""; 0].map(std::path::PathBuf::from),
            "{row}"
        );
    }
}

/// d, as AF3's rule alone, in each of the four texts.
#[test]
fn t29_the_rule_alone() {
    let values = RedactionValues::new(vec![("KEY".to_owned(), SECRET.to_owned())]);
    let one = cand(C1, &PNPM, TWO);
    for name in ["title", "summary", "open_when", "body"] {
        let text = format!("Log in with {SECRET} first.");
        let memory = but(&memory(&PNPM), json!({ name: text }));
        let out = judge_with(&one, 0, &memory, &val("accept"), &values);
        assert_eq!(end(&out.came), "failed", "{name}");
        let out = judge_with(&one, 0, &memory, &val("not_yet"), &values);
        assert_eq!(
            end(&out.came),
            "notYet not_shown_lasting",
            "{name}: AF2 first"
        );
    }
}

/// A case that holds a secret learned since is never sent (DB6).
#[tokio::test(start_paused = true)]
async fn t29_a_secret_in_the_case() {
    let mut rig = Rig::new("d5t29c");
    rig.values = RedactionValues::new(vec![("KEY".to_owned(), SECRET.to_owned())]);
    let text = format!("Use pnpm with {SECRET} here.");
    let source = |source: &str| saying(&PNPM, source, &text);
    let plain = || cand(C1, &PNPM, TWO);
    let mut rows = vec![("nothing", plain(), false)];
    let with_one = |change: &dyn Fn(&mut svapna_dream::grouping::Candidate)| with(plain(), change);
    rows.push((
        "a claim",
        with_one(&|one| one.claim = Some(text.clone())),
        true,
    ));
    rows.push((
        "a hint",
        with_one(&|one| one.applies_when.clone_from(&text)),
        true,
    ));
    rows.push((
        "a source",
        with_one(&|one| one.proofs[0] = source("TK1 d0 typed")),
        true,
    ));
    rows.push((
        "what is against it",
        with_one(&|one| one.against = vec![source("TK8 d0 typed")]),
        true,
    ));
    let question = |one: &mut svapna_dream::grouping::Candidate| {
        one.proofs[1] = asked(one.proofs[1].clone(), &text);
    };
    rows.push(("a question", with_one(&question), true));
    for (row, one, is_secret) in rows {
        rig.clear();
        rig.put([put(&one)]);
        if !is_secret {
            rig.sc.answer(three(&memory(&PNPM), &val("accept")));
        }
        let out = rig.debates(0, &[]).await;
        let wanted = if is_secret { ("", 1) } else { ("ASV", 0) };
        assert_eq!((&*out.asked(), out.debated.given_up.len()), wanted, "{row}");
        if is_secret {
            let one = rig.state().candidates[&crate::lab::pa()][&crate::lab::node_id(C1)].clone();
            assert_eq!(one["state"], "refused", "{row}");
            assert_eq!(one["debated"]["reason"], "failedCheck", "{row}");
        }
    }
}
