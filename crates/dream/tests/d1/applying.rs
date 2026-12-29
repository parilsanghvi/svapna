//! The apply: a fault at each step, a run that is out of date, and twice is once (T-D1-45, 50).

use svapna_dream::{By, Change, Committed, DreamError, Fault, Recovery, Status, Trigger};

use crate::h::*;
use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::quiet::{Draw, random_change};
use crate::tools::held_open;

/// Each step whose failure leaves the run in doubt.
const COUNTING: [&str; 7] = [
    "append ledger.jsonl",
    "write candidates/PA.json",
    "delete candidates/PB.json",
    "write candidates/user.json",
    "delete pending/PA.json",
    "write pending/user.json",
    "write runs/R/applied",
];

/// The commit failed: what every call says until the fault is gone, and then the next call alone finishes it.
fn assert_finishes(what: &str, home: &Home, w: &World, next: usize, free: impl FnOnce()) {
    let run = home.run().clone();
    assert_eq!(
        w.status(),
        Status::InDoubt {
            run: Some(run.clone())
        },
        "{what}"
    );
    assert_eq!(w.note(&run).expect("note"), None, "{what}");
    free();
    let mut want = after_files(&run, T0);
    match next {
        0 => {
            w.change(By::User, |state| {
                assert_eq!(
                    state.ledger.watermarks[&chat(CH1)],
                    25,
                    "{what}: finished first"
                );
                vec![watermark(CH2, 1)]
            })
            .unwrap_or_else(|e| panic!("{what}: {e}"));
            let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":1}}");
            let added = line(&format!("watermark:{CH2}:1"), T0, "user", &mark);
            want.get_mut("ledger.jsonl")
                .expect("the ledger")
                .push_str(&added);
        }
        1 => {
            let begun = w
                .begin(Trigger::Now)
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(!begun.resumed(), "{what}");
        }
        _ => {
            let found = w.recover().unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(found, Recovery::Applied { run: run.clone() }, "{what}");
        }
    }
    assert_eq!(home.files(), want, "{what}");
    assert_eq!(w.status(), Status::Ready, "{what}");
    assert_eq!(w.note(&run).expect("note"), Some(note()), "{what}");
}

#[test]
fn t45_a_refused_write_at_each_step() {
    for (n, step) in COUNTING.into_iter().enumerate() {
        for memory in [true, false] {
            let what = format!("{step}, memory: {memory}");
            let home = Home::begun("refused-step");
            let w = home.open();
            let whole = w.read().expect("read");
            w.seam.refuse(step);
            let (run, done) = w.commit_night(memory);
            assert_unapplied(&what, done, Some(home.run()));
            assert_eq!(w.read().expect(&what), whole, "{what}: no half state");
            if memory {
                home.assert_dreamt(&what);
            }
            let before = home.snap();
            let change = w.change(By::User, |_| panic!("{what}: `f` was called"));
            assert_unapplied(&what, change, Some(home.run()));
            let busy = w.begin(Trigger::Now).map(|_| ());
            assert!(matches!(busy, Err(DreamError::Busy)), "{what}: {busy:?}");
            drop(run);
            assert_unapplied(&what, w.begin(Trigger::Now), Some(home.run()));
            assert_eq!(home.snap(), before, "{what}: no other file changes");
            assert_eq!(w.read().expect(&what), whole, "{what}: still none");
            let next = (n + usize::from(memory)) % 3;
            assert_finishes(&what, &home, &w, next, || w.seam.calm());
        }
    }
}

#[test]
fn t45_a_locked_file_at_each_step() {
    std::thread::scope(|s| {
        for (n, step) in COUNTING
            .into_iter()
            .enumerate()
            .filter(|(_, step)| !step.ends_with("applied"))
        {
            s.spawn(move || {
                let what = format!("{step}, locked");
                let home = Home::begun("locked-step");
                let w = home.open();
                let run = w.begin(Trigger::Now).expect("begin");
                let name = step.split(' ').nth(1).expect("a file");
                let held = held_open(&home.file(name));
                let done = run.commit(w.at(), |_| Ok(night(n % 2 == 0)));
                assert_unapplied(&what, done, Some(home.run()));
                drop(run);
                let change = w.change(By::User, |_| panic!("{what}: `f` was called"));
                assert_unapplied(&what, change, Some(home.run()));
                assert_finishes(&what, &home, &w, n % 3, || drop(held));
            });
        }
    });
}

#[test]
fn t45_a_short_lock_is_not_noticed() {
    let home = Home::begun("short-lock");
    let w = home.open();
    for step in [
        "rename candidates/PA.json",
        "rename runs/R/result.json",
        "rename runs/R/applied",
    ] {
        w.seam.fault_times(step, 2, || {
            Fault::Refuse(std::io::Error::from_raw_os_error(32))
        });
    }
    let (_run, done) = w.commit_night(true);
    assert_eq!(done.expect("commit"), Committed::Applied);
    let log = w.seam.take();
    let tries = log
        .iter()
        .filter(|line| *line == "rename candidates/PA.json")
        .count();
    assert_eq!(tries, 3);
    home.assert_after("a short lock");
}

#[test]
fn t45_what_does_not_count() {
    for (step, said) in [
        ("delete runs/R/result.json", "result.json is left"),
        ("write ledger.snapshot.json", "snapshot isn't written"),
    ] {
        let home = Home::begun("does-not-count");
        let w = home.open();
        w.seam.refuse(step);
        let ((run, done), lines) = log_lines(|| w.commit_night(true));
        assert_eq!(done.expect(step), Committed::Applied, "{step}");
        assert_eq!(
            lines.iter().filter(|line| line.contains(said)).count(),
            1,
            "{step}: {lines:?}"
        );
        assert_eq!(home.files(), after_files(home.run(), T0), "{step}");
        assert_eq!(w.note(home.run()).expect(step), Some(note()), "{step}");
        assert_eq!(
            home.has("runs/R/result.json"),
            step.starts_with("delete"),
            "{step}"
        );
        w.seam.calm();
        assert_eq!(w.recover().expect(step), Recovery::Nothing, "{step}");
        home.assert_after(step);
        drop(run);
    }
}

#[test]
fn t50_twice_is_once() {
    let home = Home::begun("twice");
    let former = home.text("ledger.snapshot.json");
    let w = home.open();
    let (run, done) = w.commit_night(true);
    done.expect("commit");
    drop((run, w));
    let result = result_text(home.run(), home.lab.mem.commit, true);
    let (before, after) = (before_files(), after_files(home.run(), T0));
    let order = [
        "ledger.jsonl".to_owned(),
        format!("candidates/{PA}.json"),
        format!("candidates/{PB}.json"),
        "candidates/user.json".to_owned(),
        format!("pending/{PA}.json"),
        "pending/user.json".to_owned(),
    ];
    for done in 0..=order.len() {
        let what = format!("{done} files done");
        for (n, name) in order.iter().enumerate() {
            match if n < done { &after } else { &before }.get(name) {
                Some(text) => home.write(name, text),
                None => drop(std::fs::remove_file(home.file(name))),
            }
        }
        std::fs::remove_file(home.file("runs/R/applied")).expect("applied");
        home.write("runs/R/result.json", &result);
        // It is written last, so a cut before that leaves the one of the night before.
        home.write("ledger.snapshot.json", &former);
        let w = home.open();
        let run = home.run().clone();
        assert_eq!(
            w.recover().expect(&what),
            Recovery::Applied { run },
            "{what}"
        );
        home.assert_after(&what);
        w.seam.take();
        for _ in 0..2 {
            assert_eq!(w.recover().expect(&what), Recovery::Nothing, "{what}");
        }
        w.seam.assert_still(&what);
    }
}

#[test]
fn t50_random_lists_twice() {
    let mut draw = Draw::new(0x5eed_0050);
    let home = Home::bare_begun("twice-random");
    let w = home.open_no_git();
    for n in 0..200 {
        let what = format!("list {n}");
        let count = 1 + draw.below(8);
        let list: Vec<Change> = (0..count)
            .map(|m| random_change(&mut draw, n * 10 + m))
            .collect();
        let texts: Vec<_> = list
            .iter()
            .map(|c| serde_json::to_string(c).expect("json"))
            .collect();
        let result = result_of(home.run(), home.lab.mem.commit, false, T0, &texts);
        let _ = std::fs::remove_file(home.file("runs/R/applied"));
        home.write("runs/R/result.json", &result);
        let applied = Recovery::Applied {
            run: home.run().clone(),
        };
        assert_eq!(w.recover().expect(&what), applied, "{what}");
        let once = home.files();
        std::fs::remove_file(home.file("runs/R/applied")).expect("applied");
        home.write("runs/R/result.json", &result);
        assert_eq!(w.recover().expect(&what), applied, "{what}");
        assert_eq!(home.files(), once, "{what}");
        assert_eq!(w.recover().expect(&what), Recovery::Nothing, "{what}");
        assert_eq!(home.files(), once, "{what}");
    }
}
