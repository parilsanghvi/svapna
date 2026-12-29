//! A bring-back whose start can't be stored, over the pipe: T-i340-06 and 07.

use std::time::Duration;

use serde_json::{Value, json};

use crate::flog::*;
use crate::x::*;

const QUIET: Duration = Duration::from_millis(300);

fn failing(l: &L, fails: &[Fail]) -> Flog {
    Flog::on(l.g.d.home(), fails)
}

/// T-i340-06 a: a press whose start is taken back answers an error, stores and sends nothing, and works once it can (FS2).
#[tokio::test]
async fn t06_a_taken_back() {
    let (l, t1) = two("i06a").await;
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    let before = state(&l);
    let (mut one, mut other) = (l.listen().await, l.listen().await);
    let log = failing(&l, &[Fail::Flush(START)]);
    let r = press(&l, &list).await;
    drop(log);
    assert_eq!(code(&r), Some(-32603), "{r}");
    assert_eq!(state(&l), before);
    assert!(one.quiet(l.id(), QUIET).await && other.quiet(l.id(), QUIET).await);
    let l = l.restart().await;
    assert_eq!(l.recs("taskBroughtBack").len(), 0);
    brings(&l, &list, &[&t1]).await;
    l.audit().await;
}

/// T-i340-06 b: a start that can't be taken back is answered with the hold that closes it, sent once to each window (FS3).
#[tokio::test]
async fn t06_b_held() {
    let (l, t1) = two("i06b").await;
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    let snap = l.snap();
    let mut windows = [l.listen().await, l.listen().await];
    let log = failing(&l, &[Fail::Flush(START), Fail::Back]);
    let r = press(&l, &list).await;
    drop(log);
    assert_eq!(
        r["result"],
        json!({ "taskIds": [t1], "broughtBack": false, "reason": "applyFailed" }),
        "{r}"
    );
    for c in &mut windows {
        let next = c.chat_event(l.id(), Duration::from_secs(10)).await;
        let event = next.expect("the hold")["event"].clone();
        assert_eq!(event["type"], "taskBringBackHeld", "{event}");
        assert_eq!(event["reason"], "applyFailed", "{event}");
        assert!(c.quiet(l.id(), QUIET).await, "one event");
    }
    assert_eq!(l.snap(), snap);
    let trail = ["held clash", "bringBackStarted", "held applyFailed"];
    assert_eq!(l.trail(), trail);
    let messages = l.messages();
    let l = l.restart().await;
    assert_eq!(l.messages(), messages, "a start adds nothing");
    assert_eq!((l.snap(), l.trail()), (snap, s(&trail)));
    brings(&l, &list, &[&t1]).await;
    l.audit().await;
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// T-i340-07: a task whose own bring-back can't start stays finished, isn't run again, and goes in by a press; what the user is told is another issue's.
#[tokio::test]
async fn t07_at_the_end_of_a_task() {
    for by_user in [false, true] {
        let l = L::new(if by_user { "i07u" } else { "i07a" }).await;
        if by_user {
            l.leave(&[m(APP)]).await;
        }
        let snap = l.snap();
        let log = failing(&l, &[Fail::Flush(START)]);
        if by_user {
            l.act_ok("markDone").await;
        } else {
            let ev = l.run(vec![calls(&[m(APP), finish("did it")])]).await;
            assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
        }
        eventually("the start is taken back", || {
            log.entries().iter().any(|e| e == "taken back")
        })
        .await;
        eventually("the log line", || {
            let said = diagnosed(l.chat());
            said.iter().any(|t| t.contains("a planted fault"))
        })
        .await;
        drop(log);
        let task = l.g.task_id(l.chat());
        l.finished(&task);
        let asked = l.g.d.tt.model_requests().len();
        let l = l.restart().await;
        assert_eq!(l.snap(), snap, "{by_user}: the folder");
        let none: Vec<Value> = Vec::new();
        assert_eq!((l.trecs(START), l.trecs(BROUGHT)), (none.clone(), none));
        assert_eq!(l.g.d.tt.model_requests().len(), asked, "not run again");
        let r = l.click().await;
        assert_eq!(r, json!({ "taskIds": [task], "broughtBack": true }));
        assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
        l.audit().await;
    }
}
