//! The constructor and `validate_repo_glob` (I2, O1 C4): T-O4-05 to T-O4-07, T-O4-09 and T-O4-55.

use svapna_policy::{Decision, GateLists, RuleSet, ToolClass, validate_repo_glob};

use crate::generate::{REFUSED, any_entry, punctuation, wild};
use crate::harness::{S, property, strings};
use crate::support::path_rule;

fn constructs(tf: &[String], cc: &[String]) -> bool {
    GateLists::new(tf, cc).is_ok()
}

/// T-O4-05 (I2, N1, Z6, Z10): a refused entry fails the constructor in either list and at any place.
#[test]
fn t05_refused_entries() {
    let d = S::def();
    for e in REFUSED {
        let alone = strings(&[e]);
        assert!(!constructs(&alone, &d.cc), "testFiles {e:?}");
        assert!(!constructs(&d.tf, &alone), "checkConfig {e:?}");
        assert!(!validate_repo_glob(e), "validator {e:?}");
        for at in 0..3 {
            let mut list = strings(&["tests/**", "src/**"]);
            list.insert(at, e.to_owned());
            assert!(!constructs(&list, &d.cc), "testFiles {list:?}");
            assert!(!constructs(&d.tf, &list), "checkConfig {list:?}");
        }
    }
}

/// T-O4-05 (I2): the error names the refused entry.
#[test]
fn t05_error_names_the_entry() {
    let bad = strings(&["tests/**", "a/../b", "src/**"]);
    let err = GateLists::new(&bad, &[]).expect_err("refused");
    assert_eq!(err.entry, "a/../b");
}

/// T-O4-06 (I2, X1, W3): valid entries and empty lists construct.
#[test]
fn t06_accepted_entries() {
    for e in [
        "tests/**",
        "**/*_test.go",
        "jest.config.*",
        ".github/workflows/**",
        "/jest.config.js",
        "fixtures/",
        "src/auth/**",
        "Tests/**",
        "*",
        "**",
        "[ab].rs",
        "test?.rs",
        "a\tb",
        "a\u{202e}b",
        "a\u{200b}b",
    ] {
        let alone = strings(&[e]);
        assert!(constructs(&alone, &[]) && constructs(&[], &alone), "{e:?}");
        assert!(validate_repo_glob(e), "validator {e:?}");
    }
    assert!(constructs(&[], &[]));
    S::empty().is(&["M:a"], "N F-", &[], &[], &["M:a"]);
    let d = S::def();
    assert!(constructs(&d.tf, &d.cc));
}

/// T-O4-07 (I2, Z6): the constructor succeeds exactly when the validator accepts every entry.
#[test]
fn t07_constructor_agrees_with_the_validator() {
    property(2_000, |rng| {
        let mut list = || -> Vec<String> { (0..rng.below(11)).map(|_| any_entry(rng)).collect() };
        let (tf, cc) = (list(), list());
        let valid = tf.iter().chain(&cc).all(|e| validate_repo_glob(e));
        assert_eq!(constructs(&tf, &cc), valid, "{tf:?} {cc:?}");
    });
}

/// T-O4-07 (I2): forms the spec leaves to the validator only have to agree.
#[test]
fn t07_agreement_rows() {
    let long = "a".repeat(301);
    for e in [
        "a//b",
        "a\\\\b",
        "./a",
        "a/./b",
        "~user/x",
        "src\\auth\\**",
        &long,
    ] {
        let alone = strings(&[e]);
        assert_eq!(constructs(&alone, &[]), validate_repo_glob(e), "{e:?}");
        assert_eq!(constructs(&[], &alone), validate_repo_glob(e), "{e:?}");
    }
}

/// T-O4-09 (I2, Z6): the constructor adds no count or length cap.
#[test]
fn t09_no_caps() {
    let many: Vec<String> = (0..=200).map(|i| format!("d{i}/**")).collect();
    assert!(constructs(&many, &many));
    for n in [300, 301] {
        let e = "a".repeat(n);
        assert!(validate_repo_glob(&e), "{n} characters");
        let alone = [e];
        assert!(constructs(&alone, &alone), "{n}");
    }
}

/// T-O4-55 (O1 C4, C5, Z2, Z10, O4-A12): every form the two specs name.
#[test]
fn t55_validator_forms() {
    for e in [
        "tests/**",
        "**/*_test.go",
        ".github/workflows/**",
        "src\\auth\\**",
        "[ab].txt",
        "é/**",
        "a",
        "/jest.config.js",
        "\\jest.config.js",
        "fixtures/",
        "~name/x",
        "a~b",
        "a b/c",
        "a!b",
        "..a/b..c",
        ".env",
        "a\tb",
        "a\u{202e}b",
        "a\u{200b}b",
    ] {
        assert!(validate_repo_glob(e), "valid {e:?}");
    }
    for e in REFUSED {
        assert!(!validate_repo_glob(e), "refused {e:?}");
    }
    for e in [
        "\\\\server\\share",
        "//server/share",
        "a//b",
        "a\\\\b",
        "a/\\b",
        "a//",
        "tests/..",
        "tests\\..",
        "..\\x",
        "/../x",
        "a/~:b",
        "\u{a0}a",
        "a\n",
        "src/[]",
    ] {
        assert!(!validate_repo_glob(e), "refused {e:?}");
    }
}

/// T-O4-55 (O1 C4, C5, Z2): no string with a refused form passes, and every one that passes compiles as a path rule.
#[test]
fn t55_validator_properties() {
    property(20_000, |rng| {
        let e = if rng.chance(70) {
            punctuation(rng)
        } else if rng.chance(50) {
            any_entry(rng)
        } else {
            wild(rng)
        };
        let ok = validate_repo_glob(&e);
        let inner = e.strip_prefix(['/', '\\']).unwrap_or(&e);
        let inner = inner.strip_suffix(['/', '\\']).unwrap_or(inner);
        let mut comps = inner.split(['/', '\\']);
        let refused = e.trim().is_empty()
            || e.trim() != e
            || e.contains(':')
            || e.chars().any(|c| c.is_control() && c != '\t')
            || e.starts_with('!')
            || e == "~"
            || ["~/", "~\\", "//", "\\\\"].iter().any(|p| e.starts_with(p))
            || comps.any(|c| c.is_empty() || c == "..");
        assert!(!(ok && refused), "{e:?} passes");
        let rules = RuleSet::new(vec![path_rule(Decision::Deny, ToolClass::Read, &e)]);
        assert!(
            !ok || rules.invalid().is_empty(),
            "{e:?} passes but does not compile"
        );
    });
}
