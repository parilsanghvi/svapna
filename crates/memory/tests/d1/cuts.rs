//! A run's write cut at each step, then a restart (T-D1-62; T-M1-121 and 122 through `write_run`).

use std::thread;

use serde_json::json;
use svapna_memory::{CommitId, Step};

use crate::h::*;
use crate::own::*;
use crate::runs::*;
use crate::tools::*;

/// Restarts and fails unless memory is whole at `want`, and the run is found when that isn't `base`.
fn assert_restarts(lab: &Lab, what: &str, base: CommitId, want: CommitId) {
    assert_reopens(lab, what, want);
    lab.assert_sound(what);
    let mem = lab.begin();
    assert!(!mem.repo.has_pending(), "{what}");
    let found = mem.reader.find_run(&run_id(R), base, far());
    let made = Some(want).filter(|commit| *commit != base);
    assert_eq!(found.expect("an answer"), made, "{what}");
}

#[test]
fn t62_a_cut_after_each_step() {
    let whole = Lab::trusted("run-cut-none");
    let commit = whole.open().ran(&three_dreamt("NODE-TEXT-E0"));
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
                let lab = Lab::trusted("run-cut");
                let base = lab.mem.commit;
                let changes = three_dreamt("NODE-TEXT-E0");
                Cut::start_as(&lab, &real_git(), Some(step), &changes, Some(R)).end_there();
                let moved = [Step::RefMoved, Step::LastRecorded].contains(&step);
                assert_eq!(lab.live(), if moved { commit } else { base }, "{what}");
                assert_restarts(&lab, &what, base, if kept { commit } else { base });
            });
        }
    });
}

#[test]
fn t62_a_cut_before_the_blobs_are_stored() {
    let lab = Lab::trusted("run-cut-early");
    let base = lab.mem.commit;
    let spy = lab.spy();
    spy.rule("hang", json!("hash-object"));
    let changes = three_dreamt("NODE-TEXT-E1");
    let mut cut = Cut::start_as(&lab, &spy.located(), None, &changes, Some(R));
    assert_eq!(cut.next(), "opened");
    wait_until("git is asked to store the blobs", || {
        spy.subs() == ["hash-object"]
    });
    drop(cut);
    assert_restarts(&lab, "before step 8", base, base);
}

#[test]
fn t62_a_lost_ref_update_is_made_again() {
    let lab = Lab::trusted("run-cut-lost");
    let base = lab.mem.commit;
    let changes = three_dreamt("NODE-TEXT-E2");
    Cut::start_as(&lab, &real_git(), Some(Step::RefMoved), &changes, Some(R)).end_there();
    let commit = lab.live();
    assert_ne!(commit, base);
    put(&lab.live_file(), format!("{base}\n"));
    assert_restarts(&lab, "a lost ref", base, commit);
}
