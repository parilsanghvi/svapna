//! The slowest git call of some work, on one thread and on two (T-PERF-137 to 140, perf-speed-tests.md; perf Z0.2).

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::time::Duration;

use serde_json::json;
use svapna_store::git::run::{At, Call, Git, GitFail, Slowest, beside, slowest_in, starts};

use crate::h::{Lab, harness_git};

/// The hung call's limit, far above a call that answers at once.
const SLOW: Duration = Duration::from_secs(4);

/// A git whose `status` and `log` hang until their limit and whose `add` and `write-tree` answer at once.
fn git(lab: &Lab) -> Git {
    let spy = lab.spy(false);
    spy.rules(&json!([
        { "sub": "status", "hang": true },
        { "sub": "log", "hang": true },
        { "sub": "add", "fake": true },
        { "sub": "write-tree", "fake": true, "exit": 1 },
    ]));
    harness_git(lab, spy.located())
}

fn quick(git: &Git, sub: &str) {
    git.run(At::Nowhere, Call::new([sub]))
        .expect("a quick call");
}

fn hung(git: &Git, sub: &str, limit: Duration) {
    let out = git.run(At::Nowhere, Call::new([sub]).timeout(limit));
    assert!(matches!(out, Err(GitFail::Timeout)), "{out:?}");
}

fn assert_slow(what: &str, slowest: Option<Slowest>) {
    let slowest = slowest.unwrap_or_else(|| panic!("{what}: no call"));
    assert_eq!(slowest.call, "status", "{what}");
    assert!(slowest.took >= SLOW, "{what}: {slowest:?}");
}

/// T-PERF-136 e and 137 b: the longest call is the answer wherever it comes, also when it timed out.
#[test]
fn perf136_the_longest_in_any_order() {
    let lab = Lab::new("perf136");
    let git = git(&lab);
    let short = Duration::from_secs(1);
    let ((), last) = slowest_in(|| {
        quick(&git, "add");
        hung(&git, "log", short);
        hung(&git, "status", SLOW);
    });
    assert_slow("the longest last", last);
    let ((), first) = slowest_in(|| {
        hung(&git, "status", SLOW);
        hung(&git, "log", short);
        quick(&git, "write-tree");
    });
    assert_slow("the longest first", first);
}

/// T-PERF-138: a call on the helper thread, or on that one's own helper, is this thread's, and so is a slower one here.
#[test]
fn perf138_both_threads_count() {
    let lab = Lab::new("perf138");
    let git = git(&lab);
    let slow = || hung(&git, "status", SLOW);
    let add = || quick(&git, "add");
    let before = starts();
    let (_, there) = slowest_in(|| beside(add, slow));
    assert_slow("on the helper", there);
    assert_eq!(starts() - before, 2);
    let (_, here) = slowest_in(|| beside(slow, add));
    assert_slow("on this thread", here);
    let (_, nested) = slowest_in(|| beside(add, || beside(add, slow)));
    assert_slow("on the helper's helper", nested);
    assert_eq!(starts() - before, 7);
}

/// T-PERF-139: work names its own calls only; work around it still has them.
#[test]
fn perf139_each_work_has_its_own() {
    let lab = Lab::new("perf139");
    let git = git(&lab);
    let (inner, outer) = slowest_in(|| {
        hung(&git, "status", SLOW);
        let ((), next) = slowest_in(|| quick(&git, "add"));
        let ((), none) = slowest_in(|| ());
        (next, none)
    });
    let (next, none) = inner;
    assert_eq!(next.expect("a call").call, "add");
    assert_eq!(none, None, "no git call");
    assert_slow("the work around", outer);
    assert_eq!(slowest_in(|| ()).1, None, "nothing is left over");
}

/// T-PERF-137 d and 140: a call that can't start has a name too, which is its subcommand alone and never another argument.
#[test]
fn perf140_only_a_plain_subcommand() {
    let lab = Lab::new("perf140");
    let git = harness_git(&lab, lab.dir.join("no-such-git.exe"));
    let named = |call: Call<'_>| {
        let before = starts();
        let (out, slowest) = slowest_in(|| git.run(At::Nowhere, call));
        assert!(matches!(out, Err(GitFail::Missing)), "{out:?}");
        assert_eq!(starts() - before, 1);
        slowest.expect("a failed start is a call").call
    };
    for sub in ["add", "--version", "cat-file"] {
        assert_eq!(named(Call::new([sub, "PERFPATH"])), sub);
    }
    assert_eq!(named(Call::new(["add"]).config("a.b=PERFPATH")), "add");
    let odd = [
        "Add", "add2", "add x", "a\\b", "a/b", "c:", "a.b", "--a=b", "\u{e4}dd",
    ];
    for sub in odd {
        assert_eq!(named(Call::new([sub])), "other", "{sub}");
    }
    assert_eq!(named(Call::new([OsString::from_wide(&[0xd800])])), "other");
    assert_eq!(named(Call::new([""; 0])), "other", "no argument");
    let pair = ["-c", "a.b=PERFPATH", "init", "--quiet"];
    assert_eq!(named(Call::new(pair)), "init", "a config pair comes first");
}
