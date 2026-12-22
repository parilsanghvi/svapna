//! Starting memory fresh (T-M1-161 to 163, 169, 171, 172, 177, M1-A15, and MR25).

use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::json;
use svapna_memory::{
    Action, CommitId, LiveRef, MemoryError, NotNow, Scope, Seams, StateName, Step,
    UnavailableReason,
};
use svapna_store::git::GuardCheck;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

const STATE: &str = "memory.state.json";

fn reason(mem: &Repo) -> UnavailableReason {
    mem.repo.status().reason.expect("a reason")
}

/// Makes the trusted commit one that fails the start check.
fn fail_the_check(lab: &Lab) {
    let bad = with(lab, vec![put_file("user/notes.txt", "NODE-TEXT-60")]);
    lab.set_live(bad);
    lab.record(Some(bad), None);
}

fn assert_new(lab: &Lab, mem: &Repo, what: &str) {
    let live = lab.live();
    mem.assert_ok(what, live);
    assert_eq!(live, first_commit(t0()), "{what}");
    lab.assert_recorded(what, Some(live), None);
    let status = mem.repo.status();
    assert!(!status.can_start_fresh, "{what}");
    assert_eq!(status.reason, None, "{what}");
    let tree = mem.reader.read_tree(live, far()).expect("the new tree");
    assert!(
        tree.files.is_empty() && tree.unexpected.is_empty(),
        "{what}"
    );
    lab.assert_tmp_empty(what);
}

fn kill_the_reader(mem: &Repo) {
    let last = mem.at();
    for _ in 0..6 {
        for pid in mem.reader.process_ids() {
            end_process(pid);
        }
        let _ = mem.reader.read_blob(last, &path(ZERO), far());
        if mem.repo.status().state == StateName::Unavailable {
            return;
        }
    }
}

#[test]
fn t161_when_it_is_offered() {
    type Make = fn(&Lab) -> Repo;
    let rows: [(&str, Make); 7] = [
        ("GuardFailed", |lab| {
            put(&lab.planted(), "x");
            lab.begin()
        }),
        ("RepoMissing", |lab| {
            std::fs::remove_dir_all(lab.repo()).expect("delete");
            lab.begin()
        }),
        ("NewerFormat", |lab| {
            put(&lab.state_file(), "{\"v\":2}");
            lab.begin()
        }),
        ("CorruptObject", |lab| {
            let root = lab.id_at(lab.mem.commit, "");
            std::fs::remove_file(lab.loose(root)).expect("delete");
            lab.begin()
        }),
        ("ReaderFailed", |lab| {
            let mem = lab.begin();
            kill_the_reader(&mem);
            mem
        }),
        ("StartCheckFailed", |lab| {
            fail_the_check(lab);
            lab.begin()
        }),
        ("IoFailed", |lab| {
            put(&lab.planted(), "x");
            let mem = lab.begin();
            let held = held_open(&lab.state_file());
            mem.repo.start_fresh().expect_err("a refused rename");
            drop(held);
            mem
        }),
    ];
    thread::scope(|s| {
        for (what, make) in rows {
            s.spawn(move || {
                let lab = Lab::trusted("offered");
                let mem = make(&lab);
                let status = mem.repo.status();
                assert_eq!(status.state, StateName::Unavailable, "{what}");
                let name = format!("{:?}", status.reason.expect("a reason"));
                assert!(name.starts_with(what), "{what}: {name}");
                assert!(status.can_start_fresh, "{what}");
                mem.heard.take();
                mem.repo
                    .start_fresh()
                    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
                assert_new(&lab, &mem, what);
                let heard = mem.heard.take();
                assert_eq!(heard.last(), Some(&mem.repo.status()), "{what}");
                mem.wrote(&one("NODE-TEXT-61"), Action::Create);
            });
        }
        s.spawn(|| {
            let lab = Lab::valid("offered-held");
            let mem = lab.begin();
            mem.assert_held("held", LiveRef::At(lab.mem.commit), None);
            assert!(mem.repo.status().can_start_fresh);
            mem.repo.start_fresh().expect("fresh");
            assert_new(&lab, &mem, "held with no last");
        });
    });
}

#[test]
fn t161_when_it_is_not() {
    let refused = |lab: &Lab, spy: &Spy, mem: &Repo, state: StateName, what: &str| {
        let status = mem.repo.status();
        assert_eq!(status.state, state, "{what}");
        assert!(!status.can_start_fresh, "{what}");
        let before = Before::of(lab);
        let ids = mem.reader.process_ids();
        spy.forget();
        mem.heard.take();
        let got = mem.repo.start_fresh();
        assert_refused_now(what, &got, NotNow::State(state));
        before.assert_same(lab, what);
        assert_eq!(set_asides(lab).len(), 0, "{what}");
        assert_eq!(spy.started().len(), 0, "{what}");
        assert_eq!(mem.reader.process_ids(), ids, "{what}: the session goes on");
        assert_eq!(mem.repo.status(), status, "{what}");
        assert_eq!(mem.heard.take(), [], "{what}");
    };
    let lab = Lab::trusted("not-offered");
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    refused(&lab, &spy, &mem, StateName::Ok, "ok");
    lab.set_live(good(&lab));
    mem.look();
    refused(&lab, &spy, &mem, StateName::Held, "held with a last");
    drop(mem);
    lab.set_live(lab.mem.commit);
    let mem = lab.opening().no_git().begin();
    assert_eq!(reason(&mem), UnavailableReason::GitMissing);
    refused(&lab, &spy, &mem, StateName::Unavailable, "no git");
    spy.rule("version", json!("git version 2.40.0.windows.1"));
    let mem = lab.opening().git(spy.located()).begin();
    assert_eq!(reason(&mem), UnavailableReason::GitTooOld);
    refused(&lab, &spy, &mem, StateName::Unavailable, "an old git");
}

#[test]
fn t161_the_state_under_the_lock_counts() {
    let lab = Lab::trusted("offered-race");
    let last = lab.mem.commit;
    let mem = lab.begin();
    break_it(&lab, &mem);
    std::fs::remove_file(lab.planted()).expect("delete");
    let gate = Gate::default();
    let stop = gate.clone();
    mem.hook.during(move |_, _| stop.pass());
    thread::scope(|s| {
        let again = s.spawn(|| mem.repo.recheck(None));
        gate.wait();
        let fresh = s.spawn(|| mem.repo.start_fresh());
        thread::sleep(SOON);
        assert!(!fresh.is_finished(), "it waits for the lock");
        gate.open();
        assert_eq!(again.join().expect("join").state, StateName::Ok);
        let got = fresh.join().expect("join");
        assert_refused_now("ok by then", &got, NotNow::State(StateName::Ok));
    });
    mem.assert_ok("ok by then", last);
    assert_eq!(set_asides(&lab).len(), 0);

    assert!(!mem.repo.status().can_start_fresh, "what the user last saw");
    break_it(&lab, &mem);
    mem.repo.start_fresh().expect("judged by the state now");
    assert_new(&lab, &mem, "judged now");
}

/// A folder's snapshot, or none when it isn't there.
fn there(dir: &std::path::Path) -> Option<Snap> {
    dir.exists().then(|| snap(dir))
}

/// A fresh start whose moved items must equal what was there.
fn set_aside(lab: &Lab, mem: &Repo, what: &str, folder: &std::path::Path) {
    let (repo, tmp) = (there(&lab.repo()), there(&lab.tmp()));
    let state = std::fs::read(lab.state_file()).ok();
    let here = [lab.repo(), lab.state_file(), lab.tmp()].map(|p| p.symlink_metadata().is_ok());
    mem.heard.take();
    mem.repo
        .start_fresh()
        .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    let names = ["memory.git", STATE, "memory-tmp"].map(|n| folder.join(n));
    let moved = names.each_ref().map(|p| p.symlink_metadata().is_ok());
    assert_eq!(moved, here, "{what}: only what was there");
    assert!(there(&names[0]) == repo, "{what}: the repo");
    assert_eq!(std::fs::read(&names[1]).ok(), state, "{what}");
    assert!(there(&names[2]) == tmp, "{what}: memory-tmp");
    let status = mem.repo.status();
    let heard = mem.heard.take();
    assert_eq!(heard.iter().filter(|s| **s == status).count(), 1, "{what}");
}

#[test]
fn t162_a_failed_start_check_and_a_link() {
    let lab = Lab::trusted("aside");
    put(&lab.victim().join("keep.txt"), "keep");
    let victim = snap(&lab.victim());
    fail_the_check(&lab);
    let mem = lab.begin();
    assert!(matches!(
        reason(&mem),
        UnavailableReason::StartCheckFailed { .. }
    ));
    junction(&lab.tmp().join("link"), &lab.victim());
    set_aside(&lab, &mem, "a failed check", &broken(&lab, 1));
    assert_new(&lab, &mem, "a failed check");
    assert_eq!(snap(&lab.victim()), victim);
    mem.wrote(&one("NODE-TEXT-62"), Action::Create);

    // A second one within the same second.
    let first = snap(&broken(&lab, 1));
    break_it(&lab, &mem);
    set_aside(&lab, &mem, "the same second", &broken(&lab, 2));
    assert_new(&lab, &mem, "the same second");
    assert!(snap(&broken(&lab, 1)) == first, "left alone");
    assert_eq!(set_asides(&lab), [broken(&lab, 1), broken(&lab, 2)]);
}

#[test]
fn t162_the_order_and_what_runs() {
    let lab = Lab::valid("aside-order");
    let spy = lab.spy();
    let gate = Gate::default();
    let steps = Steps::default();
    let (note, stop) = (steps.seams().after_step.expect("a seam"), gate.clone());
    let seams = Seams {
        after_step: Some(Arc::new(move |step| {
            note(step);
            if step == Step::TempSetAside {
                stop.pass();
            }
        })),
        write_timeout: None,
    };
    let mem = lab.begin_on(&spy, seams);
    mem.assert_held("held", LiveRef::At(lab.mem.commit), None);
    let live = lab.mem.commit;
    mem.reader.read_tree(live, far()).expect("a session");
    assert_ne!(mem.reader.process_ids().len(), 0);
    spy.forget();
    steps.take();
    thread::scope(|s| {
        let fresh = s.spawn(|| log_lines(|| mem.repo.start_fresh()));
        gate.wait();
        assert_eq!(spy.started().len(), 0, "no git before all is moved");
        assert_eq!(mem.reader.process_ids(), Vec::<u32>::new());
        let left = [lab.repo(), lab.state_file(), lab.tmp()];
        assert!(left.iter().all(|p| !p.exists()));
        assert_not_now("a read meanwhile", &mem.reader.read_tree(live, within(100)));
        let late = s.spawn(|| mem.reader.read_tree(live, far()));
        gate.open();
        let (done, lines) = fresh.join().expect("join");
        done.expect("fresh");
        let late = late.join().expect("join");
        assert!(
            matches!(late, Err(MemoryError::Unreadable { .. })),
            "{late:?}"
        );
        let told: Vec<_> = lines.iter().filter(|l| l.contains("set aside")).collect();
        assert_eq!(told.len(), 1, "{lines:?}");
        let name = broken(&lab, 1);
        let name = name.file_name().expect("a name").to_string_lossy();
        for part in ["held", &name, "memory.git", "memory-tmp"] {
            assert!(told[0].contains(part), "{part}: {told:?}");
        }
        assert!(!lines.concat().contains("NODE-TEXT"));
    });
    assert_new(&lab, &mem, "the order");
    let want = [
        Step::FolderMade,
        Step::RepoSetAside,
        Step::StateFileSetAside,
        Step::TempSetAside,
        Step::RepoMade,
        Step::FirstCommitMade,
        Step::FirstRefSet,
        Step::RepoInPlace,
        Step::FirstRecorded,
    ];
    assert_eq!(steps.take(), want);
}

#[test]
fn t162_what_is_there_to_move() {
    let lab = Lab::trusted("aside-linked");
    let away = lab.victim().join("repo.git");
    std::fs::create_dir_all(lab.victim()).expect("a folder");
    std::fs::rename(lab.repo(), &away).expect("move");
    junction(&lab.repo(), &away);
    let victim = snap(&lab.victim());
    let mem = lab.begin();
    assert!(matches!(
        reason(&mem),
        UnavailableReason::GuardFailed { .. }
    ));
    mem.repo.start_fresh().expect("fresh");
    assert_new(&lab, &mem, "a linked repo");
    let link = broken(&lab, 1).join("memory.git");
    let target = std::fs::read_link(&link).expect("still a link");
    assert!(target.ends_with("repo.git"), "{}", target.display());
    assert_eq!(snap(&lab.victim()).len(), victim.len());
    assert!(snap(&lab.victim()) == victim, "a file changed");
    std::fs::remove_dir(&link).expect("the link");

    let lab = Lab::trusted("aside-no-repo");
    std::fs::remove_dir_all(lab.repo()).expect("delete");
    let mem = lab.begin();
    assert_eq!(reason(&mem), UnavailableReason::RepoMissing);
    set_aside(&lab, &mem, "no repo", &broken(&lab, 1));
    assert_new(&lab, &mem, "no repo");

    let lab = Lab::trusted("aside-no-tmp");
    let mem = lab.begin();
    break_it(&lab, &mem);
    std::fs::remove_dir_all(lab.tmp()).expect("delete");
    set_aside(&lab, &mem, "no memory-tmp", &broken(&lab, 1));
    assert_new(&lab, &mem, "no memory-tmp");

    let lab = Lab::trusted("aside-names");
    let taken = [broken(&lab, 1), broken(&lab, 2)];
    for folder in &taken {
        put(&folder.join("theirs.txt"), "theirs");
    }
    let before = taken.each_ref().map(|f| snap(f));
    put(&lab.planted(), "x");
    let mem = lab.begin();
    set_aside(&lab, &mem, "names taken", &broken(&lab, 3));
    assert_new(&lab, &mem, "names taken");
    assert_eq!(taken.each_ref().map(|f| snap(f)), before);
}

#[test]
fn t162_t177_when_no_new_repo_can_be_made() {
    let lab = Lab::trusted("aside-no-init");
    fail_the_check(&lab);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let checked = reason(&mem);
    spy.on("fail", "init", &json!(128));
    set_aside(&lab, &mem, "no init", &broken(&lab, 1));
    let status = mem.repo.status();
    assert_eq!(status.state, StateName::Unavailable);
    assert_ne!(status.reason, Some(checked), "what the start found");
    assert!(status.can_start_fresh);
    assert_eq!(status.last, None, "the old commit is forgotten");
    spy.rule("fail", json!(null));
    let _ = mem.repo.recheck(None);
    assert_new(&lab, &mem, "a recheck later");
}

#[test]
fn t177_t172_what_was_known_is_forgotten() {
    let lab = Lab::trusted("forgets");
    let old = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    mem.reader.read_tree(old, far()).expect("cached");
    mem.reader
        .read_node(old, Scope::User, id("00000000"), far())
        .expect("cached");
    break_it(&lab, &mem);
    mem.repo.start_fresh().expect("fresh");
    assert_new(&lab, &mem, "fresh");
    mem.heard.take();
    let status = mem.repo.status();
    let reads = |what: &str| {
        let reader = &mem.reader;
        let gone = [
            words(&reader.read_tree(old, far()).map(drop)),
            words(
                &reader
                    .read_node(old, Scope::User, id("00000000"), far())
                    .map(drop),
            ),
            words(
                &reader
                    .read_bench(old, project(PA), id("22222222"), far())
                    .map(drop),
            ),
            words(&reader.read_tombstones(old, &Scope::User, far()).map(drop)),
            words(&reader.read_blob(old, &path(ZERO), far()).map(drop)),
            words(&reader.history(old, &path(ZERO), 10, far()).map(drop)),
        ];
        for got in gone {
            assert!(got.starts_with("Err(Unreadable"), "{what}: {got}");
        }
    };
    for _ in 0..5 {
        reads("after a fresh start");
    }
    assert_eq!(mem.repo.status(), status);
    assert_eq!(mem.heard.take(), []);
    let new = mem.at();
    let outside = good_on(&lab, new_import_base(&lab, new), "outside");
    lab.set_live(outside);
    mem.sees("held", outside, new);
    mem.heard.take();
    reads("held");
    mem.assert_held("held", LiveRef::At(outside), Some(new));
    assert_eq!(mem.heard.take(), []);
    mem.put_back().expect("a revert");
    let next = mem.wrote(&one("NODE-TEXT-63"), Action::Create);
    let read = mem.reader.read_blob(next, &path(ADDED), far());
    read.expect("a read of the new one");
}

/// A commit with MR-3's project node, so that an outside commit can change it.
fn new_import_base(lab: &Lab, parent: CommitId) -> CommitId {
    let changes = vec![put_file(&pa_node(), N_FULL)];
    lab.import(&[NewCommit::new(From::At(parent), "outside", changes)])[0]
}

#[test]
fn t177_an_unfinished_write_is_forgotten() {
    let lab = Lab::trusted("forgets-pending");
    let spy = lab.spy();
    let frozen = Frozen::new(&lab);
    let mem = lab
        .opening()
        .git(spy.located())
        .seams(frozen.after(Step::PendingRecorded))
        .begin();
    spy.on("fail", "update-ref", &json!(128));
    mem.write(&one("NODE-TEXT-64"), Action::Create)
        .expect_err("a failed write");
    assert_refused_now("pending", &mem.repo.gc(), NotNow::Pending);
    frozen.release();
    spy.rule("fail", json!(null));
    put(&lab.planted(), "x");
    let got = mem.write(&one("NODE-TEXT-65"), Action::Create);
    let reason = guard(GuardCheck::Contents);
    assert_unavailable_error("a planted file", got, &reason);
    mem.repo.start_fresh().expect("fresh");
    assert_new(&lab, &mem, "fresh");
    mem.repo.gc().expect("nothing is unfinished");
}

/// A home where a fresh start is offered: a planted file, or no usable record.
fn offered(label: &str, held: bool) -> (Lab, Repo) {
    if held {
        let lab = Lab::valid(label);
        put(&lab.state_file(), "not json");
        let mem = lab.begin();
        mem.assert_held(label, LiveRef::At(lab.mem.commit), None);
        (lab, mem)
    } else {
        let lab = Lab::trusted(label);
        put(&lab.planted(), "x");
        let mem = lab.begin();
        mem.assert_unavailable(label, &guard(GuardCheck::Contents));
        (lab, mem)
    }
}

#[test]
fn t163_a_rename_refused_after_something_moved() {
    thread::scope(|s| {
        for held in [false, true] {
            for in_tmp in [false, true] {
                s.spawn(move || refused_later(held, in_tmp, false));
            }
        }
        s.spawn(|| refused_later(false, false, true));
    });
}

fn refused_later(held: bool, in_tmp: bool, check_again: bool) {
    let what = format!("held {held}, in memory-tmp {in_tmp}");
    let (lab, mem) = offered("refused-later", held);
    let inner = lab.tmp().join("left.txt");
    put(&inner, "left");
    let (repo, state) = (
        snap(&lab.repo()),
        std::fs::read(lab.state_file()).expect("state"),
    );
    let (at, named) = if in_tmp {
        (inner.clone(), lab.tmp())
    } else {
        (lab.state_file(), lab.state_file())
    };
    let holder = held_open(&at);
    let (got, lines) = log_lines(|| mem.repo.start_fresh());
    assert_io(&what, &got, &named);
    let told = |l: &&String| l.contains("set aside") && l.contains("memory.broken-");
    assert_eq!(lines.iter().filter(told).count(), 1, "{what}: {lines:?}");
    let first = broken(&lab, 1);
    assert!(snap(&first.join("memory.git")) == repo, "{what}");
    let moved_state = first.join(STATE);
    let at_state = if in_tmp {
        &moved_state
    } else {
        &lab.state_file()
    };
    assert_eq!(std::fs::read(at_state).expect("state"), state, "{what}");
    assert_eq!(moved_state.exists(), in_tmp, "{what}");
    assert_eq!(std::fs::read(&inner).expect("left"), b"left", "{what}");
    assert!(!lab.repo().exists(), "{what}: no start ran");
    mem.assert_unavailable(&what, &UnavailableReason::IoFailed);
    assert!(mem.repo.status().can_start_fresh, "{what}");
    drop(holder);
    let kept = snap(&first);
    if check_again {
        let _ = mem.repo.recheck(None);
        mem.assert_unavailable(&what, &UnavailableReason::RepoMissing);
        assert!(mem.repo.status().can_start_fresh, "{what}");
        assert!(snap(&first) == kept, "{what}");
        return;
    }
    mem.clock.at(Duration::from_secs(1));
    mem.repo
        .start_fresh()
        .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    mem.assert_ok(&what, lab.live());
    assert!(lab.tree(lab.live()).is_empty(), "{what}");
    assert!(snap(&first) == kept, "{what}: the first folder");
    let second = lab.home.join("memory.broken-20261218T100001Z");
    assert_eq!(second.join(STATE).exists(), !in_tmp, "{what}");
    assert!(second.join("memory-tmp").exists(), "{what}");
    assert_eq!(set_asides(&lab), [first, second], "{what}");
}

fn icacls(lab: &Lab, args: &[&str]) {
    let done = Command::new("icacls").arg(&lab.home).args(args).output();
    assert!(done.expect("icacls").status.success());
}

#[test]
fn t169_refused_before_anything_moved() {
    thread::scope(|s| {
        for held in [false, true] {
            for no_folder in [false, true] {
                s.spawn(move || refused_first(held, no_folder));
            }
        }
    });
}

fn refused_first(held: bool, no_folder: bool) {
    let what = format!("held {held}, no folder {no_folder}");
    let (lab, mem) = offered("refused-first", held);
    put(&lab.tmp().join("left.txt"), "left");
    let before = Before::of(&lab);
    let status = mem.repo.status();
    let holder = (!no_folder).then(|| held_open(&lab.repo().join("HEAD")));
    if no_folder {
        icacls(&lab, &["/deny", "*S-1-1-0:(AD)"]);
    }
    mem.heard.take();
    let (got, lines) = log_lines(|| mem.repo.start_fresh());
    if no_folder {
        icacls(&lab, &["/remove:d", "*S-1-1-0"]);
    }
    let named = if no_folder {
        broken(&lab, 1)
    } else {
        lab.repo()
    };
    assert_io(&what, &got, &named);
    drop(holder);
    before.assert_same(&lab, &what);
    assert_eq!(set_asides(&lab).len(), 0, "{what}");
    assert_eq!(mem.repo.status(), status, "{what}");
    assert!(status.can_start_fresh, "{what}");
    assert_eq!(mem.heard.take(), [], "{what}");
    if held {
        let tree = mem.reader.read_tree(lab.mem.commit, far());
        assert_eq!(
            tree.expect("a new session").files.len(),
            lab.mem.files.len()
        );
    }
    let told = |l: &&String| l.contains("aside") && l.contains("memory.broken-");
    let told: Vec<_> = lines.iter().filter(told).collect();
    assert_eq!(told.len(), 1, "{what}: {lines:?}");
    if no_folder {
        assert!(told[0].contains("error="), "{what}: why: {lines:?}");
    }
    mem.repo
        .start_fresh()
        .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_new(&lab, &mem, &what);
}

#[test]
fn t171_what_was_set_aside_stays() {
    let lab = Lab::trusted("stays");
    fail_the_check(&lab);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    put(&lab.tmp().join("left.txt"), "left");
    mem.repo.start_fresh().expect("fresh");
    let first = broken(&lab, 1);
    let kept = snap(&first);
    let same = |what: &str| assert!(snap(&first) == kept, "{what}");
    drop(mem);
    let mem = lab.begin_on(&spy, Seams::default());
    same("a restart");
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    same("a recheck");
    for n in 0..3 {
        mem.wrote(&one(&format!("NODE-TEXT-{n}")), Action::Edit);
    }
    same("three writes");
    let last = mem.at();
    let outside = lab.outside_with("outside");
    lab.set_live(outside);
    mem.sees("held", outside, last);
    mem.put_back().expect("a revert");
    same("a revert");
    mem.repo.gc().expect("gc");
    same("gc");
    drop(mem);
    let step = Some(Step::PendingRecorded);
    Cut::start(&lab, &real_git(), step, &one("NODE-TEXT-66")).end_there();
    let mem = lab.opening().git(spy.located()).begin();
    mem.clock.at(Duration::from_hours(24));
    let done = mem.at();
    assert_eq!(lab.header(done)[1], format!("parent {last}"), "done again");
    same("a cut write");
    break_it(&lab, &mem);
    mem.repo.start_fresh().expect("fresh");
    same("a second fresh start");
    let second = lab.home.join("memory.broken-20261219T100000Z");
    assert_eq!(set_asides(&lab), [first.clone(), second]);
    for call in spy.started() {
        let named = call.args.iter().any(|a| a.contains("memory.broken-"));
        assert!(!named, "{call:?}");
    }
}

#[test]
fn a_read_that_ends_while_memory_is_started_fresh() {
    let lab = Lab::valid("read-ends");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    mem.assert_held("held", LiveRef::At(live), None);
    let hold = spy.hold(lab.id_at(live, ZERO));
    thread::scope(|s| {
        let read = s.spawn(|| mem.reader.read_blob(live, &path(ZERO), far()));
        hold.wait();
        let fresh = s.spawn(|| mem.repo.start_fresh());
        thread::sleep(SOON);
        assert!(!fresh.is_finished(), "it waits for the read");
        assert!(lab.repo().exists());
        hold.release();
        let read = read.join().expect("join").expect("its own bytes");
        assert_eq!(read, lab.mem.files[ZERO].as_bytes());
        fresh.join().expect("join").expect("fresh");
    });
    assert_new(&lab, &mem, "a read that ended");

    // The same, with a read its caller has given up.
    let lab = Lab::valid("read-given-up");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let hold = spy.hold(lab.id_at(live, ZERO));
    let read = mem.reader.read_blob(live, &path(ZERO), within(300));
    assert_not_now("given up", &read);
    thread::scope(|s| {
        let fresh = s.spawn(|| log_lines(|| mem.repo.start_fresh()));
        thread::sleep(SOON);
        hold.release();
        let (done, lines) = fresh.join().expect("join");
        done.expect("fresh");
        assert!(!lines.concat().contains("died"), "{lines:?}");
    });
    assert_new(&lab, &mem, "a read given up");
    let late = mem.reader.read_blob(live, &path(ZERO), far());
    assert!(
        matches!(late, Err(MemoryError::Unreadable { .. })),
        "{late:?}"
    );
    mem.wrote(&one("NODE-TEXT-67"), Action::Create);
}

#[test]
fn mr25_a_state_file_from_a_newer_svapna() {
    let lab = Lab::trusted("newer-state");
    let state = "{\"v\":2,\"last\":\"something else\",\"more\":[1]}\n";
    put(&lab.state_file(), state);
    let outside = good(&lab);
    lab.set_live(outside);
    let reason = UnavailableReason::NewerFormat {
        path: STATE.to_owned(),
    };
    let before = Before::of(&lab);
    let mem = lab.begin();
    mem.assert_unavailable("newer", &reason);
    assert!(mem.repo.status().can_start_fresh);
    assert_eq!(mem.hook.take(), []);
    let shown = (LiveRef::At(outside), Some(lab.mem.commit));
    assert_unavailable_error("acknowledge", mem.accept_as(shown), &reason);
    assert_unavailable_error("revert", mem.repo.revert(shown.0, shown.1), &reason);
    assert_unavailable_error("check", mem.check_as(shown), &reason);
    let base = lab.mem.commit;
    let wrote = mem.write_on(base, &one("NODE-TEXT-68"), Action::Create);
    assert_unavailable_error("write", wrote, &reason);
    let _ = mem.repo.recheck(None);
    mem.assert_unavailable("again", &reason);
    before.assert_same(&lab, "newer");
    mem.repo.start_fresh().expect("fresh");
    assert_new(&lab, &mem, "fresh");
    let kept = std::fs::read_to_string(broken(&lab, 1).join(STATE));
    assert_eq!(kept.expect("kept"), state);
}
