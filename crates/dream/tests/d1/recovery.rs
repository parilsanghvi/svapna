//! What recovery makes of memory's history, and of several runs (T-D1-54 to 60, 74).

use svapna_dream::{
    By, Change, Committed, DreamError, ItemStore, Night, Recovery, Status, Trace, Trigger, Wait,
};
use svapna_memory::{
    Change as Edit, CommitId, MemoryError, NodeFile, Scope, StateName, Timestamp, Tombstone,
};

use crate::commit::older_run;
use crate::h::*;
use crate::lab::*;
use crate::nodes::{PA, path};
use crate::own::*;
use crate::tools::accepted;

fn applied(home: &Home) -> Recovery {
    Recovery::Applied {
        run: home.run().clone(),
    }
}

fn reopened(home: &Home) -> Recovery {
    Recovery::Reopened {
        run: home.run().clone(),
    }
}

fn waits(home: &Home, why: Wait) -> Recovery {
    Recovery::Waiting {
        run: Some(home.run().clone()),
        why,
    }
}

#[test]
fn t54_an_applied_run_is_never_applied_again() {
    for lines_gone in [false, true] {
        let what = format!("lines gone: {lines_gone}");
        let home = Home::begun("never-again");
        let w = home.open();
        w.seam.refuse("delete runs/R/result.json");
        let ((run, done), lines) = log_lines(|| w.commit_night(true));
        assert_eq!(done.expect(&what), Committed::Applied);
        let said = lines
            .iter()
            .filter(|line| line.contains("result.json is left"))
            .count();
        assert_eq!(said, 1, "{what}: {lines:?}");
        assert!(home.has("runs/R/result.json"), "{what}");
        w.seam.calm();
        w.change(By::User, |_| {
            vec![
                remove_item(ItemStore::Candidates, pa(), C5),
                remove_item(ItemStore::Pending, Scope::User, W3),
            ]
        })
        .expect(&what);
        drop((run, w));
        if lines_gone {
            home.write("ledger.jsonl", seed_lines());
            std::fs::remove_file(home.file("ledger.snapshot.json")).expect("the snapshot");
        }
        let before = home.files();
        let w = home.open();
        assert_eq!(w.status(), Status::Ready, "{what}");
        assert_eq!(w.recover().expect(&what), Recovery::Nothing, "{what}");
        assert!(!home.has("runs/R/result.json"), "{what}: the leftover goes");
        assert!(!w.begin(Trigger::Now).expect(&what).resumed(), "{what}");
        w.change(By::User, |_| Vec::new()).expect(&what);
        assert_eq!(home.files(), before, "{what}");
    }
}

/// NIGHT-M that memory recorded, and whose files aren't applied.
fn recorded(label: &str) -> (Home, CommitId) {
    let home = Home::begun(label);
    home.cut(&["night-m"], "memory LastRecorded");
    let commit = home.lab.live();
    home.assert_dreamt("the fixture");
    (home, commit)
}

/// A commit on `B0` that doesn't have the dream's; its tombstone for the dream's node is what an acknowledge needs.
fn beside(home: &Home) -> CommitId {
    let gone = NodeFile::parse(
        &path(&format!("projects/{PA}/nodes/{NEW}.md")),
        night_node().as_bytes(),
    )
    .expect("a node");
    let deleted = Timestamp::parse("2026-12-18T10:00:00Z").expect("a time");
    let stone = format!("projects/{PA}/tombstones/{NEW}.toml");
    let text = Tombstone::for_node(&gone, deleted).to_bytes(&path(&stone));
    let text = String::from_utf8(text.expect("a tombstone")).expect("utf-8");
    let puts = vec![
        put_file(OUTSIDE, node("44444444", "beside")),
        put_file(&stone, text),
    ];
    let from = From::At(home.lab.mem.commit);
    home.lab.import(&[NewCommit::new(from, "beside", puts)])[0]
}

#[test]
fn t55_outside_changes_on_a_recorded_dream() {
    for row in ["a", "b", "c", "d", "e", "f"] {
        let (home, dream) = recorded("outside-on-top");
        match row {
            "a" | "b" => drop(home.lab.moved()),
            "f" => std::fs::remove_file(home.lab.live_file()).expect("live"),
            _ => home.lab.set_live(beside(&home)),
        }
        let w = home.open();
        assert_eq!(w.mem.status().state, StateName::Held, "{row}");
        match row {
            "b" | "d" => drop(w.accept()),
            "e" | "f" => w.put_back(),
            _ => {}
        }
        assert_eq!(w.recover().expect(row), applied(&home), "{row}");
        home.assert_after(row);
        let files = home.snap();
        let node = format!("projects/{PA}/nodes/{NEW}.md");
        match row {
            "a" | "c" => {
                let got = memory_error(row, w.begin(Trigger::Now));
                assert!(matches!(got, MemoryError::Held { .. }), "{row}: {got:?}");
                w.accept();
            }
            "d" => assert!(!home.lab.tree(home.lab.live()).contains_key(&node), "{row}"),
            "e" | "f" => assert_eq!(home.lab.live(), dream, "{row}"),
            _ => assert!(home.lab.tree(home.lab.live()).contains_key(&node), "{row}"),
        }
        assert_eq!(w.recover().expect(row), Recovery::Nothing, "{row}");
        drop(w);
        let w = home.open();
        assert_eq!(
            w.recover().expect(row),
            Recovery::Nothing,
            "{row}, a restart"
        );
        assert_eq!(home.snap(), files, "{row}: once");
    }
}

#[test]
fn t55_g_no_state_file() {
    let (home, _) = recorded("no-state-file");
    std::fs::remove_file(home.lab.state_file()).expect("the state file");
    let w = home.open();
    assert_eq!(w.recover().expect("g"), waits(&home, Wait::NoTrustedCommit));
    w.accept();
    assert_eq!(w.recover().expect("g"), reopened(&home));
    home.assert_open_again("g", &w);
}

/// NIGHT-M that moved `live` before memory recorded it, with an outside commit on top.
fn unrecorded(label: &str) -> Home {
    let home = Home::begun(label);
    home.cut(&["night-m"], "memory RefMoved");
    home.assert_dreamt("the fixture");
    home.lab.moved();
    home
}

#[test]
fn t56_a_dream_cut_off_before_memory_recorded_it() {
    for accept in [true, false] {
        let what = if accept { "a" } else { "b" };
        let home = unrecorded("cut-off-dream");
        let w = home.open();
        let before = home.snap();
        assert_eq!(
            w.recover().expect(what),
            waits(&home, Wait::MemoryHeld),
            "{what}"
        );
        assert_eq!(home.snap(), before, "{what}: nothing is removed");
        if accept {
            w.accept();
        } else {
            w.put_back();
            home.assert_untouched(what);
        }
        assert_eq!(w.recover().expect(what), reopened(&home), "{what}");
        home.assert_open_again(what, &w);
        let run = w.begin(Trigger::Now).expect(what);
        if accept {
            // The node came in with the acknowledged tree, so the same files are no change.
            let got = memory_error(what, run.commit(w.at(), |_| Ok(night(true))));
            assert!(matches!(got, MemoryError::NoChange), "{what}: {got:?}");
            assert_paid(what, &run);
        }
        let done = run.commit(w.at(), |_| Ok(night(!accept)));
        assert_eq!(done.expect(what), Committed::Applied);
        home.assert_after(what);
    }
}

/// The message memory writes for this run's commit.
fn dream_message(home: &Home) -> Vec<u8> {
    let probe = home.twin("the-message");
    let w = probe.open();
    let (_run, done) = w.commit_night(true);
    done.expect("the probe");
    probe.lab.message(probe.lab.live()).into_bytes()
}

#[test]
fn t57_a_forged_trailer_is_not_believed() {
    for row in ["a", "b", "c", "d"] {
        let home = Home::begun("forged");
        let message = dream_message(&home);
        home.decide(true);
        let base = home.lab.mem.commit;
        let puts: Vec<_> = night_edits()
            .into_iter()
            .map(|edit| match edit {
                Edit::Put { path, bytes } => put_file(path.as_str(), bytes),
                Edit::Remove { .. } => unreachable!("the night removes nothing"),
            })
            .collect();
        let forged = home
            .lab
            .import(&[NewCommit::new(From::At(base), message, puts)])[0];
        let mut live = forged;
        if row == "c" {
            let tree = home.lab.id_at(forged, "");
            let ack = accepted(&["user"], forged, Some(forged));
            live = home.lab.raw_commit(tree, &[forged], ack.as_bytes());
        }
        home.lab.set_live(live);
        let w = home.open();
        assert_eq!(
            w.recover().expect(row),
            waits(&home, Wait::MemoryHeld),
            "{row}"
        );
        match row {
            "a" => continue,
            "d" => w.put_back(),
            _ => drop(w.accept()),
        }
        assert_eq!(w.recover().expect(row), reopened(&home), "{row}");
        home.assert_open_again(row, &w);
    }
}

#[test]
fn t58_after_start_memory_fresh() {
    for row in ["a", "b", "c"] {
        let home = Home::begun("memory-fresh");
        match row {
            "a" => {
                home.cut(&["night-m"], "memory LastRecorded");
                let tree = home.lab.id_at(home.lab.live(), "");
                home.lab
                    .damage(tree, |bytes| bytes.truncate(bytes.len() / 2));
            }
            "b" => {
                home.decide(true);
                std::fs::remove_file(home.lab.state_file()).expect("the state file");
            }
            _ => home.decide(false),
        }
        let w = if row == "c" {
            home.open_no_git()
        } else {
            home.open()
        };
        let first = w.recover().expect(row);
        if row == "c" {
            assert_eq!(first, applied(&home), "{row}");
            home.assert_after(row);
        } else {
            assert!(
                matches!(first, Recovery::Waiting { .. }),
                "{row}: {first:?}"
            );
        }
        let before = home.snap();
        if row == "c" {
            drop(w);
            let mem = home.open();
            put(&home.lab.planted(), "x");
            let _ = mem.mem.recheck(None);
            mem.mem.start_fresh().expect(row);
            assert_eq!(home.snap(), before, "{row}: no file of dreams moves");
            assert_eq!(mem.recover().expect(row), Recovery::Nothing, "{row}");
            continue;
        }
        w.mem.start_fresh().expect(row);
        assert_eq!(home.snap(), before, "{row}: no file of dreams moves");
        assert_eq!(w.recover().expect(row), reopened(&home), "{row}");
        home.assert_open_again(row, &w);
        let run = w.begin(Trigger::Now).expect(row);
        let build = Night {
            memory: Some(edits(vec![
                set(&format!("projects/{PA}/nodes/{NEW}.md"), night_node()),
                set(
                    &format!("projects/{PA}/root.md"),
                    links(crate::nodes::ROOT_PROJECT, &[NEW]),
                ),
            ])),
            ..night(false)
        };
        let done = run
            .commit(w.at(), |_| Ok(build))
            .unwrap_or_else(|e| panic!("{row}: {e}"));
        assert_eq!(done, Committed::Applied, "{row}");
        home.assert_after(row);
        let node = format!("projects/{PA}/nodes/{NEW}.md");
        assert!(home.lab.tree(home.lab.live()).contains_key(&node), "{row}");
    }
}

/// A commit on svapna's own line that can't be judged, above `parent`.
fn odd(home: &Home, row: &str, parent: CommitId) -> CommitId {
    let tree = home.lab.id_at(parent, "");
    let message =
        b"svapna memory: edit\n\nSvapna-Actor: user\nSvapna-Action: edit\nSvapna-Project: user\n";
    match row {
        "a" => home.lab.raw_commit(tree, &[parent], b"hello\n"),
        "b" => home
            .lab
            .raw_commit(tree, &[parent, home.lab.mem.commit], message),
        _ => {
            let bad = home.lab.raw_commit(tree, &[parent], b"to be damaged\n");
            let top = home.lab.raw_commit(tree, &[bad], message);
            home.lab.put_in_place_of(bad.0, home.lab.mem.commit.0);
            top
        }
    }
}

#[test]
fn t74_a_commit_that_cannot_be_judged() {
    for (row, dreamt) in [
        ("a", false),
        ("a", true),
        ("b", false),
        ("b", true),
        ("c", false),
        ("c", true),
    ] {
        let what = format!("{row}, with the dream's commit: {dreamt}");
        let home = Home::begun("odd-line");
        let mut top = home.lab.mem.commit;
        if dreamt {
            home.cut(&["night-m"], "memory LastRecorded");
            top = home.lab.live();
        } else {
            home.decide(true);
        }
        top = odd(&home, row, top);
        home.lab.set_live(top);
        home.lab.record(Some(top), None);

        let held = home.twin("odd-line-held");
        let lost = home.twin("odd-line-lost");

        let w = home.open();
        let status = w.mem.status();
        assert_eq!(
            (status.state, status.last),
            (StateName::Ok, Some(top)),
            "{what}: {status:?}"
        );
        let (found, lines) = log_lines(|| w.recover());
        assert_eq!(
            found.unwrap_or_else(|e| panic!("{what}: {e}")),
            reopened(&home),
            "{what}"
        );
        let said = lines
            .iter()
            .filter(|line| line.contains("counts as not happened"))
            .count();
        assert_eq!(said, 1, "{what}: {lines:?}");
        w.change(By::User, |_| {
            vec![remove_item(ItemStore::Pending, Scope::User, W2)]
        })
        .unwrap_or_else(|e| panic!("{what}: {e}"));
        let run = w
            .begin(Trigger::Now)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_paid(&what, &run);
        let node = format!("projects/{PA}/nodes/{NEW}.md");
        let done = run.commit(w.at(), |_| {
            let tree = w.reader.read_tree(w.at(), far())?;
            let there = tree.files.keys().any(|path| path.as_str() == node);
            assert_eq!(there, dreamt, "{what}: live memory");
            Ok(night(!there))
        });
        assert_eq!(
            done.unwrap_or_else(|e| panic!("{what}: {e}")),
            Committed::Applied,
            "{what}"
        );
        let mut want = after_files(home.run(), T0);
        want.insert("pending/user.json".to_owned(), items_text(&[W3]));
        assert_eq!(home.files(), want, "{what}: each event once");
        assert!(home.lab.tree(home.lab.live()).contains_key(&node), "{what}");

        let outside = held
            .lab
            .raw_commit(held.lab.id_at(top, ""), &[top], b"outside\n");
        held.lab.set_live(outside);
        std::fs::remove_file(lost.lab.state_file()).expect("the state file");
        for (what, home) in [("held", &held), ("no trusted commit", &lost)] {
            let w = home.open();
            let before = home.snap();
            let found = w.recover().unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(
                matches!(found, Recovery::Waiting { .. }),
                "{row}, {what}: {found:?}"
            );
            assert_eq!(home.snap(), before, "{row}, {what}: nothing is removed");
        }
    }
}

#[test]
fn t74_the_dreams_commit_above_the_odd_one() {
    let home = Home::begun("odd-below");
    let base = home.lab.mem.commit;
    let below = odd(&home, "a", base);
    home.lab.set_live(below);
    home.lab.record(Some(below), None);
    home.cut(&["night-m"], "memory LastRecorded");
    let w = home.open();
    assert_eq!(w.recover().expect("recover"), applied(&home));
    home.assert_after("the walk finds it first");
}

#[test]
fn t59_a_memory_comes_back_by_itself() {
    let home = Home::begun("comes-back");
    home.decide(true);
    home.lab.moved();
    let w = home.open();
    assert_eq!(w.recover().expect("a"), waits(&home, Wait::MemoryHeld));
    let before = home.snap();
    w.seam.take();
    w.put_back();
    assert_eq!(home.snap(), before, "no listener does any work");
    w.seam.assert_still("no listener does any work");
    w.change(By::User, |_| vec![watermark(CH2, 1)]).expect("a");
    home.assert_open_again_but_for(&w);
}

impl Home {
    /// The run is open again, and the user's one event is the only new thing.
    fn assert_open_again_but_for(&self, w: &World) {
        assert_eq!(w.read().expect("read").ledger.watermarks[&chat(CH2)], 1);
        assert_eq!(self.text("ledger.jsonl").lines().count(), 3);
        assert_paid("settled first", &w.begin(Trigger::Now).expect("begin"));
        assert!(!self.has("runs/R/result.json"));
    }
}

#[test]
fn t59_b_later_writes_of_the_users() {
    let (home, _) = recorded("later-writes");
    let w = home.open();
    let edits: Vec<_> = (0..3).map(|n| w.user_edit(&format!("edit {n}"))).collect();
    assert_eq!(w.recover().expect("b"), applied(&home));
    home.assert_after("b");
    assert_eq!(home.lab.live(), edits[2], "the user's writes stay");
}

#[test]
fn t59_c_recovery_waits_for_memorys_start() {
    let home = Home::begun("half-started");
    home.cut(&["night-m"], "memory PendingRecorded");
    let gate = Gate::default();
    let hook = std::sync::Arc::<Hook>::default();
    let at = gate.clone();
    hook.during(move |_, _| at.pass());
    let w = home.starting(|opening| opening.hook(&hook));
    std::thread::scope(|s| {
        let recover = s.spawn(|| w.recover());
        gate.wait();
        for _ in 0..200 {
            std::thread::yield_now();
        }
        assert!(!recover.is_finished(), "it waits for memory's repair");
        home.assert_untouched("the repair is held");
        gate.open();
        assert_eq!(recover.join().expect("join").expect("c"), applied(&home));
    });
    home.assert_dreamt("c");
    home.assert_after("c");
}

/// The older run's id, as [`older_run`] gives it.
fn two_runs(label: &str) -> Home {
    Home::begun(label)
}

/// The older run without its outcome: open.
fn older_open(home: &Home) -> svapna_store::RunId {
    let run = older_run(home, false);
    for name in ["result.json", "note.json"] {
        std::fs::remove_file(home.file(&format!("runs/{run}/{name}"))).expect("a file");
    }
    run
}

#[test]
fn t60_a_two_open_runs() {
    let home = two_runs("two-open");
    let older = older_open(&home);
    let w = home.open();
    assert_eq!(w.recover().expect("a"), Recovery::Nothing);
    let files = home.run_files(&older);
    let run = w.begin(Trigger::Now).expect("a");
    assert_eq!(
        (run.id(), run.resumed()),
        (home.run(), true),
        "the newer one"
    );
    run.commit(w.at(), |_| Ok(night(false))).expect("a");
    assert_eq!(
        home.run_files(&older),
        files,
        "the older one waits, untouched"
    );
    drop(run);
    let run = w.begin(Trigger::Now).expect("a");
    assert_eq!(
        (run.id(), run.resumed()),
        (&older, true),
        "then the older one"
    );
    assert_paid("a", &run);
}

#[test]
fn t60_b_d_an_older_run_in_doubt() {
    let home = two_runs("older-in-doubt");
    let older = older_run(&home, false);
    let w = home.open();
    assert_eq!(
        w.recover().expect("b"),
        Recovery::Applied { run: older.clone() }
    );
    assert_eq!(home.files(), after_files(&older, T0), "b");
    let run = w.begin(Trigger::Now).expect("b");
    assert_eq!((run.id(), run.resumed()), (home.run(), true), "b");
    assert_paid("b", &run);

    let home = two_runs("older-waits");
    let older = older_run(&home, true);
    home.lab.moved();
    let w = home.open();
    let run = Some(older.clone());
    let why = Wait::MemoryHeld;
    let before = home.snap();
    assert_eq!(w.recover().expect("d"), Recovery::Waiting { run, why });
    assert_unapplied("d", w.begin(Trigger::Now), Some(&older));
    assert_eq!(home.snap(), before, "d");
}

/// A result whose one change puts `c0000007` with these words.
fn putting(run: &svapna_store::RunId, base: CommitId, words: &str) -> String {
    let item = format!("{{\"chats\":[],\"id\":\"c0000007\",\"text\":\"{words}\"}}");
    let put = format!(
        "{{\"op\":\"put\",\"store\":\"candidates\",\"scope\":\"user\",\"id\":\"c0000007\",\"item\":{item}}}"
    );
    result_of(run, base, false, T0, &[put])
}

#[test]
fn t60_c_e_two_runs_in_doubt() {
    let home = two_runs("both-happened");
    let older = older_run(&home, false);
    let base = home.lab.mem.commit;
    home.write(
        &format!("runs/{older}/result.json"),
        putting(&older, base, "X"),
    );
    home.write("runs/R/result.json", putting(home.run(), base, "Y"));
    let w = home.open();
    assert_eq!(
        w.status(),
        Status::InDoubt {
            run: Some(older.clone())
        },
        "c: the oldest"
    );
    assert_eq!(w.recover().expect("c"), applied(&home));
    let state = w.read().expect("c");
    let item = &state.candidates[&Scope::User][&node_id("c0000007")];
    assert_eq!(item["text"], "Y", "c: oldest first");
    assert_eq!(w.runs().expect("c").len(), 2);

    let home = two_runs("neither-happened");
    let older = older_run(&home, true);
    home.decide(true);
    let w = home.open();
    assert_eq!(w.recover().expect("e"), reopened(&home));
    assert_eq!(home.files(), before_files(), "e");
    let files = home.run_files(&older);
    assert_eq!(
        files["observations.jsonl"],
        answer_line("o1", "o1"),
        "e: no answer is lost"
    );
    assert!(
        !files.contains_key("result.json") && !files.contains_key("applied"),
        "e"
    );
    let run = w.begin(Trigger::Now).expect("e");
    assert_eq!(run.id(), home.run(), "e");
    assert_eq!(
        run.stored(Trace::Debates, "d1").expect("e"),
        Some(answer("d1"))
    );
}

#[test]
fn t60_one_applied_and_one_reopened() {
    let home = two_runs("mixed");
    let older = older_run(&home, false);
    home.decide(true);
    let w = home.open();
    assert_eq!(w.recover().expect("recover"), reopened(&home));
    assert_eq!(home.files(), after_files(&older, T0));
    let again: Result<(), DreamError> = w.change(By::User, |_| Vec::<Change>::new());
    again.expect("settled");
}
