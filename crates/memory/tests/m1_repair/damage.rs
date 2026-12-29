//! A failed `gc` and the rejected commits behind it (T-M1-194 to 197, 205).

use std::thread;

use svapna_memory::{Action, CommitId, MemoryError, Seams, StateName};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::rejects::*;
use crate::tools::*;

fn assert_works(mem: &Repo, what: &str, text: &str) {
    let read = mem.reader.read_blob(mem.at(), &path(&pa_node()), far());
    read.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let next = mem.wrote(&one(text), Action::Edit);
    mem.assert_ok(what, next);
}

#[test]
fn t194_a_missing_object() {
    thread::scope(|s| {
        for part in [Part::Blob, Part::Tree] {
            s.spawn(move || missing(part));
        }
    });
}

fn missing(part: Part) {
    let what = format!("a missing {part:?}");
    let r = Rejects::new("rj-missing", &[1, 2, 3]);
    r.miss(2, part);
    let spy = r.lab.spy();
    let mem = r.lab.begin_on(&spy, Seams::default());
    let state = r.lab.state_text();
    mem.heard.take();
    let got = mem.repo.gc();
    got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(collections(&spy), 2, "{what}");
    assert_eq!(drops(&spy), [dropping(2, r.all[&2])], "{what}");
    assert_eq!(tests(&spy).len(), 4, "{what}");
    assert_repair_guarded(&r.lab, &spy, t0());
    r.assert_dropped(&what, &[2], &[]);
    mem.assert_ok(&what, r.last());
    assert_eq!(mem.heard.take(), [], "{what}");
    assert_eq!(r.lab.state_text(), state, "{what}: no record");
    assert_no_locks(&r.lab, &what);
    r.lab.assert_tmp_empty(&what);

    assert_works(&mem, &what, "NODE-TEXT-A1");
    spy.forget();
    mem.repo.gc().expect("the next gc");
    assert_eq!(collections(&spy), 1, "{what}");
    assert_eq!(tests(&spy).len(), 0, "{what}");
    r.assert_dropped(&what, &[2], &[]);
}

#[test]
fn t195_a_cut_object_under_two_weeks_old() {
    thread::scope(|s| {
        for part in [Part::Blob, Part::Tree, Part::Commit] {
            s.spawn(move || cut_lately(part));
        }
    });
}

fn cut_lately(part: Part) {
    let what = format!("a cut {part:?}");
    let r = Rejects::new("rj-cut", &[1, 2, 3]);
    let own = r.own_objects(2);
    let file = r.lab.loose(r.cut(2, part));
    let (bytes, at) = (std::fs::read(&file).expect("damaged"), modified(&file));
    let spy = r.lab.spy();
    let mem = r.lab.begin_on(&spy, Seams::default());
    let dropped = [vec![dropping(2, r.all[&2])], Vec::new()];
    for (n, (runs, dropped)) in [2, 1].into_iter().zip(dropped).enumerate() {
        let what = format!("{what}, call {}", n + 1);
        spy.forget();
        mem.heard.take();
        assert_failed(&what, &mem.repo.gc());
        assert_eq!(collections(&spy), runs, "{what}");
        assert_eq!(drops(&spy), dropped, "{what}");
        assert_eq!(mem.heard.take(), [], "{what}");
        assert_eq!(mem.repo.status().state, StateName::Ok, "{what}");
        r.assert_dropped(&what, &[2], &[]);
        assert_works(&mem, &what, &format!("NODE-TEXT-A2 {n}"));
        assert_eq!(modified(&file), at, "{what}: its time stays");
        assert!(std::fs::read(&file).expect("still there") == bytes);
    }
    for id in &own {
        make_old(&r.lab.loose(*id));
    }
    spy.forget();
    let got = mem.repo.gc();
    got.unwrap_or_else(|e| panic!("{what}, two weeks later: {e:?}"));
    assert_eq!(collections(&spy), 1, "{what}");
    assert_eq!(tests(&spy).len(), 0, "{what}: no repair");
    assert!(!file.exists(), "{what}: git removed it");
    r.assert_dropped(&what, &[2], &[]);
}

#[test]
fn t196_a_cut_object_over_two_weeks_old() {
    thread::scope(|s| {
        for part in [Part::Blob, Part::Tree, Part::Commit] {
            s.spawn(move || cut_long_ago(part));
        }
    });
}

fn cut_long_ago(part: Part) {
    let what = format!("an old cut {part:?}");
    let r = Rejects::new("rj-old", &[1, 2, 3]);
    let own = r.own_objects(2);
    assert!(own.len() > 3, "{what}: {own:?}");
    r.cut(2, part);
    for id in &own {
        make_old(&r.lab.loose(*id));
    }
    let spy = r.lab.spy();
    let mem = r.lab.begin_on(&spy, Seams::default());
    let got = mem.repo.gc();
    got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(collections(&spy), 2, "{what}");
    assert_eq!(drops(&spy), [dropping(2, r.all[&2])], "{what}");
    let args = [
        "cat-file",
        "--batch-all-objects",
        "--batch-check=%(objectname)",
    ];
    let left = r.lab.hg(&args);
    for id in &own {
        assert!(!r.lab.loose(*id).exists(), "{what}: {id} is gone");
        assert!(!left.contains(&id.to_string()), "{what}: {id} is gone");
    }
    r.assert_dropped(&what, &[2], &[]);
    r.lab.assert_sound(&what);
    mem.assert_ok(&what, r.last());
}

/// Trusts `next`, whose history an earlier fixture commit is in.
fn trust(lab: &Lab, next: CommitId) {
    lab.set_live(next);
    lab.record(Some(next), None);
    drop_fixture_refs(lab);
}

fn assert_nothing_dropped(what: &str, lab: &Lab, next: CommitId) {
    let before = numbered(lab);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    mem.heard.take();
    assert_failed(what, &mem.repo.gc());
    assert_eq!(collections(&spy), 1, "{what}");
    assert_eq!(tested(&spy), [next.to_string()], "{what}: the control only");
    assert_eq!(drops(&spy), Vec::<Vec<String>>::new(), "{what}");
    assert_eq!(numbered(lab), before, "{what}");
    mem.assert_ok(what, next);
    assert_eq!(mem.heard.take(), [], "{what}");
}

fn halve(lab: &Lab, id: svapna_memory::Hash) {
    lab.damage(id, |bytes| bytes.truncate(bytes.len() / 2));
}

#[test]
fn t197_shared_with_older_trusted_history() {
    let lab = Lab::trusted("rj-live");
    let first = lab.mem.commit;
    let next = with(&lab, vec![put_file(ZERO, node("00000000", "newer"))]);
    let old = put_file(ZERO, &lab.mem.files[ZERO]);
    let new = put_file(OUTSIDE, node("44444444", "rejected"));
    let rejected = lab.import(&[NewCommit::new(From::At(next), "outside", vec![old, new])])[0];
    trust(&lab, next);
    plant_ref(&lab, &name(1), rejected);
    let shared = lab.id_at(first, ZERO);
    assert_eq!(lab.id_at(rejected, ZERO), shared);
    halve(&lab, shared);
    assert_nothing_dropped("below live", &lab, next);
}

#[test]
fn t197_shared_with_a_kept_ref() {
    let lab = Lab::trusted("rj-kept");
    let last = lab.mem.commit;
    let (kept, rejected) = (rewritten(&lab, "same"), good_on(&lab, last, "same"));
    plant_ref(&lab, "refs/svapna/kept/1", kept);
    plant_ref(&lab, &name(1), rejected);
    drop_fixture_refs(&lab);
    let shared = lab.id_at(kept, OUTSIDE);
    assert_eq!(lab.id_at(rejected, OUTSIDE), shared);
    std::fs::remove_file(lab.loose(shared)).expect("delete");
    assert_nothing_dropped("below a kept ref", &lab, last);
}

#[test]
fn t197_a_rejected_commit_accepted_later() {
    let lab = Lab::trusted("rj-accepted");
    let accepted = good_on(&lab, lab.mem.commit, "accepted");
    let gone = vec![Change::Remove(OUTSIDE.to_owned())];
    let next = lab.import(&[NewCommit::new(From::At(accepted), "later", gone)])[0];
    let other = good_on(&lab, lab.mem.commit, "other");
    trust(&lab, next);
    plant_ref(&lab, &name(1), accepted);
    let blob = lab.loose(lab.id_at(accepted, OUTSIDE));
    let whole = std::fs::read(&blob).expect("a loose object");
    std::fs::remove_file(&blob).expect("delete");
    assert_nothing_dropped("accepted later", &lab, next);
    put(&blob, whole);

    plant_ref(&lab, &name(2), other);
    std::fs::remove_file(lab.loose(lab.id_at(other, OUTSIDE))).expect("delete");
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    mem.repo.gc().expect("gc after the drop");
    let ids = [next, accepted, other].map(|id| id.to_string());
    assert_eq!(tested(&spy), ids);
    assert_eq!(drops(&spy), [dropping(2, other)]);
    assert_eq!(numbered(&lab), these(&[("rejected/1", accepted)]));
    assert_readable(&lab, "accepted later", accepted);
}

#[test]
fn t205_a_dropped_number_and_its_readers() {
    let lab = Lab::trusted("rj-number");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let put_back = |text: &str| {
        let outside = good_on(&lab, last, text);
        lab.set_live(outside);
        mem.sees(text, outside, last);
        mem.put_back().expect("a revert");
        outside
    };
    let (first, second) = (put_back("first"), put_back("second"));
    let both = [("rejected/1", first), ("rejected/2", second)];
    assert_eq!(numbered(&lab), these(&both));
    drop_fixture_refs(&lab);
    halve(&lab, lab.id_at(second, OUTSIDE));
    assert_failed("a young cut blob", &mem.repo.gc());
    assert_eq!(numbered(&lab), these(&both[..1]), "one dropped");

    let read = mem.reader.read_blob(second, &path(OUTSIDE), far());
    let unreadable = matches!(read, Err(MemoryError::Unreadable { .. }));
    assert!(unreadable, "{read:?}");
    mem.assert_ok("a read of a dropped commit", last);
    let third = put_back("third");
    let now = [("rejected/1", first), ("rejected/2", third)];
    assert_eq!(numbered(&lab), these(&now), "the number is used again");
}
