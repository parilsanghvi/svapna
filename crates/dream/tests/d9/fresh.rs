//! After dream state was started fresh (T-D9-49, N24).

use std::time::Duration;

use svapna_dream::{Reason, Status};

use crate::h::put;
use crate::lab::*;
use crate::nodes::PA;
use crate::x::*;

/// Damages dream state and starts it fresh an hour later.
fn fresh(l: &L) {
    l.home.fc.forward(Duration::from_secs(3_600));
    put(&l.home.d().join("candidates").join("user.json"), "not json");
    l.w().recover().expect_err("damaged");
    let Status::Unavailable { reason } = l.w().status() else {
        panic!("not damaged: {:?}", l.w().status());
    };
    assert!(matches!(reason, Reason::Damaged { .. }), "{reason:?}");
    l.list().start_fresh(&reason).expect("a fresh start");
}

const AFTER: &str = "2026-12-22T23:00:00Z";

#[test]
fn t49_what_comes_back() {
    let mut l = L::dreaming("t49-a");
    l.add(CH1, PNPM);
    l.add(CH1, "Dropped");
    l.drop_item(W2);
    fresh(&l);
    assert_eq!(l.items(), want(&[]), "a, b");
    l.settled("a, b");
    assert_eq!(l.said(), 2, "the records stay");
    l.home.fc.forward(Duration::from_secs(60));
    assert_eq!(l.add(CH1, PNPM), (W3.to_owned(), true), "e");
    l.settled("e");
    assert_eq!(l.sources(W3), ["CH1 14"], "e: from the new record");
    l.stop();
    std::fs::remove_file(l.pending_file(PA)).expect("the file");
    l.start();
    assert_eq!(l.items(), want(&[(W3, PNPM)]), "d");
    assert_eq!(l.list().sources_gone().expect("count"), 0);
    l.settled("d");
}

#[test]
fn t49_the_box_makes_its_items_anew() {
    let mut l = L::dreaming("t49-c");
    l.save_spans(vec![
        typed("Use pnpm.\nShort commits.\n"),
        pasted("From the web."),
    ])
    .expect("the box");
    l.add(CH1, "use pnpm.");
    l.drop_item(W2);
    l.told();
    fresh(&l);
    let anew = want(&[(W3, "Use pnpm."), (W4, "Short commits.")]);
    assert_eq!(l.items(), anew, "c, g: at once, the dropped one too");
    assert_eq!(l.told(), [PA]);
    assert_eq!(l.sources(W3), ["box"], "h");
    for id in [W3, W4] {
        assert_eq!(l.kept(id)["at"], AFTER, "the time of the fresh start");
    }
    assert_eq!(l.ledger(), [format!("added {W3}"), format!("added {W4}")]);
    let file = L::json(&l.box_file());
    let named = [&file["lines"][0]["item"], &file["lines"][1]["item"]];
    assert_eq!(named, [W3, W4], "the box names them");
    l.settled("c, g, h");
    assert_eq!(l.sources(W3), ["box"], "h: an old record adds nothing");
    assert_eq!(l.list().sources_gone().expect("count"), 0);
}

#[test]
fn t49_f_a_cut_before_its_line() {
    let l = L::dreaming("t49-f");
    l.add(CH1, PNPM);
    l.save(&["Short commits."]).expect("the box");
    l.home.fc.forward(Duration::from_secs(3_600));
    put(&l.home.d().join("candidates").join("user.json"), "not json");
    l.w().recover().expect_err("damaged");
    let Status::Unavailable { reason } = l.w().status() else {
        panic!("not damaged");
    };
    let image = l.image_at("aside ");
    l.list().start_fresh(&reason).expect("a fresh start");
    let mut l = image.stopped("t49-f-cut");
    l.home.fc.forward(Duration::from_secs(3_600));
    l.open();
    l.list().compare(l.records()).expect("compare");
    assert_eq!(l.items(), want(&[]), "nothing old while it waits");
    let waits = l.w().recover().expect("recover");
    assert!(
        matches!(waits, svapna_dream::Recovery::Waiting { run: None, .. }),
        "memory isn't ok here: {waits:?}"
    );
    l.list().finish().expect_err("it waits");
    l.rem(CH1, "Use tabs.").expect_err("it waits");
    assert_eq!((l.items(), l.said()), (want(&[]), 1));
}

/// N24: said after the fresh start, though the clock doesn't say so.
#[test]
fn n24_said_after_it_in_the_same_second_or_with_the_clock_set_back() {
    for set_back in [false, true] {
        let mut l = L::dreaming("n24");
        l.add(CH1, "Old words");
        fresh(&l);
        if set_back {
            l.home.fc.set("2026-12-22T22:30:00.000Z");
        }
        l.task(CH1, TK2);
        let (id, _) = l.add(CH1, PNPM);
        assert_eq!(l.items(), want(&[(&id, PNPM)]), "{set_back}");
        l.restart();
        assert_eq!(
            l.items(),
            want(&[(&id, PNPM)]),
            "a true item is never lost, clock set back: {set_back}"
        );
    }
}
