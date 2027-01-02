//! A message and a subscribe while a delete is held at each of its steps (UC3, N2): U2-67 and 68.

use std::time::Duration;

use svapna_daemon_lib::test_support::DeleteStep;

use crate::c::C;
use crate::s::*;

const STEPS: [DeleteStep; 5] = [
    DeleteStep::Claimed,
    DeleteStep::Checked,
    DeleteStep::Recorded,
    DeleteStep::RecordGone,
    DeleteStep::FolderGone,
];

/// U2-67, 68: a message and a subscribe that reach the daemon while an `ifUnused` delete is on its way keep the chat as long as its record is there, also while its copy is being made; after that both get `unknownChat` and leave no folder, run or request of the dead chat.
#[tokio::test]
async fn u67_u68_held_at_each_step() {
    for step in STEPS {
        for copying in [false, true] {
            for method in ["chat.send", "chat.queue"] {
                let at = format!("{step:?}, copying: {copying}, {method}");
                let l = L::new("u67s");
                l.d.tt.route(|_| Some(say("ok")));
                let mut c = l.d.client().await;
                let copy = copying.then(|| Hold::new(&l.w.repo, 30));
                let (chat, _) = new_chat(&mut c, &l.w.repo).await;
                if !copying {
                    assert_eq!(settled(&l.d, &chat).await, "ready");
                }
                went_well(&on_chat(&mut c, "chat.unsubscribe", &chat).await);
                let mut held = Held::at(&l, step);
                let mut one = C::new(l.d.home()).await;
                let mut two = C::new(l.d.home()).await;
                let delete = one.ask("chat.delete", if_unused(&chat)).await;
                held.reached().await;
                let sent = two.ask(method, about(method, &chat)).await;
                let params = about("chat.subscribe", &chat);
                let back = one.ask("chat.subscribe", params).await;
                is_read(&mut two).await;
                is_read(&mut one).await;
                held.let_go();
                let left = one.answer(delete).await;
                let (sent, back) = (two.answer(sent).await, one.answer(back).await);
                drop(copy);
                if matches!(step, DeleteStep::RecordGone | DeleteStep::FolderGone) {
                    assert_eq!(left["result"]["deleted"], true, "{at}: {left}");
                    for r in [&sent, &back] {
                        assert_eq!(reason(r), Some("unknownChat"), "{at}: {r}");
                    }
                    assert!(!is_listed(&mut c, &chat).await, "{at}");
                    assert!(!l.d.chat_dir(&chat).exists(), "{at}");
                    assert_eq!(l.requests(), 0, "{at}: a run of a dead chat");
                    assert!(l.d.meter().is_empty(), "{at}");
                } else {
                    assert_eq!(left["result"], stays(), "{at}: {left}");
                    for r in [&sent, &back] {
                        assert!(r.get("result").is_some(), "{at}: {r}");
                    }
                    assert_eq!(settled(&l.d, &chat).await, "ready", "{at}");
                    until(60, "the message is stored", || {
                        !of(&l.d.messages(&chat), "userMessage").is_empty()
                    })
                    .await;
                    idle(&mut c, &chat).await;
                    let told = of(&l.d.messages(&chat), "userMessage");
                    assert_eq!(told.len(), 1, "{at}: {told:?}");
                    assert!(clone_dir(&l.d, &chat).exists(), "{at}: its copy");
                    assert_eq!(pending(&l.d), [] as [String; 0], "{at}");
                }
            }
        }
    }
}

/// U2-67: a message sent at the same held steps of a plain delete waits for its end, and is never lost in silence.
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
            let release = async {
                tokio::time::sleep(Duration::from_millis(300)).await;
                held.let_go();
            };
            tokio::join!(send(&mut other, &chat, "hello"), release).0
        };
        let params = asking(&chat, false);
        let (left, late) = tokio::join!(c.call("chat.delete", params), the_rest);
        assert_eq!(left["result"]["deleted"], true, "{step:?}: {left}");
        assert_eq!(reason(&late), Some("unknownChat"), "{step:?}: {late}");
        assert_eq!(l.requests(), 0, "{step:?}");
    }
}
