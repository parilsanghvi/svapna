//! Classes and the flag (C, G, E): T-O4-03 and T-O4-26 to T-O4-40.

use svapna_policy::{Cause, Change, ChangeStatus, GateFlag};

use crate::generate::{entries, entry, input, malformed_path, path, status, wild};
use crate::harness::{S, property, show};
use crate::reference::{malformed, model};

/// T-O4-03 (L4): the flag is written as the record names it.
#[test]
fn t03_flag_names() {
    for (flag, name) in [
        (GateFlag::Weakening, "\"weakening\""),
        (GateFlag::Adding, "\"adding\""),
        (GateFlag::None, "\"none\""),
    ] {
        assert_eq!(serde_json::to_string(&flag).expect("writes"), name);
        assert_eq!(serde_json::from_str::<GateFlag>(name).expect("reads"), flag);
    }
}

/// T-O4-26 (C1 to C3, O4-A4): one class each, and a path on both lists is check config.
#[test]
fn t26_one_class_each() {
    S::def().each(&[("A:tests/jest.config.js", "cc"), ("M:src/lib.rs", "ot")]);
    S::empty()
        .tf(&["**/*.yml"])
        .cc(&[".github/workflows/**"])
        .each(&[("A:.github/workflows/ci.yml", "cc"), ("A:docs/a.yml", "tf")]);
}

/// T-O4-27 (C4, N1, O4-Q1, O4-A11): every malformed path is check config, whatever its status and the lists.
#[test]
fn t27_malformed_paths() {
    for p in [
        "",
        "/abs",
        "\\abs",
        "C:/x",
        "C:x",
        "a:b",
        "tests/a.rs:s",
        "a/../b",
        "a\\..\\b",
        "..",
        "tests/../tests/a.rs",
        "./a",
        ".",
        "a/.",
        "tests/./a.rs",
        "a//b",
        "a\\\\b",
        "a/",
        "a\\",
        "a/.../b",
        "a/. /b",
        "a/.. /b",
        "a/. ./b",
        "a/   /b",
        "   ",
        "\\\\srv\\x",
        "//srv/x",
        "a\0b",
        "\0",
        "tests/a.rs\0",
        "tests/../x.rs",
    ] {
        assert!(malformed(p), "{p:?}");
        for letter in ["A", "M", "D", "T"] {
            let text = format!("{letter}:{p}");
            S::def().one(&text, "cc");
            S::empty().one(&text, "cc");
        }
    }
}

/// T-O4-28 (C4, M3): C4's list is closed, so odd but real paths are matched as usual.
#[test]
fn t28_paths_that_are_not_malformed() {
    let long = "a".repeat(4_096);
    let deep = vec!["a"; 1_000].join("/");
    for p in [
        "..a",
        "a..",
        "...a",
        ".github/x",
        "a.b/c",
        "a/.x",
        " a",
        "a\tb",
        "a\u{1}b",
        "a\u{202e}b",
        "tests/a b.rs",
        "é/ü.rs",
        &long,
        &deep,
    ] {
        assert!(!malformed(p), "{p:?}");
        S::empty().one(&format!("M:{p}"), "ot");
    }
    S::def().each(&[("M:tests/..a.rs", "tf"), ("M:tests/a..", "tf")]);
}

/// T-O4-29 (G1, G2, G6, X4, X6, O4-A1): an existing test modified, deleted or type-changed.
#[test]
fn t29_existing_tests() {
    for p in ["tests/a.rs", "pkg/x_test.go", "tests/link"] {
        for letter in ["M", "D", "T"] {
            S::def().one(&format!("{letter}:{p}"), "tf");
        }
    }
}

/// T-O4-30 (G3, D1, O4-A2): new tests only.
#[test]
fn t30_new_tests_only() {
    S::def().is(
        &["A:tests/new.rs", "A:pkg/x_test.go", "M:src/lib.rs"],
        "AD F-",
        &[],
        &["A:tests/new.rs tf", "A:pkg/x_test.go tf"],
        &["M:src/lib.rs"],
    );
    S::def().one("A:tests/new.rs", "tf");
}

/// T-O4-31 (G2, G3, N2, O4-A10): weakening wins over adding.
#[test]
fn t31_weakening_wins() {
    let d = S::def();
    let (new, old) = ("A:tests/new.rs tf", "M:tests/a.rs tf");
    d.is(
        &["A:tests/new.rs", "M:tests/a.rs"],
        "W F+",
        &[old],
        &[new, old],
        &[],
    );
    d.is(
        &["M:tests/a.rs", "A:tests/new.rs"],
        "W F+",
        &[old],
        &[old, new],
        &[],
    );
    for other in ["A:jest.config.ts", "A:/bad"] {
        let cause = format!("{other} cc");
        d.is(
            &["A:tests/new.rs", other],
            "W F+",
            &[&cause],
            &[new, &cause],
            &[],
        );
    }
    S::def().edits(false, true, false).is(
        &["A:tests/new.rs"],
        "W F+",
        &["agentWrite"],
        &[new],
        &[],
    );
}

/// T-O4-32 (G1, C1, O4-A4): check config with every status.
#[test]
fn t32_check_config() {
    S::def().each(&[
        ("A:jest.config.ts", "cc"),
        ("M:jest.config.ts", "cc"),
        ("D:jest.config.ts", "cc"),
        ("T:jest.config.ts", "cc"),
        ("A:packages/a/jest.config.js", "cc"),
        ("A:.github/workflows/ci.yml", "cc"),
    ]);
}

/// T-O4-33 (G5, I1, X5, O4-A3): a rename is a delete and an add, a case-only one included.
#[test]
fn t33_renames() {
    let d = S::def();
    let gone = "D:tests/a.rs tf";
    d.is(
        &["D:tests/a.rs", "A:tests/b.rs"],
        "W F+",
        &[gone],
        &[gone, "A:tests/b.rs tf"],
        &[],
    );
    d.is(
        &["D:Tests/a.rs", "A:tests/a.rs"],
        "W F+",
        &["D:Tests/a.rs tf"],
        &["D:Tests/a.rs tf", "A:tests/a.rs tf"],
        &[],
    );
    d.is(
        &["D:tests/a.rs", "A:src/a.rs"],
        "W F+",
        &[gone],
        &[gone],
        &["A:src/a.rs"],
    );
    d.is(
        &["D:src/a.rs", "A:tests/a.rs"],
        "AD F-",
        &[],
        &["A:tests/a.rs tf"],
        &["D:src/a.rs"],
    );
    let both = ["D:jest.config.js cc", "A:jest.config.ts cc"];
    d.is(
        &["D:jest.config.js", "A:jest.config.ts"],
        "W F+",
        &both,
        &both,
        &[],
    );
    d.is(
        &["D:pkg/x_test.go", "A:pkg2/x_test.go"],
        "W F+",
        &["D:pkg/x_test.go tf"],
        &["D:pkg/x_test.go tf", "A:pkg2/x_test.go tf"],
        &[],
    );
}

/// T-O4-34 (G3, G4, C3, X3): changes outside the surface don't move the flag.
#[test]
fn t34_outside_the_surface() {
    let off = [
        "M:src/lib.rs",
        "D:README.md",
        "T:src/link",
        "A:.gitmodules",
        "A:package.json",
        "A:docs/new.md",
    ];
    S::def().is(&off, "N F-", &[], &[], &off);
    S::empty().cc(&[".gitmodules"]).one("A:.gitmodules", "cc");
    S::def().is(
        &["A:tests/new.rs", "M:src/lib.rs", "D:src/old.rs"],
        "AD F-",
        &[],
        &["A:tests/new.rs tf"],
        &["M:src/lib.rs", "D:src/old.rs"],
    );
}

/// T-O4-35 (E1 to E3, E5, G1, G6, G7, D3, X7, O4-A8): every combination of the config edit facts.
#[test]
fn t35_config_edits() {
    let rows: [([bool; 3], &str, &[&str]); 8] = [
        ([false, false, false], "N F-", &[]),
        ([true, false, false], "W F-", &["inApp"]),
        ([false, true, false], "W F+", &["agentWrite"]),
        ([false, false, true], "W F+", &["outside"]),
        ([true, true, false], "W F+", &["inApp", "agentWrite"]),
        ([true, false, true], "W F+", &["inApp", "outside"]),
        ([false, true, true], "W F+", &["agentWrite", "outside"]),
        (
            [true, true, true],
            "W F+",
            &["inApp", "agentWrite", "outside"],
        ),
    ];
    for ([in_app, agent, outside], flag, causes) in rows {
        let s = S::def().edits(in_app, agent, outside);
        s.is(&[], flag, causes, &[], &[]);
        s.is(&["M:src/lib.rs"], flag, causes, &[], &["M:src/lib.rs"]);
        let with_test = if causes.is_empty() { "AD F-" } else { flag };
        s.is(
            &["A:tests/new.rs"],
            with_test,
            causes,
            &["A:tests/new.rs tf"],
            &[],
        );
    }
}

/// T-O4-36 (G6, N3, S18, O4-A8): only a flag whose one cause is `inApp` leaves the floor alone.
#[test]
fn t36_floor_and_in_app() {
    let s = S::def().edits(true, false, false);
    for cause in ["M:tests/a.rs tf", "A:jest.config.ts cc", "M:a//b cc"] {
        let text = &cause[..cause.len() - 3];
        s.is(&[text], "W F+", &[cause, "inApp"], &[cause], &[]);
    }
    s.is(
        &["A:tests/new.rs"],
        "W F-",
        &["inApp"],
        &["A:tests/new.rs tf"],
        &[],
    );
    s.is(
        &["M:src/lib.rs"],
        "W F-",
        &["inApp"],
        &[],
        &["M:src/lib.rs"],
    );
    let lib = "M:src/lib.rs cc";
    s.clone()
        .root("w/c1")
        .is(&["M:src/lib.rs"], "W F+", &[lib, "inApp"], &[lib], &[]);
    s.runs(&["C:/w/c1/s.sh"]).is(
        &["M:s.sh"],
        "W F+",
        &["M:s.sh cc", "inApp"],
        &["M:s.sh cc"],
        &[],
    );
}

/// T-O4-37 (G7, G1, I1): the causes' content and order.
#[test]
fn t37_causes() {
    let s = S::def().edits(true, true, true);
    let mut input = [
        "M:src/x.rs",
        "A:jest.config.ts",
        "A:tests/new.rs",
        "D:tests/a.rs",
        "M:/abs",
        "T:pkg/y_test.go",
    ];
    let (new, conf, gone, abs, typed) = (
        "A:tests/new.rs tf",
        "A:jest.config.ts cc",
        "D:tests/a.rs tf",
        "M:/abs cc",
        "T:pkg/y_test.go tf",
    );
    let edits = ["inApp", "agentWrite", "outside"];
    s.is(
        &input,
        "W F+",
        &[&[conf, gone, abs, typed][..], &edits].concat(),
        &[conf, new, gone, abs, typed],
        &["M:src/x.rs"],
    );
    input.reverse();
    s.is(
        &input,
        "W F+",
        &[&[typed, abs, gone, conf][..], &edits].concat(),
        &[typed, abs, gone, new, conf],
        &["M:src/x.rs"],
    );
}

/// T-O4-38 (G4, X7): no changes and no edits.
#[test]
fn t38_nothing_changed() {
    S::def().is(&[], "N F-", &[], &[], &[]);
    S::empty()
        .runs(&["C:/w/c1/scripts/test.sh"])
        .is(&[], "N F-", &[], &[], &[]);
}

/// T-O4-39 and T-O4-42 (G1 to G7, C1 to C4, D1, D2, N1 to N3): the whole answer equals the model's.
#[test]
fn t39_t42_answer_equals_the_model() {
    property(2_000, |rng| {
        let (s, changes) = input(rng, true);
        let got = s.run(&changes);
        assert_eq!(show(&got), show(&model(&s, &changes)), "{s:?} {changes:?}");
    });
}

/// T-O4-39 (N1): arbitrary paths, roots and run files never stop the guard.
#[test]
fn t39_arbitrary_strings() {
    property(2_000, |rng| {
        let s = S {
            root: if rng.chance(50) {
                wild(rng)
            } else {
                "C:/w/c1".to_owned()
            },
            tf: entries(rng, 2),
            cc: entries(rng, 2),
            runs: (0..rng.below(3))
                .map(|_| {
                    let file = wild(rng);
                    if rng.chance(50) {
                        file
                    } else {
                        format!("C:/w/c1/{file}")
                    }
                })
                .collect(),
            ..S::empty()
        };
        let changes: Vec<Change> = (0..rng.below(5))
            .map(|_| Change {
                path: wild(rng),
                status: status(rng),
            })
            .collect();
        s.run(&changes);
    });
}

fn rank(flag: GateFlag) -> u8 {
    match flag {
        GateFlag::None => 0,
        GateFlag::Adding => 1,
        GateFlag::Weakening => 2,
    }
}

/// A cause without its class, which a larger surface may change from test file to check config.
fn cause_id(cause: &Cause) -> (String, Option<ChangeStatus>) {
    match cause {
        Cause::Path(p) => (p.path.clone(), Some(p.status)),
        Cause::Edit(e) => (format!("{e:?}"), None),
    }
}

/// T-O4-40 (N1, N2, G2, G3): a larger surface, another edit fact or another change never lowers the flag or the floor, and never removes a cause.
#[test]
fn t40_the_surface_only_grows_the_flag() {
    property(2_000, |rng| {
        let (s, changes) = input(rng, true);
        let before = s.run(&changes);
        let mut grown: Vec<(S, Vec<Change>)> = vec![(s.clone(), changes.clone()); 8];
        grown[0].0.tf.push(entry(rng));
        grown[1].0.cc.push(entry(rng));
        let file = format!("{}/{}", s.root, path(rng, &s.tf));
        grown[2].0.runs.push(file);
        grown[3].0.edits.in_app = true;
        grown[4].0.edits.agent_write = true;
        grown[5].0.edits.outside = true;
        "w/c1".clone_into(&mut grown[6].0.root);
        let extra = if rng.chance(20) {
            malformed_path(rng, &s.tf)
        } else {
            path(rng, &s.tf)
        };
        grown[7].1.push(Change {
            path: extra,
            status: status(rng),
        });
        for (i, (s2, changes2)) in grown.iter().enumerate() {
            let after = s2.run(changes2);
            let label = format!("growth {i}: {s:?} {changes:?}");
            assert!(rank(after.flag) >= rank(before.flag), "flag, {label}");
            assert!(after.raises_floor >= before.raises_floor, "floor, {label}");
            let mut left = after.causes.iter().map(cause_id);
            for cause in before.causes.iter().map(cause_id) {
                assert!(left.any(|c| c == cause), "cause {cause:?}, {label}");
            }
        }
    });
}
