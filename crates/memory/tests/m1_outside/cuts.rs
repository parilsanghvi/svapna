//! Cuts inside an acknowledge, a revert, a fresh start and `gc`, each then a restart (T-M1-133, 138, 149, 170, and M1-A8, M1-A12, M1-A15).

use std::thread;
use std::time::Duration;

use serde_json::json;
use svapna_memory::{CommitId, LiveRef, Seams, StateName, Step, UnavailableReason};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

fn cut(lab: &Lab, act: &str, step: Step) {
    stand_in(lab, &real_git(), act, Some(step)).end_there();
}

fn assert_whole(lab: &Lab, what: &str, trusted: CommitId) {
    lab.assert_sound(what);
    assert_no_locks(lab, what);
    let refs = numbered(lab);
    let names = refs.values().map(|id| format!("{id}^{{tree}}"));
    for name in names.chain([format!("{trusted}^{{tree}}")]) {
        lab.hg(&["ls-tree", "-r", &name]);
    }
}

#[test]
fn t133_inside_an_acknowledge() {
    let lab = Lab::trusted("cut-ack");
    let last = lab.mem.commit;
    let outside = rewritten(&lab, "rewritten");
    lab.set_live(outside);
    let held = |what: &str| {
        let mem = lab.begin();
        mem.assert_held(what, LiveRef::At(outside), Some(last));
        lab.assert_recorded(what, Some(last), None);
        lab.assert_tmp_empty(what);
        assert_eq!(numbered(&lab), these(&[("kept/1", last)]), "{what}");
        assert_whole(&lab, what, last);
    };
    cut(&lab, "acknowledge", Step::OldTipKept);
    held("the old tip was kept");
    cut(&lab, "acknowledge", Step::CommitBuilt);
    held("the commit was built");
    cut(&lab, "acknowledge", Step::PendingRecorded);
    assert!(
        lab.state_text()
            .contains(&format!("\"base\":\"{outside}\""))
    );
    held("pending was recorded");
    cut(&lab, "acknowledge", Step::RefMoved);
    let made = lab.live();
    assert_ne!(made, outside);
    lab.assert_recorded("the ref moved", Some(last), Some((made, outside)));
    assert_reopens(&lab, "the ref moved", made);
    assert_eq!(numbered(&lab), these(&[("kept/1", last)]));
    let want = accepted(&[PA, "user"], outside, Some(last));
    assert_eq!(lab.message(made), want);
    assert_whole(&lab, "the ref moved", made);
}

#[test]
fn t133_inside_an_acknowledge_with_no_last() {
    let lab = Lab::valid("cut-ack-first");
    let live = lab.mem.commit;
    cut(&lab, "acknowledge", Step::PendingRecorded);
    let mem = lab.begin();
    mem.assert_held("pending was recorded", LiveRef::At(live), None);
    drop(mem);
    cut(&lab, "acknowledge", Step::RefMoved);
    let made = lab.live();
    assert_ne!(made, live);
    assert_reopens(&lab, "the ref moved", made);
}

#[test]
fn t138_inside_a_revert() {
    let lab = Lab::trusted("cut-revert");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let state = lab.state_text();
    cut(&lab, "revert", Step::RejectedKept);
    let mem = lab.begin();
    mem.assert_held("kept", LiveRef::At(outside), Some(last));
    assert_eq!(numbered(&lab), these(&[("rejected/1", outside)]));
    drop(mem);
    cut(&lab, "revert", Step::RefMoved);
    assert_eq!(lab.live(), last);
    assert_eq!(numbered(&lab), these(&[("rejected/1", outside)]));
    assert_eq!(lab.state_text(), state);
    assert_reopens(&lab, "moved", last);

    put(&lab.live_file(), "junk text\n");
    cut(&lab, "revert", Step::ForeignRemoved);
    let mem = lab.begin();
    mem.assert_held("the file was removed", LiveRef::Absent, Some(last));
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
    assert_eq!(lab.state_text(), state);
}

#[test]
fn t149_gc_after_a_cut_write() {
    let lab = Lab::trusted("cut-then-gc");
    let last = lab.mem.commit;
    let (kept, rejected) = (rewritten(&lab, "kept"), good(&lab));
    plant_ref(&lab, "refs/svapna/kept/1", kept);
    plant_ref(&lab, "refs/svapna/rejected/1", rejected);
    let step = Some(Step::ReadBack);
    Cut::start(&lab, &real_git(), step, &three("NODE-TEXT-70")).end_there();
    let mem = lab.begin();
    mem.assert_ok("a cut write", last);
    mem.repo.gc().expect("gc");
    assert_whole(&lab, "after gc", last);
    for commit in [last, kept, rejected] {
        mem.reader.read_tree(commit, far()).expect("a whole tree");
    }
    let refs = these(&[("kept/1", kept), ("rejected/1", rejected)]);
    assert_eq!(numbered(&lab), refs);
}

/// A repo with refs of every kind, loose and packed, and enough objects for `gc` to be some while.
fn busy(label: &str) -> (Lab, CommitId) {
    let lab = Lab::trusted(label);
    let last = lab.mem.commit;
    plant_ref(&lab, "refs/svapna/kept/1", rewritten(&lab, "kept"));
    lab.hg(&["pack-refs", "--all"]);
    plant_ref(&lab, "refs/svapna/rejected/1", good(&lab));
    let changes = (0..60).map(|n| {
        let id = format!("{n:08}").replace('0', "a");
        put_file(&format!("user/bench/{id}.md"), node(&id, "NODE-TEXT-71"))
    });
    let next = with(&lab, changes.collect());
    lab.set_live(next);
    lab.record(Some(next), None);
    assert_ne!(next, last);
    (lab, next)
}

fn assert_after_a_cut_gc(lab: &Lab, what: &str, trusted: CommitId) {
    let refs = numbered(lab);
    assert_eq!(refs.len(), 2, "{what}: {refs:?}");
    let mem = lab.begin();
    mem.assert_ok(what, trusted);
    assert_whole(lab, what, trusted);
    mem.repo.gc().unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(numbered(lab), refs, "{what}");
    mem.assert_ok(what, trusted);
    assert_whole(lab, what, trusted);
    mem.reader.read_tree(trusted, far()).expect("the tree");
}

#[test]
fn a12_gc_ended_while_git_runs() {
    let (lab, trusted) = busy("cut-gc-held");
    let spy = lab.spy();
    let lock = lab.live_file().with_extension("lock");
    spy.on("lock", "gc", &json!(lock));
    let mut child = passing(&lab, &spy.located(), "gc", Step::ReaderStopped);
    assert_eq!(child.next(), "opened");
    assert_eq!(child.next(), "passing");
    wait_until("git holds a lock", || lock.exists());
    for name in [
        "gc.pid",
        "gc.pid.lock",
        "packed-refs.lock",
        "packed-refs.new",
    ] {
        put(&lab.repo().join(name), "");
    }
    drop(child);
    assert_after_a_cut_gc(&lab, "ended holding locks", trusted);
}

#[test]
fn a12_gc_ended_at_any_moment() {
    thread::scope(|s| {
        for part in 0..3_u64 {
            s.spawn(move || {
                for n in 0..4 {
                    let delay = (n * 3 + part) * 40;
                    let what = format!("ended after {delay} ms");
                    let (lab, trusted) = busy("cut-gc");
                    let mut child = passing(&lab, &real_git(), "gc", Step::ReaderStopped);
                    assert_eq!(child.next(), "opened");
                    assert_eq!(child.next(), "passing");
                    thread::sleep(Duration::from_millis(delay));
                    drop(child);
                    assert_after_a_cut_gc(&lab, &what, trusted);
                }
            });
        }
    });
}

/// Memory whose trusted commit fails the start check.
fn failing(label: &str) -> Lab {
    let lab = Lab::trusted(label);
    let bad = with(&lab, vec![put_file("user/notes.txt", "NODE-TEXT-72")]);
    lab.set_live(bad);
    lab.record(Some(bad), None);
    put(&lab.tmp().join("left.txt"), "left");
    lab
}

#[test]
fn t170_inside_a_fresh_start() {
    use Step::{
        FirstCommitMade, FirstRecorded, FirstRefSet, FolderMade, RepoInPlace, RepoMade,
        RepoSetAside, StateFileSetAside, TempSetAside,
    };
    thread::scope(|s| {
        for step in [
            FolderMade,
            RepoSetAside,
            StateFileSetAside,
            TempSetAside,
            RepoMade,
            FirstCommitMade,
            FirstRefSet,
            RepoInPlace,
            FirstRecorded,
        ] {
            s.spawn(move || cut_fresh(step));
        }
    });
}

fn cut_fresh(step: Step) {
    let what = format!("{step:?}");
    let lab = failing("cut-fresh");
    let repo = snap(&lab.repo());
    let state = lab.state_text();
    cut(&lab, "startFresh", step);
    let first = broken(&lab, 1);
    let aside = |name: &str| first.join(name);
    let moved = snap(&first);
    let mem = lab.begin();
    let status = mem.repo.status();
    let is_startcheck = matches!(
        status.reason,
        Some(UnavailableReason::StartCheckFailed { .. })
    );
    match step {
        Step::FolderMade => {
            assert!(is_startcheck, "{what}: {status:?}");
            assert!(snap(&lab.repo()) == repo, "{what}: nothing moved");
            assert!(moved.is_empty(), "{what}");
        }
        Step::RepoSetAside => {
            mem.assert_unavailable(&what, &UnavailableReason::RepoMissing);
            assert_eq!(lab.state_text(), state, "{what}");
        }
        _ => {
            mem.assert_ok(&what, lab.live());
            assert_eq!(lab.header(lab.live()).len(), 3, "{what}: no parent");
            assert!(lab.tree(lab.live()).is_empty(), "{what}");
            lab.assert_tmp_empty(&what);
            assert_eq!(
                std::fs::read_to_string(aside("memory.state.json")).ok(),
                Some(state)
            );
        }
    }
    if step != Step::FolderMade {
        let kept = snap(&aside("memory.git"));
        assert!(kept == repo, "{what}: the repo is as it was");
    }
    assert_eq!(
        status.can_start_fresh,
        status.state != StateName::Ok,
        "{what}"
    );
    assert!(snap(&first) == moved, "{what}: left alone");
    if status.can_start_fresh {
        mem.repo.start_fresh().expect("again");
        mem.assert_ok(&what, lab.live());
        assert!(broken(&lab, 2).exists(), "{what}: a folder of its own");
        assert!(snap(&first) == moved, "{what}: left alone");
    }
    assert_reopens_empty(&lab, &what, mem);
}

fn assert_reopens_empty(lab: &Lab, what: &str, mem: Repo) {
    drop(mem);
    let mem = lab.begin();
    mem.assert_ok(what, lab.live());
    let tree = mem.reader.read_tree(mem.at(), far()).expect("a tree");
    assert!(tree.files.is_empty(), "{what}");
    let next = mem.wrote(&one("NODE-TEXT-73"), svapna_memory::Action::Create);
    mem.assert_ok(what, next);
}

#[test]
fn t170_with_a_state_file_from_a_newer_svapna() {
    let lab = Lab::valid("cut-newer");
    let state = "{\"v\":2,\"last\":null}\n";
    put(&lab.state_file(), state);
    cut(&lab, "startFresh", Step::RepoSetAside);
    assert!(!lab.repo().exists());
    let mem = lab.opening().seams(Seams::default()).begin();
    let path = "memory.state.json".to_owned();
    mem.assert_unavailable("newer", &UnavailableReason::NewerFormat { path });
    assert!(mem.repo.status().can_start_fresh);
    assert_eq!(lab.state_text(), state);
    mem.repo.start_fresh().expect("again");
    let kept = broken(&lab, 2).join("memory.state.json");
    assert_eq!(std::fs::read_to_string(kept).expect("kept"), state);
    assert_reopens_empty(&lab, "newer", mem);
}
