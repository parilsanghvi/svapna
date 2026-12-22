//! Reading `live` from the ref files (T-M1-77 to 81, 83).

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt as _;
use std::thread;
use std::time::{Duration, Instant};

use svapna_memory::{CommitId, LiveRef, MemoryError, RepoState, UnavailableReason};
use svapna_store::git::GuardCheck;

use crate::h::*;
use crate::nodes::*;

fn live(mem: &Memory) -> LiveRef {
    mem.reader.read_live(far()).expect("read_live")
}

fn child_of(lab: &Lab, parent: CommitId, text: &str) -> CommitId {
    let change = put_file("user/nodes/00000000.md", node("00000000", text));
    lab.import(&[NewCommit::new(From::At(parent), "outside", vec![change])])[0]
}

#[test]
fn t77_loose_packed_and_absent() {
    let lab = Lab::new("live-files");
    let old = lab.mem.commit;
    let new = child_of(&lab, old, "new");
    lab.hg(&["pack-refs", "--all"]);
    assert!(!lab.live_file().exists(), "packed only");
    lab.set_live(new);
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: new }, spy.located());
    // A commit not seen before is read whole, then only looked for.
    for requests in [2, 1, 1] {
        let before = spy.asks().len();
        assert_eq!(live(&mem), LiveRef::At(new), "the loose file wins");
        let asks = &spy.asks()[before..];
        assert_eq!(asks.len(), requests, "{asks:?}");
        assert!(asks.iter().all(|a| a.id == new.to_string()));
        assert_eq!(asks[0].form, "--batch-check");
    }
    std::fs::remove_file(lab.live_file()).expect("delete");
    for requests in [2, 1] {
        let before = spy.asks().len();
        assert_eq!(live(&mem), LiveRef::At(old), "packed");
        assert_eq!(spy.asks().len() - before, requests);
    }
    std::fs::remove_file(lab.repo().join("packed-refs")).expect("delete");
    let before = spy.asks().len();
    assert_eq!(live(&mem), LiveRef::Absent);
    assert_eq!(spy.asks().len(), before);
    let calls = spy.calls();
    assert_eq!(calls.len(), 2, "only the two sessions: {calls:?}");
    assert_eq!(mem.state.get(), RepoState::Ok { live: new });
}

#[test]
fn t78_what_is_foreign() {
    let lab = Lab::new("foreign");
    let trusted = lab.mem.commit;
    let mem = lab.memory(trusted);
    let hex = trusted.to_string();
    let tag =
        format!("object {hex}\ntype commit\ntag t\ntagger Fixture <f@example.test> 1 +0000\n\nx\n");
    let tag = lab.object("tag", tag.as_bytes()).to_string();
    let tree = lab.id_at(trusted, "").to_string();
    let blob = lab.id_at(trusted, "user/root.md").to_string();
    let rows: Vec<(&str, Vec<u8>)> = vec![
        ("uppercase", format!("{}\n", hex.to_uppercase()).into()),
        ("63 digits", format!("{}\n", &hex[1..]).into()),
        ("65 digits", format!("{hex}0\n").into()),
        ("no LF", hex.clone().into()),
        ("CRLF", format!("{hex}\r\n").into()),
        ("a second line", format!("{hex}\n{hex}\n").into()),
        ("a leading space", format!(" {hex}\n").into()),
        ("a symbolic ref", b"ref: refs/heads/live\n".to_vec()),
        ("another symbolic ref", b"ref: refs/heads/other\n".to_vec()),
        ("empty", Vec::new()),
        ("1 MiB of other text", vec![b'a'; 1024 * 1024]),
        ("a tree", format!("{tree}\n").into()),
        ("a blob", format!("{blob}\n").into()),
        ("a tag", format!("{tag}\n").into()),
        ("no such object", format!("{H2}\n").into()),
    ];
    for (what, bytes) in rows {
        put(&lab.live_file(), bytes);
        assert_eq!(live(&mem), LiveRef::Foreign, "{what}");
        assert_eq!(mem.state.get(), RepoState::Ok { live: trusted }, "{what}");
    }
    put(&lab.live_file(), format!("{hex}\n"));
    assert_eq!(live(&mem), LiveRef::At(trusted));

    std::fs::remove_file(lab.live_file()).expect("delete");
    let before = snap(&lab.victim());
    junction(&lab.live_file(), &lab.victim());
    assert_eq!(live(&mem), LiveRef::Foreign, "a junction");
    let got = mem.reader.history(trusted, &n_min_path(), 5, far());
    let reason = UnavailableReason::GuardFailed {
        check: GuardCheck::Contents,
    };
    assert_unavailable_error("the next process", got, &reason);
    std::fs::remove_dir(lab.live_file()).expect("the junction");
    assert_eq!(snap(&lab.victim()), before);
}

#[test]
fn t79_the_packed_file() {
    let lab = Lab::new("packed");
    let trusted = lab.mem.commit;
    let mem = lab.memory(trusted);
    std::fs::remove_file(lab.live_file()).expect("delete");
    let head = "# pack-refs with: peeled fully-peeled sorted \n";
    let line = format!("{trusted} refs/heads/live\n");
    let others: Vec<String> = (0..5000)
        .map(|n| format!("{H1} refs/fixture/{n:05}"))
        .collect();
    let others = others.join("\n") + "\n";
    let (first, rest) = others.split_at((H1.len() + 20) * 2500);
    let many = format!("{head}{first}{line}^{H2}\n{rest}^{H2}\n");
    let filled = |size: usize| {
        let name = size - head.len() - line.len() - 66;
        let long = "x".repeat(name);
        format!("{head}{H1} {long}\n{line}")
    };
    let (exact, over) = (filled(1_048_576), filled(1_048_577));
    assert_eq!((exact.len(), over.len()), (1_048_576, 1_048_577));
    let short = &trusted.to_string()[1..];
    let mut odd = format!("{head}{line}").into_bytes();
    odd.extend_from_slice(b"\xff\xfe\n");
    let at = LiveRef::At(trusted);
    let rows: Vec<(&str, Vec<u8>, LiveRef)> = vec![
        ("5,000 others", many.into(), at),
        ("only live", line.clone().into(), at),
        ("1,048,576 bytes", exact.into(), at),
        ("1,048,577 bytes", over.into(), LiveRef::Foreign),
        (
            "another name",
            format!("{head}{trusted} refs/heads/live-x\n").into(),
            LiveRef::Absent,
        ),
        (
            "63 digits",
            format!("{head}{short} refs/heads/live\n").into(),
            LiveRef::Foreign,
        ),
        ("a line that isn't text", odd, LiveRef::Foreign),
    ];
    for (what, bytes, want) in rows {
        put(&lab.repo().join("packed-refs"), bytes);
        assert_eq!(live(&mem), want, "{what}");
    }
    assert_eq!(mem.state.get(), RepoState::Ok { live: trusted });
}

#[test]
fn t79_a_packed_file_with_crlf() {
    let lab = Lab::new("packed-crlf");
    let trusted = lab.mem.commit;
    let mem = lab.memory(trusted);
    std::fs::remove_file(lab.live_file()).expect("delete");
    let line = format!("{trusted} refs/heads/live\r\n");
    put(&lab.repo().join("packed-refs"), line);
    assert_eq!(live(&mem), LiveRef::Foreign);
}

/// Runs `f` while another handle keeps every other reader out of the live file, for this long or until it ends.
fn shut<T>(lab: &Lab, ms: Option<u64>, f: impl FnOnce() -> T) -> T {
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(lab.live_file())
        .expect("hold live");
    match ms {
        None => {
            let out = f();
            drop(held);
            out
        }
        Some(ms) => thread::scope(|s| {
            s.spawn(move || {
                thread::sleep(Duration::from_millis(ms));
                drop(held);
            });
            f()
        }),
    }
}

#[test]
fn t80_a_shared_file_and_an_absent_one_are_read_again() {
    let lab = Lab::new("retries");
    let trusted = lab.mem.commit;
    let mem = lab.memory(trusted);
    assert_eq!(live(&mem), LiveRef::At(trusted));
    let step = Duration::from_millis(50);

    let start = Instant::now();
    let got = shut(&lab, None, || mem.reader.read_live(far()));
    assert!(start.elapsed() >= step * 3, "read four times");
    match got {
        Err(MemoryError::Io { path }) => assert_eq!(path, lab.live_file()),
        other => panic!("a file nobody may open was read: {other:?}"),
    }
    assert_eq!(mem.state.get(), RepoState::Ok { live: trusted });

    // Best of ten: a slow machine may let go too late for the last try.
    let found = (0..10).any(|_| {
        let start = Instant::now();
        match shut(&lab, Some(60), || mem.reader.read_live(far())) {
            Ok(read) => {
                assert_eq!(read, LiveRef::At(trusted));
                assert!(start.elapsed() >= step, "it was read again");
                true
            }
            Err(MemoryError::Io { .. }) => false,
            Err(e) => panic!("{e:?}"),
        }
    });
    assert!(found, "a file let go after 60 ms was never read");

    let away = lab.dir.join("live-away");
    let start = Instant::now();
    std::fs::rename(lab.live_file(), &away).expect("move");
    assert_eq!(live(&mem), LiveRef::Absent);
    assert!(start.elapsed() >= step * 3, "read four times");
    let found = (0..10).any(|_| {
        let start = Instant::now();
        let read = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(60));
                std::fs::rename(&away, lab.live_file()).expect("move back");
            });
            live(&mem)
        });
        std::fs::rename(lab.live_file(), &away).expect("move");
        if read == LiveRef::Absent {
            return false;
        }
        assert_eq!(read, LiveRef::At(trusted));
        start.elapsed() >= step
    });
    assert!(found, "a file back after 60 ms was never read");

    let start = Instant::now();
    assert_not_now(
        "a retry past the deadline",
        &mem.reader.read_live(within(40)),
    );
    assert!(start.elapsed() < Duration::from_secs(30));
    assert_eq!(mem.state.get(), RepoState::Ok { live: trusted });
}

#[test]
fn t81_a_move_then_pack_refs_a_hundred_times() {
    let lab = Lab::new("moves");
    let change = |n: usize| put_file("user/nodes/00000000.md", node("00000000", &n.to_string()));
    let commits: Vec<NewCommit> = (0..100)
        .map(|n| {
            let from = if n == 0 {
                From::At(lab.mem.commit)
            } else {
                From::Last
            };
            NewCommit::new(from, "outside", vec![change(n)])
        })
        .collect();
    let commits = lab.import(&commits);
    let mem = lab.memory(lab.mem.commit);
    for (n, commit) in commits.iter().enumerate() {
        lab.set_live(*commit);
        lab.hg(&["pack-refs", "--all"]);
        assert!(!lab.live_file().exists());
        assert_eq!(live(&mem), LiveRef::At(*commit), "run {n}");
    }
}

#[test]
fn t83_a_live_commit_git_does_not_find() {
    let corrupt = UnavailableReason::CorruptObject;
    let lab = Lab::new("live-missing-once");
    let last = lab.mem.commit;
    let spy = lab.spy();
    spy.rule("missing_once", last.to_string().into());
    let mem = lab.memory_on(RepoState::Ok { live: last }, spy.located());
    assert_eq!(live(&mem), LiveRef::At(last));
    let pids: Vec<u64> = spy.asks().iter().map(|a| a.pid).collect();
    assert_eq!(pids.len(), 3, "missing, found, content");
    assert_ne!(pids[0], pids[1], "a new session was asked");
    assert_eq!(mem.state.get(), RepoState::Ok { live: last });

    let before = spy.asks().len();
    put(&lab.live_file(), format!("{H2}\n"));
    assert_eq!(live(&mem), LiveRef::Foreign);
    let asks = &spy.asks()[before..];
    assert_eq!(asks.len(), 2, "{asks:?}");
    assert_ne!(
        asks[0].pid, asks[1].pid,
        "asked once more, of a new session"
    );
    assert_eq!(mem.state.get(), RepoState::Ok { live: last });
    lab.set_live(last);

    for seen in [false, true] {
        for what in ["deleted", "a tree in its place"] {
            let lab = Lab::new("live-broken");
            let mem = lab.memory(last);
            if seen {
                assert_eq!(live(&mem), LiveRef::At(last));
            }
            if what == "deleted" {
                std::fs::remove_file(lab.loose(last.0)).expect("delete");
            } else {
                let tree = lab.id_at(last, "");
                lab.put_in_place_of(last.0, tree);
            }
            let got = mem.reader.read_live(far());
            assert_unavailable_error(what, got, &corrupt);
            mem.assert_unavailable(what, &corrupt);
        }
    }
}

#[test]
fn t83_another_commit_in_a_live_commit_s_place() {
    let lab = Lab::new("live-replaced");
    let last = lab.mem.commit;
    let outside = child_of(&lab, last, "outside");
    lab.set_live(outside);
    lab.put_in_place_of(outside.0, last.0);
    let mem = lab.memory(last);
    assert_eq!(live(&mem), LiveRef::Foreign);
    assert_eq!(mem.state.get(), RepoState::Ok { live: last });

    let corrupt = UnavailableReason::CorruptObject;
    let mem = lab.memory(outside);
    let got = mem.reader.read_live(far());
    assert_unavailable_error("the trusted commit", got, &corrupt);
    mem.assert_unavailable("the trusted commit", &corrupt);
}

#[test]
fn t77_a_commit_over_the_cap_is_never_remembered() {
    let lab = Lab::new("live-large");
    let last = lab.mem.commit;
    let root = lab.id_at(last, "");
    let large = lab.raw_commit(root, &[last], &vec![b'm'; 65_536]);
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: last }, spy.located());
    for (commit, requests) in [(last, 2), (large, 1), (large, 1), (last, 1)] {
        lab.set_live(commit);
        let before = spy.asks().len();
        assert_eq!(live(&mem), LiveRef::At(commit));
        assert_eq!(spy.asks().len() - before, requests, "{commit}");
    }
    assert!(!spy.read_content(large.0));
}
