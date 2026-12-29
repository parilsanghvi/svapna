//! Matching (M): T-O4-10 to T-O4-17 and T-O4-53.

use crate::generate::input;
use crate::harness::{S, property, show};
use crate::reference::model;

/// T-O4-10 (M1, M2, R2, O4-A6): a pattern with no slash, or only a leading `**/`, matches at any depth, the clone root included.
#[test]
fn t10_no_slash_matches_at_any_depth() {
    let s = S::empty().tf(&["*_test.go"]);
    s.each(&[
        ("M:x_test.go", "tf"),
        ("M:pkg/x_test.go", "tf"),
        ("M:a/b/c/d/e/x_test.go", "tf"),
        ("A:a/b/x_test.go", "tf"),
        ("M:x_test.go.bak", "ot"),
        ("M:x_test.gox", "ot"),
        ("M:pkg/x_test.go/y", "tf"),
    ]);
    S::empty().cc(&["jest.config.*"]).each(&[
        ("M:jest.config.ts", "cc"),
        ("M:packages/a/jest.config.js", "cc"),
        ("M:a/b/c/jest.config.mjs", "cc"),
        ("M:jest.config", "ot"),
        ("M:packages/a/jest.config.d/x.js", "cc"),
    ]);
    S::empty().tf(&["**/*_test.go"]).each(&[
        ("M:x_test.go", "tf"),
        ("A:x_test.go", "tf"),
        ("M:a/b/x_test.go", "tf"),
        ("M:x_test.gox", "ot"),
    ]);
}

/// T-O4-11 (M2, R2, O4-A6): a leading or middle slash anchors a pattern at the clone root.
#[test]
fn t11_anchored_patterns() {
    S::empty()
        .tf(&["tests/**"])
        .cc(&["/jest.config.js", ".github/workflows/**"])
        .each(&[
            ("M:tests/a.rs", "tf"),
            ("M:tests/sub/deep/b.rs", "tf"),
            ("M:crates/x/tests/a.rs", "ot"),
            ("M:jest.config.js", "cc"),
            ("M:packages/a/jest.config.js", "ot"),
            ("A:.github/workflows/ci.yml", "cc"),
            ("A:x/.github/workflows/ci.yml", "ot"),
            ("A:.github/ci.yml", "ot"),
        ]);
}

/// T-O4-12 (M4, R2, O4-A6): a pattern ending in `/` matches below a folder, never a file of that name.
#[test]
fn t12_folder_patterns() {
    S::empty().tf(&["fixtures/"]).each(&[
        ("M:a/fixtures/x", "tf"),
        ("M:fixtures/x", "tf"),
        ("M:fixtures/a/b/c.json", "tf"),
        ("A:fixtures/x", "tf"),
        ("M:fixtures", "ot"),
        ("M:a/fixtures", "ot"),
        ("M:fixturesx/y", "ot"),
        ("M:x/myfixtures/y", "ot"),
    ]);
    S::empty().tf(&["tests/**"]).one("M:tests", "tf");
    S::empty().tf(&["tests/"]).one("M:tests", "ot");
}

/// T-O4-13 (M2, Z7, O4-A6): the clone root never takes part in matching.
#[test]
fn t13_the_root_is_not_matched() {
    let tf = |root: &str, entry: &str, text: &str, class: &str| {
        S::empty().root(root).tf(&[entry]).one(text, class);
    };
    let cc = |root: &str, entry: &str, text: &str, class: &str| {
        S::empty().root(root).cc(&[entry]).one(text, class);
    };
    tf(r"C:\w\fixtures", "fixtures/", "M:x.rs", "ot");
    tf(r"C:\w\fixtures", "fixtures/", "M:src/a.rs", "ot");
    tf("C:/tests", "tests/**", "M:a.rs", "ot");
    tf("C:/w/c1", "**/c1/**", "M:src/a.rs", "ot");
    tf("C:/w/c1", "**/c1/**", "M:c1/a.rs", "tf");
    cc("C:/w/c1", "**/w/**", "M:src/a.rs", "ot");
    tf("C:/w/x_test.go", "*_test.go", "M:src/a.rs", "ot");
    cc(
        "C:/w/.github/workflows",
        ".github/workflows/**",
        "M:ci.yml",
        "ot",
    );
    cc("C:/w/jest.config.d", "jest.config.*", "M:a.js", "ot");
}

/// T-O4-13 (M2, Z7, O4-A6): a pattern made only of `**` matches every change, root-level files included.
#[test]
fn t13_only_double_stars() {
    for entry in ["**/", "/**/", "**/**/", "**", "/**"] {
        S::empty()
            .tf(&[entry])
            .each(&[("M:a.rs", "tf"), ("M:x/a.rs", "tf")]);
    }
}

/// T-O4-14 (M1, S22, X5, O4-A5): matching ignores case, by the path keys' folding.
#[test]
fn t14_case() {
    S::empty().cc(&["src/auth/**"]).one("M:SRC/Auth/x", "cc");
    S::def().each(&[
        ("M:TESTS/A.RS", "tf"),
        ("D:Pkg/X_Test.GO", "tf"),
        ("M:JEST.CONFIG.TS", "cc"),
        ("A:.GitHub/Workflows/CI.yml", "cc"),
    ]);
    S::empty().tf(&["Tests/**"]).one("M:tests/a.rs", "tf");
    S::empty().tf(&["TESTS/**"]).one("A:tests/a.rs", "tf");
    S::empty().tf(&["tésts/**"]).one("M:TÉSTS/a.rs", "tf");
    S::empty().tf(&["k.rs"]).one("M:\u{212a}.rs", "tf");
}

/// T-O4-15 (M3, A2, Z8): both slashes split, trailing dots and spaces don't count, and paths come back as given.
#[test]
fn t15_lexical_keys() {
    S::def().each(&[
        ("M:tests\\a.rs", "tf"),
        ("M:tests/sub\\b.rs", "tf"),
        ("M:tests./a.rs", "tf"),
        ("M:tests /a.rs", "tf"),
        ("M:tests../a.rs", "tf"),
        ("M: tests/a.rs", "ot"),
    ]);
    S::empty().tf(&["*_test.go"]).each(&[
        ("M:pkg/x_test.go.", "tf"),
        ("M:pkg/x_test.go  ", "tf"),
        ("M:pkg/x_test.go. .", "tf"),
    ]);
    S::empty()
        .cc(&["/jest.config.js"])
        .one("M:jest.config.js.", "cc");
}

/// T-O4-16 (M1, R2): the glob characters.
#[test]
fn t16_glob_characters() {
    let rows: [(&str, &[(&str, &str)]); 7] = [
        ("test?.rs", &[("M:test1.rs", "tf"), ("M:test10.rs", "ot")]),
        (
            "[ab].rs",
            &[("M:a.rs", "tf"), ("M:B.rs", "tf"), ("M:c.rs", "ot")],
        ),
        ("src/*.rs", &[("M:src/a.rs", "tf"), ("M:src/x/a.rs", "ot")]),
        (
            "src/**/a.rs",
            &[("M:src/a.rs", "tf"), ("M:src/x/y/a.rs", "tf")],
        ),
        ("**", &[("M:anything/at/all.txt", "tf"), ("A:x", "tf")]),
        ("*", &[("M:a/b/c", "tf")]),
        ("[!ab].rs", &[("M:c.rs", "tf"), ("M:A.rs", "ot")]),
    ];
    for (entry, each) in rows {
        S::empty().tf(&[entry]).each(each);
    }
}

/// T-O4-17 (M1 to M5, C1 to C3): the guard's classes agree with the reference matcher.
#[test]
fn t17_classes_agree_with_the_reference() {
    let seen = std::cell::Cell::new([0_usize; 2]);
    property(2_000, |rng| {
        let (s, changes) = input(rng, false);
        let (got, want) = (s.run(&changes), model(&s, &changes));
        assert_eq!(show(&got), show(&want), "{s:?} {changes:?}");
        let [on, off] = seen.get();
        seen.set([on + got.tests_and_check_config.len(), off + got.rest.len()]);
    });
    let [on, off] = seen.get();
    assert!(
        on > off / 10 && off > on / 10,
        "lopsided cases: {on} on the surface, {off} off it"
    );
}

/// T-O4-53 (M1, M4, O4-T1): a bare name matches that file at any depth and, by P2.1's matcher, whatever is below a folder of that name.
#[test]
fn t53_bare_folder_names() {
    S::empty().tf(&["tests"]).each(&[
        ("M:tests", "tf"),
        ("M:a/tests", "tf"),
        ("M:tests/x.rs", "tf"),
        ("M:a/tests/x.rs", "tf"),
        ("A:tests/new.rs", "tf"),
        ("M:tests2/x.rs", "ot"),
    ]);
    S::empty()
        .cc(&["node_modules"])
        .one("M:node_modules/.bin/eslint", "cc");
    S::empty().tf(&["tests/"]).one("M:tests/x.rs", "tf");
    S::empty().tf(&["tests/**"]).one("M:tests/x.rs", "tf");
}
