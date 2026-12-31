//! Check 5 and the compare after each call: `memory.git`'s config is svapna's own, and stays so while git runs (T-M1-20 to 22, 164, 165).

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt as _;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_store::git::GuardCheck;
use svapna_store::git::modes::{Access, GitError, GitMode, GuardedCall};
use svapna_store::git::session::SessionKind;
use svapna_store::layout::MEMORY_CONFIG;

use crate::h::{
    Lab, assert_guard, assert_unread, begin, junction, no_start, put, slash, snap, wait_until,
    warnings,
};
use crate::session::object;

const READ_ONLY: u32 = 1;
const SHARE_ALL: u32 = 7;
const DELETE: u32 = 0x0001_0000;

fn config_text(lab: &Lab) -> String {
    std::fs::read_to_string(lab.config()).expect("config")
}

/// The names in `memory.git` itself.
fn names(lab: &Lab) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(lab.repo())
        .expect("list")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// T-M1-20: a config that isn't svapna's is replaced by a rename under exclusive access, with one diagnostics line, and nothing it names runs (G5, A8).
#[test]
fn t20_a_changed_config_is_replaced() {
    let lab = Lab::new("t20");
    let git = lab.runner();
    git.binary(GitMode::Memory).expect("git");
    let hooks = lab.dir.join("hooks");
    lab.put_hook(&hooks, "reference-transaction");
    let included = lab.victim.join("included.gitconfig");
    let hooks_line = format!("[core]\n\thooksPath = {}\n", slash(&hooks));
    put(&included, &hooks_line);
    let added = |text: String| format!("{MEMORY_CONFIG}{text}");
    let rows = [
        added(format!(
            "[core]\n\tfsmonitor = \"{}\"\n",
            lab.mark("fsmonitor")
        )),
        added(hooks_line),
        added(format!(
            "[core]\n\talternateRefsCommand = \"{}\"\n",
            lab.mark("alternate-refs")
        )),
        added("[remote \"o\"]\n\turl = ext::none\n".to_owned()),
        added(format!("[include]\n\tpath = {}\n", slash(&included))),
        added(format!(
            "[gc]\n\trecentObjectsHook = \"{}\"\n",
            lab.mark("recent-objects")
        )),
        added("[protocol \"ext\"]\n\tallow = always\n".to_owned()),
        added(format!(
            "[filter \"other\"]\n\tclean = \"{}\"\n",
            lab.mark("clean")
        )),
        MEMORY_CONFIG.replace('\n', "\r\n"),
        added("\n".to_owned()),
        MEMORY_CONFIG.replace("version = 1", "version = 0"),
        MEMORY_CONFIG.replace("version = 1", "version = abc"),
        String::new(),
    ];
    for (n, planted) in rows.iter().enumerate() {
        put(&lab.config(), planted);
        let mut old = OpenOptions::new()
            .read(true)
            .share_mode(SHARE_ALL)
            .open(lab.config())
            .expect("open the planted file");

        let shared = no_start("shared access", || {
            git.memory(
                Access::Shared,
                GuardedCall::new(["rev-list", "refs/heads/live"]),
            )
        });
        assert!(
            matches!(shared, Err(GitError::NeedsExclusive)),
            "{shared:?}"
        );
        assert_eq!(
            &config_text(&lab),
            planted,
            "left alone under shared access"
        );

        let op = begin(&git);
        let args = if n % 2 == 0 {
            vec!["update-ref", "refs/svapna/kept/1", &lab.mem.commit]
        } else {
            vec!["gc", "--prune=now"]
        };
        let (ran, logged) = warnings(|| {
            git.memory(
                Access::Exclusive(&op),
                GuardedCall::new(&args).timeout(Duration::from_secs(60)),
            )
        });
        ran.unwrap_or_else(|e| panic!("{planted:?}: {e:?}"));
        assert_eq!(config_text(&lab), MEMORY_CONFIG);
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert!(logged[0].contains("config"), "{logged:?}");
        let mut kept = String::new();
        std::io::Read::read_to_string(&mut old, &mut kept).expect("read the old file");
        assert_eq!(&kept, planted, "a rename, not a write in place");
        drop(old);
        assert_eq!(lab.marks(), Vec::<String>::new());

        let (ran, logged) = warnings(|| git.check_memory(Access::Shared));
        ran.expect("the same check under shared access");
        assert!(logged.is_empty(), "{logged:?}");
    }
    let known = [
        "HEAD",
        "config",
        "info",
        "logs",
        "objects",
        "packed-refs",
        "refs",
    ];
    let left: Vec<String> = names(&lab)
        .into_iter()
        .filter(|n| !known.contains(&n.as_str()))
        .collect();
    assert_eq!(left, Vec::<String>::new(), "no temporary file is left");
}

/// T-M1-21: a config from a newer svapna, or for another object format, is never written over (G5, Z13).
#[test]
fn t21_a_newer_config_is_left_alone() {
    let lab = Lab::new("t21");
    let git = lab.runner();
    git.binary(GitMode::Memory).expect("git");
    let op = begin(&git);
    let extension = |line: &str| {
        MEMORY_CONFIG.replace(
            "objectformat = sha256\n",
            &format!("objectformat = sha256\n\t{line}\n"),
        )
    };
    for text in [
        MEMORY_CONFIG.replace("version = 1", "version = 2"),
        MEMORY_CONFIG.replace("version = 1", "version = 99"),
        MEMORY_CONFIG.replace("version = 1", "version = 99999999999999999999999"),
        MEMORY_CONFIG.replace("repositoryformatversion = 1", "RepositoryFormatVersion=2"),
        extension("worktreeConfig = true"),
        extension("refStorage = reftable"),
        extension("somethingNew"),
        MEMORY_CONFIG.replace("= sha256", "= sha1"),
        MEMORY_CONFIG
            .replace("[extensions]", "[Extensions]")
            .replace("= sha256", "= sha1"),
    ] {
        put(&lab.config(), &text);
        no_start("a newer format", || {
            for access in [Access::Shared, Access::Exclusive(&op)] {
                let out = git.memory(access, GuardedCall::new(["write-tree"]));
                assert!(matches!(out, Err(GitError::NewerFormat)), "{text}: {out:?}");
            }
        });
        assert_eq!(config_text(&lab), text);
    }
}

/// T-M1-21: a config that isn't a regular file with one link is never written through (G5, Z12).
#[test]
fn t21_a_linked_config_is_refused() {
    for row in ["a hard link", "a junction"] {
        let lab = Lab::new("t21l");
        let git = lab.runner();
        let op = begin(&git);
        let call = || GuardedCall::new(["update-ref", "refs/svapna/kept/1", &lab.mem.commit]);
        git.memory(Access::Exclusive(&op), call())
            .expect("the operation's first call");
        std::fs::remove_file(lab.config()).expect("remove");
        if row == "a hard link" {
            let other = lab.victim.join("cfg");
            put(&other, "[core]\n");
            std::fs::hard_link(&other, lab.config()).expect("link");
        } else {
            junction(&lab.config(), &lab.victim);
        }
        let victim = snap(&lab.victim);
        let out = no_start(row, || git.memory(Access::Exclusive(&op), call()));
        assert_guard(row, out, GuardCheck::Config);
        assert_eq!(snap(&lab.victim), victim, "{row}");
    }
}

/// T-M1-21: a missing config fails check 5 with nothing started and nothing written, and passes once the file is back (G5, MR22).
#[test]
fn t21_a_missing_config_is_not_written_again() {
    let lab = Lab::new("t21m");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    git.binary(GitMode::Memory).expect("git");
    let op = begin(&git);
    std::fs::remove_file(lab.config()).expect("remove");
    let home = snap(&lab.home);
    no_start("no config", || {
        for access in [Access::Shared, Access::Exclusive(&op)] {
            assert_guard("the check", git.check_memory(access), GuardCheck::Config);
            let out = git.memory(access, GuardedCall::new(["write-tree"]));
            assert_guard("a call", out, GuardCheck::Config);
            let out = git.session(access, SessionKind::Contents).map(drop);
            assert_guard("a session", out, GuardCheck::Config);
        }
    });
    assert!(spy.calls().is_empty());
    assert_eq!(snap(&lab.home), home, "no file is made");
    put(&lab.config(), MEMORY_CONFIG);
    git.check_memory(Access::Shared).expect("the file is back");
}

/// Every way another process could change `config`, and whether each worked.
fn try_to_change(lab: &Lab) -> Vec<(&'static str, bool)> {
    let config = lab.config();
    let open = |access: u32| {
        OpenOptions::new()
            .access_mode(access)
            .share_mode(SHARE_ALL)
            .open(&config)
            .is_ok()
    };
    let new = lab.repo().join("config.new");
    put(&new, "[core]\n");
    let tried = vec![
        ("write", open(0x4000_0000)),
        ("append", open(0x0000_0004)),
        ("delete access", open(DELETE)),
        ("rename over", std::fs::rename(&new, &config).is_ok()),
        (
            "rename away",
            std::fs::rename(&config, lab.repo().join("config.old")).is_ok(),
        ),
        ("delete", std::fs::remove_file(&config).is_ok()),
        (
            "git config",
            lab.hg_out(&["config", "core.other", "yes"])
                .status
                .success(),
        ),
    ];
    let _ = std::fs::remove_file(new);
    tried
}

fn assert_held(lab: &Lab) {
    for (how, worked) in try_to_change(lab) {
        assert!(!worked, "{how} changed config");
    }
    assert!(!lab.repo().join("config.lock").exists());
    assert_eq!(config_text(lab), MEMORY_CONFIG);
}

fn can_write(lab: &Lab) -> bool {
    OpenOptions::new().append(true).open(lab.config()).is_ok()
}

/// T-M1-164: nothing can change `config` while a Memory-mode process lives, and svapna lets go when it ends (G5, Z31).
#[test]
fn t164_config_is_held_while_git_runs() {
    let lab = Lab::new("t164");
    let spy = lab.spy(true);
    let gate = lab.dir.join("gate");
    spy.rules(&json!([{ "sub": "write-tree", "wait": gate }]));
    let git = lab.runner_at(Some(spy.located()));
    let op = begin(&git);
    let index = lab.tmp().join("index");
    std::thread::scope(|s| {
        let ran = s.spawn(|| {
            let call = GuardedCall::new(["write-tree"])
                .index(&index)
                .timeout(Duration::from_secs(60));
            git.memory(Access::Exclusive(&op), call)
        });
        wait_until("git has run", || lab.dir.join("gate.ready").exists());
        let held = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assert_held(&lab)));
        put(&gate, "");
        ran.join().expect("runner").expect("write-tree");
        if let Err(e) = held {
            std::panic::resume_unwind(e);
        }
    });
    assert!(can_write(&lab), "svapna let go");
}

/// T-M1-164: a session holds `config` until its first answer (G5, G7, Z31).
#[test]
fn t164_a_session_holds_config_until_its_first_answer() {
    let lab = Lab::new("t164s");
    let git = lab.runner();
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    assert_held(&lab);
    object(&mut session, &lab.mem.blobs[0]).expect("an answer");
    assert!(can_write(&lab), "svapna let go");
    object(&mut session, &lab.mem.blobs[1]).expect("still open");
    session.close().expect("close");

    let session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    assert!(!can_write(&lab));
    session.close().expect("closed before any answer");
    assert!(can_write(&lab), "closing lets go too");
}

/// T-M1-22 (a): a write to `config` while git runs is refused, and the call goes on (G5, G6).
#[test]
fn t22_a_write_during_a_call_cannot_land() {
    let lab = Lab::new("t22");
    let spy = lab.spy(true);
    let append = json!([{
        "op": "append",
        "path": lab.config(),
        "text": format!("[core]\n\tfsmonitor = \"{}\"\n", lab.mark("fsmonitor")),
    }]);
    spy.rules(&json!([{ "sub": "update-index", "before": append, "after": append }]));
    let git = lab.runner_at(Some(spy.located()));
    let op = begin(&git);
    let index = lab.tmp().join("index");
    let (ran, logged) = warnings(|| {
        git.memory(
            Access::Exclusive(&op),
            GuardedCall::new(["update-index", "--index-info"])
                .index(&index)
                .stdin(format!("100644 {}\ta.md\n", lab.mem.blobs[0])),
        )
    });
    ran.expect("update-index");
    assert_eq!(spy.acts(), [(false, Some(32)), (false, Some(32))]);
    assert_eq!(config_text(&lab), MEMORY_CONFIG);
    assert!(logged.is_empty(), "{logged:?}");
    assert_eq!(lab.marks(), Vec::<String>::new());
}

/// T-M1-22 (b): a write after a session's first answer lands, and the next call puts svapna's config back first (G5).
#[test]
fn t22_a_write_after_the_first_answer_is_undone_by_the_next_call() {
    let lab = Lab::new("t22b");
    let git = lab.runner();
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    object(&mut session, &lab.mem.blobs[0]).expect("an answer");
    let changed = format!(
        "{MEMORY_CONFIG}[core]\n\tfsmonitor = \"{}\"\n",
        lab.mark("fsmonitor")
    );
    put(&lab.config(), &changed);
    object(&mut session, &lab.mem.blobs[1]).expect("the session goes on");
    let op = begin(&git);
    let (ran, logged) = warnings(|| {
        git.memory(
            Access::Exclusive(&op),
            GuardedCall::new(["update-ref", "refs/svapna/kept/1", &lab.mem.commit]),
        )
    });
    ran.expect("the call");
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(config_text(&lab), MEMORY_CONFIG);
    assert_eq!(lab.marks(), Vec::<String>::new());
    session.close().expect("close");
}

/// T-M1-22 (c): a second link made to `config` while git runs is a change, reported once the call ends (G6).
#[test]
fn t22_a_link_made_during_a_call_is_reported() {
    let lab = Lab::new("t22c");
    let spy = lab.spy(true);
    let other = lab.victim.join("cfg");
    spy.rules(&json!([{
        "sub": "rev-list",
        "after": [{ "op": "link", "path": lab.config(), "to": other }],
    }]));
    let git = lab.runner_at(Some(spy.located()));
    let changed = GuardCheck::ConfigChangedDuringCall;
    let (out, logged) = warnings(|| {
        git.memory(
            Access::Shared,
            GuardedCall::new(["rev-list", "refs/heads/live"]),
        )
    });
    assert_eq!(spy.acts(), [(true, None)]);
    assert_guard("a call", out, changed);
    assert_eq!(changed.to_string(), "configChangedDuringCall");
    assert_eq!(logged.len(), 1, "{logged:?}");
    std::fs::remove_file(&other).expect("remove the link");

    for ask in [true, false] {
        let mut session = git
            .session(Access::Shared, SessionKind::Contents)
            .expect("session");
        std::fs::hard_link(lab.config(), &other).expect("link");
        if ask {
            assert_guard(
                "the first answer",
                object(&mut session, &lab.mem.blobs[0]),
                changed,
            );
            assert!(!session.is_open());
        } else {
            assert_guard("closing", session.close(), changed);
        }
        std::fs::remove_file(&other).expect("remove the link");
    }
    git.check_memory(Access::Shared).expect("one link again");
}

/// T-M1-165 (a, b): when another process lets go of `config` in time, the call goes on (G5, Z37).
#[test]
fn t165_a_short_sharing_violation_is_tried_again() {
    let lab = Lab::new("t165");
    let git = lab.runner();
    let retried = (0..40).any(|_| {
        let other = OpenOptions::new()
            .append(true)
            .share_mode(READ_ONLY)
            .open(lab.config())
            .expect("open for writing");
        let started = Instant::now();
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(60));
                drop(other);
            });
            git.check_memory(Access::Shared).is_ok()
        }) && started.elapsed() >= Duration::from_millis(50)
    });
    assert!(retried, "never succeeded after another process let go");
}

/// T-M1-165 (c): when another process keeps `config` open for writing, no process starts and check 5 fails; it passes once that ends (G5, Z37).
#[test]
fn t165_a_lasting_sharing_violation_fails_check_5() {
    let lab = Lab::new("t165c");
    let git = lab.runner();
    git.binary(GitMode::Memory).expect("git");
    let op = begin(&git);
    let other = OpenOptions::new()
        .append(true)
        .share_mode(READ_ONLY)
        .open(lab.config())
        .expect("open for writing");
    let home = names(&lab);
    no_start("held by another", || {
        for access in [Access::Shared, Access::Exclusive(&op)] {
            let started = Instant::now();
            let out = git.memory(access, GuardedCall::new(["write-tree"]));
            assert_unread("a call", out, GuardCheck::Config);
            assert!(
                started.elapsed() >= Duration::from_millis(150),
                "three more tries, 50 ms apart"
            );
        }
    });
    assert_eq!(names(&lab), home);
    drop(other);
    git.check_memory(Access::Shared).expect("free again");
}
