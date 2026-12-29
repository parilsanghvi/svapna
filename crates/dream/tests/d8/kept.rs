//! The line about a task goes with its label, and nothing a night decides goes by these lines (T-D8-02, 24).

use serde_json::{Value, json};
use svapna_dream::{Decisions, NightEnd};

use crate::lab::*;
use crate::night::{by_trees, facts, lines_of, made_by_svapna};
use crate::pc::{about, labels, labels_by, one, work};
use crate::rec::{NOW, after_record};
use crate::rig::{Place, decisions_on, files_at};

fn kinds(place: &Place, task: &str) -> Vec<String> {
    let all = ["label", "taskMemory"].into_iter();
    let kept = all.filter(|kind| {
        let lines = lines_of(&place.home, kind);
        lines
            .iter()
            .any(|line| line["key"] == format!("{kind}:{task}"))
    });
    kept.map(str::to_owned).collect()
}

/// A run that had made its commit is built again without the label, whose task then waits for the next night.
#[test]
fn t02_no_line_without_its_label() {
    let (pc, _) = one("left-out", &work(TK1, "agent", "P"));
    let mut place = made_by_svapna("left-out-memory", Mem::d().night([]));
    place.begin();
    let all = labels_by(place.w(), &pc, NOW, |_, _, _| ());
    let is_label = |change: &svapna_dream::Change| matches!(change, svapna_dream::Change::Event { key, .. } if key.starts_with("label:"));
    let (labels, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(is_label);
    let keyed = |changes: &[svapna_dream::Change]| {
        changes.iter().any(|change| {
            matches!(change, svapna_dream::Change::Event { key, .. } if *key == format!("taskMemory:{TK1}"))
        })
    };
    assert!(!labels.is_empty() && keyed(&rest));
    let with = |events| Decisions {
        events,
        facts: Some(facts()),
        ..decisions_on(&place.night, place.base)
    };
    let end = place.run().commit_night(with(rest.clone()), &place.program);
    end.expect("the first night");
    assert_eq!(kinds(&place, TK1), Vec::<String>::new());

    let mut events = labels;
    events.extend(rest);
    place.next(|mem| mem.night([]));
    let decisions = Decisions {
        events,
        facts: Some(facts()),
        ..decisions_on(&place.night, place.base)
    };
    let end = place.run().commit_night(decisions, &place.program);
    assert_eq!(end.expect("the next night"), NightEnd::Applied);
    assert_eq!(kinds(&place, TK1), ["label", "taskMemory"]);
}

/// T-D8-10: the messages, paths, branches and the model's name hold a marker; only the hash of the name is kept.
#[test]
fn t10_no_text_of_the_chats() {
    let model = format!("{MARK}-model");
    for (how, runs, after) in [
        ("agent", "P", "B"),
        ("agent", "F P", "K"),
        ("user", "FJ", "R"),
        ("abandoned", "F", "B"),
    ] {
        let own = work(TK1, how, runs)
            .with("model", json!(model))
            .with("branch", json!(format!("{MARK}-main")));
        let (pc, ch1) = one("marked", &own);
        pc.record(&ch1, after_record(after, &[TK1], "2026-12-14T09:10:00Z"));
        let (changes, logged) = crate::h::log_lines(|| labels(&pc, NOW));
        assert!(about(&changes, "taskMemory", TK1).is_some(), "{how} {runs}");
        for text in [pc.nights.home.text("ledger.jsonl"), logged.join("\n")] {
            assert!(!text.contains(MARK), "{how} {runs}: {text}");
        }
    }
}

/// The same night on the same ledger, with and without the lines of D8.
#[test]
fn t24_the_same_night_without_the_lines() {
    let ends: Vec<(Value, Vec<String>)> = [true, false]
        .into_iter()
        .map(|has_lines| {
            let mut place = made_by_svapna("without", crate::night_d::night_d());
            place.begin();
            crate::night::commit(&place).expect("last night");
            if !has_lines {
                let ledger = place.home.text("ledger.jsonl");
                let is_kept = |line: &&str| {
                    let kinds = ["dreamed", "taskMemory", "userChanged"];
                    let has = |kind: &str| line.contains(&format!("\"kind\":\"{kind}\""));
                    !kinds.into_iter().any(has)
                };
                let less: String = ledger.split_inclusive('\n').filter(is_kept).collect();
                assert_ne!(less, ledger);
                place.close();
                place.home.write("ledger.jsonl", less);
                std::fs::remove_file(place.home.file("ledger.snapshot.json"))
                    .expect("the snapshot");
                place.open();
            }
            place.home.fc.set("2026-12-23T22:00:00Z");
            place.next(|mem| {
                let ops = [
                    hide("PA/pc000002"),
                    promote("PA/pc000005"),
                    bench("PA/pq000001", convention("Another one")),
                ];
                mem.night(ops)
            });
            let before = files_at(&place.home.lab, place.home.lab.live());
            crate::night::commit(&place).expect("the night");
            let after = files_at(&place.home.lab, place.home.lab.live());
            let none = std::collections::BTreeSet::new();
            (by_trees(&before, &after, &none), place.lines_of(place.id()))
        })
        .collect();
    let without_run = |keys: &[String]| -> Vec<String> {
        let own = keys.iter().filter(|key| !key.starts_with("dreamed:"));
        own.cloned().collect()
    };
    assert!(ends[0].0["PA"].is_object(), "{ends:?}");
    assert_eq!(ends[0].0, ends[1].0, "the files");
    assert_eq!(
        without_run(&ends[0].1),
        without_run(&ends[1].1),
        "the lines"
    );
}
