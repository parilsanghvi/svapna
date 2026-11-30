//! Making the clone (W1 to W7; A2, A3, A5): T-P2.2-03 to 15.

use svapna_protocol::{ReadOnlyReason, WorkspaceState};

use crate::h::*;

/// T-P2.2-03: the clone folder is `<short>`, then `-2`, `-3`, …; the branch never takes the suffix (W2, D1).
#[test]
fn t03_folder_and_suffixes() {
    let lab = Lab::new("t03");
    let _ = lab.r1();
    let chat = lab.chat();
    let short = chat.short().to_owned();
    assert_eq!(short.len(), 8);
    assert!(chat.as_str().ends_with(&short));
    std::fs::create_dir_all(lab.svwt.join(&short)).expect("svwt");
    put(&lab.svwt.join(&short), "keep.txt", "keep\n");
    std::fs::write(lab.svwt.join(format!("{short}-2")), "a file").expect("file");
    junction(&lab.svwt.join(format!("{short}-3")), &lab.victim);
    let before = snap(&lab.svwt);
    let victim = snap(&lab.victim);
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let clone = clone_of(&rec);
    assert_eq!(clone, lab.svwt.join(format!("{short}-4")));
    assert_eq!(
        lab.hg(&clone, &["symbolic-ref", "HEAD"]),
        format!("refs/heads/svapna/{short}")
    );
    for (k, v) in &before {
        assert_eq!(snap(&lab.svwt).get(k), Some(v), "{k} changed");
    }
    same_snap(&victim, &snap(&lab.victim), "victim");
    std::fs::remove_dir(lab.svwt.join(format!("{short}-3"))).expect("drop junction");
}

/// T-P2.2-04: one branch at the base, no remotes, tags, stash, notes or hooks, exactly W4's config, no object only other refs reach; push and fetch fail (W3, W4, M2, A2).
#[test]
fn t04_clone_shape() {
    let lab = Lab::new("t04");
    let r = lab.r1();
    let (chat, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit.as_deref(), Some(r.c3.as_str()));
    assert_eq!(rec.baseline_commit.as_deref(), Some(r.c3.as_str()));
    shape(&lab, &clone, &chat);
    for content in UNIQUE {
        let id = lab.blob_id(content.as_bytes());
        assert!(!lab.has_object(&clone, &id), "{content} reached the clone");
    }
    let note = lab.hg(&lab.repo, &["rev-parse", "refs/notes/commits"]);
    assert!(
        !lab.has_object(&clone, &note),
        "the notes commit reached the clone"
    );
    let log = lab.hg(&clone, &["log", "--format=%H", "HEAD"]);
    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        [r.c3.as_str(), r.c2.as_str(), r.c1.as_str()]
    );
    let keys = config_list(&lab, &clone);
    let names: Vec<&str> = keys
        .iter()
        .filter_map(|k| k.split_once('=').map(|(n, _)| n))
        .collect();
    for want in [
        "core.repositoryformatversion=0",
        "core.bare=false",
        "core.filemode=false",
        "core.symlinks=false",
        "core.ignorecase=true",
        "core.logallrefupdates=false",
        "core.longpaths=true",
        "core.autocrlf=false",
    ] {
        assert!(
            keys.iter().any(|k| k == want),
            "{want} missing from {keys:?}"
        );
    }
    for name in &names {
        assert!(
            [
                "core.repositoryformatversion",
                "core.bare",
                "core.filemode",
                "core.symlinks",
                "core.ignorecase",
                "core.logallrefupdates",
                "core.longpaths",
                "core.autocrlf",
                "core.eol",
            ]
            .contains(name),
            "unexpected config key {name}"
        );
    }
    assert_eq!(read(&clone.join("link")), b"src/a.txt");
    let before = snap(&clone.join(".git"));
    let objects = lab.objects(&clone);
    let push = lab.hg_out(&clone, &["push"]);
    assert!(!push.status.success(), "push succeeded");
    // git 2.45.2 exits 0 from a bare `git fetch` with no remote at all; what A2 needs is that it reaches nothing.
    let _ = lab.hg_out(&clone, &["fetch"]);
    assert_eq!(lab.objects(&clone), objects, "fetch brought objects");
    let fetch_head = clone.join(".git").join("FETCH_HEAD");
    if fetch_head.exists() {
        assert!(read(&fetch_head).is_empty(), "fetch fetched something");
        std::fs::remove_file(&fetch_head).expect("drop the empty FETCH_HEAD");
    }
    same_snap(&before, &snap(&clone.join(".git")), "push and fetch");
}

/// T-P2.2-04: no tag object reaches the clone (W3, A2).
#[test]
#[ignore = "P2.2 code bug (W3, A2): the annotated tag object v1 (on a commit in the base history) reaches the clone though --no-tags left no tag ref; W3 allows no object reachable only from a tag"]
fn t04_no_tag_objects() {
    let lab = Lab::new("t04t");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    for tag in ["v1", "vx"] {
        let id = lab.hg(&lab.repo, &["rev-parse", tag]);
        assert!(
            !lab.has_object(&clone, &id),
            "tag object {tag} reached the clone"
        );
    }
}

/// T-P2.2-04 (Y14 on Q45): a `core.eol` the checkout never set is left out of the clone's config.
#[test]
#[ignore = "P2.2 code bug (W4, Y14/Q45): an unset core.eol is written as `eol = native` (and an unset autocrlf as `false`) instead of being left out"]
fn t04_unset_eol_left_out() {
    let lab = Lab::new("t04u");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    let keys = config_list(&lab, &clone);
    assert!(
        !keys.iter().any(|k| k.starts_with("core.eol=")),
        "core.eol written though the checkout has none: {keys:?}"
    );
}

/// T-P2.2-05: no file in the clone's `.git` is a hard link (the temp root is one NTFS volume, so a link to the checkout was possible) (W3, A3).
#[test]
fn t05_no_hard_links() {
    let lab = Lab::new("t05");
    let _ = lab.r1();
    lab.hg(&lab.repo, &["gc", "-q"]);
    for i in 0..5 {
        lab.put("loose.txt", format!("loose {i}\n"));
        lab.hg(&lab.repo, &["add", "loose.txt"]);
        lab.hg(&lab.repo, &["commit", "-q", "-m", &format!("loose {i}")]);
    }
    let (_, _, clone) = lab.ready();
    for (rel, row) in snap(&clone.join(".git")) {
        if row.kind == "file" {
            assert_eq!(link_count(&clone.join(".git").join(&rel)), 1, ".git/{rel}");
        }
    }
    assert!(!clone.join(".git/objects/info/alternates").exists());
}

/// T-P2.2-07: a detached checkout gives a branch at that commit, `sourceBranch` null (W5, B1, A5).
#[test]
fn t07_detached_head() {
    let lab = Lab::new("t07");
    let r = lab.r1();
    lab.hg(&lab.repo, &["checkout", "-q", "--detach", &r.c2]);
    let (chat, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit.as_deref(), Some(r.c2.as_str()));
    assert_eq!(rec.source_branch, None);
    let f = lab.hg(&lab.repo, &["rev-parse", &format!("{}:f.txt", r.c3)]);
    assert!(
        !lab.has_object(&clone, &f),
        "c3's own blob reached the clone"
    );
    shape(&lab, &clone, &chat);
}

/// T-P2.2-08: a repo with no commits: a root baseline commit with the user's files, or an unborn branch when there are none (W5, T4, T5, C6, A5).
#[test]
fn t08_no_commits() {
    let lab = Lab::new("t08");
    lab.hg(&lab.repo, &["init", "-q"]);
    lab.hg(&lab.repo, &["config", "user.name", "Paril Test"]);
    lab.hg(&lab.repo, &["config", "user.email", "paril@example.test"]);
    lab.put(".gitignore", "*.log\n");
    lab.put("a.txt", "a\n");
    lab.put("b/c.txt", "c\n");
    lab.put("x.log", "x\n");
    let (chat, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit, None);
    assert_eq!(rec.source_branch.as_deref(), Some("main"));
    let baseline = rec.baseline_commit.clone().expect("a baseline commit");
    let text = lab.commit_text(&clone, &baseline);
    assert!(
        !text.contains("\nparent "),
        "the baseline has a parent: {text}"
    );
    assert!(
        text.ends_with(&format!(
            "svapna baseline\n\nsvapna-chat: {}",
            chat.as_str()
        )),
        "{text}"
    );
    let tree: Vec<String> = lab.tree(&clone, &baseline).into_keys().collect();
    assert_eq!(tree, [".gitignore", "a.txt", "b/c.txt"]);

    let empty = Lab::new("t08b");
    empty.hg(&empty.repo, &["init", "-q"]);
    let (chat, rec, clone) = empty.ready();
    assert_eq!(rec.baseline_commit, None);
    assert!(
        !empty
            .hg_out(&clone, &["rev-parse", "-q", "--verify", "HEAD"])
            .status
            .success()
    );
    assert_eq!(
        std::fs::read_to_string(clone.join(".git/HEAD"))
            .expect("HEAD")
            .trim(),
        format!("ref: refs/heads/svapna/{}", chat.short())
    );
    let report = rec.report.expect("report");
    assert_eq!((report.copied, report.deleted, report.bytes), (0, 0, 0));
}

/// T-P2.2-09: an orphan branch in a repo with commits is an empty clone holding the working tree (W5, Y14 on Q28).
#[test]
fn t09_orphan_branch() {
    let lab = Lab::new("t09");
    let r = lab.r1();
    lab.hg(&lab.repo, &["checkout", "-q", "--orphan", "fresh"]);
    lab.put("new.txt", "new\n");
    lab.hg(&lab.repo, &["add", "new.txt"]);
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit, None);
    assert_eq!(rec.source_branch.as_deref(), Some("fresh"));
    let baseline = rec.baseline_commit.expect("baseline");
    let tree = lab.tree(&clone, &baseline);
    assert!(
        tree.contains_key("new.txt") && tree.contains_key("src/a.txt"),
        "{tree:?}"
    );
    assert!(
        !lab.has_object(&clone, &r.c1),
        "main's history reached the clone"
    );
}

/// T-P2.2-10 (a, b, c): a linked worktree, a linked worktree while the main one is mid-merge, and a separate git dir (A5, T1, N1).
#[test]
fn t10_worktree_and_separate_git_dir() {
    let lab = Lab::new("t10");
    let r = lab.r1();
    lab.u();
    lab.hg(&lab.repo, &["branch", "feature", &r.c2]);
    let wt = lab.base().join("wt");
    lab.hg(
        &lab.repo,
        &[
            "worktree",
            "add",
            "-q",
            &wt.display().to_string(),
            "feature",
        ],
    );
    put(&wt, "g2.txt", "g2\n");
    lab.hg(&wt, &["add", "g2.txt"]);
    lab.hg(&wt, &["commit", "-q", "-m", "f1"]);
    let f1 = lab.hg(&wt, &["rev-parse", "HEAD"]);
    put(&wt, "g2.txt", "g2 changed\n");
    let main_git = snap(&lab.repo.join(".git"));
    let chat = lab.chat_on(&wt);
    let rec = lab.prepare(&chat, &wt);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert_eq!(rec.base_commit.as_deref(), Some(f1.as_str()));
    assert_eq!(rec.source_branch.as_deref(), Some("feature"));
    let clone = clone_of(&rec);
    assert_eq!(read(&clone.join("g2.txt")), b"g2 changed\n");
    assert!(
        !clone.join("untracked.txt").exists(),
        "the main work tree's changes arrived"
    );
    let report = rec.report.expect("report");
    assert_eq!((report.copied, report.deleted), (1, 0));
    same_snap(
        &main_git,
        &snap(&lab.repo.join(".git")),
        "the main repo's .git",
    );

    let mid = Lab::new("t10b");
    let r = mid.r1();
    mid.hg(&mid.repo, &["branch", "side", &r.c2]);
    let wt = mid.base().join("wt");
    mid.hg(
        &mid.repo,
        &["worktree", "add", "-q", &wt.display().to_string(), "side"],
    );
    std::fs::write(
        mid.repo.join(".git").join("MERGE_HEAD"),
        format!("{}\n", r.c1),
    )
    .expect("merge head");
    let chat = mid.chat_on(&wt);
    let rec = mid.prepare(&chat, &wt);
    assert_eq!(
        rec.state,
        WorkspaceState::Ready,
        "the main work tree's merge counted: {rec:?}"
    );

    let sep = Lab::new("t10c");
    let gitdir = sep.base().join("sep.git");
    sep.hg(
        &sep.repo,
        &[
            "init",
            "-q",
            "--separate-git-dir",
            &gitdir.display().to_string(),
        ],
    );
    sep.hg(&sep.repo, &["config", "user.name", "Paril Test"]);
    sep.hg(&sep.repo, &["config", "user.email", "paril@example.test"]);
    sep.put("a.txt", "a\n");
    sep.hg(&sep.repo, &["add", "a.txt"]);
    sep.hg(&sep.repo, &["commit", "-q", "-m", "one"]);
    let (chat, _, clone) = sep.ready();
    let refs = sep.hg(&clone, &["for-each-ref", "--format=%(refname)"]);
    assert_eq!(refs, format!("refs/heads/svapna/{}", chat.short()));
}

/// T-P2.2-11: a subfolder pick sets the start folder; the clone path is the clone root (T3, B1, A5).
#[test]
fn t11_start_folder() {
    let lab = Lab::new("t11");
    let _ = lab.r1();
    lab.u();
    let chat = lab.chat_on(&lab.repo.join("src"));
    let rec = lab.prepare(&chat, &lab.repo.join("src"));
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert_eq!(rec.start_folder.as_deref(), Some("src"));
    assert!(clone_of(&rec).join("src").is_dir());
    let chat = lab.chat_on(&lab.repo.join("SRC"));
    let rec = lab.prepare(&chat, &lab.repo.join("SRC"));
    assert_eq!(
        rec.start_folder.as_deref(),
        Some("src"),
        "the on-disk spelling"
    );
    let chat = lab.chat_on(&lab.repo.join("newdir"));
    let rec = lab.prepare(&chat, &lab.repo.join("newdir"));
    assert_eq!(rec.start_folder.as_deref(), Some("newdir"));
    assert!(clone_of(&rec).join("newdir").is_dir());
    let top = lab.chat();
    let rec = lab.prepare(&top, &lab.repo);
    assert_eq!(rec.start_folder.as_deref(), Some(""));
}

/// T-P2.2-11 (Y14 on Q24): a nested start folder is written with `/`.
#[test]
#[ignore = "P2.2 code bug (T3, B1, Y14/Q24): startFolder is backslash-separated (`src\\deep\\er`); the confirmed reading is `/`"]
fn t11_nested_start_folder_slashes() {
    let lab = Lab::new("t11n");
    let _ = lab.r1();
    std::fs::create_dir_all(lab.repo.join("src/deep/er")).expect("mkdir");
    put(&lab.repo, "src/deep/er/k.txt", "k\n");
    let picked = lab.repo.join("src").join("deep").join("er");
    let chat = lab.chat_on(&picked);
    let rec = lab.prepare(&chat, &picked);
    assert_eq!(rec.start_folder.as_deref(), Some("src/deep/er"));
}

/// T-P2.2-11 (Y14 on Q24): an ignored picked folder becomes an empty start folder in the clone.
#[test]
#[ignore = "P2.2 code bug (T3, Y14/Q24): an ignored picked folder (not copied) is recorded as the start folder but not created in the clone"]
fn t11_ignored_start_folder_created() {
    let lab = Lab::new("t11i");
    let _ = lab.r1();
    put(&lab.repo, "build/out.o", "o\n");
    let picked = lab.repo.join("build");
    let chat = lab.chat_on(&picked);
    let rec = lab.prepare(&chat, &picked);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert!(
        clone_of(&rec).join("build").is_dir(),
        "the start folder is missing"
    );
}

/// T-P2.2-12: spaces, non-ASCII, a path over 260 characters and option-like names (A5, W4, C1, G1).
#[test]
fn t12_names_and_long_paths() {
    let lab = Lab::new("t12");
    let repo = lab.base().join("répo with spaces").join("日本語");
    std::fs::create_dir_all(&repo).expect("repo");
    lab.hg(&repo, &["init", "-q"]);
    lab.hg(&repo, &["config", "core.longpaths", "true"]);
    lab.hg(&repo, &["config", "user.name", "Paril Test"]);
    lab.hg(&repo, &["config", "user.email", "paril@example.test"]);
    put(&repo, "README.md", "r\n");
    lab.hg(&repo, &["add", "README.md"]);
    lab.hg(&repo, &["commit", "-q", "-m", "one"]);
    let deep = format!("{}/long.txt", vec!["d".repeat(60); 4].join("/"));
    put(&repo, &deep, "long\n");
    for name in [
        "-rf.txt",
        "--output=x.txt",
        "#1 %TEMP% !x [a] 'q';.txt",
        "u\u{308}-nfd.txt",
    ] {
        put(&repo, name, format!("{name}\n"));
    }
    let chat = lab.chat_on(&repo);
    let rec = lab.prepare(&chat, &repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let clone = clone_of(&rec);
    assert!(clone.join(&deep).display().to_string().len() > 260);
    assert_eq!(read(&clone.join(&deep)), b"long\n");
    for name in [
        "-rf.txt",
        "--output=x.txt",
        "#1 %TEMP% !x [a] 'q';.txt",
        "u\u{308}-nfd.txt",
    ] {
        assert_eq!(
            read(&clone.join(name)),
            format!("{name}\n").as_bytes(),
            "{name}"
        );
    }
    assert!(!clone.join("x.txt").exists() && !lab.home.join("x.txt").exists());
    assert_eq!(rec.report.expect("report").copied, 5);
}

/// T-P2.2-13: a SHA-256 repo keeps its format (W4).
#[test]
fn t13_sha256() {
    let lab = Lab::new("t13");
    lab.hg(&lab.repo, &["init", "-q", "--object-format=sha256"]);
    lab.hg(&lab.repo, &["config", "user.name", "Paril Test"]);
    lab.hg(&lab.repo, &["config", "user.email", "paril@example.test"]);
    lab.put("a.txt", "a\n");
    lab.hg(&lab.repo, &["add", "a.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "one"]);
    lab.put("a.txt", "a changed\n");
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit.as_ref().map(String::len), Some(64));
    assert_eq!(rec.baseline_commit.as_ref().map(String::len), Some(64));
    let keys = config_list(&lab, &clone);
    assert!(
        keys.iter().any(|k| k == "extensions.objectformat=sha256"),
        "{keys:?}"
    );
    assert!(
        keys.iter().any(|k| k == "core.repositoryformatversion=1"),
        "{keys:?}"
    );
}

/// T-P2.2-14 (a, b): a reftable checkout clones to a files-format clone; mid-merge is still seen (W3, W4, Y6).
#[test]
fn t14_reftable_checkout() {
    let lab = Lab::new("t14");
    lab.hg(&lab.repo, &["init", "-q", "--ref-format=reftable"]);
    lab.hg(&lab.repo, &["config", "user.name", "Paril Test"]);
    lab.hg(&lab.repo, &["config", "user.email", "paril@example.test"]);
    lab.put("a.txt", "a\n");
    lab.hg(&lab.repo, &["add", "a.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "one"]);
    lab.put("a.txt", "b\n");
    let (chat, _, clone) = lab.ready();
    let keys = config_list(&lab, &clone);
    assert!(
        !keys.iter().any(|k| k.starts_with("extensions.refstorage")),
        "{keys:?}"
    );
    assert!(clone.join(".git").join("refs").join("heads").is_dir());
    assert_eq!(
        lab.hg(&clone, &["for-each-ref", "--format=%(refname)"]),
        format!("refs/heads/svapna/{}", chat.short())
    );
    let head = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
    std::fs::write(
        lab.repo.join(".git").join("MERGE_HEAD"),
        format!("{head}\n"),
    )
    .expect("merge head");
    let chat = lab.chat();
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.reason, Some(ReadOnlyReason::MidOperation), "{rec:?}");
}

/// T-P2.2-15 (c): a checkout branch with non-ASCII characters (W3, B1).
#[test]
fn t15_branch_name_non_ascii() {
    branch_row("fünf/ß");
}

/// T-P2.2-15 (a): a checkout branch named `svapna` clashes with `svapna/<short>` (W3).
#[test]
#[ignore = "P2.2 code bug (W3): a checkout on branch `svapna` gives a failed clone: update-ref can't create refs/heads/svapna/<short> while the clone's default branch refs/heads/svapna exists (it is deleted only afterwards)"]
fn t15_branch_named_svapna() {
    branch_row("svapna");
}

fn branch_row(name: &str) {
    let lab = Lab::new("t15");
    let r = lab.r1();
    lab.hg(&lab.repo, &["checkout", "-q", "-b", name]);
    let (chat, rec, clone) = lab.ready();
    assert_eq!(rec.source_branch.as_deref(), Some(name));
    assert_eq!(rec.base_commit.as_deref(), Some(r.c3.as_str()));
    assert_eq!(
        lab.hg(&clone, &["for-each-ref", "--format=%(refname)"]),
        format!("refs/heads/svapna/{}", chat.short()),
        "{name}"
    );
}
