//! When a failed `gc` starts no repair, and tests that give no answer (T-M1-198, 199).

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::{LiveRef, MemoryError, NotNow, Seams, StateName, Step};
use svapna_store::git::FoundKind;
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::own::*;
use crate::rejects::*;
use crate::tools::*;

/// RJ with `rejected/1` damaged and `rejected/2` whole.
fn damaged(label: &str) -> (Rejects, Arc<Spy>) {
    let r = Rejects::new(label, &[1, 2]);
    r.miss(1, Part::Blob);
    let spy = Arc::new(r.lab.spy());
    (r, spy)
}

fn assert_no_repair(what: &str, r: &Rejects, spy: &Spy) {
    assert_eq!(tests(spy).len(), 0, "{what}: {:?}", spy.subs());
    assert_eq!(drops(spy).len(), 0, "{what}");
    assert!(collections(spy) <= 1, "{what}");
    assert_eq!(numbered(&r.lab), r.refs_without(&[]), "{what}");
}

#[test]
fn t198_a_gc_that_times_out() {
    let (r, spy) = damaged("rj-gc-hangs");
    let mem = r.lab.begin_on(&spy, cut_off());
    spy.rule("hang", json!("gc"));
    let got = mem.repo.gc();
    let timed_out = matches!(got, Err(MemoryError::Git(GitError::TimedOut)));
    assert!(timed_out, "{got:?}");
    assert_eq!(collections(&spy), 1);
    assert_no_repair("timed out", &r, &spy);
    assert_no_locks(&r.lab, "timed out");
    mem.assert_ok("timed out", r.last());
}

#[test]
fn t198_a_gc_ended_from_outside() {
    let (r, spy) = damaged("rj-gc-ended");
    let mem = r.lab.begin_on(&spy, Seams::default());
    let wait = r.lab.dir.join("wait");
    let ready = r.lab.dir.join("wait.ready");
    spy.on("wait", "gc", &json!(wait));
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        wait_until("gc", || ready.exists());
        let call = spy.called().into_iter().find(|call| call.sub == "gc");
        spy.rule("wait", json!(null));
        end_process(call.expect("gc").pid);
        let got = run.join().expect("join");
        assert!(matches!(got, Err(MemoryError::Git(_))), "{got:?}");
    });
    assert_eq!(collections(&spy), 1);
    assert_no_repair("ended", &r, &spy);
    mem.assert_ok("ended", r.last());
}

#[test]
fn t198_a_gc_that_ends_with_another_code() {
    let (r, spy) = damaged("rj-gc-code");
    let mem = r.lab.begin_on(&spy, Seams::default());
    for code in [1, 127, 129, 255] {
        let what = format!("gc exits {code}");
        spy.forget();
        spy.on("fail", "gc", &json!(code));
        assert_failed(&what, &mem.repo.gc());
        assert_eq!(collections(&spy), 1, "{what}");
        assert_no_repair(&what, &r, &spy);
        mem.assert_ok(&what, r.last());
    }
}

#[test]
fn t198_a_gc_that_is_refused_or_guarded() {
    let (r, spy) = damaged("rj-refused");
    let mem = r.lab.begin_on(&spy, Seams::default());
    let outside = good(&r.lab);
    drop_fixture_refs(&r.lab);
    r.lab.set_live(outside);
    let held = NotNow::State(StateName::Held);
    assert_refused_now("held", &mem.repo.gc(), held);
    assert_eq!(collections(&spy), 0);
    assert_no_repair("held", &r, &spy);
    r.lab.set_live(r.last());
    mem.look();
    mem.assert_ok("back", r.last());

    put(&r.lab.repo().join("objects/info/alternates"), "x\n");
    let reason = found(&r.lab, "objects/info/alternates", FoundKind::Extra);
    assert_unavailable_error("a guard", mem.repo.gc(), &reason);
    mem.assert_unavailable("a guard", &reason);
    let unavailable = NotNow::State(StateName::Unavailable);
    assert_refused_now("unavailable", &mem.repo.gc(), unavailable);
    assert_eq!(collections(&spy), 0);
    assert_no_repair("unavailable", &r, &spy);
}

#[test]
fn t198_names_svapna_does_not_give() {
    let r = Rejects::new("rj-odd", &[1]);
    let commit = r.all[&1];
    let odd = ["rejected/007", "rejected/2147483648", "rejected/x"];
    for name in odd {
        plant_ref(&r.lab, &format!("refs/svapna/{name}"), commit);
    }
    r.lab.hg(&["update-ref", "-d", &name(1)]);
    r.miss(1, Part::Blob);
    let spy = r.lab.spy();
    let mem = r.lab.begin_on(&spy, Seams::default());
    assert_failed("odd names", &mem.repo.gc());
    assert_eq!(collections(&spy), 1);
    assert_eq!(tests(&spy).len(), 0, "{:?}", spy.subs());
    assert_eq!(drops(&spy).len(), 0);
    let mut want = these(&odd.map(|name| (name, commit)));
    want.extend(these(&[("kept/1", r.kept)]));
    assert_eq!(numbered(&r.lab), want);
    mem.assert_ok("odd names", r.last());
}

#[test]
fn t198_memory_held_after_gc_failed() {
    let (r, spy) = damaged("rj-held-early");
    let outside = good(&r.lab);
    drop_fixture_refs(&r.lab);
    let lab = Arc::clone(&r.lab);
    let seams = watching(None, move |step, _| {
        if step == Step::Collected {
            lab.set_live(outside);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    assert_failed("held early", &mem.repo.gc());
    assert_eq!(collections(&spy), 1);
    assert_no_repair("held early", &r, &spy);
    mem.assert_held("held early", LiveRef::At(outside), Some(r.last()));
}

#[test]
fn t198_a_gc_that_fails_for_another_reason() {
    let r = Rejects::new("rj-whole", &[1, 2]);
    let spy = r.lab.spy();
    let mem = r.lab.begin_on(&spy, Seams::default());
    mem.heard.take();
    let host = r.lab.hg(&["-c", "alias.host=!hostname", "host"]);
    let pid = format!("{} {host}", std::process::id());
    put(&r.lab.repo().join("gc.pid"), pid);
    assert_failed("a live gc", &mem.repo.gc());
    assert_eq!(tests(&spy).len(), 3, "each is tested, and passes");
    assert_let_be("a live gc", &r, &spy, &mem, &[]);
}

#[test]
fn t199_a_control_that_hangs() {
    let (r, spy) = damaged("rj-control-hangs");
    let mem = r.lab.begin_on(&spy, cut_off());
    mem.heard.take();
    spy.rule("hang", json!("pack-objects"));
    let start = Instant::now();
    assert_failed("the control hangs", &mem.repo.gc());
    assert!(start.elapsed() >= CUT_OFF);
    assert!(start.elapsed() < Duration::from_secs(40), "the time is one");
    assert_eq!(tested(&spy), [r.last().to_string()]);
    assert_let_be("the control hangs", &r, &spy, &mem, &[1]);
}

#[test]
fn t199_a_control_that_fails() {
    for code in [128, 1] {
        let what = format!("the control exits {code}");
        let (r, spy) = damaged("rj-control-fails");
        let mem = r.lab.begin_on(&spy, Seams::default());
        mem.heard.take();
        spy.on("fail", "pack-objects", &json!(code));
        assert_failed(&what, &mem.repo.gc());
        assert_eq!(tested(&spy), [r.last().to_string()], "{what}");
        assert_let_be(&what, &r, &spy, &mem, &[1]);
    }
}

#[test]
fn t199_a_test_that_hangs() {
    let (r, spy) = damaged("rj-test-hangs");
    let rules = Arc::clone(&spy);
    let seams = watching(Some(CUT_OFF), move |step, _| match step {
        Step::ControlTested => rules.rule("hang", json!("pack-objects")),
        Step::RejectedTested => rules.rule("hang", json!(null)),
        _ => {}
    });
    let mem = r.lab.begin_on(&spy, seams);
    mem.heard.take();
    let start = Instant::now();
    assert_failed("a test hangs", &mem.repo.gc());
    assert!(start.elapsed() < Duration::from_secs(40), "the time is one");
    let ids = [r.last(), r.all[&1]].map(|id| id.to_string());
    assert_eq!(tested(&spy), ids, "no time is left for the second");
    assert_let_be("a test hangs", &r, &spy, &mem, &[1]);
}

#[test]
fn t199_the_control_uses_all_the_time() {
    let (r, spy) = damaged("rj-late");
    let seams = watching(Some(CUT_OFF), |step, _| {
        if step == Step::ControlTested {
            thread::sleep(CUT_OFF);
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    mem.heard.take();
    assert_failed("late", &mem.repo.gc());
    assert_eq!(tested(&spy), [r.last().to_string()]);
    assert_let_be("late", &r, &spy, &mem, &[1]);
}

#[test]
fn t199_a_test_ended_from_outside() {
    let (r, spy) = damaged("rj-test-ended");
    let (wait, ready) = (r.lab.dir.join("wait"), r.lab.dir.join("wait.ready"));
    let rules = Arc::clone(&spy);
    let seams = watching(None, move |step, _| {
        if step == Step::ControlTested {
            rules.on("wait", "pack-objects", &json!(wait));
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    mem.heard.take();
    thread::scope(|s| {
        let run = s.spawn(|| mem.repo.gc());
        wait_until("a test", || ready.exists());
        spy.rule("wait", json!(null));
        let calls = spy.called();
        let test = calls.iter().rfind(|call| call.sub == "pack-objects");
        end_process(test.expect("a test").pid);
        assert_failed("ended", &run.join().expect("join"));
    });
    let ids = [r.last(), r.all[&1], r.all[&2]].map(|id| id.to_string());
    assert_eq!(tested(&spy), ids, "the second is still tested");
    assert_let_be("ended", &r, &spy, &mem, &[1]);
}

#[test]
fn t199_exit_codes_that_are_not_gits_own() {
    thread::scope(|s| {
        for code in [1, 127, 129, 255] {
            s.spawn(move || other_code(code));
        }
    });
}

fn other_code(code: u8) {
    let what = format!("exit {code}");
    let (r, spy) = damaged("rj-code");
    let rules = Arc::clone(&spy);
    let seams = watching(None, move |step, _| match step {
        Step::ControlTested => rules.on("fail", "pack-objects", &json!(code)),
        Step::RejectedTested => rules.rule("fail", json!(null)),
        _ => {}
    });
    let mem = r.lab.begin_on(&spy, seams);
    mem.heard.take();
    let (got, lines) = log_lines(|| mem.repo.gc());
    assert_failed(&what, &got);
    let ids = [r.last(), r.all[&1], r.all[&2]].map(|id| id.to_string());
    assert_eq!(tested(&spy), ids, "{what}");
    assert_let_be(&what, &r, &spy, &mem, &[1]);
    let told = |l: &&String| l.contains(&name(1)) && l.contains(&code.to_string());
    assert_eq!(lines.iter().filter(told).count(), 1, "{what}: {lines:?}");
}

#[test]
fn t199_a_guard_stops_a_test() {
    let (r, spy) = damaged("rj-test-guard");
    let planted = r.lab.planted();
    let seams = watching(None, move |step, _| {
        if step == Step::ControlTested {
            put(&planted, "x");
        }
    });
    let mem = r.lab.begin_on(&spy, seams);
    assert_failed("a guard", &mem.repo.gc());
    assert_eq!(tested(&spy), [r.last().to_string()], "no process");
    assert_eq!(collections(&spy), 1);
    assert_eq!(drops(&spy).len(), 0);
    assert_eq!(numbered_beside(&r), r.refs_without(&[]));
    mem.assert_unavailable("a guard", &r.lab.refused());
}

/// The refs once the planted file is gone, which would point git elsewhere.
fn numbered_beside(r: &Rejects) -> std::collections::BTreeMap<String, String> {
    std::fs::remove_file(r.lab.planted()).expect("the plant");
    numbered(&r.lab)
}
