//! `chat.delete` without `ifUnused` is as before, with `deleted` in its answer (Q2): U2-72.

use serde_json::{Value, json};

use crate::u::*;

/// `chat.delete` with `ifUnused` left out, or false.
fn plain(chat: &str, named: bool) -> Value {
    if named {
        json!({ "chatId": chat, "ifUnused": false })
    } else {
        json!({ "chatId": chat })
    }
}

/// U2-72: it deletes a chat with messages, open in another window or not, says `deleted` also when the copy is kept, and refuses a busy or an unknown chat as an error.
#[tokio::test]
async fn u72_the_plain_delete() {
    let l = L::new("u72");
    let mut c = l.d.client().await;
    let mut other = l.d.client().await;
    for named in [false, true] {
        let r = c.call("chat.delete", plain(UNKNOWN, named)).await;
        assert_eq!(reason(&r), Some("unknownChat"), "{r}");

        let (chat, clone) = copied(&l, &mut c).await;
        let hold = gate();
        l.d.tt.push(held(say("ok"), &hold));
        went_well(&send(&mut c, &chat, "hello").await);
        let r = c.call("chat.delete", plain(&chat, named)).await;
        assert_eq!(reason(&r), Some("chatBusy"), "{r}");
        open(&hold);
        idle(&mut c, &chat).await;
        went_well(&subscribe(&mut other, &chat).await);
        let r = delete(&mut c, &plain(&chat, named)).await;
        let want = json!({ "deleted": true, "cloneDeleted": true });
        assert_eq!(r["result"], want, "{r}");
        told_gone(&mut other, &chat).await;
        nothing_left(&l, &mut c, &chat, Some(&clone), "plain").await;

        let (chat, clone) = copied(&l, &mut c).await;
        put(&clone, "new.txt", "new\n");
        let was = snap(&clone);
        let r = c.call("chat.delete", plain(&chat, named)).await;
        let result = &r["result"];
        assert_eq!(result["deleted"], true, "{r}");
        assert_eq!(result["cloneDeleted"], false, "{r}");
        assert_eq!(result["keptReason"], "unbroughtWork", "{r}");
        assert_eq!(result["uncommittedChanges"], true, "{r}");
        let kept = std::path::Path::new(result["keptPath"].as_str().expect("path"));
        assert_eq!(long(kept), clone, "{r}");
        kept_whole(&was, &clone, "the kept copy");
        assert!(!is_listed(&mut c, &chat).await);
        assert_eq!(pending(&l.d), [] as [String; 0]);
    }
}

/// U2-72: a chat with nothing but a mode change, deleted by hand, keeps its `deleted.json` with how much it held; with `ifUnused` it leaves nothing (U2-65).
#[tokio::test]
async fn u72_a_mode_change_alone() {
    let l = L::new("u72m");
    let mut c = l.d.client().await;
    for named in [false, true] {
        let (chat, project) = new_chat(&mut c, &l.w.plain).await;
        assert_eq!(settled(&l.d, &chat).await, "readOnly");
        went_well(&set_mode(&mut c, &chat, "acceptEdits").await);
        assert_eq!(info(&mut c, &chat).await["lastSeq"], 1);
        let r = delete(&mut c, &plain(&chat, named)).await;
        assert_eq!(r["result"]["deleted"], true, "{r}");
        nothing_left(&l, &mut c, &chat, None, "a mode change alone").await;
        let file = l.d.chat_dir(&chat).join("deleted.json");
        let mut kept = Value::Null;
        until(10, "its deleted.json", || {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            kept = serde_json::from_str(&text).unwrap_or_default();
            !kept.is_null()
        })
        .await;
        let shape = json!({ "messages": 1, "spans": 1, "tasks": [] });
        assert_eq!(kept["shape"], shape, "{kept}");
        assert_eq!(kept["projectId"], json!(project), "{kept}");
    }
}
