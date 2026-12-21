//! The rows that read paths (F3, F5, F8, I2): T-O6-15 to T-O6-20.

use svapna_policy::{Change, ChangeStatus, RepoGlobs};

use crate::gate::{S, changes, strings};
use crate::harness::{def, gate, on};

const MALFORMED: [&str; 9] = [
    "a//b", "/abs", "a/./b", "a/../b", "a/.../b", "a:b", "", "a/   /b", "a\0b",
];

/// Asserts one change against a critical list, and that O4 classes the path as check config exactly when it matches.
fn one(entries: &[&str], text: &str, critical: bool) {
    let f = on(&[text]).critical(entries);
    if critical {
        f.is(
            "inspect",
            &[&format!("criticalPath:inspect[{}]", &text[2..])],
        );
    } else {
        f.is("auto", &[]);
    }
    let guard = S::empty().cc(entries).run(&f.changes);
    assert_eq!(
        guard.raises_floor, critical,
        "matcher wins: {entries:?} {text}"
    );
}

/// T-O6-15 (F5, S22, O4 M1 to M4, O6-A3): letter case, anchoring and statuses of critical paths.
#[test]
fn t15_critical_paths() {
    for (text, critical) in [
        ("M:SRC/Auth/x", true),
        ("A:src/auth/new.rs", true),
        ("D:src/auth/token.rs", true),
        ("T:src/auth/login.rs", true),
        ("M:lib/src/auth/x.rs", false),
        ("M:src/authx/y.rs", false),
        ("M:src/auth", true),
    ] {
        one(&["src/auth/**"], text, critical);
    }
    for text in ["M:a/b/key.pem", "M:KEY.PEM"] {
        one(&["*.pem"], text, true);
    }
    for (text, critical) in [
        ("M:secrets/a.txt", true),
        ("M:x/secrets/a.txt", true),
        ("M:secrets", false),
    ] {
        one(&["secrets/"], text, critical);
    }
    one(&["/Cargo.lock"], "M:Cargo.lock", true);
    one(&["/Cargo.lock"], "M:sub/Cargo.lock", false);
}

/// T-O6-16 (F5, O4 C4, O6-Q14, O6-A3): a malformed path matches any non-empty list, and no empty one.
#[test]
fn t16_malformed_paths() {
    for path in MALFORMED {
        let text = format!("M:{path}");
        one(&["src/auth/**"], &text, true);
        on(&[&text]).critical(&[]).is("auto", &[]);
        on(&[&text])
            .critical(&[])
            .guarded(&gate())
            .is("approve", &[&format!("testChange:approve[{path}]")]);
    }
}

/// T-O6-16's clone roots (F5, O4 I3, O6-Q14): a refused root makes every change match a non-empty list, and none an empty one.
#[test]
fn t16_refused_clone_root() {
    for root in ["relative/root", "", "C:w"] {
        let mut f = on(&["M:src/app.rs", "M:README.md"]);
        root.clone_into(&mut f.root);
        f.is("inspect", &["criticalPath:inspect[src/app.rs, README.md]"]);
        f.critical(&[]).is("auto", &[]);
    }
}

/// T-O6-16's constructor row (O1 C4, O4 I2): a refused entry refuses the whole list and is named.
#[test]
fn t16_refused_entries() {
    for entry in ["", "!x", "a/../b", "C:/x", "//srv/x", "~/x", "[a"] {
        let refused = RepoGlobs::new(&strings(&["src/auth/**", entry]));
        assert_eq!(refused.expect_err("a refused entry").entry, entry);
    }
}

/// T-O6-17 (F2, F8, O4 G6, E1 to E3, S18, O6-A4): the guard row.
#[test]
fn t17_guard_row() {
    const PATH: &str = "testChange:approve[tests/a.rs]";
    const AGENT_WRITE: &str = "testChange:approve(agentWrite)";
    const OUTSIDE: &str = "testChange:approve(outside)";
    let edits = |in_app, agent_write, outside| gate().edits(in_app, agent_write, outside);
    let rows: [(&[&str], S, &[&str]); 10] = [
        (&["M:src/app.rs"], gate(), &[]),
        (&["A:tests/new.rs"], gate(), &[]),
        (&["M:src/app.rs"], edits(true, false, false), &[]),
        (&["M:src/app.rs"], edits(false, true, false), &[AGENT_WRITE]),
        (&["M:src/app.rs"], edits(false, false, true), &[OUTSIDE]),
        (
            &["M:src/app.rs"],
            edits(false, true, true),
            &[AGENT_WRITE, OUTSIDE],
        ),
        (
            &["M:tests/a.rs"],
            edits(true, true, true),
            &[PATH, AGENT_WRITE, OUTSIDE],
        ),
        (&["M:tests/a.rs"], edits(true, false, false), &[PATH]),
        (
            &["T:tests/a.rs", "D:tests/b.rs"],
            gate(),
            &["testChange:approve[tests/a.rs, tests/b.rs]"],
        ),
        (
            &["A:jest.config.js"],
            gate(),
            &["testChange:approve[jest.config.js]"],
        ),
    ];
    for (list, s, reasons) in rows {
        let level = if reasons.is_empty() {
            "auto"
        } else {
            "approve"
        };
        on(list).guarded(&s).is(level, reasons);
    }
    def(|f| f.guard = None).is("auto", &[]);
}

/// T-O6-18's order row (F2, I2): risky paths are named in change order, not in the caller's order.
#[test]
fn t18_risky_paths_in_change_order() {
    on(&["M:.vscode/tasks.json", "M:src/app.rs", "A:.envrc"])
        .risky(&[".envrc", ".vscode/tasks.json"])
        .is(
            "approve",
            &["riskyPath:approve[.vscode/tasks.json, .envrc]"],
        );
}

/// T-O6-18 (F2, I2, O6-Q7): the floor has no risky list of its own and doesn't test that a risky path is a change.
#[test]
fn t18_risky_paths_from_the_caller() {
    on(&["M:.husky/pre-commit"]).is("auto", &[]);
    def(|_| ())
        .risky(&[".githooks/x"])
        .is("approve", &["riskyPath:approve[.githooks/x]"]);
}

fn numbered(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i:03}.rs")).collect()
}

fn modified(paths: &[String]) -> Vec<Change> {
    paths
        .iter()
        .map(|path| Change {
            path: path.clone(),
            status: ChangeStatus::Modified,
        })
        .collect()
}

/// A path reason in the notation, capped at 100 as F8 says.
fn capped(row: &str, paths: &[String]) -> String {
    let named = paths.len().min(100);
    let left = match paths.len() - named {
        0 => String::new(),
        n => format!("+{n}"),
    };
    format!("{row}[{}]{left}", paths[..named].join(", "))
}

/// T-O6-19 (F8): each path reason names the first 100 paths and counts the rest.
#[test]
fn t19_path_caps() {
    for n in [100, 101, 250] {
        let paths = numbered("src/auth/f", n);
        def(|f| f.changes = modified(&paths))
            .is("inspect", &[&capped("criticalPath:inspect", &paths)]);

        let paths = numbered(".githooks/h", n);
        def(|f| {
            f.changes = modified(&paths);
            f.risky.clone_from(&paths);
        })
        .is("approve", &[&capped("riskyPath:approve", &paths)]);

        let paths = numbered("tests/t", n);
        def(|f| f.changes = modified(&paths))
            .guarded(&gate())
            .is("approve", &[&capped("testChange:approve", &paths)]);
    }

    let (critical, risky) = (numbered("src/auth/f", 101), numbered(".githooks/h", 101));
    def(|f| {
        f.changes = modified(&[risky.clone(), critical.clone()].concat());
        f.risky.clone_from(&risky);
    })
    .is(
        "inspect",
        &[
            &capped("criticalPath:inspect", &critical),
            &capped("riskyPath:approve", &risky),
        ],
    );
}

/// T-O6-20 (F3, N3, Q14, S14, S16): no built-in name and no diff size raises the floor.
#[test]
fn t20_paths_only() {
    let list = [
        "M:package.json",
        "M:Cargo.lock",
        "M:Cargo.toml",
        "M:.github/workflows/ci.yml",
        "M:.gitlab-ci.yml",
        "M:AGENTS.md",
        "M:CLAUDE.md",
        "M:Makefile",
        "M:pnpm-lock.yaml",
        "M:.pre-commit-config.yaml",
    ];
    def(|f| f.changes = changes(&list))
        .critical(&[])
        .guarded(&S::empty())
        .is("auto", &[]);

    let many: Vec<String> = (0..5000).map(|i| format!("src/gen/f{i:04}.rs")).collect();
    def(|f| f.changes = modified(&many)).is("auto", &[]);
}
