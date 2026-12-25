//! Checking an outside change, and what makes one unacceptable (T-M1-131, 178, 179, 176 (c), and the acknowledge parts of 30, 31, 62, 66, 71 to 73).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use svapna_memory::{
    Action, CommitId, Limit, LiveRef, MemoryError, NotNow, Problem, Seams, Step, Unreadable,
};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

/// What becomes of a check and of the acknowledge after it.
enum Want {
    Accepted,
    /// By M1 alone: M2 keeps every root and id.
    AcceptedByTheStub,
    /// These problems, each by its code and path.
    Problems(Vec<(&'static str, String)>),
    Error(MemoryError),
}

/// One outside commit checked, then acknowledged, then put back when it was refused.
fn judge(what: &str, make: impl FnOnce(&Lab) -> CommitId, found: Vec<Problem>, want: &Want) {
    let lab = Lab::trusted("judged");
    let last = lab.mem.commit;
    let outside = make(&lab);
    put(&lab.live_file(), format!("{outside}\n"));
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).begin();
    let live = LiveRef::At(outside);
    mem.assert_held(what, live, Some(last));
    if matches!(want, Want::AcceptedByTheStub) {
        mem.hook.stub();
    }
    mem.hook.find(found);
    mem.hook.take();
    mem.heard.take();
    spy.forget();
    let before = Before::of(&lab);
    let inputs = inputs("a value");
    let checked = mem.repo.check_outside(live, Some(last), &inputs, far());
    before.assert_same(&lab, what);
    mem.assert_held(what, live, Some(last));
    assert_eq!(mem.heard.take(), [], "{what}");
    assert_eq!(spy.subs(), Vec::<String>::new(), "{what}: only the reader");
    let hooked = mem.hook.take();
    assert_eq!(
        hooked.len(),
        usize::from(!matches!(want, Want::Error(_))),
        "{what}"
    );

    let got = mem.repo.acknowledge(live, Some(last), &inputs);
    assert_eq!(
        mem.hook.take(),
        hooked,
        "{what}: the hook was asked the same"
    );
    match want {
        Want::Accepted | Want::AcceptedByTheStub => {
            assert_eq!(checked.expect("a check"), [], "{what}");
            mem.assert_ok(what, got.expect("an acknowledge"));
            return;
        }
        Want::Problems(want) => {
            let problems = checked.expect("a check");
            let shape: Vec<_> = problems.iter().map(|p| (p.code, p.path.clone())).collect();
            assert_eq!(shape, *want, "{what}");
            match got {
                Err(MemoryError::CheckFailed { problems: refused }) => {
                    assert_eq!(refused, problems, "{what}");
                }
                other => panic!("{what}: {other:?}"),
            }
        }
        Want::Error(want) => {
            assert_eq!(
                words(&checked.map(drop)),
                format!("Err({want:?})"),
                "{what}"
            );
            assert_eq!(words(&got.map(drop)), format!("Err({want:?})"), "{what}");
        }
    }
    before.assert_same(&lab, what);
    mem.assert_held(what, live, Some(last));
    assert_eq!(mem.heard.take(), [], "{what}");
    assert_eq!(spy.subs(), Vec::<String>::new(), "{what}");

    let state = lab.state_text();
    mem.put_back().unwrap_or_else(|e| panic!("{what}: {e:?}"));
    mem.assert_ok(what, last);
    assert_eq!(numbered(&lab), these(&[("rejected/1", outside)]), "{what}");
    assert_eq!(lab.state_text(), state, "{what}");
    let kept = mem.reader.read_blob(last, &path(ZERO), far());
    assert_eq!(
        kept.expect("a trusted file"),
        lab.mem.files[ZERO].as_bytes()
    );
}

const BAD: &str = "user/nodes/55555555.md";
const WORSE: &str = "user/nodes/66666666.md";

fn crlf() -> String {
    node("55555555", "NODE-TEXT-85").replace('\n', "\r\n")
}

fn newer() -> String {
    with_line(&node("66666666", "NODE-TEXT-86"), "v", "v = 3\n")
}

fn unreadable(path: &str) -> MemoryError {
    MemoryError::Unreadable {
        what: Unreadable::Path(path.to_owned()),
    }
}

fn too_large(path: &str, what: Limit) -> MemoryError {
    MemoryError::TooLarge {
        path: path.to_owned(),
        what,
    }
}

#[test]
fn t131_t178_a_check_gives_the_acknowledge_s_answer() {
    let not_canonical = |path: &str| ("notCanonical", path.to_owned());
    let own_body = node("66666666", "one\rtwo");
    thread::scope(|s| {
        s.spawn(|| judge("a good commit", good, vec![], &Want::Accepted));
        s.spawn(|| {
            judge(
                "a rewrite",
                |lab| rewritten(lab, "new"),
                vec![],
                &Want::Accepted,
            );
        });
        s.spawn(|| {
            let empty = |lab: &Lab| {
                let tree = lab.object("tree", b"");
                lab.raw_commit(tree, &[lab.mem.commit], b"an empty tree")
            };
            judge("an empty tree", empty, vec![], &Want::AcceptedByTheStub);
        });
        s.spawn(|| {
            let found = vec![problem("links", OUTSIDE), problem("caps", ZERO)];
            let want = [("links", OUTSIDE), ("caps", ZERO)];
            let want = want.map(|(code, path)| (code, path.to_owned())).into();
            judge("the hook", good, found, &Want::Problems(want));
        });
        s.spawn(|| {
            let make = |lab: &Lab| with(lab, vec![put_file(BAD, crlf())]);
            let want = Want::Problems(vec![not_canonical(BAD)]);
            judge("a CRLF file", make, vec![], &want);
        });
        s.spawn(|| {
            let flagged = node("44444444", "NODE-TEXT-87");
            let make = |lab: &Lab| {
                let changes = vec![
                    put_file(OUTSIDE, flagged),
                    put_file(BAD, crlf()),
                    put_file(WORSE, own_body),
                ];
                with(lab, changes)
            };
            let want = vec![
                not_canonical(BAD),
                not_canonical(WORSE),
                ("secrets", OUTSIDE.to_owned()),
            ];
            let found = vec![problem("secrets", OUTSIDE)];
            judge("three bad files", make, found, &Want::Problems(want));
        });
        s.spawn(|| {
            let make = |lab: &Lab| with(lab, vec![put_file(WORSE, newer())]);
            let path = WORSE.to_owned();
            let want = Want::Error(MemoryError::NewerFormat { path });
            judge("a newer file", make, vec![], &want);
        });
        s.spawn(|| {
            let changes = vec![put_file(BAD, crlf()), put_file(WORSE, newer())];
            let path = WORSE.to_owned();
            let want = Want::Error(MemoryError::NewerFormat { path });
            let found = vec![problem("caps", ZERO)];
            judge(
                "a newer file among others",
                |lab| with(lab, changes),
                found,
                &want,
            );
        });
    });
}

#[test]
fn t31_t62_t66_t71_an_outside_commit_that_cannot_be_read_whole() {
    thread::scope(|s| {
        s.spawn(|| {
            let make = |lab: &Lab| {
                let outside = good(lab);
                std::fs::remove_file(lab.loose(lab.id_at(outside, OUTSIDE))).expect("delete");
                outside
            };
            judge(
                "a missing file",
                make,
                vec![],
                &Want::Error(unreadable(OUTSIDE)),
            );
        });
        s.spawn(|| {
            let make = |lab: &Lab| {
                let outside = good(lab);
                let blob = lab.id_at(outside, OUTSIDE);
                lab.put_in_place_of(blob, lab.id_at(outside, ZERO));
                outside
            };
            judge(
                "a replaced file",
                make,
                vec![],
                &Want::Error(unreadable(OUTSIDE)),
            );
        });
        s.spawn(|| {
            let make = |lab: &Lab| {
                let outside = good(lab);
                let nodes = lab.id_at(outside, "user/bench");
                std::fs::remove_file(lab.loose(nodes)).expect("delete");
                outside
            };
            let want = Want::Error(unreadable("user/bench"));
            judge("a missing folder", make, vec![], &want);
        });
        s.spawn(|| {
            let make = |lab: &Lab| {
                let folder = lab.id_at(lab.mem.commit, "user/nodes");
                let nodes = lab.raw_tree(&[("100644", b"00000000.md", folder)]);
                let user = lab.raw_tree(&[("40000", b"nodes", nodes)]);
                let root = lab.raw_tree(&[("40000", b"user", user)]);
                lab.raw_commit(root, &[lab.mem.commit], b"a folder as a file")
            };
            judge(
                "a folder as a file",
                make,
                vec![],
                &Want::Error(unreadable(ZERO)),
            );
        });
        s.spawn(|| {
            let make = |lab: &Lab| with(lab, vec![put_file(BAD, vec![b'a'; 65_537])]);
            let want = Want::Error(too_large(BAD, Limit::File));
            judge("a file over its cap", make, vec![], &want);
        });
        s.spawn(|| {
            let id = Arc::new(Mutex::new(String::new()));
            let lab = Lab::trusted("probe");
            let root = lab.id_at(lab.mem.commit, "");
            let message = vec![b'm'; 65_536];
            let large = lab.raw_commit(root, &[lab.mem.commit], &message);
            *id.lock().expect("id") = large.to_string();
            let make = |lab: &Lab| {
                let root = lab.id_at(lab.mem.commit, "");
                lab.raw_commit(root, &[lab.mem.commit], &message)
            };
            let want = Want::Error(too_large(&large.to_string(), Limit::Commit));
            judge("a commit over its cap", make, vec![], &want);
        });
        s.spawn(|| {
            let make = |lab: &Lab| {
                let file = lab.id_at(lab.mem.commit, ZERO);
                let mut wide = Vec::new();
                for n in 0..2_200 {
                    let name = format!("x{n:05}{}", "n".repeat(4000));
                    wide.extend(tree_bytes(&[("100644", name.as_bytes(), file)]));
                }
                let wide = lab.object("tree", &wide);
                let user = lab.raw_tree(&[("40000", b"nodes", wide)]);
                let root = lab.raw_tree(&[("40000", b"user", user)]);
                lab.raw_commit(root, &[lab.mem.commit], b"a wide folder")
            };
            let want = Want::Error(too_large("user/nodes", Limit::Tree));
            judge("a folder over its cap", make, vec![], &want);
        });
    });
}

#[test]
fn t176_more_than_the_budget_from_outside() {
    let make = |lab: &Lab| {
        let nodes: Vec<Change> = (0..1_100)
            .map(|n| {
                let id = format!("{n:08}");
                let room = 65_000 - node(&id, "").len();
                put_file(
                    &format!("projects/{PB}/nodes/{id}.md"),
                    node(&id, &"x".repeat(room)),
                )
            })
            .collect();
        with(lab, nodes)
    };
    let lab = Lab::trusted("budget");
    let last = lab.mem.commit;
    let outside = make(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    mem.assert_held("over the budget", LiveRef::At(outside), Some(last));
    let tree = mem.reader.read_tree(outside, far()).expect("a listing");
    assert_eq!(tree.outline, None, "listing it reads no file");
    let before = Before::of(&lab);
    for got in [mem.check_as(mem.shown()).map(drop), mem.accept().map(drop)] {
        match got {
            Err(MemoryError::TooLarge { path, what }) => {
                assert_eq!(what, Limit::Total);
                assert!(path.starts_with(&format!("projects/{PB}/nodes/")), "{path}");
            }
            other => panic!("over the budget: {other:?}"),
        }
    }
    before.assert_same(&lab, "over the budget");
    mem.assert_held("over the budget", LiveRef::At(outside), Some(last));
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
}

#[test]
fn t30_t31_t73_entries_memory_does_not_have() {
    let lab = Lab::trusted("odd-paths");
    let last = lab.mem.commit;
    let mem = lab.begin();
    let blob = lab.id_at(last, ZERO).to_string();
    let entry =
        |mode: &'static str, path: &str| vec![Change::Entry(mode, path.to_owned(), blob.clone())];
    let submodule = H2.to_owned();
    let rows: Vec<(&str, Vec<Change>)> = vec![
        ("README.md", entry("100644", "README.md")),
        ("user/nodes/x.txt", entry("100644", "user/nodes/x.txt")),
        ("user/nodes/root.md", entry("100644", "user/nodes/root.md")),
        (
            "user/nodes/ABCDEFGH.md",
            entry("100644", "user/nodes/ABCDEFGH.md"),
        ),
        (
            "projects/not-a-uuid",
            entry("100644", "projects/not-a-uuid/root.md"),
        ),
        (
            "user/nodes/33333333.md",
            entry("100644", "user/nodes/33333333.md/x.md"),
        ),
        (
            "user/nodes/33333333.md",
            entry("120000", "user/nodes/33333333.md"),
        ),
        (
            "user/nodes/33333333.md",
            entry("100755", "user/nodes/33333333.md"),
        ),
        (
            "user/nodes/33333333.md",
            vec![Change::Entry(
                "160000",
                "user/nodes/33333333.md".to_owned(),
                submodule,
            )],
        ),
    ];
    let raw = |entries: &[(&str, &[u8], svapna_memory::Hash)]| {
        lab.raw_commit(lab.raw_tree(entries), &[last], b"raw")
    };
    let zero = lab.id_at(last, ZERO);
    let user = lab.id_at(last, "user");
    let mut commits: Vec<(&str, CommitId)> = rows
        .into_iter()
        .map(|(path, changes)| (path, with(&lab, changes)))
        .collect();
    commits.push((
        "..",
        raw(&[("40000", b"..", user), ("40000", b"user", user)]),
    ));
    commits.push(("..\\..\\x.md", raw(&[("100644", b"..\\..\\x.md", zero)])));
    mem.hook.take();
    for (want, commit) in commits {
        put(&lab.live_file(), format!("{commit}\n"));
        mem.sees(want, commit, last);
        for got in [mem.check_as(mem.shown()).map(drop), mem.accept().map(drop)] {
            match got {
                Err(MemoryError::InvalidPath { path }) => assert_eq!(path, want),
                other => panic!("{want}: {other:?}"),
            }
        }
        mem.assert_held(want, LiveRef::At(commit), Some(last));
    }
    assert_eq!(mem.hook.take(), []);
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
    for (file, _) in files_below(&lab.dir) {
        assert!(!file.ends_with("x.md"), "{}", file.display());
    }
}

/// A file the hook was given: its path, its bytes, and whether it had a record.
type Seen = (String, Vec<u8>, bool);

#[test]
fn t131_the_hook_sees_every_file_and_no_record_of_a_bad_one() {
    let lab = Lab::trusted("hook-sees");
    let last = lab.mem.commit;
    let bad = [(BAD, crlf()), (WORSE, node("66666666", "one\rtwo"))];
    let changes = bad
        .iter()
        .map(|(path, text)| put_file(path, text))
        .collect();
    let outside = with(&lab, changes);
    lab.set_live(outside);
    let mem = lab.begin();
    mem.hook.take();
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let files = Arc::clone(&seen);
    let base_files = Arc::new(Mutex::new(0));
    let counted = Arc::clone(&base_files);
    mem.hook.during(move |candidate, base| {
        for at in candidate.files().keys() {
            let bytes = candidate.bytes(at).expect("its bytes");
            let record = candidate.record(at).expect("no other failure");
            files
                .lock()
                .expect("seen")
                .push((at.to_string(), bytes, record.is_some()));
        }
        let base = base.expect("a base");
        for at in base.files().keys() {
            assert!(base.record(at).expect("a record").is_some());
        }
        *counted.lock().expect("base") = base.files().len();
    });
    let got = mem.accept();
    let refused = matches!(&got, Err(MemoryError::CheckFailed { problems }) if problems.len() == 2);
    assert!(refused, "{got:?}");
    assert_eq!(mem.hook.take().len(), 1);
    let seen = seen.lock().expect("seen").clone();
    assert_eq!(seen.len(), lab.mem.files.len() + 2);
    for (at, bytes, parsed) in seen {
        assert_eq!(bytes, lab.at(outside, &at), "{at}");
        assert_eq!(parsed, ![BAD, WORSE].contains(&at.as_str()), "{at}");
    }
    assert_eq!(*base_files.lock().expect("base"), lab.mem.files.len());
    mem.assert_held("refused", LiveRef::At(outside), Some(last));
}

#[test]
fn t179_a_check_holds_nobody_up() {
    let lab = Lab::trusted("beside");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    let shown = mem.shown();
    let gate = Gate::default();
    let (first, stop) = (AtomicBool::new(true), gate.clone());
    mem.hook.during(move |_, _| {
        if first.swap(false, Ordering::SeqCst) {
            stop.pass();
        }
    });
    thread::scope(|s| {
        let check = s.spawn(|| mem.check_as(shown));
        gate.wait();
        assert_eq!(mem.look(), mem.repo.status());
        mem.reader.read_tree(last, far()).expect("a read");
        assert_eq!(mem.check_as(shown).expect("a second check"), []);
        assert!(!check.is_finished(), "the first is still in its hook");
        gate.open();
        let checked = check.join().expect("join");
        assert_eq!(checked.expect("a check"), []);
    });
    mem.accept_as(shown).expect("an acknowledge");
}

#[test]
fn t179_an_acknowledge_waits_for_a_check() {
    let lab = Lab::trusted("waits");
    let outside = good(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    let shown = mem.shown();
    let gate = Gate::default();
    let (first, stop) = (AtomicBool::new(true), gate.clone());
    mem.hook.during(move |_, _| {
        if first.swap(false, Ordering::SeqCst) {
            stop.pass();
        }
    });
    thread::scope(|s| {
        let check = s.spawn(|| mem.check_as(shown));
        gate.wait();
        let accept = s.spawn(|| mem.accept_as(shown));
        thread::sleep(Duration::from_secs(3));
        let waits = !accept.is_finished();
        gate.open();
        let checked = check.join().expect("join");
        let made = accept.join().expect("join").expect("an acknowledge");
        mem.assert_ok("accepted", made);
        assert!(waits, "the check holds the lock shared (X3a, W3)");
        assert_eq!(checked.expect("a check"), []);
    });
}

#[test]
fn t179_a_check_given_up_leaves_the_reader_working() {
    let lab = Lab::trusted("given-up");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).begin();
    let shown = mem.shown();
    let none = svapna_memory::WriteInputs::default();
    let hold = spy.hold(lab.id_at(outside, OUTSIDE));
    let start = Instant::now();
    let got = mem
        .repo
        .check_outside(shown.0, shown.1, &none, within(2000));
    assert!(start.elapsed() >= Duration::from_secs(2));
    assert_refused_now("a held answer", &got, NotNow::Deadline);
    assert!(hold.reached(), "the file was asked for");
    hold.release();
    let read = mem.reader.read_blob(outside, &path(OUTSIDE), far());
    assert_eq!(
        read.expect("its own bytes"),
        node("44444444", "outside").as_bytes()
    );
    assert_eq!(mem.reader.starts(), 2, "nothing died");
    mem.assert_held("given up", shown.0, Some(last));
    assert_eq!(mem.check_as(shown).expect("a whole check"), []);
}

/// Adds a line to the repo's config, as another program would.
fn change_config(at: &Path) {
    let mut bytes = std::fs::read(at).expect("config");
    bytes.extend(b"[user]\n\tname = other\n");
    std::fs::write(at, bytes).expect("config");
}

fn assert_written_again_once(lines: &[String]) {
    let again = lines.iter().filter(|l| l.contains("was written again"));
    assert_eq!(again.count(), 1, "{lines:?}");
}

#[test]
fn t179_the_config_changes_while_the_hook_runs() {
    let lab = Lab::trusted("config-in-hook");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    let shown = mem.shown();
    let found = vec![problem("caps", OUTSIDE)];
    mem.hook.find(found.clone());
    let refused: Arc<Mutex<Vec<usize>>> = Arc::default();
    let (runs, reader) = (Arc::clone(&refused), Arc::clone(&mem.reader));
    let config = lab.repo().join("config");
    mem.hook.during(move |_, base| {
        let mut runs = runs.lock().expect("runs");
        if runs.is_empty() {
            change_config(&config);
            reader.process_ids().into_iter().for_each(end_process);
        }
        let base = base.expect("a base");
        let failed = base.files().keys().filter(|at| base.bytes(at).is_err());
        runs.push(failed.count());
    });
    mem.heard.take();
    let before = Before::of(&lab);
    let (got, lines) = log_lines(|| mem.check_as(shown));
    assert_eq!(got.expect("its answer"), found);
    let refused = refused.lock().expect("runs").clone();
    assert_eq!(refused.len(), 2, "the hook runs again: {refused:?}");
    assert_ne!(refused[0], 0, "the plant took effect");
    assert_eq!(refused[1], 0, "the answer is from a hook that read all");
    assert_written_again_once(&lines);
    before.assert_same(&lab, "the config is svapna's again");
    mem.assert_held("still held", LiveRef::At(outside), Some(last));
    assert_eq!(mem.heard.take(), []);
}

#[test]
fn t179_the_config_changes_between_two_reads() {
    let lab = Lab::trusted("config-between");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let shown = mem.shown();
    let sessions = mem.reader.process_ids();
    assert_eq!(sessions.len(), 2);
    mem.hook.take();
    mem.heard.take();
    let before = Before::of(&lab);
    let hold = spy.hold(lab.id_at(outside, OUTSIDE));
    thread::scope(|s| {
        let check = s.spawn(|| log_lines(|| mem.check_as(shown)));
        hold.wait();
        change_config(&lab.repo().join("config"));
        sessions.into_iter().for_each(end_process);
        hold.release();
        let (got, lines) = check.join().expect("join");
        assert_eq!(got.expect("its answer"), []);
        assert_written_again_once(&lines);
    });
    assert_eq!(mem.hook.take().len(), 1, "it hadn't come to the hook");
    before.assert_same(&lab, "the config is svapna's again");
    mem.assert_held("still held", LiveRef::At(outside), Some(last));
    assert_eq!(mem.heard.take(), []);
}

#[test]
fn t179_the_deadline_passes_while_the_hook_runs() {
    let lab = Lab::trusted("late-hook");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let mem = lab.begin();
    let shown = mem.shown();
    let deadline = within(2000);
    mem.hook.during(move |_, base| {
        thread::sleep(deadline.saturating_duration_since(Instant::now()) + SOON);
        let read = base.expect("a base").bytes(&path(ZERO));
        assert_not_now("a read in the hook", &read);
    });
    let none = svapna_memory::WriteInputs::default();
    let got = mem.repo.check_outside(shown.0, shown.1, &none, deadline);
    assert_refused_now("no answer in time", &got, NotNow::Deadline);
    mem.assert_held("still held", LiveRef::At(outside), Some(last));
    mem.hook.during(|_, _| {});
    assert_eq!(mem.check_as(shown).expect("a whole check"), []);
}

#[test]
fn t179_a_check_behind_a_write_with_no_time() {
    let lab = Lab::trusted("behind");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::ReadBack)).begin();
    let base = mem.at();
    let none = svapna_memory::WriteInputs::default();
    thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-88"), Action::Create));
        gate.wait();
        let live = LiveRef::At(base);
        let got = mem
            .repo
            .check_outside(live, Some(base), &none, Instant::now());
        assert_refused_now("no time", &got, NotNow::Deadline);
        gate.open();
        write.join().expect("join").expect("the write");
    });
}

#[test]
fn t179_a_check_the_world_moved_under() {
    let lab = Lab::trusted("moved-under");
    let last = lab.mem.commit;
    let first = good(&lab);
    let second = good_on(&lab, first, "second");
    lab.set_live(first);
    let mem = lab.begin();
    mem.hook.find(vec![problem("caps", OUTSIDE)]);
    let gate = Gate::default();
    let stop = gate.clone();
    mem.hook.during(move |_, _| stop.pass());
    thread::scope(|s| {
        let check = s.spawn(|| mem.check_as((LiveRef::At(first), Some(last))));
        gate.wait();
        lab.set_live(second);
        mem.sees("a second move", second, last);
        gate.open();
        let got = check.join().expect("join");
        assert_stale("a second move", got, LiveRef::At(second));
    });
    mem.assert_held("a second move", LiveRef::At(second), Some(last));
}

#[test]
fn t178_a_check_when_nothing_is_there_to_check() {
    let lab = Lab::trusted("no-check");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let same = |what: &str, shown: Shown| {
        let before = Before::of(&lab);
        let status = mem.repo.status();
        let checked = words(&mem.check_as(shown).map(drop));
        before.assert_same(&lab, what);
        assert_eq!(mem.repo.status(), status, "{what}");
        assert_eq!(checked, words(&mem.accept_as(shown).map(drop)), "{what}");
        before.assert_same(&lab, what);
        checked
    };
    let ok = (LiveRef::At(last), Some(last));
    assert!(same("ok", ok).contains("NotHeld"));
    let outside = good(&lab);
    lab.set_live(outside);
    mem.look();
    assert!(same("another commit", ok).contains("StaleAcknowledge"));
    std::fs::remove_file(lab.live_file()).expect("delete");
    mem.look();
    assert!(same("deleted", mem.shown()).contains("Unreadable { what: Live }"));
    put(&lab.live_file(), "junk text\n");
    mem.look();
    assert!(same("junk text", mem.shown()).contains("Unreadable { what: Live }"));
}
