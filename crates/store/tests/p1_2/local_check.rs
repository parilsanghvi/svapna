//! The local check before the probe's git calls (T-P1.2-133 to 136; S28, S15, S26).

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use svapna_store::{GitStatus, Project, ProjectId, ProjectResolver, Resolution};

use super::recorder_exe;
use super::support::{
    Home, TempDir, commit, git, read_str, real_git, repo, resolver, roots, s, toplevel, write,
};

/// A local path in a form the rule doesn't know.
fn unknown_form(path: &Path) -> String {
    format!("//?/{}", s(path).replace('\\', "/"))
}

fn include(git_dir: &Path) -> String {
    let target = unknown_form(&git_dir.join("no-such-file"));
    format!("\n[include]\n\tpath = \"{target}\"\n")
}

fn not_local(git_dir: &Path) {
    let config = git_dir.join("config");
    let text = std::fs::read_to_string(&config).unwrap_or_default();
    write(&config, text + &include(git_dir));
}

/// Logs each call, runs the real git, and after the nth call writes `text` over `file`.
struct Recorder {
    dir: TempDir,
}

impl Recorder {
    fn new() -> Self {
        let dir = TempDir::new("local-recorder");
        let script = format!(
            "@echo off\r\n\
             set N=0\r\n\
             if exist \"%~dp0count.txt\" set /p N=<\"%~dp0count.txt\"\r\n\
             set /a N+=1\r\n\
             >\"%~dp0count.txt\" echo %N%\r\n\
             >>\"%~dp0calls.log\" echo ARGS %*\r\n\
             \"{}\" %*\r\n\
             set CODE=%ERRORLEVEL%\r\n\
             if exist \"%~dp0change%N%.cmd\" call \"%~dp0change%N%.cmd\"\r\n\
             exit /b %CODE%\r\n",
            s(&real_git())
        );
        write(&dir.join("git.cmd"), script);
        recorder_exe::beside(&dir.path);
        Self { dir }
    }

    fn resolver(&self, home: &Home) -> ProjectResolver {
        ProjectResolver::new(Arc::clone(&home.store), Some(self.dir.join("git.exe")))
    }

    fn change_after(&self, nth: usize, file: &Path, text: &str) {
        let new = self.dir.join("new.txt");
        write(&new, text);
        write(
            &self.dir.join(&format!("change{nth}.cmd")),
            format!("@copy /y \"{}\" \"{}\" >nul\r\n", s(&new), s(file)),
        );
    }

    fn calls(&self) -> Vec<String> {
        let log = self.dir.join("calls.log");
        if !log.exists() {
            return Vec::new();
        }
        read_str(&log)
            .lines()
            .filter(|l| l.starts_with("ARGS "))
            .map(|l| l.replace('"', ""))
            .collect()
    }
}

fn resolve(r: &ProjectResolver, p: &Path) -> (ProjectId, GitStatus) {
    match r.resolve(&s(p)) {
        Ok(Resolution::Project { project_id, git }) => (project_id, git),
        other => panic!("{}: {other:?}", p.display()),
    }
}

fn load(home: &Home, id: &ProjectId) -> Project {
    home.store.load_project(id).expect("project")
}

fn assert_stopped(home: &Home, folder: &Path, what: &str) {
    let rec = Recorder::new();
    let r = rec.resolver(home);
    let (id, state) = resolve(&r, folder);
    assert_eq!(state, GitStatus::NotLocal, "{what}");
    let project = load(home, &id);
    assert!(project.root_commits.is_empty(), "{what}: {project:?}");
    assert_eq!(project.last_known_path, s(folder), "{what}");
    assert_eq!(resolve(&r, folder), (id, GitStatus::NotLocal), "{what}");
    assert_eq!(rec.calls(), Vec::<String>::new(), "{what}: git ran");
}

/// T-P1.2-133: a repo that isn't local stops every probe call; the folder is keyed by path (S28).
#[test]
fn t133_not_local_from_the_start() {
    let repos = TempDir::new("t133-repos");
    let home = Home::new("t133");
    let make = |name: &str| {
        let r = repos.join(name);
        repo(&r, &["a1"]);
        std::fs::create_dir_all(r.join("src")).expect("src");
        r
    };
    let settings = make("settings");
    not_local(&settings.join(".git"));
    let borrowed = make("borrowed");
    write(
        &borrowed.join(".git/objects/info/alternates"),
        format!("{}\n", unknown_form(&repos.join("no-objects"))),
    );
    let pointer = repos.dir("pointer");
    std::fs::create_dir_all(pointer.join("src")).expect("src");
    write(&pointer.join(".git"), "junk\n");
    let held = make("held");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(held.join(".git/config"))
        .expect("hold the settings");
    for (what, r) in [
        ("settings", &settings),
        ("borrowed objects", &borrowed),
        ("pointer", &pointer),
        ("held settings", &held),
    ] {
        assert_stopped(&home, r, what);
        assert_stopped(&home, &r.join("src"), what);
    }
    drop(lock);
}

/// T-P1.2-133: once a repo stops being local during a call, no later probe call starts (S28).
#[test]
fn t133_not_local_during_each_call() {
    let repos = TempDir::new("t133n-repos");
    let main = repos.join("main");
    repo(&main, &["a1"]);
    let linked = repos.join("linked");
    git(&main, &["worktree", "add", "-q", &s(&linked)]);
    let config = main.join(".git/config");
    let good = read_str(&config);
    let bad = format!("{good}{}", include(&main.join(".git")));
    for folder in [&main, &linked] {
        let dry = Recorder::new();
        let home = Home::new("t133n");
        assert_eq!(resolve(&dry.resolver(&home), folder).1, GitStatus::Ok);
        let total = dry.calls().len();
        assert!(total >= 3, "{:?}", dry.calls());
        for nth in 1..total {
            let rec = Recorder::new();
            rec.change_after(nth, &config, &bad);
            let home = Home::new("t133n");
            let (id, state) = resolve(&rec.resolver(&home), folder);
            write(&config, &good);
            assert_eq!(state, GitStatus::NotLocal, "after call {nth} of {total}");
            assert_eq!(rec.calls().len(), nth, "{:?}", rec.calls());
            assert!(load(&home, &id).root_commits.is_empty());
            assert_eq!(load(&home, &id).last_known_path, s(folder));
        }
    }
}

/// T-P1.2-134: every git folder from the picked folder up to the drive root counts (S28).
#[test]
fn t134_every_level_up_counts() {
    enum At {
        Nothing,
        Good(&'static str),
        Bad(&'static str),
        BadBare(&'static str),
        EmptyBelowBad,
        PlainBelowBad,
    }
    let rows = [
        ("nothing above", At::Nothing, true),
        ("a good repo above", At::Good("outer"), true),
        ("two levels up", At::Bad("outer"), false),
        ("one level up", At::Bad("outer/mid"), false),
        ("a bare git folder above", At::BadBare("outer"), false),
        ("an empty .git nearer", At::EmptyBelowBad, false),
        ("a plain folder below", At::PlainBelowBad, false),
        ("beside", At::Bad("outer/mid/beside"), true),
        ("below", At::Bad("outer/mid/repo/nested"), true),
    ];
    for (what, at, local) in rows {
        let t = TempDir::new("t134-repos");
        let home = Home::new("t134");
        let picked = t.join("outer/mid/repo");
        let sub = picked.join("src");
        let plain = matches!(at, At::PlainBelowBad);
        if !plain {
            repo(&picked, &["a1"]);
        }
        std::fs::create_dir_all(&sub).expect("src");
        match at {
            At::Nothing => {}
            At::Good(rel) => repo(&t.join(rel), &[]),
            At::Bad(rel) => {
                repo(&t.join(rel), &[]);
                not_local(&t.join(rel).join(".git"));
            }
            At::BadBare(rel) => {
                let bare = t.join("bare");
                git(&t.path, &["init", "-q", "--bare", &s(&bare)]);
                for name in ["HEAD", "config", "objects", "refs"] {
                    std::fs::rename(bare.join(name), t.join(rel).join(name)).expect("move");
                }
                not_local(&t.join(rel));
            }
            At::EmptyBelowBad => {
                std::fs::create_dir_all(sub.join(".git")).expect("empty .git");
                not_local(&picked.join(".git"));
            }
            At::PlainBelowBad => {
                repo(&t.join("outer"), &[]);
                not_local(&t.join("outer/.git"));
            }
        }
        if local {
            let r = resolver(&home.store);
            let (id, state) = resolve(&r, &picked);
            assert_eq!(state, GitStatus::Ok, "{what}");
            assert_eq!(resolve(&r, &sub), (id.clone(), GitStatus::Ok), "{what}");
            assert_eq!(load(&home, &id).root_commits, roots(&picked), "{what}");
        } else {
            assert_stopped(&home, &sub, what);
            if !matches!(at, At::EmptyBelowBad) {
                assert_stopped(&home, &picked, what);
            }
        }
    }
}

fn listed_worktrees(rec: &Recorder) -> usize {
    let calls = rec.calls();
    calls.iter().filter(|c| c.contains(" worktree ")).count()
}

/// T-P1.2-135: when only another worktree's place can't be confirmed, the project keeps its key and nothing else changes (S28, S26).
#[test]
fn t135_only_another_worktree() {
    let repos = TempDir::new("t135-repos");
    let main = repos.join("main");
    repo(&main, &["a1", "a2"]);
    let (w1, w2) = (repos.join("w1"), repos.join("w2"));
    git(&main, &["worktree", "add", "-q", &s(&w1)]);
    git(&main, &["worktree", "add", "-q", &s(&w2)]);
    let sub = w1.join("src");
    std::fs::create_dir_all(&sub).expect("src");
    let want = roots(&main);
    let home = Home::new("t135");

    let before = Recorder::new();
    let r = before.resolver(&home);
    let (id, state) = resolve(&r, &main);
    assert_eq!(state, GitStatus::Ok);
    for folder in [&w1, &sub] {
        assert_eq!(resolve(&r, folder), (id.clone(), GitStatus::Ok));
    }
    assert_eq!(listed_worktrees(&before), 2, "{:?}", before.calls());
    let kept = load(&home, &id);
    assert_eq!(kept.root_commits, want);

    let entry = main.join(".git/worktrees/w2/gitdir");
    write(&entry, format!("{}\n", unknown_form(&w2.join(".git"))));
    let after = Recorder::new();
    let r = after.resolver(&home);
    for folder in [&main, &w1, &sub] {
        assert_eq!(
            resolve(&r, folder),
            (id.clone(), GitStatus::Ok),
            "{}",
            folder.display()
        );
    }
    assert_eq!(r.pending_asks(), vec![]);
    assert_eq!(load(&home, &id).root_commits, kept.root_commits);
    assert_eq!(load(&home, &id).last_known_path, kept.last_known_path);
    assert_eq!(listed_worktrees(&after), 0, "{:?}", after.calls());
    assert_eq!(after.calls().len(), before.calls().len() - 2);

    let fresh = Home::new("t135f");
    let (id, state) = resolve(&resolver(&fresh.store), &sub);
    assert_eq!(state, GitStatus::Ok);
    assert_eq!(load(&fresh, &id).root_commits, want);
    assert_eq!(load(&fresh, &id).last_known_path, toplevel(&w1));

    let pointer = unknown_form(&main.join(".git/worktrees/w1"));
    write(&w1.join(".git"), format!("gitdir: {pointer}\n"));
    assert_stopped(&Home::new("t135p"), &w1, "the picked worktree's own");
}

/// T-P1.2-136: once local again the folder's project gains its roots; a failing resolve changes no known project (S28, S15).
#[test]
fn t136_local_again() {
    let repos = TempDir::new("t136-repos");
    let home = Home::new("t136");
    let r = resolver(&home.store);
    let a = repos.join("a");
    repo(&a, &["a1"]);
    let a = PathBuf::from(toplevel(&a));
    let config = a.join(".git/config");
    let good = read_str(&config);
    not_local(&a.join(".git"));
    let (id, state) = resolve(&r, &a);
    assert_eq!(state, GitStatus::NotLocal);
    assert!(load(&home, &id).root_commits.is_empty());
    write(&config, &good);
    assert_eq!(resolve(&r, &a), (id.clone(), GitStatus::Ok));
    assert_eq!(load(&home, &id).root_commits, roots(&a));

    commit(&a, "a2");
    let known = load(&home, &id);
    not_local(&a.join(".git"));
    assert_eq!(resolve(&r, &a), (id.clone(), GitStatus::NotLocal));
    let now = load(&home, &id);
    assert_eq!(now.root_commits, known.root_commits);
    assert_eq!(now.last_known_path, known.last_known_path);
}

#[test]
fn the_recorder_forwards() {
    let repos = TempDir::new("fwd-repos");
    let a = repos.join("a");
    repo(&a, &["a1"]);
    let marker: PathBuf = repos.join("marker.txt");
    let rec = Recorder::new();
    rec.change_after(1, &marker, "changed");
    let home = Home::new("fwd");
    let (id, state) = resolve(&rec.resolver(&home), &a);
    assert_eq!(state, GitStatus::Ok);
    assert_eq!(load(&home, &id).root_commits, roots(&a));
    assert_eq!(read_str(&marker), "changed");
}
