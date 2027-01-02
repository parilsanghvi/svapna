//! Z7.5 and Z7.6: the git behind the launcher and its environment (T-PERF-124 to 130).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_agent::shell::ShellLocatorInputs;
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Unbrought, WorkspaceEnv};
use svapna_protocol::{ReadOnlyReason, WorkspaceState};
use svapna_store::{ChatId, ProjectResolver, Store, WorkspaceRecord};

use super::super::h::{self, Lab, TASK};
use super::super::{Scrub, checkout, commit_shape, finish, outcome_value};
use super::{
    FILES, INNER, Layout, Z, args, child, commit_all, done, forward, give, init_in, is_version,
    job, names, one_version, out, own_folders, owner_switch_ignored, plain, real_inner, report,
};

const TASK2: &str = "0193a1b2-0000-7000-8000-00000000bbbb";

const GOOD: &str = "git version 2.46.0.windows.1";
const OLD: &str = "git version 2.44.0.windows.1";

/// A plain folder and a layout with a git in each folder of `inner`; every copy answers with a usable version.
fn plain_folder(inner: &[&str]) -> Z {
    let z = Z::with("124", "", inner);
    z.lab.put("a.txt", "one\n");
    z.git.set(&json!({ "version": GOOD }));
    z
}

/// Prepares on the plain folder with `git` located, and says which git logged the calls.
fn logged_by(z: &Z, git: PathBuf, want: &str, row: &str) {
    let env = z.lab.env_with_git(Some(git));
    let chat = z.lab.chat();
    let rec = done(workspace::prepare(
        &env,
        &z.lab.store,
        &chat,
        &z.lab.repo,
        0,
        &svapna_agent::CancelToken::new(),
        &mut |_| {},
    ));
    assert_eq!(rec.reason, Some(ReadOnlyReason::NotGit), "{row}: {rec:?}");
    let calls = z.git.calls();
    one_version(&calls, row);
    assert!(calls.len() > 1, "{row}: {calls:#?}");
    assert_eq!(names(&calls), BTreeSet::from([want]), "{row}: {calls:#?}");
}

/// T-PERF-124 a to h: which git a layout gives.
#[test]
fn z7_new_124_which_git() {
    let both = plain_folder(&["ucrt64", "mingw64"]);
    logged_by(&both, both.git.exe(), "ucrt64", "a both");
    let z = plain_folder(&["ucrt64"]);
    logged_by(&z, z.git.exe(), "ucrt64", "b ucrt64 only");
    let z = plain_folder(&["mingw64"]);
    logged_by(&z, z.git.exe(), "mingw64", "c mingw64 only");
    let z = plain_folder(&[]);
    logged_by(&z, z.git.exe(), "cmd", "d neither");
    let z = plain_folder(&["mingw64"]);
    std::fs::create_dir_all(z.git.folder("ucrt64")).expect("an empty folder");
    logged_by(&z, z.git.exe(), "mingw64", "e no program in ucrt64");
    let z = plain_folder(&["mingw64"]);
    std::fs::create_dir_all(z.git.exe_in("ucrt64")).expect("a folder named git.exe");
    logged_by(&z, z.git.exe(), "mingw64", "f git.exe is a folder");
    for name in ["bin", "other"] {
        let z = plain_folder(&["mingw64"]);
        z.git.install(name);
        z.git.set(&json!({ "version": GOOD }));
        logged_by(&z, z.git.exe_in(name), name, "g not in cmd");
    }
    let z = plain_folder(&["ucrt64", "mingw64"]);
    let upper = z.git.root.join("CMD").join("GIT.EXE");
    logged_by(&z, upper, "ucrt64", "h upper case");
}

/// T-PERF-124 i: every workspace operation uses the inner git; the project probe and shell detection keep the located one.
#[test]
fn z7_new_124_every_operation() {
    let z = Z::new("124i");
    plain(&z.lab);
    z.git.set(&json!({ "whole_env": true }));
    let env = z.env();
    let store = &z.lab.store;
    let inner_only = |what: &str| {
        let calls = z.git.calls();
        assert_eq!(names(&calls), BTreeSet::from([INNER]), "{what}: {calls:#?}");
        z.git.clear();
    };
    workspace::clone_check(&env, &z.lab.repo).expect("the folder can be copied");
    inner_only("clone_check");
    let (chat, rec, clone) = z.ready();
    inner_only("prepare");
    let start = rec.baseline_commit.as_deref();
    h::put(&clone, "a.txt", "agent\n");
    let taken = workspace::take_tree(&env, store, &chat, start, None).expect("take tree");
    assert_eq!(taken.changes.len(), 1);
    inner_only("take_tree");
    let made = workspace::commit_task(&env, store, &chat, start, TASK, "x", None).expect("commit");
    inner_only("commit_task");
    let commit = made.commit.as_deref();
    let ends = (start, commit.expect("a commit"));
    let diff = workspace::review_diff(&env, store, &chat, ends, "a.txt", false, true, &|_| None);
    assert!(diff.expect("a diff").is_some());
    inner_only("review_diff");
    h::put(&clone, "a.txt", "to drop\n");
    workspace::discard_task(&env, store, &chat, commit, None).expect("discard");
    inner_only("discard_task");
    finish(&z.lab, &chat, start, commit, made.patch_id.as_deref());
    let brought = workspace::bring_back(&env, store, &chat, BringTrigger::Closed(TASK));
    let went = matches!(brought, Ok(BringOutcome::Brought { .. }));
    assert!(went, "{brought:?}");
    inner_only("bring_back");
    let kept = workspace::check_unbrought(&env, store, &chat);
    assert!(!matches!(kept, Unbrought::Unknown(_)), "{kept:?}");
    inner_only("check_unbrought");
    let fresh = z.lab.base().join("fresh");
    std::fs::create_dir_all(&fresh).expect("fresh folder");
    workspace::init_repo(&env, &fresh).expect("init");
    assert!(fresh.join(".git").join("HEAD").is_file());
    inner_only("init_repo");

    let located_only = |what: &str| {
        let calls = z.git.calls();
        assert_eq!(names(&calls), BTreeSet::from(["cmd"]), "{what}: {calls:#?}");
        for call in &calls {
            as_inherited(call, what);
        }
        z.git.clear();
    };
    let home = z.lab.base().join("probe");
    std::fs::create_dir_all(&home).expect("probe home");
    let resolver = ProjectResolver::new(Arc::new(Store::open(&home)), Some(z.git.exe()));
    resolver
        .resolve(&z.lab.repo.display().to_string())
        .expect("resolve");
    located_only("the project probe");
    let inputs = ShellLocatorInputs::detect(None, None, || Some(z.git.exe()));
    assert!(inputs.git_exec_path.is_some());
    located_only("shell detection");
}

/// `MSYSTEM` and `PATH` are those of this process.
fn as_inherited(call: &Value, what: &str) {
    let own = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    assert_eq!(call["msystem"], json!(own("MSYSTEM")), "{what}: {call}");
    assert_eq!(call["path"], json!(own("PATH")), "{what}: {call}");
}

/// T-PERF-125: the version read and judged is that of the git in use, with no way back to the launcher.
#[test]
fn z7_new_125_version_in_use() {
    let prepared = |z: &Z| z.prepare(&z.lab.chat(), &z.lab.repo);
    let calls_of = |z: &Z, row: &str| {
        let calls = z.git.calls();
        assert!(!names(&calls).contains("cmd"), "{row}: {calls:#?}");
        calls.len()
    };

    let z = plain_folder(&[INNER]);
    z.git.set_on(INNER, &json!({ "version": OLD }));
    let rec = prepared(&z);
    assert_eq!(rec.reason, Some(ReadOnlyReason::GitTooOld), "a: {rec:?}");
    let said = rec.git_version.unwrap_or_default();
    assert!(said.contains("2.44.0"), "a: {said}");
    assert_eq!(calls_of(&z, "a"), 1);

    let z = plain_folder(&[INNER]);
    z.git.set_on("cmd", &json!({ "version": OLD }));
    let rec = prepared(&z);
    assert_eq!(rec.reason, Some(ReadOnlyReason::NotGit), "b: {rec:?}");
    let said = rec.git_version.unwrap_or_default();
    assert!(said.contains("2.46.0"), "b: {said}");
    assert!(calls_of(&z, "b") > 1);

    let unusable = |rec: &WorkspaceRecord, row: &str| {
        let known = matches!(
            rec.reason,
            Some(ReadOnlyReason::GitMissing | ReadOnlyReason::GitTooOld)
        );
        assert!(known, "{row}: {rec:?}");
    };
    for version in ["<fail>", "banana"] {
        let z = plain_folder(&[INNER]);
        z.git.set_on(INNER, &json!({ "version": version }));
        unusable(&prepared(&z), version);
        assert_eq!(calls_of(&z, version), 1);
    }
    let z = plain_folder(&[INNER]);
    std::fs::write(z.git.exe_in(INNER), "").expect("an empty program");
    unusable(&prepared(&z), "d");
    assert_eq!(calls_of(&z, "d"), 0);

    let z = Z::new("125e");
    plain(&z.lab);
    let (chat, rec, clone) = z.ready();
    let start = rec.baseline_commit.as_deref();
    let (env, store) = (z.env(), &z.lab.store);
    h::put(&clone, "a.txt", "agent\n");
    let made = workspace::commit_task(&env, store, &chat, start, TASK, "x", None).expect("commit");
    let commit = made.commit.as_deref();
    finish(&z.lab, &chat, start, commit, made.patch_id.as_deref());
    h::put(&clone, "a.txt", "more\n");
    z.git.set_on(INNER, &json!({ "version": OLD }));
    let refused = |ok: bool, op: &str| {
        assert!(!ok, "{op} went on with an old git");
        assert_eq!(calls_of(&z, op), 1, "{op}");
        assert_eq!(z.lab.record(&chat).state, WorkspaceState::Ready, "{op}");
        z.git.clear();
    };
    z.git.clear();
    let r = workspace::commit_task(&env, store, &chat, commit, TASK2, "y", None);
    refused(r.is_ok(), "commit_task");
    let r = workspace::discard_task(&env, store, &chat, commit, None);
    refused(r.is_ok(), "discard_task");
    let r = workspace::bring_back(&env, store, &chat, BringTrigger::Click);
    refused(r.is_ok(), "bring_back");
}

/// Every call of the step was by `name`, with that git's environment, the version first.
fn step_by(z: &Z, name: &str, what: &str) {
    let calls = z.git.calls();
    one_version(&calls, what);
    assert_eq!(names(&calls), BTreeSet::from([name]), "{what}: {calls:#?}");
    for call in &calls {
        if name == "cmd" {
            as_inherited(call, what);
        } else {
            assert_eq!(call["msystem"], name.to_uppercase(), "{what}: {call}");
        }
    }
    z.git.clear();
}

/// The steps of T-PERF-126, with Git upgraded between and during them or with one git throughout; what they gave.
fn upgrade_steps(upgrade: bool) -> Value {
    let z = Z::new(if upgrade { "126u" } else { "126" });
    plain(&z.lab);
    z.git.configure("ucrt64");
    z.git.set(&json!({ "whole_env": true }));
    let copy_in = json!([{ "copy": [z.git.exe_in(INNER), z.git.exe_in("ucrt64")] }]);
    let (env, store) = (z.env(), &z.lab.store);
    let check = |name: &str, what: &str| step_by(&z, if upgrade { name } else { INNER }, what);

    if upgrade {
        z.git.hooks(&json!([{ "sub": "init", "after": copy_in }]));
    }
    let (chat, rec, clone) = z.ready();
    assert_eq!(z.git.exe_in("ucrt64").is_file(), upgrade);
    z.git.hooks(&json!([]));
    check(INNER, "1 prepare");
    let start = rec.baseline_commit.as_deref();
    let prepared = z.out(&chat, &rec);

    h::put(&clone, "a.txt", "agent\n");
    let one = workspace::commit_task(&env, store, &chat, start, TASK, "one", None).expect("one");
    check("ucrt64", "2 commit_task");
    let first = one.commit.as_deref().expect("the first commit");

    if upgrade {
        z.git.take_exe("ucrt64");
        z.git.take_exe(INNER);
    }
    h::put(&clone, "a.txt", "to drop\n");
    let dropped = workspace::discard_task(&env, store, &chat, Some(first), None).expect("discard");
    check("cmd", "3 discard_task");

    if upgrade {
        z.git.put_exe(INNER);
    }
    h::put(&clone, "src/b.txt", "again\n");
    let two =
        workspace::commit_task(&env, store, &chat, Some(first), TASK2, "two", None).expect("two");
    check(INNER, "4 commit_task");
    let second = two.commit.as_deref().expect("the second commit");
    let shapes = [first, second].map(|commit| commit_shape(&z.lab, &clone, commit));

    finish(&z.lab, &chat, start, Some(first), one.patch_id.as_deref());
    for record in [
        json!({ "type": "task", "taskId": TASK2, "startCommit": first }),
        json!({ "type": "finished", "taskId": TASK2, "closedAs": "done", "by": "user", "startCommit": first, "commit": second, "patchId": two.patch_id }),
    ] {
        store
            .append_task(&chat, record.as_object().expect("object"))
            .expect("append task");
    }
    if upgrade {
        let hooks: Vec<Value> = ["cat-file", "rev-parse", "config"]
            .iter()
            .map(|sub| json!({ "sub": sub, "after": copy_in }))
            .collect();
        z.git.hooks(&json!(hooks));
    }
    let brought = workspace::bring_back(&env, store, &chat, BringTrigger::Click);
    assert_eq!(z.git.exe_in("ucrt64").is_file(), upgrade);
    let checked = z.git.calls();
    let in_checkout = checked.iter().any(|c| {
        let a = args(c);
        a.iter().any(|x| x == "--is-bare-repository")
    });
    assert!(in_checkout, "bring_back did not check the checkout again");
    check(INNER, "4 bring_back");
    Scrub::new(&z.lab, &chat).value(json!({
        "prepared": prepared,
        "changed": [one.changed, two.changed],
        "patches": [one.patch_id, two.patch_id],
        "shapes": shapes,
        "dropped": dropped.changed,
        "brought": without_branch(&outcome_value(&brought)),
        "files": super::gold::tree(&z.lab.repo),
    }))
}

/// The outcome without the run's own ids.
fn without_branch(outcome: &Value) -> Value {
    json!({ "tasks": outcome["brought"], "paths": outcome["paths"] })
}

/// T-PERF-126: one runner per operation and none kept, so an upgrade never mixes gits inside an operation and never changes a result.
#[test]
fn z7_new_126_upgrades() {
    let upgraded = upgrade_steps(true);
    assert_eq!(upgraded["brought"]["tasks"], json!([TASK, TASK2]));
    assert_eq!(upgraded, upgrade_steps(false));
}

const ENV_CHILD: &str = "z7::which::z7_env_child";

/// T-PERF-127: `MSYSTEM` and two folders on `PATH` are all that a layout with an inner git adds.
#[test]
fn z7_new_127_environment() {
    let lab = Lab::new("z7-127");
    let inherited = std::env::var("PATH").expect("a PATH");
    let elsewhere = Some(r"C:\elsewhere".to_owned());
    for row in ["a", "c", "d-unset", "d-empty", "e", "g"] {
        let mut changes = own_folders(&lab);
        give(&mut changes, "MSYSTEM", None);
        match row {
            "c" => give(&mut changes, "MSYSTEM", Some("MSYS".to_owned())),
            "d-unset" => give(&mut changes, "PATH", None),
            "d-empty" => give(&mut changes, "PATH", Some(String::new())),
            "e" => give(&mut changes, "Path", Some(inherited.clone())),
            "g" => {
                let parameters = Some("'core.pager'='x'".to_owned());
                give(&mut changes, "GIT_DIR", elsewhere.clone());
                give(&mut changes, "GIT_CONFIG_PARAMETERS", parameters);
                give(&mut changes, "GIT_EXEC_PATH", elsewhere.clone());
                give(&mut changes, "GIT_SSH", elsewhere.clone());
            }
            _ => {}
        }
        let seen = child(ENV_CHILD, &json!({ "row": row }), &changes);
        println!("z7 127 {row}: {seen}");
        assert_eq!(seen["layouts"], 3, "{row}");
    }
}

/// The process of [`z7_new_127_environment`]: its own environment is what svapna inherits.
#[test]
#[ignore = "started by z7_new_127_environment"]
fn z7_env_child() {
    let Some(job) = job() else {
        return;
    };
    let row = job["row"].as_str().expect("a row");
    let own = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    let inherited = own("PATH").filter(|p| !p.is_empty());
    let launcher = layout_env(&[], row, |call, _| as_inherited(call, row));
    for system in ["ucrt64", "mingw64"] {
        let names = layout_env(&[system], row, |call, z| {
            assert_eq!(call["msystem"], system.to_uppercase(), "{row}: {call}");
            let bin = z.git.root.join(system).join("bin");
            let usr = z.git.root.join("usr").join("bin");
            let mut want = format!("{};{}", bin.display(), usr.display());
            if let Some(rest) = &inherited {
                want.push(';');
                want.push_str(rest);
            }
            assert_eq!(call["path"], want.as_str(), "{row}: {call}");
        });
        let mut want = launcher.clone();
        want.extend(["MSYSTEM".to_owned(), "PATH".to_owned()]);
        assert_eq!(names, want, "{row} {system}: the names of the variables");
    }
    report(&json!({ "layouts": 3 }));
}

/// Runs `--version` and one refused read, checks each call, and gives the names of the variables git saw.
fn layout_env(inner: &[&str], row: &str, check: impl Fn(&Value, &Z)) -> BTreeSet<String> {
    let z = plain_folder(inner);
    z.git.set(&json!({ "whole_env": true }));
    let rec = z.prepare(&z.lab.chat(), &z.lab.repo);
    assert_eq!(rec.reason, Some(ReadOnlyReason::NotGit), "{row}: {rec:?}");
    let calls = z.git.calls();
    assert_eq!(calls.len(), 2, "{row}: {calls:#?}");
    let mut names = Vec::new();
    for call in &calls {
        check(call, &z);
        let given = call["names"].as_array().expect("the names");
        let mut upper: Vec<String> = given
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_uppercase)
            .collect();
        upper.sort();
        let all = upper.len();
        upper.dedup();
        assert_eq!(upper.len(), all, "{row}: a variable is there twice");
        for name in [
            "GIT_DIR",
            "GIT_CONFIG_PARAMETERS",
            "GIT_EXEC_PATH",
            "GIT_SSH",
        ] {
            assert!(!upper.iter().any(|n| n == name), "{row}: {name}");
        }
        names.push(upper);
    }
    names.concat().into_iter().collect()
}

const REAL_CHILD: &str = "z7::which::z7_real_child";

/// A program named `sh.exe` in `dir` that writes `marker` when it is started.
fn decoy(lab: &Lab, dir: &Path, marker: &Path) {
    std::fs::create_dir_all(dir).expect("decoy folder");
    let spy = lab.spy(&json!({})).exe;
    std::fs::copy(spy, dir.join("sh.exe")).expect("decoy");
    let config = json!({ "marker": marker });
    std::fs::write(dir.join("spy.json"), config.to_string()).expect("decoy config");
}

/// T-PERF-128: the real install works whatever svapna inherited, and starts no program planted where a shell is looked for.
#[test]
fn z7_any_128_real_install() {
    let located = h::git_exe();
    let (system, inner) = real_inner();
    let folder = located.parent().and_then(Path::file_name);
    assert!(
        folder.is_some_and(|f| f.eq_ignore_ascii_case("cmd")),
        "no launcher in a cmd folder: {}",
        located.display()
    );
    let lab = Lab::new("z7-128");
    for exe in [&located, &inner] {
        let version = Command::new(exe).arg("--version").output();
        let version = version.expect("start git").stdout;
        let version = String::from_utf8_lossy(&version).into_owned();
        println!("z7 128: {} is {}", exe.display(), version.trim());
    }
    println!("z7 128: MSYSTEM is {system}");
    let marker = lab.base().join("sh-ran");
    let path = std::env::var("PATH").expect("a PATH");
    let system32 = Some(r"C:\Windows\System32".to_owned());

    let mut ordinary = own_folders(&lab);
    give(&mut ordinary, "MSYSTEM", None);
    let whole = child(REAL_CHILD, &json!({ "steps": "all" }), &ordinary);
    let copy = child(REAL_CHILD, &json!({ "steps": "copy" }), &ordinary);

    let mut changes = ordinary.clone();
    give(&mut changes, "MSYSTEM", Some("MINGW64".to_owned()));
    give(&mut changes, "PATH", system32.clone());
    let got = child(REAL_CHILD, &json!({ "steps": "all" }), &changes);
    assert_eq!(got, whole, "a MSYSTEM inherited, no Git on PATH");

    give(&mut changes, "MSYSTEM", Some("MSYS".to_owned()));
    let got = child(REAL_CHILD, &json!({ "steps": "copy" }), &changes);
    assert_eq!(got, copy, "b MSYSTEM=MSYS");

    decoy(&lab, &lab.base().join("H").join("bin"), &marker);
    let mut changes = ordinary.clone();
    give(&mut changes, "PATH", system32);
    let got = child(REAL_CHILD, &json!({ "steps": "copy" }), &changes);
    assert_eq!(got, copy, "c a decoy in the home folder");
    assert!(!marker.exists(), "c: the decoy ran");

    let first = lab.base().join("first");
    decoy(&lab, &first, &marker);
    let mut changes = ordinary;
    let path = format!("{};{path}", first.display());
    give(&mut changes, "PATH", Some(path));
    let got = child(REAL_CHILD, &json!({ "steps": "copy" }), &changes);
    assert_eq!(got, copy, "d a decoy first on PATH");
    assert!(!marker.exists(), "d: the decoy ran");
}

/// The process of [`z7_any_128_real_install`]: a chat's life on the located git, the machine's own config kept out by the repo's.
#[test]
#[ignore = "started by z7_any_128_real_install"]
fn z7_real_child() {
    let Some(job) = job() else {
        return;
    };
    let lab = Lab::new("z7-r");
    lab.hg(&lab.repo, &["init", "-q"]);
    for (key, value) in [
        ("user.name", "Repo User"),
        ("user.email", "repo@example.test"),
        ("core.autocrlf", "false"),
        ("core.eol", "lf"),
    ] {
        lab.hg(&lab.repo, &["config", key, value]);
    }
    for (path, bytes) in FILES {
        lab.put(path, bytes);
    }
    commit_all(&lab, &lab.repo, "base");
    lab.put("a.txt", "changed\n");
    if job["steps"] == "all" {
        unaided_fetch(&lab);
    }
    let chat = lab.chat();
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let prepared = out(&lab, &chat, &rec);
    if job["steps"] == "copy" {
        report(&prepared);
        return;
    }
    let clone = h::clone_of(&rec);
    let start = rec.baseline_commit.as_deref();
    h::put(&clone, "src/b.txt", "agent\n");
    let made = lab.commit(&chat, start, "x").expect("commit");
    let commit = made.commit.as_deref();
    let shape = commit_shape(&lab, &clone, commit.expect("a commit"));
    h::put(&clone, "src/b.txt", "to drop\n");
    let dropped = lab.discard(&chat, commit).expect("discard");
    finish(&lab, &chat, start, commit, made.patch_id.as_deref());
    let brought = workspace::bring_back(&lab.env, &lab.store, &chat, BringTrigger::Closed(TASK));
    let went = matches!(brought, Ok(BringOutcome::Brought { .. }));
    assert!(went, "{brought:?}");
    let result = json!({
        "prepared": prepared,
        "changed": made.changed,
        "patch": made.patch_id,
        "shape": shape,
        "dropped": dropped.changed,
        "brought": without_branch(&outcome_value(&brought)),
        "checkout": checkout(&lab),
    });
    report(&Scrub::new(&lab, &chat).value(result));
}

/// Prints whether the inner git can fetch in this environment with no help, the reason for Z7.6.
fn unaided_fetch(lab: &Lab) {
    let to = lab.base().join("unaided");
    let to_text = to.display().to_string();
    lab.hg(lab.base(), &["init", "-q", "--bare", &to_text]);
    let done = Command::new(real_inner().1)
        .arg("-C")
        .arg(&to)
        .args(["fetch", "-q"])
        .arg(&lab.repo)
        .arg("+HEAD:refs/heads/x")
        .output()
        .expect("start git");
    let why = String::from_utf8_lossy(&done.stderr).into_owned();
    let why = why.lines().next().unwrap_or_default();
    println!("z7 128 unaided fetch: {} {why}", done.status.success());
}

const HOME_CHILD: &str = "z7::which::z7_home_child";

/// T-PERF-129: with `HOME` set, unset or empty, the launcher and the git behind it read the same global config.
#[test]
fn z7_any_129_same_global_config() {
    for row in ["a-set", "b-unset", "c-empty", "d-only-userprofile"] {
        let lab = Lab::new("z7-129");
        let folders = ["H", "D", "U"].map(|name| lab.base().join(name));
        let [_, drive, profile] = folders.each_ref().map(|f| f.display().to_string());
        let mut changes = own_folders(&lab);
        let (letter, rest) = drive.split_at(2);
        give(&mut changes, "HOMEDRIVE", Some(letter.to_owned()));
        give(&mut changes, "HOMEPATH", Some(rest.to_owned()));
        give(&mut changes, "USERPROFILE", Some(profile));
        match row {
            "b-unset" => give(&mut changes, "HOME", None),
            "c-empty" => give(&mut changes, "HOME", Some(String::new())),
            "d-only-userprofile" => {
                give(&mut changes, "HOME", None);
                give(&mut changes, "HOMEDRIVE", None);
                give(&mut changes, "HOMEPATH", None);
            }
            _ => {}
        }
        let seen = child(HOME_CHILD, &json!({ "folders": folders }), &changes);
        println!("z7 129 {row}: read as {}", seen["name"]);
        if row == "a-set" {
            assert_eq!(seen["name"], "H", "{row}");
        }
    }
}

/// The process of [`z7_any_129_same_global_config`]: three repos through a layout with and without an inner git.
#[test]
#[ignore = "started by z7_any_129_same_global_config"]
fn z7_home_child() {
    let Some(job) = job() else {
        return;
    };
    let lab = Lab::new("z7-h");
    let listed = lab.base().join("listed");
    let unlisted = lab.base().join("unlisted");
    for dir in [&lab.repo, &listed, &unlisted] {
        std::fs::create_dir_all(dir).expect("repo folder");
        init_in(&lab, dir, &[], &FILES);
        for ignored in ["H", "D", "U"] {
            h::put(dir, &format!("x.{ignored}"), "x\n");
        }
    }
    let folders = job["folders"].as_array().expect("folders");
    for (folder, name, autocrlf) in [
        (&folders[0], "H", "true"),
        (&folders[1], "D", "input"),
        (&folders[2], "U", "false"),
    ] {
        let folder = Path::new(folder.as_str().expect("a folder"));
        let ignore = h::put(folder, "ignore", format!("*.{name}\n"));
        let config = format!(
            "[user]\n\tname = {name}\n\temail = {name}@example.test\n[core]\n\tautocrlf = {autocrlf}\n\texcludesFile = {}\n[safe]\n\tdirectory = {}\n",
            forward(&ignore),
            forward(&listed)
        );
        h::put(folder, ".gitconfig", config);
    }
    let foreign = !owner_switch_ignored(&lab, &listed);
    if !foreign {
        h::skip(
            "T-PERF-129 owner rows",
            "this git ignores GIT_TEST_ASSUME_DIFFERENT_OWNER",
        );
    }
    let hermetic = json!({ "GIT_CONFIG_NOSYSTEM": "1" });
    let mut results = Vec::new();
    let mut name = Value::Null;
    let layouts: [&[&str]; 2] = [&[], &[INNER]];
    for inner in layouts {
        let git = Layout::new(&lab, inner, &hermetic);
        let env = WorkspaceEnv {
            global_excludes: None,
            ..lab.env_with_git(Some(git.exe()))
        };
        let (rec, digest) = prepared_in(&lab, &env, &lab.repo);
        assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
        let identity = rec.identity.unwrap_or_default();
        name = json!(identity.author_name);
        let mut digests = vec![digest];
        if foreign {
            git.set_env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
            for dir in [&listed, &unlisted] {
                let (rec, digest) = prepared_in(&lab, &env, dir);
                if name != Value::Null {
                    let want = if *dir == listed {
                        ReadOnlyReason::SafeDirectoryOnly
                    } else {
                        ReadOnlyReason::GitRefused
                    };
                    assert_eq!(rec.reason, Some(want), "{rec:?}");
                }
                digests.push(digest);
            }
        }
        results.push(digests);
    }
    assert_eq!(results[0], results[1], "the launcher and the git behind it");
    report(&json!({ "name": name }));
}

fn prepared_in(lab: &Lab, env: &WorkspaceEnv, folder: &Path) -> (WorkspaceRecord, Value) {
    let chat: ChatId = lab.chat_on(folder);
    let rec = done(workspace::prepare(
        env,
        &lab.store,
        &chat,
        folder,
        0,
        &svapna_agent::CancelToken::new(),
        &mut |_| {},
    ));
    let digest = out(lab, &chat, &rec);
    (rec, digest)
}

fn has_pair(a: &[String], value: &str) -> bool {
    a.windows(2).any(|w| w[0] == "-c" && w[1] == value)
}

/// G1 to G6 and Y6, Y12 for one call: the fixed overrides, the environment, the working folder, and the clone named outright with neutral config.
fn follows_the_rules(call: &Value, clone: &Path, repo: &Path) {
    let a = args(call);
    let env = &call["env"];
    let cwd = call["cwd"].as_str().unwrap_or_default().to_lowercase();
    for folder in [clone, repo] {
        let folder = folder.display().to_string().to_lowercase();
        assert!(!cwd.starts_with(&folder), "cwd {cwd} for {a:?}");
    }
    for pair in [
        "core.fsmonitor=false",
        "gc.auto=0",
        "maintenance.auto=false",
        "core.symlinks=false",
        "core.logAllRefUpdates=false",
        "core.commitGraph=false",
    ] {
        assert!(has_pair(&a, pair), "{pair} missing from {a:?}");
    }
    for (name, value) in [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("LC_ALL", "C"),
    ] {
        assert_eq!(env[name], value, "{name} for {a:?}");
    }
    let Some(dir) = a.iter().find_map(|x| x.strip_prefix("--git-dir=")) else {
        return;
    };
    if !Path::new(&dir.to_lowercase()).starts_with(clone.display().to_string().to_lowercase()) {
        return;
    }
    assert!(a.iter().any(|x| x.starts_with("--work-tree=")), "{a:?}");
    assert!(a.iter().any(|x| x.starts_with("core.hooksPath=")), "{a:?}");
    assert_eq!(env["GIT_CONFIG_NOSYSTEM"], "1", "{a:?}");
    assert_eq!(env["GIT_CONFIG_GLOBAL"], "NUL", "{a:?}");
}

/// T-PERF-130: G's rules hold for every call through the inner git, no planted program runs, and one call has the workers option.
#[test]
fn z7_new_130_rules_hold() {
    let lab_config = "[core]\n\thooksPath = <M>\n\tfsmonitor = <M>/planted\n[alias]\n\tst = \"!<M>/planted\"\n[filter \"planted\"]\n\tclean = <M>/planted\n\tsmudge = <M>/planted\n[credential]\n\thelper = \"!<M>/planted\"\n[checkout]\n\tworkers = 7\n";
    let z = Z::new("130");
    let _ = z.lab.r1();
    z.lab.u();
    let planted = z.lab.base().join("planted");
    for name in h::HOOKS.iter().chain(&["planted"]) {
        h::put(&planted, name, z.lab.marker_script(name));
    }
    let user = z.lab.base().join("user").join(".gitconfig");
    std::fs::write(user, lab_config.replace("<M>", &forward(&planted))).expect("user config");
    z.lab.plant_checkout_hooks();
    let before = h::snap(&z.lab.repo);
    let (env, store) = (z.env(), &z.lab.store);
    let chat = z.lab.chat();
    let rec = z.prepare(&chat, &z.lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let clone = h::clone_of(&rec);
    let start = rec.baseline_commit.as_deref();
    h::put(&clone, "f.txt", "agent\n");
    let made = workspace::commit_task(&env, store, &chat, start, TASK, "x", None).expect("commit");
    let commit = made.commit.as_deref();
    h::put(&clone, "g.txt", "to drop\n");
    workspace::discard_task(&env, store, &chat, commit, None).expect("discard");
    h::same_snap(&before, &h::snap(&z.lab.repo), "the checkout");
    finish(&z.lab, &chat, start, commit, made.patch_id.as_deref());
    let brought = workspace::bring_back(&env, store, &chat, BringTrigger::Closed(TASK));
    let went = matches!(brought, Ok(BringOutcome::Brought { .. }));
    assert!(went, "{brought:?}");
    z.lab.no_marker();

    let calls = z.git.calls();
    assert_eq!(names(&calls), BTreeSet::from([INNER]));
    assert_eq!(calls.iter().filter(|c| is_version(c)).count(), 4);
    for call in &calls {
        follows_the_rules(call, &clone, &z.lab.repo);
    }
    let with_workers: Vec<Vec<String>> = calls
        .iter()
        .filter(|c| c.to_string().to_lowercase().contains("checkout.workers"))
        .map(args)
        .collect();
    assert_eq!(with_workers.len(), 1, "{with_workers:#?}");
    let one = &with_workers[0];
    assert!(has_pair(one, "checkout.workers=4"), "{one:?}");
    let writes = ["read-tree", "--reset", "-u", "HEAD"].map(str::to_owned);
    assert!(one.ends_with(&writes), "{one:?}");
    let known = [
        "core.repositoryformatversion",
        "core.bare",
        "core.filemode",
        "core.symlinks",
        "core.ignorecase",
        "core.logallrefupdates",
        "core.longpaths",
        "core.autocrlf",
        "core.eol",
    ];
    for pair in h::config_list(&z.lab, &clone) {
        let key = pair.split('=').next().unwrap_or_default();
        assert!(known.contains(&key), "the copy's config has {pair}");
    }
}
