//! `has_test_files` (G8): T-O4-47 to T-O4-50.

use svapna_policy::{Change, ChangeStatus, GateLists, SurfaceClass, has_test_files};

use crate::generate::{entries, entry, malformed_path, path, wild};
use crate::harness::{R0, S, property, strings};
use crate::reference::model_has_tests;

/// T-O4-47 (G8, C4, O4-A14): the table, and no answer but false with no `testFiles`.
#[test]
fn t47_has_test_files() {
    let rows: [(&[&str], bool); 18] = [
        (&["src/a.rs", "pkg/x_test.go"], true),
        (&["src/a.rs"], false),
        (&[], false),
        (&["TESTS/x"], true),
        (&["../tests/x"], false),
        (&["/tests/x"], false),
        (&["tests/a:b"], false),
        (&["tests/"], false),
        (&["tests//a"], false),
        (&["tests/a\0"], false),
        (&["", "tests/a.rs"], true),
        (&["../x", "pkg/x_test.go"], true),
        (&["crates/x/tests/a.rs"], false),
        (&["a/b/c/x_test.go"], true),
        (&["tests\\a.rs"], true),
        (&["tests./a.rs"], true),
        (&["jest.config.ts", "scripts/test.sh"], false),
        (&["tests/jest.config.js"], false),
    ];
    let none = S::def().tf(&[]);
    for (paths, want) in rows {
        assert_eq!(S::def().has_tests(paths), want, "{paths:?}");
        assert!(!none.has_tests(paths), "no testFiles, {paths:?}");
    }
    let listed = S::def().cc(&["**/jest.config.js"]);
    assert!(!listed.has_tests(&["tests/jest.config.js"]));
}

/// Whether the guard classes any of these paths, all added, as a test file.
fn guard_sees_tests(s: &S, paths: &[String]) -> bool {
    let added: Vec<Change> = paths
        .iter()
        .map(|p| Change {
            path: p.clone(),
            status: ChangeStatus::Added,
        })
        .collect();
    s.run(&added)
        .tests_and_check_config
        .iter()
        .any(|c| c.class == SurfaceClass::TestFile)
}

/// T-O4-48 (G8, C2, AGY-O4-P1, O4-A14): a path on both lists does not count, as in the guard.
#[test]
fn t48_path_on_both_lists() {
    let yml = S::empty().tf(&["**/*.yml"]).cc(&[".github/workflows/**"]);
    let rows: [(S, &[&str], bool); 5] = [
        (S::def(), &["tests/jest.config.js"], false),
        (S::def(), &["tests/jest.config.js", "tests/a.rs"], true),
        (yml.clone(), &[".github/workflows/ci.yml"], false),
        (yml, &[".github/workflows/ci.yml", "docs/a.yml"], true),
        (S::def().cc(&[]), &["tests/jest.config.js"], true),
    ];
    for (s, paths, want) in rows {
        assert_eq!(s.has_tests(paths), want, "{s:?} {paths:?}");
        assert_eq!(
            guard_sees_tests(&s, &strings(paths)),
            want,
            "{s:?} {paths:?}"
        );
    }
}

/// T-O4-49 (G8, M1 to M4, C4): it agrees with the model and the guard, and a `checkConfig` entry or a malformed path never makes it true.
#[test]
fn t49_agrees_with_the_guard() {
    property(2_000, |rng| {
        let mut s = S::empty();
        s.tf = entries(rng, 4);
        s.cc = entries(rng, 3);
        let all = [s.tf.clone(), s.cc.clone()].concat();
        let mut paths: Vec<String> = (0..rng.below(5))
            .map(|_| {
                if rng.chance(10) {
                    malformed_path(rng, &all)
                } else {
                    path(rng, &all)
                }
            })
            .collect();
        let got = has_test_files(&s.lists(), &paths);
        assert_eq!(got, model_has_tests(&s, &paths), "{s:?} {paths:?}");
        assert_eq!(got, guard_sees_tests(&s, &paths), "{s:?} {paths:?}");
        let mut wider = s.clone();
        wider.cc.push(entry(rng));
        assert!(
            got || !has_test_files(&wider.lists(), &paths),
            "{wider:?} {paths:?}"
        );
        paths.push(malformed_path(rng, &all));
        assert_eq!(got, has_test_files(&s.lists(), &paths), "{s:?} {paths:?}");
    });
}

/// T-O4-49 (G8): no path string stops it.
#[test]
fn t49_arbitrary_strings() {
    property(2_000, |rng| {
        let mut s = S::empty();
        s.tf = entries(rng, 4);
        s.cc = entries(rng, 3);
        let paths: Vec<String> = (0..rng.below(4)).map(|_| wild(rng)).collect();
        std::hint::black_box(has_test_files(&s.lists(), &paths));
    });
}

/// T-O4-50 (G8, O4-Q5): its inputs are the two lists and the paths, so no clone root, run file or edit can change the answer.
#[test]
fn t50_signature() {
    let f: fn(&GateLists, &[String]) -> bool = has_test_files;
    let paths = strings(&["tests/a.rs"]);
    for root in [R0, "D:/r", ""] {
        let s = S::def().root(root).runs(&["C:/w/c1/tests/a.rs"]);
        assert!(f(&s.lists(), &paths));
    }
}
