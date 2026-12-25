//! Pointers are grouped by their path, with no call (T-D5-02).

use crate::rig::*;
use crate::say::*;

const BACK: Fix = guide("BACK", "docs\\setup.md");
const MAC: Fix = guide("MAC", "docs/setup-mac.md");
const READ: Fix = guide("READ", "README.md");
const DEEP: Fix = guide("DEEP", "setup.md");

fn when(fix: Fix, when: &'static str) -> Fix {
    Fix { when, ..fix }
}

#[tokio::test(start_paused = true)]
async fn t02_one_place_is_one_candidate() {
    let mut rig = Rig::new("d5t02");
    rig.library.learned = vec![live("k3m9q2xa", &READ)];
    let mut read = [
        seen(&GUIDE, "TK1 d0 typed @10:00"),
        seen(&when(BACK, "The last one said."), "TK2 d0 typed @18:00"),
        seen(&when(GUIDE, "Another time."), "TK3 d0 typed @12:00"),
        seen(&MAC, "TK4 d0 typed"),
        seen(&READ, "TK5 d0 typed"),
    ];
    for turn in 0..2 {
        rig.put(rig.state().candidates.values().flatten().map(|(id, _)| {
            svapna_dream::Change::Remove {
                store: svapna_dream::ItemStore::Candidates,
                scope: crate::lab::pa(),
                id: id.clone(),
            }
        }));
        let out = rig.night(turn, &read).await;
        assert_eq!(out.calls(), 0);
        assert_eq!(out.evidence(), ["k3m9q2xa [TK5 d0 typed]"]);
        assert_eq!(
            rig.all(),
            [
                "new open GUIDE [TK1 d0 typed; TK3 d0 typed; TK2 d0 typed]",
                "new open docs/setup-mac.md [TK4 d0 typed]",
            ]
        );
        let one = rig.one(&GUIDE);
        assert_eq!(one.applies_when, "The last one said.");
        assert!(rig.is_debated(&one, 0), "two tasks are enough");
        assert!(!rig.is_debated(&rig.one(&MAC), 0));
        read.reverse();
    }
}

#[tokio::test(start_paused = true)]
async fn t02_the_newest_applies_when_stays() {
    let rig = Rig::new("d5t02b");
    let old = cand("c0000001", &when(GUIDE, "Day 3."), "TK1 d3 typed");
    rig.put([put(&old)]);
    rig.night(4, &[seen(&when(GUIDE, "Day 1."), "TK2 d1 typed")])
        .await;
    let one = rig.one(&GUIDE);
    assert_eq!(briefs(&one.proofs), "TK2 d1 typed; TK1 d3 typed");
    assert_eq!(one.applies_when, "Day 3.", "it was sent later");
    rig.night(5, &[seen(&when(GUIDE, "Day 5."), "TK3 d5 typed")])
        .await;
    assert_eq!(rig.one(&GUIDE).applies_when, "Day 5.");
}

#[tokio::test(start_paused = true)]
async fn t02_two_candidates_of_one_place() {
    let rig = Rig::new("d5t02c");
    rig.put([
        put(&cand("c0000002", &GUIDE, "TK2 d1 typed")),
        put(&cand("c0000001", &BACK, "TK1 d0 typed")),
        ungrouped("c0000003", &seen(&GUIDE, "TK3 d2 typed")),
    ]);
    let out = rig.night(3, &[seen(&GUIDE, "TK4 d3 typed")]).await;
    assert_eq!(out.calls(), 0);
    assert_eq!(
        rig.all(),
        ["c0000001 open docs\\setup.md [TK1 d0 typed; TK2 d1 typed; TK3 d2 typed; TK4 d3 typed]"]
    );
}

#[tokio::test(start_paused = true)]
async fn t02_a_rejected_place() {
    let mut rig = Rig::new("d5t02d");
    rig.library.rejected = vec![rejection("r0000001", &GUIDE, 1, "12:00")];
    let read = [seen(&BACK, "TK1 d2 typed"), seen(&DEEP, "TK2 d2 typed")];
    rig.night(2, &read).await;
    assert_eq!(
        rig.all(),
        [
            "new open docs\\setup.md [TK1 d2 typed] before r0000001",
            "new open setup.md [TK2 d2 typed]",
        ]
    );
}

/// The title of a rejected pointer is cut, so its path is matched as the title was built (N8).
#[tokio::test(start_paused = true)]
async fn t02_a_rejected_place_with_a_long_path() {
    const LONG: &str =
        "documentation/guides/for-new-people/first-steps/setting-up-the-whole-project.md";
    const OTHER: &str =
        "documentation/guides/for-new-people/first-steps/setting-up-the-other-project.md";
    let mut rig = Rig::new("d5t02e");
    let mut no = rejection("r0000001", &guide("LONG", LONG), 1, "12:00");
    no.title = format!("Where to look: ...{}", &LONG[LONG.len() - 62..]);
    rig.library.rejected = vec![no];
    let read = [
        seen(&guide("LONG", LONG), "TK1 d2 typed"),
        seen(&guide("OTHER", OTHER), "TK2 d2 typed"),
    ];
    rig.night(2, &read).await;
    let wanted = [
        format!("new open {OTHER} [TK2 d2 typed]"),
        format!("new open {LONG} [TK1 d2 typed] before r0000001"),
    ];
    assert_eq!(rig.all(), wanted);
}
