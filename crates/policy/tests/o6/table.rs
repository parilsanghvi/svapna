//! The floor table (F2, F4, F6, F8): T-O6-06 to T-O6-14.

use svapna_policy::{ConfigHeld, FloorLayer, ReviewLevel};

use crate::gate::changes;
use crate::harness::{F, def, gate, name, on};

/// T-O6-06 (F1, F2, O6-A1): no signal gives `auto` and no reason.
#[test]
fn t06_no_signal() {
    def(|_| ()).is("auto", &[]);
    on(&[]).is("auto", &[]);
    on(&["A:tests/new.rs"]).guarded(&gate()).is("auto", &[]);
}

/// T-O6-07 (F2, F8, O6-A1): each row alone gives its level and one reason.
#[test]
fn t07_each_row_alone() {
    let rows = [
        (
            on(&["M:src/auth/login.rs"]),
            "inspect",
            "criticalPath:inspect[src/auth/login.rs]",
        ),
        (
            on(&["M:tests/a.rs"]).guarded(&gate()),
            "approve",
            "testChange:approve[tests/a.rs]",
        ),
        (
            on(&["A:.husky/pre-commit"]).risky(&[".husky/pre-commit"]),
            "approve",
            "riskyPath:approve[.husky/pre-commit]",
        ),
        (
            def(|f| f.could_not_run = true),
            "approve",
            "judge:approve(couldNotRun)",
        ),
        (
            def(|f| f.layers = vec![FloorLayer::Tests]),
            "approve",
            "layerNotRun:approve(tests)",
        ),
        (
            def(|f| f.held = Some(ConfigHeld::ChangedOutside)),
            "approve",
            "configHeld:approve(changedOutside)",
        ),
        (
            def(|f| f.failed_runs = 2),
            "approve",
            "struggle:approve(failedRuns)",
        ),
        (
            def(|f| f.agent = Some(ReviewLevel::Approve)),
            "approve",
            "agent:approve(approve)",
        ),
        (
            def(|f| f.agent = Some(ReviewLevel::Inspect)),
            "inspect",
            "agent:inspect(inspect)",
        ),
        (
            def(|f| f.minimum = ReviewLevel::Approve),
            "approve",
            "minimum:approve(approve)",
        ),
        (
            def(|f| f.minimum = ReviewLevel::Inspect),
            "inspect",
            "minimum:inspect(inspect)",
        ),
    ];
    for (f, level, reason) in rows {
        f.is(level, &[reason]);
    }
}

/// T-O6-08 (F2, F8, O6-A1): with every row at once the highest wins, and every reason is in the table's order.
#[test]
fn t08_every_row_at_once() {
    let mut list = ["A:.husky/pre-commit", "M:src/auth/login.rs", "M:tests/a.rs"];
    for _ in 0..2 {
        def(|f| {
            f.changes = changes(&list);
            f.not_done = 2;
            f.unsure = true;
            f.could_not_run = true;
            f.layers = vec![FloorLayer::Constraints, FloorLayer::Tests];
            f.held = Some(ConfigHeld::Unreadable);
            f.failed_runs = 2;
            f.auto_blocks = 3;
            f.agent = Some(ReviewLevel::Approve);
            f.minimum = ReviewLevel::Approve;
        })
        .risky(&[".husky/pre-commit"])
        .guarded(&gate())
        .is(
            "inspect",
            &[
                "criticalPath:inspect[src/auth/login.rs]",
                "testChange:approve[tests/a.rs]",
                "riskyPath:approve[.husky/pre-commit]",
                "judge:approve(disputed)",
                "judge:approve(couldNotRun)",
                "layerNotRun:approve(tests)",
                "layerNotRun:approve(constraints)",
                "configHeld:approve(unreadable)",
                "struggle:approve(failedRuns)",
                "struggle:approve(judgeNotDone)",
                "struggle:approve(judgeUnsure)",
                "struggle:approve(thirdBlock)",
                "agent:approve(approve)",
                "minimum:approve(approve)",
            ],
        );
        list.reverse();
    }
}

/// T-O6-09 (F2, F6, Q14, O6-A2): one failed run raises nothing, two or more raise `approve`.
#[test]
fn t09_failed_runs() {
    for n in [0, 1] {
        def(|f| f.failed_runs = n).is("auto", &[]);
    }
    for n in [2, 3, 10] {
        def(|f| f.failed_runs = n).is("approve", &["struggle:approve(failedRuns)"]);
    }
}

/// T-O6-10 (F2, F6, F8, O6-Q1, O6-A2): the judge and struggle rows from the completion answers.
#[test]
fn t10_completion_answers() {
    const DISPUTED: &str = "judge:approve(disputed)";
    const COULD_NOT_RUN: &str = "judge:approve(couldNotRun)";
    const FAILED_RUNS: &str = "struggle:approve(failedRuns)";
    const NOT_DONE: &str = "struggle:approve(judgeNotDone)";
    const UNSURE: &str = "struggle:approve(judgeUnsure)";
    let answers = |not_done, failed_runs, unsure, could_not_run| {
        def(|f| {
            f.not_done = not_done;
            f.failed_runs = failed_runs;
            f.unsure = unsure;
            f.could_not_run = could_not_run;
        })
    };
    let rows: [(F, &[&str]); 8] = [
        (answers(1, 1, false, false), &[NOT_DONE]),
        (answers(1, 2, false, false), &[FAILED_RUNS, NOT_DONE]),
        (answers(2, 1, false, false), &[DISPUTED, NOT_DONE]),
        (answers(3, 1, false, false), &[DISPUTED, NOT_DONE]),
        (answers(0, 0, true, false), &[DISPUTED, UNSURE]),
        (answers(0, 0, false, true), &[COULD_NOT_RUN]),
        (answers(2, 0, true, false), &[DISPUTED, NOT_DONE, UNSURE]),
        (
            answers(2, 0, false, true),
            &[DISPUTED, COULD_NOT_RUN, NOT_DONE],
        ),
    ];
    for (f, reasons) in rows {
        f.is("approve", reasons);
    }
    answers(0, 0, false, false).is("auto", &[]);
}

/// T-O6-11 (F2, F6, O6-A2): two Auto blocks raise nothing, three or more raise `approve`.
#[test]
fn t11_auto_blocks() {
    def(|f| f.auto_blocks = 2).is("auto", &[]);
    for n in [3, 4] {
        def(|f| f.auto_blocks = n).is("approve", &["struggle:approve(thirdBlock)"]);
    }
}

/// T-O6-12 (F2, F8, S20, O3 U4): one reason for each denied layer, `tests` first.
#[test]
fn t12_layers_not_run() {
    use FloorLayer::{Constraints, Tests};
    let rows: [(&[FloorLayer], &[&str]); 4] = [
        (&[Tests], &["layerNotRun:approve(tests)"]),
        (&[Constraints], &["layerNotRun:approve(constraints)"]),
        (
            &[Constraints, Tests],
            &[
                "layerNotRun:approve(tests)",
                "layerNotRun:approve(constraints)",
            ],
        ),
        (&[Tests, Tests], &["layerNotRun:approve(tests)"]),
    ];
    for (layers, reasons) in rows {
        def(|f| f.layers = layers.to_vec()).is("approve", reasons);
    }
}

/// T-O6-13 (F2, F8, S2, O1 H5): a held config raises `approve` and names its state.
#[test]
fn t13_config_held() {
    def(|f| f.held = Some(ConfigHeld::ChangedOutside))
        .is("approve", &["configHeld:approve(changedOutside)"]);
    def(|f| f.held = Some(ConfigHeld::Unreadable))
        .is("approve", &["configHeld:approve(unreadable)"]);
    def(|f| f.held = None).is("auto", &[]);
}

/// T-O6-14 (F2, F4, N2, S7, S8, O6-A5): the agent's argument and the minimum add a row and never lower the floor.
#[test]
fn t14_agent_and_minimum_only_raise() {
    const CRITICAL: &str = "criticalPath:inspect[src/auth/login.rs]";
    def(|f| f.minimum = ReviewLevel::Auto).is("auto", &[]);

    let mut f = on(&["M:src/auth/login.rs"]);
    f.minimum = ReviewLevel::Approve;
    f.is("inspect", &[CRITICAL, "minimum:approve(approve)"]);

    def(|f| {
        f.failed_runs = 2;
        f.agent = Some(ReviewLevel::Inspect);
    })
    .is(
        "inspect",
        &["struggle:approve(failedRuns)", "agent:inspect(inspect)"],
    );

    let mut f = on(&["M:src/auth/login.rs"]);
    f.agent = Some(ReviewLevel::Approve);
    f.is("inspect", &[CRITICAL, "agent:approve(approve)"]);
}

/// T-O6-14's exhaustive row: over 20 inputs, the level is the highest of the other rows', the agent's and the minimum.
#[test]
fn t14_no_value_lowers() {
    let inputs = [
        def(|_| ()),
        on(&[]),
        on(&["M:src/auth/login.rs"]),
        on(&["D:src/auth/token.rs", "M:src/app.rs"]),
        on(&["M:tests/a.rs"]).guarded(&gate()),
        on(&["A:tests/new.rs"]).guarded(&gate()),
        def(|_| ()).guarded(&gate().edits(false, true, false)),
        on(&["A:.husky/pre-commit"]).risky(&[".husky/pre-commit"]),
        def(|f| f.failed_runs = 1),
        def(|f| f.failed_runs = 2),
        def(|f| f.not_done = 1),
        def(|f| f.not_done = 2),
        def(|f| f.unsure = true),
        def(|f| f.could_not_run = true),
        def(|f| f.auto_blocks = 2),
        def(|f| f.auto_blocks = 3),
        def(|f| f.layers = vec![FloorLayer::Tests]),
        def(|f| f.layers = vec![FloorLayer::Constraints]),
        def(|f| f.held = Some(ConfigHeld::ChangedOutside)),
        def(|f| f.held = Some(ConfigHeld::Unreadable)),
    ];
    let levels = [
        ReviewLevel::Auto,
        ReviewLevel::Approve,
        ReviewLevel::Inspect,
    ];
    for mut f in inputs {
        let base = f.raw().level;
        for agent in [None].into_iter().chain(levels.map(Some)) {
            for minimum in levels {
                f.agent = agent;
                f.minimum = minimum;
                let want = base.max(minimum).max(agent.unwrap_or_default());
                assert_eq!(f.raw().level, want, "{f:?}");
            }
        }
    }
}

/// T-O6-14 and T-O6-26 (I3): the agent's `auto`, which the tool's schema refuses, adds no row and no reason if the floor is given it.
#[test]
fn t14_agent_auto_adds_nothing() {
    def(|f| f.agent = Some(ReviewLevel::Auto)).is("auto", &[]);
    def(|f| {
        f.agent = Some(ReviewLevel::Auto);
        f.failed_runs = 2;
        f.minimum = ReviewLevel::Inspect;
    })
    .is(
        "inspect",
        &["struggle:approve(failedRuns)", "minimum:inspect(inspect)"],
    );
}

/// T-O6-07 (F2, O2 I12): a copied file left out of the commit asks for `approve` with no paths, after the path rows.
#[test]
fn t07_copied_path_left_out() {
    let rows = |f: &F| {
        let floor = f.floor().with_copied_path_left_out();
        let rows: Vec<String> = floor.reasons.iter().map(|r| name(&r.row)).collect();
        for r in floor
            .reasons
            .iter()
            .filter(|r| name(&r.row) == "copiedPathLeftOut")
        {
            assert_eq!(name(&r.level), "approve");
            assert!(r.paths.is_none() && r.omitted.is_none() && r.detail.is_none());
        }
        (name(&floor.level), rows.join(" "))
    };
    let of = |level: &str, rows: &str| (level.to_owned(), rows.to_owned());
    assert_eq!(rows(&on(&[])), of("approve", "copiedPathLeftOut"));
    let mut f = on(&["A:.husky/pre-commit", "M:src/auth/login.rs"]).risky(&[".husky/pre-commit"]);
    f.unsure = true;
    assert_eq!(
        rows(&f),
        of(
            "inspect",
            "criticalPath riskyPath copiedPathLeftOut judge struggle"
        )
    );
}
