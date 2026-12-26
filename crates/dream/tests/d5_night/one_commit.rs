//! Everything a night decided is written in one commit, or none of it (T-D5-42), and a restart pays nothing twice (T-D5-27).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use svapna_dream::EndReason;
use svapna_dream::reading::Observation;
use svapna_memory::{Action, DeleteReason};

use crate::cast::{SHIP, says};
use crate::eve::*;
use crate::h::Lab;
use crate::lab::{Home, node_id};
use crate::mind::b;
use crate::pairs::live_in;
use crate::rec::tk;
use crate::say::*;

const COPY: &str = "PA/nodes/k3m9q2xa";
const W1: &str = "w0000001";
const W2: &str = "w0000002";

/// NIGHT(4) has a promotion, two demotions, evidence, an item that leaves and one that is hidden.
async fn full_night(label: &str) -> (Eve, Vec<Observation>) {
    let mut eve = Eve::with(label, |files| {
        live_in(&["PA", "PB"])(files);
        plant(files, "PA/t5v6w7y8", dreamt("PA", "TABS"));
    });
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    eve.quiet(1, 3).await;
    eve.remember(W1, TABS.claim, "c5 d4 typed");
    eve.remember(W2, SHIP.claim, "c6 d4 typed");
    (eve, vec![heard(&TABS, "TK7 d4 typed")])
}

/// What a home holds, as memory's files, candidates, the list and the ledger say it.
#[derive(Debug, PartialEq)]
struct Holds {
    memory: Vec<String>,
    candidates: Vec<String>,
    list: [&'static str; 2],
    ledger: Vec<String>,
    evidence: usize,
}

fn holds(eve: &Eve) -> Holds {
    let ids: BTreeSet<String> = eve
        .files()
        .0
        .keys()
        .map(|path| path.id().to_string())
        .collect();
    let known = ["k3m9q2xa", "p8d2r7wc", "t5v6w7y8", W1, W2];
    let mut ledger = eve.keys("");
    for key in &mut ledger {
        // The ids of what is new are drawn again for each home.
        for id in ids.iter().filter(|id| !known.contains(&&***id)) {
            *key = key.replace(&**id, "new");
        }
    }
    ledger.sort();
    Holds {
        memory: eve.memory(),
        candidates: eve.candidates(),
        list: [eve.item(W1), eve.item(W2)],
        ledger,
        evidence: eve.file("PA", "TABS").evidence.len(),
    }
}

fn copy(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).expect("a folder");
    for entry in entries.flatten() {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            // The locks of the process that is about to end can't be read.
            let _ = std::fs::copy(entry.path(), to);
        }
    }
}

/// Copies the home at every step of what follows, as if svapna ended there.
fn cuts(eve: &Eve, count: usize) -> (Vec<Lab>, Arc<Mutex<Vec<String>>>) {
    let labs: Vec<Lab> = (0..count).map(|_| Lab::empty("d5cut")).collect();
    let homes: Vec<PathBuf> = labs.iter().map(|lab| lab.home.clone()).collect();
    let from = eve.rig.pc.nights.home.lab.home.clone();
    let steps = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&steps);
    for what in STEPS {
        let (homes, from, told) = (homes.clone(), from.clone(), Arc::clone(&told));
        eve.rig.pc.nights.w.seam.on(what, move || {
            let mut told = told.lock().expect("steps");
            let to = homes.get(told.len()).expect("more homes");
            copy(&from, to);
            told.push(what.to_owned());
        });
    }
    (labs, steps)
}

const STEPS: [&str; 14] = [
    "placed runs/R/result.json",
    "memory BlobsStored",
    "memory CommitBuilt",
    "memory ReadBack",
    "memory PendingRecorded",
    "memory RefMoved",
    "memory LastRecorded",
    "appended ledger.jsonl",
    "placed candidates/PA.json",
    "placed pending/PA.json",
    "temp runs/R/applied",
    "placed runs/R/applied",
    "deleted runs/R/result.json",
    "built",
];

#[tokio::test(start_paused = true)]
async fn t42_cut_at_every_step_of_the_commit() {
    let (mut eve, seen) = full_night("d5n42c").await;
    let tonight = eve.ask(&at(4, "22:05"), 4, &seen).await;
    let (labs, steps) = cuts(&eve, 40);
    let done = eve.end(tonight);
    eve.rig.pc.nights.w.seam.drop_acts();
    assert_eq!(done.asked(), "GASV");
    let wanted = holds(&eve);
    assert_eq!(wanted.list, ["gone", "hidden"]);
    assert_eq!(wanted.evidence, 3);
    assert_eq!(
        wanted.memory,
        [
            "PA below SHORT",
            "PA bench SHIP",
            "PA root TABS",
            "PB below SHORT",
            "user root SHORT"
        ]
    );
    let steps = steps.lock().expect("steps").clone();
    let moved = steps
        .iter()
        .position(|step| step == "memory PendingRecorded");
    let moved = moved.expect("the commit");
    assert!(steps.len() > moved + 5, "{steps:?}");
    for ((at_step, step), mut lab) in steps.iter().enumerate().zip(labs) {
        lab.mem = eve.rig.pc.nights.home.lab.mem.clone();
        let mut cut = Eve::reopened(Home::of(lab), &eve);
        cut.rig.at(&at(4, "22:05"));
        cut.rig
            .pc
            .nights
            .w
            .recover()
            .unwrap_or_else(|e| panic!("{step}: {e}"));
        if at_step < moved {
            let tonight = cut.ask(&at(4, "22:05"), 4, &seen).await;
            assert!(tonight.run.resumed(), "{step}");
            let done = cut.end(tonight);
            assert_eq!(done.asked(), "", "{step}: nothing is paid twice");
        }
        assert_eq!(holds(&cut), wanted, "cut at {step}");
        cut.quiet(5, 5).await;
        assert_eq!(cut.memory(), wanted.memory, "after {step}");
    }
}

#[tokio::test(start_paused = true)]
async fn t42_stopped_before_its_commit() {
    let (mut eve, seen) = full_night("d5n42s").await;
    let (before, files) = (holds(&eve), eve.files());
    let tonight = eve.ask(&at(4, "22:05"), 4, &seen).await;
    assert_eq!(eve.rig.sc.take().len(), 4);
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    assert_eq!(holds(&eve), before);
    assert!(eve.files() == files);
    assert_eq!((eve.item(W1), eve.item(W2)), ("there", "there"));
}

/// The user edits the live memory while the night works: the line about its contradiction stays.
#[tokio::test(start_paused = true)]
async fn t42_the_contradicted_line_stays() {
    let mut eve = Eve::with("d5n42e", |files| {
        plant(files, "PA/k3m9q2xa", dreamt("PA", "PNPM"));
    });
    eve.mind.against = vec![("NPM", "PNPM")];
    let verdict = says("accept", json!({ "contradicts": ["m1"] }));
    eve.mind.verdicts.insert("NPM", verdict);
    let tonight = eve.ask(&at(0, "22:05"), 0, &[heard(&NPM, &two(0))]).await;
    eve.changed.insert("k3m9q2xa".to_owned());
    eve.user(Action::Edit, |files| edit(files, COPY));
    let done = eve.end(tonight);
    assert_eq!(done.asked(), "GASV");
    let known = eve.node(&node_id("k3m9q2xa")).contradicted;
    assert_eq!(known, BTreeSet::from([format!("t:{}", tk(2))]));
    assert_eq!(eve.place("PA", "NPM"), "-");
    eve.night(1, &[]).await;
    assert_eq!(eve.node(&node_id("k3m9q2xa")).contradicted, known);
    assert_eq!(eve.keys("contradicted:").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn t42_the_checker_refuses_the_users_memory() {
    let mut eve = Eve::with("d5n42u", live_in(&["PA", "PB"]));
    eve.refuse(&[Refused::Of("user", "SHORT")]);
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    let copies = ["PA root SHORT", "PB root SHORT"];
    assert_eq!(eve.memory(), copies);
    eve.refuse(&[]);
    eve.quiet(1, 1).await;
    assert_eq!(eve.place("user", "SHORT"), "bench");
    eve.quiet(2, 4).await;
    eve.refuse(&[Refused::Of("user", "SHORT")]);
    eve.quiet(5, 5).await;
    assert_eq!(eve.memory(), [copies[0], copies[1], "user bench SHORT"]);
    eve.refuse(&[]);
    eve.quiet(6, 6).await;
    assert_eq!(
        eve.memory(),
        ["PA below SHORT", "PB below SHORT", "user root SHORT"]
    );
}

/// The answer is for the texts it was given for, and three refusals end it (WR7).
#[tokio::test(start_paused = true)]
async fn t42_a_refused_users_memory_that_waits() {
    let mut eve = Eve::with("d5n42w", live_in(&["PA", "PB"]));
    eve.refuse(&[Refused::Of("user", "SHORT")]);
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    let mut again = eve.twin("d5n42w2");

    eve.refuse(&[]);
    eve.changed.insert("k3m9q2xa".to_owned());
    eve.user(Action::Edit, |files| edit(files, COPY));
    let line = "SHORT mine: Keep commit messages under 60 characters.";
    eve.mind.same.insert(line.to_owned(), "SHORT");
    let done = eve.night(1, &[]).await;
    assert_eq!(done.asked(), "XO", "a text changed");
    let shown = &done.of("O")[0].text;
    assert!(shown.contains("SHORT mine"), "{shown}");
    assert_eq!(eve.place("user", "SHORT"), "bench");

    again.refuse(&[Refused::Of("user", "SHORT")]);
    again.quiet(1, 2).await;
    again.refuse(&[]);
    again.quiet(3, 6).await;
    assert_eq!(again.memory(), ["PA root SHORT", "PB root SHORT"]);
    assert!(again.candidates().is_empty(), "{:?}", again.candidates());
}

/// A demotion that was refused alone looks again at what the user did meanwhile.
#[tokio::test(start_paused = true)]
async fn t42_a_demotion_that_waits() {
    for row in ["nothing", "pinned", "edited", "rejected"] {
        let mut eve = Eve::with("d5n42d", live_in(&["PA", "PB"]));
        assert_eq!(eve.night(0, &[]).await.asked(), "XO");
        eve.quiet(1, 3).await;
        eve.refuse(&[Refused::File("PA/root")]);
        eve.quiet(4, 4).await;
        assert_eq!(eve.place("user", "SHORT"), "root", "{row}");
        assert_eq!(eve.place("PA", "SHORT"), "root", "{row}");
        eve.refuse(&[]);
        eve.changed.insert("k3m9q2xa".to_owned());
        match row {
            "pinned" => eve.user(Action::Pin, |files| {
                files.edit(COPY, |node| node.pinned = true);
            }),
            "edited" => eve.user(Action::Edit, |files| edit(files, COPY)),
            "rejected" => {
                let own = eve.path("user", "SHORT");
                eve.user(Action::Delete, |files| {
                    take_out(files, &own, DeleteReason::UserRejected, &stamp(5, "09:00"));
                });
            }
            _ => {}
        }
        eve.quiet(5, 6).await;
        let place = if row == "nothing" { "below" } else { "root" };
        assert_eq!(eve.place("PA", "SHORT"), place, "{row}");
    }
}

/// T-D5-27: the answers to B, X and O are stored too, and so is a bad night.
#[tokio::test(start_paused = true)]
async fn t27_an_answer_is_paid_once() {
    for is_good in [true, false] {
        let mut eve = Eve::with("d5n27", live_in(&["PA", "PB"]));
        eve.mind.against = vec![("NPM", "PNPM")];
        eve.mind.finds_none = true;
        let done = eve.night(0, &[heard(&PNPM, &two(0))]).await;
        assert_eq!(done.asked(), "GXASV");
        eve.quiet(1, 1).await;
        eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
        eve.quiet(3, 3).await;
        eve.mind.finds_none = false;
        // Something new in PB, so that the projects are compared.
        let seen = [heard(&FOLDER, "TK21 d4 typed")];
        if is_good {
            eve.rig.sc.on("B", [b("unclear")]);
        } else {
            for who in ["B", "X"] {
                eve.rig.sc.on(who, bad_twice());
            }
        }
        let tonight = eve.ask(&at(4, "22:05"), 4, &seen).await;
        drop(tonight);
        let first: String = eve.rig.sc.take().iter().map(|sent| sent.who).collect();
        assert_eq!(first, if is_good { "GXBO" } else { "GXXBB" });
        eve.restart();
        let tonight = eve.ask(&at(4, "22:06"), 4, &seen).await;
        assert!(tonight.run.resumed());
        let done = eve.end(tonight);
        assert_eq!(done.asked(), "", "nothing is asked again");
        if is_good {
            assert_eq!(eve.place("user", "SHORT"), "bench");
            continue;
        }
        eve.rig.sc.on("B", [b("keep")]);
        let done = eve.night(5, &[]).await;
        assert_eq!(done.asked(), "XBO", "once more each");
        assert_eq!(eve.place("PA", "PNPM"), "root");
    }
}
