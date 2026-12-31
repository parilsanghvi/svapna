//! The copy of memory that trial nights dream on (T-D6-70 of d6-dream-schedule-tests.md).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use svapna_memory::{Action, MemoryError, NotNow, StateName, Step};

use crate::h::*;
use crate::own::*;

const SECRET: &str = "OUTSIDE-SECRET";

fn target(lab: &Lab) -> PathBuf {
    let to = lab.dir.join("copy").join("home");
    std::fs::create_dir_all(&to).expect("a folder");
    to
}

/// The copy as a home of its own.
fn home_of(lab: &Lab, to: &Path) -> Lab {
    let mut own = Lab::empty("copied");
    own.mem = lab.mem.clone();
    std::fs::remove_dir_all(&own.home).expect("an empty home");
    move_to(to, &own.home);
    own
}

/// Memory and its state file, links not followed.
fn whole(home: &Path) -> impl PartialEq + std::fmt::Debug + use<> {
    let state = std::fs::read(home.join("memory.state.json")).expect("the state file");
    (snap(&home.join("memory.git")), state)
}

fn holds_secret(dir: &Path) -> bool {
    let files = files_below(dir).into_iter();
    let mut files = files.map(|(_, bytes)| bytes);
    files.any(|bytes| String::from_utf8_lossy(&bytes).contains(SECRET))
}

#[test]
fn t70_a_the_same_bytes_and_the_same_memory() {
    let lab = Lab::trusted("t70a");
    let mem = lab.open();
    let commit = mem.wrote(&three("NODE-TEXT copied"), Action::Edit);
    let before = whole(&lab.home);
    let to = target(&lab);
    mem.repo.copy_to(&to).expect("the copy");
    assert_eq!(whole(&to), before);
    assert_eq!(whole(&lab.home), before);
    let names = std::fs::read_dir(&to).expect("the copy").flatten();
    let mut names: Vec<_> = names.map(|one| one.file_name()).collect();
    names.sort();
    assert_eq!(names, ["memory.git", "memory.state.json"], "nothing else");

    let copy = home_of(&lab, &to);
    let own = copy.open();
    own.assert_ok("the copy", commit);
    let theirs = own.wrote(&one("NODE-TEXT only here"), Action::Edit);
    assert_ne!(theirs, commit);
    mem.assert_ok("memory after a write to the copy", commit);
    assert_eq!(whole(&lab.home), before, "a write to the copy");
}

/// A link that is planted while memory is open, wherever it is.
#[test]
fn t70_b_a_junction_is_refused() {
    for inside in ["objects/outside", "refs/heads/outside", "outside"] {
        let lab = Lab::trusted("t70b");
        put(&lab.victim().join("s.txt"), SECRET);
        let mem = lab.open();
        mem.assert_ok(inside, lab.live());
        let link = lab.repo().join(inside);
        junction(&link, &lab.victim());
        let (before, victim) = (whole(&lab.home), snap(&lab.victim()));
        let to = target(&lab);
        let copied = mem.repo.copy_to(&to);
        assert!(copied.is_err(), "{inside}: {copied:?}");
        assert!(!holds_secret(&to), "{inside}");
        assert!(!to.join("memory.state.json").exists(), "{inside}");
        assert_eq!(whole(&lab.home), before, "{inside}");
        assert_eq!(snap(&lab.victim()), victim, "{inside}");
        std::fs::remove_dir(&link).expect("the link");
    }
}

#[test]
fn t70_c_a_file_link_is_refused() {
    let lab = Lab::trusted("t70c");
    let outside = lab.victim().join("s.txt");
    put(&outside, SECRET);
    let mem = lab.open();
    mem.assert_ok("the start", lab.live());
    let link = lab.repo().join("objects").join("s.txt");
    if let Err(error) = std::os::windows::fs::symlink_file(&outside, &link) {
        eprintln!("skipped: Windows allows no file link here: {error}");
        return;
    }
    let to = target(&lab);
    let copied = mem.repo.copy_to(&to);
    assert!(copied.is_err(), "{copied:?}");
    assert!(!holds_secret(&to));
    assert_eq!(std::fs::read_to_string(&outside).expect("it"), SECRET);
}

#[test]
fn t70_d_memory_that_is_a_link_is_refused() {
    let lab = Lab::trusted("t70d");
    let away = lab.dir.join("away.git");
    move_to(&lab.repo(), &away);
    junction(&lab.repo(), &away);
    let to = target(&lab);
    let copied = lab.open().repo.copy_to(&to);
    let is_refused = matches!(
        copied,
        Err(MemoryError::NotNow {
            reason: NotNow::State(StateName::Unavailable)
        })
    );
    assert!(is_refused, "{copied:?}");
    assert_eq!(files_below(&to).len(), 0);
}

#[test]
fn t70_e_what_is_there_already_stays() {
    for name in ["memory.git/own.txt", "memory.state.json"] {
        let lab = Lab::trusted("t70e");
        let to = target(&lab);
        put(&to.join(name), "mine");
        let copied = lab.open().repo.copy_to(&to);
        assert!(copied.is_err(), "{name}: {copied:?}");
        let there = std::fs::read_to_string(to.join(name)).expect("it");
        assert_eq!(there, "mine", "{name}");
    }
}

fn held_and_refused(what: &str, is_seen: bool) {
    let lab = Lab::trusted("t70f");
    let mem = lab.open();
    mem.assert_ok(what, lab.live());
    lab.moved();
    if is_seen {
        let status = mem.reader.check_live(far()).expect("a look");
        assert_eq!(status.state, StateName::Held, "{what}");
    }
    let before = whole(&lab.home);
    let to = target(&lab);
    let copied = mem.repo.copy_to(&to);
    let is_refused = matches!(
        copied,
        Err(MemoryError::NotNow {
            reason: NotNow::State(StateName::Held)
        })
    );
    assert!(is_refused, "{what}: {copied:?}");
    assert_eq!(files_below(&to).len(), 0, "{what}");
    assert_eq!(whole(&lab.home), before, "{what}");
}

#[test]
fn t70_f_memory_on_hold_is_refused() {
    held_and_refused("a commit svapna has seen", true);
}

/// Else the copy is on hold for good, and no night ever starts on it.
#[test]
fn t70_f_an_outside_commit_that_nobody_has_seen_yet() {
    held_and_refused("a commit nobody has seen", false);
}

/// The copy waits for a write that is under way, at each step of it, and then has all of it.
#[test]
fn t70_g_a_write_under_way() {
    for step in [Step::BlobsStored, Step::PendingRecorded, Step::RefMoved] {
        let lab = Lab::trusted("t70g");
        let gate = Gate::default();
        let mem = Arc::new(lab.opening().seams(gate.after(step)).open());
        mem.assert_ok("the start", lab.live());
        let to = target(&lab);
        std::thread::scope(|scope| {
            let write = scope.spawn(|| mem.wrote(&one("NODE-TEXT late"), Action::Create));
            gate.wait();
            let copy = scope.spawn(|| mem.repo.copy_to(&to));
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert!(!copy.is_finished(), "{step:?}: it doesn't wait");
            assert_eq!(files_below(&to).len(), 0, "{step:?}");
            gate.open();
            write.join().expect("the write");
            copy.join().expect("the copy").expect("copied");
        });
        assert_eq!(whole(&to), whole(&lab.home), "{step:?}");
        let copy = home_of(&lab, &to);
        copy.open().assert_ok("the copy", mem.at());
    }
}
