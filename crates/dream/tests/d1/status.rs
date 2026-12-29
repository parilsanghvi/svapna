//! What `status` and `read` say through a day, and why dream state is unavailable (T-D1-69, 85, 86).

use svapna_dream::{By, DreamError, Reason, Recovery, Spent, Status, Trace, Trigger};

use crate::h::*;
use crate::lab::*;
use crate::tools::shut;

fn unavailable(reason: &Reason) -> Status {
    Status::Unavailable {
        reason: reason.clone(),
    }
}

#[test]
fn t69_the_first_calls_after_open() {
    for read_first in [false, true] {
        for row in ["ready", "in doubt", "damaged", "linked"] {
            let what = format!("{row}, read first: {read_first}");
            let home = Home::begun("first-calls");
            let victim = home.lab.victim().join("candidates");
            let mut want = Status::Ready;
            match row {
                "in doubt" => {
                    home.decide(true);
                    want = Status::InDoubt {
                        run: Some(home.run().clone()),
                    };
                }
                "damaged" => {
                    home.write("ledger.jsonl", "{\"v\":1}\n".to_owned() + &seed_lines());
                    want = unavailable(&home.damaged_line("ledger.jsonl", 1));
                }
                "linked" => {
                    move_to(&home.file("candidates"), &victim);
                    junction(&home.file("candidates"), &victim);
                    want = unavailable(&home.linked("candidates"));
                }
                _ => {}
            }
            let w = home.open();
            if !read_first {
                assert_eq!(w.status(), want, "{what}");
            }
            match (w.read(), &want) {
                (Ok(state), Status::Ready | Status::InDoubt { .. }) => {
                    assert_eq!(state.ledger.watermarks[&chat(CH1)], 10, "{what}");
                    assert_eq!(state.candidates[&pa()].len(), 2, "{what}");
                }
                (got, Status::Unavailable { reason }) => assert_unavailable(&what, got, reason),
                (got, _) => panic!("{what}: {got:?}"),
            }
            assert_eq!(w.status(), want, "{what}");
            w.user_edit("memory goes on");
            match row {
                "damaged" => home.write("ledger.jsonl", seed_lines()),
                "linked" => {
                    std::fs::remove_dir(home.file("candidates")).expect("the junction");
                    move_to(&victim, &home.file("candidates"));
                }
                _ => continue,
            }
            assert_eq!(
                w.recover().expect(&what),
                Recovery::Nothing,
                "{what}: repaired"
            );
            assert_eq!(
                w.status(),
                Status::Ready,
                "{what}: repaired, with no restart"
            );
            home.assert_open_again(&what, &w);
        }
    }
}

#[test]
fn t85_damage_that_only_an_unfinished_run_would_meet() {
    let good = answer_line("o1", "o1");
    let rows = [
        (
            "an open run's trace",
            "runs/R/observations.jsonl",
            format!("not json\n{good}"),
            Some(1),
        ),
        (
            "a wrong answer in it",
            "runs/R/debates.jsonl",
            format!("{good}{{\"v\":1}}\n"),
            Some(2),
        ),
        (
            "a run in doubt's trace",
            "runs/R/observations.jsonl",
            format!("not json\n{good}"),
            Some(1),
        ),
        (
            "a run in doubt's changes",
            "runs/R/result.json",
            String::new(),
            None,
        ),
    ];
    for (what, name, text, line) in rows {
        let home = Home::begun("unfinished");
        if what.starts_with("a run in doubt") {
            home.decide(true);
        }
        let text = if name.ends_with("result.json") {
            // No node `d1d1d1d1` has a score that could change.
            let event = r#"{"kind":"score","node":"d1d1d1d1","delta":1,"day":"2026-12-23"}"#;
            let bad =
                format!("{{\"op\":\"event\",\"key\":\"score:d1d1d1d1:x\",\"event\":{event}}}");
            result_of(home.run(), home.lab.mem.commit, true, T0, &[bad])
        } else {
            text
        };
        home.write(name, text);
        let reason = line.map_or_else(|| home.damaged(name), |n| home.damaged_line(name, n));
        let before = home.snap();
        let w = home.open();
        assert_all_unavailable(what, &w, &reason);
        assert_eq!(home.snap(), before, "{what}: nothing is touched");
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(w.status(), Status::Ready, "{what}");
        assert!(!w.begin(Trigger::Now).expect(what).resumed(), "{what}");
    }
}

#[test]
fn t85_a_damaged_trace_of_a_run_that_is_over() {
    let home = Home::begun("over");
    home.write("runs/R/applied", applied_text(T0));
    home.write("runs/R/debates.jsonl", "{\"v\":1}\n");
    let w = home.open_no_git();
    assert_eq!(w.recover().expect("recover"), Recovery::Nothing);
    assert_eq!(w.status(), Status::Ready);
    w.change(By::User, |_| vec![watermark(CH2, 1)])
        .expect("change");
    let reason = home.damaged_line("runs/R/debates.jsonl", 1);
    assert_unavailable("its nights", w.spent(&day("2026-12-22")), &reason);
    assert_eq!(w.status(), Status::Ready, "only `spent` fails");
    let later = w
        .spent(&day("2027-01-22"))
        .expect("a night it doesn't count for");
    assert_eq!(later, Spent::Tokens(0));
}

#[test]
fn t86_a_file_that_another_program_holds() {
    for name in ["candidates/PA.json", "ledger.jsonl"] {
        let home = Home::begun("busy-file");
        let before = home.snap();
        let held = shut(&home.file(name));
        let w = home.open();
        let reason = Reason::Io {
            path: home.file(name),
        };
        assert_eq!(w.status(), unavailable(&reason), "{name}");
        assert_io(name, w.read(), &home.file(name));
        assert_io(name, w.recover(), &home.file(name));
        let change = w.change(By::User, |_| panic!("{name}: `f` was called"));
        assert_io(name, change, &home.file(name));
        let got = w.start_fresh(&reason);
        assert!(
            matches!(got, Err(DreamError::NotAllowed)),
            "{name}: {got:?}"
        );
        assert_eq!(w.status(), unavailable(&reason), "{name}");
        drop(held);
        assert_eq!(home.snap(), before, "{name}: nothing was changed");
        assert_eq!(
            w.status(),
            Status::Ready,
            "{name}: free, and only `status` was asked"
        );
        let run = w.begin(Trigger::Now).expect(name);
        assert!(run.resumed(), "{name}");
        assert_paid(name, &run);
        run.append(Trace::Debates, "more", &[], answer("more"))
            .expect(name);
    }
}
