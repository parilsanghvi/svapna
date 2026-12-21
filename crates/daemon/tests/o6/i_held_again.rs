//! Fable's item 48 (A4, R1, P2.8 B2, R1.1, R1.2): a Bring back answer whose hold repeats the last one is recorded, and no start-up tries it again.

use serde_json::{Value, json};

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const APP: &str = "src/app.rs";

/// Tasks held `changedSince` after one answer, then a second card over them, since `src/` became the hooks folder.
async fn held_then_asked_again(name: &str) -> (L, String, Value) {
    let l = L::new(name).await;
    let t = l.done(&[a(HOOK), m(APP)]).await;
    l.user(APP, "mine\n");
    assert_eq!(l.bring().await["reason"], "changedSince");
    l.hooks("src");
    let r = l.click().await;
    let second = l.card();
    assert_eq!(r["reviewCardId"], second["cardId"]);
    assert_eq!(second["taskIds"], json!([t]));
    assert_eq!(l.cards().len(), 2);
    assert_eq!(l.trail(), ["answered broughtBack", "held changedSince"]);
    (l, t, second)
}

const TWICE: [&str; 4] = [
    "answered broughtBack",
    "held changedSince",
    "answered broughtBack",
    "held changedSince",
];

/// The conflict gone, two starts write and store nothing, and only the user's click brings the task back.
async fn only_a_click_writes(l: L, task: &str) {
    l.user(APP, "v1\n");
    let before = (l.snap(), l.tasks(), l.messages());
    let mut l = l;
    for start in 1..=2 {
        l = l.restart().await;
        let now = (l.snap(), l.tasks(), l.messages());
        assert_eq!(now, before, "start {start}");
    }
    assert_eq!(l.text(HOOK), None);
    assert_eq!(l.brought(), Vec::<Vec<String>>::new());
    let r = l.click().await;
    assert_eq!(r, json!({ "taskIds": [task], "broughtBack": true }));
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert!(l.text(HOOK).is_some());
    assert_eq!(l.brought(), [vec![task.to_owned()]]);
    l.audit().await;
}

/// Item 48: the same hold after a second answer is stored and sent again; once the conflict is gone nothing is written until a new click.
#[tokio::test]
async fn t48_an_answer_held_again_waits_for_a_click() {
    let (l, t, _) = held_then_asked_again("48i").await;
    let before = l.snap();
    let r = l.bring().await;
    assert_eq!(r["reason"], "changedSince", "{r}");
    assert_eq!(l.trail(), TWICE);
    let held = l.recs("taskBringBackHeld");
    assert_eq!(held.len(), 2, "the app hears how each answer ended");
    assert_eq!(held[1]["paths"], json!([APP]));
    for _ in 0..2 {
        assert_eq!(l.click().await["reason"], "changedSince");
    }
    assert_eq!(l.trail(), TWICE, "a refused click repeats no record");
    assert_eq!(l.snap(), before);
    only_a_click_writes(l, &t).await;
}

/// Item 48: an answer a crash stranded is finished at start; held again there, it is stored and sent once, and the next start does nothing.
#[tokio::test]
async fn t48_held_again_by_the_repair() {
    let (l, t, second) = held_then_asked_again("48r").await;
    let before = l.snap();
    let record = json!({
        "type": "reviewAnswered", "cardId": second["cardId"], "taskIds": second["taskIds"],
        "answer": "broughtBack", "level": second["level"], "riskyPaths": second["riskyPaths"],
        "at": "2026-12-21T10:00:00.000Z",
    });
    let l = l.cut(|home, chat| append_task(home, chat, &record)).await;
    assert_eq!(l.trail(), TWICE);
    assert_eq!(l.recs("reviewCardAnswered").len(), 2);
    assert_eq!(l.recs("taskBringBackHeld").len(), 2);
    assert_eq!(l.snap(), before);
    only_a_click_writes(l, &t).await;
}
