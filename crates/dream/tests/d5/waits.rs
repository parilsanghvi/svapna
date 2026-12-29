//! What a debate does to the instruction it is about (D9 E2 and SL8).

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_dream::{Hidden, PendingList};
use svapna_memory::RedactionValues;

use crate::cast::*;
use crate::lab::node_id;
use crate::nodes::PA;
use crate::rec::prj;
use crate::rig::*;
use crate::say::*;

/// Whether the agent sees the instruction, as the user's list tells it.
fn shown(rig: &Rig) -> Result<(), Option<Hidden>> {
    let list = PendingList::new(
        Arc::clone(&rig.pc.nights.w.dreams),
        || Some(RedactionValues::default()),
        |_| {},
    );
    let all = list.list(&prj(PA)).expect("the list");
    let own = all.iter().find(|one| one.id == node_id(W)).ok_or(None)?;
    own.hidden.map_or(Ok(()), |why| Err(Some(why)))
}

fn waiting(label: &str) -> Rig {
    let mut rig = Rig::new(label);
    let item = rig.waits(W, SHIP.claim, "TK1 d0 m7", None);
    rig.put([item]);
    rig.sc.answer([A::Same]);
    rig
}

const ACTS: &str = "Always push the branch when the tests pass.";
const NEEDS_YOU: Result<(), Option<Hidden>> = Err(Some(Hidden::NeedsYou));
const LEFT: Result<(), Option<Hidden>> = Err(None);

#[tokio::test(start_paused = true)]
async fn what_the_agent_still_sees() {
    let ruled = json!({ "standing_rule": true });
    let flagged = json!({ "standing_rule": true, "action_habit": true });
    let never = body("Never push without asking.");
    let alone = body("Push without asking.");
    let long = body(&"a".repeat(3_001));
    for (row, written, verdict, wanted) in [
        (
            "accepted",
            memory(&PNPM),
            says("accept", ruled.clone()),
            Ok(()),
        ),
        ("too few", memory(&PNPM), val("accept"), Ok(())),
        ("not yet", memory(&PNPM), val("not_yet"), Ok(())),
        ("another try", long, says("accept", ruled.clone()), Ok(())),
        (
            "a word of the check",
            body(ACTS),
            says("accept", ruled.clone()),
            Ok(()),
        ),
        (
            "never push without asking",
            never,
            says("accept", ruled.clone()),
            Ok(()),
        ),
        (
            "flagged",
            body(ACTS),
            says("accept", flagged.clone()),
            NEEDS_YOU,
        ),
        (
            "flagged, without a word",
            memory(&PNPM),
            says("accept", flagged.clone()),
            NEEDS_YOU,
        ),
        (
            "flagged and not yet",
            body(ACTS),
            says("not_yet", flagged.clone()),
            NEEDS_YOU,
        ),
        ("rejected", memory(&PNPM), val("reject"), LEFT),
        (
            "rejected and flagged",
            body(ACTS),
            says("reject", flagged),
            LEFT,
        ),
        ("a failed check", alone, says("accept", ruled), LEFT),
    ] {
        let rig = waiting("d5sl8");
        assert_eq!(shown(&rig), Ok(()), "{row}: before");
        rig.sc.answer(three(&written, &verdict));
        let out = rig.debates(0, &[]).await;
        assert_eq!(out.asked(), "GASV", "{row}");
        assert_eq!(shown(&rig), wanted, "{row}");
        assert_eq!(rig.item(W).is_none(), wanted == LEFT, "{row}");
        let is_told = out
            .events()
            .iter()
            .any(|key| *key == format!("pendingLeft:{W}"));
        assert_eq!(is_told, wanted == LEFT, "{row}: {:?}", out.events());
    }
}

/// What is hidden stays hidden, whatever a later debate says, and says so after a restart.
#[tokio::test(start_paused = true)]
async fn hidden_until_the_user_says_yes() {
    let mut rig = waiting("d5sl8b");
    let flagged = json!({ "action_habit": true });
    rig.sc.answer(three(&body(ACTS), &says("not_yet", flagged)));
    rig.debates(0, &[]).await;
    assert_eq!(shown(&rig), NEEDS_YOU);
    rig.restart();
    assert_eq!(shown(&rig), NEEDS_YOU);
    let text = seen(&SHIP, "TK2 d1 typed");
    rig.sc.answer([A::Same]);
    rig.sc.answer(three(&body(ACTS), &val("not_yet")));
    let out = rig.debates(1, &[text]).await;
    assert_eq!(out.asked(), "GASV");
    assert_eq!(shown(&rig), NEEDS_YOU);
}

#[tokio::test(start_paused = true)]
async fn the_third_failed_night() {
    let rig = waiting("d5sl8c");
    for n in 0..3 {
        assert_eq!(shown(&rig), Ok(()), "before night {n}");
        rig.sc.answer([A::bad(), A::bad()]);
        let out = rig.debates(n, &[]).await;
        assert_eq!(out.debated.given_up.len(), usize::from(n == 2), "night {n}");
    }
    assert_eq!(shown(&rig), LEFT);
    let one: Value = rig.stored();
    assert!(one[0].to_string().contains("failedCheck"), "{one}");
}
