//! The commit as it goes, its refusals before and after `build`, and the two doors beside each other (T-D1-32 to 41, 43, 73).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use svapna_dream::{
    By, Change, Committed, DreamError, EndReason, Fault, ItemStore, Night, Recovery, RunEnd,
    Status, Trace, Trigger,
};
use svapna_memory::{LiveRef, MemoryError, StateName};

use crate::h::*;
use crate::lab::*;
use crate::own::*;

/// What a commit does after `build`, in order.
fn steps_of_a_night(memory: bool) -> Vec<String> {
    let mut want: Vec<&str> = vec![
        "built",
        "write runs/R/note.json",
        "temp runs/R/note.json",
        "rename runs/R/note.json",
        "placed runs/R/note.json",
        "checked",
        "write runs/R/result.json",
        "temp runs/R/result.json",
        "rename runs/R/result.json",
        "placed runs/R/result.json",
    ];
    if memory {
        want.extend([
            "memory BlobsStored",
            "memory CommitBuilt",
            "memory ReadBack",
            "memory PendingRecorded",
            "memory RefMoved",
            "memory LastRecorded",
        ]);
    }
    want.extend([
        "append ledger.jsonl",
        "appended ledger.jsonl",
        "write candidates/PA.json",
        "temp candidates/PA.json",
        "rename candidates/PA.json",
        "placed candidates/PA.json",
        "delete candidates/PB.json",
        "deleted candidates/PB.json",
        "write candidates/user.json",
        "temp candidates/user.json",
        "rename candidates/user.json",
        "placed candidates/user.json",
        "delete pending/PA.json",
        "deleted pending/PA.json",
        "write pending/user.json",
        "temp pending/user.json",
        "rename pending/user.json",
        "placed pending/user.json",
        "write runs/R/applied",
        "temp runs/R/applied",
        "rename runs/R/applied",
        "placed runs/R/applied",
        "published",
        "delete runs/R/result.json",
        "deleted runs/R/result.json",
        "write ledger.snapshot.json",
        "temp ledger.snapshot.json",
        "rename ledger.snapshot.json",
        "placed ledger.snapshot.json",
    ]);
    want.into_iter().map(str::to_owned).collect()
}

fn assert_step_by_step(memory: bool) {
    let home = Home::begun("steps");
    let w = home.open();
    let run = w.begin(Trigger::Schedule).expect("begin");
    let state_file = home.lab.state_text();
    let objects = home.lab.objects();
    let id = home.run().clone();
    let points = [
        "built",
        "temp ",
        "placed ",
        "checked",
        "memory ",
        "appended ",
        "deleted ",
        "published",
    ];
    let seen: Arc<Mutex<Vec<(bool, bool)>>> = Arc::default();
    for what in points {
        let (seen, dreams, id) = (Arc::clone(&seen), Arc::clone(&w.dreams), id.clone());
        let applied = home.file("runs/R/applied");
        w.seam.on(what, move || {
            let (dreams, id) = (Arc::clone(&dreams), id.clone());
            let look = std::thread::spawn(move || {
                let shown = dreams.runs().expect("runs").iter().any(|r| r.run == id);
                let note = dreams.note(&id).expect("note").is_some();
                assert_eq!(shown, note, "both or neither");
                shown
            });
            let shown = look.join().expect("another thread");
            seen.lock().expect("seen").push((shown, applied.exists()));
        });
    }
    w.seam.take();
    let calls = AtomicUsize::new(0);
    let done = run.commit(w.at(), |state| {
        calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(state.candidates[&pa()].len(), 2);
        Ok(night(memory))
    });
    assert_eq!(done.expect("commit"), Committed::Applied);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let seen = seen.lock().expect("seen").clone();
    assert!(!seen.contains(&(true, false)), "shown before `applied`");
    assert!(seen.contains(&(false, false)) && seen.last() == Some(&(true, true)));
    let mut log = plain(&w.seam.changes());
    log.retain(|line| !line.starts_with("memory ") || memory);
    let known =
        |line: &String| !line.starts_with("memory ") || steps_of_a_night(true).contains(line);
    log.retain(known);
    assert_eq!(log, steps_of_a_night(memory));

    assert_eq!(w.note(&id).expect("note"), Some(note()));
    let runs = w.runs().expect("runs");
    let last = runs.last().expect("a run");
    let got = (&last.run, last.end, last.trigger, last.ended_at.as_str());
    assert_eq!(got, (&id, RunEnd::Applied, Some(Trigger::Schedule), T0));
    home.assert_after("the end");
    if memory {
        home.assert_dreamt("the end");
    } else {
        home.assert_untouched("the end");
        assert_eq!(home.lab.state_text(), state_file, "memory's state file");
        assert_eq!(home.lab.objects(), objects, "no object was made");
    }
    assert_ended("PAID, but over", run.stored(Trace::Observations, "o1"));
    let id = home.run().clone();
    let traces = home.run_files(&id);
    assert_eq!(traces["observations.jsonl"], answer_line("o1", "o1"));
    assert_eq!(traces["debates.jsonl"], answer_line("d1", "d1"));
    drop((run, w));
    home.assert_snapshot("the end");
    home.assert_quiet("the end");
}

#[test]
fn t32_a_night_with_memory_changes() {
    assert_step_by_step(true);
}

#[test]
fn t33_a_night_without_memory_changes() {
    assert_step_by_step(false);
}

#[test]
fn t33_the_result_appears_under_memorys_lock() {
    let home = Home::begun("under-the-lock");
    let w = home.open();
    let gate = w.seam.gate("rename runs/R/result.json");
    let base = w.at();
    std::thread::scope(|s| {
        let commit = s.spawn(|| w.commit_night(false).1);
        gate.wait();
        let edit = s.spawn(|| w.user_edit("while the result is written"));
        for _ in 0..200 {
            std::thread::yield_now();
        }
        assert!(
            !edit.is_finished(),
            "the user's write waits for memory's lock"
        );
        assert_eq!(home.lab.live(), base);
        gate.open();
        assert_eq!(
            commit.join().expect("join").expect("commit"),
            Committed::Applied
        );
        let edit = edit.join().expect("join");
        assert_eq!(home.lab.live(), edit);
    });
    home.assert_after("the end");
}

#[test]
fn t34_what_commit_refuses_before_it_builds() {
    let home = Home::begun("no-build");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let base = w.at();
    let refused = |what: &str| {
        let before = home.snap();
        let got = run.commit(base, |_| panic!("{what}: `build` was called"));
        assert_eq!(home.snap(), before, "{what}");
        got
    };
    let outside = home.lab.moved();
    w.reader.check_live(far()).expect("a look");
    match memory_error("held", refused("held")) {
        MemoryError::Held { live, last } => {
            assert_eq!((live, last), (LiveRef::At(outside), Some(base)));
        }
        other => panic!("held: {other:?}"),
    }
    assert_paid("held", &run);
    w.put_back();

    put(&home.lab.planted(), "x");
    assert_eq!(w.mem.recheck(None).state, StateName::Unavailable);
    let got = memory_error("unavailable", refused("unavailable"));
    assert!(matches!(got, MemoryError::Unavailable { .. }), "{got:?}");
    std::fs::remove_file(home.lab.planted()).expect("the plant");
    assert_eq!(w.mem.recheck(None).state, StateName::Ok);
    assert_paid("unavailable", &run);

    // An older run from outside, in doubt, that can't be told yet: memory has a `pending` entry.
    let older = older_run(&home, true);
    drop((run, w));
    let w = home.open();
    home.lab
        .record(Some(base), Some((base, commit_id(crate::nodes::H2))));
    assert!(w.mem.has_pending(), "a kept entry");
    let got = w.begin(Trigger::Now).map(|_| ());
    assert_unapplied("an older run", got, Some(&older));
    home.lab.record(Some(base), None);
    let run = w.begin(Trigger::Now).expect("once it is settled");
    assert_eq!(run.id(), home.run(), "the newest stays the open run");
    run.commit(w.at(), |_| Ok(night(true)))
        .expect("the same run commits");
    home.assert_after("the end");
    home.assert_dreamt("the end");
}

/// A copy of the fixture's run under an older id, in doubt.
pub fn older_run(home: &Home, memory: bool) -> svapna_store::RunId {
    let id = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
    let run = svapna_store::RunId::parse(id).expect("a run id");
    assert!(run.as_str() < home.run().as_str(), "older");
    let base = home.lab.mem.commit;
    let file = |name: &str, text: String| home.write(&format!("runs/{id}/{name}"), text);
    file("meta.json", meta_text(&run, "schedule", T0));
    file("observations.jsonl", answer_line("o1", "o1"));
    file("debates.jsonl", answer_line("d1", "d1"));
    file("note.json", note_text(&run));
    file("result.json", result_text(&run, base, memory));
    run
}

#[test]
fn t35_build_sees_what_the_user_did() {
    for restart in [false, true] {
        let what = format!("restart: {restart}");
        let home = Home::begun("user-between");
        let mut w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        let (candidates, pending) = (ItemStore::Candidates, ItemStore::Pending);
        w.change(By::User, |_| {
            vec![
                remove_item(pending, svapna_memory::Scope::User, W2),
                remove_item(candidates, pa(), C2),
                score_set("user", K3, 60_000),
                waiting(pa(), "w0000009"),
            ]
        })
        .expect(&what);
        if restart {
            drop(run);
            drop(w);
            w = home.open();
        } else {
            drop(run);
        }
        let run = w.begin(Trigger::Now).expect("begin");
        run.commit(w.at(), |state| {
            assert!(
                !state.pending.contains_key(&svapna_memory::Scope::User),
                "{what}"
            );
            assert!(
                !state.candidates[&pa()].contains_key(&node_id(C2)),
                "{what}"
            );
            assert_eq!(
                state.ledger.nodes[&node_id(K3)].score,
                Some(60_000),
                "{what}"
            );
            assert!(
                state.pending[&pa()].contains_key(&node_id("w0000009")),
                "{what}"
            );
            Ok(night(true))
        })
        .expect(&what);
        let mut want = after_files(home.run(), T0);
        let user = format!(
            "{{\"kind\":\"scoreSet\",\"node\":\"{K3}\",\"value\":60000,\"day\":\"{TODAY}\"}}"
        );
        let user = line(&format!("scoreSet:{K3}:user"), T0, "user", &user);
        let night = night_lines(home.run().as_str(), T0);
        want.insert("ledger.jsonl".to_owned(), seed_lines() + &user + &night);
        let a = crate::nodes::PA;
        want.insert(format!("candidates/{a}.json"), items_text(&[C5]));
        want.insert(format!("pending/{a}.json"), items_text(&["w0000009"]));
        want.insert("pending/user.json".to_owned(), items_text(&[W3]));
        assert_eq!(home.files(), want, "{what}");
        assert_eq!(
            w.read().expect("read").ledger.nodes[&node_id(K3)].score,
            Some(59_875)
        );
    }
}

#[test]
fn t36_the_user_edits_memory_before_the_commit() {
    for memory in [true, false] {
        let point = if memory {
            "placed runs/R/result.json"
        } else {
            "checked"
        };
        for (row, at) in [("a", None), ("b", Some("built")), ("c", Some(point))] {
            let what = format!("{row}, memory: {memory}");
            let home = Home::begun("stale");
            let w = home.open();
            let run = w.begin(Trigger::Now).expect("begin");
            let base = w.at();
            let edit: Arc<Mutex<Option<svapna_memory::CommitId>>> = Arc::default();
            let mem = Arc::clone(&w.mem);
            let to = Arc::clone(&edit);
            let act = move || {
                to.lock().expect("edit").get_or_insert_with(|| {
                    let inputs = svapna_memory::WriteInputs::default();
                    let (user, action) = (svapna_memory::Actor::User, svapna_memory::Action::Edit);
                    mem.write(&one("the user's"), base, &inputs, user, action)
                        .expect("the edit")
                });
            };
            match at {
                None => act(),
                Some(at) => w.seam.on(at, act),
            }
            w.seam.take();
            let got = run.commit(base, |_| Ok(night(memory)));
            let edit = edit.lock().expect("edit").expect("the edit was made");
            match memory_error(&what, got) {
                MemoryError::StaleBase { live } => assert_eq!(live, edit, "{what}"),
                other => panic!("{what}: {other:?}"),
            }
            assert_eq!(home.lab.live(), edit, "{what}");
            home.assert_before(&what);
            assert_paid(&what, &run);
            assert_eq!(w.status(), Status::Ready, "{what}");
            w.seam.calm();
            let done = run.commit(edit, |_| Ok(night(memory)));
            assert_eq!(done.expect(&what), Committed::Applied);
            home.assert_after(&what);
            if memory {
                home.assert_dreamt_on(&what, home.lab.live(), edit);
            } else {
                assert_eq!(home.lab.live(), edit, "{what}");
            }
        }
    }
}

/// Fails unless the refused run was put back in order and everything is as before it.
fn assert_put_back(what: &str, home: &Home, w: &World, run: &svapna_dream::Run) {
    let log = w.seam.changes();
    let at = |what: &str| log.iter().position(|line| line == what);
    if at("placed runs/R/result.json").is_some() {
        let (result, note) = (
            at("deleted runs/R/result.json"),
            at("deleted runs/R/note.json"),
        );
        assert!(result.is_some() && result < note, "{what}: {log:?}");
    }
    let written = |line: &String| {
        let own = [
            "append ",
            "write candidates",
            "write pending",
            "delete candidates",
            "delete pending",
        ];
        own.iter().any(|start| line.starts_with(start)) || line.ends_with("applied")
    };
    assert!(!log.iter().any(written), "{what}: {log:?}");
    home.assert_before(what);
    assert_paid(what, run);
    assert_eq!(w.status(), Status::Ready, "{what}");
    assert!(!w.mem.has_pending(), "{what}");
}

/// One refused commit; `cause` makes it fail and `cure` takes that away.
fn assert_refused(
    what: &str,
    memory: bool,
    cause: impl FnOnce(&Home, &World),
    is_right: impl FnOnce(&Home, DreamError),
    cure: impl FnOnce(&Home, &World),
) {
    let home = Home::begun("memory-refuses");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    w.seam.take();
    cause(&home, &w);
    let got = run.commit(w.at(), |_| Ok(night(memory))).expect_err(what);
    is_right(&home, got);
    assert_put_back(what, &home, &w, &run);
    w.seam.calm();
    cure(&home, &w);
    w.change(By::User, |_| vec![watermark(CH1, 10)])
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    let done = run.commit(w.at(), |_| Ok(night(memory)));
    assert_eq!(
        done.unwrap_or_else(|e| panic!("{what}, again: {e}")),
        Committed::Applied
    );
    home.assert_after(what);
}

fn git_error(what: &str) -> impl FnOnce(&Home, DreamError) {
    move |home, got| {
        let got = memory_error::<()>(what, Err(got));
        assert!(matches!(got, MemoryError::Git(..)), "{what}: {got:?}");
        home.assert_untouched(what);
    }
}

#[test]
fn t37_a_a_problem_in_the_nodes() {
    let path = format!("projects/{}/nodes/{NEW}.md", crate::nodes::PA);
    let found = vec![problem("NODE", &path), problem("LINK", "user/root.md")];
    let want = found.clone();
    assert_refused(
        "a",
        true,
        move |_, w| w.hook.find(found),
        move |home, got| {
            match memory_error::<()>("a", Err(got)) {
                MemoryError::CheckFailed { problems } => assert_eq!(problems, want),
                other => panic!("a: {other:?}"),
            }
            home.assert_untouched("a");
        },
        |_, w| w.hook.find(Vec::new()),
    );
}

#[test]
fn t37_b_c_held_and_unavailable_meanwhile() {
    assert_refused(
        "b",
        true,
        |home, w| {
            let outside = home.lab.outside();
            let live = home.lab.live_file();
            w.seam
                .on("checked", move || put(&live, format!("{outside}\n")));
        },
        |home, got| match memory_error::<()>("b", Err(got)) {
            MemoryError::Held { live, last } => {
                let want = (LiveRef::At(home.lab.live()), Some(home.lab.mem.commit));
                assert_eq!((live, last), want);
            }
            other => panic!("b: {other:?}"),
        },
        |home, w| {
            w.put_back();
            home.assert_untouched("b");
        },
    );
    assert_refused(
        "c",
        true,
        |home, w| {
            let planted = home.lab.planted();
            w.seam.on("checked", move || put(&planted, "x"));
        },
        |_, got| {
            let got = memory_error::<()>("c", Err(got));
            assert!(matches!(got, MemoryError::Unavailable { .. }), "c: {got:?}");
        },
        |home, w| {
            std::fs::remove_file(home.lab.planted()).expect("the plant");
            assert_eq!(w.mem.recheck(None).state, StateName::Ok);
            home.assert_untouched("c");
        },
    );
}

type Right = fn(&MemoryError) -> bool;

#[test]
fn t37_d_changes_memory_does_not_take() {
    let home = Home::begun("bad-edits");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let same = user_root();
    let rows: [(&str, Vec<svapna_memory::Change>, Right); 3] = [
        ("noChange", vec![set("user/root.md", same)], |e| {
            matches!(e, MemoryError::NoChange)
        }),
        ("notFound", vec![gone("user/nodes/99999999.md")], |e| {
            matches!(e, MemoryError::NotFound { .. })
        }),
        ("notCanonical", vec![set(ADDED, "no node\n")], |e| {
            matches!(e, MemoryError::NotCanonical { .. })
        }),
    ];
    for (what, changes, is_right) in rows {
        w.seam.take();
        let build = Night {
            memory: Some(edits(changes)),
            ..night(false)
        };
        let got = memory_error(what, run.commit(w.at(), |_| Ok(build)));
        assert!(is_right(&got), "{what}: {got:?}");
        assert_put_back(what, &home, &w, &run);
        home.assert_untouched(what);
    }
    run.commit(w.at(), |_| Ok(night(true)))
        .expect("a better build");
    home.assert_after("d");
    home.assert_dreamt("d");
}

#[test]
fn t37_e_git_fails_before_the_move() {
    let blocked: Arc<Mutex<Option<std::path::PathBuf>>> = Arc::default();
    let to = Arc::clone(&blocked);
    assert_refused(
        "e",
        true,
        move |home, _| {
            // A file where git needs a folder for the new node's blob.
            let bytes = night_edits().into_iter().find_map(|edit| match edit {
                svapna_memory::Change::Put { path, bytes } if path.as_str().contains(NEW) => {
                    Some(bytes)
                }
                _ => None,
            });
            let id = object_id("blob", &bytes.expect("the node"));
            let folder = home.lab.loose(id).parent().expect("a folder").to_path_buf();
            assert!(!folder.exists(), "the fixture has no object there");
            put(&folder, "in the way");
            *to.lock().expect("blocked") = Some(folder);
        },
        |home, got| {
            let got = memory_error::<()>("e", Err(got));
            let planted = matches!(got, MemoryError::Git(..) | MemoryError::Unavailable { .. });
            assert!(planted, "e: {got:?}");
            home.assert_untouched("e");
        },
        move |_, w| {
            let folder = blocked.lock().expect("blocked").take().expect("the plant");
            std::fs::remove_file(folder).expect("the plant");
            let _ = w.mem.recheck(None);
        },
    );
}

#[test]
fn t37_f_g_the_last_steps_of_memorys_write() {
    let frozen: Arc<Mutex<Option<Frozen>>> = Arc::default();
    let held = Arc::clone(&frozen);
    assert_refused(
        "f",
        true,
        move |home, w| {
            let objects = Frozen::new(&home.lab);
            *held.lock().expect("frozen") = Some(objects.clone());
            w.seam.on("memory ReadBack", move || objects.take());
        },
        |home, got| {
            let got = memory_error::<()>("f", Err(got));
            assert!(matches!(got, MemoryError::Io { .. }), "f: {got:?}");
            home.assert_untouched("f");
        },
        move |_, _| {
            frozen
                .lock()
                .expect("frozen")
                .take()
                .expect("held")
                .release();
        },
    );
    assert_refused(
        "g",
        true,
        |home, w| {
            let lock = home.lab.live_file().with_extension("lock");
            w.seam.on("memory PendingRecorded", move || put(&lock, ""));
        },
        git_error("g"),
        |home, _| {
            // Memory deletes a lock that git left behind by itself.
            let _ = std::fs::remove_file(home.lab.live_file().with_extension("lock"));
        },
    );
}

#[test]
fn t37_h_t73_d_no_result_was_written() {
    for (what, line) in [
        ("h", "write runs/R/result.json"),
        ("73 d", "rename runs/R/result.json"),
    ] {
        assert_refused(
            what,
            false,
            |_, w| w.seam.refuse(line),
            |home, got| {
                assert_io::<()>(what, Err(got), &home.file("runs/R/result.json"));
                home.assert_untouched(what);
            },
            |_, _| {},
        );
    }
}

#[test]
fn t73_a_result_that_is_there_counts() {
    for more in [false, true] {
        let what = if more { "b" } else { "a" };
        let home = Home::begun("reported");
        let w = home.open();
        w.seam.fault("rename runs/R/result.json", || {
            Fault::Report(crate::lab::full())
        });
        if more {
            w.seam.refuse("append ledger.jsonl");
        }
        w.seam.take();
        let (run, done) = w.commit_night(false);
        if more {
            assert_unapplied(what, done, Some(home.run()));
            assert_eq!(
                w.status(),
                Status::InDoubt {
                    run: Some(home.run().clone())
                },
                "b"
            );
            w.seam.calm();
            w.change(By::User, |_| Vec::new()).expect("b");
        } else {
            assert_eq!(done.expect("a"), Committed::Applied);
        }
        let log = plain(&w.seam.changes());
        let at = |what: &str| log.iter().position(|line| line == what);
        assert!(
            at("placed runs/R/applied") < at("delete runs/R/result.json"),
            "{what}: {log:?}"
        );
        home.assert_after(what);
        assert_ended(what, run.stored(Trace::Debates, "d1"));
    }
}

#[test]
fn t39_a_nothing_to_do() {
    let home = Home::begun("nothing");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let done = run
        .commit(w.at(), |_| Ok(Night::default()))
        .expect("commit");
    assert_eq!(done, Committed::Empty);
    assert_eq!(home.files(), before_files());
    home.assert_untouched("a");
    let files = home.run_files(home.run());
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    assert_eq!(names, OPEN, "no result, no note, no `applied`");
    let want = dropped_text(home.run(), T0, T0, "empty");
    assert_eq!(files["meta.json"], want);
    let runs = w.runs().expect("runs");
    assert_eq!(runs.len(), 1);
    assert_eq!((&runs[0].run, runs[0].end), (home.run(), RunEnd::Empty));
    assert_eq!(w.note(home.run()).expect("note"), None);
    assert_ended("a", run.commit(w.at(), |_| panic!("`build` was called")));
    drop(run);
    assert!(!w.begin(Trigger::Now).expect("begin").resumed());
}

#[test]
fn t39_b_only_a_note() {
    let home = Home::begun("only-a-note");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let base = w.at();
    let only_note = || Night {
        note: Some(note()),
        ..Night::default()
    };
    let edit = w.user_edit("before the note");
    let got = memory_error("stale", run.commit(base, |_| Ok(only_note())));
    assert!(
        matches!(got, MemoryError::StaleBase { live } if live == edit),
        "{got:?}"
    );
    home.assert_before("stale");

    let seen = Arc::new(Mutex::new(String::new()));
    let (to, path) = (Arc::clone(&seen), home.file("runs/R/result.json"));
    w.seam.on("placed runs/R/result.json", move || {
        *to.lock().expect("seen") = std::fs::read_to_string(&path).expect("result.json");
    });
    let before = home.files();
    let done = run.commit(edit, |_| Ok(only_note())).expect("commit");
    assert_eq!(done, Committed::Applied);
    let want = result_of(home.run(), edit, false, T0, &[]);
    assert_eq!(*seen.lock().expect("seen"), want);
    assert_eq!(home.files(), before);
    assert_eq!(home.lab.live(), edit);
    assert_eq!(w.note(home.run()).expect("note"), Some(note()));
    assert_eq!(w.runs().expect("runs")[0].end, RunEnd::Applied);
}

type MakeNight = fn() -> Night;

#[test]
fn t39_c_d_e_one_thing_is_enough() {
    let rows: [(&str, MakeNight); 3] = [
        ("c", || only(vec![watermark(CH1, 11)])),
        ("d", || {
            only(vec![watermark(CH1, 10), score_set("seed", K3, 5)])
        }),
        ("e", || Night {
            memory: Some(edits(night_edits())),
            ..Night::default()
        }),
    ];
    for (row, build) in rows {
        let home = Home::begun("one-thing");
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        let done = run.commit(w.at(), |_| Ok(build())).expect(row);
        assert_eq!(done, Committed::Applied, "{row}");
        assert_eq!(w.runs().expect("runs")[0].end, RunEnd::Applied, "{row}");
        assert_eq!(w.note(home.run()).expect("note"), None, "{row}");
        assert!(!home.has("runs/R/note.json"), "{row}");
        let mut want = before_files();
        if row == "c" {
            let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH1}\",\"seq\":11}}");
            let by = home.run().as_str();
            let added = line(&format!("watermark:{CH1}:11"), T0, by, &mark);
            want.get_mut("ledger.jsonl")
                .expect("the ledger")
                .push_str(&added);
        }
        assert_eq!(home.files(), want, "{row}");
        if row == "e" {
            home.assert_dreamt(row);
        } else {
            home.assert_untouched(row);
        }
    }
}

#[test]
fn t39_an_older_note_does_not_stay() {
    let home = Home::begun("old-note");
    home.write("runs/R/note.json", note_text(home.run()));
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    run.commit(w.at(), |_| Ok(only(vec![watermark(CH1, 11)])))
        .expect("commit");
    assert_eq!(
        w.note(home.run()).expect("note"),
        None,
        "a cut commit's note isn't this one's"
    );
}

#[test]
fn t40_reads_never_wait_and_changes_do() {
    let points = [
        "built",
        "placed runs/R/note.json",
        "placed runs/R/result.json",
        "memory RefMoved",
        "appended ledger.jsonl",
        "placed candidates/PA.json",
        "placed pending/user.json",
        "placed runs/R/applied",
        "published",
        "placed ledger.snapshot.json",
    ];
    for point in points {
        let home = Home::begun("reads-go-on");
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        let old = w.read().expect("read");
        let copy = (*old).clone();
        let gate = w.seam.gate(point);
        let base = w.at();
        std::thread::scope(|s| {
            let commit = s.spawn(|| run.commit(base, |_| Ok(night(true))));
            gate.wait();
            let after = ["published", "placed ledger.snapshot.json"].contains(&point);
            let now = w.read().expect("a read while the commit is held");
            assert_eq!(now != old, after, "{point}");
            if after {
                assert_eq!(now.candidates[&pa()].len(), 2, "{point}");
                assert_eq!(now.ledger.watermarks[&chat(CH1)], 25, "{point}");
            }
            let change = s.spawn(|| {
                w.change(By::User, |state| {
                    assert!(
                        state.candidates[&pa()].contains_key(&node_id(C5)),
                        "{point}"
                    );
                    vec![remove_item(ItemStore::Candidates, pa(), C5)]
                })
            });
            for _ in 0..100 {
                std::thread::yield_now();
            }
            assert!(!change.is_finished(), "{point}: a change waits");
            gate.open();
            assert_eq!(
                commit.join().expect("join").expect(point),
                Committed::Applied
            );
            change.join().expect("join").expect(point);
        });
        assert_eq!(*old, copy, "{point}: a copy never changes");
        let mut want = after_files(home.run(), T0);
        want.insert(
            format!("candidates/{}.json", crate::nodes::PA),
            items_text(&[C2]),
        );
        assert_eq!(home.files(), want, "{point}");
    }
}

#[test]
fn t41_a_three_threads_never_lock_each_other_out() {
    let home = Home::seeded("no-deadlock");
    let w = home.open();
    let rounds = 12;
    let applied = AtomicUsize::new(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            for n in 0..rounds {
                let run = w.begin(Trigger::Now).expect("begin");
                let build = Night {
                    changes: vec![watermark(CH3, n + 1)],
                    memory: (n % 2 == 0).then(|| edits(vec![benched(&format!("d{n:07}"))])),
                    note: None,
                };
                let build = &Mutex::new(Some(build));
                loop {
                    let night = |_: &svapna_dream::State| {
                        let night = build.lock().expect("build").take();
                        Ok(night.unwrap_or_else(|| only(vec![watermark(CH3, n + 1)])))
                    };
                    match run.commit(w.at(), night) {
                        Ok(_) => break,
                        Err(DreamError::Memory(MemoryError::StaleBase { .. })) => {}
                        Err(other) => panic!("round {n}: {other}"),
                    }
                }
                applied.fetch_add(1, Ordering::SeqCst);
            }
        });
        s.spawn(|| {
            for n in 0..rounds * 8 {
                w.change(By::User, |_| vec![watermark(CH2, n + 1)])
                    .expect("change");
            }
        });
        s.spawn(|| {
            for n in 0..rounds {
                let inputs = svapna_memory::WriteInputs::default();
                let (user, action) = (svapna_memory::Actor::User, svapna_memory::Action::Edit);
                match w
                    .mem
                    .write(&three(&format!("user {n}")), w.at(), &inputs, user, action)
                {
                    Ok(at) => drop(w.reader.read_tree(at, far()).expect("a read")),
                    Err(MemoryError::StaleBase { .. }) => {}
                    Err(other) => panic!("write {n}: {other:?}"),
                }
            }
        });
    });
    let state = w.read().expect("read");
    let marks = &state.ledger.watermarks;
    assert_eq!((marks[&chat(CH3)], marks[&chat(CH2)]), (rounds, rounds * 8));
    assert_eq!(applied.load(Ordering::SeqCst) as u64, rounds);
    assert_eq!(
        home.text("ledger.jsonl").lines().count() as u64,
        2 + rounds * 9
    );
}

#[test]
fn t41_b_an_outside_commit_found_inside_the_write() {
    let home = Home::begun("listener");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let outside = home.lab.outside();
    let live = home.lab.live_file();
    w.seam.on("placed runs/R/result.json", move || {
        put(&live, format!("{outside}\n"));
    });
    let got = memory_error("b", run.commit(w.at(), |_| Ok(night(true))));
    assert!(matches!(got, MemoryError::Held { .. }), "{got:?}");
    home.assert_before("b");
    assert_paid("b", &run);
}

#[test]
fn t41_c_the_user_writes_while_recovery_is_held() {
    let home = Home::begun("recovery-held");
    let w = home.open();
    let w = {
        w.seam.refuse("append ledger.jsonl");
        let (_run, done) = w.commit_night(true);
        assert_unapplied("a fault", done, Some(home.run()));
        w.seam.calm();
        w
    };
    let dream = w.at();
    let gate = w.seam.gate("decided");
    std::thread::scope(|s| {
        let recover = s.spawn(|| w.recover());
        gate.wait();
        let edit = w.user_edit("while recovery is held");
        assert_eq!(home.lab.live(), edit);
        assert!(!recover.is_finished());
        gate.open();
        let run = home.run().clone();
        assert_eq!(
            recover.join().expect("join").expect("recover"),
            Recovery::Applied { run }
        );
        home.assert_dreamt_on("the dream's", dream, home.lab.mem.commit);
    });
    home.assert_after("c");
}

#[test]
fn t43_the_other_door() {
    let home = Home::begun("other-door");
    let w = home.open();
    let before = w.read().expect("read");
    let runs = home.run_files(home.run());
    w.change(By::Svapna, |state| {
        assert_eq!(state, &*before);
        vec![
            score("svapna", K3, 5),
            candidate(pb(), C5),
            remove_item(ItemStore::Pending, pa(), W1),
        ]
    })
    .expect("svapna");
    let event = format!("{{\"kind\":\"score\",\"node\":\"{K3}\",\"delta\":5,\"day\":\"{TODAY}\"}}");
    let mut want = before_files();
    let added = line(&format!("score:{K3}:svapna"), T0, "svapna", &event);
    want.insert("ledger.jsonl".to_owned(), seed_lines() + &added);
    want.insert(
        format!("candidates/{}.json", crate::nodes::PB),
        items_text(&[C3, C5]),
    );
    want.remove(&format!("pending/{}.json", crate::nodes::PA));
    assert_eq!(home.files(), want);
    assert_eq!(home.run_files(home.run()), runs, "no run changed");
    home.assert_untouched("no memory commit");

    let now = home.snap();
    w.change(By::User, |_| Vec::new()).expect("an empty list");
    w.change(By::User, |_| {
        vec![score("svapna", K3, 9), candidate(pb(), C5)]
    })
    .expect("known");
    assert_eq!(home.snap(), now, "nothing new changes no byte");

    std::thread::scope(|s| {
        for half in 0..2 {
            let w = &w;
            s.spawn(move || {
                for n in 0..50 {
                    let id = format!("d{:07}", half * 50 + n);
                    w.change(By::User, |_| vec![candidate(pa(), &id)])
                        .expect("one item");
                }
            });
        }
    });
    assert_eq!(w.read().expect("read").candidates[&pa()].len(), 102);

    home.lab.moved();
    w.reader.check_live(far()).expect("a look");
    assert_eq!(w.mem.status().state, StateName::Held);
    w.change(By::User, |_| vec![watermark(CH2, 1)])
        .expect("while memory is held");
    drop(w);
    let w = home.open_no_git();
    assert_eq!(w.mem.status().state, StateName::Unavailable);
    w.change(By::User, |_| vec![watermark(CH2, 2)])
        .expect("while memory is unavailable");
    let state = w.read().expect("read");
    assert_eq!(
        (
            state.ledger.watermarks[&chat(CH2)],
            state.candidates[&pa()].len()
        ),
        (2, 102)
    );
}

#[test]
fn t42_an_ended_run_does_nothing_more() {
    let home = Home::begun("ended");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    run.drop_run(EndReason::Cancelled).expect("drop");
    let before = home.snap();
    assert_ended("append", run.append(Trace::Debates, "x", &[], answer("x")));
    assert_ended("stored", run.stored(Trace::Debates, "d1"));
    assert_ended(
        "commit",
        run.commit(w.at(), |_| panic!("`build` was called")),
    );
    assert_ended("drop", run.drop_run(EndReason::Empty));
    assert_eq!(home.snap(), before);
    let list: Vec<Change> = Vec::new();
    w.change(By::User, |_| list).expect("the rest works");
}
