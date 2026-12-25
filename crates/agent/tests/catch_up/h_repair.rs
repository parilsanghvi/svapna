//! The order of a take, a failure and a crash at each step, and the repair: T-CU-42 to 45 and 69.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use serde_json::{Value, json};
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::{self, BringError, CatchUpLimits, WorkspaceError};
use svapna_protocol::WorkspaceState;
use svapna_store::StoreError;

use crate::b_branch::X;
use crate::c::*;
use crate::g_take::remove_object;
use crate::local::{brief, reads};

const LEFT: &[(&str, &str)] = &[(".env", "secret")];

fn want() -> Want<'static> {
    Want {
        left: LEFT,
        ..user_want()
    }
}

/// DONE1 with USER's edits and a new `.env`.
fn ready(label: &str) -> (W, String) {
    let (w, tip) = done1(label);
    w.user_edits();
    put(&w.lab.repo, ".env", "a=1\n");
    (w, tip)
}

/// The copy's movable parts at one moment.
struct Img {
    head: String,
    index: Vec<u8>,
    own: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

fn img(w: &W) -> Img {
    Img {
        head: w.lab.hg(&w.clone, &["rev-parse", "HEAD"]),
        index: read(&w.clone.join(".git/index")),
        own: read(&w.own_index()),
        files: files_but_git(&w.clone),
    }
}

fn point(w: &W, commit: &str) {
    let name = w.lab.hg(&w.clone, &["symbolic-ref", "HEAD"]);
    w.lab
        .hg(&w.clone, &["update-ref", "--no-deref", &name, commit]);
}

fn put_files(w: &W, files: &BTreeMap<String, Vec<u8>>) {
    for path in files_but_git(&w.clone).keys() {
        if !files.contains_key(path) {
            rm(&w.clone.join(path));
        }
    }
    for (path, bytes) in files {
        put(&w.clone, path, bytes);
    }
}

/// What a step of a take must find: the ref, the records, the copy and the note.
#[derive(Debug, PartialEq)]
struct Seen {
    step: String,
    own_ref: bool,
    kinds: Vec<String>,
    head: String,
    files: BTreeMap<String, Vec<u8>>,
    index: Vec<u8>,
    own: Vec<u8>,
    notes: usize,
    events: usize,
}

/// T-CU-42: each step of a take finds the ones before it done and the ones after it not begun (R1).
#[test]
fn t42_the_order() {
    let (w, tip) = ready("cu42");
    let old = img(&w);
    let (git, home, clone) = (w.quick(), w.lab.home.clone(), w.clone.clone());
    let (chat, index) = (w.chat.clone(), w.own_index());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let list = seen.clone();
    let hook = on_step(move |step| {
        let copy = Quick {
            dir: clone.clone(),
            ..git.clone()
        };
        let lines = |path: &Path| -> Vec<Value> {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let parsed = text.lines().map(serde_json::from_str);
            parsed.map(|v| v.expect("json")).collect()
        };
        let of = |all: &[Value], kind: &str| all.iter().filter(|r| r["type"] == kind).count();
        let tasks = lines(&svapna_store::layout::tasks_path(&home, &chat));
        let messages = lines(&svapna_store::layout::messages_path(&home, &chat));
        let refs = copy.git(&["for-each-ref", "--format=%(refname)"]);
        list.borrow_mut().push(Seen {
            step: format!("{step:?}"),
            own_ref: refs.contains("refs/svapna/caught-up"),
            kinds: tasks
                .iter()
                .filter_map(|r| r["type"].as_str())
                .filter(|k| matches!(*k, "catchUpStarted" | "caughtUp"))
                .map(str::to_owned)
                .collect(),
            head: copy.git(&["rev-parse", "HEAD"]),
            files: files_but_git(&clone),
            index: read(&clone.join(".git/index")),
            own: std::fs::read(&index).unwrap_or_default(),
            notes: of(&messages, "harnessNote"),
            events: of(&messages, "caughtUp"),
        });
    });
    let up = w.catch();
    drop(hook);
    let base = w.taken(&up, Some(&tip), &want());
    let seen = seen.take();
    let steps: Vec<&str> = seen.iter().map(|s| s.step.as_str()).collect();
    let tail = ["Looked", "Committed", "Started", "Moved", "Noted", "Stored"];
    assert_eq!(steps[steps.len() - 6..], tail);
    let reading = &steps[..steps.len() - 6];
    assert!(reading.len() == 4 && reading.iter().all(|s| s.starts_with("Reading")));
    let new = img(&w);
    for s in &seen {
        let what = &s.step;
        let is = |names: &[&str]| names.iter().any(|n| what.starts_with(n));
        let moved = is(&["Moved", "Noted", "Stored"]);
        assert_eq!(s.own_ref, moved || is(&["Committed", "Started"]), "{what}");
        let kinds: &[&str] = if is(&["Stored"]) {
            &["catchUpStarted", "caughtUp"]
        } else if moved || is(&["Started"]) {
            &["catchUpStarted"]
        } else {
            &[]
        };
        assert_eq!(s.kinds, kinds, "{what}");
        let at = if moved { &new } else { &old };
        assert_eq!(s.head, at.head, "{what}: the branch");
        assert_eq!(s.files, at.files, "{what}: the files");
        assert_eq!(s.index, at.index, "{what}: git's index");
        if moved {
            assert_eq!(s.own, at.own, "{what}: svapna's index");
        }
        assert_eq!(s.notes, usize::from(is(&["Noted", "Stored"])), "{what}");
        assert_eq!(s.events, 0, "{what}: the event is last");
    }
    assert_eq!(new.head, base);
}

/// The places of a take's calls: the first that writes to the copy and the last that writes files.
fn take_calls(label: &str) -> (Vec<Value>, usize, usize) {
    let (w, tip) = ready(label);
    let (up, spy) = w.catch_spied(&json!({}));
    w.taken(&up, Some(&tip), &want());
    let calls = spy.calls();
    let has = |c: &Value, sub: &str, arg: &str| {
        let args = c["args"].as_array().expect("args");
        c["sub"] == sub && args.iter().any(|a| a == arg)
    };
    let first = calls.iter().position(|c| has(c, "hash-object", "-w"));
    let files = calls.iter().rposition(|c| c["sub"] == "checkout-index");
    (calls, first.expect("blobs"), files.expect("the files"))
}

/// A spy whose call `k` of a run like `calls` fails without running.
fn failing(w: &W, calls: &[Value], k: usize) -> Spy {
    let sub = &calls[k]["sub"];
    let nth = calls[..=k].iter().filter(|c| c["sub"] == *sub).count();
    let hook = json!({ "sub": sub, "nth": nth, "real": false, "exit": 1 });
    w.lab.spy(&json!({ "hooks": [hook] }))
}

/// T-CU-43 a, c: any call in the copy that fails up to the ref, or while the copy moves, leaves the copy as it was (R2); a failed read of the folder only makes the look start again, and an index that can't be read is made anew.
#[test]
fn t43_a_c_a_call_that_fails() {
    let (calls, first, files) = take_calls("cu43dry");
    let in_folder = |c: &Value| c["args"].to_string().contains("repo\"");
    for k in (first..=files).filter(|k| !in_folder(&calls[*k])) {
        let what = format!("call {k}, {}", calls[k]["sub"]);
        let (w, tip) = ready(&format!("cu43x{k}"));
        let before = w.copy();
        let spy = failing(&w, &calls, k);
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let up = w.catch_with(&env, CatchUpLimits::default());
        let seen = spy.calls();
        let same = |c: &&Value| c["sub"] == calls[k]["sub"];
        let nth = calls[..=k].iter().filter(same).count();
        let failed = (0..seen.len()).filter(|n| same(&&seen[*n])).nth(nth - 1);
        let failed = failed.unwrap_or_else(|| panic!("{what}: {:?}", brief(&seen)));
        let is_ref = |c: &Value| c["args"].to_string().contains("refs/svapna/caught-up");
        let referred = seen[..failed].iter().any(is_ref);
        if calls[k]["args"].to_string().contains("\"--reset\"") {
            w.taken(&up, Some(&tip), &want());
            continue;
        }
        let end = json!(up.events.last());
        assert_eq!(end["type"], "catchUpSkipped", "{what}: {:?}", calls[k]);
        w.is_skip(&up, "failed", None, &[]);
        assert_eq!(w.copy(), before, "{what}");
        assert!(w.notes("caughtUp").is_empty(), "{what}");
        let started = w.recs("catchUpStarted").len();
        assert_eq!(started, usize::from(referred), "{what}");
        assert!(w.repair_take().is_empty(), "{what}: nothing to repair");
        w.taken(&w.catch(), Some(&tip), &want());
    }
}

/// T-CU-43 b: when `catchUpStarted` can't be stored the copy isn't touched and no ref stays.
#[test]
fn t43_b_the_record_cannot_be_stored() {
    let (w, tip) = ready("cu43b");
    let before = w.copy();
    let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let held = Rc::new(RefCell::new(None));
    let lock = held.clone();
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Committed {
            *lock.borrow_mut() = Some(lock_writes(&tasks));
        }
    });
    let _ = w.catch_raw(&w.lab.env, CatchUpLimits::default(), None);
    drop(hook);
    assert!(held.take().is_some(), "the control");
    assert!(w.recs("catchUpStarted").is_empty());
    assert!(!w.has_own_ref());
    assert_eq!(w.copy(), before);
    w.taken(&w.catch(), Some(&tip), &want());
}

/// T-CU-43 c, 45 g: a file of the copy another program has open while the copy moves.
#[test]
fn t43_c_a_locked_file_in_the_copy() {
    let (w, tip) = ready("cu43c");
    let before = w.copy();
    let file = w.clone.join("src/b.txt");
    let held = Rc::new(RefCell::new(None));
    let lock = held.clone();
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Started {
            *lock.borrow_mut() = Some(lock_all(&file));
        }
    });
    let up = w.catch_moving();
    drop(hook);
    drop(held.take().expect("the control"));
    w.is_skip(&up, "failed", None, &[]);
    assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Ready);
    assert_eq!(w.copy(), before, "back where it was");
    w.taken(&w.catch(), Some(&tip), &want());
}

/// T-CU-43 d, f: when putting it back fails too the copy is damaged; two failures are two lines.
#[test]
fn t43_d_f_the_way_back() {
    let fail =
        |nth: usize| json!({ "sub": "checkout-index", "nth": nth, "real": false, "exit": 1 });
    let (w, _) = ready("cu43d");
    let spy = w.lab.spy(&json!({ "hooks": [fail(1), fail(2)] }));
    let env = w.lab.env_with_git(Some(spy.exe));
    let up = w.catch_with(&env, CatchUpLimits::default());
    w.is_skip(&up, "failed", None, &[]);
    assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Damaged);

    let (w, tip) = ready("cu43f");
    for n in 1..=2 {
        let (up, _) = w.catch_spied(&json!({ "hooks": [fail(1)] }));
        w.is_skip(&up, "failed", None, &[]);
        assert_eq!(w.recs("catchUpSkipped").len(), n);
    }
    w.taken(&w.catch(), Some(&tip), &want());
}

/// T-CU-43 e: a note or a `caughtUp` that can't be stored refuses the message, and the repair ends it with one note (Q16).
#[test]
fn t43_e_the_last_records() {
    let (w, tip) = ready("cu43e1");
    let request = workspace::CatchUpRequest {
        env: &w.lab.env,
        store: &w.lab.store,
        chat: &w.chat,
        task_id: T2,
        cancel: None,
        limits: CatchUpLimits::default(),
    };
    let chat = w.chat.clone();
    let why = workspace::catch_up(&request, &mut |_, _| {
        Err(StoreError::ChatNotFound(chat.clone()))
    });
    assert!(matches!(why, Err(BringError::Store(_))), "{why:?}");
    assert_eq!(w.kinds().last().map(String::as_str), Some("catchUpStarted"));
    ends_new(&w, &tip, "the note");

    let (w, tip) = ready("cu43e2");
    let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let held = Rc::new(RefCell::new(None));
    let lock = held.clone();
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Noted {
            *lock.borrow_mut() = Some(lock_writes(&tasks));
        }
    });
    let why = w.catch_raw(&w.lab.env, CatchUpLimits::default(), None);
    drop(hook);
    drop(held.take().expect("the control"));
    assert!(why.is_err(), "{why:?}");
    ends_new(&w, &tip, "caughtUp");
}

/// The repair ends the take: TAKEN, one note, one event, and a second repair does nothing.
fn ends_new(w: &W, tip: &str, what: &str) {
    let events = w.repair_take();
    let [event] = &events[..] else {
        panic!("{what}: one event: {events:?}")
    };
    let base = w.took(&json!(event), Some(tip), &want());
    let started = w.last("catchUpStarted");
    let record = w.last("caughtUp");
    for field in ["branch", "headCommit", "at", "leftOut"] {
        assert_eq!(record[field], started[field], "{what}: {field}");
    }
    let counts = (w.notes("caughtUp").len(), w.stored("caughtUp").len());
    assert_eq!(counts, (1, 1), "{what}: one note, one event");
    let after = w.state();
    assert!(w.repair_take().is_empty(), "{what}: again");
    assert_eq!(w.state(), after, "{what}: the second repair");
    w.catches_nothing(what);
    assert_eq!(w.next_start(), Some(base), "{what}");
}

fn crash_after(w: &W, step: &CatchUpStep) {
    let step = step.clone();
    w.crash_at(move |now| *now == step);
}

/// T-CU-44 a, b, l: before the record a crash leaves the old state (R3, acceptance 8).
#[test]
fn t44_old() {
    for (row, step) in [("a", CatchUpStep::Looked), ("b", CatchUpStep::Committed)] {
        let (w, tip) = ready(&format!("cu44{row}"));
        let before = w.state();
        crash_after(&w, &step);
        assert_eq!(w.has_own_ref(), row == "b", "{row}: the control");
        for _ in 0..2 {
            assert!(w.repair_take().is_empty(), "{row}");
            assert_eq!(w.state(), before, "{row}: the old state");
        }
        w.taken(&w.catch(), Some(&tip), &want());
    }
    let (w, _) = ready("cu44l");
    let (up, _) = w.catch_spied(&json!({ "hooks": [
        { "sub": "checkout-index", "nth": 1, "real": false, "exit": 1 },
    ] }));
    w.is_skip(&up, "failed", None, &[]);
    let before = w.state();
    let commit = w.last("catchUpStarted")["commit"]
        .as_str()
        .expect("commit")
        .to_owned();
    w.lab
        .hg(&w.clone, &["update-ref", "refs/svapna/caught-up", &commit]);
    assert!(w.repair_take().is_empty());
    assert_eq!(w.state(), before);
}

/// T-CU-44 c to j: from the record on a crash ends in the new state, once (R3, acceptance 8).
fn t44_new(row: &str) {
    let (w, tip) = ready(&format!("cu44{row}"));
    let old = img(&w);
    let step = match row {
        "c" => CatchUpStep::Started,
        "d" | "e" | "f" | "g" => CatchUpStep::Moved,
        "h" => CatchUpStep::Noted,
        _ => CatchUpStep::Stored,
    };
    crash_after(&w, &step);
    let new = img(&w);
    if matches!(row, "d" | "e") {
        std::fs::write(w.clone.join(".git/index"), &old.index).expect("index");
        put_files(&w, &old.files);
        if row == "d" {
            std::fs::write(w.own_index(), &old.own).expect("own index");
        }
    }
    if row == "f" {
        let mut half = old.files.clone();
        half.insert("img/logo.png".to_owned(), new.files["img/logo.png"].clone());
        half.remove("src/a.txt");
        put_files(&w, &half);
    }
    if row == "j" {
        let missing = workspace::missing_events(&w.lab.store, &w.chat).expect("events");
        for event in &missing {
            w.store_event(event);
        }
        assert!(w.has_own_ref());
        assert!(w.repair_take().is_empty(), "the event is there");
        assert_eq!(w.stored("caughtUp").len(), 1);
        w.took(&json!(missing[0]), Some(&tip), &want());
        return;
    }
    ends_new(&w, &tip, row);
}

rows! { t44_new:
    t44_c_the_record("c");
    t44_d_the_branch("d");
    t44_e_one_index("e");
    t44_f_half_the_files("f");
    t44_g_no_note("g");
    t44_h_the_note("h");
    t44_i_caught_up("i");
    t44_j_the_event("j");
}

/// The repair reads nothing in the folder and stores the bytes read before the crash.
fn never_looks(w: &W, what: &str) -> String {
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let events = w.repair_with(&env).expect("a repair");
    assert_eq!(events.len(), 1, "{what}: {events:?}");
    let calls = spy.calls();
    assert!(!calls.is_empty(), "{what}");
    let there = calls.iter().any(|c| reads(c, &w.lab.repo));
    assert!(!there, "{what}: a call in the folder");
    let base = w.last("caughtUp")["base"]
        .as_str()
        .expect("base")
        .to_owned();
    assert_eq!(w.last("catchUpStarted")["commit"], json!(base), "{what}");
    w.whole_copy(&base, &[], what);
    base
}

/// T-CU-45 a to e: the repair never looks at the folder (R3).
#[test]
fn t45_a_to_e_never_the_folder() {
    let (w, tip) = ready("cu45a");
    crash_after(&w, &CatchUpStep::Started);
    let away = w.lab.base().join("away");
    std::fs::rename(&w.lab.repo, &away).expect("away");
    never_looks(&w, "a: no folder");
    std::fs::rename(&away, &w.lab.repo).expect("back");
    let event = json!(w.stored("caughtUp")[0]);
    let mut event = event.as_object().expect("event").clone();
    event.retain(|k, _| !matches!(k.as_str(), "v" | "seq" | "at2"));
    w.took(&json!(event), Some(&tip), &want());

    let (w, _) = ready("cu45b");
    let first = read(&w.co("src/a.txt"));
    crash_after(&w, &CatchUpStep::Started);
    let secret = mark("secret");
    put(&w.lab.repo, ".env.local", format!("{secret}\n"));
    put(&w.lab.repo, "src/a.txt", "edited again\n");
    w.goes_to_new(X);
    put(&w.lab.repo, ".git/MERGE_HEAD", w.head() + "\n");
    let base = never_looks(&w, "b to e");
    let old = w.lab.blob_id(&first);
    assert_eq!(w.in_copy(&base, "src/a.txt"), Some(old));
    w.no_leak(&secret, "a new secret");
    rm(&w.co(".git/MERGE_HEAD"));
    w.goes_to("main");
    let next = Want {
        changed: &["src/a.txt"],
        left: &[(".env", "secret"), (".env.local", "secret")],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &next);
}

fn started_commit(w: &W) -> String {
    let commit = &w.last("catchUpStarted")["commit"];
    commit.as_str().expect("a commit").to_owned()
}

/// T-CU-45 f: the commit is gone: nothing is taken, or the copy is damaged when a note told of it.
#[test]
fn t45_f_the_commit_is_gone() {
    let (w, tip) = ready("cu45f");
    let before = w.copy();
    crash_after(&w, &CatchUpStep::Started);
    remove_object(&w, &started_commit(&w));
    let events = w.repair_take();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(json!(events[0])["reason"], json!("interrupted"));
    assert_eq!(w.kinds().last().map(String::as_str), Some("catchUpSkipped"));
    assert_eq!(w.copy(), before, "the ref is gone too");
    assert!(w.repair_take().is_empty());
    w.taken(&w.catch(), Some(&tip), &want());

    let (w, _) = ready("cu45f2");
    crash_after(&w, &CatchUpStep::Noted);
    remove_object(&w, &started_commit(&w));
    let kinds = w.kinds();
    let why = w.repair_with(&w.lab.env).expect_err("damaged");
    assert!(
        matches!(why, BringError::Workspace(WorkspaceError::Damaged { .. })),
        "{why:?}"
    );
    assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Damaged);
    assert_eq!(w.kinds(), kinds);
}

/// T-CU-45 g: the move fails again in the repair, with no note yet.
#[test]
fn t45_g_the_move_fails_again() {
    let fail =
        |nth: usize| json!({ "sub": "checkout-index", "nth": nth, "real": false, "exit": 1 });
    for (row, hooks, state) in [
        ("back", json!([fail(1)]), WorkspaceState::Ready),
        ("both", json!([fail(1), fail(2)]), WorkspaceState::Damaged),
    ] {
        let (w, tip) = ready(&format!("cu45g{row}"));
        let before = w.copy();
        crash_after(&w, &CatchUpStep::Started);
        let spy = w.lab.spy(&json!({ "hooks": hooks }));
        let env = w.lab.env_with_git(Some(spy.exe));
        let events = w.repair_with(&env).expect("a repair");
        assert_eq!(json!(events[0])["reason"], json!("failed"), "{row}");
        assert_eq!(w.lab.record(&w.chat).state, state, "{row}");
        assert!(w.notes("caughtUp").is_empty(), "{row}");
        if row == "back" {
            assert_eq!(w.copy(), before, "{row}");
            w.taken(&w.catch(), Some(&tip), &want());
        }
    }
}

/// T-CU-69: a take whose note is stored is never rolled back; its record stays open until a repair can end it (R3).
#[test]
fn t69_never_rolled_back() {
    let (w, tip) = ready("cu69");
    let old = img(&w);
    crash_after(&w, &CatchUpStep::Noted);
    point(&w, &old.head);
    put_files(&w, &old.files);
    let kinds = w.kinds();
    for n in 0..3 {
        let lock = lock_all(&w.clone.join("src/b.txt"));
        let why = w.repair_with(&w.lab.env);
        drop(lock);
        assert!(why.is_err(), "repair {n}: {why:?}");
        assert_eq!(w.kinds(), kinds, "repair {n}: the record stays open");
        assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Ready);
        assert!(w.has_own_ref(), "repair {n}");
        assert_eq!(w.notes("caughtUp").len(), 1, "repair {n}");
    }
    let fail = json!({ "hooks": [
        { "sub": "checkout-index", "nth": 1, "real": false, "exit": 1 },
    ] });
    let spy = w.lab.spy(&fail);
    let env = w.lab.env_with_git(Some(spy.exe));
    assert!(w.repair_with(&env).is_err());
    assert_eq!(w.kinds(), kinds);
    let head = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    assert_eq!(head, started_commit(&w), "not put back to the start");
    ends_new(&w, &tip, "in the end");
}
