//! Checkout mode: reads of a user's repo that run nothing the repo names (T-M1-24 to 26).

use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_store::git::modes::{GitError, GlobalConfig, GuardedCall, GuardedGit};

use crate::fx::{Built, Fx, MISSING, Plant};
use crate::h::{Lab, assert_gk, in_helper, no_start, put, real_git, snap};

/// The K2 case 4 plants, each built by the i187 fixture builder, whose guard-off control is T-I187-03 and 04.
pub const PLANTS: [Plant; 11] = [
    Plant::Ssh,
    Plant::Ext,
    Plant::File,
    Plant::Submodule,
    Plant::Textconv,
    Plant::Pager,
    Plant::Fsmonitor,
    Plant::Include,
    Plant::AltRefs,
    Plant::AltOnly,
    Plant::Clean,
];

/// Each allowed call, with whether it finds what it asks for in a clean checkout, and its stdin.
pub fn forms(head: &str) -> Vec<(Vec<String>, Option<String>)> {
    let own = |args: &[&str]| args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let grep = |word| {
        own(&[
            "grep",
            "-F",
            "-w",
            "-q",
            "-e",
            word,
            head,
            "--",
            "src/lib.rs",
        ])
    };
    vec![
        (own(&["cat-file", "-e", head]), None),
        (
            own(&["cat-file", "--batch-check"]),
            Some(format!("{head}\n{MISSING}\n")),
        ),
        (grep("alpha"), None),
        (own(&["rev-parse", "--verify", "HEAD"]), None),
        (own(&["symbolic-ref", "HEAD"]), None),
        (own(&["for-each-ref"]), None),
    ]
}

pub fn call((args, stdin): &(Vec<String>, Option<String>)) -> GuardedCall<'static> {
    let call = GuardedCall::new(args);
    match stdin {
        Some(text) => call.stdin(text.as_bytes()),
        None => call,
    }
}

pub fn fixture(lab: &Lab) -> Fx {
    Fx::new(&lab.dir, "m1", &real_git())
}

/// T-M1-24: each allowed read has Checkout mode's whole form, runs outside the checkout and changes nothing in it (G8).
#[test]
fn t24_every_checkout_call_has_the_whole_form() {
    let lab = Lab::new("t24");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    let git_dir = ck.path.join(".git");
    let before = snap(&ck.path);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let forms = forms(&ck.head);
    let mut out = Vec::new();
    for form in &forms {
        out.push(
            git.checkout(&git_dir, GlobalConfig::Off, call(form))
                .unwrap_or_else(|e| panic!("{form:?}: {e:?}"))
                .text(),
        );
    }
    assert_eq!(
        out[1],
        format!("{} commit {}\n{MISSING} missing", ck.head, size(&out[1]))
    );
    assert_eq!(out[3], ck.head);
    assert_eq!(out[4], "refs/heads/main");
    assert!(out[5].contains("refs/remotes/origin/main"));
    let calls = spy.calls();
    assert_eq!(calls.len(), forms.len());
    for (call, (args, _)) in calls.iter().zip(&forms) {
        assert_eq!(call.name, "cmd");
        assert_gk(&lab, call, &git_dir, GlobalConfig::Off);
        let at = call.args.iter().position(|a| *a == call.sub).expect("sub");
        let rest = &call.args[at + 1..];
        if call.sub == "grep" {
            assert_eq!(rest[..2], ["--no-recurse-submodules", "--no-textconv"]);
            assert_eq!(rest[2..], args[1..]);
        } else {
            assert_eq!(rest, &args[1..]);
        }
        assert!(!Path::new(&call.cwd).starts_with(&ck.path));
    }
    assert_eq!(snap(&ck.path), before, "the checkout is unchanged");
}

fn size(line: &str) -> &str {
    line.lines()
        .next()
        .and_then(|l| l.rsplit(' ').next())
        .unwrap_or_default()
}

/// T-M1-24: any other call is refused before a process starts (G8, Z11).
#[test]
fn t24_other_calls_are_refused() {
    let lab = Lab::new("t24n");
    let git = lab.runner();
    no_start("a call that isn't a listed read", || {
        for args in [
            &["status"][..],
            &["fetch"],
            &["log"],
            &["diff-tree"],
            &["merge-base"],
            &["show"],
            &["blame"],
            &["config", "--get", "core.pager"],
            &["diff"],
            &["show-ref"],
            &["update-ref", "refs/heads/x", "HEAD"],
            &["-c", "core.pager=x", "grep"],
            &["--version"],
            &["GREP"],
            &[""],
            &[],
        ] {
            let out = git.checkout(&lab.repo(), GlobalConfig::On, GuardedCall::new(args));
            assert!(
                matches!(out, Err(GitError::NotAllowed)),
                "{args:?}: {out:?}"
            );
        }
    });
    assert!(!lab.home.join("workspaces").exists(), "nothing was made");
}

/// T-M1-24: the user's global config applies with `On` and not with `Off` (G8).
#[test]
fn t24_the_global_config_switch() {
    let lab = Lab::new("t24g");
    let ck = fixture(&lab).clean("ck");
    let git_dir = ck.path.join(".git");
    let profile = lab.dir.join("profile");
    put(&profile.join(".gitconfig"), "[grep]\n\tlineNumber = true\n");
    let home = profile.display().to_string();
    let args = ["grep", "-F", "-e", "alpha", &ck.head, "--", "src/lib.rs"];
    let ops = json!([
        { "mode": "checkoutOff", "args": args, "root": git_dir },
        { "mode": "checkoutOn", "args": args, "root": git_dir },
    ]);
    let spy = lab.spy(true);
    let env = [
        ("HOME", home.clone()),
        ("USERPROFILE", home.clone()),
        ("XDG_CONFIG_HOME", home),
    ];
    let out = in_helper(&lab, &spy.located(), &ops, &env);
    let line = "pub fn alpha() -> u32 { 1 }\n";
    let head = &ck.head;
    assert_eq!(out[0], Ok(format!("{head}:src/lib.rs:{line}")));
    assert_eq!(out[1], Ok(format!("{head}:src/lib.rs:1:{line}")));
    let calls = spy.calls();
    assert_gk(&lab, &calls[0], &git_dir, GlobalConfig::Off);
    assert_gk(&lab, &calls[1], &git_dir, GlobalConfig::On);
}

/// T-M1-24: svapna's empty folder is used only while it is empty and real (G8).
#[test]
fn t24_the_working_folder_is_empty() {
    let lab = Lab::new("t24w");
    let git = lab.runner();
    let read = || {
        git.checkout(
            &lab.repo(),
            GlobalConfig::Off,
            GuardedCall::new(["cat-file", "-e", lab.mem.commit.as_str()]),
        )
        .map(drop)
    };
    read().expect("the folder is made");
    let folder = svapna_store::layout::git_empty_dir(&lab.home);
    put(&folder.join(".gitattributes"), "");
    let out = no_start("a file in the folder", read);
    assert!(matches!(out, Err(GitError::Io(_))), "{out:?}");
    std::fs::remove_dir_all(&folder).expect("remove");
    let elsewhere = lab.dir.join("elsewhere");
    std::fs::create_dir(&elsewhere).expect("mkdir");
    crate::h::junction(&folder, &elsewhere);
    let out = no_start("a junction", read);
    assert!(matches!(out, Err(GitError::Io(_))), "{out:?}");
}

/// Runs every form on a planted repo, and reads each branch whose commit is missing.
fn read_all(git: &GuardedGit, built: &Built) {
    let git_dir = built.path.join(".git");
    for form in &forms(&built.head) {
        let out = git.checkout(&git_dir, GlobalConfig::Off, call(form));
        assert!(
            matches!(out, Ok(_) | Err(GitError::Exit { .. })),
            "{form:?}: {out:?}"
        );
    }
    for branch in ghosts(&git_dir) {
        let commit = format!("refs/heads/{branch}^{{commit}}");
        let out = git.checkout(
            &git_dir,
            GlobalConfig::Off,
            GuardedCall::new(["rev-parse", "--verify", &commit]),
        );
        assert!(matches!(out, Err(GitError::Exit { .. })), "{out:?}");
    }
}

/// The fixture's branches that name a missing commit.
pub fn ghosts(git_dir: &Path) -> Vec<String> {
    std::fs::read_dir(git_dir.join("refs").join("heads"))
        .expect("branches")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("ghost-"))
        .collect()
}

/// T-M1-25: no read runs a program the checkout's own config names (G8, A1, M1-A3).
#[test]
fn t25_nothing_a_checkout_names_runs() {
    let lab = Lab::new("t25");
    let git = lab.runner();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(plant) = PLANTS.get(n) else {
                        return;
                    };
                    let fx = Fx::new(&lab.dir, &format!("p{n}"), &real_git());
                    let built = fx.build("ck", &[*plant]);
                    let before = snap(&built.path);
                    read_all(&git, &built);
                    fx.assert_none(&format!("{plant:?}"));
                    assert!(
                        snap(&built.path) == before,
                        "{plant:?} changed the checkout"
                    );
                }
            });
        }
    });
}

/// T-M1-25: the protocol variable and the per-scheme settings each hold without the other layers (G8, M1-A3).
#[test]
fn t25_each_protocol_layer_alone() {
    let lab = Lab::new("t25l");
    let fx = fixture(&lab);
    let built = fx.build("ck", &[Plant::Ext]);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let without = |names: &[&str]| {
        let rule = |sub| json!({ "sub": sub, "env_remove": names });
        spy.rules(&json!(
            ["cat-file", "grep", "rev-parse", "for-each-ref"].map(rule)
        ));
    };
    without(&["GIT_NO_LAZY_FETCH"]);
    read_all(&git, &built);
    fx.assert_none("without GIT_NO_LAZY_FETCH");
    without(&["GIT_NO_LAZY_FETCH", "GIT_ALLOW_PROTOCOL"]);
    read_all(&git, &built);
    fx.assert_none("the per-scheme settings alone");
}

/// T-M1-26: a repo owned by someone else is read like any other (G8, MK4).
#[test]
fn t26_no_owner_check() {
    let lab = Lab::new("t26");
    let ck = fixture(&lab).clean("ck");
    let git_dir: PathBuf = ck.path.join(".git");
    let spy = lab.spy(true);
    let other = json!({ "GIT_TEST_ASSUME_DIFFERENT_OWNER": "1" });
    spy.rules(&json!([
        { "sub": "rev-parse", "env_add": other },
        { "sub": "grep", "env_add": other },
    ]));
    let git = lab.runner_at(Some(spy.located()));
    for n in [2, 3] {
        let form = &forms(&ck.head)[n];
        git.checkout(&git_dir, GlobalConfig::Off, call(form))
            .unwrap_or_else(|e| panic!("{form:?}: {e:?}"));
    }
    let mut plain = lab.hg_cmd(&lab.dir);
    let refused = plain
        .env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")
        .arg("-C")
        .arg(&ck.path)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git");
    assert!(!refused.status.success(), "the control: git's own check");
}
