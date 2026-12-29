//! A message, a subscribe and a second delete while a delete is held at each of its steps (UC3, N2): U2-67 and 68.

use std::time::Duration;

use serde_json::json;
use svapna_daemon_lib::test_support::DeleteStep;

use crate::s::*;

const STEPS: [DeleteStep; 5] = [
    DeleteStep::Claimed,
    DeleteStep::Checked,
    DeleteStep::Recorded,
    DeleteStep::RecordGone,
    DeleteStep::FolderGone,
];

/// U2-67, 68: a call that reaches the daemon while an `ifUnused` delete is on its way gets `unknownChat`, at whichever step, and leaves no folder, run or request of the dead chat.
#[tokio::test]
async fn u67_u68_held_at_each_step() {
    for step in STEPS {
        for copying in [false, true] {
            let at = format!("{step:?}, copying: {copying}");
            let l = L::new("u67s");
            l.d.tt.route(|_| Some(say("ok")));
            let mut c = l.d.client().await;
            let copy = copying.then(|| Hold::new(&l.w.repo, 30));
            let (chat, _) = new_chat(&mut c, &l.w.repo).await;
            if !copying {
                assert_eq!(settled(&l.d, &chat).await, "ready");
            }
            let mut held = Held::at(&l, step);
            let mut others = Vec::new();
            for _ in 0..4 {
                others.push(Raw::new(&l.d).await);
            }
            let [send, queue, open, again] = &mut others[..] else {
                unreachable!("four connections")
            };
            let message = [(
                "chat.send",
                json!({ "chatId": chat, "message": spans("hello") }),
            )];
            let queued = [(
                "chat.queue",
                json!({ "chatId": chat, "spans": spans("hello") }),
            )];
            let subscribe = [("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))];
            let second = [("chat.delete", if_unused(&chat))];
            let the_rest = async {
                held.reached().await;
                let calls = async {
                    tokio::join!(
                        send.all(&message),
                        queue.all(&queued),
                        open.all(&subscribe),
                        again.all(&second)
                    )
                };
                let release = async {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    held.let_go();
                };
                tokio::join!(calls, release).0
            };
            let (left, late) = tokio::join!(leave(&mut c, &chat), the_rest);
            assert_eq!(left["deleted"], true, "{at}: {left}");
            for r in [&late.0[0], &late.1[0], &late.2[0]] {
                assert_eq!(reason(r), Some("unknownChat"), "{at}: {r}");
            }
            assert_eq!(late.3[0]["result"], stays(), "{at}: {:?}", late.3);
            drop(copy);
            assert!(!is_listed(&mut c, &chat).await, "{at}");
            assert!(!l.d.chat_dir(&chat).exists(), "{at}");
            assert_eq!(l.requests(), 0, "{at}: a run of a dead chat");
            assert!(l.d.meter().is_empty(), "{at}");
        }
    }
}

/// U2-67: the same held steps of a plain delete refuse a message instead of keeping it waiting, and the message is never lost in silence.
#[tokio::test]
async fn u67_a_plain_delete_held() {
    for step in STEPS {
        let l = L::new("u67q");
        l.d.tt.route(|_| Some(say("ok")));
        let mut c = l.d.client().await;
        let (chat, _) = copied(&l, &mut c).await;
        let mut held = Held::at(&l, step);
        let mut other = l.d.client().await;
        let the_rest = async {
            held.reached().await;
            let r = send(&mut other, &chat, "hello").await;
            held.let_go();
            r
        };
        let params = asking(&chat, false);
        let (left, late) = tokio::join!(c.call("chat.delete", params), the_rest);
        assert_eq!(left["result"]["deleted"], true, "{step:?}: {left}");
        let why = reason(&late);
        let refused = matches!(why, Some("chatBusy" | "unknownChat"));
        assert!(refused, "{step:?}: {late}");
        assert_eq!(l.requests(), 0, "{step:?}");
    }
}
