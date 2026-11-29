//! How git is found and launched, through the seams of S34: the pure locator
//! and the resolver's explicit git path (T-P1.2-111 to 116; P1a, S15, S27,
//! S28, S33, S34, S39).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_store::git::GIT_TIMEOUT;
use svapna_store::{
    GitLocatorInputs, GitStatus, ProjectId, ProjectResolver, Resolution, git_candidates, locate_git,
};

use super::support::{
    Home, TempDir, powershell_out, read_str, real_git, repo, resolver, roots, s, write,
};

/// A recorder `git.cmd`: logs its arguments, working folder and part of the
/// git environment to `calls.log` next to itself, then acts per `mode.txt`:
/// `forward` (run the real git), `refuse` (git's dubious-ownership refusal),
/// `sleep` (start a long-running child and wait for it).
struct Recorder {
    dir: TempDir,
}

impl Recorder {
    fn new(mode: &str) -> Self {
        let dir = TempDir::new("recorder");
        let script = format!(
            "@echo off\r\n\
             >>\"%~dp0calls.log\" echo ARGS %*\r\n\
             >>\"%~dp0calls.log\" echo CWD %CD%\r\n\
             >>\"%~dp0calls.log\" echo ENV PROMPT=%GIT_TERMINAL_PROMPT% LOCKS=%GIT_OPTIONAL_LOCKS% DIR=%GIT_DIR%\r\n\
             set /p MODE=<\"%~dp0mode.txt\"\r\n\
             if \"%MODE%\"==\"refuse\" (\r\n\
             >&2 echo fatal: detected dubious ownership in repository at 'x'\r\n\
             exit /b 128\r\n\
             )\r\n\
             if \"%MODE%\"==\"sleep\" (\r\n\
             powershell.exe -NoProfile -Command \"Start-Sleep 60 # svapna-sleeper-%~dp0\"\r\n\
             exit /b 0\r\n\
             )\r\n\
             \"{}\" %*\r\n\
             exit /b %ERRORLEVEL%\r\n",
            s(&real_git())
        );
        write(&dir.join("git.cmd"), script);
        write(&dir.join("mode.txt"), mode);
        Self { dir }
    }

    fn exe(&self) -> PathBuf {
        self.dir.join("git.cmd")
    }

    fn log(&self) -> String {
        let p = self.dir.join("calls.log");
        if p.exists() {
            read_str(&p)
        } else {
            String::new()
        }
    }
}

fn status(r: &Resolution) -> GitStatus {
    match r {
        Resolution::Project { git, .. } | Resolution::Ask { git, .. } => *git,
    }
}

fn project(r: Resolution) -> ProjectId {
    match r {
        Resolution::Project { project_id, .. } => project_id,
        Resolution::Ask { ask, .. } => panic!("unexpected ask {ask:?}"),
    }
}

/// T-P1.2-111: every git call has fixed arguments with fsmonitor off and the
/// folder after `-C`, runs from the store root (never the picked folder),
/// with prompts and optional locks off (P1a, S27, S34).
#[test]
fn t111_git_launch_recorded() {
    let home = Home::new("t111");
    let repos = TempDir::new("t111-repos");
    let a = repos.join("A");
    repo(&a, &["a1"]);
    let rec = Recorder::new("forward");
    let r = ProjectResolver::new(Arc::clone(&home.store), Some(rec.exe()));
    let res = r.resolve(&s(&a)).expect("resolve");
    assert_eq!(status(&res), GitStatus::Ok);
    let id = project(res);
    assert_eq!(
        home.store.load_project(&id).expect("project").root_commits,
        roots(&a)
    );
    let log = rec.log();
    let calls: Vec<&str> = log.lines().filter(|l| l.starts_with("ARGS ")).collect();
    assert!(!calls.is_empty(), "the recorder never ran");
    for c in &calls {
        // cmd.exe receives Rust's batch quoting; compare without quotes.
        let c = c.replace('"', "");
        assert!(
            c.starts_with("ARGS --no-pager -c core.fsmonitor=false -C "),
            "unexpected argument order: {c}"
        );
        assert!(c.contains(&s(&a)), "folder not passed: {c}");
        assert!(
            !c.contains("safe.directory"),
            "svapna overrode safe.directory: {c}"
        );
    }
    for l in log.lines().filter(|l| l.starts_with("CWD ")) {
        let cwd = &l["CWD ".len()..];
        assert!(
            !cwd.eq_ignore_ascii_case(&s(&a)),
            "git ran in the picked folder: {cwd}"
        );
        assert!(cwd.eq_ignore_ascii_case(&s(home.root())), "cwd {cwd}");
    }
    for l in log.lines().filter(|l| l.starts_with("ENV ")) {
        assert!(l.contains("PROMPT=0") && l.contains("LOCKS=0"), "{l}");
        assert!(
            l.trim_end().ends_with("DIR="),
            "a GIT_ variable reached git: {l}"
        );
    }
}

/// T-P1.2-112: the locator is a pure function of the registry values and
/// PATH, in the order machine, user, PATH (S27, S34).
#[test]
fn t112_locator_order() {
    let t = TempDir::new("t112");
    let machine = t.dir("machine");
    let user = t.dir("user");
    let on_path = t.dir("onpath");
    let stale = t.join("stale-install");
    write(&machine.join("cmd").join("git.exe"), "");
    write(&user.join("bin").join("git.exe"), "");
    write(&on_path.join("git.exe"), "");
    let path_of = |dirs: &[&Path]| -> OsString { std::env::join_paths(dirs).expect("join") };
    let inputs = |m: Option<&Path>, u: Option<&Path>, p: Option<OsString>| GitLocatorInputs {
        machine_install_path: m.map(|x| x.as_os_str().to_owned()),
        user_install_path: u.map(|x| x.as_os_str().to_owned()),
        path: p,
    };
    let all = inputs(Some(&machine), Some(&user), Some(path_of(&[&on_path])));
    assert_eq!(locate_git(&all), Some(machine.join("cmd").join("git.exe")));
    assert_eq!(
        locate_git(&inputs(None, Some(&user), Some(path_of(&[&on_path])))),
        Some(user.join("bin").join("git.exe"))
    );
    assert_eq!(
        locate_git(&inputs(None, None, Some(path_of(&[&on_path])))),
        Some(on_path.join("git.exe"))
    );
    assert_eq!(
        locate_git(&inputs(Some(&stale), None, Some(path_of(&[&on_path])))),
        Some(on_path.join("git.exe"))
    );
    assert_eq!(locate_git(&inputs(None, None, None)), None);
    // Relative entries are never candidates, so nothing is searched in the
    // working folder; every candidate is absolute.
    let rel = OsString::from(format!(".;relative\\dir;{}", s(&on_path)));
    let cands = git_candidates(&inputs(
        Some(Path::new("relative-install")),
        None,
        Some(rel),
    ));
    assert!(cands.iter().all(|c| c.is_absolute()), "{cands:?}");
    assert_eq!(cands, vec![on_path.join("git.exe")]);
    assert_eq!(
        git_candidates(&all)[..2],
        [
            machine.join("cmd").join("git.exe"),
            machine.join("bin").join("git.exe")
        ]
    );
}

/// T-P1.2-113: a git call that hits its timeout is killed with its whole tree
/// and the folder resolves path-keyed as refused, reason timeout (S27, S33).
#[test]
fn t113_git_timeout() {
    assert_eq!(GIT_TIMEOUT, Duration::from_secs(10));
    let home = Home::new("t113");
    let repos = TempDir::new("t113-repos");
    let a = repos.join("A");
    repo(&a, &["a1"]);
    let rec = Recorder::new("sleep");
    let r = ProjectResolver::new(Arc::clone(&home.store), Some(rec.exe()))
        .with_git_timeout(Duration::from_secs(3));
    let start = Instant::now();
    let res = r.resolve(&s(&a)).expect("resolve");
    let took = start.elapsed();
    assert_eq!(status(&res), GitStatus::Refused { timeout: true });
    assert!(took < Duration::from_secs(8), "took {took:?}");
    let id = project(res);
    assert!(
        home.store
            .load_project(&id)
            .expect("p")
            .root_commits
            .is_empty()
    );
    // The sleeping child must be gone with the tree.
    std::thread::sleep(Duration::from_millis(500));
    let token = format!("svapna-sleeper-{}", s(&rec.dir.path));
    let left = powershell_out(&format!(
        "@(Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and $_.CommandLine -like '*{}*' -and $_.CommandLine -like '*Start-Sleep*' }}).Count",
        token.replace('\'', "''")
    ));
    assert_eq!(
        left.trim(),
        "0",
        "the git call's child survived the timeout"
    );
}

/// T-P1.2-114: with git missing every pick is path-keyed and marked
/// `gitMissing`, plain folders included (S28, S39).
#[test]
fn t114_git_missing() {
    let home = Home::new("t114");
    let repos = TempDir::new("t114-repos");
    let a = repos.join("A");
    repo(&a, &["a1"]);
    let plain = repos.dir("plain");
    for git in [None, Some(repos.join("no-such\\git.exe"))] {
        let r = ProjectResolver::new(Arc::clone(&home.store), git);
        let first = r.resolve(&s(&a)).expect("resolve");
        assert_eq!(status(&first), GitStatus::Missing);
        let id = project(first);
        assert_eq!(project(r.resolve(&s(&a)).expect("again")), id);
        assert!(
            home.store
                .load_project(&id)
                .expect("p")
                .root_commits
                .is_empty()
        );
        let p = r.resolve(&s(&plain)).expect("plain");
        assert_eq!(status(&p), GitStatus::Missing);
    }
}

/// T-P1.2-115 (a): git's dubious-ownership refusal makes the folder
/// path-keyed and `gitRefused`; svapna never passes `safe.directory` (S28).
#[test]
fn t115_git_refused() {
    let home = Home::new("t115");
    let repos = TempDir::new("t115-repos");
    let a = repos.join("A");
    repo(&a, &["a1"]);
    let rec = Recorder::new("refuse");
    let r = ProjectResolver::new(Arc::clone(&home.store), Some(rec.exe()));
    let res = r.resolve(&s(&a)).expect("resolve");
    assert_eq!(status(&res), GitStatus::Refused { timeout: false });
    let id = project(res);
    assert!(
        home.store
            .load_project(&id)
            .expect("p")
            .root_commits
            .is_empty()
    );
    assert!(!rec.log().contains("safe.directory"));
}

/// T-P1.2-116: once git works again, a path-keyed folder's roots bind to its
/// project (S15, S28). When another project already holds those roots, the
/// pick is a commit-vs-path disagreement and asks, listing both (P2, S25).
#[test]
fn t116_fixing_git_binds_roots() {
    let home = Home::new("t116");
    let repos = TempDir::new("t116-repos");
    let b = repos.join("B");
    repo(&b, &["b1", "b2"]);
    let missing = ProjectResolver::new(Arc::clone(&home.store), None);
    let g = project(missing.resolve(&s(&b)).expect("missing"));
    let refused = Recorder::new("refuse");
    let refusing = ProjectResolver::new(Arc::clone(&home.store), Some(refused.exe()));
    assert_eq!(project(refusing.resolve(&s(&b)).expect("refused")), g);
    let fixed = resolver(&home.store);
    let res = fixed.resolve(&s(&b)).expect("fixed");
    assert_eq!(status(&res), GitStatus::Ok);
    assert_eq!(
        project(res),
        g,
        "S15: roots did not bind to the path-keyed project"
    );
    assert_eq!(
        home.store.load_project(&g).expect("g").root_commits,
        roots(&b)
    );

    // The same, for a clone of a repo another project already holds.
    let original = repos.join("orig");
    repo(&original, &["a1", "a2"]);
    let x = project(fixed.resolve(&s(&original)).expect("x"));
    let a = repos.join("A");
    super::support::git(
        &repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&original), &s(&a)],
    );
    let ga = project(missing.resolve(&s(&a)).expect("missing"));
    assert_ne!(ga, x);
    match fixed.resolve(&s(&a)).expect("fixed") {
        Resolution::Ask { ask, .. } => {
            let ids: Vec<_> = ask
                .candidates
                .iter()
                .map(|c| c.project_id.clone())
                .collect();
            assert!(ids.contains(&ga) && ids.contains(&x), "{ask:?}");
        }
        Resolution::Project { project_id, .. } => {
            assert!(project_id == ga || project_id == x, "{project_id}");
        }
    }
}
