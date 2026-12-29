//! Housekeeping (T-M1-144 to 148, 150, the `gc` parts of 68, 119, 173, 175, and M1-A12).

use std::fs::OpenOptions;
use std::io::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::{Action, LiveRef, MemoryError, NotNow, Scope, Seams, StateName, Step};
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

const RUN: [&str; 1] = ["--prune=2.weeks.ago"];
const PRUNED_WARNING: &str = "commit-graph";

fn failed_with<T: std::fmt::Debug>(what: &str, got: &Result<T, MemoryError>, words: &str) {
    match got {
        Err(MemoryError::Git(GitError::Exit { code, stderr_head })) => {
            assert_eq!(*code, Some(128), "{what}");
            assert!(stderr_head.contains(words), "{what}: {stderr_head}");
        }
        other => panic!("{what}: expected git's exit, got {other:?}"),
    }
}

fn config(lab: &Lab) -> Vec<u8> {
    std::fs::read(lab.repo().join("config")).expect("config")
}

fn planted_line(marker: &str) -> String {
    format!("[gc]\n\trecentObjectsHook = {marker}\n")
}

#[test]
fn t144_t68_the_order_and_the_call() {
    let lab = Lab::trusted("gc");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let steps = Steps::default();
    let mem = lab.begin_on(&spy, steps.seams());
    let next = mem.wrote(&one("NODE-TEXT-92"), Action::Create);
    let sessions = mem.reader.process_ids();
    assert_eq!(sessions.len(), 2);
    let starts = mem.reader.starts();
    spy.forget();
    steps.take();
    mem.heard.take();
    let (done, lines) = log_lines(|| mem.repo.gc());
    done.expect("gc");
    assert_eq!(steps.take(), [Step::ReaderStopped, Step::Collected]);
    let calls = spy.called();
    let runs: Vec<_> = calls.iter().filter(|c| c.sub == "gc").collect();
    assert_eq!(runs.len(), 1);
    assert_eq!(rest(runs[0]), RUN);
    assert_eq!(spy.subs(), ["gc"]);
    assert_all_guarded(&lab, &spy, t0());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("housekeeping ran"), "{lines:?}");
    assert!(!lines[0].contains(PRUNED_WARNING), "{lines:?}");
    mem.assert_ok("gc", next);
    assert_eq!(mem.heard.take(), []);
    assert_no_locks(&lab, "gc");
    lab.assert_tmp_empty("gc");

    let read = mem.reader.read_blob(last, &path(ZERO), far());
    assert_eq!(read.expect("a read"), lab.mem.files[ZERO].as_bytes());
    assert!(mem.reader.starts() > starts, "a new session");
    let now = mem.reader.process_ids();
    assert!(
        now.iter().all(|id| !sessions.contains(id)),
        "the old ones ended"
    );
    let after = mem.wrote(&three("NODE-TEXT-93"), Action::Edit);
    drop(mem);
    assert_reopens(&lab, "after gc", after);
    lab.assert_sound("after gc");
}

#[test]
fn t145_refusals() {
    let lab = Lab::trusted("gc-held");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let outside = good(&lab);
    lab.set_live(outside);
    let before = Before::of(&lab);
    let held = NotNow::State(StateName::Held);
    assert_refused_now("an unseen move", &mem.repo.gc(), held);
    mem.assert_held("an unseen move", LiveRef::At(outside), Some(last));
    assert_refused_now("held", &mem.repo.gc(), held);
    before.assert_same(&lab, "held");
    assert_eq!(spy.subs(), Vec::<String>::new());
    lab.set_live(last);
    mem.repo.gc().expect("gc once it is back");

    // The config is wrong as well: a guard would write it again.
    break_it(&lab, &mem);
    std::fs::remove_file(lab.planted()).expect("delete");
    put(&lab.repo().join("config"), "not svapna's\n");
    let before = Before::of(&lab);
    spy.forget();
    let got = mem.repo.gc();
    assert_refused_now("unavailable", &got, NotNow::State(StateName::Unavailable));
    before.assert_same(&lab, "unavailable");
    assert_eq!(spy.started().len(), 0, "no process");
}

#[test]
fn t145_while_a_write_is_unfinished() {
    let lab = Lab::trusted("gc-pending");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let frozen = Frozen::new(&lab);
    let mem = lab
        .opening()
        .git(spy.located())
        .seams(frozen.after(Step::PendingRecorded))
        .begin();
    spy.on("fail", "update-ref", &json!(128));
    let got = mem.write(&one("NODE-TEXT-94"), Action::Create);
    assert!(matches!(got, Err(MemoryError::Git(_))), "{got:?}");
    mem.assert_ok("an unfinished write", last);
    assert!(lab.state_text().contains("\"pending\":{"));
    spy.forget();
    assert_refused_now("pending", &mem.repo.gc(), NotNow::Pending);
    assert_eq!(spy.subs(), Vec::<String>::new());
    frozen.release();
    spy.rule("fail", json!(null));
    let mem = {
        drop(mem);
        lab.record(Some(last), None);
        lab.begin_on(&spy, Seams::default())
    };
    mem.wrote(&one("NODE-TEXT-95"), Action::Create);
    mem.repo.gc().expect("gc after a whole write");
}

#[test]
fn t145_a_whole_write_ends_the_refusal() {
    let lab = Lab::trusted("gc-pending-ends");
    let spy = lab.spy();
    let frozen = Frozen::new(&lab);
    let first = Arc::new(AtomicUsize::new(0));
    let (held, count) = (frozen.clone(), Arc::clone(&first));
    let mem = lab
        .opening()
        .git(spy.located())
        .seams(after(Step::PendingRecorded, move || {
            if count.fetch_add(1, Ordering::SeqCst) == 0 {
                held.take();
            }
        }))
        .begin();
    spy.on("fail", "update-ref", &json!(128));
    let got = mem.write(&one("NODE-TEXT-96"), Action::Create);
    assert!(matches!(got, Err(MemoryError::Git(_))), "{got:?}");
    assert_refused_now("pending", &mem.repo.gc(), NotNow::Pending);
    frozen.release();
    spy.rule("fail", json!(null));
    mem.wrote(&one("NODE-TEXT-97"), Action::Create);
    mem.repo.gc().expect("gc after a whole write");
}

#[test]
fn t146_a_setting_planted_before_gc() {
    let lab = Lab::trusted("gc-config");
    let last = lab.mem.commit;
    let marker = lab.dir.join("ran.txt");
    let line = planted_line(&format!("echo ran > '{}' #", slash(&marker)));
    let good = config(&lab);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());

    let mut planted = good.clone();
    planted.extend(line.as_bytes());
    put(&lab.repo().join("config"), &planted);
    let (done, lines) = log_lines(|| mem.repo.gc());
    done.expect("gc");
    assert_eq!(config(&lab), good, "written again");
    let again = lines.iter().filter(|l| l.contains("was written again"));
    assert_eq!(again.count(), 1, "{lines:?}");
    mem.assert_ok("planted before", last);
    assert!(!marker.exists());

    let said = lab.dir.join("said.txt");
    let append = json!({ "to": lab.repo().join("config"), "text": line, "said": said });
    spy.on("append", "gc", &append);
    mem.repo.gc().expect("gc");
    assert_eq!(std::fs::read_to_string(&said).expect("said"), "refused");
    assert_eq!(config(&lab), good);
    mem.assert_ok("planted at the call", last);
    assert!(!marker.exists());
    spy.rule("append", json!(null));

    let wait = lab.dir.join("wait.txt");
    let ready = lab.dir.join("wait.txt.ready");
    spy.on("wait", "gc", &json!(wait));
    let append = || {
        let mut options = OpenOptions::new();
        let file = options.append(true).open(lab.repo().join("config"));
        file.and_then(|mut file| file.write_all(b"# later\n"))
    };
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        wait_until("gc", || ready.exists());
        for _ in 0..5 {
            assert!(append().is_err(), "the config is held while gc lives");
        }
        put(&wait, "go");
        run.join().expect("join").expect("gc");
    });
    assert_eq!(config(&lab), good);
    append().expect("nobody holds it now");
    assert!(!marker.exists());
    let calls = spy.called();
    let named = calls
        .iter()
        .flat_map(|c| &c.args)
        .any(|a| a.contains("recentObjectsHook"));
    assert!(!named);

    // The same line does run in a gc that nobody guards.
    put(&lab.repo().join("config"), &planted);
    lab.raw_commit(lab.id_at(last, ""), &[], b"nobody's");
    lab.hg(&["gc", "--prune=now"]);
    assert!(marker.exists(), "the control");
}

#[test]
fn t147_everything_named_by_a_ref_stays() {
    let lab = Lab::trusted("gc-keeps");
    let last = lab.mem.commit;
    let kept = rewritten(&lab, "kept");
    let rejected = rewritten(&lab, "rejected");
    let loose = rewritten(&lab, "nobody's");
    drop_fixture_refs(&lab);
    plant_ref(&lab, "refs/svapna/kept/1", kept);
    plant_ref(&lab, "refs/svapna/rejected/1", rejected);
    let mem = lab.begin();
    mem.repo.gc().expect("svapna's own gc");
    let read = |commit| mem.reader.read_tree(commit, far()).map(|t| t.files.len());
    let files = lab.mem.files.len();
    assert_eq!(read(loose).expect("too young to go"), files + 1);
    drop(mem);
    lab.hg(&["gc", "--prune=now"]);
    let mem = lab.begin();
    let read = |commit| mem.reader.read_tree(commit, far()).map(|t| t.files.len());
    assert_eq!(read(last).expect("trusted"), files);
    for commit in [kept, rejected] {
        assert_eq!(read(commit).expect("named by a ref"), files + 1);
        let bytes = mem.reader.read_blob(commit, &path(OUTSIDE), far());
        bytes.expect("its files");
    }
    let gone = read(loose);
    assert!(
        matches!(gone, Err(MemoryError::Unreadable { .. })),
        "{gone:?}"
    );
    mem.assert_ok("still", last);
}

#[test]
fn t148_reads_beside_it() {
    let lab = Lab::trusted("gc-reads");
    let commit = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let starts = mem.reader.starts();
    let done = AtomicUsize::new(0);
    let (wait, ready) = (lab.dir.join("go"), lab.dir.join("go.ready"));
    spy.on("wait", "gc", &json!(wait));
    thread::scope(|s| {
        let reading = s.spawn(|| {
            for n in 0..200 {
                let read = mem
                    .reader
                    .read_node(commit, Scope::User, id("00000000"), far());
                read.unwrap_or_else(|e| panic!("read {n}: {e:?}"));
                done.fetch_add(1, Ordering::SeqCst);
            }
        });
        wait_until("some reads", || done.load(Ordering::SeqCst) >= 20);
        let run = s.spawn(|| mem.repo.gc());
        wait_until("gc", || ready.exists());
        let before = done.load(Ordering::SeqCst);
        assert!(before < 200, "gc came part way through");
        assert_eq!(mem.reader.process_ids(), Vec::<u32>::new(), "stopped first");
        let late = mem.reader.read_tree(commit, within(200));
        assert_not_now("a read during gc", &late);
        let start = Instant::now();
        let looked = mem.reader.check_live(within(200));
        assert_not_now("a look during gc", &looked);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(done.load(Ordering::SeqCst) <= before + 1, "reads wait");
        put(&wait, "go");
        run.join().expect("join").expect("gc");
        reading.join().expect("every read");
    });
    assert_eq!(done.load(Ordering::SeqCst), 200);
    assert!(mem.reader.starts() > starts);
    mem.assert_ok("beside", commit);
}

#[test]
fn t150_t119_a_gc_pid_planted_while_running() {
    let lab = Lab::trusted("gc-pid");
    let last = lab.mem.commit;
    let mem = lab.begin();
    let host = lab.hg(&["-c", "alias.host=!hostname", "host"]);
    let pid = lab.repo().join("gc.pid");
    put(&pid, format!("{} {host}", std::process::id()));
    let (got, lines) = log_lines(|| mem.repo.gc());
    failed_with("a live gc", &got, "already running");
    mem.assert_ok("a live gc", last);
    let told = |words: &str| lines.iter().any(|l| l.contains(words));
    assert!(told("128") && told("already running"), "{lines:?}");
    mem.reader
        .read_tree(last, far())
        .expect("the reader is back");
    put(&pid, format!("{} {host}", std::process::id()));
    drop(mem);
    let mem = lab.begin();
    assert!(!pid.exists(), "cleared at the start");
    mem.repo.gc().expect("gc");
}

#[test]
fn t187_a_missing_object_in_older_trusted_history() {
    let lab = Lab::trusted("gc-damaged");
    let first = lab.mem.commit;
    let last = with(&lab, vec![put_file(ZERO, node("00000000", "newer"))]);
    lab.set_live(last);
    lab.record(Some(last), None);
    std::fs::remove_file(lab.loose(lab.id_at(first, ZERO))).expect("delete");
    drop_fixture_refs(&lab);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let mem_status = mem.repo.status();
    for _ in 0..2 {
        spy.forget();
        mem.heard.take();
        let (got, lines) = log_lines(|| mem.repo.gc());
        let exit = matches!(got, Err(MemoryError::Git(GitError::Exit { .. })));
        assert!(exit, "{got:?}");
        assert_eq!(mem.repo.status(), mem_status);
        assert_eq!(mem.heard.take(), []);
        let holds = |l: &&String| l.contains("128") && l.contains("fatal");
        assert_eq!(lines.iter().filter(holds).count(), 1, "{lines:?}");
        assert!(!lines.concat().contains("NODE-TEXT"), "{lines:?}");
        assert_no_locks(&lab, "a failed gc");
        let mut subs = spy.subs();
        subs.retain(|sub| sub != "for-each-ref");
        assert_eq!(subs, ["gc"], "no repair");
    }
    let read = mem.reader.read_blob(last, &path(&pa_node()), far());
    read.expect("a read");
    let next = mem.wrote(&one("NODE-TEXT-98"), Action::Create);
    drop(mem);
    assert_reopens(&lab, "after a failed gc", next);
}

#[test]
fn t119_a_gc_that_does_not_end() {
    let lab = Lab::trusted("gc-hangs");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).seams(cut_off()).begin();
    let locks = [
        "gc.pid",
        "packed-refs.lock",
        "packed-refs.new",
        "refs/heads/live.lock",
        "gc.pid.lock",
    ]
    .map(|name| lab.repo().join(name));
    for lock in &locks[..4] {
        put(lock, "");
    }
    spy.on("lock", "gc", &json!(locks[4]));
    let start = Instant::now();
    let got = mem.repo.gc();
    let timed_out = matches!(got, Err(MemoryError::Git(GitError::TimedOut)));
    assert!(timed_out, "{got:?}");
    assert!(start.elapsed() >= CUT_OFF);
    for lock in &locks {
        assert!(!lock.exists(), "{}", lock.display());
    }
    mem.assert_ok("a killed gc", last);
    spy.rule("lock", json!(null));
    let next = mem.wrote(&one("NODE-TEXT-99"), Action::Create);
    mem.repo.gc().expect("the next gc");
    mem.assert_ok("the next gc", next);
}

#[test]
fn t184_with_the_git_a_recheck_was_given() {
    let lab = Lab::trusted("gc-other-git");
    let (first, second) = (lab.spies("GitA"), lab.spies("GitB"));
    let mem = lab.opening().git(first.0.located()).begin();
    let status = mem.repo.recheck(Some(second.0.located()));
    assert_eq!(status.state, StateName::Ok);
    for spy in [&first.0, &first.1, &second.0, &second.1] {
        spy.forget();
    }
    mem.repo.gc().expect("gc");
    assert_eq!(second.1.subs(), ["gc"], "its inner binary");
    for spy in [&first.0, &first.1, &second.0] {
        assert_eq!(spy.started().len(), 0);
    }
}

#[test]
fn t173_t175_reads_and_calls_behind_it() {
    let lab = Lab::trusted("gc-behind");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::ReaderStopped)).begin();
    let last = mem.at();
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        gate.wait();
        let reader = &mem.reader;
        assert_not_now("read_tree", &reader.read_tree(last, Instant::now()));
        assert_not_now(
            "read_blob",
            &reader.read_blob(last, &path(ZERO), within(100)),
        );
        assert_not_now(
            "history",
            &reader.history(last, &path(ZERO), 5, within(100)),
        );
        assert_not_now("read_live", &reader.read_live(within(100)));
        assert_not_now("check_live", &reader.check_live(within(100)));
        let shown = mem.shown();
        let none = svapna_memory::WriteInputs::default();
        let got = mem.repo.check_outside(shown.0, shown.1, &none, within(100));
        assert_refused_now("check_outside", &got, NotNow::Deadline);
        assert_eq!(mem.repo.status().state, StateName::Ok, "status never waits");
        let read = s.spawn(|| reader.read_tree(last, far()));
        gate.open();
        run.join().expect("join").expect("gc");
        read.join().expect("join").expect("a patient read");
    });
}
