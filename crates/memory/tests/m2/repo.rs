//! The checker as the hook of a real `MemoryRepo`: what it refuses is never stored (T-M2-05, 06, 11, 12, 47, 50, 52).

use std::time::Duration;

use svapna_memory::{Change, Hash, MemoryError, NodeId, Problem, StateName, UnavailableReason};

use crate::build::*;
use crate::h::{files_below, log_lines, snap};
use crate::judge::*;
use crate::lab::*;
use crate::nodes::ROOT_USER;
use crate::rows::{KNOWN, ROWS};
use crate::secrets::{RV1, RV6, seen_in};
use crate::valid::*;

const A2_AT: &str = "PA/nodes/aaaaaaa2";

#[test]
fn t05_every_problem_blocks() {
    let base = base();
    let home = Home::holding("m2-blocks", &base);
    let (at, objects) = (home.at(), home.objects());
    let tmp = home.lab.home.join("memory-tmp");
    let touched = || {
        let data = std::fs::metadata(&tmp).expect("memory-tmp");
        data.modified().expect("a time")
    };
    let before = touched();
    for (code, change) in ROWS {
        let next = base.with(change);
        let got = refused(home.write(&base, &next, KNOWN));
        assert!(
            got.iter().any(|problem| problem.code == *code),
            "{code}: {got:?}"
        );
        assert_eq!(home.steps(), [], "{code}");
        assert_eq!(home.hook.take().len(), 1, "{code}");
        for problem in &got {
            assert_leaks_nothing(problem, KNOWN);
        }
    }
    assert_eq!(touched(), before, "no temp file was made");
    assert_eq!(files_below(&tmp), []);
    assert_eq!(home.objects(), objects);
    home.assert_ok("after the refusals", at);

    let next = base.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    let commit = home.write(&base, &next, KNOWN).expect("a write");
    home.assert_ok("a good write", commit);
    assert!(home.objects().len() > objects.len());
}

#[test]
fn t05_the_rows_cover_every_code() {
    let base = base();
    assert_valid(&base);
    for (code, change) in ROWS {
        let next = base.with(change);
        let got = check(&next, Some(&base), KNOWN);
        assert!(got.iter().any(|p| p.code == *code), "{code}: {got:?}");
    }
}

#[test]
fn t06_what_m1_refuses_never_reaches_the_checker() {
    let base = base();
    let home = Home::holding("m2-parse", &base);
    let long = format!("title = \"{}\"", "t".repeat(81));
    let good = String::from_utf8(base.0[&full(A2_AT)].clone()).expect("text");
    let titled = good.replace("title = \"PA two\"", &long);
    assert_ne!(titled, good);
    let keyed = titled.replace("pinned = false", "pinned = false\nextra = 1");
    let rows = [
        keyed.replace('\n', "\r\n"),
        keyed,
        titled.replace('\n', "\r\n"),
    ];
    for bytes in rows {
        let next = base.with(|t| t.raw(A2_AT, bytes));
        let got = home.write(&base, &next, &[]);
        let Err(MemoryError::NotCanonical { path, .. }) = got else {
            panic!("expected notCanonical, got {got:?}");
        };
        assert_eq!(short(&path), A2_AT);
        assert_eq!(home.hook.take().len(), 0);
    }
}

#[test]
fn t11_a_lookup_asks_the_repo_for_nothing() {
    let base = base();
    let mut home = Home::holding("m2-lookup", &base);
    let checker = home.hook.real();
    home.restart();
    let hit = Hash::of_object("blob", &base.0[&full(A2_AT)]);
    let node = base.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    let unseen = home.lab.object("blob", &node.0[&full(A2_AT)]);
    let nowhere = Hash::of(&[b"in no tree"]);
    let look = || {
        let header = checker.header(hit).expect("a hit");
        assert_eq!(header.node.title, "PA two");
        assert!(checker.header(unseen).is_none());
        assert!(checker.header(nowhere).is_none());
    };
    let reader = home.repo().reader();
    let before = (
        reader.starts(),
        reader.process_ids(),
        home.hook.take().len(),
    );
    look();
    assert_eq!(
        (reader.starts(), reader.process_ids()),
        (before.0, before.1)
    );
    assert_eq!(before.2, 1, "the start check");
    drop(reader);
    // With the repo closed and gone, the same answers can't have come from it.
    home.close();
    std::fs::remove_dir_all(home.lab.repo()).expect("the repo goes");
    look();
}

#[test]
fn t11_a_write_to_500_nodes_is_checked_in_time() {
    let mut tree = base();
    tree.grow("PC", 'c', 500);
    let home = Home::holding("m2-time", &tree);
    let mut best = Duration::MAX;
    for k in 0..3 {
        let at = format!("PC/nodes/{}", nth('c', 100 + k));
        let next = tree.with(|t| t.edit(&at, |node| node.summary = "new".to_owned()));
        home.write(&tree, &next, &[]).expect("a write");
        tree = next;
        let calls = home.hook.take();
        assert_eq!(calls.len(), 1);
        best = best.min(calls[0].took);
    }
    println!("a check of one change to 500 nodes took {best:?}; the target is 50 ms");
    assert!(best <= Duration::from_secs(2), "{best:?}");
}

#[test]
fn t12_a_blob_that_has_gone() {
    let first = base();
    let home = Home::holding("m2-corrupt", &first);
    // After a write the repo keeps the tree's list, so only the checker reads the blob.
    let base = first.with(|t| t.edit("PB/nodes/bbbbbbb1", |node| node.title.push('x')));
    home.write(&first, &base, &[]).expect("a write");
    home.hook.take();
    home.steps();
    let lost = home.lab.id_at(home.at(), full(A2_AT).as_str());
    // A new checker has read nothing yet, so it needs the blob.
    home.hook.real();
    std::fs::remove_file(home.lab.loose(lost)).expect("the blob goes");
    let next = base.with(|t| t.edit("PA/nodes/aaaaaaa1", |node| node.immune = true));
    let got = home.write(&base, &next, &[]);
    assert!(
        matches!(got, Err(MemoryError::Unavailable { .. })),
        "{got:?}"
    );
    let calls = home.hook.take();
    assert_eq!(calls.len(), 1);
    assert_eq!(briefs(&calls[0].found), ["PA/nodes/aaaaaaa2 unreadable"]);
    let status = home.repo().status();
    assert_eq!(status.state, StateName::Unavailable);
    assert_eq!(status.reason, Some(UnavailableReason::CorruptObject));
    assert_eq!(home.steps(), []);
}

#[test]
fn t47_a_token_as_an_evidence_project_leaks_nowhere() {
    let base = base();
    let home = Home::holding("m2-tenant", &base);
    let next = seen_in(&[RV6]);
    let known = [("TENANT_TOKEN", RV6)];
    let (got, lines) = log_lines(|| home.write(&base, &next, &known));
    let error = got.as_ref().expect_err("a refusal");
    let said = format!("{error} {error:?} {error:#?} {lines:?}");
    assert!(!said.contains(RV6), "{said}");
    assert!(
        !lines.is_empty() && !lines.concat().contains("TENANT_TOKEN"),
        "{lines:?}"
    );
    let want = ["user/nodes/vvvvvvv2 secret project #0 TENANT_TOKEN"];
    assert_eq!(briefs(&refused(got)), want);
}

#[test]
fn t50_a_secret_is_never_stored() {
    let base = base();
    let home = Home::holding("m2-secret", &base);
    let next = base.with(|t| {
        t.add("PA/nodes/k3m9q2xa", n("New"));
        t.edit("PA/nodes/k3m9q2xa", |node| {
            node.body = format!("has {RV1}\n");
        });
        t.join("PA/nodes/aaaaaaa2", opens([N1]));
    });
    let (at, live, objects) = (home.at(), home.live(), home.objects());
    let state = std::fs::read(home.state_file()).expect("the state file");
    let (got, lines) = log_lines(|| home.write(&base, &next, KNOWN));
    let want = ["PA/nodes/k3m9q2xa secret body GITHUB_TOKEN"];
    assert_eq!(briefs(&refused(got)), want);
    assert_eq!(
        (home.at(), home.live(), home.objects()),
        (at, live, objects)
    );
    assert_eq!(
        std::fs::read(home.state_file()).expect("the state file"),
        state
    );
    assert_eq!(home.steps(), []);
    let all = home.lab.hg(&["cat-file", "--batch-all-objects", "--batch"]);
    assert!(all.contains("PA two"), "the objects were read");
    assert!(!all.contains(RV1));
    assert!(
        !lines.is_empty() && !lines.concat().contains(RV1),
        "{lines:?}"
    );
    for (path, bytes) in files_below(&home.lab.home) {
        let holds = bytes.windows(RV1.len()).any(|part| part == RV1.as_bytes());
        assert!(!holds, "{}", path.display());
    }
}

#[test]
fn t52_a_start_check_shows_no_title() {
    let next = base().with(|t| t.add("PA/nodes/k3m9q2xa", n("A clean title")));
    let mut home = Home::new("m2-start");
    home.write(&Files::default(), &next, &[]).expect("the seed");
    home.hook.real();
    home.restart();
    let status = home.repo().status();
    let Some(UnavailableReason::StartCheckFailed { problems }) = status.reason else {
        panic!("expected startCheckFailed, got {status:?}");
    };
    assert_eq!(briefs(&problems), ["PA/nodes/k3m9q2xa orphan"]);
    let Problem { id, title, .. } = &problems[0];
    assert_eq!((id.as_ref().map(NodeId::as_str), title), (Some(N1), &None));
}

#[test]
fn t110_one_line_for_a_check_that_fails() {
    let base = base();
    let home = Home::holding("m2-log", &base);
    let next = base.with(|t| {
        t.edit(A2_AT, |node| {
            node.title = format!("NODE-TEXT {RV1}");
            node.summary = "s".repeat(201);
            node.open_when.clear();
            node.immune = true;
            node.code_refs = vec![code_ref("REF-TEXT/.env")];
        });
        t.join(A2_AT, opens([NOWHERE, NOWHERE]));
        t.add("PA/nodes/k3m9q2xa", n("Alone"));
    });
    let before = snap(&home.lab.home);
    let (got, lines) = log_lines(|| home.write(&base, &next, KNOWN));
    let got = briefs(&refused(got));
    let want = [
        ("duplicateLink", 1),
        ("empty", 1),
        ("linkTargetMissing", 2),
        ("orphan", 1),
        ("reservedField", 1),
        ("secret", 1),
        ("secretRefPath", 1),
        ("tooLong", 1),
    ];
    let count = |code| codes(&got).iter().filter(|got| **got == code).count();
    assert_eq!(want.map(|(code, _)| (code, count(code))), want, "{got:?}");
    let ours: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("codes="))
        .collect();
    let [line] = ours[..] else {
        panic!("one line: {lines:?}");
    };
    for (code, count) in want {
        assert!(
            line.contains(&format!("{code:?}: {count}")),
            "{code}: {line}"
        );
    }
    assert!(line.contains(A2) && line.contains(N1), "{line}");
    let all = lines.concat();
    for text in ["NODE-TEXT", "REF-TEXT", ".env", RV1, "GITHUB_TOKEN", "sss"] {
        assert!(!all.contains(text), "{text}: {all}");
    }
    assert_eq!(snap(&home.lab.home), before);

    let good = base.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    let (got, lines) = log_lines(|| home.write(&base, &good, KNOWN));
    got.expect("a write");
    assert!(
        !lines.iter().any(|line| line.contains("codes=")),
        "{lines:?}"
    );
}

#[test]
fn t109_the_checker_is_a_hook_of_the_repo() {
    use std::sync::Arc;
    use svapna_memory::{Action, Actor, MemoryChecker, MemoryPath, MemoryRepo};
    use svapna_store::SystemClock;
    use svapna_store::git::modes::GuardedGit;

    let mut home = Home::new("m2-hook");
    home.close();
    let folder = home.lab.home.clone();
    let clock: Arc<dyn svapna_store::Clock> = Arc::new(SystemClock);
    let git = Arc::new(GuardedGit::new(
        Some(crate::h::real_git()),
        folder.clone(),
        Arc::clone(&clock),
    ));
    let hook = Arc::new(MemoryChecker::new());
    let repo = MemoryRepo::open(folder, git, clock, hook, |_| ());
    let at = repo.reader().trusted_commit(crate::h::far());
    let at = at.expect("trusted").expect("a commit");
    let put = Change::Put {
        path: MemoryPath::root(scope_of("user")),
        bytes: ROOT_USER
            .replace(
                "links = []",
                &format!("links = [{{ to = \"{N1}\", rel = \"open\" }}]"),
            )
            .into(),
    };
    let got = repo.write(&[put], at, &inputs(&[]), Actor::User, Action::Create);
    assert_eq!(
        briefs(&refused(got)),
        ["user/root linkTargetMissing #0 ->k3m9q2xa"]
    );
}
