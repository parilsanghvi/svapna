//! Links, hard links, nested repositories, placeholders and locked files stay out, and nothing outside the checkout is read: T-O2-12, 13.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::process::Command;

use serde_json::json;
use svapna_agent::seams;
use svapna_protocol::CopySkipReason;

use crate::w::*;

/// Makes junctions, a batch at a time, with one `cmd` call.
fn junctions(dir: &Path, pairs: &[(std::path::PathBuf, std::path::PathBuf)]) {
    use std::fmt::Write as _;
    let mut script = String::from("@echo off\r\n");
    for (link, target) in pairs {
        let (link, target) = (link.display(), target.display());
        let _ = write!(script, "mklink /J \"{link}\" \"{target}\" >nul\r\n");
    }
    let file = dir.join("links.cmd");
    std::fs::write(&file, script).expect("script");
    let out = Command::new("cmd").arg("/d").arg("/c").arg(&file).output();
    assert!(out.expect("cmd").status.success());
    for (link, _) in pairs {
        let meta = std::fs::symlink_metadata(link).expect("the junction");
        assert!(meta.file_type().is_symlink(), "{}", link.display());
    }
}

/// T-O2-12: a pnpm-style `node_modules` gives its junctions and hard links as skips and none of their content; a nested repository, a placeholder and a locked file are skipped with their reasons; the checkout and what the links point at are untouched (I4, N2, K2-7).
#[test]
fn t12_left_out() {
    let w = W::new("t12");
    let r = w.lab.repo.clone();
    std::fs::remove_dir_all(r.join("node_modules")).expect("clear");
    let store = w.lab.base().join("store");
    let mut pairs = Vec::new();
    let mut want = Vec::new();
    for i in 0..10 {
        let real = format!("node_modules/.pnpm/p{i}@1/node_modules/p{i}");
        for j in 0..2 {
            let name = format!("f{i}-{j}.js");
            let kept = put(&store, &name, "store\n");
            std::fs::create_dir_all(r.join(&real)).expect("mkdir");
            std::fs::hard_link(kept, r.join(&real).join(&name)).expect("hard link");
            want.push((format!("{real}/{name}"), CopySkipReason::HardLink));
        }
        let link = format!("node_modules/p{i}");
        pairs.push((r.join(&link), r.join(&real)));
        want.push((link, CopySkipReason::Link));
    }
    w.lab.put("out/cache/plain.txt", "plain\n");
    w.lab.put("out/last.txt", "last\n");
    w.lab.put("out/sub/.git/HEAD", "ref: refs/heads/x\n");
    w.lab.put("out/sub/in.txt", "nested\n");
    w.lab.put("out/locked.bin", "locked\n");
    let cloud = w.lab.put("out/cloud.dat", "cloud\n");
    let attrib = Command::new("attrib").arg("+O").arg(&cloud).output();
    assert!(attrib.expect("attrib").status.success());
    pairs.push((r.join("out/away"), w.lab.victim.clone()));
    pairs.push((r.join("gen-big"), w.lab.victim.clone()));
    w.lab.put(".venv/x", "x\n");
    pairs.push((r.join(".venv/away"), w.lab.victim.clone()));
    junctions(w.lab.base(), &pairs);
    want.push(("out/away".to_owned(), CopySkipReason::Link));
    want.push(("out/cloud.dat".to_owned(), CopySkipReason::OnlineOnly));
    want.push(("out/locked.bin".to_owned(), CopySkipReason::Locked));
    want.push(("out/sub".to_owned(), CopySkipReason::NestedRepo));
    if symlink_file(&r.join("out/cache/lnk.txt"), &w.lab.victim.join("v.txt")) {
        want.push(("out/cache/lnk.txt".to_owned(), CopySkipReason::Link));
    } else {
        skip("T-O2-12", "this machine can't make a symbolic link");
    }
    want.push(("gen-big".to_owned(), CopySkipReason::Link));
    let before = (snap(&r), snap(&w.lab.victim), snap(&store));
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(r.join("out/locked.bin"))
        .expect("hold the file");
    let done = w.copy(&["node_modules/", "out/", "gen-big"]);
    drop(held);
    let mut got: Vec<(String, CopySkipReason)> = done
        .skips()
        .into_iter()
        .map(|(path, reason)| (path.to_owned(), reason))
        .collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, want);
    assert_eq!(done.items(), ["packages/a/node_modules", "out"]);
    let clone = done.clone();
    let out: Vec<String> = sizes(&clone, "out").into_keys().collect();
    assert_eq!(out, ["out/cache/plain.txt", "out/last.txt"]);
    for name in ["node_modules", "gen-big", ".venv"] {
        assert!(!clone.join(name).exists(), "{name}");
    }
    same_snap(&before.0, &snap(&r), "the checkout");
    same_snap(&before.1, &snap(&w.lab.victim), "the victim");
    same_snap(&before.2, &snap(&store), "the store");
}

/// T-O2-12: a listed folder that is a junction, or lies below one, is one skip and its target is never copied (I4, N2).
#[test]
fn t12_listed_junction() {
    let w = W::new("t12j");
    let r = w.lab.repo.clone();
    std::fs::remove_dir_all(r.join("node_modules")).expect("clear");
    let elsewhere = w.lab.base().join("elsewhere");
    put(&elsewhere, "a.js", "ELSEWHERE\n");
    put(&elsewhere, "node_modules/b.js", "ELSEWHERE\n");
    let pairs = [
        (r.join("node_modules"), elsewhere.clone()),
        (r.join("linked"), elsewhere.clone()),
    ];
    junctions(w.lab.base(), &pairs);
    let before = snap(&elsewhere);
    for glob in ["node_modules/", "node_modules", "node_modules/**", "**"] {
        let done = w.copy(&[glob]);
        let links: Vec<_> = done
            .skips()
            .into_iter()
            .filter(|s| s.0.starts_with("node_modules"))
            .collect();
        assert_eq!(links, [("node_modules", CopySkipReason::Link)], "{glob}");
        assert!(
            done.skips().iter().all(|s| s.1 == CopySkipReason::Link),
            "{glob}: {:?}",
            done.skips()
        );
        let got = files(&done.clone());
        assert!(got.values().all(|b| b != b"ELSEWHERE\n"), "{glob}");
        assert!(!done.clone().join("node_modules").exists(), "{glob}");
        assert!(!done.clone().join("linked").exists(), "{glob}");
    }
    same_snap(&before, &snap(&elsewhere), "the target");
}

/// T-O2-13: a junction that appears in the clone before the copy is never written through (I4, N2).
#[test]
fn t13_link_in_the_clone() {
    let w = W::new("t13");
    let chat = w.lab.chat();
    let planted = w.lab.svwt.join(chat.short()).join("node_modules");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "ls-files", "arg": "--ignored", "after": [{ "junction": [planted, w.lab.victim] }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let before = snap(&w.lab.victim);
    let done = w.attempt_for(&env, &chat, 0, &|| listing(&["node_modules/", ".env"]));
    let meta = std::fs::symlink_metadata(&planted).expect("the junction");
    assert!(meta.file_type().is_symlink(), "the junction was replaced");
    same_snap(&before, &snap(&w.lab.victim), "the victim");
    let items = ["packages/a/node_modules", ".env", "config/.env"];
    assert_eq!(done.items(), items);
    let skips = done.skips();
    assert!(!skips.is_empty());
    assert!(skips.iter().all(|s| s.0.starts_with("node_modules")));
}

/// T-O2-12: a folder swapped for a junction after the scan, while its item is copied, gives nothing from behind it (I4, N2).
#[test]
fn t12_swapped_during_the_copy() {
    let w = W::new("t12s");
    let r = w.lab.repo.clone();
    w.lab.put("node_modules/zz/v.txt", "mine\n");
    w.lab.put("node_modules/zz/.ssh/id_rsa", "mine\n");
    let (zz, aside) = (r.join("node_modules/zz"), w.lab.base().join("aside"));
    let pairs = [(zz.clone(), w.lab.victim.clone())];
    let base = w.lab.base().to_path_buf();
    let mut swapped = false;
    seams::set_ignored_copy_fault(Some(Box::new(move |_| {
        if !swapped {
            swapped = true;
            std::fs::rename(&zz, &aside).expect("move the folder aside");
            junctions(&base, &pairs);
        }
        None
    })));
    let before = snap(&w.lab.victim);
    let done = w.attempt(&w.lab.env, &listing(&["node_modules/"]));
    seams::set_ignored_copy_fault(None);
    assert_eq!(
        done.skips(),
        [
            ("node_modules/zz/.ssh/id_rsa", CopySkipReason::Link),
            ("node_modules/zz/v.txt", CopySkipReason::Link),
        ]
    );
    assert!(!done.clone().join("node_modules/zz").exists());
    assert!(done.clone().join("node_modules/p0/f0.js").is_file());
    same_snap(&before, &snap(&w.lab.victim), "the victim");
}
