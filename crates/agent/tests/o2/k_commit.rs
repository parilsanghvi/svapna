//! What an install leaves in the clone: its one commit, or the clone put back to its baseline: T-O2-24, 37 to 47, 51, library half (C, E4, I12).

use serde_json::json;
use svapna_agent::seams;
use svapna_agent::workspace::{Prepared, Unbrought, check_unbrought};
use svapna_protocol::{InstallOutcome, InstallReason, TaskFlag, WorkspaceState};

use crate::r::*;
use crate::w::*;

const READY: WorkspaceState = WorkspaceState::Ready;
const PASS: &str = "mkdir -p node_modules/x\necho made > node_modules/x/index.js\necho LOCK2 > package-lock.json\necho gen > gen.txt";
const FAIL: &str = "mkdir -p node_modules/pkg1\necho half > node_modules/pkg1/a.js\necho notes > install-notes.txt\nprintf half > package-lock.json\nexit 3";

fn base(done: &Done) -> String {
    done.rec.baseline_commit.clone().expect("baseline")
}

fn flags(done: &Done) -> Vec<TaskFlag> {
    done.install().flags.clone()
}

/// T-O2-37, 47, 51: a passed install is one commit on the baseline, made with no hook, signature or ignored file; a change from outside its job at that moment is the task's; its changes are no uncommitted work, and a discard goes back to it (C1, C2, E4).
#[test]
fn t37_install_commit() {
    let w = W::new("t37");
    let rig = Rig::new();
    let chat = w.lab.chat();
    let clone = w.lab.svwt.join(chat.short());
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "commit-tree", "before": [{ "append": clone.join("src/app.js"), "text": "from outside\n" }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let view = installing(&[".env"], &w.script("pass", PASS));
    let Prepared::Done(rec) = rig.prepare(&w, &env, &chat, 0, &view) else {
        panic!("cancelled");
    };
    let done = Done { chat, rec: *rec };
    let result = done.ended(READY, InstallOutcome::Passed);
    let want = ["gen.txt added", "package-lock.json modified"];
    assert_eq!(Done::listed(&result.changed), want);
    assert_eq!((result.changed_more, result.flags.len()), (0, 0));
    assert_eq!(result.reset.len(), 0);
    let commit = done.rec.install_commit.clone().expect("an install commit");
    let base = base(&done);
    let show = |format: &str| {
        let format = format!("--format={format}");
        w.lab.hg(&clone, &["log", "-1", &format, &commit])
    };
    assert_eq!(show("%P"), base);
    let message = format!("svapna install\n\nsvapna-chat: {}", done.chat.as_str());
    assert_eq!(show("%B"), message);
    assert_eq!(show("%G?"), "N");
    let status = w.lab.name_status(&clone, &base, &commit);
    assert_eq!(status, ["A gen.txt", "M package-lock.json"]);
    let branch = format!("refs/heads/svapna/{}", done.chat.short());
    assert_eq!(w.lab.hg(&clone, &["symbolic-ref", "HEAD"]), branch);
    assert_eq!(w.lab.hg(&clone, &["rev-parse", "HEAD"]), commit);
    let check = || check_unbrought(&w.lab.env, &w.lab.store, &done.chat);
    let Unbrought::Kept { uncommitted, .. } = check() else {
        panic!("the outside change doesn't count");
    };
    assert!(uncommitted);
    let start = Some(commit.as_str());
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    let changed: Vec<&str> = task.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(changed, ["src/app.js"]);
    w.lab.discard(&done.chat, start).expect("discard");
    settled_at(&w, &clone, &done.chat, &commit);
    assert_eq!(read(&clone.join("package-lock.json")), b"LOCK2\n");
    assert_eq!(read(&clone.join("node_modules/x/index.js")), b"made\n");
    assert_eq!(check(), Unbrought::Clear);
    assert_eq!(w.file(&done.chat)["installCommit"], json!(commit));
}

/// T-O2-38, 39, 40: an install that changes nothing makes no commit; its own commits, branches, index entries, nested repositories and links don't reach svapna's, and the flags say so (C1, C2, C4).
#[test]
fn t38_what_the_install_does_to_git() {
    let w = W::new("t38");
    let rig = Rig::new();
    let victim = posix(&w.lab.victim);
    let store = put(w.lab.base(), "store/f", "store\n");
    let nest = format!(
        "mkdir -p vendor/sub\ngit init -q vendor/sub\necho in > vendor/sub/in.txt\nln '{}' hl.txt\ncmd //c mklink //J lnk \"$(cygpath -w '{victim}')\" > /dev/null\necho LOCK2 > package-lock.json",
        posix(&store)
    );
    let commit = "git config user.name a\ngit config user.email a@b\necho LOCK2 > package-lock.json\ngit commit -qam mine";
    let many =
        "mkdir -p .cache\nfor i in $(seq 300); do echo $i > .cache/$i; done\ngit add -f .cache";
    let branch = "git checkout -qb other\necho LOCK2 > package-lock.json";
    let lock = &["package-lock.json modified"][..];
    let switched = &[TaskFlag::BranchSwitched][..];
    let links = &[TaskFlag::NestedRepoSkipped, TaskFlag::LinkSkipped][..];
    for (name, body, changed, want) in [
        ("noop", "true", &[][..], &[][..]),
        ("detach", "git checkout -q --detach", &[], switched),
        ("addf", many, &[], &[]),
        ("commit", commit, lock, &[TaskFlag::AgentCommitsFolded]),
        ("branch", branch, lock, switched),
        ("nest", &nest, lock, links),
    ] {
        let before = snap(&w.lab.victim);
        let done = rig.run(&w, &installing(&[], &w.script(name, body)));
        let result = done.ended(READY, InstallOutcome::Passed);
        assert_eq!(Done::listed(&result.changed), changed, "{name}");
        for flag in want {
            assert!(flags(&done).contains(flag), "{name}: {:?}", flags(&done));
        }
        if want.is_empty() {
            assert!(flags(&done).is_empty(), "{name}: {:?}", flags(&done));
        }
        let base = base(&done);
        let commit = done.rec.install_commit.clone();
        assert_eq!(commit.is_some(), !changed.is_empty(), "{name}");
        let at = commit.unwrap_or_else(|| base.clone());
        let clone = done.clone();
        if name == "nest" {
            assert_eq!(w.lab.hg(&clone, &["rev-parse", "HEAD"]), at);
            let status = w.lab.name_status(&clone, &base, &at);
            assert_eq!(status, ["M package-lock.json"]);
        } else {
            settled_at(&w, &clone, &done.chat, &at);
        }
        if at != base {
            let parents = format!("{at}^@");
            assert_eq!(w.lab.hg(&clone, &["rev-parse", &parents]), base);
        }
        same_snap(&before, &snap(&w.lab.victim), "the victim");
    }
}

/// T-O2-39, 41: a failed install is put back to the baseline, its staged entries with it, its ignored files left and copied files untouched (C3, J10, P3).
#[test]
fn t41_put_back() {
    let w = W::new("t41");
    let rig = Rig::new();
    let body = format!("mkdir -p .cache\necho 1 > .cache/1\ngit add -f .cache .env\n{FAIL}");
    let done = rig.run(&w, &installing(&[".env"], &w.script("fail", &body)));
    let result = done.ended(READY, InstallOutcome::Failed);
    assert_eq!(result.exit_code, Some(3));
    let reset = Done::listed(&result.reset);
    assert_eq!(reset.len(), 2, "{reset:?}");
    assert!(reset[0].starts_with("install-notes.txt "));
    assert_eq!(reset[1], "package-lock.json modified");
    assert_eq!((&done.rec.install_commit, result.changed.len()), (&None, 0));
    let clone = done.clone();
    settled_at(&w, &clone, &done.chat, &base(&done));
    let lock = read(&w.lab.repo.join("package-lock.json"));
    assert_eq!(read(&clone.join("package-lock.json")), lock);
    assert!(!clone.join("install-notes.txt").exists());
    assert_eq!(read(&clone.join("node_modules/pkg1/a.js")), b"half\n");
    assert_eq!(read(&clone.join(".env")), ENV.as_bytes());
    let log = w.lab.hg(&clone, &["log", "--all", "-p", "--format=%H"]);
    assert!(!log.contains(SECRET));
}

/// T-O2-42: each list holds 1,000 paths and counts the rest, while the commit or reset covers them all (P3).
#[test]
fn t42_bounded_lists() {
    let w = W::new("t42");
    w.fill("many", 1_001, 2);
    w.lab.hg(&w.lab.repo, &["add", "many"]);
    w.lab.hg(&w.lab.repo, &["commit", "-q", "-m", "many"]);
    let rig = Rig::new();
    let all = "for f in many/*; do echo new > $f; done";
    let done = rig.run(&w, &installing(&[], &w.script("all", all)));
    let result = done.ended(READY, InstallOutcome::Passed);
    assert_eq!((result.changed.len(), result.changed_more), (1_000, 1));
    let commit = done.rec.install_commit.clone().expect("a commit");
    let status = w.lab.name_status(&done.clone(), &base(&done), &commit);
    assert_eq!(status.len(), 1_001);
    let body = format!("{all}\nexit 1");
    let done = rig.run(&w, &installing(&[], &w.script("fail", &body)));
    let result = done.ended(READY, InstallOutcome::Failed);
    assert_eq!((result.reset.len(), result.reset_more), (1_000, 1));
    settled_at(&w, &done.clone(), &done.chat, &base(&done));
    let body = format!("{all}\ngit checkout -q many/01000");
    let done = rig.run(&w, &installing(&[], &w.script("most", &body)));
    let result = done.install();
    assert_eq!((result.changed.len(), result.changed_more), (1_000, 0));
}

/// T-O2-24: an install that un-ignores copied files commits the rule it changed and none of them (I12, C4).
#[test]
fn t24_unignored_by_the_install() {
    let w = W::new("t24");
    let rig = Rig::new();
    let body = "grep -v '^.env$' .gitignore > t\ncat t > .gitignore\nrm t";
    let done = rig.run(&w, &installing(&[".env"], &w.script("unignore", body)));
    let result = done.ended(READY, InstallOutcome::Passed);
    assert_eq!(Done::listed(&result.changed), [".gitignore modified"]);
    assert_eq!(result.flags, [TaskFlag::CopiedPathLeftOut]);
    let clone = done.clone();
    assert_eq!(read(&clone.join(".env")), ENV.as_bytes());
    assert_eq!(read(&clone.join("config/.env")), ENV_2.as_bytes());
    w.no_secret_object(&clone);
    let body = format!("{body}\nexit 1");
    let done = rig.run(&w, &installing(&[".env"], &w.script("fail", &body)));
    done.ended(READY, InstallOutcome::Failed);
    settled_at(&w, &done.clone(), &done.chat, &base(&done));
    assert_eq!(read(&done.clone().join(".env")), ENV.as_bytes());
}

/// The git commands a commit or a reset after the install would run.
const SUBS: [&str; 4] = ["commit-tree", "reset", "update-index", "diff-files"];

/// T-O2-43: an install whose job won't empty fails the workspace over every other ending, with no commit, reset or folder left (C1, C5, J8).
#[test]
fn t43_job_not_empty() {
    let w = W::new("t43");
    let pass = w.script("pass", PASS);
    let wait = w.script("wait", "touch \"$SIG/started\"\nsleep 600");
    let started = w.sig().join("started");
    let count = |spy: &crate::h::Spy| SUBS.map(|sub| calls(spy, sub).len());
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let plain = Rig::new().run_in(&w, &env, &installing(&[".env"], ""));
    assert_eq!(plain.rec.state, WorkspaceState::Ready);
    let before = count(&spy);
    seams::set_install_job_stuck(true);
    for (command, limit, stopped) in [
        (&pass, None, false),
        (&wait, Some(2), false),
        (&wait, None, true),
    ] {
        let spy = w.lab.spy(&json!({}));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let rig = Rig::new();
        let _ = std::fs::remove_file(&started);
        seams::set_install_limit(limit);
        let done = std::thread::scope(|s| {
            if stopped {
                let (stop, started) = (rig.stop.clone(), &started);
                s.spawn(move || {
                    wait_for(started);
                    stop.cancel();
                });
            }
            rig.run_in(&w, &env, &installing(&[".env"], command))
        });
        let result = done.ended(WorkspaceState::Failed, InstallOutcome::Failed);
        assert_eq!(result.reason, Some(InstallReason::JobNotEmpty));
        assert!(done.rec.install_commit.is_none() && done.rec.path.is_none());
        assert_eq!(done.rec.attempts, 1);
        assert_eq!(w.clones(), [plain.chat.short().to_string()]);
        assert_eq!(count(&spy), before, "{SUBS:?}");
        let log = &w.install_log(&done.chat)[0];
        assert_eq!(log["outcome"], "failed");
        assert_eq!(log["reason"], "jobNotEmpty");
    }
    seams::set_install_job_stuck(false);
    seams::set_install_limit(None);
}

/// T-O2-44: a reset that can't finish fails the workspace; the next attempt is a new clone that copies and installs again (C5, F5).
#[test]
fn t44_reset_fails() {
    let w = W::new("t44");
    let rig = Rig::new();
    let chat = w.lab.chat();
    let view = installing(&[".env"], &w.script("fail", FAIL));
    let attempt = |attempts| {
        let Prepared::Done(rec) = rig.prepare(&w, &w.lab.env, &chat, attempts, &view) else {
            panic!("cancelled");
        };
        Done {
            chat: chat.clone(),
            rec: *rec,
        }
    };
    seams::set_install_reset_fails(true);
    let first = attempt(0);
    seams::set_install_reset_fails(false);
    first.ended(WorkspaceState::Failed, InstallOutcome::Failed);
    assert_eq!(first.rec.attempts, 1);
    assert!(first.rec.path.is_none() && first.rec.copied_items.is_none());
    assert!(w.clones().is_empty(), "{:?}", w.clones());
    let second = attempt(1);
    second.ended(READY, InstallOutcome::Failed);
    assert_eq!(second.items(), [".env", "config/.env"]);
    settled_at(&w, &second.clone(), &chat, &base(&second));
    assert_eq!(w.starts(), ["fail", "fail"]);
    assert_eq!(w.install_log(&chat).len(), 2);
}

/// A passed install whose commit fails leaves no clone the next task could take its changes from; the spec names no outcome for it, so this pins what is built (C2, C5).
#[test]
fn t44_commit_fails() {
    let w = W::new("t44c");
    let rig = Rig::new();
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "commit-tree", "real": false, "exit": 128 },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = rig.run_in(&w, &env, &installing(&[], &w.script("pass", PASS)));
    done.ended(WorkspaceState::Failed, InstallOutcome::Passed);
    assert_eq!(done.rec.attempts, 1);
    assert!(done.rec.install_commit.is_none() && done.rec.path.is_none());
    assert!(w.clones().is_empty(), "{:?}", w.clones());
    let message = done.rec.message.as_deref().expect("a message");
    for word in ["install", CANARY, "passed"] {
        assert!(!message.contains(word), "{message}");
    }
}

const LOCKS: &str = "for l in index HEAD config packed-refs other; do echo > .git/$l.lock; done\nmkdir -p .git/refs/heads/svapna\necho > .git/refs/heads/svapna/zz.lock";

/// T-O2-45: the listed git locks an install leaves are deleted before its commit or the reset, others stay, and git works in the clone after (C6).
#[test]
fn t45_stale_locks() {
    let w = W::new("t45");
    let rig = Rig::new();
    for (end, outcome) in [
        ("exit 0", InstallOutcome::Passed),
        ("exit 1", InstallOutcome::Failed),
    ] {
        let body = format!("{LOCKS}\necho LOCK2 > package-lock.json\n{end}");
        let done = rig.run(&w, &installing(&[], &w.script("locks", &body)));
        done.ended(READY, outcome);
        let clone = done.clone();
        assert_eq!(locks(&clone), ["other.lock"]);
        let commit = done.rec.install_commit.clone();
        assert_eq!(commit.is_some(), end == "exit 0");
        let at = commit.unwrap_or_else(|| base(&done));
        settled_at(&w, &clone, &done.chat, &at);
        put(&clone, "src/app.js", "the agent\n");
        w.lab.hg(&clone, &["add", "-A"]);
        w.lab.hg(&clone, &["commit", "-q", "-m", "mine"]);
        let start = done.rec.start_base();
        assert_eq!(start, Some(at.as_str()));
        let task = w.lab.commit(&done.chat, start, "task").expect("commit");
        assert_eq!(task.changed.len(), 1);
    }
}

/// T-O2-45, 46: a link at or above a lock file, or other object folders, make the clone `damaged` before anything is deleted, committed or put back (C6, J10, G4).
#[test]
fn t46_damaged() {
    let w = W::new("t46");
    let rig = Rig::new();
    let refs = w.lab.victim.join("refs");
    put(&refs, "zz.lock", "victim lock\n");
    let junction = format!(
        "echo > .git/HEAD.lock\necho > .git/config.lock\nrm -rf .git/refs/heads/svapna\ncmd //c mklink //J '.git\\refs\\heads\\svapna' \"$(cygpath -w '{}')\" > /dev/null",
        posix(&refs)
    );
    let alternates = format!(
        "echo '{}' > .git/objects/info/alternates",
        posix(&w.lab.victim)
    );
    let target = w.lab.victim.join("v.txt");
    let link = format!(
        "echo > .git/HEAD.lock\necho > .git/config.lock\ncmd //c mklink '.git\\index.lock' \"$(cygpath -w '{}')\" > /dev/null",
        posix(&target)
    );
    let mut rows = vec![("junction", junction), ("alternates", alternates)];
    if symlink_file(&w.lab.base().join("probe-link"), &target) {
        rows.push(("symlink", link));
    } else {
        skip("T-O2-45", "this machine can't make a symbolic link");
    }
    let before = snap(&w.lab.victim);
    for (name, body) in &rows {
        for (end, outcome) in [
            ("exit 0", InstallOutcome::Passed),
            ("exit 3", InstallOutcome::Failed),
        ] {
            let body = format!("{body}\necho LOCK2 > package-lock.json\n{end}");
            let done = rig.run(&w, &installing(&[], &w.script(name, &body)));
            let result = done.ended(WorkspaceState::Damaged, outcome);
            assert!(result.reset.is_empty(), "{name}");
            assert!(done.rec.install_commit.is_none(), "{name}");
            assert_eq!(done.rec.attempts, 0, "{name}");
            let clone = done.clone();
            let lock = read(&clone.join("package-lock.json"));
            assert_eq!(lock, b"LOCK2\n", "{name}");
            if *name != "alternates" {
                for lock in ["HEAD.lock", "config.lock"] {
                    assert!(clone.join(".git").join(lock).exists(), "{name}");
                }
            }
            same_snap(&before, &snap(&w.lab.victim), "the victim");
        }
    }
}

/// T-O2-46: config and hooks an install plants run nothing; its config edit is put back and flagged, after a pass and a failure (C1, C3, C4, G3, G5).
#[test]
fn t46_planted_programs() {
    let w = W::new("t46p");
    let rig = Rig::new();
    put(w.lab.base(), "mark.sh", w.lab.marker_script("planted"));
    let mark = posix(&w.lab.base().join("mark.sh"));
    let plant = format!(
        "mkdir -p .git/hooks\nfor h in pre-commit post-commit reference-transaction post-index-change; do cp '{mark}' .git/hooks/$h; done\necho '* filter=x' > .git/info/attributes\necho LOCK2 > package-lock.json\ngit config filter.x.clean '{mark}'\ngit config core.fsmonitor '{mark}'"
    );
    for (end, outcome) in [
        ("exit 0", InstallOutcome::Passed),
        ("exit 3", InstallOutcome::Failed),
    ] {
        let body = format!("{plant}\nrm -f '{}'\n{end}", posix(&w.lab.hits()));
        let done = rig.run(&w, &installing(&[], &w.script("plant", &body)));
        w.lab.no_marker();
        done.ended(READY, outcome);
        assert!(
            flags(&done).contains(&TaskFlag::ConfigRestored),
            "{:?}",
            flags(&done)
        );
        let config = read(&done.clone().join(".git/config"));
        let config = String::from_utf8_lossy(&config);
        assert!(!config.contains("mark.sh"), "{config}");
        assert_eq!(locks(&done.clone()), Vec::<String>::new());
    }
}

/// T-O2-53: a Stop after the shell exited changes nothing: the outcome stays `passed` and the commit is made (R1).
#[test]
fn t53_late_stop() {
    let w = W::new("t53l");
    let rig = Rig::new();
    let exited = w.lab.base().join("exited");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "commit-tree", "before": [{ "write": exited, "text": "x" }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let view = installing(&[], &w.script("pass", PASS));
    let done = std::thread::scope(|s| {
        let stop = rig.stop.clone();
        s.spawn(move || {
            wait_for(&exited);
            stop.cancel();
        });
        rig.run_in(&w, &env, &view)
    });
    done.ended(READY, InstallOutcome::Passed);
    assert!(done.rec.install_commit.is_some());
}
