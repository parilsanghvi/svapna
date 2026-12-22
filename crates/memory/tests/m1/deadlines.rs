//! Reads given up at their deadline (T-M1-82, 173 to 175), with the lock or a held answer in their way.

use std::fmt::Debug;
use std::thread;
use std::time::{Duration, Instant};

use svapna_memory::{CommitId, LiveRef, MemoryError, RepoState, Scope, UnavailableReason};

use crate::h::*;
use crate::nodes::*;

const A: &str = "user/nodes/00000000.md";
const B: &str = "user/nodes/11111111.md";
const C: &str = "user/nodes/p8d2r7wc.md";

type Read = fn(&Memory, CommitId, Instant) -> Result<(), MemoryError>;

/// Every read I3 names that this PR has.
const READS: [(&str, Read); 8] = [
    ("read_tree", |m, c, d| m.reader.read_tree(c, d).map(drop)),
    ("read_node", |m, c, d| {
        let read = m.reader.read_node(c, Scope::User, id("p8d2r7wc"), d)?;
        assert_eq!(read, n_min());
        Ok(())
    }),
    ("read_bench", |m, c, d| {
        let read = m.reader.read_bench(c, project(PA), id("22222222"), d)?;
        assert_eq!(read.body, "NODE-TEXT-32 benched\n");
        Ok(())
    }),
    ("read_tombstones", |m, c, d| {
        let read = m.reader.read_tombstones(c, &Scope::User, d)?;
        assert_eq!(read, [ts_1()]);
        Ok(())
    }),
    ("read_blob", |m, c, d| {
        let read = m.reader.read_blob(c, &path(C), d)?;
        assert_eq!(read, N_MIN.as_bytes());
        Ok(())
    }),
    ("history", |m, c, d| {
        let read = m.reader.history(c, &path(C), 200, d)?;
        assert_eq!(read.entries.len(), 1);
        Ok(())
    }),
    ("new_id", |m, c, d| m.reader.new_id(c, d).map(drop)),
    ("read_live", |m, c, d| {
        assert_eq!(m.reader.read_live(d)?, LiveRef::At(c));
        Ok(())
    }),
];

fn blob(
    mem: &Memory,
    commit: CommitId,
    at: &str,
    deadline: Instant,
) -> Result<Vec<u8>, MemoryError> {
    mem.reader.read_blob(commit, &path(at), deadline)
}

fn assert_bytes<E: Debug>(lab: &Lab, at: &str, got: Result<Vec<u8>, E>) {
    let bytes = got.unwrap_or_else(|e| panic!("{at}: {e:?}"));
    assert!(bytes == lab.mem.files[at].as_bytes(), "other bytes of {at}");
}

#[test]
fn t173_reads_given_up_while_the_lock_is_held() {
    let lab = Lab::new("given-up");
    let live = lab.mem.commit;
    let mem = lab.memory(live);
    let gate = mem.lock.exclusive(far()).expect("free");
    thread::scope(|s| {
        let patient = s.spawn(|| blob(&mem, live, A, far()));
        let calls: Vec<_> = READS
            .iter()
            .map(|(what, read)| {
                let mem = &mem;
                s.spawn(move || {
                    let start = Instant::now();
                    let got = read(mem, live, start + Duration::from_millis(500));
                    (what, got, start.elapsed())
                })
            })
            .collect();
        for call in calls {
            let (what, got, took) = call.join().expect("a read");
            assert_not_now(what, &got);
            assert!(took >= Duration::from_millis(500), "{what} gave up early");
        }
        assert!(!patient.is_finished(), "the patient read waits");
        assert_eq!(mem.reader.starts(), 0, "nothing started under the lock");
        drop(gate);
        assert_bytes(&lab, A, patient.join().expect("a read"));
    });
    for (what, read) in READS {
        read(&mem, live, far()).expect(what);
    }
    assert_eq!(mem.reader.starts(), 2);
    assert_eq!(mem.state.get(), RepoState::Ok { live });
}

#[test]
fn t174_a_read_given_up_mid_answer() {
    let lab = Lab::new("mid-answer");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let tree = mem.reader.read_tree(live, far()).expect("tree");
    let a = tree.files[&path(A)].id;
    blob(&mem, live, C, far()).expect("both processes run");
    // The last round's answer never comes, so the ten-second limit ends it.
    for round in 0..5 {
        let hold = spy.hold(a);
        thread::scope(|s| {
            let given_up = s.spawn(|| blob(&mem, live, A, within(1500)));
            hold.wait();
            let behind = s.spawn(|| blob(&mem, live, B, within(300)));
            let patient = s.spawn(|| blob(&mem, live, C, far()));
            assert_not_now("A", &given_up.join().expect("a read"));
            assert_not_now("B", &behind.join().expect("a read"));
            assert!(!patient.is_finished(), "round {round}: C waits its turn");
            if round < 4 {
                hold.release();
            }
            assert_bytes(&lab, C, patient.join().expect("a read"));
        });
        assert_eq!(mem.reader.starts(), if round < 4 { 2 } else { 3 });
        hold.release();
        assert_bytes(&lab, A, blob(&mem, live, A, far()));
        assert_eq!(mem.state.get(), RepoState::Ok { live }, "round {round}");
    }
}

#[test]
fn t175_a_deadline_of_zero() {
    let lab = Lab::new("zero");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let right_or_not_now = |row: &str| {
        for (what, read) in READS {
            match read(&mem, live, Instant::now()) {
                Ok(()) | Err(MemoryError::NotNow { .. }) => {}
                Err(e) => panic!("{row}, {what}: {e:?}"),
            }
        }
    };
    let gate = mem.lock.exclusive(far()).expect("free");
    for (what, read) in READS {
        assert_not_now(what, &read(&mem, live, Instant::now()));
    }
    drop(gate);
    for (what, read) in READS {
        read(&mem, live, far()).expect(what);
    }
    right_or_not_now("idle");

    let hold = spy.hold(lab.id_at(live, A));
    thread::scope(|s| {
        let waiting = s.spawn(|| blob(&mem, live, A, far()));
        hold.wait();
        right_or_not_now("behind a held answer");
        assert!(!waiting.is_finished(), "the answer is still held");
        hold.release();
        assert_bytes(&lab, A, waiting.join().expect("a read"));
    });
    for (what, read) in READS {
        read(&mem, live, far()).expect(what);
    }
    assert_eq!(mem.state.get(), RepoState::Ok { live });

    let reason = UnavailableReason::GitMissing;
    mem.state.set(RepoState::Unavailable {
        reason: reason.clone(),
    });
    for (what, read) in READS {
        assert_unavailable_error(what, read(&mem, live, Instant::now()), &reason);
        assert_unavailable_error(what, read(&mem, live, far()), &reason);
    }
    assert_unavailable_error("trusted", mem.reader.trusted_commit(far()), &reason);
}

#[test]
fn t82_read_live_waits_for_the_exclusive_lock() {
    let lab = Lab::new("own-update");
    let old = lab.mem.commit;
    let change = put_file(A, node("00000000", "written"));
    let new = lab.import(&[NewCommit::new(From::At(old), "a write", vec![change])])[0];
    let mem = lab.memory(old);
    let gate = mem.lock.exclusive(far()).expect("free");
    lab.set_live(new);
    thread::scope(|s| {
        let read = s.spawn(|| mem.reader.read_live(far()));
        thread::sleep(Duration::from_millis(300));
        assert!(!read.is_finished(), "it waits for the write");
        mem.state.set(RepoState::Ok { live: new });
        drop(gate);
        let live = read.join().expect("a read").expect("read_live");
        assert_eq!(live, LiveRef::At(new));
    });
    assert_eq!(mem.state.get(), RepoState::Ok { live: new });
}
