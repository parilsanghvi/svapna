//! Perf PR 3: the project probe's roots in one `rev-list` call (T-PERF-31 to 35; Z3, S24 to S28, S31, S33, S39, N1).
#![expect(
    clippy::many_single_char_names,
    reason = "rows are named by their case letters"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use svapna_store::{GitStatus, ProjectResolver, Resolution};

use super::recorder_exe;
use super::support::{
    Entry, Home, TempDir, capture, commit, full, git, powershell_out, read_str, real_git, repo,
    roots, s, snapshot, toplevel, write,
};

/// A `git.cmd` that logs each call, then forwards, refuses, or fails or hangs a call whose arguments hold ` <word> `, per `mode.txt`.
struct Wrap {
    dir: TempDir,
}

impl Wrap {
    fn new(mode: &str) -> Self {
        let dir = TempDir::new("perf-wrap");
        let script = format!(
            "@echo off\r\n\
             setlocal\r\n\
             >>\"%~dp0calls.log\" echo ARGS %*\r\n\
             set /p MODE=<\"%~dp0mode.txt\"\r\n\
             for /f \"tokens=1,2\" %%a in (\"%MODE%\") do (\r\n\
             set \"KIND=%%a\"\r\n\
             set \"WORD=%%b\"\r\n\
             )\r\n\
             if \"%KIND%\"==\"refuse\" (\r\n\
             >&2 echo fatal: detected dubious ownership in repository at 'x'\r\n\
             exit /b 128\r\n\
             )\r\n\
             if \"%KIND%\"==\"forward\" goto run\r\n\
             echo %* | findstr /L /C:\" %WORD% \" >nul\r\n\
             if errorlevel 1 goto run\r\n\
             if \"%KIND%\"==\"fail\" (\r\n\
             >&2 echo fatal: forced failure\r\n\
             exit /b 128\r\n\
             )\r\n\
             powershell.exe -NoProfile -Command \"Start-Sleep 60 # svapna-sleeper-%~dp0\"\r\n\
             exit /b 0\r\n\
             :run\r\n\
             \"{}\" %*\r\n\
             exit /b %ERRORLEVEL%\r\n",
            s(&real_git())
        );
        write(&dir.join("git.cmd"), script);
        recorder_exe::beside(&dir.path);
        write(&dir.join("mode.txt"), mode);
        Self { dir }
    }

    fn exe(&self) -> PathBuf {
        self.dir.join("git.exe")
    }

    /// The logged calls' arguments.
    fn calls(&self) -> Vec<String> {
        let p = self.dir.join("calls.log");
        if !p.exists() {
            return Vec::new();
        }
        read_str(&p)
            .lines()
            .filter_map(|l| l.strip_prefix("ARGS "))
            .map(str::to_owned)
            .collect()
    }

    /// Asserts no process started by a hang is left.
    fn no_sleeper(&self) {
        std::thread::sleep(Duration::from_millis(500));
        let token = format!("svapna-sleeper-{}", s(&self.dir.path));
        let left = powershell_out(&format!(
            "@(Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and $_.CommandLine -like '*{}*' -and $_.CommandLine -like '*Start-Sleep*' }}).Count",
            token.replace('\'', "''")
        ));
        assert_eq!(left.trim(), "0", "the hung git call's child survived");
    }
}

/// What one pick gave: the probe's logged result and calls, git's status, and the project's roots and path.
#[derive(Debug)]
struct Probed {
    result: String,
    git_calls: u64,
    status: GitStatus,
    roots: BTreeSet<String>,
    last_known_path: String,
}

fn field<'a>(event: &'a str, name: &str) -> &'a str {
    event
        .split_whitespace()
        .find_map(|w| w.strip_prefix(name).and_then(|r| r.strip_prefix('=')))
        .unwrap_or("")
}

fn pick(home: &Home, resolver: &ProjectResolver, dir: &Path) -> Probed {
    let (res, events) = capture(|| resolver.resolve(&s(dir)).expect("resolve"));
    let line = events
        .iter()
        .find(|e| e.contains("project probe timing"))
        .expect("a probe timing line");
    let (id, status) = match res {
        Resolution::Project { project_id, git } => (project_id, git),
        Resolution::Ask { ask, .. } => panic!("unexpected ask {ask:?}"),
    };
    let project = home.store.load_project(&id).expect("project");
    Probed {
        result: field(line, "result").to_owned(),
        git_calls: field(line, "git_calls").parse().expect("git_calls"),
        status,
        roots: project.root_commits,
        last_known_path: project.last_known_path,
    }
}

/// Probes `dir` on a fresh home with git `exe`.
fn probe_with(label: &str, exe: Option<PathBuf>, timeout: Duration, dir: &Path) -> Probed {
    let home = Home::new(label);
    let r = ProjectResolver::new(Arc::clone(&home.store), exe).with_git_timeout(timeout);
    pick(&home, &r, dir)
}

fn probe(label: &str, dir: &Path) -> Probed {
    probe_with(label, Some(real_git()), Duration::from_secs(10), dir)
}

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"])
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// A commit on a new orphan branch; returns its id with the orphan branch still checked out.
fn orphan_commit(dir: &Path, branch: &str, name: &str) -> String {
    git(dir, &["checkout", "-q", "--orphan", branch]);
    git(dir, &["rm", "-rfq", "."]);
    commit(dir, name);
    head(dir)
}

/// Row a: an orphan branch merged into main; both roots.
fn two_roots(dir: &Path) -> (String, String) {
    repo(dir, &["a1"]);
    let r1 = head(dir);
    let r2 = orphan_commit(dir, "other", "b1");
    git(dir, &["checkout", "-q", "main"]);
    git(
        dir,
        &[
            "merge",
            "-q",
            "--allow-unrelated-histories",
            "-m",
            "merge",
            "other",
        ],
    );
    (r1, r2)
}

/// Row b: HEAD unborn, main still there.
fn unborn_head(dir: &Path) -> String {
    repo(dir, &["u1"]);
    let r = head(dir);
    git(dir, &["symbolic-ref", "HEAD", "refs/heads/unborn"]);
    r
}

/// Row d: HEAD detached at an orphan commit that no branch holds.
fn detached_orphan(dir: &Path, init: &[&str]) -> (String, String) {
    std::fs::create_dir_all(dir).expect("repo dir");
    git(dir, init);
    commit(dir, "d1");
    let r1 = head(dir);
    let r2 = orphan_commit(dir, "tmp", "d2");
    git(dir, &["checkout", "-q", "--detach"]);
    git(dir, &["branch", "-q", "-D", "tmp"]);
    (r1, r2)
}

/// Row 32 a: HEAD detached to an id the repo does not hold.
fn missing_head(dir: &Path) -> String {
    repo(dir, &["m1"]);
    let r = head(dir);
    write(
        &dir.join(".git").join("HEAD"),
        format!("{}\n", "1".repeat(40)),
    );
    r
}

fn reftable_supported() -> bool {
    let v = git(Path::new("."), &["--version"]);
    let mut parts = v
        .trim_start_matches("git version ")
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0));
    let (major, minor) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    (major, minor) >= (2, 45)
}

/// T-PERF-31: results and roots as named from the fixture's own commits.
#[test]
fn perf31_results_and_roots() {
    let t = TempDir::new("perf31");
    let a = t.join("a");
    let (r1, r2) = two_roots(&a);
    let p = probe("perf31a", &a);
    assert_eq!(
        (p.result.as_str(), &p.roots),
        ("repo", &set(&[&r1, &r2])),
        "a"
    );

    let b = t.join("b");
    let rb = unborn_head(&b);
    assert_eq!(probe("perf31b", &b).roots, set(&[&rb]), "b");

    let c = t.join("c");
    repo(&c, &[]);
    let p = probe("perf31c", &c);
    assert_eq!((p.result.as_str(), p.roots.len()), ("repo", 0), "c");

    let d = t.join("d");
    let (d1, d2) = detached_orphan(&d, &["init", "-q", "-b", "main"]);
    assert_eq!(probe("perf31d", &d).roots, set(&[&d1, &d2]), "d");

    let src = t.join("src");
    repo(&src, &["e1", "e2"]);
    let url = format!("file:///{}", s(&src).replace('\\', "/"));
    git(&t.path, &["clone", "-q", "--depth", "1", &url, "e"]);
    let p = probe("perf31e", &t.join("e"));
    assert_eq!((p.result.as_str(), p.roots.len()), ("repo", 0), "e");

    let f = t.join("f");
    git(&t.path, &["init", "-q", "--bare", "f"]);
    assert_eq!(probe("perf31f", &f).result, "bare", "f");
    assert_eq!(probe("perf31g", &a.join(".git")).result, "bare", "g");

    let home = Home::new("perf31h");
    let r = ProjectResolver::new(Arc::clone(&home.store), Some(real_git()));
    let main = pick(&home, &r, &a);
    git(&a, &["worktree", "add", "-q", "../wt", "-b", "wtb"]);
    git(&a, &["worktree", "add", "-q", "--detach", "../wt2"]);
    for wt in ["wt", "wt2"] {
        let p = pick(&home, &r, &t.join(wt));
        assert_eq!(p.roots, set(&[&r1, &r2]), "h {wt}");
        assert_eq!(p.last_known_path, main.last_known_path, "h {wt}");
        assert_eq!(p.last_known_path, toplevel(&a), "h {wt}");
    }

    let sub_src = t.join("subsrc");
    repo(&sub_src, &["s1"]);
    let rs = head(&sub_src);
    git(
        &a,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &s(&sub_src),
            "sub",
        ],
    );
    assert_eq!(probe("perf31i", &a.join("sub")).roots, set(&[&rs]), "i");

    let j = t.join("j");
    std::fs::create_dir_all(&j).expect("j");
    git(&j, &["init", "-q", "--object-format=sha256", "-b", "main"]);
    commit(&j, "j1");
    let rj = head(&j);
    assert_eq!(rj.len(), 64);
    assert_eq!(probe("perf31j", &j).roots, set(&[&rj]), "j");

    let k = t.join("k");
    repo(&k, &["k1"]);
    let rk = head(&k);
    write(&k.join(".git").join("HEAD"), "ref: refs/heads/main\r\n");
    let p = probe("perf31k", &k);
    assert_eq!(p.roots, set(&[&rk]), "k");
    assert_eq!(p.roots, roots(&k), "k as git reads it");
}

/// T-PERF-32: a HEAD naming a missing object gives the branches' roots; reftable; a failed `rev-list` is path-keyed.
#[test]
fn perf32_missing_head_reftable_failed_list() {
    let t = TempDir::new("perf32");
    let a = t.join("a");
    let r = missing_head(&a);
    assert_eq!(probe("perf32a", &a).roots, set(&[&r]), "a");

    if reftable_supported() {
        let b = t.join("b");
        let (b1, b2) = detached_orphan(&b, &["init", "-q", "-b", "main", "--ref-format=reftable"]);
        assert_eq!(probe("perf32b", &b).roots, set(&[&b1, &b2]), "b");
    } else {
        eprintln!("SKIPPED T-PERF-32 b: git below 2.45 has no reftable");
    }

    let c = t.join("c");
    repo(&c, &["c1"]);
    let wrap = Wrap::new("fail rev-list");
    let p = probe_with("perf32c", Some(wrap.exe()), Duration::from_secs(10), &c);
    assert_eq!((p.result.as_str(), p.status), ("repo", GitStatus::Ok), "c");
    assert!(p.roots.is_empty(), "c: {:?}", p.roots);
}

/// T-PERF-33: git spawns per probe, counted by the wrapper and by the timing line.
#[test]
fn perf33_spawns_per_probe() {
    let t = TempDir::new("perf33");
    let normal = t.join("normal");
    repo(&normal, &["n1"]);
    let empty = t.join("empty");
    repo(&empty, &[]);
    git(&normal, &["worktree", "add", "-q", "../linked", "-b", "lb"]);
    let url = format!("file:///{}", s(&normal).replace('\\', "/"));
    git(&t.path, &["clone", "-q", "--depth", "1", &url, "shallow"]);
    let plain = t.dir("plain");
    git(&t.path, &["init", "-q", "--bare", "bare"]);
    let rows: [(&str, PathBuf, &str, usize, &str); 7] = [
        ("normal", normal, "forward", 3, "repo"),
        ("empty", empty, "forward", 3, "repo"),
        ("linked", t.join("linked"), "forward", 4, "repo"),
        ("shallow", t.join("shallow"), "forward", 2, "repo"),
        ("not-a-repo", plain.clone(), "forward", 1, "notRepo"),
        ("refused", plain, "refuse", 1, "refused"),
        ("bare", t.join("bare"), "forward", 1, "bare"),
    ];
    for (name, dir, mode, want, result) in rows {
        let wrap = Wrap::new(mode);
        let p = probe_with(name, Some(wrap.exe()), Duration::from_secs(10), &dir);
        let calls = wrap.calls();
        assert_eq!(calls.len(), want, "{name}: {calls:#?}");
        assert_eq!(p.git_calls, u64::try_from(want).expect("small"), "{name}");
        assert_eq!(p.result, result, "{name}");
        assert!(
            calls
                .iter()
                .filter(|c| c.contains(" rev-list "))
                .all(|c| c.contains("--ignore-missing")),
            "{name}: {calls:#?}"
        );
    }
}

/// T-PERF-34: refusals, hangs on each call and a missing git.
#[test]
fn perf34_refusals_timeouts_missing() {
    let t = TempDir::new("perf34");
    let a = t.join("a");
    repo(&a, &["a1"]);
    git(&a, &["worktree", "add", "-q", "../linked", "-b", "lb"]);

    let wrap = Wrap::new("refuse");
    let p = probe_with("perf34r", Some(wrap.exe()), Duration::from_secs(10), &a);
    assert_eq!(p.status, GitStatus::Refused { timeout: false });
    assert_eq!(p.result, "refused");

    for (word, dir) in [
        ("rev-parse", a.clone()),
        ("rev-list", a.clone()),
        ("worktree", t.join("linked")),
    ] {
        let wrap = Wrap::new(&format!("hang {word}"));
        let start = Instant::now();
        let p = probe_with("perf34h", Some(wrap.exe()), Duration::from_secs(3), &dir);
        let took = start.elapsed();
        assert_eq!(p.status, GitStatus::Refused { timeout: true }, "{word}");
        assert!(p.roots.is_empty(), "{word}");
        if full() {
            assert!(took < Duration::from_secs(15), "{word}: took {took:?}");
        }
        wrap.no_sleeper();
    }

    let p = probe_with("perf34m", None, Duration::from_secs(10), &a);
    assert_eq!(
        (p.status, p.result.as_str()),
        (GitStatus::Missing, "missing")
    );
}

/// Every `index.lock` under `git_dir`.
fn locks(git_dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![git_dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n == "index.lock") {
                found.push(p);
            }
        }
    }
    found
}

/// Probes `dir` while polling for an `index.lock`; asserts the snapshots of `watched` are unchanged.
fn untouched(label: &str, dir: &Path, watched: &[&Path]) {
    let before: Vec<BTreeMap<String, Entry>> = watched.iter().map(|w| snapshot(w)).collect();
    let git_dirs: Vec<PathBuf> = watched.iter().map(|w| w.join(".git")).collect();
    let done = Arc::new(AtomicBool::new(false));
    let seen = {
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            while !done.load(Ordering::Relaxed) {
                for g in &git_dirs {
                    seen.extend(locks(g));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            seen
        })
    };
    let _ = probe(label, dir);
    done.store(true, Ordering::Relaxed);
    let seen = seen.join().expect("poller");
    assert!(seen.is_empty(), "{label}: index.lock appeared: {seen:?}");
    for (w, b) in watched.iter().zip(before) {
        assert!(snapshot(w) == b, "{label}: {} changed", w.display());
    }
}

/// T-PERF-35: the probe writes nothing in the repo, its `.git` or a worktree's git folder.
#[test]
fn perf35_nothing_written() {
    let t = TempDir::new("perf35");
    let a = t.join("a");
    let _ = two_roots(&a);
    untouched("perf35a", &a, &[&a]);
    let b = t.join("b");
    let _ = unborn_head(&b);
    untouched("perf35b", &b, &[&b]);
    let d = t.join("d");
    let _ = detached_orphan(&d, &["init", "-q", "-b", "main"]);
    untouched("perf35d", &d, &[&d]);
    git(&a, &["worktree", "add", "-q", "../wt", "-b", "wtb"]);
    let wt = t.join("wt");
    untouched("perf35h", &wt, &[&a, &wt]);
    let m = t.join("m");
    let _ = missing_head(&m);
    untouched("perf35-32a", &m, &[&m]);
}
