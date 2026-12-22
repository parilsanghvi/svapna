//! The fixtures' own controls, and the no-network rule (T-M1-01, 02).

use std::path::Path;

use crate::h::{Lab, put, slash};

/// T-M1-01: each memory-repo plant has its effect on a plain git with no svapna guard, so a guarded case can't pass by accident.
#[test]
fn t01_the_plants_work_without_the_guards() {
    let lab = Lab::new("t01");
    let good = std::fs::read_to_string(lab.config()).expect("config");
    let commit = lab.mem.commit.clone();
    let update = |args: &[&str]| {
        lab.clear_marks();
        let mut all = args.to_vec();
        all.extend(["update-ref", "refs/svapna/kept/9", commit.as_str()]);
        lab.hg(&all);
        lab.hg(&["update-ref", "-d", "refs/svapna/kept/9"]);
        let marks = lab.marks();
        lab.clear_marks();
        marks.contains(&"reference-transaction".to_owned())
    };
    let hooks = lab.dir.join("hooks");
    lab.put_hook(&hooks, "reference-transaction");
    let line = format!("[core]\n\thooksPath = {}\n", slash(&hooks));
    assert!(!update(&[]), "a good repo runs nothing");
    put(&lab.config(), format!("{good}{line}"));
    assert!(update(&[]), "a hooks path in config");
    let included = lab.dir.join("included.gitconfig");
    put(&included, line);
    put(
        &lab.config(),
        format!("{good}[include]\n\tpath = {}\n", slash(&included)),
    );
    assert!(update(&[]), "an included config");
    put(&lab.config(), &good);

    let inside = lab.repo().join("hooks");
    lab.put_hook(&inside, "reference-transaction");
    let own = format!("core.hooksPath={}", slash(&inside));
    assert!(update(&["-c", &own]), "a hook in the repo");

    put(
        &lab.config(),
        format!(
            "{good}[gc]\n\trecentObjectsHook = \"{}\"\n",
            lab.mark("recent-objects")
        ),
    );
    let _ = lab.hg_in(&["hash-object", "-w", "--stdin"], b"loose\n");
    let _ = lab.hg_out(&["gc", "--prune=now"]);
    assert!(
        lab.marks().contains(&"recent-objects".to_owned()),
        "a gc setting in config"
    );
}

/// T-M1-01: an alternate and a replace ref each change what a plain git reads.
#[test]
fn t01_redirected_objects_are_read_without_the_guards() {
    let lab = Lab::new("t01o");
    let other = Lab::new("t01v");
    let id = other.hg_in(&["hash-object", "-w", "--stdin"], b"only elsewhere\n");
    assert!(!lab.hg_out(&["cat-file", "-e", &id]).status.success());
    put(
        &lab.repo().join("objects/info/alternates"),
        format!("{}\n", slash(&other.repo().join("objects"))),
    );
    assert_eq!(lab.hg(&["cat-file", "-p", &id]), "only elsewhere");
    lab.hg(&["replace", &lab.mem.blobs[0], &lab.mem.blobs[1]]);
    assert_eq!(
        lab.hg(&["cat-file", "-p", &lab.mem.blobs[0]]),
        "NODE-TEXT-1"
    );
}

/// T-M1-02: no file of this target opens a socket, reads a key or asks for the real profile (the $0 rule).
#[test]
fn t02_no_network_no_key_no_profile() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = vec![tests.join("m1_spy.rs")];
    files.extend(
        std::fs::read_dir(tests.join("m1_git"))
            .expect("list")
            .flatten()
            .map(|e| e.path()),
    );
    assert!(files.len() > 10);
    for file in files {
        let text = std::fs::read_to_string(&file).expect("read");
        for word in [
            concat!("std::", "net"),
            concat!("Tcp", "Stream"),
            concat!("API", "_KEY"),
            concat!("profile", "_dir"),
            concat!("temp", "_dir"),
            concat!("var(\"USER", "PROFILE"),
            concat!("var(\"HO", "ME"),
        ] {
            assert!(!text.contains(word), "{} holds {word}", file.display());
        }
    }
}
