//! Code references are looked up once, before anything is locked (T-D3-35).

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use svapna_dream::By;
use svapna_memory::{Action, NodeFile, RefResult, RefResults, Unchecked};

use crate::build::{code_ref, opens, project_id};
use crate::lab::*;
use crate::night_d::night_d;
use crate::rig::Place;
use crate::user::{edit, take_out};

const FOUR: [&str; 2] = ["src/five.ts", "src/four.ts"];

/// All of MEM-D's references are there, but for this one.
fn but(path: &str, result: RefResult) -> RefResults {
    let mut refs = all_found(&Mem::d().files);
    refs.insert(project_id("PA"), code_ref(path), result);
    refs
}

#[test]
fn t35_all_there_and_no_lock_is_held() {
    let place = Place::begun("refs-there", night_d());
    let (dreams, hand) = (Arc::clone(&place.w().dreams), place.hand());
    place.program.on_look_up(move || {
        let (send, done) = mpsc::channel();
        let (dreams, hand) = (Arc::clone(&dreams), hand.clone());
        std::thread::spawn(move || {
            hand.does(Action::Edit, |t| edit(t, "PB/nodes/bc000001"));
            let changed = dreams.change(By::User, |_| vec![strike("pc000001")]);
            let _ = send.send(changed.is_ok());
        });
        let done = done.recv_timeout(Duration::from_secs(60));
        assert_eq!(done, Ok(true), "memory and dream state are free meanwhile");
    });
    let out = {
        let end = place.commit().expect("the night");
        assert_eq!(end, svapna_dream::NightEnd::Applied);
        place.program.last()
    };
    assert_eq!(out.waiting, []);
    let asked = place.program.asked();
    assert_eq!(asked, [["src/five.ts", "src/found.ts", "src/four.ts"]]);
}

#[test]
fn t35_one_that_is_not_there() {
    for (path, result, id, kind) in [
        (FOUR[0], RefResult::PathMissing, "pc000004", "Promote"),
        (
            FOUR[1],
            RefResult::Unchecked(Unchecked::TimedOut),
            "pc000004",
            "Promote",
        ),
        (
            "src/found.ts",
            RefResult::Unchecked(Unchecked::NoCheckout),
            "ph000003",
            "Unbench",
        ),
    ] {
        let mut night = night_d();
        night.refs = Some(but(path, result));
        let place = Place::begun("refs-missing", night);
        let out = place.applies(path);
        assert_eq!(
            out.waits(),
            [format!("{kind} {id} codeRefNotFound")],
            "{path}"
        );
        assert_eq!(out.applied().len(), 7, "{path}");
        assert!(out.mem.has(&format!("PA/{id}"), "bench"), "{path}");
        assert_eq!(place.program.asked().len(), 1, "{path}");
        assert_eq!(place.program.built().len(), 1, "{path}");
    }
}

/// A title is free only after the first build: with a reference nobody looked up, that memory waits.
#[test]
fn t35_a_place_that_comes_free_meanwhile() {
    for has_ref in [true, false] {
        let what = format!("with a reference: {has_ref}");
        let mem = Mem::d().with(|mem| {
            mem.files.add("PA/nodes/pw000001", by_user("Taken"));
            mem.files.join("PA/root", opens(["pw000001"]));
            let code_refs = has_ref.then(|| code_ref("src/late.ts"));
            let node = NodeFile {
                code_refs: code_refs.into_iter().collect(),
                ..convention("Taken")
            };
            mem.benched("PA/pc000008", node);
        });
        let ops = [promote("PA/pc000004"), promote("PA/pc000008")];
        let place = Place::begun("refs-late", mem.night(ops));
        let hand = place.hand();
        place.program.on_look_up(move || {
            hand.does(Action::Delete, |t| {
                take_out(
                    t,
                    "PA/nodes/pw000001",
                    svapna_memory::DeleteReason::UserDeleted,
                );
            });
        });
        let out = place.applies(&what);
        assert_eq!(place.program.asked(), [FOUR], "{what}: no second look");
        if has_ref {
            assert_eq!(out.waits(), ["Promote pc000008 codeRefNotFound"], "{what}");
            assert!(out.mem.has("PA/pc000008", "bench"), "{what}");
        } else {
            assert_eq!(
                out.applied(),
                ["Promote pc000004", "Promote pc000008"],
                "{what}"
            );
        }
    }
}

/// A reference that is live already is never looked up and never holds anything back.
#[test]
fn t35_a_live_reference_that_is_gone() {
    let mut night = Mem::d().night([learn("PA/pc000002", [typed(9)])]);
    night.refs = Some(but("src/one.ts", RefResult::CommitMissing));
    let place = Place::begun("refs-live", night);
    let out = place.applies("only evidence");
    assert_eq!(out.applied(), ["AddEvidence pc000002"]);
    assert_eq!(place.program.asked(), Vec::<Vec<String>>::new());
}
