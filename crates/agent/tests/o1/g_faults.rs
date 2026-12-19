//! One lock per project, and writes that fail (H8, W2, P5, Z4, Z13, Z24): T-O1-41, 44 and 53 to 56, 63 and 64. The faults come from the file system: a file held open can't be replaced or removed, and an access entry stops new files or deletes.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use svapna_agent::{
    ProjectConfigBook, ProjectConfigCause as C, ProjectConfigError as E, ProjectConfigView,
};
use svapna_protocol::{ProjectConfig, ProjectConfigGetResult, ProjectConfigState as S};
use svapna_store::ProjectId;

use crate::h::*;

const WAIT: Duration = Duration::from_secs(30);
/// Long enough for a call that isn't blocked to return, and well inside the 2 seconds a held file is retried for.
const SETTLE: Duration = Duration::from_millis(400);

#[track_caller]
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < WAIT, "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn knob(gate_retries: i64) -> ProjectConfig {
    ProjectConfig {
        gate_retries,
        ..small()
    }
}

/// What each of the four calls gave while another call was between its two writes.
type Waited = (
    ProjectConfigGetResult,
    ProjectConfigView,
    Result<(), E>,
    Result<String, E>,
);

/// Starts a `get`, a `view`, an `acknowledge` of `hash` and a `set` based on `old`, lets go of the state file and collects what they gave.
fn others(b: &B, held: std::fs::File, hash: &str, old: &str) -> Waited {
    std::thread::scope(|s| {
        let get = s.spawn(|| b.get());
        let view = s.spawn(|| b.view());
        let ack = s.spawn(|| b.book.acknowledge(&b.p, Some(hash)));
        let set = s.spawn(|| b.set(Some(old), &knob(7)));
        std::thread::sleep(SETTLE);
        drop(held);
        (
            get.join().expect("get"),
            view.join().expect("view"),
            ack.join().expect("acknowledge"),
            set.join().expect("set"),
        )
    })
}

/// T-O1-41 (H8, Z4, O1-A5): nobody sees the gap between the config's rename and the state update of a `set`.
#[test]
fn t41_set_hides_the_gap() {
    let b = B::acked("t41", SMALL);
    let h0 = b.hash().expect("hash");
    let held = hold(&b.st(), 1);
    let (set, waited) = std::thread::scope(|s| {
        let set = s.spawn(|| b.set(Some(&h0), &knob(4)));
        until("the config's rename", || b.hash().is_some_and(|h| h != h0));
        let new = b.hash().expect("hash");
        let waited = others(&b, held, &new, &h0);
        (set.join().expect("set"), waited)
    });
    let h1 = set.expect("A's set");
    let (get, view, ack, other) = waited;
    assert_eq!(get.status.state, S::Ok);
    assert_eq!(get.status.hash.as_ref(), Some(&h1));
    assert_eq!((view.state, view.hash), (S::Ok, Some(h1.clone())));
    assert_eq!(view.current, view.acknowledged);
    assert!(matches!(ack, Ok(())), "{ack:?}");
    assert!(matches!(other, Err(E::HashMismatch)), "{other:?}");
    assert_eq!(b.told(), [(C::Set, S::Ok)]);
    assert_eq!(b.st_json()["hash"], h1);
}

/// T-O1-41 (H8, Z4): a reader during an `acknowledge` waits and sees its result.
#[test]
fn t41_acknowledge_hides_the_gap() {
    let b = B::acked("t41-ack", SMALL);
    b.put(FULL);
    b.view();
    b.clear();
    let held = hold(&b.st(), 1);
    let (ack, view) = std::thread::scope(|s| {
        let ack = s.spawn(|| b.book.acknowledge(&b.p, Some(&sha(FULL.as_bytes()))));
        until("the state file's temporary file", || b.names().len() > 2);
        let view = s.spawn(|| b.view());
        std::thread::sleep(SETTLE);
        drop(held);
        (ack.join().expect("ack"), view.join().expect("view"))
    });
    assert!(matches!(ack, Ok(())), "{ack:?}");
    assert_eq!(view.state, S::Ok);
    assert_eq!(view.acknowledged, Some(full()));
    assert_eq!(view.current, Some(full()));
    assert_eq!(b.told(), [(C::Acknowledged, S::Ok)]);
}

/// T-O1-41 (H8): while one project's lock is held, its own calls wait and another project's return.
#[test]
fn t41_projects_do_not_wait_for_each_other() {
    let b = B::new("t41-two");
    let book = Arc::new(ProjectConfigBook::new(b.home.clone()));
    let p2 = ProjectId::parse(P2).expect("id");
    let (entered, inside) = mpsc::channel();
    let (open, gate) = mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    book.set_status_listener(Arc::new(move |s| {
        if s.project_id == P {
            entered.send(()).expect("entered");
            let _ = gate.lock().expect("gate").recv();
        }
    }));
    std::thread::scope(|s| {
        let first = s.spawn(|| book.set(&b.p, None, &small()));
        inside.recv_timeout(WAIT).expect("P's set is in the gate");
        let waiting = s.spawn(|| book.get(&b.p));
        let (sent, other) = mpsc::channel();
        let (book2, p2) = (Arc::clone(&book), p2.clone());
        s.spawn(move || {
            book2.get(&p2);
            let got = book2.set(&p2, None, &small());
            sent.send(got.is_ok()).expect("sent");
        });
        let other = other.recv_timeout(WAIT);
        std::thread::sleep(SETTLE);
        let blocked = !waiting.is_finished();
        drop(open);
        assert_eq!(other, Ok(true), "P2 doesn't wait for P");
        assert!(blocked, "P's own get waits");
        assert!(first.join().expect("set").is_ok());
        assert_eq!(waiting.join().expect("get").status.state, S::Ok);
    });
}

/// T-O1-44, 53 (W2, H8, R5): while the rename waits, the file keeps its old bytes; a `get` and another `set` wait, and the second `set` is stale.
#[test]
fn t53_two_sets() {
    let b = B::acked("t53", SMALL);
    let h0 = b.hash().expect("hash");
    let held = hold(&b.cfg(), 1);
    std::thread::scope(|s| {
        let first = s.spawn(|| b.set(Some(&h0), &knob(4)));
        until("the temporary file", || b.names().len() > 2);
        let second = s.spawn(|| b.set(Some(&h0), &knob(5)));
        let get = s.spawn(|| b.get());
        std::thread::sleep(SETTLE);
        assert_eq!(b.text(), SMALL, "the old bytes until the rename");
        drop(held);
        let h1 = first.join().expect("A").expect("A's set");
        let second = second.join().expect("B");
        assert!(matches!(second, Err(E::HashMismatch)), "{second:?}");
        assert_eq!(get.join().expect("get").status.hash, Some(h1));
    });
    assert_eq!(b.get().config, Some(knob(4)));
    assert_eq!(b.told(), [(C::Set, S::Ok)]);
    b.no_temp();
}

/// T-O1-53 (W2, H8): in each of 50 rounds of two sets at once, one wins and the file is the winner's.
#[test]
fn t53_fifty_rounds() {
    let b = B::acked("t53-rounds", SMALL);
    for round in 0..50 {
        let base = b.hash().expect("hash");
        let (x, y) = (knob(round % 5), knob(5 + round % 5));
        let start = std::sync::Barrier::new(2);
        let (rx, ry) = std::thread::scope(|s| {
            let go = |config| {
                let (start, b, base) = (&start, &b, &base);
                s.spawn(move || {
                    start.wait();
                    b.set(Some(base), config)
                })
            };
            let (x, y) = (go(&x), go(&y));
            (x.join().expect("x"), y.join().expect("y"))
        });
        let winner = match (&rx, &ry) {
            (Ok(_), Err(E::HashMismatch)) => &x,
            (Err(E::HashMismatch), Ok(_)) => &y,
            _ => panic!("round {round}: {rx:?} {ry:?}"),
        };
        assert_eq!(b.get().config.as_ref(), Some(winner));
    }
}

/// T-O1-54, 64 (W2, P3, Z13): a state file that can't be written doesn't fail a `set` or an `acknowledge`, and after a restart the file is held.
#[test]
fn t54_state_not_written() {
    for acknowledge in [false, true] {
        let mut b = B::acked("t54", SMALL);
        let held = hold(&b.st(), 1);
        if acknowledge {
            b.put(FULL);
            b.ack();
            assert_eq!(
                b.told(),
                [(C::Read, S::ChangedOutside), (C::Acknowledged, S::Ok)]
            );
        } else {
            b.set_ok(&full());
            assert_eq!(b.told(), [(C::Set, S::Ok)]);
        }
        drop(held);
        let view = b.view();
        assert_eq!(view.state, S::Ok);
        assert_eq!(view.acknowledged, Some(full()));
        assert_eq!(b.st_json()["text"], SMALL);
        b.no_temp();
        b.restart();
        let status = b.get().status;
        assert_eq!(status.state, S::ChangedOutside);
        assert!(status.changes.is_some_and(|c| !c.is_empty()));
        assert_eq!(b.view().acknowledged, Some(small()));
        b.ack();
        b.restart();
        assert_eq!(b.view().state, S::Ok);
    }
}

/// T-O1-63 (Z13, H7): a state file that can't be removed doesn't fail the acknowledge of a deletion, and after a restart the deletion is held.
#[test]
fn t63_state_not_removed() {
    let mut b = B::acked("t63-held", SMALL);
    b.remove();
    let held = hold(&b.st(), 1);
    b.book.acknowledge(&b.p, None).expect("acknowledge");
    let view = b.view();
    assert_eq!((view.state, view.acknowledged), (S::Ok, None));
    drop(held);
    b.restart();
    let view = b.view();
    assert_eq!((view.state, view.exists), (S::ChangedOutside, false));
    assert_eq!(view.acknowledged, Some(small()));
}

const CHILD_HOME: &str = "SVAPNA_O1_CHILD_HOME";

/// The child process of `t55_crash_between_the_writes`; on its own it does nothing.
#[test]
fn t55_child() {
    let Some(home) = std::env::var_os(CHILD_HOME) else {
        return;
    };
    let book = ProjectConfigBook::new(home.into());
    let p = ProjectId::parse(P).expect("id");
    let base = book.view(&p).hash;
    let _ = book.set(&p, base.as_deref(), &full());
    std::thread::sleep(WAIT);
}

/// T-O1-55 (W2, R5, Z8): a process killed after the config's rename and before the state's leaves a whole file that the next start holds.
#[test]
fn t55_crash_between_the_writes() {
    let mut b = B::acked("t55", SMALL);
    let h0 = b.hash();
    let held = hold(&b.st(), 1);
    let mut child = std::process::Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", "g_faults::t55_child"])
        .env(CHILD_HOME, &b.home)
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("child");
    let start = Instant::now();
    while b.hash() == h0 && start.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(1));
    }
    child.kill().expect("kill");
    child.wait().expect("wait");
    drop(held);
    assert_ne!(b.hash(), h0, "the child wrote the config");
    assert_eq!(b.st_json()["text"], SMALL);
    b.restart();
    let got = b.get();
    assert_eq!(got.status.state, S::ChangedOutside);
    assert_eq!(got.config, Some(full()));
    assert!(got.status.changes.is_some_and(|c| !c.is_empty()));
    assert_eq!(b.view().acknowledged, Some(small()));
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    b.ack();
    b.set_ok(&small());
}

/// Checks that a failed `set` left the files, the record and the listeners alone.
#[track_caller]
fn nothing_changed(b: &B, before: &(Kept, Kept), got: &Result<String, E>) {
    assert!(matches!(got, Err(E::Store(_))), "{got:?}");
    assert_eq!(&b.files(), before);
    assert_eq!(b.told(), []);
    let view = b.view();
    assert_eq!((view.state, view.hash), (S::Ok, b.hash()));
    assert_eq!(view.acknowledged, Some(small()));
}

/// T-O1-56 (P5, Z24, R5): a temporary file that can't be written, or renamed, changes nothing and leaves nothing.
#[test]
fn t56_failed_writes() {
    let b = B::acked("t56", SMALL);
    let before = b.files();
    let folder = b.home.join("projects");
    let deny = Deny::new(&folder, &["(WD)"]);
    let got = b.set(b.hash().as_deref(), &full());
    drop(deny);
    nothing_changed(&b, &before, &got);
    b.no_temp();
    let held = hold(&b.cfg(), 1);
    let got = b.set(b.hash().as_deref(), &full());
    drop(held);
    nothing_changed(&b, &before, &got);
    b.no_temp();
    b.set_ok(&full());
}

/// T-O1-56 (Z24): a temporary file that can't be removed either is ignored by every reader.
#[test]
fn t56_leftover_is_ignored() {
    let mut b = B::acked("t56-left", SMALL);
    let before = b.files();
    let store = svapna_store::Store::open(&b.home);
    let projects = || store.list_projects().expect("projects");
    let listed = projects();
    let folder = b.home.join("projects");
    let deny = Deny::new(&folder, &["(OI)(IO)(DE)", "(DC)"]);
    let got = b.set(b.hash().as_deref(), &full());
    drop(deny);
    nothing_changed(&b, &before, &got);
    assert_eq!(b.names().len(), 3, "{:?}", b.names());
    assert_eq!(projects(), listed);
    b.restart();
    assert_eq!(b.view().state, S::Ok);
    b.set_ok(&full());
    assert_eq!(b.get().status.state, S::Ok);
    assert_eq!(projects(), listed);
}
