//! Z7.1 and Z7.2: the joined reads of the folder check (T-PERF-116 to 118).

use std::path::Path;

use serde_json::{Map, Value, json};
use svapna_protocol::{ReadOnlyReason, WorkspaceKind, WorkspaceState};
use svapna_store::WorkspaceRecord;

use super::super::h::{self, Lab};
use super::super::same;
use super::{
    FILES, INNER, Z, args, commit_all, count, exact, forward, head, init_in, keep,
    owner_switch_ignored, plain, recording,
};

const FAKE: &str = "1111111111111111111111111111111111111111";

/// What a row's outcome must be, besides equal to the recorded one.
enum Want {
    Ready,
    Reason(ReadOnlyReason),
    AsRecorded,
}

/// Prepares on `folder`, checks the outcome and Z7.1's one probe, and keeps the digest.
fn row(rows: &mut Map<String, Value>, name: &str, z: &Z, folder: &Path, want: &Want) -> Vec<Value> {
    z.git.clear();
    let (chat, rec) = z.go(folder);
    match want {
        Want::Ready => assert_eq!(rec.state, WorkspaceState::Ready, "{name}: {rec:?}"),
        Want::Reason(reason) => assert_eq!(rec.reason, Some(*reason), "{name}: {rec:?}"),
        Want::AsRecorded => {}
    }
    if rec.state != WorkspaceState::Ready {
        z.no_clone(name);
    }
    keep(rows, name, z.out(&chat, &rec));
    z.git.calls()
}

/// Z7.1: one call asks for the folder's kind and its top, the top last, and nothing else asks for the top.
fn one_probe(calls: &[Value], name: &str) {
    if recording() {
        return;
    }
    let probes: Vec<Vec<String>> = calls
        .iter()
        .map(args)
        .filter(|a| a.iter().any(|x| x == "--is-bare-repository"))
        .collect();
    assert_eq!(probes.len(), 1, "{name}: {calls:#?}");
    for flag in ["--is-inside-git-dir", "--is-inside-work-tree"] {
        assert!(probes[0].iter().any(|a| a == flag), "{name}: {probes:?}");
    }
    let last = probes[0].last().map(String::as_str);
    assert_eq!(last, Some("--show-toplevel"), "{name}");
    let tops = exact(calls, "rev-parse", "--show-toplevel");
    assert_eq!(tops, 1, "{name}: {calls:#?}");
}

fn bare(lab: &Lab) {
    lab.hg(&lab.repo, &["init", "-q", "--bare"]);
}

fn with_config(key: &str, value: &str) -> Z {
    let z = Z::new("116");
    plain(&z.lab);
    z.lab.hg(&z.lab.repo, &["config", key, value]);
    z
}

/// T-PERF-116 d: not recorded, since git 2.56 no longer calls this "not a git repository", so the reason follows the git in use.
#[test]
fn z7_any_116_git_file_to_nowhere() {
    let z = Z::new("116d");
    let gone = forward(&z.lab.base().join("gone"));
    z.lab.put(".git", format!("gitdir: {gone}\n"));
    let said = z.lab.hg_out(&z.lab.repo, &["rev-parse", "--git-dir"]);
    assert!(!said.status.success(), "{said:?}");
    let not_git = String::from_utf8_lossy(&said.stderr).contains("not a git repository");
    let reason = if not_git {
        ReadOnlyReason::NotGit
    } else {
        ReadOnlyReason::GitRefused
    };
    let name = "d-git-file-to-nowhere";
    row(
        &mut Map::new(),
        name,
        &z,
        &z.lab.repo,
        &Want::Reason(reason),
    );
}

/// T-PERF-116: the first `rev-parse` with the top folder in it keeps every reason and every path.
#[test]
fn z7_gold_116_reasons() {
    let mut rows = Map::new();
    let mut check = |name: &str, z: &Z, folder: &Path, want: &Want| {
        let calls = row(&mut rows, name, z, folder, want);
        one_probe(&calls, name);
    };
    let unsupported = Want::Reason(ReadOnlyReason::UnsupportedRepo);
    let refused = Want::Reason(ReadOnlyReason::GitRefused);
    let not_git = Want::Reason(ReadOnlyReason::NotGit);

    let z = Z::new("116a");
    bare(&z.lab);
    check("a-bare", &z, &z.lab.repo, &unsupported);

    let z = Z::new("116b");
    plain(&z.lab);
    std::fs::create_dir_all(z.lab.repo.join(".git/hooks")).expect("hooks");
    check("b-dot-git", &z, &z.lab.repo.join(".git"), &unsupported);
    let hooks = z.lab.repo.join(".git").join("hooks");
    check("b-hooks", &z, &hooks, &unsupported);
    let upper = z.lab.repo.join(".GIT");
    check("b-dot-git-upper-case", &z, &upper, &unsupported);

    let z = Z::new("116c");
    z.lab.put("a.txt", "one\n");
    check("c-no-repo", &z, &z.lab.repo, &not_git);

    let z = Z::new("116e");
    plain(&z.lab);
    let elsewhere = z.lab.base().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("elsewhere");
    let to = forward(&elsewhere);
    z.lab.hg(&z.lab.repo, &["config", "core.worktree", &to]);
    check("e-work-tree-elsewhere", &z, &z.lab.repo, &unsupported);
    let z = with_config("core.worktree", "../src");
    check("e-work-tree-subfolder", &z, &z.lab.repo, &unsupported);
    let z = with_config("core.worktree", "..");
    check("e-work-tree-itself", &z, &z.lab.repo, &Want::Ready);
    let z = with_config("core.worktree", "../../gone/x");
    check("e-work-tree-missing", &z, &z.lab.repo, &Want::AsRecorded);

    let z = with_config("core.bare", "true");
    check("f-core-bare", &z, &z.lab.repo, &unsupported);

    let z = Z::with("116g", "[safe]\n\tbareRepository = explicit\n", &[INNER]);
    bare(&z.lab);
    check("g-safe-bare", &z, &z.lab.repo, &Want::AsRecorded);

    for (name, exit) in [("i-exit-128", 128), ("j-exit-1", 1)] {
        let z = Z::new("116i");
        plain(&z.lab);
        z.git
            .hooks(&json!([{ "sub": "rev-parse", "real": false, "exit": exit }]));
        check(name, &z, &z.lab.repo, &refused);
    }

    let z = Z::new("116k");
    plain(&z.lab);
    check("k-subfolder", &z, &z.lab.repo.join("src"), &Want::Ready);
    let upper = z.lab.base().join("REPO").join("SRC");
    check("k-other-case", &z, &upper, &Want::Ready);
    let named = z.lab.base().join("two words \u{e9}");
    std::fs::create_dir_all(&named).expect("named folder");
    init_in(&z.lab, &named, &[], &FILES);
    check("k-spaces-and-accents", &z, &named, &Want::Ready);

    let z = Z::new("116l");
    plain(&z.lab);
    let linked = z.lab.base().join("wt");
    let to = linked.display().to_string();
    let add = ["worktree", "add", "-q", "-b", "side", &to];
    z.lab.hg(&z.lab.repo, &add);
    check("l-linked-worktree", &z, &linked, &Want::Ready);

    same("z7-116-reasons", &Value::Object(rows));
}

/// T-PERF-116 h: a repo of another owner is still refused.
#[test]
fn z7_gold_116_other_owner() {
    let z = Z::new("116h");
    plain(&z.lab);
    if owner_switch_ignored(&z.lab, &z.lab.repo) {
        h::skip(
            "T-PERF-116 h",
            "this git ignores GIT_TEST_ASSUME_DIFFERENT_OWNER",
        );
        return;
    }
    z.git.set_env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    let mut rows = Map::new();
    let refused = Want::Reason(ReadOnlyReason::GitRefused);
    let calls = row(&mut rows, "h-other-owner", &z, &z.lab.repo, &refused);
    one_probe(&calls, "h-other-owner");
    same("z7-116-other-owner", &Value::Object(rows));
}

/// What `HEAD` is in the checkout by the calls svapna made before Z7.2: the branch and the commit.
fn oracle(lab: &Lab) -> (Option<String>, Option<String>) {
    let ask = |args: &[&str]| {
        let out = lab.hg_out(&lab.repo, args);
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    (
        ask(&["symbolic-ref", "-q", "--short", "HEAD"]),
        ask(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]),
    )
}

fn agrees(name: &str, z: &Z, rec: &WorkspaceRecord) {
    assert_eq!(rec.kind, WorkspaceKind::Clone, "{name}: {rec:?}");
    let (branch, commit) = oracle(&z.lab);
    assert_eq!(rec.source_branch, branch, "{name}: the branch");
    assert_eq!(rec.base_commit, commit, "{name}: the base commit");
}

const JOINED: [&str; 7] = [
    "rev-parse",
    "--show-object-format",
    "HEAD^{commit}",
    "--symbolic-full-name",
    "HEAD",
    "--abbrev-ref=loose",
    "HEAD",
];

/// The joined call ran once, and the two calls of Z2.4 after it only for a row that needs them.
fn joined_then(calls: &[Value], falls_back: bool, name: &str) {
    if recording() {
        return;
    }
    let joined: Vec<Vec<String>> = calls
        .iter()
        .map(args)
        .filter(|a| a.iter().any(|x| x == "--symbolic-full-name"))
        .collect();
    assert_eq!(joined.len(), 1, "{name}: {calls:#?}");
    assert!(
        joined[0].ends_with(&JOINED.map(str::to_owned)),
        "{joined:?}"
    );
    let want = usize::from(falls_back);
    let formats = count(calls, "rev-parse", &["--show-object-format", "--verify"]);
    assert_eq!(formats, want, "{name}: {calls:#?}");
    let branches = exact(calls, "symbolic-ref", "--short");
    assert_eq!(branches, want, "{name}: {calls:#?}");
}

/// A state of `HEAD`, and whether Z7.2 needs the two calls for it.
struct Head {
    name: &'static str,
    falls_back: bool,
    build: Box<dyn Fn(&Lab)>,
}

fn state(name: &'static str, falls_back: bool, build: impl Fn(&Lab) + 'static) -> Head {
    Head {
        name,
        falls_back,
        build: Box::new(build),
    }
}

fn plain_and(lab: &Lab, commands: &[&[&str]]) {
    plain(lab);
    for command in commands {
        lab.hg(&lab.repo, command);
    }
}

fn unborn(lab: &Lab, init: &[&str]) {
    let mut a = vec!["init", "-q"];
    a.extend_from_slice(init);
    lab.hg(&lab.repo, &a);
    lab.put("a.txt", "one\n");
}

fn write_git(lab: &Lab, rel: &str, text: &str) {
    h::put(&lab.repo.join(".git"), rel, text);
}

const SHA256: &str = "--object-format=sha256";

fn heads() -> Vec<Head> {
    vec![
        state("a-main", false, plain),
        state("b-tag-main", false, |lab| {
            plain_and(lab, &[&["tag", "main"]]);
        }),
        state("c-heads-main-beside-main", false, |lab| {
            plain_and(lab, &[&["checkout", "-q", "-b", "heads/main"]]);
        }),
        state("c-heads-main-alone", false, |lab| {
            init_in(lab, &lab.repo, &["-b", "heads/main"], &FILES);
        }),
        state("d-stray-refs-main", false, |lab| {
            plain_and(lab, &[&["update-ref", "refs/main", "HEAD"]]);
        }),
        state("e-accents", false, |lab| {
            plain_and(lab, &[&["checkout", "-q", "-b", "f\u{fc}nf/\u{df}"]]);
        }),
        state("f-detached", false, |lab| {
            plain_and(lab, &[&["checkout", "-q", "--detach"]]);
        }),
        state("g-detached-tag-head", true, |lab| {
            plain_and(
                lab,
                &[
                    &["checkout", "-q", "--detach"],
                    &["update-ref", "refs/tags/HEAD", "HEAD"],
                ],
            );
        }),
        state("h-no-commits", true, |lab| unborn(lab, &[])),
        state("i-no-commits-odd-file", true, |lab| {
            unborn(lab, &[]);
            lab.put("HEAD^{commit}", "odd\n");
        }),
        state("j-unborn-beside-main", true, |lab| {
            plain_and(lab, &[&["symbolic-ref", "HEAD", "refs/heads/none"]]);
        }),
        state("k-branch-head", true, |lab| {
            plain_and(
                lab,
                &[
                    &["update-ref", "refs/heads/HEAD", "HEAD"],
                    &["symbolic-ref", "HEAD", "refs/heads/HEAD"],
                ],
            );
        }),
        state("l-main-beside-head", true, |lab| {
            plain_and(lab, &[&["update-ref", "refs/heads/HEAD", "HEAD"]]);
        }),
        state("l-main-beside-lower-case-head", true, |lab| {
            plain_and(lab, &[&["update-ref", "refs/heads/head", "HEAD"]]);
        }),
        state("m-unborn-branch-head", true, |lab| {
            plain_and(
                lab,
                &[
                    &["update-ref", "refs/heads/HEAD", "HEAD"],
                    &["symbolic-ref", "HEAD", "refs/heads/none"],
                ],
            );
        }),
        state("m-unborn-tag-head", true, |lab| {
            plain_and(
                lab,
                &[
                    &["update-ref", "refs/tags/HEAD", "HEAD"],
                    &["symbolic-ref", "HEAD", "refs/heads/none"],
                ],
            );
        }),
        state("n-refs-foo-bar", true, |lab| {
            plain_and(
                lab,
                &[
                    &["update-ref", "refs/foo/bar", "HEAD"],
                    &["symbolic-ref", "HEAD", "refs/foo/bar"],
                ],
            );
        }),
        state("o-sha256", false, |lab| {
            init_in(lab, &lab.repo, &[SHA256], &FILES);
        }),
        state("o-sha256-detached", false, |lab| {
            init_in(lab, &lab.repo, &[SHA256], &FILES);
            lab.hg(&lab.repo, &["checkout", "-q", "--detach"]);
        }),
        state("o-sha256-no-commits", true, |lab| unborn(lab, &[SHA256])),
        state("p-detached-at-nothing", true, |lab| {
            plain(lab);
            write_git(lab, "HEAD", &format!("{FAKE}\n"));
        }),
        state("p-branch-at-nothing", true, |lab| {
            plain(lab);
            write_git(lab, "refs/heads/main", &format!("{FAKE}\n"));
        }),
    ]
}

/// T-PERF-117 a to p: the base commit, format and branch are what today's calls give, in every state of `HEAD`.
#[test]
fn z7_gold_117_head() {
    let mut rows = Map::new();
    for Head {
        name,
        falls_back,
        build,
    } in heads()
    {
        let z = Z::new("117");
        build(&z.lab);
        let (chat, rec) = z.go(&z.lab.repo);
        agrees(name, &z, &rec);
        joined_then(&z.git.calls(), falls_back, name);
        keep(&mut rows, name, z.out(&chat, &rec));
    }
    let branch = |name: &str| rows[name]["record"]["sourceBranch"].clone();
    assert_eq!(branch("b-tag-main"), "heads/main");
    assert_eq!(branch("c-heads-main-beside-main"), "heads/heads/main");
    assert_eq!(branch("m-unborn-branch-head"), "none");
    same("z7-117-head", &Value::Object(rows));
}

/// T-PERF-117 q: an answer of any other shape is not trusted, and the two calls give today's result.
#[test]
fn z7_new_117_wrong_answers() {
    let z = Z::new("117q");
    plain(&z.lab);
    let id = head(&z.lab);
    let (chat, rec, _) = z.ready();
    let want = z.out(&chat, &rec);
    let full = "refs/heads/main";
    let answers = [
        ("three-lines", format!("sha1\n{id}\n{full}\n")),
        ("five-lines", format!("sha1\n{id}\n{full}\nmain\nmain\n")),
        ("nothing", String::new()),
        ("sha512", format!("sha512\n{id}\n{full}\nmain\n")),
        ("39-digits", format!("sha1\n{}\n{full}\nmain\n", &id[1..])),
        ("41-digits", format!("sha1\n{id}0\n{full}\nmain\n")),
        ("sha256-short-id", format!("sha256\n{id}\n{full}\nmain\n")),
        ("not-hex", format!("sha1\ng{}\n{full}\nmain\n", &id[1..])),
        ("empty-third", format!("sha1\n{id}\n\nmain\n")),
        ("empty-fourth", format!("sha1\n{id}\n{full}\n\n")),
        ("no-full-name", format!("sha1\n{id}\nmain\nmain\n")),
        ("half-detached", format!("sha1\n{id}\nHEAD\nmain\n")),
        ("other-half-detached", format!("sha1\n{id}\nmain\nHEAD\n")),
        ("a-tag", format!("sha1\n{id}\nrefs/tags/HEAD\nHEAD\n")),
        (
            "a-branch-head",
            format!("sha1\n{id}\nrefs/heads/HEAD\nHEAD\n"),
        ),
        ("no-name", format!("sha1\n{id}\nrefs/heads/\nmain\n")),
    ];
    for (name, answer) in answers {
        z.git.clear();
        z.git.hooks(&json!([{
            "sub": "rev-parse",
            "arg": "--symbolic-full-name",
            "real": false,
            "stdout": answer,
            "exit": 0,
        }]));
        let (chat, rec, _) = z.ready();
        joined_then(&z.git.calls(), true, name);
        assert_eq!(z.out(&chat, &rec), want, "{name}");
    }
}

fn git_state(lab: &Lab, rel: &str) {
    write_git(lab, rel, &format!("{}\n", head(lab)));
}

fn use_lfs(lab: &Lab) {
    lab.put(".gitattributes", "*.bin filter=lfs\n");
    commit_all(lab, &lab.repo, "attributes");
}

fn stage_gitlink(lab: &Lab) {
    let link = format!("160000,{},sub", head(lab));
    let add = ["update-index", "--add", "--cacheinfo", &link];
    lab.hg(&lab.repo, &add);
}

/// T-PERF-118: the first reason in N1's order still wins, and a shallow or partial checkout is refused before any object is read.
#[test]
fn z7_gold_118_order() {
    let mut rows = Map::new();
    let half = Want::Reason(ReadOnlyReason::ShallowOrPartial);
    let middle = Want::Reason(ReadOnlyReason::MidOperation);
    let mut check = |name: &str, z: &Z, want: &Want| {
        let calls = row(&mut rows, name, z, &z.lab.repo, want);
        for call in &calls {
            assert_eq!(call["env"]["GIT_NO_LAZY_FETCH"], "1", "{name}: {call}");
        }
        calls
    };
    let nothing_read = |calls: &[Value], name: &str| {
        assert_eq!(count(calls, "rev-parse", &["HEAD^{commit}"]), 0, "{name}");
        for sub in ["cat-file", "ls-tree", "status", "fetch"] {
            assert_eq!(count(calls, sub, &[]), 0, "{name}: {sub}");
        }
    };

    let z = Z::new("118a");
    plain(&z.lab);
    git_state(&z.lab, "shallow");
    let calls = check("a-shallow", &z, &half);
    nothing_read(&calls, "a-shallow");

    let z = Z::new("118b");
    plain(&z.lab);
    for (key, value) in [
        ("remote.origin.promisor", "true"),
        ("remote.origin.partialclonefilter", "blob:none"),
    ] {
        z.lab.hg(&z.lab.repo, &["config", key, value]);
    }
    let calls = check("b-partial", &z, &half);
    nothing_read(&calls, "b-partial");

    let z = Z::new("118c");
    plain(&z.lab);
    git_state(&z.lab, "shallow");
    git_state(&z.lab, "MERGE_HEAD");
    check("c-shallow-and-merging", &z, &half);

    let z = Z::new("118d");
    plain(&z.lab);
    use_lfs(&z.lab);
    git_state(&z.lab, "MERGE_HEAD");
    check("d-merging-and-filter", &z, &middle);

    let z = Z::new("118e");
    plain(&z.lab);
    use_lfs(&z.lab);
    stage_gitlink(&z.lab);
    z.lab.hg(&z.lab.repo, &["commit", "-q", "-m", "link"]);
    check("e-submodule-and-filter", &z, &Want::AsRecorded);

    let z = Z::new("118g");
    bare(&z.lab);
    z.git.set(&json!({ "version": "git version 2.44.0" }));
    let old = Want::Reason(ReadOnlyReason::GitTooOld);
    check("g-old-git-and-bare", &z, &old);

    let z = Z::new("118h");
    plain(&z.lab);
    let blob = z.lab.hg(&z.lab.repo, &["rev-parse", "HEAD:a.txt"]);
    let zero = "0".repeat(40);
    let stages = format!(
        "0 {zero}\ta.txt\n100644 {blob} 1\ta.txt\n100644 {blob} 2\ta.txt\n100644 {blob} 3\ta.txt\n"
    );
    let index = ["update-index", "--index-info"];
    z.lab.hg_stdin(&z.lab.repo, &index, stages.as_bytes());
    check("h-unmerged-index", &z, &middle);

    let z = Z::new("118i");
    plain(&z.lab);
    stage_gitlink(&z.lab);
    check("i-staged-submodule", &z, &Want::Ready);

    let z = Z::new("118j");
    plain(&z.lab);
    let calls = check("j-clean", &z, &Want::Ready);
    neutral_only_for_trust(&calls);

    assert_eq!(
        rows["i-staged-submodule"]["record"]["report"]["skipped"][0]["path"],
        "sub"
    );
    same("z7-118-order", &Value::Object(rows));
}

/// Y6: only the trust check is asked without the user's config; the probe, the `HEAD` read and every config read see it.
fn neutral_only_for_trust(calls: &[Value]) {
    let neutral = |c: &Value| c["env"]["GIT_CONFIG_NOSYSTEM"] == "1";
    let has = |c: &Value, arg: &str| args(c).iter().any(|a| a == arg);
    for call in calls {
        let probe = has(call, "--is-bare-repository");
        let read = call["sub"] == "config" || has(call, "HEAD^{commit}");
        if probe || read {
            assert!(!neutral(call), "asked without the user's config: {call}");
        }
    }
    let trust: Vec<&Value> = calls
        .iter()
        .filter(|c| has(c, "--git-dir") && !has(c, "--is-bare-repository"))
        .collect();
    assert_eq!(trust.len(), 1, "{calls:#?}");
    assert!(neutral(trust[0]), "{}", trust[0]);
}

/// T-PERF-118 f: a checkout trusted only through `safe.directory` is refused for that, though it is shallow too.
#[test]
fn z7_gold_118_safe_directory_only() {
    let z = Z::with("118f", "[safe]\n\tdirectory = *\n", &[INNER]);
    plain(&z.lab);
    if owner_switch_ignored(&z.lab, &z.lab.repo) {
        h::skip(
            "T-PERF-118 f",
            "this git ignores GIT_TEST_ASSUME_DIFFERENT_OWNER",
        );
        return;
    }
    git_state(&z.lab, "shallow");
    z.git.set_env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    let mut rows = Map::new();
    let want = Want::Reason(ReadOnlyReason::SafeDirectoryOnly);
    row(&mut rows, "f-safe-directory", &z, &z.lab.repo, &want);
    same("z7-118-safe-directory", &Value::Object(rows));
}
