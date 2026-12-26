//! Nights whose debate fails, a night that is cut and goes on, and AF3's other try (T-D5-25, 27 and 31).

use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_dream::reading::Observation;
use svapna_dream::{Run, Stop};

use crate::cast::*;
use crate::rig::*;
use crate::say::*;

const READY: &str = "ready preference project";

fn read() -> [Observation; 2] {
    ["TK1 d0 typed", "TK2 d0 typed @15:00"].map(|one| seen(&PNPM, one))
}

fn good() -> [A; 3] {
    three(&memory(&PNPM), &val("accept"))
}

fn bad() -> [A; 2] {
    [A::bad(), A::bad()]
}

async fn four_nights(rig: &mut Rig) {
    let [adv, ske, _] = good();
    rig.sc.answer([A::Same]);
    rig.sc.answer(bad());
    let out = rig.debates(0, &read()).await;
    assert_eq!(out.asked(), "GAA");
    assert_eq!(stands(&rig.one(&PNPM)), "open failed 1", "night 0");

    let before = rig.stored();
    rig.sc.answer([A::Down]);
    let out = rig.debates(1, &[]).await;
    assert_eq!((out.calls(), out.stop), (0, Some(Stop::Retry)));
    assert_eq!(rig.stored(), before, "the provider is down");

    let cap = std::mem::replace(&mut rig.cap, 30_000);
    let out = rig.debates(2, &[]).await;
    rig.cap = cap;
    assert_eq!((out.calls(), rig.stored()), (0, before), "no room");

    rig.sc.answer([adv, ske]);
    rig.sc.answer(bad());
    let out = rig.debates(3, &[]).await;
    assert_eq!(out.asked(), "ASVV");
    assert_eq!(stands(&rig.one(&PNPM)), "open failed 2", "night 3");
    assert!(out.debated.given_up.is_empty());
}

#[tokio::test(start_paused = true)]
async fn t25_three_failed_nights() {
    let mut rig = Rig::new("d5t25");
    four_nights(&mut rig).await;
    let [adv, ..] = good();
    rig.sc.answer([adv]);
    rig.sc.answer(bad());
    let out = rig.debates(4, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASS", "nothing"));
    let one = rig.one(&PNPM);
    assert_eq!(stands(&one), "refused(failedCheck failedCheck)");
    assert!(out.debated.given_up.contains(&one.id), "the note says so");
    assert_eq!(one.rejected_before, None, "the user rejected nothing");
    assert_eq!(rig.debates(5, &[]).await.calls(), 0);
    assert_eq!(stands(&rig.one(&PNPM)), "refused(failedCheck failedCheck)");

    // The same evidence can't start again, a new source can (CA4).
    rig.sc.answer([A::Same]);
    let out = rig.debates(6, &[seen(&PNPM, "TK1 d6 typed m9")]).await;
    assert_eq!(out.asked(), "G", "another quote of one task isn't news");
    rig.sc.answer([A::Same]);
    rig.sc.answer(good());
    let out = rig.debates(7, &[seen(&PNPM, "TK3 d7 typed")]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("GASV", READY));
}

#[tokio::test(start_paused = true)]
async fn t25_a_good_fourth_night() {
    let mut rig = Rig::new("d5t25b");
    four_nights(&mut rig).await;
    rig.sc.answer(good());
    let out = rig.debates(4, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY));
    assert_eq!(stands(&rig.one(&PNPM)), "open(accept)");
    let stored = rig.stored().to_string();
    assert!(
        !stored.contains("nights"),
        "a trace of the bad ones: {stored}"
    );
}

/// A verdict or news starts the count again, and two runs of one night are one night (DB7).
#[tokio::test(start_paused = true)]
async fn t25_what_starts_the_count_again() {
    let mut rig = Rig::new("d5t25c");
    for n in 0..2 {
        if n == 0 {
            rig.put([put(&cand(C1, &PNPM, TWO))]);
        }
        rig.sc.answer(bad());
        rig.debates(n, &[]).await;
        rig.sc.answer(bad());
        rig.debates_at(&at(n, "23:30"), n, &[]).await;
        let wanted = format!("open failed {}", n + 1);
        assert_eq!(stands(&rig.one(&PNPM)), wanted, "night {n}, twice");
    }
    rig.sc.answer([A::Same]);
    rig.sc.answer(bad());
    let out = rig.debates(2, &[seen(&PNPM, "TK3 d2 typed")]).await;
    assert_eq!(out.asked(), "GAA");
    assert_eq!(stands(&rig.one(&PNPM)), "open failed 1", "news");
    rig.sc.answer([A::Same]);
    rig.sc.answer(bad());
    rig.debates(3, &[seen(&PNPM, "TK4 d3 agent")]).await;
    let one = stands(&rig.one(&PNPM));
    assert_eq!(one, "open failed 2", "an agent's words are no news");

    rig.clear();
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    rig.sc.answer(bad());
    rig.debates(4, &[]).await;
    rig.sc.answer(three(&memory(&PNPM), &val("not_yet")));
    rig.debates(5, &[]).await;
    let one = stands(&rig.one(&PNPM));
    assert_eq!(one, "open(notYet not_shown_lasting)", "a verdict");
}

fn trace_file(rig: &Rig, run: &Run) -> PathBuf {
    let runs = rig.pc.nights.home.d().join("runs");
    runs.join(run.id().as_str()).join("debates.jsonl")
}

/// A night's four answers, each cut right after its line and in the middle of it, then the rest after a restart.
#[tokio::test(start_paused = true)]
async fn t27_a_restart_never_pays_twice() {
    let now = at(0, "22:05");
    let mut uncut = None;
    for left in 0..4 {
        for is_half in [false, true] {
            let mut rig = Rig::new("d5t27");
            let row = format!("cut at {left}, half {is_half}");
            let mut answers = vec![A::Same];
            answers.extend(good());
            rig.sc.answer(answers.clone());
            let (run, first) = rig.try_debates(&now, 0, &read()).await;
            assert_eq!(first.asked(), "GASV");
            let file = trace_file(&rig, &run);
            drop(run);
            let end = match &uncut {
                Some(end) => end,
                None => uncut.insert((first.changes.clone(), first.debated.clone())),
            };
            let text = std::fs::read_to_string(&file).expect("the answers");
            let mut answered = 0;
            let mut cut = 0;
            for line in text.split_inclusive('\n') {
                let read: Value = serde_json::from_str(line).expect("a line");
                let key = read["key"].as_str().expect("a key");
                let is_answer = key.starts_with("g:") || key.starts_with("d:");
                if is_answer && answered == left {
                    cut += if is_half { line.len() / 2 } else { line.len() };
                    break;
                }
                answered += usize::from(is_answer);
                cut += line.len();
            }
            std::fs::write(&file, &text[..cut]).expect("the cut");
            rig.restart();
            let had = if is_half { left } else { left + 1 };
            rig.sc.lost(&first.sent[had..]);
            rig.sc.answer(answers.drain(had..));
            let (run, out) = rig.try_debates(&now, 0, &read()).await;
            assert!(run.resumed(), "{row}");
            assert_eq!(out.asked(), "GASV"[had..], "{row}");
            assert_eq!((&out.changes, &out.debated), (&end.0, &end.1), "{row}");
            for (key, _) in &out.trace {
                let own: Vec<&str> = key.split(':').collect();
                match own[0] {
                    "d" => {
                        assert_eq!(own.len(), 5, "{key}");
                        assert_eq!(
                            own[1],
                            out.debated.outcomes.keys().next().expect("one").as_str()
                        );
                        assert!(["advocate", "skeptic", "validator"].contains(&own[3]));
                        assert_eq!(own[4], svapna_dream::debate::LOGIC);
                    }
                    kind => assert!(["g", "v"].contains(&kind), "{key}"),
                }
            }
            rig.end(run, out);
            assert_eq!(stands(&rig.one(&PNPM)), "open(accept)", "{row}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t27_another_logic_or_case_is_asked_anew() {
    let now = at(0, "22:05");
    let mut rig = Rig::new("d5t27b");
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    let [adv, ske, _] = good();
    rig.sc.answer([adv, ske, A::Down]);
    let (run, out) = rig.try_debates(&now, 0, &[]).await;
    assert_eq!((&*out.asked(), out.stop), ("AS", Some(Stop::Retry)));
    let state = rig.state();

    // A source that came since makes it another case.
    let mut newer = (*state).clone();
    let items = newer.candidates.get_mut(&crate::lab::pa()).expect("PA's");
    let more = format!("{TWO}; TK3 d0 typed @16:00");
    let svapna_dream::Change::Put { id, item, .. } = put(&cand(C1, &PNPM, &more)) else {
        panic!("a put");
    };
    items.insert(id, item);
    let mut caller = rig.caller(&run);
    let mut night = svapna_dream::grouping::Night::default();
    rig.sc.answer(good());
    let (debated, _) = rig.debate_with(&mut caller, &newer, &mut night, 0).await;
    drop(caller);
    assert_eq!(debated.outcomes.len(), 1);
    assert_eq!(rig.sc.take().len(), 3, "all three again");

    // The old case still has its two answers.
    let mut caller = rig.caller(&run);
    let mut night = svapna_dream::grouping::Night::default();
    let [.., val] = good();
    rig.sc.answer([val]);
    rig.debate_with(&mut caller, &state, &mut night, 0).await;
    drop(caller);
    let last = rig.sc.take();
    assert_eq!(last.len(), 1);
    rig.sc.lost(&out.sent);
    rig.sc.lost(&last);

    let file = trace_file(&rig, &run);
    drop(run);
    let text = std::fs::read_to_string(&file).expect("the answers");
    let own = format!(":{}\"", svapna_dream::debate::LOGIC);
    let old = text.replace(&own, ":older\"");
    assert_ne!(old, text);
    std::fs::write(&file, old).expect("another logic");
    rig.restart();
    let run = rig.begin(&now);
    let mut caller = rig.caller(&run);
    let mut night = svapna_dream::grouping::Night::default();
    rig.sc.answer(good());
    rig.debate_with(&mut caller, &state, &mut night, 0).await;
    drop(caller);
    assert_eq!(rig.sc.take().len(), 3, "another logic");
    drop(run);
}

/// The fields of T-D5-31: those that pass, then those that get another try.
#[test]
fn t31_sizes_text_rules_and_signs() {
    let one = cand(C1, &PNPM, TWO);
    let end_of = |name: &str, text: &str| {
        let memory = but(&memory(&PNPM), json!({ name: text }));
        both(&format!("{name}: {text:?}"), &one, 0, &memory, &json!({}))
    };
    let wide = "\u{1f600}";
    for (name, most) in [("title", 80), ("summary", 200), ("open_when", 160)] {
        for unit in ["a", wide] {
            assert_eq!(end_of(name, &unit.repeat(most)), READY, "{name}");
            assert_eq!(end_of(name, &unit.repeat(most + 1)), "again", "{name}");
        }
        assert_eq!(end_of(name, ""), "again", "{name}: empty");
        assert_eq!(end_of(name, "One line.\nAnother one."), "again", "{name}");
    }
    assert_eq!(end_of("body", &"a".repeat(3_000)), READY);
    assert_eq!(end_of("body", &"a".repeat(3_001)), "again");
    assert_eq!(
        end_of("body", &wide.repeat(751)),
        "again",
        "bytes, not characters"
    );
    for name in ["title", "summary", "open_when", "body"] {
        for sign in ["\t", "\u{202e}", "\u{200b}"] {
            let text = format!("Use{sign} pnpm.");
            assert_eq!(end_of(name, &text), "again", "{name}: {sign:?}");
        }
        for text in [
            "Use pnpm; npm breaks it.",
            "Install && commit.",
            "Look at $(date).",
            "Look at a | b.",
            "Write a > b.",
            "Read a < b.",
            "Test with --run always.",
            "Test with -r always.",
        ] {
            assert_eq!(end_of(name, text), "again", "{name}: {text}");
        }
    }
    assert_eq!(
        end_of("body", "Two rules:\n\n- Use pnpm.\n- Not npm."),
        READY
    );
    let both_wrong = format!("Run `rm -rf dist`.{}", "a".repeat(3_001));
    assert_eq!(end_of("body", &both_wrong), "failed", "at once");
}

#[tokio::test(start_paused = true)]
async fn t31_one_more_try() {
    let mut rig = Rig::new("d5t31");
    let long = but(&memory(&PNPM), json!({ "title": "a".repeat(81) }));
    for is_good_then in [true, false] {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, TWO))]);
        rig.sc.answer(three(&long, &val("accept")));
        let first = rig.debates(0, &[]).await;
        assert_eq!((&*first.asked(), &*ended(&first)), ("ASV", "again"));
        let one = rig.one(&PNPM);
        assert_eq!(stands(&one), "open(retry failedCheck) again");
        assert_eq!(one.text, None, "only accept means accepted");
        let then = if is_good_then {
            memory(&PNPM)
        } else {
            long.clone()
        };
        rig.sc.answer(three(&then, &val("accept")));
        let second = rig.debates(1, &[]).await;
        assert_eq!(second.asked(), "ASV", "nothing new, and all three again");
        let keys = |out: &Out| -> Vec<String> {
            let own = out.trace.iter().map(|(key, _)| key.clone());
            own.filter(|key| key.starts_with("d:")).collect()
        };
        let (old, new) = (keys(&first), keys(&second));
        assert_eq!((old.len(), new.len()), (3, 3));
        assert!(new.iter().all(|key| !old.contains(key)), "a key of its own");
        assert_eq!(second.sent[0].body, first.sent[0].body, "the same question");
        let wanted = if is_good_then {
            "open(accept)"
        } else {
            "refused(failedCheck failedCheck)"
        };
        assert_eq!(stands(&rig.one(&PNPM)), wanted);
        assert_eq!(rig.debates(2, &[]).await.calls(), 0);
    }
}

/// Two bad answers on the night of the other try cost a night, not the try.
#[tokio::test(start_paused = true)]
async fn t31_the_other_try_waits_for_a_verdict() {
    let rig = Rig::new("d5t31b");
    let long = but(&memory(&PNPM), json!({ "title": "a".repeat(81) }));
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    rig.sc.answer(three(&long, &val("accept")));
    rig.debates(0, &[]).await;
    rig.sc.answer(bad());
    rig.debates(1, &[]).await;
    let one = stands(&rig.one(&PNPM));
    assert_eq!(one, "open(retry failedCheck) failed 1 again");
    rig.sc.answer(good());
    let out = rig.debates(2, &[]).await;
    assert_eq!((&*out.asked(), &*ended(&out)), ("ASV", READY));
}
