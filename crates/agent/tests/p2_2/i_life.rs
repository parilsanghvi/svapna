//! A chat's whole life against the checkout (M1; A1, A13): T-P2.2-104 (a, b), 106, 107.

use svapna_agent::workspace::{Unbrought, check_unbrought};

use crate::h::*;

/// T-P2.2-106, 61: create, two commits, a discard and the delete check leave the checkout byte-identical, marker hooks silent (A1, M1, M7, G1, G2).
#[test]
fn t106_checkout_untouched() {
    let lab = Lab::new("t106");
    let _ = lab.r1();
    lab.u();
    lab.plant_checkout_hooks();
    let m = lab.markers.join("fsmon.sh");
    std::fs::write(&m, lab.marker_script("checkout-fsmonitor")).expect("marker");
    lab.hg(
        &lab.repo,
        &[
            "config",
            "core.fsmonitor",
            &format!("sh '{}'", m.display().to_string().replace('\\', "/")),
        ],
    );
    lab.hg(&lab.repo, &["config", "core.untrackedCache", "true"]);
    let before = snap(&lab.repo);
    let victim = snap(&lab.victim);
    let (chat, rec, clone) = lab.ready();
    same_snap(&before, &snap(&lab.repo), "after create");
    let b0 = rec.baseline_commit.clone().expect("baseline");
    put(&clone, "g.txt", "one\n");
    let r1 = lab.commit(&chat, Some(&b0), "one").expect("one");
    lab.record_task(&chat, "t1", Some(&b0), &r1);
    let c1 = r1.commit.clone().expect("c1");
    same_snap(&before, &snap(&lab.repo), "after a commit");
    put(&clone, "f.txt", "dropped\n");
    lab.discard(&chat, Some(&c1)).expect("discard");
    same_snap(&before, &snap(&lab.repo), "after a discard");
    put(&clone, "f.txt", "three\n");
    let r3 = lab.commit(&chat, Some(&c1), "three").expect("three");
    lab.record_task(&chat, "t3", Some(&c1), &r3);
    assert!(matches!(
        check_unbrought(&lab.env, &lab.store, &chat),
        Unbrought::Kept { .. }
    ));
    same_snap(&before, &snap(&lab.repo), "after the delete check");
    same_snap(&victim, &snap(&lab.victim), "victim");
    lab.no_marker();
}

/// T-P2.2-107 (b): a stale `index.lock` in the checkout doesn't stop the clone and is left alone (M1, G2).
#[test]
fn t107_stale_index_lock() {
    let lab = Lab::new("t107");
    let _ = lab.r1();
    lab.u();
    std::fs::write(lab.repo.join(".git").join("index.lock"), "").expect("lock");
    let before = snap(&lab.repo);
    let (_, _, clone) = lab.ready();
    assert!(clone.join("untracked.txt").is_file());
    same_snap(&before, &snap(&lab.repo), "checkout");
}

/// T-P2.2-104 (a, b, d): a task commit cherry-picks cleanly when the user's copied-in change is committed or his own changes touch other files; the picked patch id is the recorded one (A13, K5, K7).
#[test]
fn t104_cherry_pick_back() {
    for variant in [
        "a user committed his change",
        "b other files dirty",
        "d two in order",
    ] {
        let lab = Lab::new("t104");
        let _ = lab.r1();
        let f = lines(40);
        lab.put("f.txt", f.replacen("line 1\n", "line 1 by the user\n", 1));
        if variant.starts_with('b') {
            lab.hg(&lab.repo, &["commit", "-q", "-am", "user"]);
        }
        let (chat, rec, clone) = lab.ready();
        let b0 = rec.baseline_commit.clone().expect("baseline");
        let edited = read(&clone.join("f.txt"));
        let text = String::from_utf8(edited).expect("utf8").replacen(
            "line 30\n",
            "line 30 by the task\n",
            1,
        );
        put(&clone, "f.txt", &text);
        put(&clone, "g.txt", "task g\n");
        let c = lab.commit(&chat, Some(&b0), "task").expect("commit");
        let commit = c.commit.clone().expect("commit");
        let mut picks = vec![commit.clone()];
        if variant.starts_with('d') {
            put(&clone, "g.txt", "task g again\n");
            let c2 = lab.commit(&chat, Some(&commit), "task two").expect("two");
            picks.push(c2.commit.expect("c2"));
        }
        if variant.starts_with('a') || variant.starts_with('d') {
            lab.hg(&lab.repo, &["commit", "-q", "-am", "the user's own change"]);
        }
        if variant.starts_with('b') {
            lab.put("h.txt", "dirty\n");
            lab.hg(&lab.repo, &["add", "h.txt"]);
            lab.hg(&lab.repo, &["commit", "-q", "-m", "h"]);
            lab.put("h.txt", "dirty again\n");
        }
        lab.hg(
            &lab.repo,
            &["fetch", "-q", &clone.display().to_string(), "HEAD"],
        );
        for p in &picks {
            lab.hg(&lab.repo, &["cherry-pick", p]);
        }
        let got = String::from_utf8(read(&lab.repo.join("f.txt"))).expect("utf8");
        assert!(
            got.contains("line 1 by the user\n") && got.contains("line 30 by the task\n"),
            "{variant}"
        );
        let picked = lab.hg(
            &lab.repo,
            &["rev-parse", &format!("HEAD~{}", picks.len() - 1)],
        );
        assert_eq!(
            Some(crate::e_commit::patch_id(
                &lab,
                &lab.repo,
                Some(&format!("{picked}^")),
                &picked
            )),
            c.patch_id,
            "{variant}"
        );
        if variant.starts_with('b') {
            assert_eq!(read(&lab.repo.join("h.txt")), b"dirty again\n");
        }
    }
}

fn repo_file(rel: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// T-P2.2-105, 114 (static): the docs give both bring-back routes; versions.md records git 2.45.2; the workspace code never runs git through a shell (K5, G8, G1).
#[test]
fn t105_t114_static() {
    let readme = repo_file("README.md");
    assert!(
        readme.contains("git fetch") && readme.contains("git cherry-pick"),
        "the fetch and cherry-pick route"
    );
    assert!(readme.contains("git apply"), "the patch route");
    assert!(readme.contains("writes nothing into your checkout"));
    let versions = repo_file("docs/versions.md");
    assert!(
        versions.contains("2.45.2"),
        "versions.md lacks the minimum git version"
    );
    assert!(
        versions.to_lowercase().contains("advisor"),
        "versions.md lacks the advisory re-check"
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("workspace");
    for entry in std::fs::read_dir(&dir).expect("workspace sources") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("source");
        for shell in ["cmd.exe", "\"cmd\"", "powershell", "\"sh\"", "bash"] {
            assert!(
                !text.contains(shell),
                "{} names a shell ({shell})",
                path.display()
            );
        }
    }
}
