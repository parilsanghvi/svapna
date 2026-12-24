//! What runs beside a repair, the form of its calls, and its log lines (T-M1-202 to 204).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::json;
use svapna_memory::{Action, MemoryError, Seams, Step};
use svapna_store::git::FoundKind;
use svapna_store::layout::MEMORY_CONFIG;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::rejects::*;
use crate::tools::*;

/// A git call of the repair that the spy holds open from one step on.
struct Pause {
    go: PathBuf,
    ready: PathBuf,
    spy: Arc<Spy>,
}

impl Pause {
    fn new(lab: &Lab, spy: &Arc<Spy>) -> Self {
        Self {
            go: lab.dir.join("go"),
            ready: lab.dir.join("go.ready"),
            spy: Arc::clone(spy),
        }
    }

    /// Seams that hold the next call of `sub` once `at` has ended.
    fn from(&self, at: Step, sub: &'static str) -> Seams {
        let (rules, go) = (Arc::clone(&self.spy), self.go.clone());
        watching(None, move |step, _| {
            if step == at {
                rules.on("wait", sub, &json!(go));
            }
        })
    }

    fn wait(&self) {
        wait_until("git is held", || self.ready.exists());
        self.spy.rule("wait", json!(null));
    }

    fn release(&self) {
        put(&self.go, "");
    }
}

fn damaged(label: &str) -> (Rejects, Arc<Spy>) {
    let r = Rejects::new(label, &[1, 2]);
    r.miss(1, Part::Blob);
    let spy = Arc::new(r.lab.spy());
    (r, spy)
}

/// Waits until a write waits for the lock, which new reads then let go first (MR27).
fn wait_for_a_writer(mem: &Repo) {
    wait_until("a write waits", || {
        let read = mem.reader.read_live(within(300));
        matches!(read, Err(MemoryError::NotNow { .. }))
    });
}

#[test]
fn t202_a_read_and_a_write_beside_a_test() {
    thread::scope(|s| {
        s.spawn(|| beside(Step::ControlTested, 2));
        s.spawn(|| beside(Step::RepairStarted, 1));
    });
}

/// Holds the test that comes after `step`, which is this many calls into the repair.
fn beside(step: Step, held: usize) {
    let what = format!("after {step:?}");
    let (r, spy) = damaged("rj-beside");
    let pause = Pause::new(&r.lab, &spy);
    let mem = r.lab.begin_on(&spy, pause.from(step, "pack-objects"));
    let last = r.last();
    let next = thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        pause.wait();
        assert_eq!(tests(&spy).len(), held, "{what}");
        let read = mem.reader.read_blob(last, &path(ZERO), far());
        read.unwrap_or_else(|e| panic!("{what}: a read: {e:?}"));
        mem.look();
        let write = s.spawn(|| mem.write_on(last, &one("NODE-TEXT-A4"), Action::Edit));
        wait_for_a_writer(&mem);
        assert!(!write.is_finished(), "{what}: it waits for the test");
        assert_eq!(moves(&spy).len(), 0, "{what}");
        pause.release();
        let next = write.join().expect("join").expect("the write");
        run.join().expect("join").expect("gc after the drop");
        next
    });
    let subs = spy.subs();
    let at = |sub: &str| -> Vec<usize> {
        let found = subs.iter().enumerate().filter(|(_, s)| *s == sub);
        found.map(|(n, _)| n).collect()
    };
    let (packs, moved) = (at("pack-objects"), at("update-ref"));
    assert_eq!(packs.len(), 3, "{what}: {subs:?}");
    assert!(packs[held - 1] < moved[0], "{what}: {subs:?}");
    assert!(moved[0] < packs[held], "{what}: {subs:?}");
    for ids in &tests(&spy)[1..] {
        assert!(ids.contains(&format!("^{last}")), "{what}: {ids:?}");
    }
    assert_eq!(drops(&spy), [dropping(1, r.all[&1])], "{what}");
    r.assert_dropped(&what, &[1], &[]);
    mem.assert_ok(&what, next);
    assert_eq!(r.lab.live(), next, "{what}");
}

#[test]
fn t202_t204_a_read_beside_a_drop_and_the_line_before_it() {
    let (r, spy) = damaged("rj-drop-held");
    let pause = Pause::new(&r.lab, &spy);
    let mem = r
        .lab
        .begin_on(&spy, pause.from(Step::RepairLocked, "update-ref"));
    let lines = Lines::default();
    let commit = r.all[&1].to_string();
    let named = |lines: &Lines| {
        let lines = lines.so_far().into_iter();
        lines
            .filter(|l| l.contains(&name(1)) && l.contains(&commit))
            .count()
    };
    thread::scope(|s| {
        let run = s.spawn(|| lines.during(|| mem.repo.gc()));
        pause.wait();
        assert_eq!(named(&lines), 1, "{:?}", lines.so_far());
        let read = mem.reader.read_blob(r.last(), &path(ZERO), within(200));
        assert_not_now("a read beside a drop", &read);
        pause.release();
        run.join().expect("join").expect("gc after the drop");
    });
    assert_eq!(named(&lines), 2, "one more after it: {:?}", lines.so_far());
    let read = mem.reader.read_blob(r.last(), &path(ZERO), far());
    read.expect("a read after it");
}

#[test]
fn t203_what_each_call_is_given() {
    let r = Rejects::new("rj-form", &[2, 9, 10]);
    plant_ref(&r.lab, "refs/svapna/kept/2", good(&r.lab));
    drop_fixture_refs(&r.lab);
    r.miss(9, Part::Blob);
    r.miss(10, Part::Tree);
    let spy = r.lab.spy();
    let files = Arc::new(Mutex::new(Vec::new()));
    let (lab, seen) = (Arc::clone(&r.lab), Arc::clone(&files));
    let seams = watching(None, move |step, _| {
        if [Step::RepairStarted, Step::RepairLocked].contains(&step) {
            let names: Vec<String> = snap(&lab.repo()).into_keys().collect();
            seen.lock().expect("files").push(names);
        }
    });
    let kept = r.lab.hg(&["rev-parse", "refs/svapna/kept/2"]);
    let mem = r.lab.begin_on(&spy, seams);
    mem.repo.gc().expect("gc after the drops");
    assert_repair_guarded(&r.lab, &spy, t0());

    let mut trusted = vec![r.kept.to_string(), kept];
    trusted.sort();
    let all = tests(&spy);
    let last = r.last().to_string();
    assert_eq!(all[0][0], last, "live comes first");
    let mut control = all[0][1..].to_vec();
    control.sort();
    assert_eq!(control, trusted);
    let mut without: Vec<String> = trusted.iter().map(|id| format!("^{id}")).collect();
    without.push(format!("^{last}"));
    without.sort();
    let rejected = [2, 9, 10].map(|n| r.all[&n].to_string());
    assert_eq!(all.len(), 4);
    for (ids, commit) in all[1..].iter().zip(&rejected) {
        assert_eq!(ids[0], *commit);
        let mut rest = ids[1..].to_vec();
        rest.sort();
        assert_eq!(rest, without);
    }
    for call in spy.called().iter().filter(|c| c.sub == "pack-objects") {
        assert!(call.stdin.ends_with('\n'), "{call:?}");
    }
    let files = files.lock().expect("files");
    assert_eq!(files.len(), 2);
    assert_eq!(files[0], files[1], "the tests leave no file");
}

/// Bytes that don't get smaller when packed.
fn noise(len: usize) -> Vec<u8> {
    let mut next = 0x9e37_79b9_7f4a_7c15_u64;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        next ^= next << 13;
        next ^= next >> 7;
        next ^= next << 17;
        out.extend(next.to_le_bytes());
    }
    out
}

#[test]
fn t203_a_control_over_the_output_cap() {
    let lab = Lab::trusted("rj-large");
    let big = put_file("user/bench/55555555.md", noise(17 * 1024 * 1024));
    let gone = Change::Remove("user/bench/55555555.md".to_owned());
    let first = NewCommit::new(From::At(lab.mem.commit), "large", vec![big]);
    let made = lab.import(&[first, NewCommit::new(From::Last, "small", vec![gone])]);
    let (large, next) = (made[0], made[1]);
    let rejected = good_on(&lab, next, "rejected");
    let blob = lab.loose(lab.id_at(large, "user/bench/55555555.md"));
    let len = std::fs::metadata(blob).expect("a loose object").len();
    assert!(len > 16 * 1024 * 1024, "{len}");
    lab.set_live(next);
    lab.record(Some(next), None);
    plant_ref(&lab, &name(1), rejected);
    drop_fixture_refs(&lab);
    std::fs::remove_file(lab.loose(lab.id_at(rejected, OUTSIDE))).expect("delete");
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    mem.repo.gc().expect("gc after the drop");
    assert_eq!(drops(&spy), [dropping(1, rejected)]);
    mem.assert_ok("large", next);
}

/// A config that would run a program at every kind of call the repair makes.
fn planted_config(lab: &Lab) -> String {
    let mark = marking(lab);
    let hooks = lab.dir.join("hooks");
    put(
        &hooks.join("reference-transaction"),
        format!("#!/bin/sh\n{mark}\n"),
    );
    let hooks = slash(&hooks);
    let core = format!("[core]\n\tfsmonitor = \"{mark}\"\n\thooksPath = {hooks}\n");
    let gc = format!("[gc]\n\trecentObjectsHook = \"{mark}\"\n");
    format!("{MEMORY_CONFIG}{core}{gc}")
}

fn marking(lab: &Lab) -> String {
    format!("echo ran >> '{}'", slash(&lab.dir.join("marker")))
}

#[test]
fn t203_a_config_planted_before_a_call() {
    for at in [
        Step::RepairStarted,
        Step::ControlTested,
        Step::RepairLocked,
        Step::RejectedDropped,
    ] {
        let what = format!("after {at:?}");
        let (r, spy) = damaged("rj-config");
        let (config, text) = (r.lab.repo().join("config"), planted_config(&r.lab));
        let to = config.clone();
        let seams = watching(None, move |step, nth| {
            if (step, nth) == (at, 1) {
                put(&to, &text);
            }
        });
        let mem = r.lab.begin_on(&spy, seams);
        let (got, lines) = log_lines(|| mem.repo.gc());
        got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert!(!r.lab.dir.join("marker").exists(), "{what}: a plant ran");
        let now = std::fs::read(&config).expect("config");
        assert_eq!(now, MEMORY_CONFIG.as_bytes(), "{what}");
        let again = lines.iter().filter(|l| l.contains("config was not"));
        assert_eq!(again.count(), 1, "{what}: {lines:?}");
        assert_eq!(drops(&spy), [dropping(1, r.all[&1])], "{what}");
        r.assert_dropped(&what, &[1], &[]);
        mem.assert_ok(&what, r.last());
    }
}

#[test]
fn t203_a_hook_or_alternates_planted_before_a_call() {
    let hooks = ("hooks/reference-transaction", "hooks");
    let alternates = "objects/info/alternates";
    for (file, named) in [hooks, (alternates, alternates)] {
        for (at, calls) in [(Step::RepairStarted, 0), (Step::RejectedTested, 2)] {
            let what = format!("{file} after {at:?}");
            let (r, spy) = damaged("rj-planted");
            let planted = r.lab.repo().join(file);
            let (to, text) = (planted.clone(), format!("#!/bin/sh\n{}\n", marking(&r.lab)));
            let seams = watching(None, move |step, nth| {
                if (step, nth) == (at, 1) {
                    put(&to, &text);
                }
            });
            let mem = r.lab.begin_on(&spy, seams);
            assert_failed(&what, &mem.repo.gc());
            assert_eq!(tests(&spy).len(), calls, "{what}");
            assert_eq!(drops(&spy).len(), 0, "{what}");
            assert_eq!(collections(&spy), 1, "{what}");
            mem.assert_unavailable(&what, &found(&r.lab, named, FoundKind::Extra));
            assert!(!r.lab.dir.join("marker").exists(), "{what}: a plant ran");
            std::fs::remove_file(planted).expect("the plant");
            assert_eq!(numbered(&r.lab), r.refs_without(&[]), "{what}");
        }
    }
}

#[test]
fn t203_a_hook_that_appears_before_a_drop() {
    let (r, spy) = damaged("rj-late-hook");
    let hook = r.lab.repo().join("hooks/reference-transaction");
    let text = format!("#!/bin/sh\n{}\n", marking(&r.lab));
    let seams = watching(None, move |step, _| {
        if step == Step::RepairLocked {
            put(&hook, &text);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    let reason = found(&r.lab, "hooks", FoundKind::Extra);
    assert_unavailable_error("the second gc", mem.repo.gc(), &reason);
    assert!(!r.lab.dir.join("marker").exists(), "a plant ran");
    assert_eq!(drops(&spy), [dropping(1, r.all[&1])]);
    assert_eq!(collections(&spy), 1);
}

/// The log of one `gc()`, with no node text in it.
fn told(mem: &Repo, expect_ok: bool) -> Vec<String> {
    let (got, lines) = log_lines(|| mem.repo.gc());
    assert_eq!(got.is_ok(), expect_ok, "{got:?}");
    assert!(!lines.concat().contains("NODE-TEXT"), "{lines:?}");
    lines
}

fn at(lines: &[String], words: &[&str]) -> usize {
    let holds = |l: &String| words.iter().all(|w| l.contains(w));
    let found: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| holds(l))
        .map(|(n, _)| n)
        .collect();
    assert_eq!(found.len(), 1, "one line with {words:?}: {lines:?}");
    found[0]
}

const STARTED: &str = "repair of memory's housekeeping started";
const ENDED: &str = "repair of memory's housekeeping ended";
const LATER: &str = "two weeks old";

#[test]
fn t204_the_lines_of_a_repair() {
    let (r, spy) = damaged("rj-lines");
    let mem = r.lab.begin_on(&spy, Seams::default());
    let lines = told(&mem, true);
    let (name, commit) = (name(1), r.all[&1].to_string());
    let failed = at(&lines, &["128", "fatal"]);
    let started = at(&lines, &[STARTED]);
    let before = at(&lines, &[&name, &commit, "is being dropped"]);
    let after = at(&lines, &[&name, &commit, "was dropped"]);
    let counts = ["dropped=1", "passed=1", "untested=0"];
    let ended = at(&lines, &[&[ENDED][..], &counts].concat());
    let order = [failed, started, before, after, ended];
    assert!(order.is_sorted(), "{lines:?}");
    assert!(!lines.concat().contains(LATER), "{lines:?}");
}

#[test]
fn t204_the_line_when_a_damaged_file_is_too_new() {
    let r = Rejects::new("rj-lines-cut", &[1, 2]);
    r.cut(1, Part::Blob);
    let mem = r.lab.begin();
    let lines = told(&mem, false);
    at(&lines, &[ENDED, LATER, "128", "dropped=1", "passed=1"]);
    let lines = told(&mem, false);
    at(&lines, &[ENDED, "dropped=0", "passed=1", "untested=0"]);
    assert!(!lines.concat().contains(LATER), "{lines:?}");
}

#[test]
fn t204_the_lines_of_tests_that_say_nothing() {
    let (r, spy) = damaged("rj-lines-control");
    let mem = r.lab.begin_on(&spy, Seams::default());
    spy.on("fail", "pack-objects", &json!(128));
    let lines = told(&mem, false);
    at(
        &lines,
        &["trusted memory", "128", "the spy was told to fail"],
    );
    at(&lines, &[ENDED, "dropped=0", "passed=0", "untested=2"]);
    assert!(!lines.concat().contains("rejected/"), "none for each ref");
    drop(mem);

    let (r, spy) = damaged("rj-lines-hang");
    let rules = Arc::clone(&spy);
    let seams = watching(Some(CUT_OFF), move |step, _| {
        if step == Step::ControlTested {
            rules.rule("hang", json!("pack-objects"));
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    let lines = told(&mem, false);
    at(&lines, &[&name(1), "wasn't tested", "timed out"]);
    at(&lines, &[&name(2), "wasn't tested"]);
    at(&lines, &[ENDED, "dropped=0", "passed=0", "untested=2"]);
}
