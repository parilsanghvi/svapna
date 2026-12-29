//! The golden night as one real commit (T-D3-24).

use svapna_dream::NightEnd;

use crate::lab::NIGHT;
use crate::night_d::*;
use crate::rig::{Place, files_at};

const NODES: [&str; 11] = [
    "nx000001", "pc000002", "pc000003", "pc000004", "pc000005", "ph000001", "ph000003", "pxc00001",
    "pxh00001", "vb000002", "vxb00001",
];

#[test]
fn t24_the_golden_commit() {
    let place = Place::begun("golden", night_d());
    let out = place.applies("NIGHT-D");
    assert_eq!((out.waits(), out.faults(), out.told()), Default::default());
    let lab = &place.home.lab;
    let live = lab.live();
    assert!(
        files_at(lab, live) == after_d(),
        "the tree worked out by hand"
    );
    let nodes: String = NODES.map(|id| format!("Svapna-Node: {id}\n")).concat();
    let want = format!(
        "svapna memory: dream\n\nSvapna-Actor: dream\nSvapna-Action: dream\nSvapna-Dream-Run: {}\nSvapna-Project: 3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c\nSvapna-Project: user\n{nodes}",
        place.id()
    );
    assert_eq!(lab.message(live), want);
    let pure = night_d().run();
    place.ended("NIGHT-D", &after_d(), &pure);
    assert_eq!(place.program.built().len(), 1);
    assert!(!place.home.run_files(place.id()).contains_key("note.json"));
    lab.assert_sound("NIGHT-D");
    lab.assert_tmp_empty("NIGHT-D");
    assert!(crate::rig::text_of(&after_d(), "PA/bench/pc000005").contains(NIGHT));
}

/// T-D3-58: every byte of memory is moved inside one write, between the result's file and the ledger.
#[test]
fn t58_one_write_and_no_other() {
    let place = Place::begun("one-write", night_d());
    place.w().seam.take();
    place.w().hook.take();
    assert_eq!(place.commit().expect("the night"), NightEnd::Applied);
    let log = place.w().seam.take();
    let steps: Vec<&str> = log
        .iter()
        .filter_map(|line| line.strip_prefix("memory "))
        .collect();
    let want = [
        "BlobsStored",
        "CommitBuilt",
        "ReadBack",
        "PendingRecorded",
        "RefMoved",
        "LastRecorded",
    ];
    assert_eq!(steps, want);
    let at = |what: &str| {
        let mut lines = log.iter();
        lines
            .position(|line| line == what)
            .unwrap_or_else(|| panic!("{what}: {log:?}"))
    };
    assert!(at("placed runs/R/result.json") < at("memory BlobsStored"));
    assert!(at("memory LastRecorded") < at("appended ledger.jsonl"));
    assert_eq!(place.w().hook.take().len(), 1, "the checker is asked once");
}
