//! The change list (H6, Z3, Z14, Z15): T-O1-30 to 32, 34 and 35.

use svapna_protocol::{ConfigChange, ConfigChangeKind as Kind, ProjectConfig, ProjectConfigState};

use crate::h::*;

fn added(field: &str, after: &str) -> ConfigChange {
    change(field, None, None, Kind::Added, None, Some(after))
}

fn removed(field: &str, before: &str) -> ConfigChange {
    change(field, None, None, Kind::Removed, Some(before), None)
}

fn changed(field: &str, before: &str, after: &str) -> ConfigChange {
    change(field, None, None, Kind::Changed, Some(before), Some(after))
}

/// The three entries of a check that was added or removed.
fn whole(list: &str, name: &str, kind: Kind, values: [&str; 3]) -> Vec<ConfigChange> {
    ["command", "folder", "timeoutMinutes"]
        .into_iter()
        .zip(values)
        .map(|(attribute, value)| {
            let (before, after) = match kind {
                Kind::Added => (None, Some(value)),
                _ => (Some(value), None),
            };
            change(list, Some(name), Some(attribute), kind, before, after)
        })
        .collect()
}

fn attribute(name: &str, attribute: &str, before: &str, after: &str) -> ConfigChange {
    change(
        "test",
        Some(name),
        Some(attribute),
        Kind::Changed,
        Some(before),
        Some(after),
    )
}

fn order(before: &str, after: &str) -> ConfigChange {
    change(
        "test",
        None,
        Some("order"),
        Kind::Changed,
        Some(before),
        Some(after),
    )
}

const UNIT: &str = "[[test]]\nname = \"unit\"\ncommand = \"pnpm test\"\n";
const E2E: &str =
    "[[test]]\nname = \"e2e\"\ncommand = \"pnpm e2e\"\nfolder = \"web\"\ntimeoutMinutes = 20\n";
const LINT: &str = "[[constraint]]\nname = \"lint\"\ncommand = \"pnpm lint\"\n";

/// T-O1-30 (H4, H6, Z3): a first file with nothing recorded is compared with the defaults.
#[test]
fn t30_first_file() {
    let b = B::new("t30");
    b.put(SMALL);
    let got = b.get();
    assert_eq!(got.status.state, ProjectConfigState::ChangedOutside);
    assert!(got.status.exists);
    assert_eq!(got.status.hash, Some(sha(SMALL.as_bytes())));
    let mut want = whole("test", "unit", Kind::Added, ["pnpm test", ".", "10"]);
    want.extend(whole("test", "e2e", Kind::Added, ["pnpm e2e", "web", "20"]));
    want.extend(whole(
        "constraint",
        "lint",
        Kind::Added,
        ["pnpm lint", ".", "10"],
    ));
    want.extend([
        changed("criteria", "", "Tests pass."),
        added("testFiles", "spec/**"),
        added("testFiles", "tests/**"),
        added("criticalPaths", "src/auth/**"),
        changed("gateRetries", "2", "3"),
    ]);
    assert_eq!(got.status.changes, Some(want));
}

/// T-O1-35 (H4, H6, H1, Z15): a deleted file is held, its values the defaults, and everything recorded is removed.
#[test]
fn t35_deleted_file() {
    let b = B::acked("t35", SMALL);
    b.remove();
    let got = b.get();
    assert_eq!(got.status.state, ProjectConfigState::ChangedOutside);
    assert!(!got.status.exists);
    assert_eq!(got.status.hash, None);
    assert_eq!(got.config, Some(ProjectConfig::default()));
    let mut want = whole("test", "unit", Kind::Removed, ["pnpm test", ".", "10"]);
    want.extend(whole(
        "test",
        "e2e",
        Kind::Removed,
        ["pnpm e2e", "web", "20"],
    ));
    want.extend(whole(
        "constraint",
        "lint",
        Kind::Removed,
        ["pnpm lint", ".", "10"],
    ));
    want.extend([
        changed("criteria", "Tests pass.", ""),
        removed("testFiles", "spec/**"),
        removed("testFiles", "tests/**"),
        removed("criticalPaths", "src/auth/**"),
        changed("gateRetries", "3", "2"),
    ]);
    assert_eq!(got.status.changes, Some(want));
    let view = b.view();
    assert_eq!(view.current, Some(ProjectConfig::default()));
    assert_eq!(view.acknowledged, Some(small()));
}

/// T-O1-31 (H6): knobs, `criteria` and `install`, in C3's order.
#[test]
fn t31_knobs_and_texts() {
    let b = B::new("t31");
    let after = SMALL
        .replace(
            "gateRetries = 3",
            "reviewMinimum = \"inspect\"\nescalation = \"showPlan\"\ngateRetries = 0\ndefaultMode = \"auto\"\ninstall = \"pnpm i\"",
        )
        .replace("Tests pass.", "Tests pass and docs build.");
    assert_eq!(
        b.changes(SMALL, &after),
        [
            changed("criteria", "Tests pass.", "Tests pass and docs build."),
            changed("install", "", "pnpm i"),
            changed("defaultMode", "ask", "auto"),
            changed("gateRetries", "3", "0"),
            changed("escalation", "ask", "showPlan"),
            changed("reviewMinimum", "auto", "inspect"),
        ]
    );
    let criteria = |v: &str| format!("v = 1\ncriteria = {v}\n");
    let same = |x: &str, y: &str| b.changes(&criteria(x), &criteria(y));
    assert_eq!(same(r#""  Tests pass.\r\n""#, r#""Tests pass.""#), []);
    assert_eq!(same(r#""a\r\nb""#, r#""a\nb  ""#), []);
    assert_eq!(
        same(r#""a\nb""#, r#""a\n\nb""#),
        [changed("criteria", "a\nb", "a\n\nb")]
    );
    let defaults = SMALL.replace(
        "gateRetries = 3",
        "gateRetries = 3\ndefaultMode = \"ask\"\nescalation = \"ask\"\ninstall = \"\"",
    );
    assert_eq!(b.changes(SMALL, &defaults), []);
}

/// T-O1-32 (H6, Z3, Z14, Z15, Z17): globs compare as sets; checks by name, case-sensitively, each attribute on its own.
#[test]
fn t32_globs_and_checks() {
    let b = B::new("t32");
    let from_small = |old: &str, new: &str| {
        assert!(SMALL.contains(old), "{old}");
        b.changes(SMALL, &SMALL.replace(old, new))
    };
    let globs = "[\"tests/**\", \"spec/**\"]";
    assert_eq!(from_small(globs, "[\"spec/**\", \"tests/**\"]"), []);
    assert_eq!(
        from_small(globs, "[\"b/**\", \"tests/**\", \"a/**\"]"),
        [
            added("testFiles", "a/**"),
            added("testFiles", "b/**"),
            removed("testFiles", "spec/**"),
        ]
    );
    assert_eq!(
        from_small("pnpm e2e", "pnpm e2e --ci"),
        [attribute("e2e", "command", "pnpm e2e", "pnpm e2e --ci")]
    );
    assert_eq!(
        from_small(
            "folder = \"web\"\ntimeoutMinutes = 20",
            "timeoutMinutes = 5\nfolder = \"app\"",
        ),
        [
            attribute("e2e", "folder", "web", "app"),
            attribute("e2e", "timeoutMinutes", "20", "5"),
        ]
    );
    assert_eq!(
        from_small(
            UNIT,
            &format!("{UNIT}folder = \".\"\ntimeoutMinutes = 10\n")
        ),
        []
    );
    let lint = ["pnpm lint", ".", "10"];
    let unit = ["pnpm test", ".", "10"];
    assert_eq!(
        from_small(LINT, ""),
        whole("constraint", "lint", Kind::Removed, lint)
    );
    for name in ["unit-fast", "Unit"] {
        let mut want = whole("test", name, Kind::Added, unit);
        want.extend(whole("test", "unit", Kind::Removed, unit));
        assert_eq!(from_small("\"unit\"", &format!("\"{name}\"")), want);
    }
    let mut want = whole("test", "lint", Kind::Added, lint);
    want.extend(whole("constraint", "lint", Kind::Removed, lint));
    assert_eq!(from_small("[[constraint]]", "[[test]]"), want);
    assert_eq!(
        from_small(&format!("{UNIT}\n{E2E}"), &format!("{E2E}\n{UNIT}")),
        [order("unit\ne2e", "e2e\nunit")]
    );
    let tests = |names: &[&str]| {
        let tables: String = names
            .iter()
            .map(|n| format!("[[test]]\nname = \"{n}\"\ncommand = \"c\"\n"))
            .collect();
        format!("v = 1\n{tables}")
    };
    let one = ["c", ".", "10"];
    assert_eq!(
        b.changes(&tests(&["a", "b"]), &tests(&["a", "c", "b"])),
        whole("test", "c", Kind::Added, one)
    );
    let mut want = whole("test", "b", Kind::Removed, one);
    want.push(order("a\nc", "c\na"));
    assert_eq!(
        b.changes(&tests(&["a", "b", "c"]), &tests(&["c", "a"])),
        want
    );
}

/// T-O1-34 (Z3, Z14, Z15, H6): the order of a mixed change list.
#[test]
fn t34_mixed_order() {
    let b = B::new("t34");
    let after = format!(
        "v = 1\ngateRetries = 3\ncriteria = \"Tests and lint pass.\"\ntestFiles = [\"B/**\", \"a/**\", \"tests/**\"]\ncriticalPaths = [\"src/auth/**\"]\ncopyIgnored = [\".env\"]\nreviewMinimum = \"approve\"\n{}{UNIT}[[test]]\nname = \"smoke\"\ncommand = \"pnpm smoke\"\n[[constraint]]\nname = \"types\"\ncommand = \"pnpm tsc\"\n",
        E2E.replace("pnpm e2e", "pnpm e2e --ci")
    );
    let mut want = vec![attribute("e2e", "command", "pnpm e2e", "pnpm e2e --ci")];
    want.extend(whole(
        "test",
        "smoke",
        Kind::Added,
        ["pnpm smoke", ".", "10"],
    ));
    want.push(order("unit\ne2e", "e2e\nunit"));
    want.extend(whole(
        "constraint",
        "types",
        Kind::Added,
        ["pnpm tsc", ".", "10"],
    ));
    want.extend(whole(
        "constraint",
        "lint",
        Kind::Removed,
        ["pnpm lint", ".", "10"],
    ));
    want.extend([
        changed("criteria", "Tests pass.", "Tests and lint pass."),
        added("testFiles", "B/**"),
        added("testFiles", "a/**"),
        removed("testFiles", "spec/**"),
        added("copyIgnored", ".env"),
        changed("reviewMinimum", "auto", "approve"),
    ]);
    assert_eq!(b.changes(SMALL, &after), want);
}
