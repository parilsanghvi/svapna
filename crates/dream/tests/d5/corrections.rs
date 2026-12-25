//! A correction said once (T-D5-17); the debate's verdicts of rows 2 and 3 are for D5's next part.

use svapna_dream::reading::Kind;

use crate::rec::tk;
use crate::rig::*;
use crate::say::*;

/// FOLDER as another kind.
const fn kind(kind: Kind) -> Fix {
    Fix { kind, ..FOLDER }
}

#[tokio::test(start_paused = true)]
async fn t17_one_correction() {
    let mut rig = Rig::new("d5t17");
    let pointer = guide("GUIDE", "docs/setup.md");
    for (row, fix, sources, recorded, debated, enough) in [
        ("1", FOLDER, "TK1 d0 typed", vec![(1, 5)], true, true),
        ("4", FOLDER, "TK1 d0 typed +corrects", vec![], true, true),
        ("5", FOLDER, "TK1 d0 typed", vec![], false, false),
        (
            "6",
            kind(Kind::Convention),
            "TK1 d0 typed",
            vec![(1, 5)],
            true,
            true,
        ),
        (
            "7",
            kind(Kind::Behavior),
            "TK1 d0 typed +corrects",
            vec![],
            false,
            false,
        ),
        (
            "7, recorded",
            kind(Kind::Behavior),
            "TK1 d0 typed",
            vec![(1, 5)],
            false,
            false,
        ),
        ("9", FOLDER, "TK1 d0 typed", vec![(1, 9)], false, false),
        (
            "9, another chat",
            FOLDER,
            "TK1 d0 typed",
            vec![(2, 5)],
            false,
            false,
        ),
        ("10", FOLDER, "TK1 d0 reply", vec![(1, 5)], false, false),
        (
            "10, by the hint",
            FOLDER,
            "TK1 d0 reply +corrects",
            vec![],
            false,
            false,
        ),
        (
            "pasted",
            FOLDER,
            "TK1 d0 pasted +corrects",
            vec![(1, 5)],
            false,
            false,
        ),
        (
            "13",
            FOLDER,
            "TK1 d0 typed; TK2 d0 typed",
            vec![(1, 5)],
            true,
            true,
        ),
        (
            "14",
            FOLDER,
            "TK1 d0 typed +corrects",
            vec![(1, 5)],
            true,
            true,
        ),
        (
            "16, an AI failure",
            BUILD,
            "TK1 d0 typed +corrects",
            vec![(1, 5)],
            false,
            false,
        ),
        (
            "16, a pointer",
            pointer,
            "TK1 d0 typed +corrects",
            vec![(1, 5)],
            false,
            false,
        ),
        ("17", FOLDER, "TK2 d0 typed", vec![(2, 5)], true, true),
    ] {
        rig.clear();
        rig.corrections = recorded.into_iter().map(|(n, m)| (cht(n), m)).collect();
        if fix.path.is_none() {
            rig.sc.answer([A::Same]);
        }
        rig.night(0, &[seen(&fix, sources)]).await;
        let one = rig.one(&fix);
        assert_eq!(rig.is_debated(&one, 0), debated, "{row}: {}", line_of(&one));
        for says in ["", "standing_rule"] {
            let counted = rig.verdict(&one, 0, says);
            assert_eq!(counted.enough, enough, "{row}, {says}");
            assert!(!counted.stated, "{row}, {says}: one reading alone");
        }
        if row == "1" {
            let changed = rig.verdict_as(&one, Kind::Behavior, 0, "");
            assert!(!changed.enough, "12: SO2 holds for the final kind");
        }
    }
}

/// Git alone says that a task was corrected, not that these words did it.
#[tokio::test(start_paused = true)]
async fn t17_row_8_through_git_only() {
    let mut rig = Rig::new("d5t17h");
    rig.corrected.insert(tk(1));
    rig.sc.answer([A::Same]);
    rig.night(0, &[seen(&FOLDER, "TK1 d0 typed")]).await;
    assert!(!rig.is_debated(&rig.one(&FOLDER), 0));
}

#[tokio::test(start_paused = true)]
async fn t17_row_11_rejected_before() {
    let mut rig = Rig::new("d5t17k");
    rig.library.rejected = vec![rejection("r0000001", &FOLDER, 0, "09:00")];
    rig.corrections.insert((cht(1), 5));
    rig.sc.answer([A::Same]);
    rig.night(1, &[seen(&FOLDER, "TK1 d1 typed")]).await;
    let one = rig.one(&FOLDER);
    assert_eq!(
        rig.all(),
        ["new open FOLDER [TK1 d1 typed +corrects] before r0000001"]
    );
    assert!(!rig.is_debated(&one, 1));
}

#[tokio::test(start_paused = true)]
async fn t17_rows_18_and_19_when_it_is_worked_out() {
    let mut rig = Rig::new("d5t17r");
    let recorded = || [(cht(1), 5)].into();
    rig.corrections = recorded();
    rig.sc.answer([A::bad(), A::bad()]);
    rig.night(0, &[seen(&FOLDER, "TK1 d0 typed")]).await;
    rig.corrections.clear();
    rig.restart();
    rig.sc.answer([A::Same]);
    rig.night(1, &[]).await;
    let one = rig.one(&FOLDER);
    assert!(rig.is_debated(&one, 1), "18: {}", line_of(&one));

    rig.clear();
    rig.sc.answer([A::bad(), A::bad()]);
    rig.night(0, &[seen(&FOLDER, "TK1 d0 typed")]).await;
    rig.corrections = recorded();
    rig.sc.answer([A::Same]);
    rig.night(1, &[]).await;
    let one = rig.one(&FOLDER);
    assert!(!rig.is_debated(&one, 1), "19: {}", line_of(&one));

    rig.clear();
    rig.sc.answer([A::Same]);
    rig.night(0, &[seen(&FOLDER, "TK1 d0 typed")]).await;
    rig.corrections = recorded();
    rig.night(1, &[]).await;
    assert!(!rig.is_debated(&rig.one(&FOLDER), 1), "19, a candidate");
}
