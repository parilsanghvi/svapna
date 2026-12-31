//! The user changes memory once the dream's commit is there (T-D3-37), and rejects and restores (T-D3-50).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use svapna_dream::{BenchState, NightEnd, Recovery};
use svapna_memory::{Action, CommitId, DeleteReason, MemoryError};

use crate::build::Files;
use crate::lab::*;
use crate::night_d::after_d;
use crate::rig::{Place, files_at, line, text_of};
use crate::stop::Cut;
use crate::user::*;

/// What the user does after the commit; the last one is made on the commit before it.
const ACTS: [(&str, Action, Does); 6] = [
    ("edits", Action::Edit, |t| edit(t, "PA/nodes/pc000004")),
    ("moves", Action::Relink, |t| to_the_top(t, "PA", "pc000004")),
    ("deletes", Action::Delete, |t| {
        take_out(t, "PA/nodes/pc000004", DeleteReason::UserDeleted);
    }),
    ("rejects", Action::Delete, |t| {
        take_out(t, "PA/nodes/pc000004", DeleteReason::UserRejected);
    }),
    ("restores", Action::Restore, |t| {
        let old = Mem::d().files.node("PA/nodes/pc000003");
        restore(t, "PA", "pc000003", old);
    }),
    ("from an old view", Action::Edit, |t| {
        edit(t, "PA/nodes/pc000002");
    }),
];

const OLD_VIEW: &str = "from an old view";

/// Does it, and fails unless memory takes it, or refuses the one from an old view.
fn act(hand: &Hand, (name, action, does): (&str, Action, Does), old: CommitId) {
    if name != OLD_VIEW {
        hand.does(action, does);
        return;
    }
    let before = Mem::d().files;
    let changes = diff(&before, &before.with(does));
    let live = hand.at();
    let got = hand.try_on(old, &changes, action).expect_err(name);
    assert!(
        matches!(got, MemoryError::StaleBase { live: at } if at == live),
        "{got:?}"
    );
}

/// Memory once the dream and then the user are done.
fn want(name: &str, does: Does) -> Files {
    if name == OLD_VIEW {
        after_d()
    } else {
        after_d().with(does)
    }
}

/// The night after it with everything it knew still in hand changes nothing back.
fn assert_the_next_night_leaves_it(what: &str, place: &mut Place, files: &Files) {
    let live = place.home.lab.live();
    let old = place.night.list.clone();
    place.next(|mem| {
        assert_eq!(mem.kept(), [], "{what}: nothing waits");
        mem.night_of(old)
    });
    let end = place.commit().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_ne!(end, NightEnd::Later, "{what}");
    assert_eq!(place.home.lab.live(), live, "{what}: the next night");
    assert!(files_at(&place.home.lab, live) == *files, "{what}");
    place.assert_no_line_twice(what);
}

#[test]
fn t37_before_the_ledger() {
    for (name, action, does) in ACTS {
        let what = format!("{name}, before the ledger");
        let mut place = Place::begun("before-ledger", night_of_the_rows());
        let (hand, old, done) = (place.hand(), place.base, Arc::new(AtomicBool::new(false)));
        let is_done = Arc::clone(&done);
        place.w().seam.on("append ledger.jsonl", move || {
            if !is_done.swap(true, Ordering::SeqCst) {
                act(&hand, (name, action, does), old);
            }
        });
        let end = place.commit().unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(end, NightEnd::Applied, "{what}");
        assert!(done.load(Ordering::SeqCst), "{what}: the user acted");
        let files = want(name, does);
        place.ended(&what, &files, &night_of_the_rows().run());
        assert_eq!(place.program.built().len(), 1, "{what}");
        assert_the_next_night_leaves_it(&what, &mut place, &files);
    }
}

#[test]
fn t37_once_it_is_applied() {
    for (name, action, does) in ACTS {
        let what = format!("{name}, afterwards");
        let mut place = Place::begun("afterwards", night_of_the_rows());
        assert_eq!(place.commit().expect(name), NightEnd::Applied, "{what}");
        act(&place.hand(), (name, action, does), place.base);
        let files = want(name, does);
        place.ended(&what, &files, &night_of_the_rows().run());
        assert_the_next_night_leaves_it(&what, &mut place, &files);
    }
}

#[test]
fn t37_after_a_restart_and_before_it_is_settled() {
    for (name, action, does) in ACTS {
        let what = format!("{name}, while the run is in doubt");
        let mut place = Place::begun("in-doubt", night_of_the_rows());
        place.cut(&Cut::at("memory LastRecorded"));
        place.open();
        act(&place.hand(), (name, action, does), place.base);
        let live = place.home.lab.live();
        let found = place
            .w()
            .recover()
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let run = place.id().clone();
        assert_eq!(found, Recovery::Applied { run }, "{what}");
        assert_eq!(place.home.lab.live(), live, "{what}: memory isn't touched");
        let files = want(name, does);
        place.ended(&what, &files, &night_of_the_rows().run());
        assert_the_next_night_leaves_it(&what, &mut place, &files);
    }
}

#[test]
fn t50_rejected_faded_restored() {
    let mut place = Place::begun("restored", Mem::d().night([fade("PA/pc000003")]));
    place.applies("the first night");
    let first = place.home.lab.live();
    let hand = place.hand();
    let old = Mem::d();
    for (at, reason) in [
        ("PA/nodes/pc000002", DeleteReason::UserDeleted),
        ("user/nodes/vb000001", DeleteReason::UserRejected),
        ("PA/bench/pc000004", DeleteReason::UserRejected),
    ] {
        hand.does(Action::Delete, |t| {
            take_out(t, at, reason);
            if at.ends_with("pc000002") {
                t.join(
                    "PA/nodes/pxc00001",
                    crate::build::opens(["pc000006", "pc000007"]),
                );
            }
        });
    }
    let files = hand.files();
    let plain = text_of(&files, "PA/tombstones/pc000002");
    assert!(
        plain.starts_with("v = 1\n") && !plain.contains("summary"),
        "{plain}"
    );
    for at in ["user/tombstones/vb000001", "PA/tombstones/pc000004"] {
        let stone = text_of(&files, at);
        assert!(stone.starts_with("v = 2\n"), "{stone}");
        assert!(
            stone.contains("summary = ") && stone.contains("kind = "),
            "{stone}"
        );
        assert!(stone.contains("reason = [\"userRejected\"]"), "{stone}");
    }
    hand.does(Action::Restore, |t| {
        restore(t, "user", "vb000001", old.files.node("user/nodes/vb000001"));
    });
    hand.does(Action::Restore, |t| {
        restore(t, "PA", "pc000003", old.files.node("PA/nodes/pc000003"));
    });

    let before = hand.files();
    let live = place.home.lab.live();
    place.next(|mem| {
        let ops = ["PA/pc000003", "user/vb000001"].map(fade);
        let mut list: Vec<_> = ops.into_iter().map(|op| old.decide(op)).collect();
        list.push(old.decide(promote("PA/pc000004")));
        let mut night = mem.night_of(list);
        night.events = vec![score_set("vb000001", FIFTY), score_set("pc000003", FIFTY)];
        night
    });
    let out = place.applies("the night after the restore");
    assert_eq!(place.home.lab.live(), live, "no file changes");
    assert!(out.mem.files == before);
    assert_eq!(out.applied(), Vec::<String>::new());
    assert_eq!(
        out.keys(),
        [
            "scoreSet:vb000001:promoted".to_owned(),
            "scoreSet:pc000003:promoted".to_owned(),
            // The first night here has no facts and so left no line, as if the ledger were deleted (SF3).
            format!("placesRead:{first}"),
        ]
    );
    for id in ["vb000001", "pc000003"] {
        let known = &out.mem.state.ledger.nodes[&crate::nodes::id(id)];
        assert_eq!(known.score, Some(FIFTY), "{id}");
        let hidden = known.bench.as_ref().map(|bench| bench.state);
        assert!(
            !matches!(hidden, Some(BenchState::Probation | BenchState::Stale)),
            "{id}"
        );
    }
    assert!(before.node("PA/nodes/pc000003").protected);
    let commits = line(&place.home.lab);
    let dreams = commits.iter();
    let dreams = dreams.filter(|c| c.message.contains("Actor: dream"));
    assert_eq!(dreams.count(), 1, "only the first night wrote");
}
