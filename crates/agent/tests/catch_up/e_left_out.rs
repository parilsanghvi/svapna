//! What never enters the copy and what leaves it: T-CU-26 to 30.

use serde_json::{Value, json};
use svapna_agent::workspace::CatchUpLimits;

use crate::a_when::{merge_over, merging};
use crate::c::*;
use crate::h::junction;
use crate::local::junk;

/// The user's files hold `mark`, and `src/a.txt` is edited too: TAKEN with `want`, and the mark nowhere.
fn hidden(w: &W, on: &str, mark: &str, want: &Want<'_>) -> String {
    put(&w.lab.repo, "src/a.txt", "u\n");
    let out = w.out_snap();
    let base = w.taken(&w.catch(), Some(on), want);
    w.no_leak(mark, "after the take");
    assert_eq!(w.out_snap(), out, "outside");
    base
}

const A: &[&str] = &["src/a.txt"];

/// T-CU-26 a: new secret files, one run with `.env` locked against reading.
#[test]
fn t26_a_new_secrets() {
    let (w, tip) = done1("cu26a");
    let mark = mark("secret");
    let names = [".env", ".ssh/config", "certs/Server.PEM"];
    for name in names {
        put(&w.lab.repo, name, format!("{mark}\n"));
    }
    let left = names.map(|n| (n, "secret"));
    let want = Want {
        changed: A,
        left: &left,
        ..Want::default()
    };
    let lock = lock_all(&w.co(".env"));
    put(&w.lab.repo, "src/a.txt", "u\n");
    let up = w
        .catch_raw(&w.lab.env, CatchUpLimits::default(), None)
        .expect("a catch-up");
    drop(lock);
    let base = w.taken(&up, Some(&tip), &want);
    w.no_leak(&mark, "locked");
    put(&w.lab.repo, "src/a.txt", "u again\n");
    w.taken(&w.catch(), Some(&base), &want);
    w.no_leak(&mark, "open");
}

/// T-CU-26 b: a secret file git tracks stays as the copy has it.
#[test]
fn t26_b_a_tracked_secret() {
    let w = world_with("cu26b", |lab| {
        lab.put(".npmrc", "old=1\n");
    });
    let tip = first_task(&w);
    assert!(w.in_copy(&tip, ".npmrc").is_some(), "the control");
    let mark = mark("token");
    put(&w.lab.repo, ".npmrc", format!("{mark}\n"));
    let want = Want {
        changed: A,
        left: &[(".npmrc", "secret")],
        ..Want::default()
    };
    let base = hidden(&w, &tip, &mark, &want);
    w.user(&["commit", "-q", "-am", "u"]);
    w.catches_nothing("committed, and nothing else changed");
    put(&w.lab.repo, "src/a.txt", "u again\n");
    w.taken(&w.catch(), Some(&base), &want);
    w.no_leak(&mark, "committed");
    assert_eq!(read(&w.clone.join(".npmrc")), b"old=1\n");
}

/// T-CU-26 c: a new symbolic link, and a link of git's that is a small file on disk.
#[test]
fn t26_c_links() {
    let (w, tip) = done1("cu26c");
    let mark = mark("outside");
    std::fs::write(w.out.join("victim.txt"), format!("{mark}\n")).expect("victim");
    let blob = w.lab.hg_stdin(
        &w.lab.repo,
        &["hash-object", "-w", "--stdin"],
        b"../outside/victim.txt",
    );
    let entry = format!("120000,{blob},small");
    w.user(&["update-index", "--add", "--cacheinfo", &entry]);
    put(&w.lab.repo, "small", "../outside/victim.txt");
    let mut left = Vec::new();
    if symlink_file(&w.co("ln"), &w.out.join("victim.txt")) {
        left.push(("ln", "link"));
    } else {
        skip("T-CU-26 c", "no symbolic links on this PC");
    }
    left.push(("small", "link"));
    let want = Want {
        changed: A,
        left: &left,
        ..Want::default()
    };
    hidden(&w, &tip, &mark, &want);
}

/// T-CU-26 d: a folder replaced by a junction is never entered, and what the copy has of it stays (Q14).
#[test]
fn t26_d_a_junction() {
    let (w, tip) = done1("cu26d");
    let mark = mark("outside");
    std::fs::write(w.out.join("sub/d.txt"), format!("{mark}\n")).expect("outside");
    rm(&w.co("sub/d.txt"));
    std::fs::remove_dir(w.co("sub")).expect("sub");
    junction(&w.co("sub"), &w.out.join("sub"));
    put(&w.lab.repo, "src/a.txt", "u\n");
    let lock = lock_all(&w.out.join("sub/d.txt"));
    let up = w.catch();
    drop(lock);
    let left = json!(up.events[0])["leftOut"].clone();
    let paths: Vec<&str> = left
        .as_array()
        .expect("a list")
        .iter()
        .map(|l| l["path"].as_str().expect("a path"))
        .collect();
    assert!(paths.contains(&"sub/d.txt"), "{left}");
    let known: Vec<(&str, &str)> = paths.iter().map(|p| (*p, "link")).collect();
    let want = Want {
        changed: A,
        left: &known,
        ..Want::default()
    };
    let base = w.taken(&up, Some(&tip), &want);
    assert!(w.in_copy(&base, "sub/d.txt").is_some());
    w.no_leak(&mark, "a junction");
    std::fs::remove_dir(w.co("sub")).expect("the junction itself");
}

/// T-CU-26 e: a folder with a repo of its own.
#[test]
fn t26_e_a_nested_repo() {
    let (w, tip) = done1("cu26e");
    let mark = mark("nested");
    let inner = w.co("inner");
    std::fs::create_dir(&inner).expect("inner");
    w.lab.hg(&inner, &["init", "-q"]);
    put(&inner, "in.txt", format!("{mark}\n"));
    let want = Want {
        changed: A,
        left: &[("inner", "nestedRepo")],
        ..Want::default()
    };
    hidden(&w, &tip, &mark, &want);
}

/// T-CU-26 f: files with a second hard link.
#[test]
fn t26_f_hard_links() {
    let (w, tip) = done1("cu26f");
    let mark = mark("linked");
    put(&w.lab.repo, "two.txt", format!("{mark} new\n"));
    put(&w.lab.repo, "src/b.txt", format!("{mark} edited\n"));
    for name in ["two.txt", "src/b.txt"] {
        let other = w.lab.base().join(name.replace('/', "-"));
        std::fs::hard_link(w.co(name), other).expect("a hard link");
    }
    let want = Want {
        changed: A,
        left: &[("src/b.txt", "hardLink"), ("two.txt", "hardLink")],
        ..Want::default()
    };
    hidden(&w, &tip, &mark, &want);
    assert_eq!(
        read(&w.clone.join("src/b.txt")),
        numbered("b", 10).as_bytes()
    );
}

/// T-CU-26 g: files that are only online.
#[test]
fn t26_g_online_only() {
    let (w, tip) = done1("cu26g");
    let mark = mark("cloud");
    put(&w.lab.repo, "cloud.txt", format!("{mark} new\n"));
    put(&w.lab.repo, "src/b.txt", format!("{mark} edited\n"));
    online_only(&w.co("cloud.txt"));
    online_only(&w.co("src/b.txt"));
    let want = Want {
        changed: A,
        left: &[("cloud.txt", "onlineOnly"), ("src/b.txt", "onlineOnly")],
        ..Want::default()
    };
    hidden(&w, &tip, &mark, &want);
}

/// T-CU-26 h: ignored files are neither taken nor named.
#[test]
fn t26_h_ignored() {
    let (w, tip) = done1("cu26h");
    let mark = mark("ignored");
    for name in ["build/x.o", "note.log", "edit.swp"] {
        put(&w.lab.repo, name, format!("{mark}\n"));
    }
    let want = Want {
        changed: A,
        ..Want::default()
    };
    hidden(&w, &tip, &mark, &want);
    let said = json!([w.tasks(), w.messages()]).to_string();
    assert!(!said.contains("x.o") && !said.contains("note.log"));
}

/// T-CU-26 i: when only left-out files changed nothing is stored, task after task (L12, Q5).
#[test]
fn t26_i_only_left_out() {
    let (w, _) = done1("cu26i");
    put(&w.lab.repo, ".env", "a=1\n");
    put(&w.lab.repo, "two.txt", "two\n");
    std::fs::hard_link(w.co("two.txt"), w.lab.base().join("two")).expect("a hard link");
    for n in 0..3 {
        w.catches_nothing(&format!("task {n}"));
    }
}

/// What leaves the copy, never read on its way: the file still in the folder holds the mark and can't be opened (L7).
fn gone(w: &W, tip: &str, path: &str, mark: &str) {
    put(&w.lab.repo, path, format!("{mark}\n"));
    put(&w.lab.repo, "src/a.txt", "u\n");
    let lock = lock_all(&w.co(path));
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let up = w.catch_raw(&env, CatchUpLimits::default(), None);
    let up = up.expect("a catch-up");
    drop(lock);
    let mut changed = vec![".gitignore", "src/a.txt"];
    changed.retain(|p| w.mine(p) != w.in_copy(tip, p));
    let want = Want {
        changed: &changed,
        deleted: &[path],
        ..Want::default()
    };
    w.taken(&up, Some(tip), &want);
    w.no_leak(mark, path);
    assert_eq!(read(&w.co(path)), format!("{mark}\n").as_bytes());
}

fn ignore(w: &W, line: &str) {
    put(
        &w.lab.repo,
        ".gitignore",
        format!("build/\n*.log\n{line}\n"),
    );
}

/// T-CU-27 a, d: a file that isn't in the folder any more, committed or not, a tracked secret too.
#[test]
fn t27_a_d_deleted() {
    let w = world_with("cu27a", |lab| {
        lab.put(".npmrc", "old=1\n");
    });
    let tip = first_task(&w);
    rm(&w.co("src/a.txt"));
    rm(&w.co(".npmrc"));
    let want = Want {
        deleted: &[".npmrc", "src/a.txt"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    w.user(&["commit", "-q", "-am", "u"]);
    w.catches_nothing("committed");
    w.user(&["rm", "-q", "src/b.txt"]);
    w.user(&["commit", "-q", "-m", "u"]);
    let want = Want {
        deleted: &["src/b.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);
}

/// T-CU-27 b, c, e: taken out of git and ignored now, a secret name, and a file svapna made.
fn t27_row(row: &str, path: &str, committed: bool) {
    let w = world_with(&format!("cu27{row}"), |lab| {
        lab.put(".npmrc", "old=1\n");
    });
    let tip = w.next(T1, "done", |c| {
        put(c, "conf/local.json", "{}\n");
    });
    is_brought(&w.press(&[]));
    if path != "conf/local.json" {
        w.user(&["rm", "-q", "--cached", path]);
    }
    if committed {
        w.user(&["commit", "-q", "--allow-empty", "-m", "u"]);
    }
    ignore(&w, path);
    gone(&w, &tip, path, &mark(row));
}

rows! { t27_row:
    t27_b_ignored_now("b1", "src/b.txt", true);
    t27_b_ignored_now_not_committed("b2", "src/b.txt", false);
    t27_c_a_secret_ignored_now("c1", ".npmrc", true);
    t27_c_a_secret_ignored_now_not_committed("c2", ".npmrc", false);
    t27_e_a_file_svapna_made("e", "conf/local.json", false);
}

/// T-CU-27 f, g: a tracked file that matches an ignore rule, and an untracked one that doesn't, stay and are taken in.
#[test]
fn t27_f_g_still_there() {
    let w = world_with("cu27f", |lab| {
        lab.put("kept.txt", "kept\n");
    });
    let tip = first_task(&w);
    ignore(&w, "kept.txt");
    let want = Want {
        changed: &[".gitignore"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    put(&w.lab.repo, "kept.txt", "edited\n");
    let want = Want {
        changed: &["kept.txt"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&base), &want);
    w.user(&["rm", "-q", "--cached", "src/a.txt"]);
    w.user(&["commit", "-q", "-m", "u"]);
    w.catches_nothing("untracked, not ignored");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let want = Want {
        changed: A,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);
}

/// A file or folder with rights denied to everyone, until dropped.
struct Unlisted(std::path::PathBuf);

impl Unlisted {
    fn icacls(&self, args: &[&str]) {
        let out = std::process::Command::new(r"C:\Windows\System32\icacls.exe")
            .arg(&self.0)
            .args(args)
            .output()
            .expect("icacls");
        assert!(out.status.success(), "icacls {args:?}");
    }
}

impl Drop for Unlisted {
    fn drop(&mut self) {
        self.icacls(&["/remove:d", "*S-1-1-0"]);
    }
}

/// SKIP(`locked`) for a path under `sub` while `denied` holds, then TAKEN with `want`.
#[track_caller]
fn stays(w: &W, tip: &str, denied: Vec<Unlisted>, want: &Want<'_>) {
    let copy = w.copy();
    let up = w.catch_moving();
    drop(denied);
    let paths = json!(up.events[0])["paths"].clone();
    let path = paths[0].as_str().expect("a path").to_owned();
    assert!(path == "sub" || path == "sub/d.txt", "{paths}");
    w.is_skip(&up, "locked", None, &[&path]);
    assert_eq!(w.copy(), copy);
    w.taken(&w.catch(), Some(tip), want);
}

/// T-CU-27 h: a file in a folder svapna may not list doesn't count as gone (Q14).
#[test]
fn t27_h_a_folder_that_cannot_be_listed() {
    let (w, tip) = done1("cu27h");
    w.user(&["rm", "-q", "--cached", "sub/d.txt"]);
    w.user(&["commit", "-q", "-m", "u"]);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let folder = Unlisted(w.co("sub"));
    folder.icacls(&["/deny", "*S-1-1-0:(RD)"]);
    let want = Want {
        changed: A,
        ..Want::default()
    };
    stays(&w, &tip, vec![folder], &want);
}

/// T-CU-27 i: nor does one svapna may not even look at. The folder is freed first, or nobody can free the file.
#[test]
fn t27_i_a_file_that_cannot_be_looked_at() {
    let (w, tip) = done1("cu27i");
    put(&w.lab.repo, "sub/d.txt", "pulled\n");
    w.user(&["commit", "-q", "-am", "pulled"]);
    let (file, folder) = (Unlisted(w.co("sub/d.txt")), Unlisted(w.co("sub")));
    file.icacls(&["/deny", "*S-1-1-0:(RA)"]);
    folder.icacls(&["/deny", "*S-1-1-0:(RD)"]);
    assert!(
        std::fs::symlink_metadata(w.co("sub/d.txt")).is_err(),
        "the control"
    );
    let want = Want {
        changed: &["sub/d.txt"],
        ..Want::default()
    };
    stays(&w, &tip, vec![folder, file], &want);
}

/// A chat whose setup copied `.env` and `tools/cache/`, with their files in the copy.
fn with_items(label: &str) -> (W, String) {
    let w = world_with(label, |lab| {
        lab.put("tools/keep.txt", "keep\n");
    });
    ignore(&w, ".env\ntools/cache/");
    w.user(&["commit", "-q", "-am", "ignore"]);
    put(&w.lab.repo, ".env", "a=1\n");
    put(&w.lab.repo, "tools/cache/one.bin", "one\n");
    let w = again(w);
    put(&w.clone, ".env", "a=1\n");
    put(&w.clone, "tools/cache/one.bin", "one\n");
    let mut record = w.lab.record(&w.chat);
    record.copied_items = Some(s(&[".env", "tools/cache"]));
    w.lab
        .store
        .write_workspace(&w.chat, &record)
        .expect("copied items");
    let tip = first_task(&w);
    (w, tip)
}

const BESIDE: [&str; 2] = [".env", "tools/cache/one.bin"];

/// T-CU-28: files the project's setup copied are never taken in, taken out or read (L8).
fn t28_row(
    row: &str,
    user: impl FnOnce(&W, &str),
    added: &[&str],
    changed: &[&str],
    left: &[(&str, &str)],
    locked: &[&str],
) {
    let (w, tip) = with_items(&format!("cu28{row}"));
    let mark = mark("item");
    user(&w, &mark);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let locks: Vec<_> = locked.iter().map(|path| lock_all(&w.co(path))).collect();
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let up = w.catch_raw(&env, CatchUpLimits::default(), None);
    let up = up.expect("a catch-up");
    drop(locks);
    let want = Want {
        added,
        changed,
        left,
        beside: &BESIDE,
        ..Want::default()
    };
    w.taken(&up, Some(&tip), &want);
    assert_eq!(read(&w.clone.join(".env")), b"a=1\n", "{row}");
    let one = read(&w.clone.join("tools/cache/one.bin"));
    assert_eq!(one, b"one\n", "{row}");
    w.no_leak(&mark, row);
}

fn line(mark: &str) -> String {
    format!("{mark}\n")
}

rows! { t28_row:
    t28_a_edited("a", |w, m| {
        put(&w.lab.repo, ".env", line(m));
        put(&w.lab.repo, "tools/cache/one.bin", line(m));
    }, &[], A, &[], &[".env", "tools/cache/one.bin"]);
    t28_b_deleted("b", |w, _| {
        rm(&w.co(".env"));
        rm(&w.co("tools/cache/one.bin"));
    }, &[], A, &[], &[]);
    t28_c_f_not_ignored_now("c", |w, m| {
        put(&w.lab.repo, ".gitignore", "build/\n*.log\n");
        put(&w.lab.repo, "tools/cache/one.bin", line(m));
        put(&w.lab.repo, "tools/cache/two.bin", line(m));
        rm(&w.co(".env"));
    }, &[], &[".gitignore", "src/a.txt"],
        &[("tools/cache/one.bin", "copiedItem"), ("tools/cache/two.bin", "copiedItem")],
        &["tools/cache/one.bin", "tools/cache/two.bin"]);
    t28_d_tracked_now("d", |w, m| {
        put(&w.lab.repo, "tools/cache/one.bin", line(m));
        w.user(&["add", "-f", "tools/cache/one.bin"]);
        w.user(&["commit", "-q", "-m", "u", "--", "tools/cache/one.bin"]);
    }, &[], A, &[("tools/cache/one.bin", "copiedItem")], &["tools/cache/one.bin"]);
    t28_e_f_other_letter_case("e", |w, m| {
        let blob = w.lab.hg_stdin(&w.lab.repo, &["hash-object", "-w", "--stdin"], line(m).as_bytes());
        w.user(&["config", "core.ignorecase", "false"]);
        w.user(&["update-index", "--add", "--cacheinfo", &format!("100644,{blob},Tools/Cache/x.bin")]);
        put(&w.lab.repo, "tools/cache/x.bin", line(m));
        std::fs::rename(w.co("tools"), w.co("t")).expect("t");
        std::fs::rename(w.co("t"), w.co("Tools")).expect("Tools");
        std::fs::rename(w.co("Tools/cache"), w.co("Tools/c")).expect("c");
        std::fs::rename(w.co("Tools/c"), w.co("Tools/Cache")).expect("Cache");
        w.user(&["config", "core.ignorecase", "true"]);
    }, &[], A, &[("Tools/Cache/x.bin", "copiedItem")], &["Tools/Cache/x.bin"]);
}

/// T-CU-29: a name that differs only in letter case (L9).
#[test]
fn t29_letter_case() {
    let (w, tip) = done1("cu29a");
    w.user(&["mv", "README.md", "readme.md"]);
    w.user(&["commit", "-q", "-m", "u"]);
    let want = Want {
        added: &["readme.md"],
        deleted: &["README.md"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    assert_eq!(read(&w.clone.join("readme.md")), b"# readme\n");
    w.user(&["mv", "src/a.txt", "src/A.txt"]);
    put(&w.lab.repo, "src/A.txt", "u\n");
    let want = Want {
        added: &["src/A.txt"],
        deleted: &["src/a.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);
    assert_eq!(read(&w.clone.join("src/A.txt")), b"u\n");

    let (w, _) = done1("cu29c");
    w.user(&["config", "core.ignorecase", "true"]);
    std::fs::rename(w.co("README.md"), w.co("readme.md")).expect("on disk only");
    std::fs::rename(w.co("src"), w.co("s")).expect("s");
    std::fs::rename(w.co("s"), w.co("SRC")).expect("SRC");
    w.catches_nothing("only on disk");
    assert!(w.copy().files.contains_key("src/a.txt"));
}

fn head_plus(w: &W, entry: &str) {
    w.user(&["update-index", "--add", "--cacheinfo", entry]);
}

/// T-CU-30: things svapna can't copy stop the look, and once they are gone it takes (L2).
fn t30_row(
    row: &str,
    user: impl FnOnce(&W),
    reason: &str,
    detail: Option<&str>,
    paths: &[&str],
    undo: impl FnOnce(&W),
) {
    let (w, tip) = done1(&format!("cu30{row}"));
    let program = w.lab.markers.join("run.sh");
    std::fs::write(&program, w.lab.marker_script("a driver")).expect("driver");
    let program = format!("sh '{}'", p(&program).replace('\\', "/"));
    let config = read(&w.co(".git/config"));
    w.user(&["config", "diff.told.textconv", &program]);
    user(&w);
    if row.starts_with('c') {
        w.user(&["config", "filter.told.clean", &program]);
    }
    put(&w.lab.repo, "src/a.txt", "u\n");
    let copy = w.copy();
    let up = w.catch();
    let event = json!(up.events[0]);
    let said = event["detail"].as_str();
    if let Some(detail) = detail {
        assert!(said.is_some_and(|s| s.contains(detail)), "{row}: {event}");
    }
    w.is_skip(&up, reason, said, paths);
    assert_eq!(w.copy(), copy, "{row}: the copy");
    w.lab.no_marker();
    put(&w.lab.repo, ".git/config", config);
    undo(&w);
    let want = Want {
        changed: A,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
}

fn module(w: &W) -> String {
    format!("160000,{},mod", w.head())
}

fn no_attributes(w: &W) {
    for path in [".gitattributes", "sub/.gitattributes"] {
        let _ = std::fs::remove_file(w.co(path));
    }
}

rows! { t30_row:
    t30_a_a_staged_submodule("a1", |w| head_plus(w, &module(w)),
        "unsupportedChange", Some("submodules"), &[], |w| { w.user(&["rm", "-q", "--cached", "mod"]); });
    t30_a_a_committed_submodule("a2", |w| {
        head_plus(w, &module(w));
        w.user(&["commit", "-q", "-m", "mod"]);
    }, "unsupportedChange", Some("submodules"), &[], |w| {
        w.user(&["reset", "-q", "--soft", "HEAD~1"]);
        w.user(&["rm", "-q", "--cached", "mod"]);
    });
    t30_a_only_gitmodules("a3", |w| drop(put(&w.lab.repo, ".gitmodules", "[submodule \"m\"]\n")),
        "unsupportedChange", Some("submodules"), &[], |w| rm(&w.co(".gitmodules")));
    t30_b_a_textconv_driver("b1", |w| drop(put(&w.lab.repo, ".gitattributes", "*.txt diff=told\n")),
        "unsupportedChange", None, &[".gitattributes"], no_attributes);
    t30_b_deeper("b2", |w| drop(put(&w.lab.repo, "sub/.gitattributes", "*.txt diff=told\n")),
        "unsupportedChange", None, &["sub/.gitattributes"], no_attributes);
    t30_c_lfs("c1", |w| drop(put(&w.lab.repo, ".gitattributes", "*.bin filter=lfs\n")),
        "checkoutNotReady", Some("filters"), &[], no_attributes);
    t30_c_a_filter_of_the_repo("c2", |w| drop(put(&w.lab.repo, "sub/.gitattributes", "*.txt filter=told\n")),
        "checkoutNotReady", Some("filters"), &[], no_attributes);
    t30_f_a_nested_repo_elsewhere("f", |w| {
        std::fs::create_dir(w.co("nested")).expect("nested");
        junk(&w.co("nested"));
    }, "checkoutNotReady", None, &[], |w| remove_all(&w.co("nested")));
}

/// T-CU-30 d, e: attributes that name no program, and one the base already has.
#[test]
fn t30_d_e_attributes_that_are_fine() {
    let (w, tip) = done1("cu30d");
    put(&w.lab.repo, ".gitattributes", "*.txt text\n");
    let want = Want {
        added: &[".gitattributes"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    let lab = &w.lab;
    let config = |args: &[&str]| lab.hg(&lab.repo, args);
    put(&lab.repo, ".gitattributes", "*.txt diff=later\n");
    let want = Want {
        changed: &[".gitattributes"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&base), &want);
    config(&["config", "diff.later.textconv", "false"]);
    put(&lab.repo, "src/a.txt", "u\n");
    let want = Want {
        changed: A,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);
}

/// T-CU-54, F2: one line for each cause.
#[test]
fn t54_one_line_for_each_cause() {
    let (w, tip) = done1("cu54");
    put(&w.lab.repo, "src/a.txt", "u\n");
    put(&w.lab.repo, "src/b.txt", b_user());
    let count = |w: &W| w.recs("catchUpSkipped").len();
    let expect = |w: &W, path: &str, more: usize, what: &str| {
        let before = count(w);
        let lock = lock_all(&w.co(path));
        let up = w.catch_moving();
        drop(lock);
        assert_eq!(count(w) - before, more, "{what}");
        assert_eq!(up.events.len(), more, "{what}");
        if more == 1 {
            w.is_skip(&up, "locked", None, &[path]);
        }
    };
    expect(&w, "src/b.txt", 1, "a: the first");
    expect(&w, "src/b.txt", 0, "b: the same");
    expect(&w, "src/a.txt", 1, "c: another path");
    merging(&w);
    w.skips("checkoutNotReady", Some(crate::a_when::MERGE), &[]);
    w.catches_nothing("the same merge");
    merge_over(&w);
    expect(&w, "src/a.txt", 1, "e: again after another cause");
    w.goes_to_new("feature-x");
    w.elsewhere("X");
    w.goes_to("main");
    expect(&w, "src/a.txt", 0, "g: after a folderBranch");
    w.append(&json!({
        "type": "bringBackHeld", "taskIds": [T1], "reason": "interrupted", "paths": [],
    }));
    expect(&w, "src/a.txt", 0, "g: after a held bring-back");
    let base = w.taken(
        &w.catch(),
        Some(&tip),
        &Want {
            changed: &["src/a.txt", "src/b.txt"],
            ..Want::default()
        },
    );
    put(&w.lab.repo, "src/a.txt", "u2\n");
    expect(&w, "src/a.txt", 1, "f: after a catch-up");
    w.goes_to_new("feature-y");
    w.moves_here();
    expect(&w, "src/a.txt", 1, "f: after a move");
    assert_eq!(w.last("catchUpSkipped")["since"], json!(w.since()));
    let want = Want {
        changed: A,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);

    let w = world("cu54n");
    put(&w.lab.repo, "src/a.txt", "u\n");
    expect(&w, "src/a.txt", 1, "a chat with nothing brought back");
    let created: Value = json!(w.lab.record(&w.chat).created_at);
    assert_eq!(w.last("catchUpSkipped")["since"], created);
}
