//! Z7.7 and the whole PR: checkout workers, and PR 2's digests through a layout (T-PERF-131 to 134).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::Prepared;
use svapna_protocol::WorkspaceState;

use super::super::h::{self, Lab, Spy};
use super::super::{Case, hermetic_spy, run_with, same};
use super::{
    Entry, INNER, Layout, Z, commit_all, count, entry, exact, forward, gold, import, many, names,
    recording, wait_until,
};

const OPTION: &str = "checkout.workers=4";

/// Sends git's own trace of every call to a new file.
fn trace_to(z: &Z, name: &str) -> PathBuf {
    let file = z.lab.base().join(name);
    z.git
        .set_env("GIT_TRACE2_EVENT", &file.display().to_string());
    file
}

fn trace_lines(file: &Path) -> Vec<String> {
    let bytes = std::fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    text.lines().map(str::to_owned).collect()
}

/// The checkout workers git started, by its trace.
fn workers(file: &Path) -> usize {
    trace_lines(file)
        .iter()
        .filter(|l| l.contains("\"event\":\"start\"") && l.contains("checkout--worker"))
        .count()
}

/// Every process id in the trace's session ids.
fn traced_pids(file: &Path) -> BTreeSet<u32> {
    trace_lines(file)
        .iter()
        .flat_map(|line| line.split("-P").skip(1))
        .filter_map(|part| part.get(..8))
        .filter_map(|hex| u32::from_str_radix(hex, 16).ok())
        .collect()
}

/// Every file's attributes, folders and links included.
fn attributes(dir: &Path) -> Vec<(String, u32)> {
    let kept = h::snap(dir).into_iter();
    kept.filter(|(path, _)| !path.starts_with(".git"))
        .map(|(path, row)| (path, row.attributes))
        .collect()
}

/// 150 files with LF, CRLF and mixed line endings.
fn endings() -> Vec<Entry> {
    (0..150)
        .map(|i| {
            let text = match i % 3 {
                0 => format!("one {i}\ntwo\n"),
                1 => format!("one {i}\r\ntwo\r\n"),
                _ => format!("one {i}\r\ntwo\n"),
            };
            entry(format!("d{}/f{i:03}.txt", i % 5), text)
        })
        .collect()
}

/// `many` with attributes, an empty file, a binary one, an executable and a link entry, an accented name and a long path.
fn odd() -> Vec<Entry> {
    let long = format!(
        "{}/{}/{}/deep.txt",
        "l".repeat(90),
        "m".repeat(90),
        "n".repeat(90)
    );
    let mut entries = many();
    entries.extend([
        entry(".gitattributes", "* text=auto eol=crlf\n"),
        entry("empty.txt", ""),
        entry("binary.dat", vec![0_u8, 159, 146, 10, 13, 10, 0]),
        (
            "100755",
            "run.sh".to_owned(),
            b"#!/bin/sh\necho run\n".to_vec(),
        ),
        ("120000", "link".to_owned(), b"empty.txt".to_vec()),
        entry("dir \u{e9}/na\u{ef}ve.txt", "accents\n"),
        entry(long, "deep\n"),
    ]);
    entries
}

/// T-PERF-131: a copy written by four workers equals one written by one.
#[test]
fn z7_new_131_four_equal_one() {
    let sha1: [&str; 0] = [];
    let sha256 = ["--object-format=sha256"];
    let plain_files = [("core.symlinks", "false"), ("core.longpaths", "true")];
    for (name, init, config, entries) in [
        (
            "a-crlf",
            &sha1[..],
            &[("core.autocrlf", "true")][..],
            endings(),
        ),
        (
            "b-sha256",
            &sha256[..],
            &[("core.autocrlf", "false")][..],
            many(),
        ),
        ("c-odd", &sha1[..], &plain_files[..], odd()),
    ] {
        let z = Z::new("131");
        import(&z.lab, init, config, &entries);

        let trace = trace_to(&z, "four.json");
        let (four_chat, four_rec, four) = z.ready();
        assert_eq!(workers(&trace), 4, "{name}: the workers of the first copy");

        let trace = trace_to(&z, "one.json");
        z.git
            .set(&json!({ "replace": [OPTION, "checkout.workers=1"] }));
        let (one_chat, one_rec, one) = z.ready();
        assert_eq!(workers(&trace), 0, "{name}: the workers of the second copy");

        let files = gold::tree(&four);
        assert_eq!(files.len(), entries.len(), "{name}: the files of the copy");
        assert_eq!(files, gold::tree(&one), "{name}: the files");
        assert_eq!(
            files,
            gold::tree(&z.lab.repo),
            "{name}: the checkout's files"
        );
        assert_eq!(attributes(&four), attributes(&one), "{name}: attributes");
        let four = z.out(&four_chat, &four_rec);
        assert_eq!(four, z.out(&one_chat, &one_rec), "{name}");
        assert_eq!(four["clone"]["status"], json!([]), "{name}: status");
    }
}

/// ORACLE: the test's own checkout of the same commit with the copy's config and one worker.
fn one_worker(lab: &Lab, clone: &Path, init: &[&str]) -> PathBuf {
    let dir = lab.base().join("oracle");
    let text = dir.display().to_string();
    let mut a = vec!["init", "-q", "--template="];
    a.extend_from_slice(init);
    a.push(&text);
    lab.hg(lab.base(), &a);
    let config = clone.join(".git").join("config");
    std::fs::copy(config, dir.join(".git").join("config")).expect("the copy's config");
    let from = forward(&lab.repo);
    let fetch = ["fetch", "-q", "--no-tags", &from, "+HEAD:refs/heads/copy"];
    lab.hg(&dir, &fetch);
    lab.hg(&dir, &["symbolic-ref", "HEAD", "refs/heads/copy"]);
    let checkout = [
        "-c",
        "checkout.workers=1",
        "read-tree",
        "--reset",
        "-u",
        "HEAD",
    ];
    lab.hg(&dir, &checkout);
    dir
}

/// Whether the lab's volume takes the two names for one file.
fn folds(lab: &Lab, one: &str, other: &str) -> bool {
    let dir = lab.base().join("folds");
    h::put(&dir, one, "x\n");
    dir.join(other).exists()
}

/// Files whose content is their own path, so the winner of a pair can be told.
fn named(paths: &[&str]) -> Vec<Entry> {
    paths
        .iter()
        .map(|path| entry(*path, format!("{path}\n")))
        .collect()
}

/// 200 files in one folder, twelve of them twins of twelve others.
fn many_twins() -> Vec<Entry> {
    (0..188)
        .map(|i| format!("d/file{i:03}.txt"))
        .chain((0..12).map(|i| format!("d/FILE{:03}.txt", i * 15)))
        .map(|path| entry(path.clone(), format!("{path}\n")))
        .collect()
}

/// T-PERF-132: with paths that differ only by case there are no workers, and the same twin wins as with one worker.
#[test]
fn z7_new_132_case_twins() {
    let accents = ["\u{c9}.txt", "\u{e9}.txt", "\u{416}", "\u{436}"];
    let probe = Lab::new("z7-132-folds");
    let folded = folds(&probe, accents[0], accents[1]) && folds(&probe, accents[2], accents[3]);
    let sha256 = "--object-format=sha256";
    let mut rows = vec![
        ("a-twelve-pairs", None, many_twins(), true),
        ("b-folders", None, named(&["Dir/x", "dir/x"]), true),
        ("c-folder-and-file", None, named(&["A/b", "a/B"]), true),
        ("d-three", None, named(&["n.txt", "N.txt", "N.TXT"]), true),
        ("f-folders-only", None, named(&["Dir/x", "dir/y"]), false),
        ("g-no-pair", None, named(&["a/x", "b/X"]), false),
        ("h-sha256", Some(sha256), named(&["x.txt", "X.txt"]), true),
        ("i-file-a-folder-A", None, named(&["a", "A/b"]), true),
        ("i-file-A-folder-a", None, named(&["A", "a/b"]), true),
        ("i-deeper", None, named(&["d/a", "D/A/b", "z"]), true),
    ];
    if folded {
        rows.push(("e-accents", None, named(&accents), true));
    } else {
        h::skip("T-PERF-132 e", "this volume does not fold accented letters");
    }
    for (name, format, entries, twins) in rows {
        let init: Vec<&str> = format.into_iter().collect();
        let z = Z::new("132");
        import(&z.lab, &init, &[], &entries);
        let paths: Vec<u8> = entries
            .iter()
            .flat_map(|(_, path, _)| format!("{path}\0").into_bytes())
            .collect();
        let mark = ["update-index", "--assume-unchanged", "-z", "--stdin"];
        z.lab.hg_stdin(&z.lab.repo, &mark, &paths);

        let (_, rec, clone) = z.ready();
        let calls = z.git.calls();
        assert_eq!(calls.len(), 17, "{name}: {calls:#?}");
        assert_eq!(exact(&calls, "read-tree", "-u"), 1, "{name}");
        let with_option = count(&calls, "read-tree", &["checkout.workers"]);
        assert_eq!(with_option, usize::from(!twins), "{name}: {calls:#?}");
        assert_eq!(rec.baseline_commit, rec.base_commit, "{name}");
        let want = one_worker(&z.lab, &clone, &init);
        assert_eq!(gold::tree(&clone), gold::tree(&want), "{name}");
        let index = |dir: &Path| z.lab.hg_raw(dir, &["ls-files", "-s"]);
        assert_eq!(index(&clone), index(&want), "{name}: the index");
    }
}

/// The process ids of every running `git.exe`.
fn running_gits() -> BTreeSet<u32> {
    let out = Command::new(r"C:\Windows\System32\tasklist.exe")
        .args(["/FI", "IMAGENAME eq git.exe", "/NH", "/FO", "CSV"])
        .output()
        .expect("tasklist");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split("\",\"").nth(1)?.parse().ok())
        .collect()
}

fn all_gone(pids: &BTreeSet<u32>, name: &str) {
    assert!(!pids.is_empty(), "{name}: no process id was seen");
    let gone = wait_until(|| running_gits().is_disjoint(pids));
    assert!(gone, "{name}: a git of the copy still runs");
}

/// Prepares while another thread waits for `started`, then cancels; the copy must end as cancelled with nothing left.
fn cancelled_when(
    z: &Z,
    name: &str,
    started: impl Fn() -> bool + Send + 'static,
) -> svapna_store::ChatId {
    let chat = z.lab.chat();
    let cancel = Arc::new(CancelToken::new());
    let canceller = {
        let cancel = Arc::clone(&cancel);
        std::thread::spawn(move || {
            let seen = wait_until(started);
            cancel.cancel();
            seen
        })
    };
    let ended = z.attempt(&chat, &z.lab.repo, &cancel);
    assert!(canceller.join().expect("canceller"), "{name}: no checkout");
    assert!(matches!(ended, Prepared::Cancelled), "{name}: {ended:?}");
    z.no_clone(name);
    chat
}

/// The same chat, asked again with nothing in the way, gets every file.
fn ready_again(z: &Z, chat: &svapna_store::ChatId, name: &str) {
    z.git.set(&json!({ "hang": null, "hooks": [] }));
    let rec = z.prepare(chat, &z.lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{name}: {rec:?}");
    let files = gold::tree(&h::clone_of(&rec));
    assert_eq!(files, gold::tree(&z.lab.repo), "{name}: the files");
}

/// T-PERF-133 a: a cancel while the checkout call hangs ends the call and its child.
#[test]
fn z7_any_133_cancel_a_hung_checkout() {
    let z = Z::new("133a");
    import(&z.lab, &[], &[], &many());
    z.git.set(&json!({ "hang": "read-tree" }));
    let marks = ["cmd", INNER].map(|name| z.git.folder(name).join("grandchild.pid"));
    let written = marks.clone();
    let read = |file: &PathBuf| -> Option<u32> {
        let text = std::fs::read_to_string(file).ok()?;
        text.trim().parse().ok()
    };
    let started = move || written.iter().any(|f| read(f).is_some());
    let chat = cancelled_when(&z, "a", started);
    let mut pids: BTreeSet<u32> = marks.iter().filter_map(read).collect();
    assert_eq!(pids.len(), 1, "a: the child of the hung git");
    let calls = z.git.calls();
    let hung = calls.iter().filter(|c| c["sub"] == "read-tree");
    pids.extend(hung.filter_map(|c| c["pid"].as_u64().and_then(|p| u32::try_from(p).ok())));
    assert_eq!(pids.len(), 2, "a: the hung git and its child");
    all_gone(&pids, "a");
    ready_again(&z, &chat, "a");
}

/// T-PERF-133 b: a cancel while the workers write files ends every one of them.
#[test]
fn z7_new_133_cancel_the_workers() {
    let z = Z::new("133b");
    let entries: Vec<Entry> = (0..1500)
        .map(|i| entry(format!("d{:02}/f{i:04}.txt", i % 30), format!("one {i}\n")))
        .collect();
    import(&z.lab, &[], &[], &entries);
    let trace = trace_to(&z, "cancelled.json");
    let watched = trace.clone();
    let chat = cancelled_when(&z, "b", move || workers(&watched) > 0);
    all_gone(&traced_pids(&trace), "b");
    let _ = trace_to(&z, "after.json");
    ready_again(&z, &chat, "b");
}

/// T-PERF-133 c: a checkout that fails is a failed attempt with no folder left.
#[test]
fn z7_any_133_failed_checkout() {
    let z = Z::new("133c");
    import(&z.lab, &[], &[], &many());
    let fails = json!({ "sub": "read-tree", "arg": "-u", "real": false, "exit": 128 });
    z.git.hooks(&json!([fails]));
    let chat = z.lab.chat();
    let rec = z.prepare(&chat, &z.lab.repo);
    assert_eq!(rec.state, WorkspaceState::Failed, "c: {rec:?}");
    assert_eq!(rec.attempts, 1, "c");
    z.no_clone("c");
    ready_again(&z, &chat, "c");
}

/// PR 2's hermetic git, but as a layout, so the change runs its rows through the inner git.
fn layout_spy(lab: &Lab, global: &str, extra: &Value) -> Spy {
    let bare = hermetic_spy(lab, global, extra);
    let config = h::read(&bare.dir.join("spy.json"));
    let config: Value = serde_json::from_slice(&config).expect("spy config");
    Layout::new(lab, &[INNER], &config["env"]).as_spy()
}

/// `git init`, local config, the files and one commit, as PR 2's rows make them.
fn pr2_repo(lab: &Lab, init: &[&str], config: &[(&str, &str)], files: &[(&str, &[u8])]) {
    let mut a = vec!["init", "-q"];
    a.extend_from_slice(init);
    lab.hg(&lab.repo, &a);
    for (key, value) in config {
        lab.hg(&lab.repo, &["config", key, value]);
    }
    for (path, bytes) in files {
        lab.put(path, bytes);
    }
    commit_all(lab, &lab.repo, "base");
}

/// T-PERF-134: ten of PR 2's rows through a layout still give PR 2's recorded digests.
#[test]
fn z7_any_134_digests_of_pr_2() {
    if recording() {
        return;
    }
    let two: [(&str, &[u8]); 2] = [("a.txt", b"one\n"), ("src/b.txt", b"two\n")];
    let edit = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
    };
    let identity = |lab: &Lab| {
        let config = [
            ("user.name", "Repo User"),
            ("user.email", "repo@example.test"),
        ];
        pr2_repo(lab, &[], &config, &two);
    };
    let endings = |value: &'static str| {
        move |lab: &Lab| pr2_repo(lab, &[], &[("core.autocrlf", value)], &two)
    };
    let (on, input, off) = (endings("true"), endings("input"), endings("false"));
    let endings_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\r\nmixed\n");
        h::put(clone, "c.txt", "lf\n");
    };
    let filter = |lab: &Lab| {
        let config = [("filter.up.clean", "cat"), ("filter.up.smudge", "cat")];
        let files: [(&str, &[u8]); 3] = [
            ("a.txt", b"one\n"),
            ("x.up", b"up\n"),
            (".gitattributes", b"*.up filter=up\n"),
        ];
        pr2_repo(lab, &[], &config, &files);
    };
    let filter_work = |_: &Lab, clone: &Path| {
        h::put(clone, "x.up", "changed\n");
        h::put(clone, "a.txt", "changed\n");
    };
    let global_files = |lab: &Lab| {
        std::fs::write(lab.base().join("g-attrs"), "*.dat binary\n").expect("attributes");
        std::fs::write(lab.base().join("g-ignore"), "*.log\n").expect("ignores");
        pr2_repo(lab, &[], &[], &two);
    };
    let global_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        h::put(clone, "x.log", "log\n");
        h::put(clone, "y.dat", "dat\n");
    };
    let tilde = |lab: &Lab| {
        let home = lab.base().join("same-home");
        std::fs::create_dir_all(&home).expect("home");
        std::fs::write(home.join("attrs"), "*.txt text\n").expect("attributes");
        let config = [
            ("core.attributesFile", "~/attrs"),
            ("user.name", "~bob"),
            ("user.email", "bob@example.test"),
        ];
        pr2_repo(lab, &[], &config, &two);
    };
    let sha256 = |lab: &Lab| pr2_repo(lab, &["--object-format=sha256"], &[], &two);
    let three = |lab: &Lab| {
        let files: [(&str, &[u8]); 3] = [("a.txt", b"one\n"), ("b.txt", b"b\n"), ("c.txt", b"c\n")];
        pr2_repo(lab, &[], &[], &files);
    };
    let kinds = |_: &Lab, clone: &Path| {
        h::put(clone, "n.txt", "new\n");
        std::fs::remove_file(clone.join("b.txt")).expect("delete");
        h::put(clone, "a.txt", "changed\n");
        std::fs::remove_file(clone.join("c.txt")).expect("delete");
        h::put(clone, "c.txt/inner.txt", "inner\n");
    };
    let gitlink = |lab: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "changed\n");
        let sub = clone.join("sub");
        h::put(&sub, "s.txt", "s\n");
        lab.hg(&sub, &["init", "-q"]);
        commit_all(lab, &sub, "s");
    };
    let mixed = |lab: &Lab| {
        let files: [(&str, &[u8]); 2] = [("a.txt", b"lf\n"), ("b.txt", b"crlf\r\n")];
        pr2_repo(lab, &[], &[("core.autocrlf", "true")], &files);
    };
    let mixed_work = |_: &Lab, clone: &Path| {
        h::put(clone, "a.txt", "lf changed\n");
        h::put(clone, "b.txt", "crlf changed\r\n");
    };
    let accents = |lab: &Lab| {
        let files: [(&str, &[u8]); 2] = [
            ("dir with space/na\u{ef}ve \u{e9}.txt", b"one\n"),
            ("a.txt", b"a\n"),
        ];
        pr2_repo(lab, &[], &[], &files);
    };
    let accents_work = |_: &Lab, clone: &Path| {
        h::put(clone, "dir with space/na\u{ef}ve \u{e9}.txt", "changed\n");
        h::put(clone, "new \u{fc}.txt", "new\n");
    };
    let global = "[core]\n\tattributesFile = <BASE>/g-attrs\n\texcludesFile = <BASE>/g-ignore\n";
    for case in [
        Case::new("22a-identity-repo", &identity, &edit),
        Case::new("22d-autocrlf-true", &on, &endings_work),
        Case::new("22d-autocrlf-input", &input, &endings_work),
        Case::new("22d-autocrlf-false", &off, &endings_work),
        Case::new("22f-filter-up", &filter, &filter_work),
        Case {
            global,
            global_excludes: false,
            ..Case::new("22i-global-files-no-excludes", &global_files, &global_work)
        },
        Case {
            global,
            ..Case::new("22i-global-files-excludes", &global_files, &global_work)
        },
        Case::new("22j-tilde", &tilde, &edit),
        Case::new("22m-sha256", &sha256, &edit),
        Case::new("25a-kinds", &three, &kinds),
        Case::new("25b-gitlink", &three, &gitlink),
        Case::new("26c-autocrlf", &mixed, &mixed_work),
        Case::new("26e-names", &accents, &accents_work),
    ] {
        let r = run_with(&case, &layout_spy);
        for (op, calls) in &r.calls {
            let by = names(calls);
            assert_eq!(by.len(), 1, "{} {op}: two gits: {by:?}", case.name);
        }
        same(case.name, &r.digest);
    }
}
