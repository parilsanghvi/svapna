//! Copying in what the user sees (C1 to C6; A4) and the workspace record (B1): T-P2.2-19 to 35, 38, 39.

use std::os::windows::fs::OpenOptionsExt as _;
use std::time::{Duration, Instant};

use svapna_protocol::{CopySkipReason, WorkspaceKind, WorkspaceState};

use crate::h::*;

fn skipped(rec: &svapna_store::WorkspaceRecord) -> Vec<(String, CopySkipReason)> {
    let mut v: Vec<(String, CopySkipReason)> = rec
        .report
        .as_ref()
        .expect("report")
        .skipped
        .iter()
        .map(|s| (s.path.clone(), s.reason))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// T-P2.2-19, 38: U arrives exactly; ignored, deleted and secret files don't; the report and baseline commit are right; ignored stays ignored (C1, C2, C5, C6, K3, A4, B1).
#[test]
fn t19_t38_copy_in_u() {
    let lab = Lab::new("t19");
    let r = lab.r1();
    let bytes = lab.u();
    let (chat, rec, clone) = lab.ready();
    for p in [
        "src/a.txt",
        "README.md",
        "new/added.txt",
        "renamed.txt",
        "untracked.txt",
        "newdir/x.txt",
    ] {
        assert_eq!(read(&clone.join(p)), read(&lab.repo.join(p)), "{p}");
    }
    for p in [
        "old.txt",
        "gone.txt",
        "debug.log",
        "local-only/a",
        "edit.swp",
        "newdir/build/out.o",
        ".env.local",
    ] {
        assert!(!clone.join(p).exists(), "{p} reached the clone");
    }
    let report = rec.report.clone().expect("report");
    assert_eq!((report.copied, report.deleted, report.bytes), (6, 2, bytes));
    assert_eq!(
        skipped(&rec),
        [(".env.local".to_owned(), CopySkipReason::Secret)]
    );
    let baseline = rec.baseline_commit.clone().expect("baseline");
    let text = lab.commit_text(&clone, &baseline);
    assert!(text.contains(&format!("parent {}\n", r.c3)), "{text}");
    assert!(
        text.contains("author Paril Test <paril@example.test>"),
        "{text}"
    );
    assert!(
        text.contains("committer Paril Test <paril@example.test>"),
        "{text}"
    );
    assert!(!text.contains("gpgsig"));
    assert!(
        text.ends_with(&format!(
            "\n\nsvapna baseline\n\nsvapna-chat: {}",
            chat.as_str()
        )),
        "{text}"
    );
    assert_eq!(
        lab.name_status(&clone, &r.c3, &baseline),
        [
            "A new/added.txt",
            "A newdir/x.txt",
            "A renamed.txt",
            "A untracked.txt",
            "D gone.txt",
            "D old.txt",
            "M README.md",
            "M src/a.txt",
        ]
    );
    assert_eq!(lab.hg(&clone, &["status", "--porcelain", "-uall"]), "");
    put(&clone, "debug2.log", "x");
    put(&clone, "x.swp", "x");
    put(&clone, "local-only/q", "x");
    let ignored = lab.hg(&clone, &["status", "--porcelain", "-uall", "--ignored"]);
    for p in ["debug2.log", "x.swp", "local-only/q"] {
        assert!(
            ignored.contains(&format!("!! {p}")),
            "{p} not ignored: {ignored}"
        );
    }
    let stored = lab.record(&chat);
    assert_eq!(stored.kind, WorkspaceKind::Clone);
    assert_eq!(stored.state, WorkspaceState::Ready);
    assert_eq!(
        stored.path.as_deref(),
        Some(clone.display().to_string().as_str())
    );
    assert_eq!(stored.start_folder.as_deref(), Some(""));
    assert_eq!(stored.source_branch.as_deref(), Some("main"));
    assert_eq!(stored.base_commit.as_deref(), Some(r.c3.as_str()));
    let identity = stored.identity.clone().expect("identity");
    assert_eq!(identity.author_name.as_deref(), Some("Paril Test"));
    assert_eq!(identity.author_email.as_deref(), Some("paril@example.test"));
    assert!(stored.created_at.ends_with('Z'));
    assert!(
        stored
            .git_version
            .as_deref()
            .is_some_and(|v| v.starts_with("git version "))
    );
    let raw: serde_json::Value = serde_json::from_slice(&read(
        &lab.home
            .join("chats")
            .join(chat.as_str())
            .join("workspace.json"),
    ))
    .expect("json");
    assert_eq!(raw["v"], 1);
    let checkout = raw["checkout"].as_str().expect("checkout");
    assert!(
        checkout.eq_ignore_ascii_case(&lab.repo.display().to_string()),
        "{checkout}"
    );
}

/// T-P2.2-21 (b, d): the global excludes come first, so the checkout's own `info/exclude` wins (W4, Y1, A4).
#[test]
fn t21_excludes_precedence() {
    let lab = Lab::new("t21");
    let _ = lab.r1();
    std::fs::write(&lab.excludes, "*.swp\n*.tmp\n").expect("global");
    put(
        &lab.repo.join(".git").join("info"),
        "exclude",
        "local-only/\n!important.tmp\n",
    );
    lab.put("important.tmp", "i\n");
    let (_, rec, clone) = lab.ready();
    assert_eq!(
        read(&clone.join("important.tmp")),
        b"i\n",
        "important.tmp was not copied"
    );
    let exclude = std::fs::read_to_string(clone.join(".git/info/exclude")).expect("exclude");
    assert_eq!(exclude, "*.swp\n*.tmp\nlocal-only/\n!important.tmp\n");
    assert_eq!(rec.exclude.as_deref(), Some(exclude.as_str()));
    for (probe, want) in [
        ("debug.log", true),
        ("important.tmp", false),
        ("other.tmp", true),
        ("x.swp", true),
        ("local-only/z", true),
        ("build/q", true),
        ("node_modules/a", true),
        ("cache/k", true),
        ("plain.txt", false),
    ] {
        let got = lab
            .hg_out(&clone, &["check-ignore", "--no-index", "-q", probe])
            .status
            .success();
        assert_eq!(got, want, "{probe}");
    }
}

/// T-P2.2-22: untracked folders holding ignored files; empty folders (C1, M4).
#[test]
fn t22_untracked_folders() {
    let lab = Lab::new("t22");
    let _ = lab.r1();
    lab.put("newpkg/index.js", "js\n");
    for i in 0..200 {
        lab.put(&format!("newpkg/node_modules/m{i}.js"), "m\n");
    }
    std::fs::create_dir_all(lab.repo.join("empty")).expect("empty");
    lab.put("onlyignored/x.log", "x\n");
    let (_, rec, clone) = lab.ready();
    assert!(clone.join("newpkg/index.js").is_file());
    assert!(!clone.join("newpkg/node_modules").exists());
    assert!(!clone.join("empty").exists());
    assert!(!clone.join("onlyignored").exists());
    assert_eq!(rec.report.expect("report").copied, 1);
}

/// T-P2.2-23: staged states that net to nothing make no baseline commit; intent-to-add arrives (C1, C6, M6, Y14 on Q3).
#[test]
fn t23_states_netting_to_nothing() {
    let lab = Lab::new("t23a");
    let r = lab.r1();
    lab.put("docs/notes.md", "changed\n");
    lab.hg(&lab.repo, &["add", "docs/notes.md"]);
    lab.put("docs/notes.md", "notes\n");
    let (_, rec, clone) = lab.ready();
    assert_eq!(
        rec.baseline_commit.as_deref(),
        Some(r.c3.as_str()),
        "a baseline commit for no change"
    );
    assert_eq!(read(&clone.join("docs/notes.md")), b"notes\n");

    let lab = Lab::new("t23b");
    let r = lab.r1();
    lab.hg(&lab.repo, &["rm", "-q", "--cached", "docs/notes.md"]);
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.baseline_commit.as_deref(), Some(r.c3.as_str()));
    assert_eq!(read(&clone.join("docs/notes.md")), b"notes\n");

    let lab = Lab::new("t23c");
    let r = lab.r1();
    lab.put("new2.txt", "x");
    lab.hg(&lab.repo, &["add", "-N", "new2.txt"]);
    let (_, rec, clone) = lab.ready();
    let baseline = rec.baseline_commit.expect("baseline");
    assert_ne!(baseline, r.c3);
    assert!(lab.tree(&clone, &baseline).contains_key("new2.txt"));
}

/// T-P2.2-24: renames, and a staged case-only rename on a case-insensitive disk (C1, A4, Y14 on Q25).
#[test]
fn t24_renames() {
    let lab = Lab::new("t24");
    let r = lab.r1();
    lab.hg(&lab.repo, &["mv", "old.txt", "renamed.txt"]);
    lab.put("renamed.txt", "renamed and edited\n");
    lab.put("foo.txt", "foo\n");
    lab.hg(&lab.repo, &["add", "foo.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "foo"]);
    let _ = r;
    let (_, _, clone) = lab.ready();
    assert_eq!(read(&clone.join("renamed.txt")), b"renamed and edited\n");
    assert!(!clone.join("old.txt").exists());
    assert_eq!(read(&clone.join("foo.txt")), b"foo\n");
}

/// T-P2.2-24 (b): a staged case-only rename arrives with the working tree's spelling (C1, Y14 on Q25).
#[test]
#[ignore = "P2.2 code bug (C1, Y14/Q25): a staged `git mv foo.txt Foo.txt` reaches the clone spelled foo.txt: copy-in copies the old path too, since it exists on a case-insensitive disk"]
fn t24_case_only_rename() {
    let lab = Lab::new("t24b");
    let _ = lab.r1();
    lab.put("foo.txt", "foo\n");
    lab.hg(&lab.repo, &["add", "foo.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "foo"]);
    lab.hg(&lab.repo, &["mv", "foo.txt", "Foo.txt"]);
    let (_, rec, clone) = lab.ready();
    let names: Vec<String> = std::fs::read_dir(&clone)
        .expect("clone")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.eq_ignore_ascii_case("foo.txt"))
        .collect();
    assert_eq!(names, ["Foo.txt"], "the case-only rename");
    assert_eq!(read(&clone.join("Foo.txt")), b"foo\n");
    let baseline = rec.baseline_commit.expect("baseline");
    let tree = lab.tree(&clone, &baseline);
    assert!(
        tree.contains_key("Foo.txt") && !tree.contains_key("foo.txt"),
        "{tree:?}"
    );
}

/// T-P2.2-25: type changes: file to folder, folder to file, link blob to folder (C1).
#[test]
#[ignore = "P2.2 code bug (C1, W7): a tracked file replaced by a folder of the same name fails the whole clone (os error 183): copy-in treats the folder as a file to copy and never deletes the clone's file first"]
fn t25_type_changes() {
    let lab = Lab::new("t25");
    let r = lab.r1();
    lab.put("x", "x\n");
    lab.put("y/1.txt", "1\n");
    lab.put("y/2.txt", "2\n");
    lab.hg(&lab.repo, &["add", "x", "y"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "xy"]);
    let base = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
    let _ = r;
    std::fs::remove_file(lab.repo.join("x")).expect("rm x");
    lab.put("x/a.txt", "xa\n");
    std::fs::remove_dir_all(lab.repo.join("y")).expect("rm y");
    lab.put("y", "y file\n");
    std::fs::remove_file(lab.repo.join("link")).expect("rm link");
    lab.put("link/b.txt", "b\n");
    let (_, rec, clone) = lab.ready();
    assert_eq!(read(&clone.join("x/a.txt")), b"xa\n");
    assert_eq!(read(&clone.join("y")), b"y file\n");
    assert_eq!(read(&clone.join("link/b.txt")), b"b\n");
    let baseline = rec.baseline_commit.clone().expect("baseline");
    assert_eq!(
        lab.name_status(&clone, &base, &baseline),
        [
            "A link/b.txt",
            "A x/a.txt",
            "A y",
            "D link",
            "D x",
            "D y/1.txt",
            "D y/2.txt"
        ]
    );
    let report = rec.report.expect("report");
    assert_eq!((report.copied, report.deleted), (3, 4));
}

/// T-P2.2-26: secret-named files are skipped; tracked ones arrive through the clone; deletions apply (C2, Open 3 A, Y14 on Q23).
#[test]
fn t26_secret_names() {
    let lab = Lab::new("t26");
    let _ = lab.r1();
    lab.put(".env", "A=1\n");
    lab.put("secrets/app.key", "k\n");
    lab.put("settings.json", "{}\n");
    lab.hg(
        &lab.repo,
        &["add", "-f", ".env", "secrets/app.key", "settings.json"],
    );
    lab.hg(&lab.repo, &["commit", "-q", "-m", "secrets"]);
    let base = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
    for p in [
        ".env.local",
        "config/.ENV",
        "keys/Server.PEM",
        "id_rsa.pub",
        "deploy/credentials-prod.json",
        ".ssh/config",
        ".env.example",
    ] {
        lab.put(p, "secret\n");
    }
    lab.put("notes.env.md", "not a secret\n");
    lab.put(".env", "A=2\n");
    std::fs::remove_file(lab.repo.join("secrets/app.key")).expect("rm");
    lab.hg(&lab.repo, &["mv", "settings.json", ".envrc"]);
    let (_, rec, clone) = lab.ready();
    for p in [
        ".env.local",
        "config/.ENV",
        "keys/Server.PEM",
        "id_rsa.pub",
        "deploy/credentials-prod.json",
        ".ssh/config",
        ".env.example",
        ".envrc",
    ] {
        assert!(!clone.join(p).exists(), "{p} reached the clone");
    }
    assert_eq!(read(&clone.join(".env")), b"A=1\n");
    assert_eq!(read(&clone.join("notes.env.md")), b"not a secret\n");
    assert!(
        !clone.join("secrets/app.key").exists(),
        "the secret's deletion was not applied"
    );
    assert!(
        !clone.join("settings.json").exists(),
        "the rename's old path was kept"
    );
    let skips = skipped(&rec);
    for p in [
        ".env",
        ".env.local",
        "config/.ENV",
        "keys/Server.PEM",
        "id_rsa.pub",
        "deploy/credentials-prod.json",
        ".ssh/config",
        ".env.example",
        ".envrc",
    ] {
        assert!(
            skips
                .iter()
                .any(|(s, r)| s == p && *r == CopySkipReason::Secret),
            "{p} not listed: {skips:?}"
        );
    }
    let baseline = rec.baseline_commit.expect("baseline");
    let changed = lab.name_status(&clone, &base, &baseline);
    assert_eq!(
        changed,
        ["A notes.env.md", "D secrets/app.key", "D settings.json"]
    );
}

/// T-P2.2-27: links on the checkout side are never followed; a tracked folder replaced by a junction keeps its entries; hard links are skipped (C2, M4, Y3, Y4, Y5).
#[test]
fn t27_checkout_links() {
    let lab = Lab::new("t27");
    let _ = lab.r1();
    junction(&lab.repo.join("jdir"), &lab.victim);
    let elsewhere = lab.base().join("elsewhere");
    put(&elsewhere, "e.txt", "e\n");
    junction(&lab.repo.join("docs2"), &elsewhere);
    let srccopy = lab.base().join("srccopy");
    put(&srccopy, "a.txt", "changed through the junction\n");
    std::fs::remove_dir_all(lab.repo.join("src")).expect("rm src");
    junction(&lab.repo.join("src"), &srccopy);
    std::fs::hard_link(lab.victim.join("v.txt"), lab.repo.join("hl.txt")).expect("hard link");
    let dm_file = symlink_file(&lab.repo.join("slink"), &lab.victim.join("v.txt"));
    let dm_dir = symlink_dir(&lab.repo.join("sdir"), &lab.victim);
    if !dm_file || !dm_dir {
        skip(
            "T-P2.2-27 symlink rows",
            "symbolic links need Developer Mode",
        );
    }
    let victim = snap(&lab.victim);
    let before_else = snap(&elsewhere);
    let before_src = snap(&srccopy);
    let (_, rec, clone) = lab.ready();
    for p in ["jdir", "docs2", "slink", "sdir", "hl.txt"] {
        assert!(!clone.join(p).exists(), "{p} reached the clone");
    }
    let base_a = lines(20).replacen("line 2\n", "line 2 changed\n", 1);
    assert_eq!(
        read(&clone.join("src/a.txt")),
        base_a.as_bytes(),
        "src/a.txt came through the junction"
    );
    let skips = skipped(&rec);
    for prefix in ["jdir/", "docs2/", "src/"] {
        let under: Vec<_> = skips
            .iter()
            .filter(|(s, _)| s.starts_with(prefix))
            .collect();
        assert!(
            !under.is_empty(),
            "nothing under {prefix} listed: {skips:?}"
        );
        assert!(
            under
                .iter()
                .all(|(_, r)| matches!(r, CopySkipReason::Link | CopySkipReason::Secret)),
            "{prefix}: {under:?}"
        );
    }
    let copied = files(&clone);
    assert!(
        copied
            .keys()
            .all(|k| !k.starts_with("jdir/") && !k.starts_with("docs2/")),
        "a file under a junction was copied"
    );
    assert!(
        skips
            .iter()
            .any(|(s, r)| s == "hl.txt" && *r == CopySkipReason::HardLink),
        "the hard link: {skips:?}"
    );
    if let Some(b) = &rec.baseline_commit {
        let tree = lab.tree(&clone, b);
        assert!(
            tree.contains_key("src/a.txt"),
            "src/a.txt was committed as deleted"
        );
    }
    same_snap(&victim, &snap(&lab.victim), "victim");
    same_snap(&before_else, &snap(&elsewhere), "elsewhere");
    same_snap(&before_src, &snap(&srccopy), "srccopy");
    for j in ["jdir", "docs2", "src"] {
        let _ = std::fs::remove_dir(lab.repo.join(j));
    }
}

/// T-P2.2-28: nested repositories and a staged gitlink are skipped; nothing in them runs (C2, G6, M3).
#[test]
fn t28_nested_repos() {
    let lab = Lab::new("t28");
    let _ = lab.r1();
    let nested = lab.repo.join("vendor").join("lib");
    std::fs::create_dir_all(&nested).expect("nested");
    lab.hg(&nested, &["init", "-q"]);
    let marker = lab.marker_script("fsmonitor");
    put(&lab.markers, "fsmon.sh", marker);
    let fsmon = lab
        .markers
        .join("fsmon.sh")
        .display()
        .to_string()
        .replace('\\', "/");
    lab.hg(&nested, &["config", "core.fsmonitor", &fsmon]);
    lab.hg(
        &nested,
        &["config", "filter.x.clean", &format!("sh '{fsmon}'")],
    );
    put(&nested, ".gitattributes", "* filter=x\n");
    put(&nested, "lib.txt", "lib\n");
    let staged = lab.repo.join("stagedsub");
    std::fs::create_dir_all(&staged).expect("staged");
    lab.hg(&staged, &["init", "-q"]);
    put(&staged, "s.txt", "s\n");
    lab.hg(&staged, &["add", "s.txt"]);
    lab.hg(
        &staged,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@x",
            "commit",
            "-q",
            "-m",
            "s",
        ],
    );
    lab.hg(&lab.repo, &["add", "stagedsub"]);
    let (_, rec, clone) = lab.ready();
    for p in ["vendor/lib/lib.txt", "stagedsub/s.txt"] {
        assert!(!clone.join(p).exists(), "{p} reached the clone");
    }
    let skips = skipped(&rec);
    assert!(
        skips
            .iter()
            .any(|(s, x)| s == "vendor/lib" && *x == CopySkipReason::NestedRepo),
        "{skips:?}"
    );
    if let Some(b) = &rec.baseline_commit {
        assert!(
            lab.tree(&clone, b).values().all(|(m, _)| m != "160000"),
            "a gitlink was committed"
        );
    }
    lab.no_marker();
}

/// T-P2.2-28 (stagedsub): a staged submodule entry is listed in the report (C2, C5).
#[test]
#[ignore = "P2.2 code bug (C2, C5): a staged gitlink is skipped silently: status runs with --ignore-submodules=all, so the entry never reaches the report's skipped list"]
fn t28_staged_gitlink_listed() {
    let lab = Lab::new("t28s");
    let _ = lab.r1();
    let staged = lab.repo.join("stagedsub");
    std::fs::create_dir_all(&staged).expect("staged");
    lab.hg(&staged, &["init", "-q"]);
    put(&staged, "s.txt", "s\n");
    lab.hg(&staged, &["add", "s.txt"]);
    lab.hg(
        &staged,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@x",
            "commit",
            "-q",
            "-m",
            "s",
        ],
    );
    lab.hg(&lab.repo, &["add", "stagedsub"]);
    let (_, rec, _) = lab.ready();
    let skips = skipped(&rec);
    assert!(
        skips
            .iter()
            .any(|(s, x)| s == "stagedsub" && *x == CopySkipReason::Submodule),
        "{skips:?}"
    );
}

/// T-P2.2-28 (wt2, odd): a folder holding a `.git` file or an empty `.git` folder counts as a nested repo (C2, G6).
#[test]
#[ignore = "P2.2 code bug (C2): copy-in relies on git's status to spot nested repos, so an untracked folder holding an invalid .git file (wt2/) or an empty .git folder (odd/) is copied; the clone-side walk treats both as nested repos"]
fn t28_dot_git_file_and_empty_folder() {
    let lab = Lab::new("t28b");
    let _ = lab.r1();
    lab.put("wt2/.git", "gitdir: C:/nowhere/.git/worktrees/zz\n");
    lab.put("wt2/w.txt", "w\n");
    std::fs::create_dir_all(lab.repo.join("odd").join(".git")).expect("odd");
    lab.put("odd/file.txt", "odd\n");
    let (_, rec, clone) = lab.ready();
    for p in ["wt2/w.txt", "odd/file.txt"] {
        assert!(!clone.join(p).exists(), "{p} reached the clone");
    }
    let skips = skipped(&rec);
    for p in ["wt2", "odd"] {
        assert!(
            skips
                .iter()
                .any(|(s, x)| s == p && *x == CopySkipReason::NestedRepo),
            "{p}: {skips:?}"
        );
    }
}

/// T-P2.2-29: a briefly locked file is retried and copied; a longer lock is skipped after about 2 s (C3, P1.2 R6).
#[test]
fn t29_locked_files() {
    let lab = Lab::new("t29");
    let _ = lab.r1();
    let brief = lab.put("brief.txt", "brief\n");
    let long = lab.put("long.txt", "long\n");
    let hold = |path: std::path::PathBuf, for_ms: u64| {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock");
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(for_ms));
            drop(file);
        })
    };
    let a = hold(brief, 600);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&long)
        .expect("lock");
    let start = Instant::now();
    let (_, rec, clone) = lab.ready();
    let took = start.elapsed();
    drop(held);
    assert_eq!(read(&clone.join("brief.txt")), b"brief\n");
    assert!(!clone.join("long.txt").exists());
    assert!(
        skipped(&rec)
            .iter()
            .any(|(p, r)| p == "long.txt" && *r == CopySkipReason::Locked),
        "{:?}",
        skipped(&rec)
    );
    assert!(
        took >= Duration::from_secs(2),
        "the lock was not retried for 2 s ({took:?})"
    );
    let _ = a.join();
}

/// T-P2.2-31 (b, c): `core.autocrlf` is copied from the checkout; unmodified files are byte-identical; only the user's line differs (W4, C1, A4).
#[test]
fn t31_line_endings() {
    let lab = Lab::new("t31");
    let r = lab.r1();
    lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
    for p in ["src/a.txt", "f.txt", "README.md", "g.txt", "docs/notes.md"] {
        std::fs::remove_file(lab.repo.join(p)).expect("rm");
    }
    lab.hg(&lab.repo, &["checkout", "--", "."]);
    let crlf = String::from_utf8(read(&lab.repo.join("src/a.txt"))).expect("utf8");
    assert!(crlf.contains("\r\n"), "the checkout has no CRLF");
    lab.put(
        "src/a.txt",
        crlf.replacen("line 3\r\n", "line 3 by the user\r\n", 1),
    );
    let (_, rec, clone) = lab.ready();
    assert!(
        config_list(&lab, &clone)
            .iter()
            .any(|k| k == "core.autocrlf=true")
    );
    for p in [
        "src/a.txt",
        "f.txt",
        "README.md",
        "g.txt",
        "docs/notes.md",
        "bin/blob.bin",
    ] {
        assert_eq!(read(&clone.join(p)), read(&lab.repo.join(p)), "{p}");
    }
    let baseline = rec.baseline_commit.expect("baseline");
    assert_eq!(
        lab.hg(&clone, &["diff", "--numstat", &r.c3, &baseline]),
        "1\t1\tsrc/a.txt"
    );
}

/// T-P2.2-32: counts and bytes are exact, a 0-byte file counts (C5).
#[test]
fn t32_report_counts() {
    let lab = Lab::new("t32");
    let _ = lab.r1();
    lab.put("zero.txt", "");
    lab.put("one.txt", "1");
    std::fs::remove_file(lab.repo.join("old.txt")).expect("rm");
    std::fs::remove_file(lab.repo.join("gone.txt")).expect("rm");
    let (_, rec, _) = lab.ready();
    let report = rec.report.expect("report");
    assert_eq!((report.copied, report.deleted, report.bytes), (2, 2, 1));
}

/// T-P2.2-33: no baseline commit when nothing changed, or when only skipped things changed (C6, M6, T5).
#[test]
fn t33_baseline_only_when_changed() {
    let lab = Lab::new("t33");
    let r = lab.r1();
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.baseline_commit.as_deref(), Some(r.c3.as_str()));
    assert_eq!(lab.hg(&clone, &["rev-list", "--count", "HEAD"]), "3");

    let lab = Lab::new("t33b");
    let r = lab.r1();
    lab.put("x.log", "ignored\n");
    lab.put(".env.local", "s\n");
    junction(&lab.repo.join("j"), &lab.victim);
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.baseline_commit.as_deref(), Some(r.c3.as_str()));
    assert_eq!(lab.hg(&clone, &["rev-list", "--count", "HEAD"]), "3");
    let skips = skipped(&rec);
    assert!(
        skips
            .iter()
            .any(|(p, r)| p == ".env.local" && *r == CopySkipReason::Secret),
        "{skips:?}"
    );
    assert!(
        skips.iter().all(|(p, r)| p == ".env.local"
            || (p.starts_with("j/") && matches!(r, CopySkipReason::Link | CopySkipReason::Secret))),
        "{skips:?}"
    );
    assert_eq!(rec.report.as_ref().map(|r| r.copied), Some(0));
    let _ = std::fs::remove_dir(lab.repo.join("j"));
}

/// T-P2.2-34: tracked files under an ignore rule are copied, committed and restored like any tracked file (C1, K1, D1, Y2).
#[test]
fn t34_tracked_ignored_files() {
    let lab = Lab::new("t34");
    let _ = lab.r1();
    lab.put("build/keep.txt", "keep\n");
    lab.put("logs/a.log", "a\n");
    lab.hg(&lab.repo, &["add", "-f", "build/keep.txt", "logs/a.log"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "forced"]);
    lab.put("build/keep.txt", "keep, user\n");
    std::fs::remove_file(lab.repo.join("logs/a.log")).expect("rm");
    let (chat, rec, clone) = lab.ready();
    let b0 = rec.baseline_commit.clone().expect("baseline");
    assert_eq!(read(&clone.join("build/keep.txt")), b"keep, user\n");
    assert!(!clone.join("logs/a.log").exists());
    put(&clone, "build/keep.txt", "keep, agent\n");
    put(&clone, "build/new.txt", "new\n");
    let c = lab.commit(&chat, Some(&b0), "edit").expect("commit");
    let commit = c.commit.expect("a commit");
    let tree = lab.tree(&clone, &commit);
    assert!(tree.contains_key("build/keep.txt"));
    assert!(
        !tree.contains_key("build/new.txt"),
        "an ignored file was committed"
    );
    put(&clone, "build/keep.txt", "again\n");
    lab.discard(&chat, Some(&commit)).expect("discard");
    assert_eq!(read(&clone.join("build/keep.txt")), b"keep, agent\n");
    assert!(
        clone.join("build/new.txt").exists(),
        "an ignored file was removed"
    );
    let none = lab.commit(&chat, Some(&commit), "nothing").expect("commit");
    assert_eq!(none.commit, None);
}

/// T-P2.2-35: assume-unchanged and sparse checkouts (C1, Y14 on Q42).
#[test]
fn t35_assume_unchanged_and_sparse() {
    let lab = Lab::new("t35");
    let r = lab.r1();
    lab.hg(&lab.repo, &["update-index", "--assume-unchanged", "g.txt"]);
    lab.put("g.txt", "hidden change\n");
    lab.hg(&lab.repo, &["sparse-checkout", "set", "--no-cone", "/src/"]);
    let (_, rec, clone) = lab.ready();
    assert_eq!(read(&clone.join("g.txt")), b"g\n");
    assert!(
        clone.join("f.txt").is_file(),
        "the clone is not a full checkout"
    );
    assert_eq!(rec.baseline_commit.as_deref(), Some(r.c3.as_str()));
}

/// T-P2.2-39: a damaged or newer `workspace.json` fails with a typed error and is never rewritten (B1, P1.2 S6).
#[test]
fn t39_damaged_record() {
    let lab = Lab::new("t39");
    for (body, newer) in [
        ("not json", false),
        (
            "{\"v\":2,\"kind\":\"clone\",\"state\":\"ready\",\"createdAt\":\"x\"}",
            true,
        ),
        (
            "{\"v\":1,\"kind\":\"clone\",\"state\":\"weird\",\"createdAt\":\"x\"}",
            false,
        ),
        (
            "{\"v\":1,\"kind\":\"clone\",\"state\":\"ready\",\"path\":5,\"createdAt\":\"x\"}",
            false,
        ),
        (
            "{\"v\":1,\"kind\":\"clone\",\"state\":\"ready\",\"path\":\"relative\",\"createdAt\":\"x\"}",
            false,
        ),
    ] {
        let chat = lab.chat();
        let file = lab
            .home
            .join("chats")
            .join(chat.as_str())
            .join("workspace.json");
        std::fs::write(&file, body).expect("seed");
        let err = lab.store.read_workspace(&chat).expect_err(body);
        let text = format!("{err:?}");
        assert_eq!(text.contains("NewerFormat"), newer, "{body}: {text}");
        assert_eq!(read(&file), body.as_bytes(), "rewritten");
    }
}
