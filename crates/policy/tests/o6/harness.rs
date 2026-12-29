//! The cases' defaults, notation and shared assertions (SH-MAX to SH-DET).

use serde::Serialize;
use svapna_policy::{
    Change, ConfigHeld, Floor, FloorInput, FloorLayer, FloorReason, GuardResult, RepoGlobs,
    ReviewLevel, review_floor,
};

use crate::gate::{R0, S, changes, strings};

/// Every reason F2 and F8 allow, in the table's order, with its paths left out.
const TABLE: [&str; 19] = [
    "criticalPath:inspect[]",
    "testChange:approve[]",
    "testChange:approve(agentWrite)",
    "testChange:approve(outside)",
    "riskyPath:approve[]",
    "judge:approve(disputed)",
    "judge:approve(couldNotRun)",
    "layerNotRun:approve(tests)",
    "layerNotRun:approve(constraints)",
    "configHeld:approve(changedOutside)",
    "configHeld:approve(unreadable)",
    "struggle:approve(failedRuns)",
    "struggle:approve(judgeNotDone)",
    "struggle:approve(judgeUnsure)",
    "struggle:approve(thirdBlock)",
    "agent:approve(approve)",
    "agent:inspect(inspect)",
    "minimum:approve(approve)",
    "minimum:inspect(inspect)",
];

const LEVELS: [&str; 3] = ["auto", "approve", "inspect"];

/// A value's name in the spec, which is its serialised form.
pub fn name(value: &impl Serialize) -> String {
    let value = serde_json::to_value(value).expect("it serialises");
    value.as_str().expect("a string").to_owned()
}

/// A reason in the case document's notation.
fn show(r: &FloorReason) -> String {
    let paths = r.paths.as_ref().map(|p| format!("[{}]", p.join(", ")));
    let left = r.omitted.filter(|n| *n > 0).map(|n| format!("+{n}"));
    let detail = r.detail.as_ref().map(|d| format!("({})", name(d)));
    let parts = [paths, left, detail].into_iter().flatten();
    format!(
        "{}:{}{}",
        name(&r.row),
        name(&r.level),
        parts.collect::<String>()
    )
}

/// The guard's set-up in the cases: `tests/**` and `jest.config.*`.
pub fn gate() -> S {
    S::empty().tf(&["tests/**"]).cc(&["jest.config.*"])
}

/// One input of the floor, owned.
#[derive(Debug, Clone)]
pub struct F {
    pub critical: Vec<String>,
    pub root: String,
    pub changes: Vec<Change>,
    pub risky: Vec<String>,
    pub guard: Option<GuardResult>,
    pub failed_runs: u32,
    pub not_done: u32,
    pub unsure: bool,
    pub could_not_run: bool,
    pub layers: Vec<FloorLayer>,
    pub auto_blocks: u32,
    pub held: Option<ConfigHeld>,
    pub agent: Option<ReviewLevel>,
    pub minimum: ReviewLevel,
}

/// DEF with `set` applied.
pub fn def(set: impl FnOnce(&mut F)) -> F {
    let list = changes(&["M:src/app.rs"]);
    let mut f = F {
        critical: strings(&["src/auth/**"]),
        root: R0.to_owned(),
        guard: Some(gate().run(&list)),
        changes: list,
        risky: Vec::new(),
        failed_runs: 0,
        not_done: 0,
        unsure: false,
        could_not_run: false,
        layers: Vec::new(),
        auto_blocks: 0,
        held: None,
        agent: None,
        minimum: ReviewLevel::Auto,
    };
    set(&mut f);
    f
}

/// DEF over other changes, still with DEF's guard result.
pub fn on(list: &[&str]) -> F {
    def(|f| f.changes = changes(list))
}

impl F {
    pub fn critical(mut self, entries: &[&str]) -> Self {
        self.critical = strings(entries);
        self
    }

    pub fn risky(mut self, paths: &[&str]) -> Self {
        self.risky = strings(paths);
        self
    }

    /// The guard's own answer on these changes.
    pub fn guarded(mut self, s: &S) -> Self {
        self.guard = Some(s.run(&self.changes));
        self
    }

    /// One call with no shared assertions.
    pub fn raw(&self) -> Floor {
        let globs = RepoGlobs::new(&self.critical).expect("a valid list");
        review_floor(&FloorInput {
            changes: &self.changes,
            clone_root: &self.root,
            critical_paths: &globs,
            risky_paths: &self.risky,
            guard: self.guard.as_ref(),
            failed_runs: self.failed_runs,
            not_done_count: self.not_done,
            unsure: self.unsure,
            could_not_run: self.could_not_run,
            layers_not_run: &self.layers,
            auto_blocks: self.auto_blocks,
            config_held: self.held,
            agent: self.agent,
            minimum: self.minimum,
        })
    }

    /// The floor, with the shared assertions.
    pub fn floor(&self) -> Floor {
        let floor = self.raw();
        shared(&floor);
        assert_eq!(floor, self.raw(), "SH-DET");
        floor
    }

    /// Asserts the whole floor.
    pub fn is(&self, level: &str, reasons: &[&str]) {
        let floor = self.floor();
        let shown: Vec<String> = floor.reasons.iter().map(show).collect();
        assert_eq!(
            (name(&floor.level).as_str(), shown),
            (level, strings(reasons)),
            "{self:?}"
        );
    }
}

fn shared(floor: &Floor) {
    let rank = |level: &ReviewLevel| {
        let level = name(level);
        LEVELS.iter().position(|l| *l == level).expect("a level")
    };
    let highest = floor.reasons.iter().map(|r| rank(&r.level)).max();
    assert_eq!(rank(&floor.level), highest.unwrap_or(0), "SH-MAX");

    let mut last = None;
    for r in &floor.reasons {
        assert_eq!(r.paths.is_some(), r.omitted.is_some(), "SH-TOK: {r:?}");
        if let (Some(paths), Some(omitted)) = (&r.paths, r.omitted) {
            assert!((1..=100).contains(&paths.len()), "SH-TOK: {r:?}");
            assert!(omitted == 0 || paths.len() == 100, "SH-TOK: {r:?}");
        }
        let shape = show(&FloorReason {
            paths: r.paths.as_ref().map(|_| Vec::new()),
            omitted: None,
            ..r.clone()
        });
        let at = TABLE.iter().position(|t| *t == shape);
        assert!(at.is_some(), "SH-TOK: {shape}");
        assert!(last < at, "SH-ORD: {shape}");
        last = at;
    }
    for row in ["agent", "minimum"] {
        let count = floor.reasons.iter().filter(|r| name(&r.row) == row).count();
        assert!(count <= 1, "SH-ORD: {count} {row} reasons");
    }
}
