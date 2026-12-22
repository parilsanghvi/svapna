//! What a start does, step by step, and what it makes of each home (T-M1-33, 60, 61, 63, 65, 112 to 116, 118 to 120, 123 to 125, 173, 175).

use std::os::windows::fs::symlink_file;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::{Action, CommitId, LiveRef, Record, Scope, StateName, Step, UnavailableReason};
use svapna_store::git::GuardCheck;
use svapna_store::layout::{MEMORY_CONFIG, MEMORY_HEAD};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const ZERO: &str = "user/nodes/00000000.md";
const ONE: &str = "user/nodes/11111111.md";
const CONTENTS: UnavailableReason = UnavailableReason::GuardFailed {
    check: GuardCheck::Contents,
};
const NEWER_STATE: &str = "{\"v\":2,\"last\":null,\"pending\":null,\"at\":\"x\"}\n";

#[test]
fn t112_no_git_or_an_old_one() {
    let lab = Lab::fresh("no-git");
    let mem = lab.opening().git(lab.dir.join("git.exe")).open();
    mem.assert_unavailable("no git", &UnavailableReason::GitMissing);
    assert_eq!(snap(&lab.home).len(), 0);

    let spy = lab.spy();
    spy.rule("version", json!("git version 2.45.1.windows.1"));
    let mem = lab.opening().git(spy.located()).open();
    mem.assert_unavailable("an old git", &UnavailableReason::GitTooOld);
    assert_eq!(snap(&lab.home).len(), 0);
    assert_eq!(spy.called().len(), 0);
}

#[test]
fn t113_what_is_beside_the_repo_is_cleaned() {
    let lab = Lab::trusted("clean");
    let before = snap(&lab.victim());
    let tmp = lab.tmp();
    put(&tmp.join("file"), "x");
    put(&tmp.join("read-only"), "x");
    let read_only = tmp.join("read-only");
    let mut rights = std::fs::metadata(&read_only).expect("file").permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&read_only, rights).expect("read-only");
    put(&tmp.join("a").join("b").join("c"), "x");
    junction(&tmp.join("junction"), &lab.victim());
    let victim = lab.victim().join("v.txt");
    std::fs::hard_link(&victim, tmp.join("hard")).expect("a hard link");
    if symlink_file(&victim, tmp.join("symbolic")).is_err() {
        println!("no symbolic link: this PC doesn't allow them");
    }
    put(&lab.home.join("memory.git.init-abc").join("x"), "x");
    junction(&lab.home.join("memory.git.init-def"), &lab.victim());
    put(&lab.home.join("another").join("x"), "x");

    let mem = lab.open();
    mem.assert_ok("cleaned", lab.mem.commit);
    lab.assert_tmp_empty("cleaned");
    let left = snap(&lab.home);
    assert!(!left.keys().any(|name| name.contains("init-")));
    assert!(lab.home.join("another").join("x").exists());
    assert_eq!(snap(&lab.victim()), before);
}

#[test]
fn t113_a_home_that_is_a_link() {
    let mut lab = Lab::fresh("linked-home");
    let real = lab.dir.join("realhome");
    std::fs::rename(&lab.home, &real).expect("the real home");
    junction(&lab.home, &real);
    let link = std::mem::replace(&mut lab.home, real);
    std::fs::create_dir(lab.dir.join("spare")).expect("a folder");
    let linked = Lab {
        dir: lab.dir.join("spare"),
        home: link,
        mem: lab.mem.clone(),
    };
    let mem = linked.open();
    mem.assert_ok("a linked home", first_commit(t0()));
    let commit = mem.wrote(&one("NODE-TEXT-90"), Action::Create);
    let info = svapna_winsys::fsinfo::entry_info(&lab.repo()).expect("memory.git");
    assert!(info.is_directory() && !info.is_reparse_point());
    assert!(lab.tmp().is_dir());
    lab.assert_recorded("a linked home", Some(commit), None);
    drop(mem);
    linked.open().assert_ok("again", commit);
}

/// An empty repo whose `live` is this commit, with no state file.
fn on(lab: &Lab, commit: CommitId) {
    lab.set_live(commit);
    let _ = std::fs::remove_file(lab.state_file());
}

fn unavailable(lab: &Lab, what: &str, reason: &UnavailableReason) {
    let held = || {
        let mut held = snap(&lab.home);
        held.remove("memory-tmp");
        held
    };
    let before = held();
    let mem = lab.open();
    mem.assert_unavailable(what, reason);
    assert_eq!(held(), before, "{what}: nothing is made");
}

#[test]
fn t114_which_start() {
    let first = first_commit(t0());
    let lab = Lab::fresh("which");
    lab.open().assert_ok("nothing yet", first);

    let missing = &UnavailableReason::RepoMissing;
    let lab = Lab::fresh("no-repo");
    lab.record(Some(commit_id(H1)), None);
    unavailable(&lab, "no repo", missing);
    put(&lab.state_file(), "not json");
    unavailable(&lab, "no repo, a damaged state file", missing);
    let newer = UnavailableReason::NewerFormat {
        path: "memory.state.json".to_owned(),
    };
    put(&lab.state_file(), NEWER_STATE);
    unavailable(&lab, "no repo, a newer state file", &newer);

    let lab = Lab::trusted("both");
    let state = lab.state_text();
    lab.open().assert_ok("a repo and its state", lab.mem.commit);
    assert_eq!(lab.state_text(), state);

    let lab = Lab::fresh("adopt");
    drop(lab.open());
    for damaged in [false, true] {
        let what = if damaged {
            "a damaged state file"
        } else {
            "no state file"
        };
        std::fs::remove_file(lab.state_file()).expect("the state file");
        if damaged {
            put(&lab.state_file(), "{");
        }
        lab.open().assert_ok(what, first);
        lab.assert_recorded(what, Some(first), None);
    }

    let lab = Lab::new("content");
    let mem = lab.open();
    mem.assert_held("content", LiveRef::At(lab.mem.commit), None);
    assert!(!lab.state_file().exists());
}

#[test]
fn t115_only_an_empty_first_commit_is_adopted() {
    let lab = Lab::new("strict");
    let empty = lab.object("tree", b"");
    let files = hash_of(&lab.hg(&["rev-parse", "refs/heads/live^{tree}"]));
    let raw =
        |tree, parents: &[CommitId], text: &str| lab.raw_commit(tree, parents, text.as_bytes());
    let by_user = INIT.replace("Actor: svapna", "Actor: user");
    let first = raw(empty, &[], INIT);
    assert_ne!(first, first_commit(t0()), "another date");
    let rows = [
        ("one more line", raw(empty, &[], &format!("{INIT}\n"))),
        ("another actor", raw(empty, &[], &by_user)),
        ("a parent", raw(empty, &[first], INIT)),
        ("files", raw(files, &[], INIT)),
    ];
    for (what, commit) in rows {
        on(&lab, commit);
        lab.open().assert_held(what, LiveRef::At(commit), None);
        assert!(!lab.state_file().exists(), "{what}");
    }
    on(&lab, first);
    lab.open().assert_ok("another date", first);
    lab.assert_recorded("another date", Some(first), None);
}

#[test]
fn t33_t60_t116_a_first_start() {
    let lab = Lab::fresh("first");
    let spy = lab.spy();
    spy.rule("look", json!([lab.repo(), lab.state_file()]));
    let gate = Gate::default();
    let seams = gate.after(Step::RepoMade);
    let mem = lab.opening().git(spy.located()).seams(seams).open();
    gate.wait();
    let made: Vec<_> = std::fs::read_dir(&lab.home)
        .expect("home")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.display().to_string().contains("memory.git.init-"))
        .collect();
    assert_eq!(made.len(), 1);
    let read = |name: &str| std::fs::read(made[0].join(name)).expect(name);
    assert_eq!(read("config"), MEMORY_CONFIG.as_bytes());
    assert_eq!(read("HEAD"), MEMORY_HEAD.as_bytes());
    for name in ["hooks", "info", "description"] {
        assert!(
            !made[0].join(name).exists(),
            "{name}: nothing from a template"
        );
    }
    gate.open();

    let first = first_commit(t0());
    mem.assert_ok("a first start", first);
    mem.reader.read_tree(first, far()).expect("the tree");
    let calls = spy.called();
    let subs: Vec<&str> = calls.iter().map(|c| c.sub.as_str()).collect();
    let want = ["init", "hash-object", "commit-tree", "update-ref"];
    assert_eq!(subs[..4], want);
    assert!(subs[4..].iter().all(|sub| *sub == "cat-file"), "{subs:?}");
    for flag in ["--bare", "--object-format=sha256"] {
        assert!(
            calls[0].args.iter().any(|a| a == flag),
            "{:?}",
            calls[0].args
        );
    }
    let template = calls[0]
        .args
        .iter()
        .find_map(|a| a.strip_prefix("--template="));
    let template = template.expect("a template");
    assert!(std::path::Path::new(template).starts_with(lab.tmp()));
    let folder = made[0].display().to_string();
    for call in &calls[..4] {
        assert!(call.args.iter().any(|a| a.contains(&folder)), "{call:?}");
        assert_eq!(call.there, [] as [String; 0], "{call:?}");
    }
    let zeros = "0".repeat(64);
    let moved = ["--no-deref", "refs/heads/live", &first.to_string(), &zeros];
    assert!(calls[3].args.ends_with(&moved.map(str::to_owned)));
    for session in &calls[4..] {
        assert_eq!(session.there.len(), 2, "{session:?}");
    }
    assert_eq!(lab.message(first), INIT);
    assert_eq!(lab.header(first).len(), 3, "no parent");
    assert_eq!(lab.tree(first).len(), 0);
    lab.assert_recorded("a first start", Some(first), None);
    lab.assert_tmp_empty("a first start");
    lab.assert_sound("a first start");
}

/// The locks a killed git leaves, all planted.
fn plant_locks(lab: &Lab) -> Vec<std::path::PathBuf> {
    let repo = lab.repo();
    let names = [
        "refs/heads/live.lock",
        "packed-refs.lock",
        "gc.pid",
        "refs/svapna/kept/1.lock",
    ];
    names
        .map(|name| {
            let at = repo.join(name);
            put(&at, "");
            at
        })
        .to_vec()
}

fn refuses(lab: &Lab, args: &[&str], says: &str) {
    let mut cmd = std::process::Command::new(real_inner());
    let out = cmd
        .arg(format!("--git-dir={}", lab.repo().display()))
        .args(args)
        .output()
        .expect("git");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && said.contains(says),
        "{args:?}: {said}"
    );
}

#[test]
fn t60_t118_stale_locks() {
    let lab = Lab::trusted("locks");
    let next = lab.outside().to_string();
    let repo = lab.repo();
    let ref_lock = repo.join("refs/heads/live.lock");
    put(&ref_lock, "");
    refuses(
        &lab,
        &["update-ref", "refs/heads/live", &next],
        "File exists",
    );
    std::fs::remove_file(&ref_lock).expect("the lock");
    put(&repo.join("packed-refs.lock"), "");
    refuses(&lab, &["pack-refs", "--all"], "File exists");
    std::fs::remove_file(repo.join("packed-refs.lock")).expect("the lock");

    let locks = plant_locks(&lab);
    let spy = lab.spy();
    spy.rule("look", json!(locks));
    let mem = lab.opening().git(spy.located()).open();
    mem.assert_ok("the locks", lab.mem.commit);
    for lock in &locks {
        assert!(!lock.exists(), "{lock:?}");
    }
    let calls = spy.called();
    assert!(!calls.is_empty());
    for call in calls {
        assert_eq!(call.there.len(), 0, "{}", call.sub);
    }
    mem.wrote(&one("NODE-TEXT-91"), Action::Create);
    lab.hg(&["pack-refs", "--all"]);
    drop(mem);

    plant_locks(&lab);
    put(&repo.join("objects/info/alternates"), "x\n");
    spy.forget();
    let mem = lab.opening().git(spy.located()).open();
    mem.assert_unavailable("alternates", &CONTENTS);
    for lock in &locks {
        assert!(lock.exists(), "{lock:?}");
    }
    assert_eq!(spy.called().len(), 0);
}

type Damage = fn(&Lab) -> CommitId;

/// A commit after MR-3 as svapna would leave it, with one blob of its own.
fn next(lab: &Lab) -> CommitId {
    lab.outside()
}

/// Every way the commit of a cut write can fail its probe (T-M1-63, 65, 120).
const BROKEN: [(&str, Damage); 12] = [
    ("no parent", |lab| lab.outside_from_nothing()),
    ("another parent", |lab| {
        let one = lab.outside_with("one");
        let change = put_file(ZERO, node("00000000", "two"));
        lab.import(&[NewCommit::new(From::At(one), "two", vec![change])])[0]
    }),
    ("two parents", |lab| {
        let one = lab.outside();
        let tree = lab.hg(&["rev-parse", &format!("{one}^{{tree}}")]);
        lab.raw_commit(hash_of(&tree), &[lab.mem.commit, one], b"two\n")
    }),
    ("a blob is gone", |lab| {
        let commit = loose_next(lab);
        std::fs::remove_file(lab.loose(lab.id_at(commit, ZERO))).expect("the blob");
        commit
    }),
    ("a blob is another", |lab| {
        let commit = loose_next(lab);
        let other = lab.object("blob", b"other");
        lab.put_in_place_of(lab.id_at(commit, ZERO), other);
        commit
    }),
    ("a blob is cut short", |lab| {
        let commit = loose_next(lab);
        lab.damage(lab.id_at(commit, ZERO), |bytes| {
            let middle = bytes.len() / 2;
            bytes[middle..].fill(0xff);
        });
        commit
    }),
    ("it is a blob", |lab| CommitId(lab.object("blob", b"x"))),
    ("it is gone", |_| commit_id(H2)),
    ("a file over its cap", |lab| {
        let room = 65_537 - node("00000000", "").len();
        let big = node("00000000", &"x".repeat(room));
        let change = put_file(ZERO, big);
        lab.import(&[NewCommit::new(
            From::At(lab.mem.commit),
            "big",
            vec![change],
        )])[0]
    }),
    ("a tree over its cap", |lab| {
        let blob = lab.object("blob", b"x");
        let names: Vec<String> = (0..60_000).map(|n| format!("{n:0>100}")).collect();
        let entries: Vec<_> = names
            .iter()
            .map(|n| ("100644", n.as_bytes(), blob))
            .collect();
        let tree = lab.raw_tree(&entries);
        lab.raw_commit(tree, &[lab.mem.commit], b"wide\n")
    }),
    ("a file that doesn't parse", |lab| {
        let change = put_file(ZERO, "text\n");
        lab.import(&[NewCommit::new(
            From::At(lab.mem.commit),
            "text",
            vec![change],
        )])[0]
    }),
    ("a newer file", |lab| {
        let newer = node("00000000", "x").replacen("v = 1\n", "v = 2\n", 1);
        let change = put_file(ZERO, newer);
        lab.import(&[NewCommit::new(
            From::At(lab.mem.commit),
            "newer",
            vec![change],
        )])[0]
    }),
];

/// The same with every object of the commit a loose file.
fn loose_next(lab: &Lab) -> CommitId {
    let mut files = lab.mem.files.clone();
    files.insert(ZERO.to_owned(), node("00000000", &"long text ".repeat(400)));
    let blob = lab.object("blob", files[ZERO].as_bytes());
    let index = lab.dir.join("index");
    let run = |args: &[&str]| {
        let mut cmd = std::process::Command::new(real_inner());
        let out = cmd
            .env("GIT_INDEX_FILE", &index)
            .arg(format!("--git-dir={}", lab.repo().display()))
            .args(args)
            .output()
            .expect("git");
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout)
            .expect("text")
            .trim()
            .to_owned()
    };
    run(&["read-tree", &lab.mem.commit.to_string()]);
    run(&[
        "update-index",
        "--cacheinfo",
        &format!("100644,{blob},{ZERO}"),
    ]);
    let tree = run(&["write-tree"]);
    lab.raw_commit(hash_of(&tree), &[lab.mem.commit], b"next\n")
}

#[test]
fn t120_t121_the_two_repairs() {
    let lab = Lab::trusted("repair-moved");
    let commit = next(&lab);
    lab.record(Some(lab.mem.commit), Some((commit, lab.mem.commit)));
    lab.set_live(commit);
    let mem = lab.open();
    mem.assert_ok("moved already", commit);
    lab.assert_recorded("moved already", Some(commit), None);
    assert_eq!(mem.hook.take().len(), 1, "only the start check");

    let lab = Lab::trusted("repair-again");
    let base = lab.mem.commit;
    let commit = next(&lab);
    lab.record(Some(base), Some((commit, base)));
    let spy = lab.spy();
    let mem = lab.opening().git(spy.located()).open();
    mem.assert_ok("not moved yet", commit);
    lab.assert_recorded("not moved yet", Some(commit), None);
    assert_eq!(spy.subs(), ["update-ref"]);
    let calls = spy.called();
    let moved = calls
        .iter()
        .find(|c| c.sub == "update-ref")
        .expect("a move");
    let want = [
        "--no-deref".into(),
        "refs/heads/live".into(),
        commit.to_string(),
        base.to_string(),
    ];
    assert!(moved.args.ends_with(&want), "{:?}", moved.args);
    let checked = mem.hook.take();
    assert_eq!(checked.len(), 2, "the probe and the start check");
    for call in &checked {
        assert_eq!(call.files, lab.tree(commit).into_keys().collect::<Vec<_>>());
        assert_eq!((&call.base, &call.refs), (&None, &None));
        assert_eq!(call.values, []);
    }
}

#[test]
fn t63_t65_t120_a_probe_that_fails() {
    thread::scope(|s| {
        for (what, make) in BROKEN {
            s.spawn(move || {
                let lab = Lab::trusted("probe");
                let base = lab.mem.commit;
                let commit = make(&lab);
                lab.record(Some(base), Some((commit, base)));
                let mem = lab.open();
                mem.assert_ok(what, base);
                lab.assert_recorded(what, Some(base), None);
                assert_eq!(lab.live(), base, "{what}");
                mem.wrote(&one("NODE-TEXT-92"), Action::Create);
            });
        }
    });
    let lab = Lab::trusted("probe-hook");
    let base = lab.mem.commit;
    lab.record(Some(base), Some((next(&lab), base)));
    let hook = Arc::new(Hook::default());
    let calls = Mutex::new(0);
    let flag = Arc::clone(&hook);
    hook.find(vec![problem("caps", ZERO)]);
    hook.during(move |_, _| {
        let mut calls = calls.lock().expect("calls");
        *calls += 1;
        if *calls == 2 {
            flag.find(Vec::new());
        }
    });
    let mem = lab.opening().hook(&hook).open();
    mem.assert_ok("the hook refuses it", base);
    lab.assert_recorded("the hook refuses it", Some(base), None);
    assert_eq!(hook.take().len(), 2);
}

#[test]
fn t120_an_outside_state_only_clears_pending() {
    let lab = Lab::new("not-a-write");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let commit = next(&lab);
    let other = lab.outside_with("other");
    let held = |what: &str, last: Option<CommitId>, base: CommitId, at: LiveRef| {
        lab.record(last, Some((commit, base)));
        spy.forget();
        let mem = lab.opening().git(spy.located()).open();
        mem.assert_held(what, at, last);
        lab.assert_recorded(what, last, None);
        assert_eq!(spy.subs(), [] as [&str; 0], "{what}");
        let checks = mem.hook.take().len();
        assert_eq!(checks, usize::from(last.is_some()), "{what}");
    };
    let at = LiveRef::At(live);
    held("an interrupted acknowledge", Some(other), live, at);
    held("the same with nothing trusted", None, live, at);
    lab.set_live(other);
    held("a third commit", Some(live), live, LiveRef::At(other));
    put(&lab.live_file(), "x\n");
    held("other content", Some(live), live, LiveRef::Foreign);
    std::fs::remove_file(lab.live_file()).expect("live");
    held("no ref", Some(live), live, LiveRef::Absent);
}

#[test]
fn t61_t123_the_start_check() {
    let lab = Lab::trusted("start-check");
    let live = lab.mem.commit;
    let hook = Arc::new(Hook::default());
    let unparsed = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&unparsed);
    hook.during(move |view, _| {
        let mut seen = seen.lock().expect("seen");
        seen.clear();
        for path in view.files().keys() {
            match view.record(path).expect("a record") {
                None => seen.push(path.to_string()),
                Some(Record::Tombstone(_)) => assert!(path.as_str().contains("/tombstones/")),
                Some(Record::Node(_)) => assert!(!path.as_str().contains("/tombstones/")),
            }
        }
    });
    let start = || lab.opening().hook(&hook).open();
    start().assert_ok("clean", live);
    let all: Vec<String> = lab.mem.files.keys().cloned().collect();
    let whole = Checked {
        files: all.clone(),
        base: None,
        values: Vec::new(),
        refs: None,
    };
    assert_eq!(hook.take(), [whole.clone()]);
    assert_eq!(*unparsed.lock().expect("seen"), [] as [String; 0]);

    let flagged = problem("caps", ONE);
    hook.find(vec![flagged.clone()]);
    let failed = |problems| UnavailableReason::StartCheckFailed { problems };
    let mem = start();
    mem.assert_unavailable("the hook", &failed(vec![flagged.clone()]));
    hook.take();

    let changed = |changes| {
        let new = lab.import(&[NewCommit::new(From::At(live), "changed", changes)])[0];
        lab.set_live(new);
        lab.record(Some(new), None);
    };
    let crlf = node("00000000", "x").replace('\n', "\r\n");
    changed(vec![put_file(ZERO, &crlf)]);
    let mem = start();
    let status = mem.repo.status();
    let Some(UnavailableReason::StartCheckFailed { problems }) = status.reason.clone() else {
        panic!("{status:?}");
    };
    let got: Vec<_> = problems.iter().map(|p| (p.code, p.path.as_str())).collect();
    assert_eq!(got, [("notCanonical", ZERO), ("caps", ONE)]);
    assert!(status.can_start_fresh);
    assert_eq!(hook.take(), [whole]);
    assert_eq!(*unparsed.lock().expect("seen"), [ZERO]);

    let newer = node("11111111", "x").replacen("v = 1\n", "v = 2\n", 1);
    changed(vec![put_file(ZERO, &crlf), put_file(ONE, newer)]);
    hook.find(vec![problem("caps", "user/root.md")]);
    let reason = UnavailableReason::NewerFormat {
        path: ONE.to_owned(),
    };
    start().assert_unavailable("a newer file", &reason);
    hook.take();
    hook.find(Vec::new());

    lab.record(Some(live), None);
    let outside = lab.live();
    start().assert_held("an outside commit", LiveRef::At(outside), Some(live));
    let checked = hook.take();
    assert_eq!(checked.len(), 1);
    assert_eq!(checked[0].files, all);
    lab.record(None, None);
    start().assert_held("nothing trusted", LiveRef::At(outside), None);
    assert_eq!(hook.take(), []);
}

#[test]
fn t61_a_trusted_object_that_was_replaced() {
    let corrupt = UnavailableReason::CorruptObject;
    for tree in [false, true] {
        let lab = Lab::trusted("replaced");
        let commit = loose_next(&lab);
        lab.set_live(commit);
        lab.record(Some(commit), None);
        lab.open().assert_ok("whole", commit);
        let what = if tree { "a tree" } else { "a blob" };
        if tree {
            let at = format!("{commit}:user/nodes");
            let nodes = hash_of(&lab.hg(&["rev-parse", &at]));
            let blob = lab.object("blob", node("00000000", "planted").as_bytes());
            let other = lab.raw_tree(&[("100644", b"00000000.md", blob)]);
            lab.put_in_place_of(nodes, other);
        } else {
            let other = lab.object("blob", node("00000000", "planted").as_bytes());
            lab.put_in_place_of(lab.id_at(commit, ZERO), other);
        }
        let shown = lab.hg(&["cat-file", "-p", &format!("{commit}:{ZERO}")]);
        assert!(
            shown.contains("planted"),
            "git itself shows the other bytes"
        );
        lab.open().assert_unavailable(what, &corrupt);
    }
}

#[test]
fn t124_t173_t175_calls_made_before_the_start_ends() {
    let lab = Lab::trusted("early");
    let live = lab.mem.commit;
    let hook = Arc::new(Hook::default());
    let gate = Gate::default();
    let (inside, on) = (gate.clone(), Arc::new(Mutex::new(None)));
    let ran_on = Arc::clone(&on);
    hook.during(move |_, _| {
        ran_on
            .lock()
            .expect("on")
            .get_or_insert(thread::current().id());
        inside.pass();
    });
    let mem = lab.opening().hook(&hook).open();
    gate.wait();
    assert_ne!(*on.lock().expect("on"), Some(thread::current().id()));
    let (r, user) = (&mem.reader, Scope::User);
    let node = || id("p8d2r7wc");
    let at = path("user/nodes/p8d2r7wc.md");
    for ms in [0, 300] {
        assert_not_now("trusted_commit", &r.trusted_commit(within(ms)));
        assert_not_now("read_tree", &r.read_tree(live, within(ms)));
        assert_not_now(
            "read_node",
            &r.read_node(live, Scope::User, node(), within(ms)),
        );
        assert_not_now(
            "read_bench",
            &r.read_bench(live, Scope::User, node(), within(ms)),
        );
        assert_not_now(
            "read_tombstones",
            &r.read_tombstones(live, &user, within(ms)),
        );
        assert_not_now("read_blob", &r.read_blob(live, &at, within(ms)));
        assert_not_now("history", &r.history(live, &at, 5, within(ms)));
        assert_not_now("check_live", &r.check_live(within(ms)));
    }
    assert_eq!(mem.heard.take(), [], "giving up changes nothing");
    thread::scope(|s| {
        let status = s.spawn(|| mem.repo.status());
        let tree = s.spawn(|| r.read_tree(live, far()));
        let read = s.spawn(|| r.read_node(live, Scope::User, node(), far()));
        let check = s.spawn(|| r.check_live(far()));
        let again = s.spawn(|| mem.repo.recheck(None));
        let write = s.spawn(|| mem.write_on(live, &one("NODE-TEXT-93"), Action::Create));
        thread::sleep(Duration::from_millis(300));
        assert!(!status.is_finished() && !tree.is_finished() && !read.is_finished());
        assert!(!check.is_finished() && !again.is_finished() && !write.is_finished());
        gate.open();
        assert_eq!(status.join().expect("join").state, StateName::Ok);
        let tree = tree.join().expect("join").expect("the tree");
        assert_eq!(tree.files.len(), lab.mem.files.len());
        assert_eq!(read.join().expect("join").expect("the node"), n_min());
        let check = check.join().expect("join").expect("the check");
        assert_eq!(check.state, StateName::Ok);
        assert_eq!(again.join().expect("join").state, StateName::Ok);
        let commit = write.join().expect("join").expect("the write");
        mem.assert_ok("after the start", commit);
    });
}

#[test]
fn t125_how_long_the_start_check_takes() {
    let lab = Lab::trusted("many");
    let changes = (0..5_000)
        .map(|n| {
            let id = format!("{n:08}");
            put_file(&format!("user/nodes/{id}.md"), node(&id, "NODE-TEXT-94"))
        })
        .collect();
    let commit = lab.import(&[NewCommit::new(From::At(lab.mem.commit), "many", changes)])[0];
    lab.set_live(commit);
    lab.record(Some(commit), None);
    let times = [(); 3].map(|()| {
        let began = Instant::now();
        let mem = lab.open();
        mem.assert_ok("5,000 nodes", commit);
        began.elapsed()
    });
    println!("starts on 5,000 nodes: {times:?}");
}
