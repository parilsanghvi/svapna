//! The checks before every Memory-mode process: what each refuses, and when each runs (T-M1-15, 16, 18, 19; check 3's rows are in `found.rs`).

use svapna_store::git::modes::{Access, GitError, GitMode, GuardedCall};
use svapna_store::git::session::SessionKind;
use svapna_store::git::{FoundKind, GuardCheck};
use svapna_store::layout::{MEMORY_CONFIG, MEMORY_HEAD};

use crate::h::{
    Entry, Lab, assert_found, assert_guard, begin, junction, no_start, put, slash, snap,
};
use crate::session::object;

/// Builds a fresh lab, changes it with `plant`, and checks every way in is refused as `plant` says with nothing started and nothing changed.
fn refused_as(row: &str, plant: impl FnOnce(&Lab) -> Refusal) {
    let lab = Lab::new("guard");
    let want = plant(&lab);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    git.binary(GitMode::Memory).expect("git");
    let victim = snap(&lab.victim);
    let home = snap(&lab.home);
    no_start(row, || {
        if want.at_the_start() {
            want.assert(row, &lab, git.begin());
        } else {
            let op = begin(&git);
            want.assert(row, &lab, git.check_memory(Access::Exclusive(&op)));
            let call = GuardedCall::new(["write-tree"]);
            want.assert(row, &lab, git.memory(Access::Exclusive(&op), call));
        }
        want.assert(row, &lab, git.check_memory(Access::Shared));
        let call = GuardedCall::new(["rev-list", "refs/heads/live"]);
        want.assert(row, &lab, git.memory(Access::Shared, call));
        let session = git.session(Access::Shared, SessionKind::Contents);
        want.assert(row, &lab, session.map(drop));
    });
    assert!(spy.calls().is_empty(), "{row}");
    assert_eq!(snap(&lab.victim), victim, "{row}: outside the home");
    assert_eq!(snap(&lab.home), home, "{row}: inside the home");
    assert_eq!(lab.marks(), Vec::<String>::new(), "{row}");
}

/// What a row must be refused with.
enum Refusal {
    /// A check that names nothing.
    Check(GuardCheck),
    /// Check 3, over any one of these entries.
    Found(Vec<Entry>),
}

impl Refusal {
    const fn at_the_start(&self) -> bool {
        matches!(self, Self::Check(GuardCheck::Folders) | Self::Found(_))
    }

    fn assert<T: std::fmt::Debug>(&self, row: &str, lab: &Lab, got: Result<T, GitError>) {
        match self {
            Self::Check(check) => assert_guard(row, got, *check),
            Self::Found(any) => assert_found(row, got, lab, any),
        }
    }
}

fn refused(row: &str, check: GuardCheck, plant: impl FnOnce(&Lab)) {
    refused_as(row, |lab| {
        plant(lab);
        Refusal::Check(check)
    });
}

/// A row check 3 refuses, naming the entry `plant` gives.
pub fn names(row: &str, plant: impl FnOnce(&Lab) -> (String, FoundKind)) {
    refused_as(row, |lab| Refusal::Found(vec![plant(lab)]));
}

/// A row check 3 refuses, naming one of the entries `plant` gives.
pub fn names_one_of(row: &str, plant: impl FnOnce(&Lab) -> Vec<Entry>) {
    refused_as(row, |lab| Refusal::Found(plant(lab)));
}

/// T-M1-16: check 1, the three paths in the home (G5, A2).
#[test]
fn t16_the_paths_in_the_home() {
    let check = GuardCheck::Folders;
    let set_aside = |lab: &Lab| {
        let moved = lab.victim.join("moved.git");
        std::fs::rename(lab.repo(), &moved).expect("move the repo");
        moved
    };
    refused("memory.git is a file", check, |lab| {
        let moved = set_aside(lab);
        put(&lab.repo(), format!("gitdir: {}\n", slash(&moved)));
    });
    refused("memory.git is a junction", check, |lab| {
        let moved = set_aside(lab);
        junction(&lab.repo(), &moved);
    });
    refused("memory.git is missing", check, |lab| {
        set_aside(lab);
    });
    refused("memory-tmp is a junction", check, |lab| {
        std::fs::remove_dir(lab.tmp()).expect("remove");
        junction(&lab.tmp(), &lab.victim);
    });
    refused("memory.state.json is a junction", check, |lab| {
        junction(&lab.home.join("memory.state.json"), &lab.victim);
    });
}

/// T-M1-16, the file symbolic link row, which needs Developer Mode or elevation.
#[test]
fn t16_the_state_file_is_a_symbolic_link() {
    let lab = Lab::new("probe");
    let probe = std::os::windows::fs::symlink_file(lab.victim.join("v.txt"), lab.dir.join("l"));
    if let Err(e) = probe {
        println!("skipped: this machine can't make a file symbolic link ({e})");
        return;
    }
    refused("memory.state.json is a link", GuardCheck::Folders, |lab| {
        std::os::windows::fs::symlink_file(
            lab.victim.join("v.txt"),
            lab.home.join("memory.state.json"),
        )
        .expect("link");
    });
}

/// T-M1-17: empty `hooks` and `refs/replace` folders pass (G5).
#[test]
fn t17_empty_folders_pass() {
    let lab = Lab::new("t17e");
    for rel in ["hooks", "refs/replace"] {
        std::fs::create_dir_all(lab.repo().join(rel)).expect("mkdir");
    }
    let git = lab.runner();
    begin(&git);
    git.check_memory(Access::Shared).expect("passes");
}

/// T-M1-19: check 4, `HEAD` byte for byte, and never repaired (G5).
#[test]
fn t19_head_is_exact() {
    let check = GuardCheck::Head;
    let id = "ab".repeat(32) + "\n";
    for text in [
        "ref: refs/heads/other\n",
        "ref: refs/heads/live\r\n",
        "ref: refs/heads/live",
        "ref: refs/heads/live\n\n",
        "ref: refs/heads/LIVE\n",
        "",
        id.as_str(),
    ] {
        refused(&format!("HEAD {text:?}"), check, |lab| {
            put(&lab.repo().join("HEAD"), text);
        });
    }
    refused("no HEAD", check, |lab| {
        std::fs::remove_file(lab.repo().join("HEAD")).expect("remove");
    });
    refused("HEAD is a folder", check, |lab| {
        std::fs::remove_file(lab.repo().join("HEAD")).expect("remove");
        std::fs::create_dir(lab.repo().join("HEAD")).expect("mkdir");
    });
}

/// T-M1-15: with everything wrong at once, the checks answer in number order (G5).
#[test]
fn t15_the_checks_run_in_number_order() {
    let lab = Lab::new("t15");
    let git = lab.runner();
    let op = begin(&git);
    let state = lab.home.join("memory.state.json");
    junction(&state, &lab.victim);
    put(&lab.repo().join("shallow"), "");
    put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
    put(&lab.config(), "[core]\n\trepositoryformatversion = 2\n");
    let shared = |want| assert_guard("shared", git.check_memory(Access::Shared), want);
    let contents = || {
        let shallow = [("shallow".to_owned(), FoundKind::Extra)];
        assert_found("shared", git.check_memory(Access::Shared), &lab, &shallow);
    };
    let exclusive = |want| {
        assert_guard("exclusive", git.check_memory(Access::Exclusive(&op)), want);
    };
    shared(GuardCheck::Folders);
    exclusive(GuardCheck::Folders);
    std::fs::remove_dir(&state).expect("remove the junction");
    contents();
    exclusive(GuardCheck::Head);
    std::fs::remove_file(lab.repo().join("shallow")).expect("remove");
    shared(GuardCheck::Head);
    put(&lab.repo().join("HEAD"), MEMORY_HEAD);
    let out = git.check_memory(Access::Shared);
    assert!(matches!(out, Err(GitError::NewerFormat)), "{out:?}");
    put(&lab.config(), MEMORY_CONFIG);
    git.check_memory(Access::Shared).expect("all pass");
}

/// T-M1-15: inside an operation checks 1, 4 and 5 run again before each process and check 3 doesn't; outside one all four do (G5, N1).
#[test]
fn t15_how_often_each_check_runs() {
    let lab = Lab::new("t15f");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let op = begin(&git);
    let call = || GuardedCall::new(["cat-file", "-e", lab.mem.commit.as_str()]);
    let inside = || git.memory(Access::Exclusive(&op), call()).map(drop);
    inside().expect("a good repo");
    put(&lab.repo().join("shallow"), "");
    inside().expect("check 3 ran when the operation began");
    assert_found(
        "outside the operation",
        git.memory(Access::Shared, call()),
        &lab,
        &[("shallow".to_owned(), FoundKind::Extra)],
    );
    std::fs::remove_file(lab.repo().join("shallow")).expect("remove");

    put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
    assert_guard("check 4 again", inside(), GuardCheck::Head);
    put(&lab.repo().join("HEAD"), MEMORY_HEAD);
    let state = lab.home.join("memory.state.json");
    junction(&state, &lab.victim);
    assert_guard("check 1 again", inside(), GuardCheck::Folders);
    std::fs::remove_dir(&state).expect("remove the junction");
    put(&lab.config(), format!("{MEMORY_CONFIG}[x]\n"));
    inside().expect("check 5 writes config again");
    assert_eq!(
        std::fs::read_to_string(lab.config()).expect("config"),
        MEMORY_CONFIG
    );
    assert_eq!(spy.calls().len(), 3);
}

/// T-M1-15, 18: a running session reads true bytes and runs no check; the next session does (G5, G7).
#[test]
fn t18_a_running_session_is_not_redirected() {
    let lab = Lab::new("t18");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    let text = |n: usize| Some(crate::h::node_text(n).into_bytes());
    let first = object(&mut session, &lab.mem.blobs[0]).expect("an answer");
    assert_eq!(first, text(0));
    lab.hg(&["replace", &lab.mem.blobs[1], &lab.mem.blobs[2]]);
    let forged = lab.hg_in(
        &["cat-file", "--batch"],
        format!("{}\n", lab.mem.blobs[1]).as_bytes(),
    );
    assert!(
        forged.contains("NODE-TEXT-2"),
        "the fixture's own git follows it"
    );
    put(
        &lab.repo().join("objects/info/alternates"),
        format!("{}\n", slash(&lab.victim)),
    );
    no_start("reads through a session", || {
        for _ in 0..10 {
            let read = object(&mut session, &lab.mem.blobs[1]).expect("an answer");
            assert_eq!(read, text(1));
        }
    });
    let pid = spy.calls().last().expect("a call").pid;
    kill(pid);
    let read = object(&mut session, &lab.mem.blobs[1]);
    assert!(read.is_err(), "{read:?}");
    assert!(!session.is_open());
    let next = git.session(Access::Shared, SessionKind::Contents);
    let either = ["objects/info/alternates", "refs/replace"];
    let either = either.map(|name| (name.to_owned(), FoundKind::Extra));
    assert_found("the next session", next.map(drop), &lab, &either);
}

/// Ends one git this test started, and its children; once its child is gone it may end before taskkill gets to it (#322).
fn kill(pid: u32) {
    assert!(crate::h::git_runs(pid), "{pid} runs before it is ended");
    let out = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .output()
        .expect("taskkill");
    crate::h::wait_until(&format!("{pid} is gone: {out:?}"), || {
        !crate::h::git_runs(pid)
    });
}

/// The lab before any row's change passes every check, so a row can't pass for another reason.
#[test]
fn t01_the_fixture_repo_is_good() {
    let lab = Lab::new("good");
    let git = lab.runner();
    begin(&git);
    git.check_memory(Access::Shared).expect("all four checks");
}
