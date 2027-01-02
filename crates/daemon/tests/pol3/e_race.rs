//! A name against the delete of its chat (RN6, RN7): T-POL3-76 and 77.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;

use crate::x::*;

const STEPS: [DeleteStep; 5] = [
    DeleteStep::Claimed,
    DeleteStep::Checked,
    DeleteStep::Recorded,
    DeleteStep::RecordGone,
    DeleteStep::FolderGone,
];

/// A delete held at a step while another window renames the chat, and both answers.
struct Race {
    chat: String,
    clone: PathBuf,
    left: Value,
    named: Value,
}

async fn race(g: &G, c: &mut Client, step: DeleteStep, unused: bool) -> Race {
    let (chat, _, clone) = clone_chat(&g.d, c, &g.w).await;
    let mut held = Held::at(g, step);
    let mut other = g.d.client().await;
    let params = json!({ "chatId": chat, "ifUnused": unused });
    let late = async {
        held.reached().await;
        // The name waits for the delete, so its answer comes only once that is let go.
        let release = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            held.let_go();
        };
        tokio::join!(rename(&mut other, &chat, "Mine"), release).0
    };
    let (left, named) = tokio::join!(c.call("chat.delete", params), late);
    Race {
        chat,
        clone,
        left,
        named,
    }
}

async fn is_listed(c: &mut Client, chat: &str) -> bool {
    chats(c).await.iter().any(|i| i["chatId"] == chat)
}

/// T-POL3-77 (RN7): at each step of an unused chat's delete exactly one wins: the name went in and the chat is there with it and its copy, or the chat is gone and the rename was refused.
#[tokio::test]
async fn t77_against_an_unused_chats_delete() {
    for step in STEPS {
        let at = format!("{step:?}");
        let g = G::new(&format!("p77{at}"));
        let mut c = g.d.client().await;
        let r = race(&g, &mut c, step, true).await;
        let gone = r.left["result"]["deleted"] == true;
        let went_in = r.named.get("result").is_some();
        assert!(gone != went_in, "{at}: {} and {}", r.left, r.named);
        assert_eq!(is_listed(&mut c, &r.chat).await, went_in, "{at}");
        assert_eq!(r.clone.exists(), went_in, "{at}: its copy");
        let store = g.d.daemon.store();
        let pending = store.read_pending_deletes().expect("pending");
        assert_eq!(pending, Vec::<String>::new(), "{at}");
        if went_in {
            assert_eq!(info(&mut c, &r.chat).await["title"], "Mine", "{at}");
            assert_eq!(g.d.meta(&r.chat)["name"], "Mine", "{at}");
        } else {
            let why = reason(&r.named);
            assert_eq!(why, Some("unknownChat"), "{at}: {}", r.named);
            assert!(!g.d.chat_dir(&r.chat).exists(), "{at}: a folder");
        }
        if matches!(step, DeleteStep::RecordGone | DeleteStep::FolderGone) {
            assert!(gone, "{at}: {}", r.left);
        }
    }
}

/// T-POL3-76 (RN6): a chat the user is deleting takes no name at any step, and the delete goes on.
#[tokio::test]
async fn t76_against_a_plain_delete() {
    for step in STEPS {
        let at = format!("{step:?}");
        let g = G::new(&format!("p76d{at}"));
        let mut c = g.d.client().await;
        let r = race(&g, &mut c, step, false).await;
        assert_eq!(r.left["result"]["deleted"], true, "{at}: {}", r.left);
        assert!(!is_listed(&mut c, &r.chat).await, "{at}");
        let meta = g.d.chat_dir(&r.chat).join("meta.json");
        assert!(!meta.exists(), "{at}: the name brought it back");
        let why = reason(&r.named);
        assert_eq!(why, Some("unknownChat"), "{at}: {}", r.named);
    }
}

/// T-POL3-77 (RN7): a chat with a name and no message stays when it is left and in the sweep of a new connection after a restart; without the name it goes.
#[tokio::test]
async fn t77_a_named_chat_stays() {
    let stays = json!({ "deleted": false, "cloneDeleted": false });
    let g = G::new("p77s");
    let mut c = g.d.client().await;
    let (with_copy, _, clone) = clone_chat(&g.d, &mut c, &g.w).await;
    let plain = read_only(&g, &mut c).await;
    for chat in [&with_copy, &plain] {
        let r = rename(&mut c, chat, "Mine").await;
        assert_eq!(r["result"], json!({ "title": "Mine" }), "{r}");
        assert_eq!(leave(&mut c, chat).await, stays, "left");
    }
    drop(c);
    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    for chat in [&with_copy, &plain] {
        assert_eq!(leave(&mut c, chat).await, stays, "the sweep");
        assert_eq!(info(&mut c, chat).await["title"], "Mine");
    }
    assert!(clone.join(".git").is_dir(), "its copy");
    for chat in [&with_copy, &plain] {
        let r = rename(&mut c, chat, "").await;
        assert_eq!(r["result"], json!({}), "{r}");
        assert_eq!(leave(&mut c, chat).await["deleted"], true, "no name");
        assert!(!is_listed(&mut c, chat).await);
    }
    assert!(!clone.exists());
}
