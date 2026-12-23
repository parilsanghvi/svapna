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
