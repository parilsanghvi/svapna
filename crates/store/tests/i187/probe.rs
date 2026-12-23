//! The fixture, its guards-off control, and the store probe on every planted repo (T-I187-01 to 05, 14 to 18, 33, 34, 49, 52, 54).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use svapna_store::git::checkout_guard::{ENV, OVERRIDES};
use svapna_store::{
    GitLocatorInputs, GitStatus, ProjectId, ProjectResolver, Resolution, Store, locate_git,
};

use crate::fx::{self, Built, Fx, MISSING, Plant, slash};
use crate::recorder_exe;

fn git() -> PathBuf {
    locate_git(&GitLocatorInputs::from_system()).expect("git is required for the I187 tests")
}

fn lab(label: &str) -> Fx {
    Fx::new(crate::lab::base(), label, &git())
}

/// The probe's base before the guard, as V2 records it.
const BASE: [&str; 3] = ["--no-pager", "-c", "core.fsmonitor=false"];

/// S1 to S4, as V2 lists them.
const FORMS: [&[&str]; 4] = [
    &[
        "rev-parse",
        "--is-bare-repository",
        "--is-inside-work-tree",
        "--is-shallow-repository",
        "--path-format=absolute",
        "--git-dir",
        "--git-common-dir",
    ],
    &["rev-parse", "--show-toplevel"],
    &["worktree", "list", "--porcelain"],
    &[
        "rev-list",
        "--ignore-missing",
        "--max-parents=0",
        "HEAD",
        "--branches",
    ],
];

/// The probe's command for `form` in `dir`: base, `-C`, then (when `guard`) the guard, as H9 places it.
fn probe_cmd(fx: &Fx, dir: &Path, form: &[&str], guard: bool) -> Command {
    let mut cmd = Command::new(&fx.git);
    fx::clear_git_env(&mut cmd);
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", &fx.global)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .current_dir(&fx.base)
        .stdin(Stdio::null())
        .args(BASE)
        .arg("-C")
        .arg(dir);
    if guard {
        for (k, v) in ENV {
            cmd.env(k, v);
        }
        cmd.arg("--no-pager");
        for v in OVERRIDES {
            cmd.arg("-c").arg(v);
        }
    }
    cmd.args(form);
    cmd
}

fn run(mut cmd: Command) -> Output {
    cmd.output().expect("run git")
}

/// A resolver whose git runs a `.cmd` recorder: it logs each call's arguments and guard variables, then runs real git, after `pre` lines.
struct Recorder {
    dir: PathBuf,
}

impl Recorder {
    fn new(fx: &Fx, label: &str, pre: &str) -> Self {
        let dir = fx.base.join(format!("recorder-{label}"));
        std::fs::create_dir_all(&dir).expect("recorder");
        let script = format!(
            "@echo off\r\n\
             >>\"%~dp0calls.log\" echo ARGS %*\r\n\
             >>\"%~dp0calls.log\" echo ENV LAZY=%GIT_NO_LAZY_FETCH% REPLACE=%GIT_NO_REPLACE_OBJECTS% PROTOCOL=%GIT_ALLOW_PROTOCOL% COUNT=%GIT_CONFIG_COUNT% DIR=%GIT_DIR% TREE=%GIT_WORK_TREE%\r\n\
             {pre}\
             \"{}\" %*\r\n\
             exit /b %ERRORLEVEL%\r\n",
            fx.git.display()
        );
        std::fs::write(dir.join("git.cmd"), script).expect("recorder script");
        recorder_exe::beside(&dir);
        Self { dir }
    }

    fn exe(&self) -> PathBuf {
        self.dir.join("git.exe")
    }

    fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn store(fx: &Fx, label: &str) -> Arc<Store> {
    let home = fx.base.join(format!("home-{label}"));
    std::fs::create_dir_all(&home).expect("home");
    Arc::new(Store::open(home))
}

fn status_of(r: &Resolution) -> GitStatus {
    match r {
        Resolution::Project { git, .. } | Resolution::Ask { git, .. } => *git,
    }
}

fn project_of(r: &Resolution) -> ProjectId {
    match r {
        Resolution::Project { project_id, .. } => project_id.clone(),
        Resolution::Ask { ask, .. } => panic!("unexpected ask {ask:?}"),
    }
}

fn resolve(store: &Arc<Store>, git: PathBuf, folder: &Path) -> Resolution {
    ProjectResolver::new(Arc::clone(store), Some(git))
        .resolve(&folder.display().to_string())
        .expect("resolve")
}

fn roots(fx: &Fx, dir: &Path) -> BTreeSet<String> {
    fx.hg(dir, &["rev-list", "--max-parents=0", "HEAD"])
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Runs `git` attached to a new hidden console through PowerShell's `Start-Process`, so stdout is a terminal.
fn console(fx: &Fx, dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let list: Vec<String> = ["-C".to_owned(), dir.display().to_string()]
        .into_iter()
        .chain(args.iter().map(|a| (*a).to_owned()))
        .map(|a| format!("'{}'", a.replace('\'', "''")))
        .collect();
    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList {} -WindowStyle Hidden -Wait",
        fx.git.display(),
        list.join(",")
    );
    let mut cmd = Command::new("powershell.exe");
    fx::clear_git_env(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", &fx.global)
        .stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("powershell");
    assert!(
        out.status.success(),
        "console run: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// K2's guards-off controls on one repo: every marker any of them leaves.
fn controls(fx: &Fx, b: &Built) -> Vec<String> {
    let r = &b.path;
    fx.clear();
    let _ = run(probe_cmd(fx, r, FORMS[3], false));
    for args in [
        &["status"][..],
        &[
            "status",
            "--porcelain=v2",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--no-renames",
        ],
        &["grep", "--textconv", "-e", "alpha", "HEAD"],
        &["grep", "-e", "alpha", "HEAD"],
        &["grep", "-e", "alpha"],
        &["rev-list", "--alternate-refs", "-n", "1"],
        &["add", "--dry-run", "src/lib.rs"],
        &["fetch", "-q", "pssh"],
        &["fetch", "-q", "pext"],
        &["fetch", "-q", "pfile"],
        &["fetch", "-q", "inc"],
        &["hash-object", "--path=src/lib.rs", "src/lib.rs"],
    ] {
        let _ = fx.out(r, args);
    }
    for f in ["README.md", "notes.txt", "x.mc", "x.ab", "x.eq"] {
        let _ = fx.out(r, &["hash-object", &format!("--path={f}"), f]);
    }
    console(fx, r, &["log", "-1"], &[]);
    let hits = fx.hits();
    fx.clear();
    hits
}

fn fired(hits: &[String], plant: Plant) -> bool {
    let want = plant.markers();
    if plant == Plant::OddNames {
        want.iter().all(|m| hits.iter().any(|h| h == m))
    } else {
        want.iter().any(|m| hits.iter().any(|h| h.starts_with(m)))
    }
}

/// T-I187-01: the lab is in cargo's target (or `%TEMP%` inside a git tree) and the git version is recorded and new enough (A11).
#[test]
fn t01_lab_and_git_version() {
    let fx = lab("t01");
    assert!(
        fx.base.starts_with(crate::lab::base()),
        "{}",
        fx.base.display()
    );
    let v = fx.hg(&fx.base, &["--version"]);
    println!("I187 git version: {v}");
    let rest = v.strip_prefix("git version ").expect("version text");
    let nums: Vec<u32> = rest
        .split(['.', ' '])
        .take(3)
        .map(|p| p.parse().expect("number"))
        .collect();
    assert!(
        (nums[0], nums[1], nums[2]) >= (2, 45, 2),
        "git {v} is older than 2.45.2"
    );
    std::fs::write(&fx.hits, "probe\n").expect("marker");
    assert_eq!(fx.hits(), vec!["probe".to_owned()]);
}

/// T-I187-02: the builder makes A1's repos with every plant in place.
#[test]
fn t02_fixture_holds_every_plant() {
    let fx = lab("t02");
    let mut plants = fx::ALL.to_vec();
    plants.extend(fx::MORE);
    let all = fx.build("allx", &plants);
    let list = fx.hg(&all.path, &["config", "--list", "--local"]);
    for key in [
        "core.sshcommand",
        "remote.pext.url=ext::",
        "remote.pfile.uploadpack",
        "submodule.recurse=true",
        "diff.hostile.textconv",
        "core.pager",
        "pager.grep",
        "core.fsmonitor",
        "core.alternaterefscommand",
        "filter.hostile.clean",
        "filter.proc.process",
        "filter.req.required=true",
        "filter.MixedCase.clean",
        "filter.a.b.clean",
        "filter.a=b.clean",
        "filter.sm.smudge",
        "gpg.program",
        "diff.hostile.command",
        "diff.external",
        "uploadpack.packobjectshook",
        "core.hookspath",
        "diff.submodule=diff",
        "status.submodulesummary=true",
    ] {
        assert!(list.contains(key), "{key} missing from:\n{list}");
    }
    let promisors = list
        .lines()
        .filter(|l| l.ends_with(".promisor=true"))
        .count();
    assert_eq!(promisors, 3, "three promisor remotes");
    for ghost in ["ghost-pssh", "ghost-pext", "ghost-pfile"] {
        assert!(
            all.path.join(".git/refs/heads").join(ghost).is_file(),
            "{ghost}"
        );
    }
    let mut lazy = fx.cmd(&all.path, &["cat-file", "-e", MISSING]);
    lazy.env("GIT_NO_LAZY_FETCH", "1");
    assert!(
        !run(lazy).status.success(),
        "the missing object reads as missing"
    );
    assert!(all.path.join(".git/objects/info/alternates").is_file());
    assert_eq!(
        fx.driver_names(&all.path),
        ["hostile", "proc", "req", "MixedCase", "a.b", "a=b", "sm"]
            .map(str::to_owned)
            .to_vec()
    );
    let status = fx.hg(
        &all.path,
        &["-c", "core.fsmonitor=false", "status", "--porcelain"],
    );
    for f in [
        "src/lib.rs",
        "README.md",
        "notes.txt",
        "x.mc",
        "x.ab",
        "x.eq",
        "x.sm",
    ] {
        assert!(status.contains(f), "{f} is modified: {status}");
    }
    assert!(all.side.is_some());
    let inc = fx.build("include", &[Plant::Include]);
    let list = fx.hg(&inc.path, &["config", "--list", "--local"]);
    assert!(list.contains("include.path="));
    assert!(
        !list.contains("core.sshcommand") && !list.contains("core.fsmonitor"),
        "{list}"
    );
    fx.assert_none("building the fixture leaves the log empty");
}

/// T-I187-03: with the guard off, every program plant's marker appears in at least one form (A2); a plant that never fires means the fixture is broken.
#[test]
fn t03_guard_off_every_plant_fires() {
    let fx = lab("t03");
    let mut broken = Vec::new();
    for (i, plant) in fx::ALL.iter().chain([&Plant::Include]).enumerate() {
        if !plant.is_program() {
            continue;
        }
        let b = fx.build(&format!("one{i}"), &[*plant]);
        let hits = controls(&fx, &b);
        println!("T-I187-03 {plant:?}: {hits:?}");
        if !fired(&hits, *plant) {
            broken.push(format!("{plant:?} {hits:?}"));
        }
    }
    assert!(
        broken.is_empty(),
        "fixture broken, these plants never fired: {broken:?}"
    );
}

/// T-I187-04: an object held only in an alternate reads as present with and without the guard; the empty alternate-refs value runs nothing (G).
#[test]
fn t04_alternates_still_read() {
    let fx = lab("t04");
    let b = fx.build("alt", &[Plant::AltOnly, Plant::AltRefs]);
    let blob = b.alt_blob.clone().expect("blob");
    assert!(
        run(probe_cmd(&fx, &b.path, &["cat-file", "-e", &blob], false))
            .status
            .success()
    );
    assert!(
        run(probe_cmd(&fx, &b.path, &["cat-file", "-e", &blob], true))
            .status
            .success()
    );
    let out = run(probe_cmd(
        &fx,
        &b.path,
        &["rev-list", "--alternate-refs", "-n", "1"],
        true,
    ));
    println!(
        "T-I187-04 rev-list --alternate-refs under the guard exits {:?}",
        out.status.code()
    );
    fx.assert_none("the alternate-refs control under the guard");
}

/// T-I187-05: the plants added from the test questions fire with the guard off (A1, A2).
#[test]
fn t05_guard_off_question_plants_fire() {
    let fx = lab("t05");
    let mut plants = fx::MORE.to_vec();
    plants.push(Plant::Textconv);
    let b = fx.build("more", &plants);
    let r = &b.path;
    let check = |what: &str, args: &[&str], want: &str| {
        fx.clear();
        let _ = fx.out(r, args);
        let hits = fx.hits();
        assert!(hits.iter().any(|h| h.starts_with(want)), "{what}: {hits:?}");
    };
    std::fs::remove_file(r.join("x.sm")).expect("remove");
    check("smudge", &["checkout-index", "-f", "--", "x.sm"], "smudge");
    check(
        "signature",
        &["log", "--show-signature", "-1", "side-sig"],
        "gpg",
    );
    check("external diff", &["diff", "--", "src/lib.rs"], "extdiff");
    check(
        "hooks",
        &["update-ref", "refs/heads/t", "HEAD"],
        "hook-reference-transaction",
    );
    let scratch = fx.base.join("fetcher");
    std::fs::create_dir_all(&scratch).expect("fetcher");
    fx.hg(&scratch, &["init", "-q"]);
    fx.clear();
    let _ = fx.out(&scratch, &["fetch", "-q", &slash(r), "main"]);
    let own_config = fx.hits();
    let hook = fx.base.join("packhook");
    fx::write(
        &hook,
        &format!("{}exit 1\n", fx.hook("packobjects-cmdline")),
    );
    let upload = format!(
        "git -c uploadpack.packObjectsHook={} upload-pack",
        slash(&hook)
    );
    let fresh = fx.base.join("fetcher2");
    std::fs::create_dir_all(&fresh).expect("fetcher");
    fx.hg(&fresh, &["init", "-q"]);
    let _ = fx.out(
        &fresh,
        &[
            "fetch",
            "-q",
            &format!("--upload-pack={upload}"),
            &slash(r),
            "main",
        ],
    );
    let hits = fx.hits();
    assert!(
        hits.iter().any(|h| h == "packobjects-cmdline"),
        "the hook program runs from protected config: {hits:?}"
    );
    assert!(
        !own_config.iter().any(|h| h == "packobjects"),
        "git ignores the repo's own pack-objects hook: {own_config:?}"
    );
    fx.clear();
    let _ = fx.out(r, &["log", "-p", "-1", "side"]);
    let e6 = fx.hits();
    if e6.iter().any(|h| h == "sub-extdiff") {
        println!("T-I187-05 E6 control fires");
    } else {
        println!(
            "T-I187-05 E6 dropped: the submodule diff control leaves no marker on this git ({e6:?})"
        );
    }
    fx.clear();
    let _ = fx.out(r, &["status"]);
    println!("T-I187-05 E7 control (long status): {:?}", fx.hits());
    fx.clear();
}

/// T-I187-14: the probe's forms carry the checkout guard set on every fixture; with today's base flags alone S4 starts a transport (regression for S4).
#[test]
fn t14_probe_reads_carry_the_checkout_guard() {
    let fx = lab("t14");
    let mut plants = fx::ALL.to_vec();
    plants.extend(fx::MORE);
    let mut repos = vec![
        fx.build("all", &fx::ALL),
        fx.build("allx", &plants),
        fx.build("include", &[Plant::Include]),
    ];
    for (i, p) in [Plant::Ssh, Plant::Ext, Plant::File].iter().enumerate() {
        repos.push(fx.build(&format!("t{i}"), &[*p]));
    }
    let st = store(&fx, "t14");
    for b in &repos {
        for form in FORMS {
            let out = run(probe_cmd(&fx, &b.path, form, true));
            assert!(out.status.code().is_some(), "{form:?} ended");
            fx.assert_none(&format!("{form:?} on {}", b.path.display()));
        }
        let rec = Recorder::new(
            &fx,
            &format!(
                "t14-{}",
                b.path.file_name().unwrap_or_default().to_string_lossy()
            ),
            "",
        );
        let r = resolve(&st, rec.exe(), &b.path);
        assert_ne!(status_of(&r), GitStatus::Refused { timeout: true });
        assert!(!rec.lines().is_empty(), "the probe ran git");
        fx.assert_none(&format!("resolve on {}", b.path.display()));
    }
    for (b, want) in repos[3..].iter().zip(["c-ssh", "c-ext", "c-uploadpack"]) {
        let _ = run(probe_cmd(&fx, &b.path, FORMS[3], false));
        let hits = fx.hits();
        assert!(
            hits.iter().any(|h| h == want),
            "today's S4 starts {want}: {hits:?}"
        );
        fx.clear();
    }
}

/// T-I187-15: resolve on every fixture leaves no marker and returns a result; the result on `all` is pinned (A3).
#[test]
fn t15_resolve_every_fixture() {
    let fx = lab("t15");
    let st = store(&fx, "t15");
    let all = fx.build("all", &fx::ALL);
    let r = resolve(&st, fx.git.clone(), &all.path);
    fx.assert_none("resolve on all");
    let project = st.load_project(&project_of(&r)).expect("project");
    println!(
        "T-I187-15 all: git {:?}, roots {:?}",
        status_of(&r),
        project.root_commits
    );
    assert_eq!(status_of(&r), GitStatus::Ok, "pinned: git answers");
    assert_eq!(
        project.root_commits,
        roots(&fx, &all.path),
        "pinned: the roots of the reachable branches, the missing tips skipped"
    );
    for (i, p) in fx::ALL.iter().chain([&Plant::Include]).enumerate() {
        let b = fx.build(&format!("one{i}"), &[*p]);
        let r = resolve(&st, fx.git.clone(), &b.path);
        assert_ne!(status_of(&r), GitStatus::Refused { timeout: true }, "{p:?}");
        fx.assert_none(&format!("resolve on {p:?}"));
    }
}

/// T-I187-16: the probe's calls carry the guard after `-C <folder>`, discovery by `-C` only, the guard variables and no blanks (H9, H4).
#[test]
fn t16_probe_arguments_and_environment() {
    let fx = lab("t16");
    let st = store(&fx, "t16");
    let b = fx.clean("clean");
    let rec = Recorder::new(&fx, "t16", "");
    let _ = resolve(&st, rec.exe(), &b.path);
    let lines = rec.lines();
    let calls: Vec<&String> = lines.iter().filter(|l| l.starts_with("ARGS ")).collect();
    let envs: Vec<&String> = lines.iter().filter(|l| l.starts_with("ENV ")).collect();
    assert_ne!(calls.len(), 0);
    let folder = b.path.display().to_string();
    let mut prefix = format!("ARGS --no-pager -c core.fsmonitor=false -C {folder} --no-pager");
    for v in OVERRIDES {
        prefix.push_str(" -c ");
        prefix.push_str(v);
    }
    for c in &calls {
        let c = c.replace('"', "");
        assert!(c.starts_with(&prefix), "{c}\nwant prefix {prefix}");
        assert!(!c.contains("--git-dir="), "{c}");
    }
    for e in &envs {
        assert!(
            e.contains("LAZY=1 REPLACE=1 PROTOCOL=none COUNT= DIR= TREE="),
            "{e}"
        );
    }
}

/// T-I187-17: a transport plant that would hang can't hold the probe: nothing starts, so nothing times out.
#[test]
fn t17_a_hanging_transport_cannot_hold_the_probe() {
    let fx = lab("t17");
    let st = store(&fx, "t17");
    let b = fx.clean("hang");
    let hang = format!("echo hang >> '{}'; sleep 3600", slash(&fx.hits));
    for (k, v) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "pssh"),
        ("remote.pssh.url", "ssh://example.invalid/r.git"),
        ("remote.pssh.promisor", "true"),
        ("core.sshCommand", hang.as_str()),
    ] {
        fx.hg(&b.path, &["config", k, v]);
    }
    fx::write(
        &b.path.join(".git/refs/heads/ghost"),
        &format!("{MISSING}\n"),
    );
    let r = resolve(&st, fx.git.clone(), &b.path);
    assert_ne!(status_of(&r), GitStatus::Refused { timeout: true });
    fx.assert_none("the hanging plant");
}

/// T-I187-18: a real partial clone keeps its roots, and a missing commit is never fetched (R3, H13).
#[test]
fn t18_partial_clones_keep_roots_and_never_fetch() {
    let fx = lab("t18");
    let st = store(&fx, "t18");
    let up = fx.upstream();
    let partial = fx.base.join("partial");
    fx.hg(
        &fx.base,
        &[
            "clone",
            "-q",
            "--filter=blob:none",
            &format!("file:///{}", slash(&up)),
            &slash(&partial),
        ],
    );
    let want = roots(&fx, &partial);
    let r = resolve(&st, fx.git.clone(), &partial);
    let project = st.load_project(&project_of(&r)).expect("project");
    assert_eq!(project.root_commits, want);
    let url = format!(
        "ext::{} -c echo% partial-fetch% >>% {}",
        slash(&sh(&fx)).replace(' ', "% "),
        slash(&fx.hits)
    );
    fx.hg(&partial, &["config", "remote.origin.url", &url]);
    fx.hg(&partial, &["config", "protocol.ext.allow", "always"]);
    fx::write(
        &partial.join(".git/refs/heads/ghost"),
        &format!("{MISSING}\n"),
    );
    let r = resolve(&st, fx.git.clone(), &partial);
    assert_ne!(status_of(&r), GitStatus::Refused { timeout: true });
    fx.assert_none("resolve on the partial clone");
    let _ = fx.out(&partial, &["cat-file", "-e", MISSING]);
    assert!(
        fx.hits().iter().any(|h| h == "partial-fetch"),
        "the control fetches"
    );
}

fn sh(fx: &Fx) -> PathBuf {
    fx.git
        .ancestors()
        .map(|a| a.join("usr").join("bin").join("sh.exe"))
        .find(|p| p.is_file())
        .expect("sh.exe")
}

/// A named layer set: its environment and its overrides.
type Variant<'a> = (&'a str, Vec<(&'a str, &'a str)>, Vec<&'a str>);

fn variant(fx: &Fx, dir: &Path, form: &[&str], env: &[(&str, &str)], overrides: &[&str]) -> Output {
    let mut cmd = probe_cmd(fx, dir, &[], false);
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.arg("--no-pager");
    for v in overrides {
        cmd.arg("-c").arg(v);
    }
    cmd.args(form);
    run(cmd)
}

/// T-I187-33: each transport layer holds alone: no lazy fetch, `GIT_ALLOW_PROTOCOL=none`, and the per-scheme lines (A6, H12).
#[test]
fn t33_each_transport_layer_holds_alone() {
    let fx = lab("t33");
    let mut repos = vec![fx.build("all", &fx::ALL)];
    for (i, p) in [Plant::Ssh, Plant::Ext, Plant::File].iter().enumerate() {
        repos.push(fx.build(&format!("t{i}"), &[*p]));
    }
    let protocol = |v: &&str| v.starts_with("protocol.");
    let scheme = |v: &&str| v.starts_with("protocol.") && *v != "protocol.allow=never";
    let other: Vec<&str> = OVERRIDES.iter().copied().filter(|v| !protocol(v)).collect();
    let no_scheme: Vec<&str> = OVERRIDES.iter().copied().filter(|v| !scheme(v)).collect();
    let only_protocol: Vec<&str> = OVERRIDES.iter().copied().filter(protocol).collect();
    let env_without = |name: &str| -> Vec<(&str, &str)> {
        ENV.iter().copied().filter(|(k, _)| *k != name).collect()
    };
    let variants: Vec<Variant> = vec![
        (
            "a: no GIT_NO_LAZY_FETCH",
            env_without("GIT_NO_LAZY_FETCH"),
            OVERRIDES.to_vec(),
        ),
        (
            "b: no GIT_ALLOW_PROTOCOL, no per-scheme lines",
            env_without("GIT_ALLOW_PROTOCOL"),
            {
                let mut o = other.clone();
                o.push("protocol.allow=never");
                o
            },
        ),
        ("c: no per-scheme lines", ENV.to_vec(), no_scheme.clone()),
        (
            "d: only GIT_ALLOW_PROTOCOL=none",
            vec![("GIT_ALLOW_PROTOCOL", "none")],
            other.clone(),
        ),
        ("e: only the protocol lines", vec![], {
            let mut o = other.clone();
            o.extend(only_protocol.iter().copied());
            o
        }),
    ];
    for (name, env, overrides) in &variants {
        for b in &repos {
            for form in [FORMS[3], &["cat-file", "-e", MISSING][..]] {
                let _ = variant(&fx, &b.path, form, env, overrides);
                let hits = fx.hits();
                fx.clear();
                if name.starts_with('d') {
                    assert!(
                        hits.is_empty(),
                        "GIT_ALLOW_PROTOCOL=none does not hold alone: H12's unnamed-scheme claim, back to the Fable reviewer ({hits:?})"
                    );
                }
                assert!(hits.is_empty(), "variant {name}, {form:?}: {hits:?}");
            }
        }
    }
}

/// T-I187-34: the layers test something: with none, each transport plant fires; with only `protocol.allow=never`, the repo's own scheme allow still wins (K2.7).
#[test]
fn t34_layers_control() {
    let fx = lab("t34");
    for (i, (p, want)) in [
        (Plant::Ssh, "c-ssh"),
        (Plant::Ext, "c-ext"),
        (Plant::File, "c-uploadpack"),
    ]
    .iter()
    .enumerate()
    {
        let b = fx.build(&format!("t{i}"), &[*p]);
        let _ = variant(&fx, &b.path, &["cat-file", "-e", MISSING], &[], &[]);
        assert!(
            fx.hits().iter().any(|h| h == want),
            "{want}: {:?}",
            fx.hits()
        );
        fx.clear();
        if *p == Plant::Ext {
            let _ = variant(
                &fx,
                &b.path,
                &["cat-file", "-e", MISSING],
                &[],
                &["protocol.allow=never"],
            );
            assert!(
                fx.hits().iter().any(|h| h == want),
                "the repo's scheme allow wins: {:?}",
                fx.hits()
            );
            fx.clear();
        }
    }
}

/// T-I187-49: ownership decisions stay git's and the user's `safe.directory` (H4, S28).
#[test]
fn t49_ownership_stays_with_git_and_the_user() {
    let fx = lab("t49");
    let st = store(&fx, "t49");
    let b = fx.clean("foreign");
    let mut plain = fx.cmd(&b.path, &["rev-parse", "--git-dir"]);
    plain.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    if run(plain).status.success() {
        eprintln!("SKIPPED T-I187-49: this git ignores GIT_TEST_ASSUME_DIFFERENT_OWNER");
        return;
    }
    let foreign = Recorder::new(
        &fx,
        "foreign",
        "set GIT_TEST_ASSUME_DIFFERENT_OWNER=1\r\nset GIT_CONFIG_NOSYSTEM=1\r\n",
    );
    let global = fx.base.join("safe.gitconfig");
    std::fs::write(&global, "[safe]\n\tdirectory = *\n").expect("safe config");
    let safe = Recorder::new(
        &fx,
        "safe",
        &format!(
            "set GIT_TEST_ASSUME_DIFFERENT_OWNER=1\r\nset GIT_CONFIG_NOSYSTEM=1\r\nset GIT_CONFIG_GLOBAL={}\r\n",
            global.display()
        ),
    );
    let r = resolve(&st, foreign.exe(), &b.path);
    assert_eq!(
        status_of(&r),
        GitStatus::Refused { timeout: false },
        "gitRefused"
    );
    let st2 = store(&fx, "t49b");
    let r = resolve(&st2, safe.exe(), &b.path);
    assert_eq!(
        status_of(&r),
        GitStatus::Ok,
        "trusted through safe.directory"
    );
    let project = st2.load_project(&project_of(&r)).expect("project");
    assert_eq!(project.root_commits, roots(&fx, &b.path));
}

/// T-I187-52: with replace refs, the probe reads the true roots; sharing no id with the stored ones, the folder gets S25's one-time ask, and choosing the same project keeps its id and stores the union (A8, R2).
#[test]
fn t52_replace_refs_ask_once_then_keep_the_project() {
    let fx = lab("t52");
    let st = store(&fx, "t52");
    let b = fx.clean("replace");
    let (root, head) = replace_head(&fx, &b.path);
    let today = Recorder::new(&fx, "today", "set GIT_NO_REPLACE_OBJECTS=\r\n");
    let first = resolve(&st, today.exe(), &b.path);
    let id = project_of(&first);
    let before = st.load_project(&id).expect("project").root_commits;
    assert_eq!(
        before,
        BTreeSet::from([head.clone()]),
        "today's probe sees the replaced history"
    );
    let resolver = ProjectResolver::new(Arc::clone(&st), Some(fx.git.clone()));
    let folder = b.path.display().to_string();
    let second = resolver.resolve(&folder).expect("resolve");
    let Resolution::Ask { ask, git } = second else {
        panic!(
            "the true roots share no id with the stored ones, so the folder is asked: {second:?}"
        );
    };
    assert_eq!(git, GitStatus::Ok);
    let candidates: Vec<&ProjectId> = ask.candidates.iter().map(|c| &c.project_id).collect();
    assert_eq!(
        candidates,
        vec![&id],
        "the one candidate is the project at that path"
    );
    assert_eq!(
        st.load_project(&id).expect("project").root_commits,
        before,
        "nothing is stored before the answer"
    );
    let chosen = resolver.answer(&ask.ask_id, id.as_str()).expect("answer");
    assert_eq!(chosen, id, "same project");
    let after = st.load_project(&id).expect("project").root_commits;
    assert_eq!(after, BTreeSet::from([head, root]), "roots unioned");
    let third = resolver.resolve(&folder).expect("resolve");
    assert_eq!(
        project_of(&third),
        id,
        "asked once: the next resolve reuses the project"
    );
}

/// Replaces HEAD with a parentless commit of its tree, so the replaced history's root is HEAD and shares no id with the true root.
fn replace_head(fx: &Fx, dir: &Path) -> (String, String) {
    let root = fx.hg(dir, &["rev-list", "--max-parents=0", "HEAD"]);
    let head = fx.hg(dir, &["rev-parse", "HEAD"]);
    let tree = fx.hg(dir, &["rev-parse", "HEAD^{tree}"]);
    let other = fx.hg(dir, &["commit-tree", &tree, "-m", "replacement"]);
    fx.hg(dir, &["replace", &head, &other]);
    assert_ne!(root, head);
    (root, head)
}

/// T-I187-54: on a clean repo every probe form is byte-identical to today's; with replace refs only S4 differs (H13).
#[test]
fn t54_probe_output_unchanged_on_a_clean_repo() {
    let fx = lab("t54");
    let b = fx.clean("clean");
    for form in FORMS {
        let today = run(probe_cmd(&fx, &b.path, form, false));
        let now = run(probe_cmd(&fx, &b.path, form, true));
        assert_eq!(today.status.code(), now.status.code(), "{form:?}");
        assert_eq!(today.stdout, now.stdout, "{form:?}");
        assert_eq!(today.stderr, now.stderr, "{form:?}");
    }
    let _ = replace_head(&fx, &b.path);
    for (i, form) in FORMS.iter().enumerate() {
        let today = run(probe_cmd(&fx, &b.path, form, false));
        let now = run(probe_cmd(&fx, &b.path, form, true));
        if i == 3 {
            assert_ne!(today.stdout, now.stdout, "S4 follows the true root");
        } else {
            assert_eq!(today.stdout, now.stdout, "{form:?}");
        }
    }
}
