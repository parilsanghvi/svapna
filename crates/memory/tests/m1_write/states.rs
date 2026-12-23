//! The state file, memory's states, its listeners and `recheck` (T-M1-82, 84 to 90, 154, 182 to 184, 206, and MR27).

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::json;
use svapna_memory::{
    Action, CommitId, LiveRef, MemoryError, MemoryPath, MemoryReader, MemoryStatus, Scope, Seams,
    StateName, Step, TreeView, UnavailableReason,
};
use svapna_store::git::GuardCheck;
use svapna_store::git::modes::{GitMode, GlobalConfig, GuardedGit};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const NODE: &str = "user/nodes/p8d2r7wc.md";
const PLANTED: UnavailableReason = UnavailableReason::GuardFailed {
    check: GuardCheck::Contents,
};

fn names(heard: &[MemoryStatus]) -> Vec<StateName> {
    heard.iter().map(|status| status.state).collect()
}

#[test]
fn t84_the_state_files_bytes() {
    let lab = Lab::fresh("state-bytes");
    let gate = Gate::default();
    let mem = lab
        .opening()
        .seams(gate.after(Step::PendingRecorded))
        .open();
    let first = mem.at();
    assert_eq!(lab.state_text(), state_bytes(Some(first), None, T0_TEXT));
    mem.clock.at(Duration::from_secs(3661));
    let later = "2026-12-18T11:01:01Z";
    let commit = thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(first, &one("NODE-TEXT-80"), Action::Create));
        gate.wait();
        let text = lab.state_text();
        gate.open();
        let commit = write.join().expect("join").expect("the write");
        let want = state_bytes(Some(first), Some((commit, first)), later);
        assert_eq!(text, want);
        commit
    });
    assert_eq!(lab.state_text(), state_bytes(Some(commit), None, later));
    let beside: Vec<String> = std::fs::read_dir(&lab.home)
        .expect("home")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(beside.len(), 3, "{beside:?}");
}

/// Opens the lab with this state file and says what memory became.
fn with_state(lab: &Lab, text: impl AsRef<[u8]>) -> MemoryStatus {
    put(&lab.state_file(), text);
    lab.open().repo.status()
}

#[test]
fn t85_what_a_usable_state_file_is() {
    let lab = Lab::valid("usable");
    let live = lab.mem.commit;
    let good = state_bytes(Some(live), None, T0_TEXT);
    let padded = format!("{}{}", good.trim_end(), " ".repeat(65_536 - good.len() + 1));
    assert_eq!(padded.len(), 65_536);
    let usable = [
        ("exactly 64 KiB", padded.clone()),
        (
            "an unknown key",
            good.replacen("{\"v\"", "{\"x\":[1],\"v\"", 1),
        ),
        (
            "another order",
            format!("{{ \"pending\" : null, \"at\" : \"x\", \"last\" : \"{live}\", \"v\" : 1 }}"),
        ),
        (
            "a pending that is over",
            state_bytes(Some(live), Some((live, commit_id(H1))), T0_TEXT),
        ),
    ];
    for (what, text) in usable {
        let status = with_state(&lab, text);
        let got = (status.state, status.last);
        assert_eq!(got, (StateName::Ok, Some(live)), "{what}: {status:?}");
    }
    let id = live.to_string();
    let last = |value: &str| good.replacen(&format!("\"{id}\""), value, 1);
    let pending = |value: &str| good.replacen("\"pending\":null", value, 1);
    let nothing: [(&str, Vec<u8>); 14] = [
        ("one byte over", format!("{padded} ").into_bytes()),
        ("empty", Vec::new()),
        ("not JSON", b"not json".to_vec()),
        ("not UTF-8", b"\xff\xfe{}".to_vec()),
        (
            "a string version",
            good.replacen("\"v\":1", "\"v\":\"1\"", 1).into(),
        ),
        (
            "a float version",
            good.replacen("\"v\":1", "\"v\":1.0", 1).into(),
        ),
        (
            "an uppercase last",
            last(&format!("\"{}\"", id.to_uppercase())).into(),
        ),
        ("a 40-hex last", last(&format!("\"{}\"", &id[..40])).into()),
        ("a 63-hex last", last(&format!("\"{}\"", &id[..63])).into()),
        ("a number for last", last("5").into()),
        ("no last", good.replacen("\"last\"", "\"lost\"", 1).into()),
        (
            "half a pending",
            pending(&format!("\"pending\":{{\"commit\":\"{id}\"}}")).into(),
        ),
        (
            "a pending that isn't hex",
            pending(&format!(
                "\"pending\":{{\"commit\":\"{id}\",\"base\":\"live\"}}"
            ))
            .into(),
        ),
        ("no pending", pending("\"later\":null").into()),
    ];
    for (what, text) in nothing {
        let status = with_state(&lab, &text);
        let got = (status.state, status.live, status.last);
        assert_eq!(got, (StateName::Held, LiveRef::At(live), None), "{what}");
        assert!(status.can_start_fresh, "{what}");
        assert_eq!(
            std::fs::read(lab.state_file()).expect("state"),
            text,
            "{what}"
        );
    }
    std::fs::remove_file(lab.state_file()).expect("the state file");
    let status = lab.open().repo.status();
    assert_eq!((status.state, status.last), (StateName::Held, None));
}

#[test]
fn t86_t87_states_moves_and_the_listener() {
    let lab = Lab::trusted("moves");
    let mem = lab.open();
    let last = mem.at();
    wait_until("the first status is told", || !mem.heard.peek().is_empty());
    assert_eq!(mem.heard.take(), [mem.repo.status()]);
    let later = Heard::default();
    mem.repo.on_change(later.listener());
    let check = |what: &str| mem.reader.check_live(far()).expect(what);

    let status = check("no change");
    assert_eq!((status.state, status.last), (StateName::Ok, Some(last)));
    assert_eq!((mem.heard.take(), later.take()), (vec![], vec![]));

    let steps: [(&str, LiveRef); 5] = [
        ("an outside commit", LiveRef::At(lab.outside_with("a"))),
        ("a second one", LiveRef::At(lab.outside_with("b"))),
        ("other content", LiveRef::Foreign),
        ("no ref", LiveRef::Absent),
        ("a third one", LiveRef::At(lab.outside_with("c"))),
    ];
    let outside = steps[4].1;
    for (what, live) in steps {
        match live {
            LiveRef::At(commit) => put(&lab.live_file(), format!("{commit}\n")),
            LiveRef::Foreign => put(&lab.live_file(), "ref: refs/heads/x\n"),
            LiveRef::Absent => std::fs::remove_file(lab.live_file()).expect("live"),
        }
        let status = check(what);
        assert_eq!(status, mem.repo.status(), "{what}");
        mem.assert_held(what, live, Some(last));
        assert_eq!(mem.heard.take(), std::slice::from_ref(&status), "{what}");
        assert_eq!(later.take(), [status], "{what}");
        check(what);
        assert_eq!(mem.heard.take(), [], "{what}, looked at again");

        assert_eq!(mem.at(), last, "{what}");
        let tree = mem.reader.read_tree(last, far()).expect(what);
        assert_eq!(tree.files.len(), lab.mem.files.len(), "{what}");
        let read = mem
            .reader
            .read_node(last, Scope::User, id("p8d2r7wc"), far());
        assert_eq!(read.expect(what), n_min(), "{what}");
        match mem.write_on(last, &one("NODE-TEXT-81"), Action::Create) {
            Err(MemoryError::Held { live: at, .. }) => assert_eq!(at, live, "{what}"),
            got => panic!("{what}: {got:?}"),
        }
    }
    lab.set_live(last);
    assert_eq!(check("back at last").state, StateName::Ok);
    mem.assert_ok("back at last", last);
    assert_eq!(names(&mem.heard.take()), [StateName::Ok]);

    if let LiveRef::At(commit) = outside {
        lab.set_live(commit);
    }
    check("held again");
    put(&lab.planted(), "x");
    let status = mem.repo.recheck(None);
    assert_eq!(status, mem.repo.status());
    mem.assert_unavailable("held, then a plant", &PLANTED);
    assert_eq!((status.last, status.can_start_fresh), (None, true));
    std::fs::remove_file(lab.planted()).expect("the plant");
    let status = mem.repo.recheck(None);
    assert_eq!((status.live, status.last), (outside, Some(last)));
    mem.assert_held("the plant removed", outside, Some(last));
    let want = [StateName::Held, StateName::Unavailable, StateName::Held];
    assert_eq!(names(&mem.heard.take()), want);
}

#[test]
fn t87_held_with_nothing_trusted() {
    let lab = Lab::valid("no-last");
    let mem = lab.open();
    mem.assert_held("no last", LiveRef::At(lab.mem.commit), None);
    assert!(mem.repo.status().can_start_fresh);
    assert_eq!(mem.trusted(), None);
    match mem.write_on(lab.mem.commit, &one("NODE-TEXT-82"), Action::Create) {
        Err(MemoryError::Held { live, last }) => {
            assert_eq!((live, last), (LiveRef::At(lab.mem.commit), None));
        }
        got => panic!("{got:?}"),
    }
}

/// Every call of the reader and a write, which must all say why memory can't be used.
fn assert_nothing_works(what: &str, mem: &OpenRepo, live: CommitId, reason: &UnavailableReason) {
    let r = &mem.reader;
    let node = id("p8d2r7wc");
    assert_unavailable_error(what, r.trusted_commit(far()), reason);
    assert_unavailable_error(what, r.read_tree(live, far()), reason);
    assert_unavailable_error(
        what,
        r.read_node(live, Scope::User, node.clone(), far()),
        reason,
    );
    assert_unavailable_error(what, r.read_bench(live, Scope::User, node, far()), reason);
    assert_unavailable_error(what, r.read_tombstones(live, &Scope::User, far()), reason);
    assert_unavailable_error(what, r.read_blob(live, &path(NODE), far()), reason);
    assert_unavailable_error(what, r.history(live, &path(NODE), 5, far()), reason);
    assert_unavailable_error(what, r.new_id(live, far()), reason);
    assert_unavailable_error(what, r.read_live(far()), reason);
    let changes = one("NODE-TEXT-83");
    assert_unavailable_error(what, mem.write_on(live, &changes, Action::Create), reason);
    let status = r.check_live(far()).expect("a state is no error");
    assert_eq!(status.state, StateName::Unavailable, "{what}");
    assert_eq!(status.reason.as_ref(), Some(reason), "{what}");
}

#[test]
fn t88_while_unavailable() {
    let lab = Lab::trusted("unavailable");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let live = mem.at();
    mem.told();
    put(&lab.planted(), "x");
    let got = mem.write(&one("NODE-TEXT-83"), Action::Create);
    assert_unavailable_error("the plant", got, &PLANTED);
    mem.assert_unavailable("the plant", &PLANTED);
    mem.heard.take();
    let asked = spy.asks().len();
    spy.forget();
    std::fs::remove_file(lab.planted()).expect("the plant");
    assert_nothing_works("unavailable", &mem, live, &PLANTED);
    assert_eq!((spy.started().len(), spy.asks().len()), (0, 0), "{asked}");
    assert_eq!(mem.heard.take(), []);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    assert!(!spy.called().is_empty(), "only `recheck` runs git");
}

#[test]
fn t89_a_last_that_cannot_be_recorded() {
    let lab = Lab::trusted("no-record");
    let frozen = Frozen::new(&lab);
    let mem = lab.opening().seams(frozen.after(Step::RefMoved)).open();
    let base = mem.at();
    let changes = one("NODE-TEXT-84 a");
    let (made, lines) = log_lines(|| mem.write_on(base, &changes, Action::Create));
    let first = made.expect("the write counts");
    mem.assert_ok("not recorded", first);
    let failures = lines.iter().filter(|l| l.contains("state file"));
    assert_eq!(failures.count(), 1, "{lines:?}");
    frozen.release();
    lab.assert_recorded("not recorded", Some(base), Some((first, base)));
    let second = mem.wrote(&one("NODE-TEXT-84 b"), Action::Edit);
    frozen.release();
    lab.assert_recorded("the second write", Some(first), Some((second, first)));
    drop(mem);

    let mem = lab.opening().seams(frozen.after(Step::RefMoved)).open();
    mem.assert_ok("after a restart", second);
    lab.assert_recorded("after a restart", Some(second), None);
    let third = mem.wrote(&one("NODE-TEXT-84 c"), Action::Edit);
    frozen.release();
    drop(mem);
    put(&lab.state_file(), "not json");
    let mem = lab.open();
    mem.assert_held("nothing recorded", LiveRef::At(third), None);
}

#[test]
fn t90_recheck() {
    let lab = Lab::trusted("recheck");
    let spy = lab.spy();
    let held = Gate::default();
    let mem = lab.open_on(&spy, held.after(Step::ReadBack));
    let live = mem.at();
    mem.told();
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    assert_eq!(mem.heard.take(), [], "ok stays ok");

    put(&lab.planted(), "x");
    assert_eq!(mem.repo.recheck(None).reason, Some(PLANTED));
    assert_eq!(mem.repo.recheck(None).reason, Some(PLANTED));
    std::fs::remove_file(lab.planted()).expect("the plant");
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    mem.assert_ok("the plant removed", live);
    let want = [StateName::Unavailable, StateName::Ok];
    assert_eq!(names(&mem.heard.take()), want);

    std::fs::rename(spy.located(), lab.dir.join("away.exe")).expect("the spy");
    let missing = UnavailableReason::GitMissing;
    assert_eq!(mem.repo.recheck(None).reason, Some(missing));
    std::fs::rename(lab.dir.join("away.exe"), spy.located()).expect("the spy");
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    assert_eq!(names(&mem.heard.take()), want);

    let checked = Arc::new(Mutex::new(false));
    let seen = Arc::clone(&checked);
    thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(live, &one("NODE-TEXT-85"), Action::Create));
        held.wait();
        mem.hook
            .during(move |_, _| *seen.lock().expect("seen") = true);
        let again = s.spawn(|| mem.repo.recheck(None));
        thread::sleep(Duration::from_millis(200));
        assert!(!*checked.lock().expect("seen"), "a write holds the lock");
        held.open();
        let commit = write.join().expect("join").expect("the write");
        let status = again.join().expect("join");
        assert_eq!((status.state, status.last), (StateName::Ok, Some(commit)));
        assert!(*checked.lock().expect("seen"));
    });
    assert_eq!(mem.heard.take(), []);
}

/// Every git call a spy pair saw but the version checks: the launcher's and the inner binary's.
fn ran(spies: &(Spy, Spy)) -> (usize, usize) {
    (spies.0.called().len(), spies.1.called().len())
}

fn versions(spies: &(Spy, Spy)) -> (usize, usize) {
    let count = |spy: &Spy| spy.started().len() - spy.called().len();
    (count(&spies.0), count(&spies.1))
}

fn set_version(spies: &(Spy, Spy), version: &str) {
    for spy in [&spies.0, &spies.1] {
        spy.rule("version", json!(version));
    }
}

#[test]
fn t184_recheck_with_another_git() {
    const OLD: &str = "git version 2.45.1.windows.1";
    let too_old = Some(UnavailableReason::GitTooOld);
    let missing = Some(UnavailableReason::GitMissing);
    thread::scope(|s| {
        for (row, first) in [("missing", &missing), ("too old", &too_old), ("ok", &None)] {
            let (too_old, missing) = (&too_old, &missing);
            s.spawn(move || {
                let lab = Lab::trusted("other-git");
                let (a, b) = (lab.spies("GitA"), lab.spies("GitB"));
                if row == "too old" {
                    set_version(&a, OLD);
                }
                let mut located = a.0.located();
                if row == "missing" {
                    located = lab.dir.join("Nothing").join("cmd").join("git.exe");
                }
                let clock: Arc<dyn svapna_store::Clock> = Arc::new(TestClock::new());
                let rest = GuardedGit::new(Some(a.0.located()), lab.home.clone(), clock);
                let mem = lab.opening().git(located).open();
                assert_eq!(mem.repo.status().reason, *first, "{row}");
                if row == "ok" {
                    assert!(ran(&a).1 > 0);
                } else {
                    assert_eq!(ran(&a), (0, 0), "{row}");
                }
                if row == "missing" {
                    let none = mem.repo.recheck(Some(lab.dir.join("None").join("git.exe")));
                    assert_eq!(none.reason, *missing);
                    let old = lab.spies("GitOld");
                    set_version(&old, OLD);
                    let status = mem.repo.recheck(Some(old.0.located()));
                    assert_eq!(status.reason, *too_old);
                    assert_eq!(ran(&old), (0, 0));
                }
                let before = ran(&a);
                let old_ones = mem.reader.process_ids();
                let status = mem.repo.recheck(Some(b.0.located()));
                assert_eq!(status.state, StateName::Ok, "{row}: {status:?}");
                let names = svapna_winsys::launch::process_exe_names().expect("processes");
                for pid in old_ones {
                    assert!(
                        !names.iter().any(|(p, n)| *p == pid && n == "git.exe"),
                        "{row}"
                    );
                }
                let commit = mem.wrote(&one("NODE-TEXT-86"), Action::Create);
                mem.reader.read_tree(commit, far()).expect("tree");
                mem.reader
                    .history(commit, &path(ADDED), 5, far())
                    .expect("history");
                assert_eq!(versions(&b), (0, 1), "{row}");
                assert_eq!(mem.repo.recheck(None).state, StateName::Ok, "{row}");
                assert_eq!(versions(&b), (0, 2), "{row}: a check for each recheck");
                assert_eq!(ran(&b).0, 0, "{row}: the launcher");
                assert!(ran(&b).1 > 6, "{row}");
                assert_eq!(ran(&a), before, "{row}: the old git");
                assert_guarded(&lab, &b.1, t0());

                let clone = rest.binary(GitMode::Clone).expect("clone");
                assert_eq!(clone, a.0.located(), "{row}");
                let on = GitMode::Checkout {
                    global_config: GlobalConfig::On,
                };
                let checkout = rest.binary(on);
                if row == "too old" {
                    assert!(checkout.is_err());
                } else {
                    assert_eq!(checkout.expect("checkout"), a.0.located(), "{row}");
                }
            });
        }
    });
}

#[test]
fn t82_a_check_waits_for_a_writes_own_move() {
    let lab = Lab::trusted("own-move");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::RefMoved)).open();
    let base = mem.at();
    mem.told();
    thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-87"), Action::Create));
        gate.wait();
        assert_ne!(lab.live(), base, "the ref has moved");
        assert_not_now("no time", &mem.reader.check_live(within(0)));
        assert_not_now("a little time", &mem.reader.check_live(within(100)));
        let check = s.spawn(|| mem.reader.check_live(far()));
        thread::sleep(Duration::from_millis(100));
        assert!(!check.is_finished());
        gate.open();
        let commit = write.join().expect("join").expect("the write");
        let status = check.join().expect("join").expect("the check");
        assert_eq!((status.state, status.last), (StateName::Ok, Some(commit)));
    });
    assert_eq!(mem.heard.take(), [], "never held in between");
}

#[test]
fn mr27_a_waiting_write_goes_ahead_of_new_reads() {
    let lab = Lab::trusted("ahead");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let at = path(ADDED);
    spy.on("wait", "rev-list", &json!(lab.dir.join("go")));
    thread::scope(|s| {
        let long = s.spawn(|| mem.reader.history(base, &path(NODE), 5, far()));
        wait_until("the long read runs", || lab.dir.join("go.ready").exists());
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-88"), Action::Create));
        wait_until("the write waits", || {
            matches!(
                mem.reader.read_live(within(20)),
                Err(MemoryError::NotNow { .. })
            )
        });
        assert_not_now("a new read", &mem.reader.read_live(within(200)));
        assert_not_now("a new check", &mem.reader.check_live(within(200)));
        let patient = s.spawn(|| mem.reader.check_live(far()));
        thread::sleep(Duration::from_millis(100));
        assert!(!long.is_finished() && !write.is_finished() && !patient.is_finished());
        put(&lab.dir.join("go"), "");
        let read = long.join().expect("join").expect("the long read");
        assert_eq!(read.entries.len(), 1);
        let commit = write.join().expect("join").expect("the write");
        let status = patient.join().expect("join").expect("the patient read");
        assert_eq!((status.state, status.last), (StateName::Ok, Some(commit)));
        let new = mem
            .reader
            .read_blob(commit, &at, far())
            .expect("the new file");
        assert_eq!(new, node("33333333", "NODE-TEXT-88").as_bytes());
    });
}

#[test]
fn t183_the_listener_given_to_open() {
    type Row = (&'static str, fn(&Lab), StateName);
    let live = |lab: &Lab| Some(lab.mem.commit);
    let rows: [Row; 4] = [
        (
            "ok",
            |lab| lab.record(Some(lab.mem.commit), None),
            StateName::Ok,
        ),
        (
            "held",
            |lab| {
                lab.record(Some(lab.mem.commit), None);
                lab.moved();
            },
            StateName::Held,
        ),
        (
            "the check fails",
            |lab| lab.record(Some(lab.mem.commit), None),
            StateName::Unavailable,
        ),
        (
            "a repair",
            |lab| lab.record(Some(lab.mem.commit), Some((lab.mem.commit, commit_id(H1)))),
            StateName::Ok,
        ),
    ];
    for (row, make, want) in rows {
        let lab = Lab::valid("listener");
        make(&lab);
        let hook = Arc::new(Hook::default());
        if want == StateName::Unavailable {
            hook.find(vec![problem("caps", NODE)]);
        }
        let gate = Gate::default();
        let inside = gate.clone();
        hook.during(move |_, _| inside.pass());
        let mem = lab.opening().hook(&hook).open();
        gate.wait();
        assert_eq!(mem.heard.take(), [], "{row}: before the start ends");
        gate.open();
        let status = mem.repo.status();
        assert_eq!(status.state, want, "{row}");
        wait_until("the first status is told", || !mem.heard.peek().is_empty());
        assert_eq!(mem.heard.take(), [status], "{row}");

        let later = Heard::default();
        mem.repo.on_change(later.listener());
        assert_eq!(later.take(), [], "{row}: no first status");
        if want == StateName::Unavailable {
            hook.find(Vec::new());
        } else {
            put(&lab.planted(), "x");
        }
        let changed = mem.repo.recheck(None);
        assert_ne!(changed.state, want, "{row}");
        assert_eq!(mem.heard.take(), std::slice::from_ref(&changed), "{row}");
        assert_eq!(later.take(), [changed], "{row}");
        assert_eq!(live(&lab), Some(lab.mem.commit));
    }
}

#[test]
fn t183_a_first_start_and_a_missing_git_are_told_once() {
    let lab = Lab::fresh("told-first");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::FirstRefSet)).open();
    gate.wait();
    assert_eq!(mem.heard.take(), []);
    gate.open();
    let status = mem.repo.status();
    assert_eq!(status.state, StateName::Ok);
    wait_until("the first status is told", || !mem.heard.peek().is_empty());
    assert_eq!(mem.heard.take(), [status]);
    let outside = lab.outside_from_nothing();
    lab.set_live(outside);
    let held = mem.reader.check_live(far()).expect("check_live");
    assert_eq!(held.state, StateName::Held);
    assert_eq!(mem.heard.take(), [held]);

    let lab = Lab::fresh("told-missing");
    let mem = lab.opening().no_git().open();
    let status = mem.repo.status();
    assert_eq!(status.reason, Some(UnavailableReason::GitMissing));
    assert!(!status.can_start_fresh);
    wait_until("the first status is told", || !mem.heard.peek().is_empty());
    assert_eq!(mem.heard.take(), [status]);
}

#[test]
fn t182_a_reader_beside_the_repo() {
    let lab = Lab::trusted("beside");
    let gate = Gate::default();
    let inside = gate.clone();
    let hook = Arc::new(Hook::default());
    hook.during(move |_, _| inside.pass());
    let mem = lab.opening().hook(&hook).open();
    let beside: Arc<MemoryReader> = mem.repo.reader();
    let live = lab.mem.commit;
    gate.wait();
    assert_not_now("during the start", &beside.read_tree(live, within(100)));
    thread::scope(|s| {
        let read = s.spawn(|| beside.read_blob(live, &path(NODE), far()));
        thread::sleep(Duration::from_millis(100));
        assert!(!read.is_finished());
        gate.open();
        let read = read.join().expect("join").expect("the read");
        assert_eq!(read, N_MIN.as_bytes());
    });
    let commit = mem.wrote(&one("NODE-TEXT-89"), Action::Create);
    assert_eq!(beside.trusted_commit(far()).expect("ok"), Some(commit));
    let outside = lab.moved();
    let status = beside.check_live(far()).expect("check_live");
    assert_eq!(
        (status.state, status.live),
        (StateName::Held, LiveRef::At(outside))
    );
    assert_eq!(status, mem.repo.status());
    assert_eq!(beside.trusted_commit(far()).expect("held"), Some(commit));
    put(&lab.planted(), "x");
    assert_eq!(mem.repo.recheck(None).reason, Some(PLANTED));
    assert_unavailable_error("a plant", beside.read_tree(commit, far()), &PLANTED);
    std::fs::remove_file(lab.planted()).expect("the plant");
    lab.set_live(commit);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    let read = beside.read_blob(commit, &path(ADDED), far());
    assert_eq!(
        read.expect("after `recheck`"),
        node("33333333", "NODE-TEXT-89").as_bytes()
    );
}

#[test]
fn t206_a_view_of_one_commit() {
    let lab = Lab::trusted("tree-view");
    let mem = lab.open();
    let first = mem.at();
    let view = mem.reader.tree_view(first, far()).expect("a view");
    let same = |what: &str| {
        let got: Vec<&str> = view.files().keys().map(MemoryPath::as_str).collect();
        let want: Vec<&str> = lab.mem.files.keys().map(String::as_str).collect();
        assert_eq!(got, want, "{what}");
        for (at, entry) in view.files() {
            let text = &lab.mem.files[at.as_str()];
            assert_eq!(entry.id, lab.id_at(first, at.as_str()), "{what} {at}");
            assert_eq!(
                view.bytes(at).expect("bytes"),
                text.as_bytes(),
                "{what} {at}"
            );
            assert!(view.record(at).expect("a read").is_some(), "{what} {at}");
        }
    };
    same("before the write");
    let next = mem.wrote(&one("NODE-TEXT-90"), Action::Create);
    assert_ne!(next, first);
    same("after it");
    let absent = path("user/nodes/zzzzzzzz.md");
    assert!(matches!(
        view.bytes(&absent),
        Err(MemoryError::NotFound { .. })
    ));
    drop(view);

    let other = lab.moved();
    let outside = mem.reader.tree_view(other, far()).expect("an outside one");
    let entries = lab.tree(other);
    assert!(
        outside
            .files()
            .keys()
            .all(|at| entries.contains_key(at.as_str()))
    );
    let gone = CommitId::parse(&"ab".repeat(32)).expect("an id");
    let got = mem.reader.tree_view(gone, far()).err();
    assert!(
        matches!(got, Some(MemoryError::Unreadable { .. })),
        "{got:?}"
    );
    let unread = lab.outside_with("unread");
    let got = mem
        .reader
        .tree_view(unread, std::time::Instant::now())
        .err();
    assert!(matches!(got, Some(MemoryError::NotNow { .. })), "{got:?}");
}
