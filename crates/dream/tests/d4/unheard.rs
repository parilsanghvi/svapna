//! Where words of the user still wait to be read, for the bench (D5 BE3; T-D5-45 b, c, d, f, g).

use crate::rec::STARTED;
use crate::rig::*;
use crate::stored::Place;
use crate::talk::*;

/// Messages of this many days after the first of them.
fn late(first: usize, days: u64) -> Place {
    Place {
        first,
        late: days * 24 * 60 * 60,
        ..Place::default()
    }
}

fn mine(day: &str) -> Vec<(String, Option<String>)> {
    vec![("PA".to_owned(), Some(day.to_owned()))]
}

#[tokio::test(start_paused = true)]
async fn t45_what_still_waits_to_be_read() {
    assert!(STARTED.starts_with("2026-12-14"), "{STARTED}");
    let rig = Rig::new("d5t45r");
    rig.chat_at("alpha", &lesson("alpha"), late(0, 2));
    rig.at(0);
    rig.sc.answer([A::NoBudget]);
    let tonight = rig.read().await;
    assert_eq!(rig.unheard(&tonight), mine("2026-12-16"), "b no budget");
    rig.commit(tonight);
    rig.at(1);
    rig.sc.answer([A::nothing()]);
    let tonight = rig.read().await;
    assert_eq!(rig.unheard(&tonight), [], "b read, before the commit");
    rig.commit(tonight);

    let open = Script::new().typed("delta: go on").agent("I began.");
    rig.chat_at("delta", &open, late(10, 1));
    rig.at(2);
    let tonight = rig.read().await;
    assert_eq!(rig.unheard(&tonight), mine("2026-12-15"), "c an open task");
}

#[tokio::test(start_paused = true)]
async fn t45_what_nobody_will_read() {
    let rig = Rig::new("d5t45s");
    let first = rig.chat_at("first", &lesson("first"), late(0, 1));
    rig.pc.onboard(&first);
    let gone = rig.chat_at("gone", &lesson("gone"), late(10, 1));
    rig.pc.reopened().delete_chat(&gone).expect("delete");
    let read = rig.chat_at("read", &lesson("read"), late(20, 1));
    rig.is_read(&read, 1);
    rig.at(0);
    rig.sc.answer([A::NoBudget]);
    let tonight = rig.read().await;
    assert_eq!(
        rig.unheard(&tonight),
        [],
        "g, a deleted chat and the agent's words"
    );
}

/// f: a part is given up on after three nights, and so is a chat whose file can't be read.
#[tokio::test(start_paused = true)]
async fn t45_what_is_given_up_on() {
    let rig = Rig::new("d5t45t");
    rig.chat_at("alpha", &lesson("alpha"), late(0, 2));
    for night in 0..3 {
        rig.at(night);
        rig.sc.answer([A::bad(), A::bad()]);
        let tonight = rig.read().await;
        let waits = if night < 2 {
            mine("2026-12-16")
        } else {
            Vec::new()
        };
        assert_eq!(rig.unheard(&tonight), waits, "NIGHT({night})");
        rig.commit(tonight);
    }
    let broken = rig.chat_at("broken", &lesson("broken"), late(10, 2));
    rig.break_file(&broken, "messages.jsonl");
    for night in 3..7 {
        rig.at(night);
        let tonight = rig.read().await;
        let waits = if night < 5 {
            vec![("PA".to_owned(), None)]
        } else {
            Vec::new()
        };
        assert_eq!(rig.unheard(&tonight), waits, "NIGHT({night})");
        rig.commit(tonight);
    }
}
