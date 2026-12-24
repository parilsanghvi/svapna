//! The rows of T-PERF-22 to 29.

use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::{self, BringTrigger, Prepared};
use svapna_protocol::WorkspaceState;

use super::h::{self, Lab, TASK};
use super::{
    Case, Run, Scrub, args, check, count, env_for, finish, hermetic_spy, outcome_value, recording,
    same,
};

const FAKE_A: &str = "1111111111111111111111111111111111111111";
const FAKE_B: &str = "2222222222222222222222222222222222222222";
const TASK2: &str = "0193a1b2-0000-7000-8000-00000000bbbb";

/// `git init`, local config, the files, one commit.
fn init(lab: &Lab, init_args: &[&str], config: &[(&str, &str)], files: &[(&str, &[u8])]) {
    let mut a = vec!["init", "-q"];
    a.extend_from_slice(init_args);
    lab.hg(&lab.repo, &a);
    for (k, v) in config {
        lab.hg(&lab.repo, &["config", k, v]);
    }
    for (p, b) in files {
        lab.put(p, b);
    }
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "base"]);
}

const FILES: [(&str, &[u8]); 2] = [("a.txt", b"one\n"), ("src/b.txt", b"two\n")];

fn plain(lab: &Lab) {
    init(lab, &[], &[], &FILES);
}

fn edit(_: &Lab, clone: &Path) {
    h::put(clone, "a.txt", "changed\n");
}

/// The lab folder with forward slashes, for config values.
fn base(lab: &Lab) -> String {
    lab.base().display().to_string().replace('\\', "/")
}

fn has_arg(calls: &[Value], sub: &str, exact: &str) -> usize {
    calls
        .iter()
        .filter(|c| c["sub"].as_str() == Some(sub) && args(c).iter().any(|a| a == exact))
        .count()
}

/// Z2.2, Z2.3 on PR 2: prepare reads the plain keys once and the path keys once; a bring-back reads neither again.
fn one_config_read(r: &Run, name: &str) {
    if recording() {
        return;
    }
    let prepare = &r.calls["prepare"];
    assert_eq!(
        count(
            prepare,
            "config",
            &["--get-regexp", "partialclone", "autocrlf"]
        ),
        1,
        "{name}: {prepare:#?}"
    );
    for old in [
        r"^filter\.",
        r"^core\.(autocrlf|eol)$",
        r"^(author|committer|user)\.(name|email)$",
    ] {
        assert_eq!(has_arg(prepare, "config", old), 0, "{name}: {old}");
    }
    assert_eq!(
        count(prepare, "config", &["--path", "--get-regexp"]),
        1,
        "{name}"
    );
    if let Some(bring) = r.calls.get("bring_back") {
        assert_eq!(has_arg(bring, "config", r"^(filter|diff)\."), 0, "{name}");
        assert_eq!(
            count(bring, "config", &["--get", "core.hooksPath"]),
            0,
            "{name}"
        );
    }
}

/// T-PERF-22: one config read gives every consumer what it had.
#[test]
fn perf22_config_rows() {
    let identity_repo = |lab: &Lab| {
        init(
            lab,
            &[],
            &[
                ("user.name", "Repo User"),
                ("user.email", "repo@example.test"),
            ],
            &FILES,
        );
    };
    let none = |lab: &Lab| init(lab, &[], &[], &FILES);
    let crlf = |v: &'static str| move |lab: &Lab| init(lab, &[], &[("core.autocrlf", v)], &FILES);
    let (t, i, f) = (crlf("true"), crlf("input"), crlf("false"));
    let crlf_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\r\nmixed\n");
        h::put(clone, "c.txt", "lf\n");
    };
    let eol = |lab: &Lab| {
        init(
            lab,
            &[],
            &[("core.eol", "crlf")],
            &[("a.txt", b"one\n"), (".gitattributes", b"* text=auto\n")],
        );
    };
    let up = |lab: &Lab| {
        init(
            lab,
            &[],
            &[("filter.up.clean", "cat"), ("filter.up.smudge", "cat")],
            &[
                ("a.txt", b"one\n"),
                ("x.up", b"up\n"),
                (".gitattributes", b"*.up filter=up\n"),
            ],
        );
    };
    let up_work = |_: &Lab, clone: &Path| {
        h::put(clone, "x.up", "changed\n");
        h::put(clone, "a.txt", "changed\n");
    };
    let lfs = |lab: &Lab| {
        init(
            lab,
            &[],
            &[],
            &[
                ("a.txt", b"one\n"),
                ("x.bin", b"bin\n"),
                (
                    ".gitattributes",
                    b"*.bin filter=lfs diff=lfs merge=lfs -text\n",
                ),
            ],
        );
    };
    let lfs_work = |_: &Lab, clone: &Path| {
        h::put(clone, "x.bin", "changed\n");
    };
    let hooks_in = |lab: &Lab| init(lab, &[], &[("core.hooksPath", "hooks")], &FILES);
    let hooks_out = |lab: &Lab| {
        let out = format!("{}/outside-hooks", base(lab));
        init(lab, &[], &[("core.hooksPath", out.as_str())], &FILES);
    };
    let hooks_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "hooks/pre-commit", "#!/bin/sh\n");
    };
    let attrs = |lab: &Lab| {
        std::fs::write(lab.base().join("g-attrs"), "*.dat binary\n").expect("attrs");
        std::fs::write(lab.base().join("g-ignore"), "*.log\n").expect("ignore");
        plain(lab);
    };
    let attrs_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "x.log", "log\n");
        h::put(clone, "y.dat", "dat\n");
    };
    let tilde = |lab: &Lab| {
        let home = lab.base().join("same-home");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::write(home.join("attrs"), "*.txt text\n").expect("attrs");
        init(
            lab,
            &[],
            &[
                ("core.attributesFile", "~/attrs"),
                ("user.name", "~bob"),
                ("user.email", "bob@example.test"),
            ],
            &FILES,
        );
    };
    let near = |lab: &Lab| {
        init(
            lab,
            &[],
            &[
                ("diff.x.textconv", "cat"),
                ("core.autocrlfx", "true"),
                ("xfilter.y.clean", "cat"),
                ("remote.o.partialclonefilter", "blob:none"),
            ],
            &FILES,
        );
    };
    let sha256 = |lab: &Lab| init(lab, &["--object-format=sha256"], &[], &FILES);
    let global_identity = "[user]\n\tname = Global User\n\temail = global@example.test\n";
    let global_files =
        "[core]\n\tattributesFile = <BASE>/g-attrs\n\texcludesFile = <BASE>/g-ignore\n";
    let global_hooks = "[core]\n\thooksPath = <BASE>/global-hooks\n";
    let rows = vec![
        Case::new("22a-identity-repo", &identity_repo, &edit),
        Case {
            global: global_identity,
            ..Case::new("22b-identity-global", &none, &edit)
        },
        Case::new("22c-identity-none", &none, &edit),
        Case::new("22d-autocrlf-true", &t, &crlf_work),
        Case::new("22d-autocrlf-input", &i, &crlf_work),
        Case::new("22d-autocrlf-false", &f, &crlf_work),
        Case::new("22e-eol-crlf", &eol, &crlf_work),
        Case::new("22f-filter-up", &up, &up_work),
        Case::new("22g-lfs", &lfs, &lfs_work),
        Case::new("22h-hooks-inside", &hooks_in, &hooks_work),
        Case::new("22h-hooks-outside", &hooks_out, &hooks_work),
        Case {
            global: global_files,
            global_excludes: false,
            ..Case::new("22i-global-files-no-excludes", &attrs, &attrs_work)
        },
        Case {
            global: global_files,
            ..Case::new("22i-global-files-excludes", &attrs, &attrs_work)
        },
        Case::new("22j-tilde", &tilde, &edit),
        Case::new("22k-near-keys", &near, &edit),
        Case {
            global: global_hooks,
            ..Case::new("22l-hooks-global-and-repo", &hooks_in, &hooks_work)
        },
        Case::new("22m-sha256", &sha256, &edit),
    ];
    for case in &rows {
        let r = check(case);
        if !["22k-near-keys"].contains(&case.name) {
            one_config_read(&r, case.name);
        }
        if case.name == "22j-tilde" {
            let author = r.digest["shape"]["author"].as_str().unwrap_or("");
            assert!(author.starts_with("~bob <"), "22j: authored {author:?}");
        }
    }
}

/// Every call to `sub` with `arg` failing with `exit` and not run.
fn fail_all(sub: &str, arg: &str, exit: u8) -> Value {
    let hooks: Vec<Value> = (1..=60)
        .map(|n| json!({ "sub": sub, "arg": arg, "real": false, "exit": exit, "nth": n }))
        .collect();
    json!({ "hooks": hooks })
}

/// T-PERF-23: the config reads failing (exit 128) or finding nothing (exit 1), on every call alike.
#[test]
fn perf23_config_read_fails() {
    let build = |lab: &Lab| {
        init(
            lab,
            &[],
            &[
                ("user.name", "Repo User"),
                ("user.email", "repo@example.test"),
                ("core.autocrlf", "true"),
                ("core.hooksPath", "hooks"),
            ],
            &FILES,
        );
    };
    // Exit 1 means no key matched, so this row holds no path key that a separate `--path --get` would still find.
    let no_path_keys = |lab: &Lab| {
        init(
            lab,
            &[],
            &[
                ("user.name", "Repo User"),
                ("user.email", "repo@example.test"),
                ("core.autocrlf", "true"),
            ],
            &FILES,
        );
    };
    let work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "hooks/x", "x\n");
    };
    for case in [
        Case {
            spy: fail_all("config", "--get-regexp", 128),
            ..Case::new("23a-regexp-128", &build, &work)
        },
        Case {
            spy: fail_all("config", "--get-regexp", 1),
            ..Case::new("23b-regexp-1", &no_path_keys, &work)
        },
        Case {
            spy: fail_all("config", "--path", 128),
            ..Case::new("23c-path-128", &build, &work)
        },
    ] {
        check(&case);
    }
}

/// T-PERF-24: one rev-parse names the object format and the base.
#[test]
fn perf24_object_format_and_base() {
    println!("perf24: {}", h::git_exe().display());
    let born = plain;
    let empty = |lab: &Lab| {
        lab.hg(&lab.repo, &["init", "-q"]);
    };
    let unborn = |lab: &Lab| {
        plain(lab);
        lab.hg(&lab.repo, &["symbolic-ref", "HEAD", "refs/heads/none"]);
    };
    let sha256 = |lab: &Lab| init(lab, &["--object-format=sha256"], &[], &FILES);
    let bare = |lab: &Lab| {
        lab.hg(&lab.repo, &["init", "-q", "--bare"]);
    };
    for (name, build, calls) in [
        ("24-born", &born as &dyn Fn(&Lab), 1),
        ("24-empty", &empty, 2),
        ("24-unborn-with-branches", &unborn, 2),
        ("24-sha256", &sha256, 1),
        ("24-bare", &bare, 0),
    ] {
        let r = check(&Case::new(name, build, &edit));
        let prepare = &r.calls["prepare"];
        let formats = count(prepare, "rev-parse", &["--show-object-format"]);
        println!("perf24 {name}: {formats} --show-object-format call(s)");
        if !recording() {
            assert_eq!(formats, calls, "{name}: {prepare:#?}");
            assert_eq!(
                count(
                    prepare,
                    "rev-parse",
                    &["--show-object-format", "HEAD^{commit}"]
                ),
                formats,
                "{name}"
            );
        }
    }
    let lab = Lab::new("same-24-inside-git");
    plain(&lab);
    let spy = hermetic_spy(&lab, "", &json!({}));
    let env = env_for(&lab, &spy, true);
    let folder = lab.repo.join(".git");
    let chat = lab.chat_on(&folder);
    let out = workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &folder,
        0,
        &CancelToken::new(),
        &mut |_| {},
    );
    let Prepared::Done(rec) = out else {
        panic!("24 inside .git: cancelled");
    };
    let scrub = Scrub::new(&lab, &chat);
    same(
        "24-inside-git",
        &scrub.value(serde_json::to_value(&*rec).expect("record")),
    );
}

fn links_work() -> bool {
    let dir = std::env::temp_dir().join(format!("svapna-perf-link-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let ok = h::symlink_file(&dir.join("l"), &dir.join("t"));
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

/// T-PERF-25: the commit's diff is shared with the link check; reverts still compare again.
#[test]
fn perf25_shared_diff() {
    let build = |lab: &Lab| {
        init(
            lab,
            &[],
            &[],
            &[("a.txt", b"one\n"), ("b.txt", b"b\n"), ("c.txt", b"c\n")],
        );
    };
    let kinds = |_: &Lab, clone: &Path| {
        h::put(clone, "n.txt", "new\n");
        std::fs::remove_file(clone.join("b.txt")).expect("delete");
        h::put(clone, "a.txt", "changed\n");
        std::fs::remove_file(clone.join("c.txt")).expect("c");
        h::put(clone, "c.txt/inner.txt", "inner\n");
    };
    let gitlink = |lab: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        let sub = clone.join("sub");
        h::put(&sub, "s.txt", "s\n");
        lab.hg(&sub, &["init", "-q"]);
        lab.hg(&sub, &["add", "-A"]);
        lab.hg(&sub, &["commit", "-q", "-m", "s"]);
    };
    let same_bytes = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "a.txt", "one\n");
    };
    let mut rows = vec![
        (Case::new("25a-kinds", &build, &kinds), Some(1)),
        (Case::new("25b-gitlink", &build, &gitlink), Some(1)),
        (Case::new("25d-no-net-change", &build, &same_bytes), Some(1)),
    ];
    let link = |_: &Lab, clone: &Path| {
        assert!(h::symlink_file(&clone.join("l.txt"), Path::new("a.txt")));
    };
    let link_and_change = |_: &Lab, clone: &Path| {
        h::put(clone, "b.txt", "changed\n");
        assert!(h::symlink_file(&clone.join("l.txt"), Path::new("a.txt")));
    };
    let type_change = |_: &Lab, clone: &Path| {
        std::fs::remove_file(clone.join("c.txt")).expect("c");
        assert!(h::symlink_file(&clone.join("c.txt"), Path::new("a.txt")));
    };
    if links_work() {
        rows.push((Case::new("25b-link", &build, &link), Some(1)));
        rows.push((
            Case::new("25c-link-and-change", &build, &link_and_change),
            Some(1),
        ));
        rows.push((Case::new("25e-type-change", &build, &type_change), Some(1)));
    } else {
        h::skip("T-PERF-25 link rows", "symbolic links need Developer Mode");
    }
    for (case, diffs) in rows {
        let r = check(&case);
        if recording() {
            continue;
        }
        let commit = &r.calls["commit_task"];
        let raw = count(commit, "diff-tree", &["--raw", "--no-renames"]);
        let names = count(commit, "diff-tree", &["--name-status"]);
        let start_trees = count(commit, "rev-parse", &["^{tree}"]);
        println!(
            "perf25 {}: diff-tree --raw {raw}, --name-status {names}, start tree reads {start_trees}",
            case.name
        );
        assert_eq!(names, 0, "{}", case.name);
        assert!(start_trees <= 1, "{}: {commit:#?}", case.name);
        match diffs {
            Some(n) => assert_eq!(raw, n, "{}", case.name),
            None => assert!((1..=2).contains(&raw), "{}", case.name),
        }
    }
}

/// T-PERF-26: the staged files are hashed in one `hash-object --stdin-paths`.
#[test]
fn perf26_one_hash_object() {
    let crlf = |lab: &Lab| {
        init(
            lab,
            &[],
            &[("core.autocrlf", "true")],
            &[("a.txt", b"lf\n"), ("b.txt", b"crlf\r\n")],
        );
    };
    let crlf_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "lf changed\n");
        h::put(clone, "b.txt", "crlf changed\r\n");
    };
    let names = |lab: &Lab| {
        init(
            lab,
            &[],
            &[],
            &[
                ("dir with space/na\u{ef}ve \u{e9}.txt", b"one\n"),
                ("a.txt", b"a\n"),
            ],
        );
    };
    let names_work = |_: &Lab, clone: &Path| {
        h::put(clone, "dir with space/na\u{ef}ve \u{e9}.txt", "changed\n");
        h::put(clone, "new \u{fc}.txt", "new\n");
    };
    let fifty = |lab: &Lab| {
        let files: Vec<(String, Vec<u8>)> = (0..50)
            .map(|i| (format!("f/f{i:02}.txt"), format!("{i}\n").into_bytes()))
            .collect();
        let refs: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(p, b)| (p.as_str(), b.as_slice()))
            .collect();
        init(lab, &[], &[], &refs);
    };
    let fifty_work = |_: &Lab, clone: &Path| {
        for i in 0..50 {
            h::put(clone, &format!("f/f{i:02}.txt"), format!("changed {i}\n"));
        }
    };
    for case in [
        Case::new("26c-autocrlf", &crlf, &crlf_work),
        Case::new("26e-names", &names, &names_work),
        Case::new("26f-fifty", &fifty, &fifty_work),
    ] {
        let r = check(&case);
        if recording() {
            continue;
        }
        let bring = &r.calls["bring_back"];
        let batch: Vec<&Value> = bring
            .iter()
            .filter(|c| c["sub"] == "hash-object" && args(c).iter().any(|a| a == "--stdin-paths"))
            .collect();
        let staging = |c: &&&Value| {
            args(c)
                .windows(2)
                .any(|w| w[0] == "-C" && w[1].contains("staging"))
        };
        assert_eq!(batch.iter().filter(staging).count(), 1, "{}", case.name);
        assert_eq!(batch.len(), 2, "{}: one look, one write", case.name);
        let staged_one_by_one = bring
            .iter()
            .filter(|c| c["sub"] == "hash-object")
            .filter(|c| {
                let a = args(c);
                a.iter().any(|x| x.starts_with("--path="))
                    && a.iter()
                        .any(|x| x.starts_with("--work-tree=") && x.contains("staging"))
            })
            .count();
        assert_eq!(staged_one_by_one, 0, "{}", case.name);
    }
    h::skip(
        "T-PERF-26 a, b, d",
        "a and b are rows 22f and 22g; a path starting with a quote cannot exist on NTFS",
    );
}

/// One G4 row: `plant` damages the records after prepare, `op` runs; the digest is the outcome and the record.
fn g4_row(name: &str, plant: &dyn Fn(&Lab, &svapna_store::ChatId, Option<&str>), commit_op: bool) {
    let lab = Lab::new(&format!("same-{name}"));
    plain(&lab);
    let spy = hermetic_spy(&lab, "", &json!({}));
    let env = env_for(&lab, &spy, true);
    let chat = lab.chat();
    let Prepared::Done(rec) = workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    ) else {
        panic!("{name}: cancelled");
    };
    let start = rec.baseline_commit.clone();
    let clone = h::clone_of(&rec);
    h::put(&clone, "a.txt", "changed\n");
    plant(&lab, &chat, start.as_deref());
    let before = spy.calls().len();
    let outcome = if commit_op {
        match workspace::commit_task(&env, &lab.store, &chat, start.as_deref(), TASK, "x", None) {
            Ok(_) => json!("committed"),
            Err(e) => json!({ "error": e.to_string() }),
        }
    } else {
        outcome_value(&workspace::bring_back(
            &env,
            &lab.store,
            &chat,
            BringTrigger::Closed(TASK),
        ))
    };
    let calls = spy.calls()[before..].to_vec();
    let mut scrub = Scrub::new(&lab, &chat);
    if let Some(n) = clone.file_name() {
        scrub.id(&n.to_string_lossy(), "clone");
    }
    let record = serde_json::to_value(lab.record(&chat)).expect("record");
    same(
        name,
        &json!({ "outcome": scrub.value(outcome), "record": scrub.value(record) }),
    );
    if !recording() {
        assert_eq!(count(&calls, "cat-file", &["-e"]), 0, "{name}: {calls:#?}");
        assert_eq!(
            count(&calls, "cat-file", &["--batch-check"]),
            1,
            "{name}: {calls:#?}"
        );
    }
}

fn set_baseline(lab: &Lab, chat: &svapna_store::ChatId, id: &str) {
    let mut rec = lab.record(chat);
    rec.baseline_commit = Some(id.to_owned());
    lab.store.write_workspace(chat, &rec).expect("write record");
}

/// T-PERF-27: G4's commit check batched; the same commit is named.
#[test]
fn perf27_batched_commit_check() {
    g4_row(
        "27a-task-missing",
        &|lab, chat, start| finish(lab, chat, start, Some(FAKE_A), None),
        false,
    );
    g4_row(
        "27b-baseline-missing",
        &|lab, chat, _| set_baseline(lab, chat, FAKE_B),
        true,
    );
    g4_row(
        "27c-names-a-tree",
        &|lab, chat, start| {
            let tree = lab.hg(&lab.repo, &["rev-parse", "HEAD^{tree}"]);
            finish(lab, chat, start, Some(&tree), None);
        },
        false,
    );
    g4_row(
        "27d-two-missing",
        &|lab, chat, start| {
            set_baseline(lab, chat, FAKE_B);
            finish(lab, chat, start, Some(FAKE_A), None);
        },
        false,
    );
}

fn versions(calls: &[Value]) -> usize {
    calls
        .iter()
        .filter(|c| args(c).iter().any(|a| a == "--version"))
        .count()
}

fn first_is_version(calls: &[Value]) -> bool {
    calls
        .first()
        .is_some_and(|c| args(c).iter().any(|a| a == "--version"))
}

/// T-PERF-28: one `--version` per operation, read afresh each time.
#[test]
fn perf28_version_once_per_operation() {
    if recording() {
        return;
    }
    let lab = Lab::new("same-28");
    plain(&lab);
    let spy = hermetic_spy(&lab, "", &json!({}));
    let env = env_for(&lab, &spy, true);
    let chat = lab.chat();
    let mut at = 0;
    let mut slice = || {
        let all = spy.calls();
        let s = all[at..].to_vec();
        at = all.len();
        s
    };
    let Prepared::Done(rec) = workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    ) else {
        panic!("cancelled");
    };
    let clone = h::clone_of(&rec);
    let start = rec.baseline_commit.clone();
    let mut ops = vec![("prepare", slice())];
    h::put(&clone, "a.txt", "changed\n");
    let c = workspace::commit_task(&env, &lab.store, &chat, start.as_deref(), TASK, "x", None)
        .expect("commit");
    ops.push(("commit_task", slice()));
    h::put(&clone, "a.txt", "again\n");
    workspace::discard_task(&env, &lab.store, &chat, c.commit.as_deref(), None).expect("discard");
    ops.push(("discard_task", slice()));
    finish(
        &lab,
        &chat,
        start.as_deref(),
        c.commit.as_deref(),
        c.patch_id.as_deref(),
    );
    workspace::bring_back(&env, &lab.store, &chat, BringTrigger::Closed(TASK)).expect("bring back");
    ops.push(("bring_back", slice()));
    for (op, calls) in &ops {
        assert!(first_is_version(calls), "{op}: {:?}", calls.first());
        assert_eq!(versions(calls), 1, "{op}");
    }
    h::put(&clone, "a.txt", "second\n");
    let c2 = workspace::commit_task(
        &env,
        &lab.store,
        &chat,
        c.commit.as_deref(),
        TASK2,
        "y",
        None,
    )
    .expect("second commit");
    for record in [
        json!({ "type": "task", "taskId": TASK2, "startCommit": c.commit }),
        json!({ "type": "finished", "taskId": TASK2, "closedAs": "done", "by": "user", "startCommit": c.commit, "commit": c2.commit, "patchId": c2.patch_id }),
    ] {
        lab.store
            .append_task(&chat, record.as_object().expect("object"))
            .expect("append task");
    }
    let _ = slice();

    spy.set(&json!({ "version": "git version 2.44.0" }));
    let chat2 = lab.chat();
    let Prepared::Done(rec2) = workspace::prepare(
        &env,
        &lab.store,
        &chat2,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    ) else {
        panic!("cancelled");
    };
    let calls = slice();
    assert_ne!(rec2.state, WorkspaceState::Ready, "prepared with git 2.44");
    assert_eq!(
        calls.len(),
        1,
        "prepare ran git after --version: {calls:#?}"
    );
    let b = workspace::bring_back(&env, &lab.store, &chat, BringTrigger::Click);
    let calls = slice();
    assert!(b.is_err(), "brought back with git 2.44: {b:?}");
    assert_eq!(
        calls.len(),
        1,
        "bring_back ran git after --version: {calls:#?}"
    );
    assert_eq!(
        lab.record(&chat).state,
        WorkspaceState::Ready,
        "damaged by an old git"
    );
    h::put(&clone, "a.txt", "third\n");
    assert!(
        workspace::commit_task(
            &env,
            &lab.store,
            &chat,
            c2.commit.as_deref(),
            TASK,
            "x",
            None
        )
        .is_err()
    );
    assert!(workspace::discard_task(&env, &lab.store, &chat, c2.commit.as_deref(), None).is_err());
    assert_eq!(
        lab.record(&chat).state,
        WorkspaceState::Ready,
        "damaged by an old git"
    );
}

/// T-PERF-29: git calls per small close, by the spy and by the timing lines.
#[test]
fn perf29_calls_per_close() {
    let untracked = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "new.txt", "new\n");
    };
    for (case, commit_want) in [
        (Case::new("29-small-close", &plain, &edit), 18),
        (
            Case::new("29-small-close-untracked", &plain, &untracked),
            20,
        ),
    ] {
        let r = check(&case);
        let n = |op: &str| r.calls.get(op).map_or(0, Vec::len);
        println!(
            "perf29 {}: prepare {}, commit_task {}, bring_back {}, close {}; timing lines {:?}",
            case.name,
            n("prepare"),
            n("commit_task"),
            n("bring_back"),
            n("commit_task") + n("bring_back"),
            r.git_calls
        );
        for (op, calls) in &r.calls {
            assert_eq!(
                r.git_calls.get(*op).copied(),
                u64::try_from(calls.len()).ok(),
                "{}: {op}",
                case.name
            );
        }
        if recording() {
            continue;
        }
        assert_eq!(
            count(&r.calls["prepare"], "for-each-ref", &[]),
            1,
            "{}",
            case.name
        );
        assert_eq!(
            n("commit_task"),
            commit_want,
            "{}: {:#?}",
            case.name,
            r.calls["commit_task"]
        );
        assert_eq!(
            n("bring_back"),
            17,
            "{}: {:#?}",
            case.name,
            r.calls["bring_back"]
        );
        assert!(n("commit_task") + n("bring_back") <= 40, "{}", case.name);
    }
}
