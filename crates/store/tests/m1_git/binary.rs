//! Which git a mode starts, and the version gate (T-M1-08, 27).

use std::path::PathBuf;

use serde_json::json;
use svapna_store::git::modes::{Access, GitError, GitMode, GlobalConfig, GuardedCall, GuardedGit};
use svapna_store::git::session::SessionKind;

use crate::h::{Lab, Spy, no_start, real_git, real_inner};

const CHECKOUT: GitMode = GitMode::Checkout {
    global_config: GlobalConfig::Off,
};

fn memory(lab: &Lab, git: &GuardedGit) -> Result<(), GitError> {
    git.memory(
        Access::Shared,
        GuardedCall::new(["cat-file", "-e", lab.mem.commit.as_str()]),
    )
    .map(drop)
}

fn checkout(lab: &Lab, git: &GuardedGit) -> Result<(), GitError> {
    git.checkout(
        &lab.repo(),
        GlobalConfig::Off,
        GuardedCall::new(["cat-file", "-e", lab.mem.commit.as_str()]),
    )
    .map(drop)
}

fn versions_asked(spy: &Spy) -> Vec<String> {
    let mut names: Vec<String> = spy
        .all()
        .into_iter()
        .filter(|c| c.sub == "--version")
        .map(|c| c.name)
        .collect();
    names.sort();
    names
}

fn ran(spy: &Spy) -> Vec<String> {
    spy.calls().into_iter().map(|c| c.name).collect()
}

/// T-M1-08: Memory mode runs the inner binary when it is there, Checkout mode the located one, each asked for its version once (G4, G9).
#[test]
fn t08_the_binary_each_mode_starts() {
    let lab = Lab::new("t08");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    for _ in 0..2 {
        memory(&lab, &git).expect("memory");
        checkout(&lab, &git).expect("checkout");
    }
    assert_eq!(ran(&spy), ["inner", "cmd", "inner", "cmd"]);
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    crate::session::object(&mut session, &lab.mem.blobs[0]).expect("an answer");
    drop(session);
    assert_eq!(ran(&spy).last().map(String::as_str), Some("inner"));
    assert_eq!(versions_asked(&spy), ["cmd", "inner"]);
    assert_eq!(git.binary(GitMode::Memory).expect("inner"), spy.inner());
    assert_eq!(git.binary(CHECKOUT).expect("located"), spy.located());

    let spy = lab.spy(false);
    let git = lab.runner_at(Some(spy.located()));
    memory(&lab, &git).expect("memory");
    checkout(&lab, &git).expect("checkout");
    assert_eq!(ran(&spy), ["cmd", "cmd"]);
    assert_eq!(versions_asked(&spy), ["cmd"], "one path, asked once");
}

/// T-M1-08: the inner binary is looked for in `ucrt64` first, then in `mingw64` (G4).
#[test]
fn t08_the_folders_of_the_inner_binary() {
    let lab = Lab::new("t08u");
    for both in [false, true] {
        let spy = lab.spy(both);
        let inner = spy.add_ucrt64();
        let git = lab.runner_at(Some(spy.located()));
        memory(&lab, &git).expect("memory");
        checkout(&lab, &git).expect("checkout");
        assert_eq!(ran(&spy), ["ucrt64", "cmd"], "mingw64 too: {both}");
        assert_eq!(versions_asked(&spy), ["cmd", "ucrt64"]);
        assert_eq!(git.binary(GitMode::Memory).expect("inner"), inner);
        assert_eq!(git.binary(CHECKOUT).expect("located"), spy.located());
    }
}

/// T-M1-08: this machine's own Git for Windows gives Memory mode its inner binary (G4).
#[test]
fn t08_the_real_install() {
    let lab = Lab::new("t08r");
    let git = lab.runner();
    assert_eq!(git.binary(GitMode::Memory).expect("git"), real_inner());
    assert_eq!(git.binary(CHECKOUT).expect("git"), real_git());
}

/// T-M1-08: each mode is gated by its own binary's version (G9, Z10).
#[test]
fn t08_an_old_inner_binary_stops_memory_only() {
    let lab = Lab::new("t08o");
    let spy = lab.spy(true);
    spy.set("cmd", "version", json!("git version 2.46.0.windows.1"));
    spy.set("inner", "version", json!("git version 2.45.1.windows.1"));
    let git = lab.runner_at(Some(spy.located()));
    for _ in 0..2 {
        let out = memory(&lab, &git);
        assert!(matches!(out, Err(GitError::TooOld)), "{out:?}");
        checkout(&lab, &git).expect("checkout");
    }
    assert_eq!(ran(&spy), ["cmd", "cmd"], "Checkout-mode calls only");
    assert_eq!(versions_asked(&spy), ["cmd", "inner"]);
}

/// T-M1-08: when the inner binary can't give its version, Memory mode uses the located git and doesn't ask again (G9, Z10).
#[test]
fn t08_the_fallback_to_the_located_git() {
    let lab = Lab::new("t08f");
    for answer in ["<fail>", "not a version"] {
        let spy = lab.spy(true);
        spy.set("cmd", "version", json!("git version 2.46.0.windows.1"));
        spy.set("inner", "version", json!(answer));
        let git = lab.runner_at(Some(spy.located()));
        memory(&lab, &git).expect("memory");
        memory(&lab, &git).expect("memory");
        assert_eq!(git.binary(GitMode::Memory).expect("git"), spy.located());
        assert_eq!(ran(&spy), ["cmd", "cmd"]);
        assert_eq!(versions_asked(&spy), ["cmd", "inner"], "{answer}");
    }
}

/// T-M1-27: git 2.45.2 or later, compared as numbers, on each runner's own (G9).
#[test]
fn t27_the_version_gate() {
    let lab = Lab::new("t27");
    let rows = [
        ("git version 2.45.2.windows.1", true),
        ("git version 2.45.2", true),
        ("git version 2.46.0.windows.1", true),
        ("git version 2.100.0", true),
        ("git version 3.0.0", true),
        ("git version 2.45.1.windows.1", false),
        ("git version 2.9.5", false),
        ("git version 1.99.99", false),
    ];
    let runners: Vec<(Spy, GuardedGit)> = rows
        .iter()
        .map(|(version, _)| {
            let spy = lab.spy(false);
            spy.set_all("version", &json!(version));
            let git = lab.runner_at(Some(spy.located()));
            (spy, git)
        })
        .collect();
    for ((version, new_enough), (spy, git)) in rows.iter().zip(&runners) {
        let both = [memory(&lab, git), checkout(&lab, git)];
        if *new_enough {
            assert!(both.iter().all(Result::is_ok), "{version}: {both:?}");
            assert_eq!(spy.calls().len(), 2, "{version}");
        } else {
            assert!(
                both.iter().all(|r| matches!(r, Err(GitError::TooOld))),
                "{version}: {both:?}"
            );
            let session = git.session(Access::Shared, SessionKind::Contents).map(drop);
            assert!(matches!(session, Err(GitError::TooOld)), "{version}");
            assert!(spy.calls().is_empty(), "{version}");
            assert_eq!(
                git.binary(GitMode::Clone).expect("Clone mode isn't gated"),
                spy.located()
            );
        }
        assert_eq!(versions_asked(spy), ["cmd"], "{version}");
    }
}

/// T-M1-27, 28: no git gives `notFound` in both guarded modes (G9, G10).
#[test]
fn t27_no_git() {
    let lab = Lab::new("t27n");
    let nowhere: PathBuf = lab.dir.join("none").join("cmd").join("git.exe");
    for located in [None, Some(nowhere)] {
        let git = lab.runner_at(located.clone());
        for out in [memory(&lab, &git), checkout(&lab, &git)] {
            assert!(matches!(out, Err(GitError::NotFound)), "{out:?}");
        }
        if located.is_none() {
            let out = no_start("no git", || git.binary(GitMode::Clone));
            assert!(matches!(out, Err(GitError::NotFound)), "{out:?}");
        }
    }
}
