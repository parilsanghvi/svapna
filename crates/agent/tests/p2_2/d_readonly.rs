//! Read-only chats (N1 to N3; A6, Y6, Y7, Y8): T-P2.2-62 to 71.

use svapna_protocol::{ReadOnlyReason, WorkspaceKind, WorkspaceState};

use crate::h::*;

type MidRow<'a> = (&'a str, Box<dyn Fn(&Lab, &R1)>, bool);
type FilterRow<'a> = (&'a str, Box<dyn Fn(&Lab)>, bool);

fn reason_of(lab: &Lab, folder: &std::path::Path) -> Option<ReadOnlyReason> {
    let chat = lab.chat_on(folder);
    let rec = lab.prepare(&chat, folder);
    if rec.state == WorkspaceState::ReadOnly {
        assert_eq!(rec.kind, WorkspaceKind::ReadOnly);
        assert!(rec.path.is_none(), "a read-only record has a path");
        assert!(rec.message.is_some(), "no message");
    }
    rec.reason
}

fn no_clone(lab: &Lab) {
    assert!(
        std::fs::read_dir(&lab.svwt).map_or(true, |mut d| d.next().is_none()),
        "a clone folder was made"
    );
}

/// T-P2.2-62: a plain folder is `notGit`; after the user's own `git init` and commit, the next preparation makes a clone (N1, N2, A6).
#[test]
fn t62_not_git_then_git() {
    let lab = Lab::new("t62");
    lab.put("a.txt", "a\n");
    let chat = lab.chat();
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.reason, Some(ReadOnlyReason::NotGit));
    assert_eq!(rec.state, WorkspaceState::ReadOnly);
    no_clone(&lab);
    lab.hg(&lab.repo, &["init", "-q"]);
    lab.hg(&lab.repo, &["add", "a.txt"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "one"]);
    let rec = lab.prepare(&chat, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
}

/// T-P2.2-63 (a): no git is `gitMissing` (N1, P1.2 S28).
#[test]
fn t63_git_missing() {
    let lab = Lab::new("t63");
    let _ = lab.r1();
    let env = lab.env_with_git(None);
    let chat = lab.chat();
    let rec = crate::c_git::lab_prepare(&lab, &env, &chat, &lab.repo);
    assert_eq!(rec.reason, Some(ReadOnlyReason::GitMissing), "{rec:?}");
    let env = lab.env_with_git(Some(lab.base().join("no-such-git.exe")));
    let rec = crate::c_git::lab_prepare(&lab, &env, &chat, &lab.repo);
    assert_eq!(rec.reason, Some(ReadOnlyReason::GitMissing), "{rec:?}");
    no_clone(&lab);
}

/// T-P2.2-64: mid-operation checkouts are read-only with the exact message; bisect is not; the checkout's index is untouched (N1, N2, M1, A6, Y14 on Q27).
#[test]
fn t64_mid_operation() {
    let rows: Vec<MidRow<'_>> = vec![
        (
            "a conflicted merge",
            Box::new(|lab, _| conflict(lab, "merge")),
            true,
        ),
        (
            "b merge --no-commit",
            Box::new(|lab, _| {
                lab.hg(
                    &lab.repo,
                    &["merge", "-q", "--no-commit", "--no-ff", "other"],
                );
            }),
            true,
        ),
        (
            "d rebase --apply conflict",
            Box::new(|lab, _| conflict(lab, "rebase")),
            true,
        ),
        (
            "f cherry-pick conflict",
            Box::new(|lab, _| conflict(lab, "cherry-pick")),
            true,
        ),
        (
            "h revert conflict",
            Box::new(|lab, r| {
                lab.put("src/a.txt", "rewritten\n");
                lab.hg(&lab.repo, &["commit", "-q", "-am", "rewrite"]);
                let _ = lab.hg_out(&lab.repo, &["revert", "--no-edit", &r.c2]);
            }),
            true,
        ),
        (
            "i stash pop conflict",
            Box::new(|lab, _| {
                lab.put("g.txt", "stashed\n");
                lab.hg(&lab.repo, &["stash", "-q"]);
                lab.put("g.txt", "committed\n");
                lab.hg(&lab.repo, &["commit", "-q", "-am", "g"]);
                let _ = lab.hg_out(&lab.repo, &["stash", "pop", "-q"]);
            }),
            true,
        ),
        (
            "j bisect",
            Box::new(|lab, r| {
                lab.hg(&lab.repo, &["bisect", "start", "HEAD", &r.c1]);
            }),
            false,
        ),
    ];
    for (name, setup, mid) in rows {
        let lab = Lab::new("t64");
        let r = lab.r1();
        setup(&lab, &r);
        let index = snap(&lab.repo.join(".git"));
        let chat = lab.chat();
        let rec = lab.prepare(&chat, &lab.repo);
        if mid {
            assert_eq!(
                rec.reason,
                Some(ReadOnlyReason::MidOperation),
                "{name}: {rec:?}"
            );
            assert_eq!(
                rec.message.as_deref(),
                Some("Finish or abort the merge in your checkout, then start a new chat.")
            );
            no_clone(&lab);
        } else {
            assert_eq!(rec.state, WorkspaceState::Ready, "{name}: {rec:?}");
        }
        same_snap(&index, &snap(&lab.repo.join(".git")), name);
    }
    let lab = Lab::new("t64e");
    let _ = lab.r1();
    std::fs::create_dir_all(lab.repo.join(".git/rebase-apply")).expect("am");
    put(&lab.repo.join(".git/rebase-apply"), "applying", "");
    assert_eq!(
        reason_of(&lab, &lab.repo),
        Some(ReadOnlyReason::MidOperation),
        "e git am"
    );
}

fn conflict(lab: &Lab, how: &str) {
    lab.hg(&lab.repo, &["checkout", "-q", "other"]);
    lab.put("src/a.txt", "theirs\n");
    lab.hg(&lab.repo, &["commit", "-q", "-am", "theirs"]);
    let theirs = lab.hg(&lab.repo, &["rev-parse", "HEAD"]);
    lab.hg(&lab.repo, &["checkout", "-q", "main"]);
    lab.put("src/a.txt", "ours\n");
    lab.hg(&lab.repo, &["commit", "-q", "-am", "ours"]);
    let _ = match how {
        "merge" => lab.hg_out(&lab.repo, &["merge", "-q", "other"]),
        "rebase" => lab.hg_out(&lab.repo, &["rebase", "--apply", "other"]),
        _ => lab.hg_out(&lab.repo, &["cherry-pick", &theirs]),
    };
}

/// T-P2.2-65: submodules at the base are read-only; an untracked `.gitmodules` alone is not (N1, A6).
#[test]
fn t65_submodules() {
    let lab = Lab::new("t65a");
    let _ = lab.r1();
    lab.put(
        ".gitmodules",
        "[submodule \"x\"]\n\tpath = x\n\turl = C:/nowhere\n",
    );
    lab.hg(&lab.repo, &["add", ".gitmodules"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "gm"]);
    assert_eq!(reason_of(&lab, &lab.repo), Some(ReadOnlyReason::Submodules));
    std::fs::remove_file(lab.repo.join(".gitmodules")).expect("rm");
    assert_eq!(
        reason_of(&lab, &lab.repo),
        Some(ReadOnlyReason::Submodules),
        "d deleted in the work tree"
    );

    let lab = Lab::new("t65b");
    let r = lab.r1();
    lab.hg(
        &lab.repo,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{},a/b/c", r.c1),
        ],
    );
    lab.hg(&lab.repo, &["commit", "-q", "-m", "gitlink"]);
    assert_eq!(
        reason_of(&lab, &lab.repo),
        Some(ReadOnlyReason::Submodules),
        "b, c a gitlink"
    );

    let lab = Lab::new("t65e");
    let _ = lab.r1();
    lab.put(".gitmodules", "[submodule \"x\"]\n");
    let (_, _, clone) = lab.ready();
    assert_eq!(read(&clone.join(".gitmodules")), b"[submodule \"x\"]\n");
}

/// T-P2.2-66: filters named at the base, in the work tree, by macro, by a configured driver, in `info/attributes`; not when commented, unset or undefined (N1, A6, Y14 on Q21).
#[test]
fn t66_filters() {
    let rows: Vec<FilterRow<'_>> = vec![
        (
            "a base lfs",
            Box::new(|lab| {
                commit_attr(
                    lab,
                    ".gitattributes",
                    "*.bin filter=lfs diff=lfs merge=lfs -text\n",
                );
            }),
            true,
        ),
        (
            "b work tree only",
            Box::new(|lab| {
                lab.put(".gitattributes", "*.bin filter=lfs\n");
            }),
            true,
        ),
        (
            "c subfolder",
            Box::new(|lab| commit_attr(lab, "assets/.gitattributes", "*.psd filter=lfs\n")),
            true,
        ),
        (
            "d edited",
            Box::new(|lab| {
                commit_attr(lab, ".gitattributes", "*.txt text\n");
                lab.put(".gitattributes", "*.txt text\n*.bin filter=lfs\n");
            }),
            true,
        ),
        (
            "e macro",
            Box::new(|lab| commit_attr(lab, ".gitattributes", "[attr]big filter=lfs\n*.psd big\n")),
            true,
        ),
        (
            "f local driver",
            Box::new(|lab| {
                lab.hg(&lab.repo, &["config", "filter.crypt.clean", "cat"]);
                lab.hg(&lab.repo, &["config", "filter.crypt.smudge", "cat"]);
                commit_attr(lab, ".gitattributes", "*.secret filter=crypt\n");
            }),
            true,
        ),
        (
            "h undefined driver",
            Box::new(|lab| commit_attr(lab, ".gitattributes", "*.secret filter=nodriver\n")),
            false,
        ),
        (
            "i process driver",
            Box::new(|lab| {
                lab.hg(&lab.repo, &["config", "filter.crypt.process", "cat"]);
                commit_attr(lab, ".gitattributes", "*.secret filter=crypt\n");
            }),
            true,
        ),
        (
            "j commented",
            Box::new(|lab| commit_attr(lab, ".gitattributes", "# *.bin filter=lfs\n")),
            false,
        ),
        (
            "k unset",
            Box::new(|lab| commit_attr(lab, ".gitattributes", "*.bin -filter\n*.c !filter\n")),
            false,
        ),
        (
            "l info/attributes",
            Box::new(|lab| {
                put(
                    &lab.repo.join(".git/info"),
                    "attributes",
                    "*.bin filter=lfs\n",
                );
            }),
            true,
        ),
    ];
    for (name, setup, filters) in rows {
        let lab = Lab::new("t66");
        let _ = lab.r1();
        setup(&lab);
        let got = reason_of(&lab, &lab.repo);
        if filters {
            assert_eq!(got, Some(ReadOnlyReason::Filters), "{name}");
        } else {
            assert_eq!(got, None, "{name}");
        }
    }
}

fn commit_attr(lab: &Lab, path: &str, text: &str) {
    lab.put(path, text);
    lab.hg(&lab.repo, &["add", path]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "attributes"]);
}

/// T-P2.2-67: shallow and partial checkouts are read-only, decided without a lazy fetch; unshallowed, they clone (N1, A6, Y8).
#[test]
fn t67_shallow_and_partial() {
    let lab = Lab::new("t67");
    let _ = lab.r1();
    lab.hg(&lab.repo, &["config", "uploadpack.allowFilter", "true"]);
    let url = format!(
        "file:///{}",
        lab.repo.display().to_string().replace('\\', "/")
    );
    let shallow = lab.base().join("shallow");
    lab.hg(
        lab.base(),
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            &url,
            &shallow.display().to_string(),
        ],
    );
    assert_eq!(
        reason_of(&lab, &shallow),
        Some(ReadOnlyReason::ShallowOrPartial)
    );
    lab.hg(&shallow, &["fetch", "-q", "--unshallow"]);
    lab.hg(&shallow, &["config", "user.name", "Paril Test"]);
    lab.hg(&shallow, &["config", "user.email", "paril@example.test"]);
    let chat = lab.chat_on(&shallow);
    let rec = lab.prepare(&chat, &shallow);
    assert_eq!(rec.state, WorkspaceState::Ready, "d unshallowed: {rec:?}");
    for filter in ["blob:none", "tree:0"] {
        let partial = lab
            .base()
            .join(format!("partial-{}", filter.replace(':', "")));
        lab.hg(
            lab.base(),
            &[
                "clone",
                "-q",
                &format!("--filter={filter}"),
                &url,
                &partial.display().to_string(),
            ],
        );
        let gone = lab.base().join(format!("gone-{}", filter.replace(':', "")));
        let spy = lab.spy(&serde_json::json!({}));
        let env = lab.env_with_git(Some(spy.exe.clone()));
        let _ = &gone;
        let chat = lab.chat_on(&partial);
        let rec = crate::c_git::lab_prepare(&lab, &env, &chat, &partial);
        assert_eq!(
            rec.reason,
            Some(ReadOnlyReason::ShallowOrPartial),
            "{filter}"
        );
        for call in spy.calls() {
            let sub = call["sub"].as_str().unwrap_or_default();
            assert!(
                !["fetch", "fetch-pack", "cat-file", "ls-tree", "status"].contains(&sub),
                "{filter}: {sub} ran before the decision"
            );
            assert_eq!(call["env"]["GIT_NO_LAZY_FETCH"], "1");
        }
    }
}

/// T-P2.2-68: folders inside the clone root are `insideClones`; nothing is made under it (N1).
#[test]
fn t68_inside_clones() {
    let lab = Lab::new("t68");
    let _ = lab.r1();
    let (_, _, clone) = lab.ready();
    let before = snap(&lab.svwt);
    for picked in [
        clone.clone(),
        lab.svwt.clone(),
        clone.join("src"),
        lab.base()
            .join("SVWT")
            .join(clone.file_name().expect("name")),
    ] {
        assert_eq!(
            reason_of(&lab, &picked),
            Some(ReadOnlyReason::InsideClones),
            "{}",
            picked.display()
        );
    }
    let lnk = lab.base().join("lnk");
    junction(&lnk, &clone);
    assert_eq!(
        reason_of(&lab, &lnk),
        Some(ReadOnlyReason::InsideClones),
        "through a junction"
    );
    if let Some(short) = crate::fixture::short_name(&clone) {
        assert_eq!(
            reason_of(&lab, &short),
            Some(ReadOnlyReason::InsideClones),
            "8.3 name"
        );
    } else {
        skip("T-P2.2-68 8.3 row", "this volume has no 8.3 names");
    }
    same_snap(&before, &snap(&lab.svwt), "svwt");
    std::fs::remove_dir(&lnk).expect("drop junction");
}

/// T-P2.2-70: `init_repo` runs `git init` as the user's own would; the empty clone gets the folder's non-ignored, non-secret files (N3, M1, C1, C2, W5).
#[test]
fn t70_init_repo() {
    let lab = Lab::new("t70");
    lab.put("a.txt", "a\n");
    lab.put("sub/b.txt", "b\n");
    lab.put(".env", "S=1\n");
    lab.put("node_modules/x.js", "x\n");
    lab.put("t.swp", "swap\n");
    let before = files(&lab.repo);
    svapna_agent::workspace::init_repo(&lab.env, &lab.repo).expect("init");
    assert!(lab.repo.join(".git").join("HEAD").is_file());
    assert_eq!(files(&lab.repo), before, "init changed the user's files");
    lab.hg(&lab.repo, &["config", "user.name", "Paril Test"]);
    lab.hg(&lab.repo, &["config", "user.email", "paril@example.test"]);
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.base_commit, None);
    let baseline = rec.baseline_commit.expect("baseline");
    let tree: Vec<String> = lab.tree(&clone, &baseline).into_keys().collect();
    assert_eq!(tree, ["a.txt", "node_modules/x.js", "sub/b.txt"]);
}

/// T-P2.2-71: a bare repo and folders inside `.git` are `unsupportedRepo` (N1, Y7).
#[test]
fn t71_unsupported_repo() {
    let lab = Lab::new("t71");
    let _ = lab.r1();
    let bare = lab.base().join("bare.git");
    lab.hg(
        lab.base(),
        &["init", "-q", "--bare", &bare.display().to_string()],
    );
    for picked in [
        bare,
        lab.repo.join(".git"),
        lab.repo.join(".git").join("hooks"),
        lab.repo.join(".GIT"),
    ] {
        assert_eq!(
            reason_of(&lab, &picked),
            Some(ReadOnlyReason::UnsupportedRepo),
            "{}",
            picked.display()
        );
    }
    no_clone(&lab);
}
