//! Edge cases (X) and determinism (L2, N4): T-O4-04, T-O4-43, T-O4-45 and T-O4-46.

use crate::harness::{S, changes, show};

/// T-O4-04 (N6, Q14): no file name is on the surface unless the user lists it.
#[test]
fn t04_no_built_in_names() {
    let all = [
        "M:package.json",
        "M:Cargo.lock",
        "M:Cargo.toml",
        "D:.github/workflows/ci.yml",
        "M:jest.config.js",
        "M:tests/a.rs",
        "D:src/a_test.go",
        "M:pytest.ini",
        "M:Makefile",
        "M:.gitlab-ci.yml",
        "M:spec/a_spec.rb",
        "M:__tests__/a.test.ts",
    ];
    S::empty().is(&all, "N F-", &[], &[], &all);
    S::def().one("M:package.json", "ot");
}

/// T-O4-43 (X1, X9, O4-A9): with empty lists only run files, malformed paths and config edits can flag.
#[test]
fn t43_empty_surface() {
    let four = [
        "M:tests/a.rs",
        "D:jest.config.ts",
        "A:.github/workflows/ci.yml",
        "M:src/lib.rs",
    ];
    let e = S::empty();
    e.is(&four, "N F-", &[], &[], &four);
    e.clone()
        .runs(&["C:/other/x.sh"])
        .is(&four, "N F-", &[], &[], &four);
    let with = |more: &'static str| [&four[..], &[more]].concat();
    let run = "M:scripts/test.sh cc";
    e.clone().runs(&["C:/w/c1/scripts/test.sh"]).is(
        &with("M:scripts/test.sh"),
        "W F+",
        &[run],
        &[run],
        &four,
    );
    e.is(
        &with("M:a//b"),
        "W F+",
        &["M:a//b cc"],
        &["M:a//b cc"],
        &four,
    );
    e.edits(false, false, true)
        .is(&four, "W F+", &["outside"], &[], &four);
    S::def().one("M:scripts/test.sh", "ot");
}

/// T-O4-45 (L2, M3, N4, O4-A13): the same input always gives the same result, on any drive.
#[test]
fn t45_same_input_same_result() {
    let input = changes(&[
        "M:src/x.rs",
        "A:tests/n.rs",
        "D:tests/a.rs",
        "A:jest.config.ts",
        "M:scripts/test.sh",
    ]);
    let s = S::def()
        .runs(&["C:/w/c1/scripts/test.sh"])
        .edits(true, false, true);
    let first = s.run(&input);
    let lists = s.lists();
    for _ in 0..100 {
        assert_eq!(s.raw(&lists, &input), first);
    }
    assert_eq!(
        s.raw(&s.lists(), &input),
        first,
        "two surfaces from the same lists"
    );
    let moved = s
        .root("Q:/no/such/c1")
        .runs(&["Q:/no/such/c1/scripts/test.sh"]);
    assert_eq!(show(&moved.run(&input)), show(&first));
}

/// T-O4-46 (N1, D2, Z8, Z9): duplicate entries are each kept once, each classed on its own.
#[test]
fn t46_duplicates() {
    let d = S::def();
    let twice = ["M:tests/a.rs tf"; 2];
    d.is(&["M:tests/a.rs"; 2], "W F+", &twice, &twice, &[]);
    let both = ["M:tests/a.rs tf", "M:TESTS/A.RS tf"];
    d.is(&["M:tests/a.rs", "M:TESTS/A.RS"], "W F+", &both, &both, &[]);
    d.is(
        &["A:tests/a.rs", "M:TESTS/A.RS"],
        "W F+",
        &["M:TESTS/A.RS tf"],
        &["A:tests/a.rs tf", "M:TESTS/A.RS tf"],
        &[],
    );
    d.is(
        &["A:tests/a.rs"; 2],
        "AD F-",
        &[],
        &["A:tests/a.rs tf"; 2],
        &[],
    );
    let scripts = ["M:s.sh cc", "M:S.SH cc"];
    S::empty().runs(&["C:/w/c1/s.sh"]).is(
        &["M:s.sh", "M:S.SH", "M:src/x.rs", "M:src/x.rs"],
        "W F+",
        &scripts,
        &scripts,
        &["M:src/x.rs"; 2],
    );
}
