//! A run in doubt: how one comes about, what recovery decides, and what everyone gets meanwhile (T-D1-38, 42, 52, 53).

use std::fs::File;
use std::sync::{Arc, Mutex};

use svapna_dream::{
    By, Committed, DreamError, EndReason, ItemStore, Recovery, Run, Status, Trace, Trigger, Wait,
};
use svapna_memory::{CommitId, Scope, StateName};

use crate::h::*;
use crate::lab::*;
use crate::own::*;
use crate::tools::shut;

fn assert_waits(what: &str, home: &Home, w: &World, why: Wait) {
    let run = Some(home.run().clone());
    let before = home.snap_home();
    for _ in 0..2 {
        let found = w.recover().unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(
            found,
            Recovery::Waiting {
                run: run.clone(),
                why
            },
            "{what}"
        );
    }
    assert_eq!(home.snap_home(), before, "{what}: nothing changed");
    assert_eq!(w.status(), Status::InDoubt { run }, "{what}");
}

/// NIGHT-M whose move of `live` failed while the state file can't be written, so that memory keeps its `pending` entry.
struct Kept {
    home: Home,
    frozen: Frozen,
}

impl Kept {
    fn new(label: &str) -> (Self, World) {
        let home = Home::begun(label);
        let w = home.open();
        let frozen = Frozen::new(&home.lab);
        let (hold, lock) = (frozen.clone(), Self::lock(&home));
        w.seam.on("memory PendingRecorded", move || {
            hold.take();
            put(&lock, "");
        });
        (Self { home, frozen }, w)
    }

    fn lock(home: &Home) -> std::path::PathBuf {
        home.lab.live_file().with_extension("lock")
    }

    /// Takes the faults away.
    fn free(&self, w: &World) {
        self.frozen.release();
        // Memory deletes a lock that git left behind by itself.
        let _ = std::fs::remove_file(Self::lock(&self.home));
        w.seam.calm();
    }

    /// The commit that isn't settled, seen by both doors.
    fn assert_kept(&self, what: &str, w: &World, run: &Run) {
        let (home, id) = (&self.home, self.home.run());
        assert_unapplied(what, run.commit(w.at(), |_| Ok(night(true))), Some(id));
        home.assert_untouched(what);
        assert_eq!(w.mem.status().state, StateName::Ok, "{what}");
        assert!(w.mem.has_pending(), "{what}: the entry is kept");
        let change = w.change(By::User, |_| panic!("{what}: `f` was called"));
        assert_unapplied(what, change, Some(id));
        for name in ["runs/R/result.json", "runs/R/note.json"] {
            assert!(home.has(name), "{what}: {name}");
        }
        assert_eq!(home.files(), before_files(), "{what}");
    }
}

#[test]
fn t38_a_b_memorys_own_repair_finishes_the_commit() {
    for restart in [true, false] {
        let what = if restart { "a" } else { "b" };
        let (kept, w) = Kept::new("kept-entry");
        let run = w.begin(Trigger::Now).expect("begin");
        kept.assert_kept(what, &w, &run);
        kept.free(&w);
        drop(run);
        let home = &kept.home;
        if restart {
            drop(w);
            let w = home.open();
            let run = home.run().clone();
            assert_eq!(w.recover().expect("a"), Recovery::Applied { run });
        } else {
            assert_eq!(w.mem.recheck(None).state, StateName::Ok);
            w.change(By::User, |state| {
                assert_eq!(
                    state.ledger.watermarks[&chat(CH1)],
                    25,
                    "b: the settled state"
                );
                Vec::new()
            })
            .expect("b");
        }
        home.assert_dreamt(what);
        home.assert_after(what);
    }
}

#[test]
fn t38_c_a_later_write_of_the_users_ends_it() {
    let (kept, w) = Kept::new("kept-then-write");
    let run = w.begin(Trigger::Now).expect("begin");
    kept.assert_kept("c", &w, &run);
    kept.free(&w);
    let edit = w.user_edit("the user goes on");
    w.change(By::User, |_| Vec::new()).expect("c");
    let home = &kept.home;
    assert!(!home.has("runs/R/note.json"), "c");
    assert_paid("c, the same `Run`", &run);
    drop((run, w));
    let w = home.open();
    assert_eq!(w.recover().expect("c"), Recovery::Nothing);
    assert_eq!(home.lab.live(), edit, "the dream's commit never comes back");
    home.assert_open_again("c", &w);
    let (_run, done) = w.commit_night(true);
    assert_eq!(done.expect("c"), Committed::Applied);
    home.assert_after("c");
    home.assert_dreamt_on("c", home.lab.live(), edit);
}

/// The commit memory's state file has as `pending`.
fn pending_commit(state_file: &std::path::Path) -> CommitId {
    let state: serde_json::Value =
        serde_json::from_slice(&std::fs::read(state_file).expect("the state file")).expect("json");
    commit_id(
        state["pending"]["commit"]
            .as_str()
            .expect("a pending commit"),
    )
}

#[test]
fn t38_d_nobody_can_read_live() {
    for moved in [false, true] {
        let what = format!("d, moved: {moved}");
        let home = Home::begun("unknown-move");
        let w = home.open();
        let (live, state) = (home.lab.live_file(), home.lab.state_file());
        let lock = live.with_extension("lock");
        let to = live.clone();
        let in_the_way = lock.clone();
        w.seam.on("memory PendingRecorded", move || {
            if moved {
                put(&to, format!("{}\n", pending_commit(&state)));
            }
            put(&in_the_way, "");
        });
        let held: Arc<Mutex<Option<File>>> = Arc::default();
        let to = Arc::clone(&held);
        w.seam.on("memory RefMoved", move || {
            *to.lock().expect("held") = Some(shut(&live));
        });
        let (run, done) = w.commit_night(true);
        assert_unapplied(&what, done, Some(home.run()));
        assert_eq!(home.files(), before_files(), "{what}");
        drop(run);
        held.lock().expect("held").take().expect("it was reached");
        drop(w);
        let _ = std::fs::remove_file(lock);
        let w = home.open();
        let run = home.run().clone();
        assert_eq!(
            w.recover().expect(&what),
            Recovery::Applied { run },
            "{what}"
        );
        home.assert_dreamt(&what);
        home.assert_after(&what);
    }
}

#[test]
fn t38_e_an_outside_commit_wins_the_swap() {
    let home = Home::begun("lost-swap");
    let w = home.open();
    let outside = home.lab.outside();
    let live = home.lab.live_file();
    w.seam.on("memory PendingRecorded", move || {
        put(&live, format!("{outside}\n"));
    });
    let (run, done) = w.commit_night(true);
    assert_unapplied("e", done, Some(home.run()));
    drop(run);
    assert_eq!(home.lab.live(), outside, "e");
    assert_waits("e", &home, &w, Wait::MemoryHeld);
    w.seam.calm();
    w.put_back();
    w.change(By::User, |_| Vec::new()).expect("e");
    home.assert_untouched("e");
    home.assert_open_again("e", &w);
}

/// Calls each method of a `Run` and gives what they say.
fn every_method(what: &str, w: &World, run: &Run) -> [Result<(), DreamError>; 4] {
    [
        run.append(Trace::Debates, "more", &[], answer("more")),
        run.stored(Trace::Debates, "d1").map(|_| ()),
        run.commit(w.at(), |_| panic!("{what}: `build` was called"))
            .map(|_| ()),
        run.drop_run(EndReason::Cancelled),
    ]
}

#[test]
fn t42_a_b_d_a_run_that_another_call_finished() {
    let home = Home::begun("out-of-date");
    let w = home.open();
    w.seam.refuse("write candidates/user.json");
    let (run, done) = w.commit_night(true);
    assert_unapplied("the fault", done, Some(home.run()));
    let before = home.snap();
    for got in every_method("a", &w, &run) {
        assert_unapplied("a", got, Some(home.run()));
    }
    assert_eq!(home.snap(), before, "a");

    w.seam.calm();
    w.change(By::User, |_| Vec::new()).expect("b");
    home.assert_after("b");
    let before = home.snap();
    for got in every_method("b", &w, &run) {
        assert_ended("b", got);
    }
    assert_eq!(home.snap(), before, "b");
    let got = w.begin(Trigger::Now).map(|_| ());
    assert!(matches!(got, Err(DreamError::Busy)), "d: {got:?}");
    assert_eq!(home.snap(), before, "d");
    drop(run);
    let next = w.begin(Trigger::Now).expect("d");
    assert!(!next.resumed(), "d");
    assert_ne!(next.id(), home.run(), "d");
}

#[test]
fn t42_c_a_run_that_another_call_opened_again() {
    let (kept, w) = Kept::new("opened-again");
    let run = w.begin(Trigger::Now).expect("begin");
    kept.assert_kept("c", &w, &run);
    let before = kept.home.snap();
    for got in every_method("c", &w, &run) {
        assert_unapplied("c", got, Some(kept.home.run()));
    }
    assert_eq!(kept.home.snap(), before, "c");
    kept.free(&w);
    let edit = w.user_edit("the user goes on");
    w.change(By::User, |_| Vec::new()).expect("c");
    assert_paid("c", &run);
    run.append(Trace::Debates, "more", &[], answer("more"))
        .expect("c");
    assert_eq!(
        run.stored(Trace::Debates, "more").expect("c"),
        Some(answer("more"))
    );
    assert_eq!(
        run.commit(edit, |_| Ok(night(true))).expect("c"),
        Committed::Applied
    );
    kept.home.assert_after("c");
}

/// A message no version of svapna writes, on a commit that is svapna's own by the state file.
fn odd_commit_on(home: &Home, parent: CommitId) -> CommitId {
    let tree = home.lab.id_at(parent, "");
    let odd = home.lab.raw_commit(tree, &[parent], b"hello\n");
    home.lab.set_live(odd);
    home.lab.record(Some(odd), None);
    odd
}

/// The repo, which recovery never changes.
fn repo(home: &Home) -> Snapped {
    snap(&home.lab.repo())
}

#[test]
fn t52_the_commit_is_there() {
    for row in ["a", "d", "f", "g"] {
        let home = Home::begun("table-there");
        home.cut(&["night-m"], "memory LastRecorded");
        let run = home.run().clone();
        match row {
            "d" => drop(home.lab.moved()),
            "f" => std::fs::remove_file(home.lab.state_file()).expect("the state file"),
            _ => {}
        }
        let w = if row == "g" {
            home.open_no_git()
        } else {
            home.open()
        };
        let state = w.mem.status();
        let want = match row {
            "a" => StateName::Ok,
            "g" => StateName::Unavailable,
            _ => StateName::Held,
        };
        assert_eq!(
            (state.state, state.last.is_some()),
            (want, !["f", "g"].contains(&row)),
            "{row}"
        );
        let before = repo(&home);
        match row {
            "f" => assert_waits(row, &home, &w, Wait::NoTrustedCommit),
            "g" => assert_waits(row, &home, &w, Wait::MemoryUnavailable),
            _ => {
                assert_eq!(w.recover().expect(row), Recovery::Applied { run }, "{row}");
                home.assert_after(row);
                assert_eq!(w.status(), Status::Ready, "{row}");
            }
        }
        assert!(
            repo(&home) == before,
            "{row}: recovery writes nothing to memory"
        );
    }
}

#[test]
fn t52_the_commit_is_not_there() {
    for row in ["b", "c", "e", "f", "h", "i"] {
        let home = Home::begun("table-missing");
        home.decide(true);
        let run = home.run().clone();
        let mut trusted = home.lab.mem.commit;
        match row {
            "e" => drop(home.lab.moved()),
            "f" => std::fs::remove_file(home.lab.state_file()).expect("the state file"),
            "h" | "i" => trusted = odd_commit_on(&home, trusted),
            _ => {}
        }
        let w = home.open();
        if ["c", "i"].contains(&row) {
            home.lab
                .record(Some(trusted), Some((commit_id(crate::nodes::H2), trusted)));
        }
        let before = repo(&home);
        match row {
            "c" | "i" => assert_waits(row, &home, &w, Wait::MemoryPending),
            "e" => assert_waits(row, &home, &w, Wait::MemoryHeld),
            "f" => assert_waits(row, &home, &w, Wait::NoTrustedCommit),
            _ => {
                assert_eq!(w.recover().expect(row), Recovery::Reopened { run }, "{row}");
                home.assert_before(row);
                home.assert_open_again(row, &w);
            }
        }
        assert!(
            repo(&home) == before,
            "{row}: recovery writes nothing to memory"
        );
    }
}

#[test]
fn t53_while_a_run_is_in_doubt() {
    for row in ["c", "e", "g"] {
        let home = Home::begun("meanwhile");
        home.decide(true);
        if row == "e" {
            home.lab.moved();
        }
        let base = home.lab.mem.commit;
        let mut w = if row == "g" {
            home.open_no_git()
        } else {
            home.open()
        };
        if row == "c" {
            home.lab
                .record(Some(base), Some((commit_id(crate::nodes::H2), base)));
        }
        let before = home.snap();
        let drop_one = || vec![remove_item(ItemStore::Pending, Scope::User, W2)];
        for _ in 0..2 {
            let change = w.change(By::User, |_| panic!("{row}: `f` was called"));
            assert_unapplied(row, change, Some(home.run()));
            assert_unapplied(row, w.begin(Trigger::Now), Some(home.run()));
        }
        assert_eq!(home.snap(), before, "{row}");
        let state = w.read().expect(row);
        assert_eq!(
            state.ledger.watermarks[&chat(CH1)],
            10,
            "{row}: the state on disk"
        );
        assert_eq!(state.candidates[&pa()].len(), 2, "{row}");
        assert_eq!(w.note(home.run()).expect(row), None, "{row}");
        assert_eq!(w.runs().expect(row).len(), 0, "{row}");
        match row {
            "c" => {
                w.reader.read_tree(base, far()).expect("memory can be read");
                drop(w);
                w = home.open();
            }
            "e" => w.put_back(),
            _ => assert_eq!(w.mem.recheck(Some(real_git())).state, StateName::Ok),
        }
        assert_eq!(home.snap(), before, "{row}: only a call settles it");
        w.change(By::User, |state| {
            assert_eq!(
                state.ledger.watermarks[&chat(CH1)],
                10,
                "{row}: the settled state"
            );
            drop_one()
        })
        .expect(row);
        assert!(!home.has("runs/R/result.json"), "{row}");
        let mut want = before_files();
        want.remove("pending/user.json");
        assert_eq!(home.files(), want, "{row}");
        assert_paid(row, &w.begin(Trigger::Now).expect(row));
    }
}

#[test]
fn t53_c_memory_can_be_written_meanwhile() {
    let home = Home::begun("write-meanwhile");
    home.decide(true);
    let w = home.open();
    let base = home.lab.mem.commit;
    home.lab
        .record(Some(base), Some((commit_id(crate::nodes::H2), base)));
    assert_waits("before", &home, &w, Wait::MemoryPending);
    let edit = w.user_edit("while a run is in doubt");
    assert_eq!(home.lab.live(), edit);
    w.change(By::User, |_| Vec::new())
        .expect("the entry is gone");
    home.assert_open_again("after", &w);
}
