//! Putting an outside change back (T-M1-135, 137, and the revert parts of 86, 87, 134).

use std::sync::{Arc, Mutex};

use serde_json::json;
use svapna_memory::{Action, CommitId, LiveRef, MemoryError, Seams, Step};
use svapna_store::git::FoundKind;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

fn bad(lab: &Lab) -> CommitId {
    let bytes = node("55555555", "NODE-TEXT-90").replace('\n', "\r\n");
    with(lab, vec![put_file("user/nodes/55555555.md", bytes)])
}

#[test]
fn t135_the_rejected_commit_is_kept_once() {
    let lab = Lab::trusted("rejected");
    let last = lab.mem.commit;
    let (first, other) = (bad(&lab), good(&lab));
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let state = lab.state_text();
    lab.set_live(first);
    mem.sees("the first", first, last);
    let got = mem.accept();
    assert!(
        matches!(got, Err(MemoryError::CheckFailed { .. })),
        "{got:?}"
    );
    let objects = lab.objects();
    mem.heard.take();
    for (commit, name, refs) in [
        (first, Some("rejected/1"), these(&[("rejected/1", first)])),
        (first, None, these(&[("rejected/1", first)])),
        (
            other,
            Some("rejected/2"),
            these(&[("rejected/1", first), ("rejected/2", other)]),
        ),
    ] {
        lab.set_live(commit);
        mem.sees("held", commit, last);
        mem.heard.take();
        spy.forget();
        mem.put_back().expect("a revert");
        mem.assert_ok("put back", last);
        assert_eq!(mem.heard.take(), [mem.repo.status()]);
        assert_eq!(numbered(&lab), refs);
        let mut want = Vec::new();
        if let Some(name) = name {
            want.push(moving(&format!("refs/svapna/{name}"), commit, &zeros()));
        }
        want.push(moving(LIVE, last, &commit.to_string()));
        assert_eq!(moves(&spy), want);
        assert_eq!(live_text(&lab), format!("{last}\n"));
        assert_eq!(lab.state_text(), state);
        assert_eq!(lab.objects(), objects, "a revert writes no object");
        assert_all_guarded(&lab, &spy, t0());
    }
    let next = mem.wrote(&one("NODE-TEXT-91"), Action::Create);
    assert_eq!(lab.header(next)[1], format!("parent {last}"));
    drop(mem);
    assert_reopens(&lab, "after a restart", next);
}

/// Puts `live` back from what `plant` makes of it, and gives the ref moves it took and the steps.
fn put_back_from(
    what: &str,
    live: LiveRef,
    plant: impl FnOnce(&Lab),
) -> (Lab, Vec<Vec<String>>, Vec<Step>) {
    let lab = Lab::trusted("from");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let steps = Steps::default();
    let mem = lab.begin_on(&spy, steps.seams());
    let state = lab.state_text();
    plant(&lab);
    mem.look();
    mem.assert_held(what, live, Some(last));
    steps.take();
    spy.forget();
    mem.put_back().unwrap_or_else(|e| panic!("{what}: {e:?}"));
    mem.assert_ok(what, last);
    let moves = moves(&spy);
    assert_eq!(lab.live(), last, "{what}");
    assert_eq!(lab.state_text(), state, "{what}");
    drop(mem);
    assert_reopens(&lab, what, last);
    (lab, moves, steps.take())
}

#[test]
fn t137_a_live_that_is_gone_or_names_no_commit() {
    let what = "deleted";
    let (lab, moved, steps) = put_back_from(what, LiveRef::Absent, |lab| {
        std::fs::remove_file(lab.live_file()).expect("delete");
    });
    let last = lab.mem.commit;
    assert_eq!(moved, [moving(LIVE, last, &zeros())]);
    assert_eq!(steps, [Step::RefMoved]);
    assert_eq!(numbered(&lab), these(&[]));

    let missing = "ab".repeat(32);
    let (lab, moved, steps) = put_back_from("a missing object", LiveRef::Foreign, |lab| {
        put(&lab.live_file(), format!("{missing}\n"));
    });
    assert_eq!(moved, [moving(LIVE, last, &missing)]);
    assert_eq!(steps, [Step::RefMoved]);
    assert_eq!(numbered(&lab), these(&[]));

    let tree = Arc::new(Mutex::new(String::new()));
    let id = Arc::clone(&tree);
    let (lab, moved, _) = put_back_from("a tree", LiveRef::Foreign, |lab| {
        let tree = lab.id_at(lab.mem.commit, "").to_string();
        put(&lab.live_file(), format!("{tree}\n"));
        *id.lock().expect("id") = tree;
    });
    assert_eq!(moved, [moving(LIVE, last, &tree.lock().expect("id"))]);
    assert_eq!(numbered(&lab), these(&[]));
}

#[test]
fn t137_a_live_that_is_something_else() {
    let other = Arc::new(Mutex::new(None));
    let elsewhere = Arc::clone(&other);
    let (lab, moved, steps) = put_back_from("a symbolic ref", LiveRef::Foreign, |lab| {
        let x = good(lab);
        plant_ref(lab, "refs/heads/other", x);
        put(&lab.live_file(), "ref: refs/heads/other\n");
        *elsewhere.lock().expect("other") = Some(x);
    });
    let last = lab.mem.commit;
    let other = other.lock().expect("other").expect("a commit");
    assert_eq!(moved, [moving(LIVE, last, &zeros())]);
    assert_eq!(steps, [Step::ForeignRemoved, Step::RefMoved]);
    assert_eq!(live_text(&lab), format!("{last}\n"), "a plain ref");
    let still = lab.hg(&["rev-parse", "refs/heads/other"]);
    assert_eq!(still, other.to_string());
    assert_eq!(numbered(&lab), these(&[]));

    let (lab, moved, steps) = put_back_from("junk over last", LiveRef::Foreign, |lab| {
        lab.hg(&["pack-refs", "--all"]);
        put(&lab.live_file(), "junk text\n");
    });
    assert_eq!(moved, Vec::<Vec<String>>::new());
    assert_eq!(steps, [Step::ForeignRemoved]);
    assert!(!lab.live_file().exists(), "packed only");
    assert_eq!(numbered(&lab), these(&[]));

    let below = Arc::new(Mutex::new(None));
    let packed = Arc::clone(&below);
    let (lab, moved, steps) = put_back_from("junk over a commit", LiveRef::Foreign, |lab| {
        let commit = good(lab);
        lab.set_live(commit);
        lab.hg(&["pack-refs", "--all"]);
        put(&lab.live_file(), "junk text\n");
        *packed.lock().expect("packed") = Some(commit);
    });
    let below = below.lock().expect("packed").expect("a commit");
    let kept = moving("refs/svapna/rejected/1", below, &zeros());
    assert_eq!(moved, [kept, moving(LIVE, last, &below.to_string())]);
    assert_eq!(
        steps,
        [Step::ForeignRemoved, Step::RejectedKept, Step::RefMoved]
    );
    assert_eq!(numbered(&lab), these(&[("rejected/1", below)]));

    let (lab, moved, steps) = put_back_from("an empty folder", LiveRef::Foreign, |lab| {
        std::fs::remove_file(lab.live_file()).expect("delete");
        std::fs::create_dir(lab.live_file()).expect("a folder");
    });
    assert_eq!(moved, [moving(LIVE, last, &zeros())]);
    assert_eq!(steps, [Step::ForeignRemoved, Step::RefMoved]);
    assert_eq!(numbered(&lab), these(&[]));
}

#[test]
fn t137_a_folder_that_is_not_empty() {
    let lab = Lab::trusted("full-folder");
    let last = lab.mem.commit;
    let mem = lab.begin();
    std::fs::remove_file(lab.live_file()).expect("delete");
    let inside = lab.live_file().join("notes.txt");
    put(&inside, "kept");
    mem.look();
    mem.assert_held("a folder", LiveRef::Foreign, Some(last));
    let before = Before::of(&lab);
    assert_io("a folder", &mem.put_back(), &lab.live_file());
    before.assert_same(&lab, "a folder");
    mem.assert_held("a folder", LiveRef::Foreign, Some(last));
    std::fs::remove_file(&inside).expect("delete");
    mem.put_back().expect("an empty folder");
    mem.assert_ok("an empty folder", last);
}

#[test]
fn t137_a_link_at_live() {
    let lab = Lab::trusted("linked-live");
    let last = lab.mem.commit;
    let mem = lab.begin();
    put(&lab.victim().join("keep.txt"), "keep");
    let victim = snap(&lab.victim());
    std::fs::remove_file(lab.live_file()).expect("delete");
    junction(&lab.live_file(), &lab.victim());
    mem.look();
    mem.assert_held("a link", LiveRef::Foreign, Some(last));
    let reason = found_at(&lab, &lab.live_file(), FoundKind::Link);
    assert_unavailable_error("a link", mem.put_back(), &reason);
    mem.assert_unavailable("a link", &reason);
    assert_eq!(snap(&lab.victim()), victim);
    std::fs::remove_dir(lab.live_file()).expect("the link");
    let _ = mem.repo.recheck(None);
    mem.assert_held("no link", LiveRef::Absent, Some(last));
    mem.put_back().expect("a revert");
    mem.assert_ok("no link", last);
}

#[test]
fn t134_a_revert_that_loses_its_swap() {
    for what in ["another commit", "deleted", "back at last"] {
        let lab = Lab::trusted("revert-swap");
        let last = lab.mem.commit;
        let first = good(&lab);
        let second = good_on(&lab, first, "meanwhile");
        lab.set_live(first);
        let gate = Gate::default();
        let mem = lab.opening().seams(gate.after(Step::RejectedKept)).begin();
        mem.heard.take();
        let got = std::thread::scope(|s| {
            let back = s.spawn(|| mem.put_back());
            gate.wait();
            match what {
                "another commit" => lab.set_live(second),
                "deleted" => std::fs::remove_file(lab.live_file()).expect("delete"),
                _ => lab.set_live(last),
            }
            gate.open();
            back.join().expect("join")
        });
        lab.assert_recorded(what, Some(last), None);
        let mut kept = vec![("rejected/1", first)];
        if what == "back at last" {
            got.expect("it is where a revert puts it");
        } else {
            let now = if what == "deleted" {
                assert!(!lab.live_file().exists(), "not written over");
                LiveRef::Absent
            } else {
                assert_eq!(lab.live(), second, "not written over");
                kept.push(("rejected/2", second));
                LiveRef::At(second)
            };
            match got {
                Err(MemoryError::Held { live, last: known }) => {
                    assert_eq!((live, known), (now, Some(last)), "{what}");
                }
                other => panic!("{what}: {other:?}"),
            }
            mem.assert_held(what, now, Some(last));
            assert_eq!(mem.heard.take(), [mem.repo.status()], "{what}");
            mem.put_back().expect("a revert");
        }
        mem.assert_ok(what, last);
        assert_eq!(numbered(&lab), these(&kept), "{what}");
    }
}

#[test]
fn t134_a_revert_whose_ref_move_does_not_end() {
    std::thread::scope(|s| {
        s.spawn(|| {
            let lab = Lab::trusted("revert-late");
            let last = lab.mem.commit;
            std::fs::remove_file(lab.live_file()).expect("delete");
            let spy = lab.spy();
            let mem = lab.opening().git(spy.located()).seams(cut_off()).begin();
            spy.rule("hang_after", json!("update-ref"));
            mem.put_back().expect("the ref had moved");
            mem.assert_ok("moved, then killed", last);
        });
        s.spawn(|| {
            let lab = Lab::trusted("revert-fails");
            let last = lab.mem.commit;
            let outside = good(&lab);
            lab.set_live(outside);
            let spy = lab.spy();
            let mem = lab.opening().git(spy.located()).begin();
            spy.on("fail", "update-ref", &json!(128));
            let got = mem.put_back();
            assert!(matches!(got, Err(MemoryError::Git(_))), "{got:?}");
            mem.assert_held("not moved", LiveRef::At(outside), Some(last));
            assert_eq!(lab.live(), outside);
            spy.rule("fail", json!(null));
            mem.put_back().expect("a revert");
            mem.assert_ok("put back", last);
        });
    });
}
