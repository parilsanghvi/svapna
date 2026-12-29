//! T-O6-22 (F2, F4, F8, N2): properties of the pure floor over seeded random inputs.

use std::collections::HashMap;

use svapna_policy::{Change, ChangeStatus, ConfigHeld, Floor, FloorLayer, FloorRow, ReviewLevel};

use crate::fuzz_gen::Rng;
use crate::gate::{S, property, strings};
use crate::harness::{F, def, gate};

const CASES: u64 = 2000;

const POOL: [&str; 40] = [
    "src/auth/login.rs",
    "src/auth/token.rs",
    "SRC/Auth/B.rs",
    "src\\auth\\c.rs",
    "src/auth",
    "lib/src/auth/x.rs",
    "keys/a.pem",
    "KEY.PEM",
    ".husky/pre-commit",
    ".husky/_/x",
    ".githooks/pre-push",
    ".vscode/tasks.json",
    ".vscode/launch.json",
    ".envrc",
    "tests/a.rs",
    "tests/b.rs",
    "tests/deep/c.rs",
    "Tests/D.rs",
    "jest.config.js",
    "jest.config.ts",
    "",
    "/abs",
    "a//b",
    "a/./b",
    "a/../b",
    "a/.../b",
    "a:b",
    "a/   /b",
    "a\0b",
    "../x",
    "..",
    "src/auth/../x",
    "src/app.rs",
    "src/util.rs",
    "README.md",
    "Cargo.lock",
    "package.json",
    "AGENTS.md",
    ".github/workflows/ci.yml",
    "img/logo.png",
];

fn is_risky(path: &str) -> bool {
    [".husky/", ".githooks/", ".vscode/", ".envrc"]
        .iter()
        .any(|p| path.starts_with(p))
}

fn shuffle<X>(rng: &mut Rng, items: &mut [X]) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}

fn change(rng: &mut Rng, path: &str) -> Change {
    Change {
        path: path.to_owned(),
        status: *rng.pick(&[
            ChangeStatus::Added,
            ChangeStatus::Modified,
            ChangeStatus::Deleted,
            ChangeStatus::TypeChanged,
        ]),
    }
}

fn layer(rng: &mut Rng) -> FloorLayer {
    *rng.pick(&[FloorLayer::Tests, FloorLayer::Constraints])
}

fn count(rng: &mut Rng) -> u32 {
    *rng.pick(&[0, 1, 2, 3, 4, 5])
}

/// Sets the changes and what a caller derives from them: the risky ones and the guard's answer.
fn set_changes(f: &mut F, list: Vec<Change>, s: Option<&S>) {
    f.risky = list
        .iter()
        .map(|c| c.path.clone())
        .filter(|p| is_risky(p))
        .collect();
    f.guard = s.map(|s| s.run(&list));
    f.changes = list;
}

/// A random input, and the guard's set-up when it ran.
fn input(rng: &mut Rng) -> (F, Option<S>) {
    let mut paths = POOL;
    shuffle(rng, &mut paths);
    let len = rng.below(13);
    let list = paths[..len].iter().map(|p| change(rng, p)).collect();
    let s = rng
        .chance(85)
        .then(|| gate().edits(rng.chance(20), rng.chance(20), rng.chance(20)));
    let mut f = def(|f| {
        f.critical = strings(rng.pick(&[&[][..], &["src/auth/**"], &["src/auth/**", "*.pem"]]));
        f.failed_runs = count(rng);
        f.not_done = count(rng);
        f.auto_blocks = count(rng);
        f.unsure = rng.chance(20);
        f.could_not_run = rng.chance(20);
        f.layers = (0..rng.below(4)).map(|_| layer(rng)).collect();
        f.held = *rng.pick(&[
            None,
            None,
            Some(ConfigHeld::ChangedOutside),
            Some(ConfigHeld::Unreadable),
        ]);
        f.agent = *rng.pick(&[None, Some(ReviewLevel::Approve), Some(ReviewLevel::Inspect)]);
        f.minimum = *rng.pick(&[
            ReviewLevel::Auto,
            ReviewLevel::Auto,
            ReviewLevel::Approve,
            ReviewLevel::Inspect,
        ]);
        if rng.chance(10) {
            "w/c1".clone_into(&mut f.root);
        }
    });
    set_changes(&mut f, list, s.as_ref());
    (f, s)
}

/// T-O6-22's first property: SH-MAX, SH-ORD, SH-TOK and SH-DET hold, and SH-ORD's strict order leaves no two reasons alike.
#[test]
fn t22_shared_assertions() {
    property(CASES, |rng| {
        input(rng).0.floor();
    });
}

fn raised(level: ReviewLevel) -> ReviewLevel {
    match level {
        ReviewLevel::Auto => ReviewLevel::Approve,
        ReviewLevel::Approve | ReviewLevel::Inspect => ReviewLevel::Inspect,
    }
}

/// Adds one signal, and names the row whose detail follows a raised level.
fn add_signal(rng: &mut Rng, f: &mut F, s: Option<&S>) -> Option<FloorRow> {
    match rng.below(12) {
        0..=2 => {
            let path = *rng.pick(&POOL);
            if f.changes.iter().all(|c| c.path != path) {
                let mut list = f.changes.clone();
                list.insert(rng.below(list.len() + 1), change(rng, path));
                set_changes(f, list, s);
            }
        }
        3 => f.failed_runs += 1,
        4 => f.not_done += 1,
        5 => f.auto_blocks += 1,
        6 => f.unsure = true,
        7 => f.could_not_run = true,
        8 => f.layers.push(layer(rng)),
        9 => f.held = f.held.or(Some(ConfigHeld::Unreadable)),
        10 => {
            f.agent = Some(raised(f.agent.unwrap_or_default()));
            return Some(FloorRow::Agent);
        }
        _ => {
            f.minimum = raised(f.minimum);
            return Some(FloorRow::Minimum);
        }
    }
    None
}

/// T-O6-22's raise-only property (F4, N2): one more signal never lowers the level or drops a reason.
#[test]
fn t22_raise_only() {
    property(CASES, |rng| {
        let (f, s) = input(rng);
        let mut more = f.clone();
        let moved = add_signal(rng, &mut more, s.as_ref());
        let (before, after) = (f.floor(), more.floor());
        assert!(after.level >= before.level, "{f:?} then {more:?}");
        for r in &before.reasons {
            let kept = after
                .reasons
                .iter()
                .any(|a| a.row == r.row && (a.detail == r.detail || moved == Some(r.row)));
            assert!(kept, "{r:?} is gone: {f:?} then {more:?}");
        }
    });
}

/// The floor with each reason's paths put in the order of `list`.
fn in_order(mut floor: Floor, list: &[Change]) -> Floor {
    let at: HashMap<&str, usize> = list
        .iter()
        .enumerate()
        .map(|(i, c)| (c.path.as_str(), i))
        .collect();
    for paths in floor.reasons.iter_mut().filter_map(|r| r.paths.as_mut()) {
        paths.sort_by_key(|p| at[p.as_str()]);
    }
    floor
}

/// T-O6-22's order property (F8): permuted changes and layers change nothing but the paths' order, which follows the changes.
#[test]
fn t22_order_independence() {
    property(CASES, |rng| {
        let (f, s) = input(rng);
        let mut other = f.clone();
        shuffle(rng, &mut other.layers);
        let mut list = f.changes.clone();
        shuffle(rng, &mut list);
        set_changes(&mut other, list, s.as_ref());
        assert_eq!(other.floor(), in_order(f.floor(), &other.changes), "{f:?}");
    });
}

/// T-O6-22's order property over `risky_paths` alone: the caller's order changes nothing.
#[test]
fn t22_risky_order_independence() {
    property(CASES, |rng| {
        let (f, _) = input(rng);
        let mut other = f.clone();
        shuffle(rng, &mut other.risky);
        assert_eq!(other.floor(), f.floor(), "{f:?}");
    });
}
