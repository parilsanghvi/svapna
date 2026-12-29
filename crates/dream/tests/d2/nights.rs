//! A whole night, cut at the points where a crash would leave it half done (T-D2-59).

use std::sync::{Arc, Mutex};

use serde_json::Value;
use svapna_dream::Label::{Corrected, NoSignal, PassedFirst};
use svapna_dream::{Event, Skipped, Trigger, finalize};

use crate::lab::*;
use crate::rec::*;
use crate::repo::*;

const LATER: &str = "2026-12-17T23:00:00Z";

/// The rows of T-D2-59, with their days in the ledger already.
fn bench(label: &str) -> Bench {
    let made = Tree::of("a.txt", "a\n");
    let disc = made.with(DISCOUNT, DISC);
    let row = |name: &str| Row::new(name, &p0(), &p1());
    let rows = vec![
        row("TL").user(&p0()),
        Row::new("28 b", &made, &disc).user(&made.with("src/pricing/discount.ts", DISC)),
        row("41 a")
            .then(&p1(), &p0(), "2026-12-15T08:00:00Z")
            .user(&p0()),
        row("16 a"),
        row("16 g"),
    ];
    let home = Home::new(label);
    let nights = Nights {
        w: home.open(),
        home,
    };
    let bench = Bench::on(Pc::on(nights), rows, true);
    let mut days = Vec::new();
    for (project, all) in &bench.state.days {
        for day in &all.0 {
            let of = Event::Day {
                project: project.clone(),
                day: day.clone(),
            };
            days.push(event(
                format!("day:{}:{}", project.as_str(), day.as_str()),
                of,
            ));
        }
    }
    bench.pc.nights.apply(&days);
    let away = &bench.chats[3][0];
    bench.pc.say(away, "2026-12-15T10:00:00Z");
    bench.pc.delete(away, "2026-12-16T10:00:00Z");
    bench.pc.say(&bench.chats[4][0], "2026-12-15T10:00:00Z");
    bench
}

/// One whole run at `now`; `at_look` runs when the look is done and nothing is written yet.
fn dream(bench: &mut Bench, now: &str, at_look: impl FnOnce(&Bench)) {
    bench.pc.nights.home.fc.set(now);
    let w = &bench.pc.nights.w;
    let run = w.begin(Trigger::Schedule).expect("begin");
    bench.state = bench.pc.nights.state();
    let facts = bench.facts(now);
    let looked = bench.look_with(&facts, bench.git(), &Never);
    let mut heard = all_read(&facts);
    let chat = bench.chats[4][0].clone();
    heard.skipped.push(Skipped {
        chat,
        from: 1,
        to: u64::MAX,
    });
    at_look(bench);
    let night = |state: &svapna_dream::State| {
        let clock = &*bench.pc.clock;
        Ok(only(finalize(
            &state.ledger,
            &facts,
            &looked.evidence,
            &heard,
            clock,
        )))
    };
    run.commit(w.at(), night).expect("the night");
}

/// The ledger's events with their keys, without who wrote them and when.
fn events(home: &Home) -> Vec<String> {
    let line = |line: &str| {
        let line: Value = serde_json::from_str(line).expect("a whole line");
        format!("{} {}", line["key"], line["event"])
    };
    let mut all: Vec<String> = home.text("ledger.jsonl").lines().map(line).collect();
    all.sort();
    all
}

/// The home as a crash at this moment would leave it.
fn as_it_is(home: &Home) -> Home {
    Home::at(&home.lab.dir, home.lab.mem.commit, &home.fc.text()).twin("d59-cut")
}

/// Svapna started on this home.
fn opened(home: Home) -> Pc {
    Pc::on(Nights {
        w: home.open(),
        home,
    })
}

#[test]
fn t59_a_whole_night_cut_anywhere() {
    let mut whole = bench("d59");
    let start = whole.pc.nights.home.twin("d59-start");
    let first = std::mem::replace(&mut whole.pc, opened(start.twin("d59-whole")));
    dream(&mut whole, NOW, |_| ());
    let want = events(&whole.pc.nights.home);
    let label = |row: usize| {
        let all = &whole.pc.nights.state().labels;
        all.get(&Bench::task(row, 0)).map(|label| label.label)
    };
    let labels: Vec<_> = (0..5).map(label).collect();
    assert_eq!(
        labels,
        [Corrected, PassedFirst, PassedFirst, NoSignal, NoSignal].map(Some)
    );
    dream(&mut whole, LATER, |_| ());
    assert_eq!(
        events(&whole.pc.nights.home),
        want,
        "a second run adds nothing"
    );
    for at in [
        "look",
        "placed runs/R/result.json",
        "part ledger.jsonl",
        "appended ledger.jsonl",
        "placed runs/R/applied",
    ] {
        let cut = &mut whole;
        cut.pc = opened(start.twin("d59-before"));
        let left: Arc<Mutex<Option<Home>>> = Arc::default();
        let home = &cut.pc.nights.home;
        let (dir, base) = (home.lab.dir.clone(), home.lab.mem.commit);
        let into = Arc::clone(&left);
        let seam = &cut.pc.nights.w.seam;
        if at.starts_with("part") {
            seam.keep("append ledger.jsonl", 700);
        }
        seam.on(at, move || {
            let twin = as_it_is(&Home::at(&dir, base, NOW));
            into.lock().expect("left").get_or_insert(twin);
        });
        let kept = Arc::clone(&left);
        let look = |bench: &Bench| {
            if at == "look" {
                *kept.lock().expect("left") = Some(as_it_is(&bench.pc.nights.home));
            }
        };
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            dream(cut, NOW, look);
        }));
        assert!(done.is_ok() || at.starts_with("part"), "{at}");
        let home = left.lock().expect("left").take().expect(at);
        let half = home.has("ledger.jsonl") && !home.text("ledger.jsonl").ends_with('\n');
        assert_eq!(half, at.starts_with("part"), "{at}");
        cut.pc = opened(home);
        cut.pc.nights.w.recover().expect(at);
        dream(cut, LATER, |_| ());
        assert_eq!(events(&cut.pc.nights.home), want, "{at}");
    }
    drop(first);
}
