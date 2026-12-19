//! Run files and the clone root (M5, I3, I4, Z1, Z4, Z11): T-O4-18 to T-O4-25.

use crate::harness::{S, changes, show, strings};
use crate::reference::absolute;

/// T-O4-18 (M5, C1, S21, O4-A7): a run file inside the clone is check config by exact path.
#[test]
fn t18_run_file_inside_the_clone() {
    let s = S::empty().runs(&[r"C:\w\c1\scripts\test.sh"]);
    s.each(&[
        ("M:scripts/test.sh", "cc"),
        ("D:scripts/test.sh", "cc"),
        ("A:scripts/test.sh", "cc"),
        ("T:scripts/test.sh", "cc"),
        ("M:SCRIPTS/Test.sh", "cc"),
        ("M:scripts\\test.sh", "cc"),
        ("M:scripts/test.sh.bak", "ot"),
        ("M:scripts/test", "ot"),
        ("M:other/scripts/test.sh", "ot"),
        ("M:test.sh", "ot"),
    ]);
    S::empty()
        .runs(&["C:/W/C1/Scripts/Test.sh"])
        .one("M:scripts/test.sh", "cc");
    S::def().runs(&["C:/w/c1/build.sh"]).one("A:build.sh", "cc");
}

/// T-O4-19 (M5, X2, Z4): a run file outside the clone is ignored.
#[test]
fn t19_run_file_outside_the_clone() {
    for (root, file, text) in [
        ("C:/w/c1", r"C:\other\x.sh", "M:x.sh"),
        ("C:/w/c1", "C:/w/c10/scripts/test.sh", "M:scripts/test.sh"),
        ("C:/w/c1", "C:/w/c1x/scripts/test.sh", "M:scripts/test.sh"),
        ("C:/w/c1", "D:/w/c1/scripts/test.sh", "M:scripts/test.sh"),
        ("C:/w/c1", "C:/w/scripts/test.sh", "M:scripts/test.sh"),
        ("C:/w/c10", "C:/w/c1/scripts/test.sh", "M:scripts/test.sh"),
    ] {
        S::empty().root(root).runs(&[file]).one(text, "ot");
    }
}

/// T-O4-20 (M5, A1 S2b, Z11): a run file is never a folder prefix, and a change at exactly its path is still that run file.
#[test]
fn t20_run_file_is_not_a_folder_prefix() {
    let folder = S::empty().runs(&[r"C:\w\c1\src"]);
    folder.each(&[
        ("M:src/lib.rs", "ot"),
        ("D:src/a/b.rs", "ot"),
        ("A:src/new.rs", "ot"),
        ("T:src", "cc"),
    ]);
    for root in [r"C:\w\c1", "C:/w/c1/"] {
        S::empty()
            .runs(&[root])
            .each(&[("M:src/lib.rs", "ot"), ("M:a", "ot")]);
    }
    S::empty()
        .runs(&["C:/w/c1/scripts/test.sh"])
        .each(&[("M:scripts/test.sh/x", "ot"), ("M:scripts", "ot")]);
}

/// T-O4-21 (Z1, I4, X8): the script path as the command names it is a run file, whatever a link there resolves to.
#[test]
fn t21_path_as_written() {
    let mut files = [
        "C:/w/c1/scripts/test.sh",
        "C:/w/c1/node_modules/.bin/real.sh",
    ];
    S::def().runs(&files).one("D:scripts/test.sh", "cc");
    files.reverse();
    S::def().runs(&files).one("D:scripts/test.sh", "cc");
}

/// T-O4-22 (I3, Z4, N1, O4-A7): a clone root that is not an absolute path makes every change check config.
#[test]
fn t22_refused_clone_root() {
    for root in ["", "w/c1", "c1", r"..\c1", "."] {
        assert!(absolute(root).is_none(), "{root:?}");
        let s = S::def().root(root);
        s.one("M:src/lib.rs", "cc");
        let all = ["A:README.md cc", "M:src/lib.rs cc", "A:tests/new.rs cc"];
        s.is(
            &["A:README.md", "M:src/lib.rs", "A:tests/new.rs"],
            "W F+",
            &all,
            &all,
            &[],
        );
        S::empty().root(root).one("A:x", "cc");
        for runs in [&["C:/w/c1/a.sh"][..], &["C:/other/b.sh", "x"]] {
            s.clone().runs(runs).one("M:src/lib.rs", "cc");
        }
        s.is(&[], "N F-", &[], &[], &[]);
        s.clone()
            .edits(true, false, false)
            .is(&[], "W F-", &["inApp"], &[], &[]);
    }
}

/// T-O4-23 (I4, Z4, N1, O4-A7): a run file that is not an absolute path makes every change check config.
#[test]
fn t23_refused_run_file() {
    for bad in ["", "scripts/test.sh", "test.sh", r".\x.sh"] {
        assert!(absolute(bad).is_none(), "{bad:?}");
        for runs in [
            &["C:/w/c1/ok.sh", bad][..],
            &[bad, "C:/w/c1/ok.sh"],
            &[bad],
            &[bad, bad],
        ] {
            let s = S::def().runs(runs);
            s.one("M:src/lib.rs", "cc");
            s.is(&[], "N F-", &[], &[], &[]);
        }
        let both = ["M:src/a.rs cc", "A:docs/b.md cc"];
        S::empty()
            .runs(&[bad])
            .is(&["M:src/a.rs", "A:docs/b.md"], "W F+", &both, &both, &[]);
    }
}

/// T-O4-24 (I3, M5, Z4, X5): the root and the run files are compared as parsed components, a trailing slash on the root included.
#[test]
fn t24_parsed_comparison() {
    for (root, file) in [
        ("C:/w/c1", r"C:\w\c1\scripts\test.sh"),
        (r"C:\w\c1", "C:/w/c1/scripts/test.sh"),
        ("c:/W/C1", r"C:\w\c1\scripts\test.sh"),
        ("C:/w/c1", r"C:/w/c1/scripts\test.sh"),
        ("C:/w/c1", "C:/w/c1/scripts./test.sh"),
        ("C:/w/c1", "C:/w/c1./scripts/test.sh"),
    ] {
        S::empty()
            .root(root)
            .runs(&[file])
            .one("M:scripts/test.sh", "cc");
        S::empty()
            .root("C:/w/c1/")
            .runs(&[file])
            .each(&[("M:scripts/test.sh", "cc"), ("M:src/a.rs", "ot")]);
    }
}

/// T-O4-25 (C1, C2, O4-Q1): a run file beats a test-file match, by its exact path only.
#[test]
fn t25_run_file_beats_a_test_file() {
    S::def().runs(&["C:/w/c1/tests/run.sh"]).each(&[
        ("A:tests/run.sh", "cc"),
        ("M:tests/run.sh", "cc"),
        ("A:tests/other.rs", "tf"),
    ]);
}

/// T-O4-44 (X8, N4, O4-A13): reordered and repeated list entries and run files change nothing.
#[test]
fn t44_order_and_repeats() {
    let input = changes(&["M:a.sh", "A:tests/n.rs", "M:jest.config.ts", "M:src/x.rs"]);
    let a = S::def().runs(&["C:/w/c1/a.sh", "C:/other/b.sh", "C:/w/c1/a.sh"]);
    let mut b = S::def().runs(&["C:/other/b.sh", "C:/w/c1/a.sh"]);
    b.tf = strings(&["**/*_test.go", "tests/**", "tests/**"]);
    b.cc.reverse();
    assert_eq!(show(&a.run(&input)), show(&b.run(&input)));
}
