//! What a restart makes of a write or a first start that was cut at each step (T-M1-117, 121, 122).

use std::thread;

use serde_json::json;
use svapna_memory::{CommitId, Hash, Step};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

/// A home whose only change since `lab` was made is svapna's own.
fn assert_restarts(lab: &Lab, what: &str) -> CommitId {
    let mem = lab.open();
    let now = mem.at();
    mem.assert_ok(what, now);
    lab.assert_recorded(what, Some(now), None);
    lab.assert_tmp_empty(what);
    lab.assert_sound(what);
    assert_eq!(snap(&lab.victim()).len(), 1, "{what}");
    now
}

#[test]
fn t117_a_first_start_cut_after_each_step() {
    let steps = [
        Step::RepoMade,
        Step::FirstCommitMade,
        Step::FirstRefSet,
        Step::RepoInPlace,
        Step::FirstRecorded,
    ];
    thread::scope(|s| {
        for step in steps {
            s.spawn(move || {
                let what = format!("{step:?}");
                let lab = Lab::fresh("cut-start");
                Cut::start(&lab, &real_git(), Some(step), &[]).end_there();
                let in_place = [Step::RepoInPlace, Step::FirstRecorded].contains(&step);
                assert_eq!(lab.repo().exists(), in_place, "{what}");
                assert_eq!(
                    lab.state_file().exists(),
                    step == Step::FirstRecorded,
                    "{what}"
                );
                assert_eq!(assert_restarts(&lab, &what), first_commit(t0()), "{what}");
                let left = snap(&lab.home);
                assert!(!left.keys().any(|name| name.contains(".init-")), "{what}");
            });
        }
    });
}

/// What a write's commit should be, from its changes to MR-3.
fn cut_write(lab: &Lab) -> CommitId {
    let mem = lab.open();
    mem.write(&three("NODE-TEXT-60"), svapna_memory::Action::Edit)
        .expect("a whole write")
}

fn exists(lab: &Lab, id: Hash) -> bool {
    lab.hg_in(&["cat-file", "--batch-check"], format!("{id}\n").as_bytes())
        .ends_with(|c: char| c.is_ascii_digit())
}

#[test]
fn t122_a_write_cut_after_each_step() {
    let whole = Lab::trusted("cut-none");
    let commit = cut_write(&whole);
    let steps = [
        (Step::BlobsStored, false),
        (Step::CommitBuilt, false),
        (Step::ReadBack, false),
        (Step::PendingRecorded, true),
        (Step::RefMoved, true),
        (Step::LastRecorded, true),
    ];
    thread::scope(|s| {
        for (step, kept) in steps {
            s.spawn(move || {
                let what = format!("{step:?}");
                let lab = Lab::trusted("cut-write");
                let base = lab.mem.commit;
                Cut::start(&lab, &real_git(), Some(step), &three("NODE-TEXT-60")).end_there();
                let moved = [Step::RefMoved, Step::LastRecorded].contains(&step);
                assert_eq!(lab.live(), if moved { commit } else { base }, "{what}");
                assert_eq!(exists(&lab, commit.0), step != Step::BlobsStored, "{what}");
                match step {
                    Step::PendingRecorded | Step::RefMoved => {
                        lab.assert_recorded(&what, Some(base), Some((commit, base)));
                    }
                    Step::LastRecorded => lab.assert_recorded(&what, Some(commit), None),
                    _ => lab.assert_recorded(&what, Some(base), None),
                }
                let now = assert_restarts(&lab, &what);
                assert_eq!(now, if kept { commit } else { base }, "{what}");
            });
        }
    });
}

#[test]
fn t122_a_write_cut_before_its_blobs_are_stored() {
    let lab = Lab::trusted("cut-early");
    let spy = lab.spy();
    spy.rule("hang", json!("hash-object"));
    let mut cut = Cut::start(&lab, &spy.located(), None, &three("NODE-TEXT-61"));
    assert_eq!(cut.next(), "opened");
    wait_until("git is asked to store the blobs", || {
        spy.subs() == ["hash-object"]
    });
    let left = snap(&lab.tmp());
    assert_eq!(left.len(), 4, "the folder and its three files: {left:?}");
    drop(cut);
    assert_eq!(assert_restarts(&lab, "before step 8"), lab.mem.commit);
}

#[test]
fn t121_a_lost_ref_update_is_made_again() {
    let lab = Lab::trusted("cut-lost");
    let base = lab.mem.commit;
    let changes = three("NODE-TEXT-62");
    Cut::start(&lab, &real_git(), Some(Step::RefMoved), &changes).end_there();
    let commit = lab.live();
    assert_ne!(commit, base);
    put(&lab.live_file(), format!("{base}\n"));
    assert_eq!(assert_restarts(&lab, "a lost ref"), commit);
    assert_eq!(lab.live(), commit);
}
