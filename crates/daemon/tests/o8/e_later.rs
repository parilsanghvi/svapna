//! Only at creation (F8, F9, N4, V7): T-O8-27, 29 to 32.

use serde_json::json;
use svapna_protocol::{AUTO_NOTICE_VERSION, AutoAvailability};

use crate::h::*;

/// T-O8-27, 29, 30, 31 (F8, F9, N4, O8-A4, O8-A5): a chat keeps the mode it started in, whatever the default, the config's state, availability, the notice or a restart does later.
#[tokio::test]
async fn t30_existing_chats_stay() {
    let w = world("t30");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t30", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    set_default(&a, &mut c, &p, "auto").await;
    let why = Some(("auto", "noticeNotAcknowledged"));
    let ask = starts(&a, &mut c, &folder, "ask", why, "before the notice").await;
    ack_current(&mut c, &p).await;
    let auto = starts(&a, &mut c, &folder, "auto", None, "auto").await;
    set_default(&a, &mut c, &p, "acceptEdits").await;
    let edits = starts(&a, &mut c, &folder, "acceptEdits", None, "acceptEdits").await;
    let chats = [(&ask, "ask"), (&auto, "auto"), (&edits, "acceptEdits")];
    for default in MODES {
        set_default(&a, &mut c, &p, default).await;
        for (chat, mode) in chats {
            started_in(&a, &mut c, chat, mode, default).await;
        }
    }
    out_edit(&a, &p, "ask");
    let held = Some(("auto", "configHeld"));
    let _ = starts(&a, &mut c, &folder, "ask", held, "held").await;
    for (chat, mode) in chats {
        started_in(&a, &mut c, chat, mode, "held").await;
    }
    set_default(&a, &mut c, &p, "auto").await;
    drop(c);

    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.client().await;
    for (chat, mode) in chats {
        started_in(&a, &mut c, chat, mode, "restarted").await;
    }
    let _ = starts(&a, &mut c, &folder, "auto", None, "restarted").await;
    drop(c);
    let off = Opts {
        avail: Some(AutoAvailability::Off),
        ..Opts::default()
    };
    let a = a.restart(&w, &off).await;
    let mut c = a.client().await;
    for (chat, mode) in chats {
        started_in(&a, &mut c, chat, mode, "off").await;
    }
    let r = set_mode(&mut c, &ask, "auto").await;
    assert_eq!(reason(&r), Some("autoUnavailable"), "{r}");
    let why = Some(("auto", "autoUnavailable"));
    let _ = starts(&a, &mut c, &folder, "ask", why, "off").await;
}

/// T-O8-32 (F9, V7, A3 D1, M5, O8-A5): a raised notice leaves a chat in Auto with `noticeChanged`; new chats start in Ask until the new notice is accepted.
#[tokio::test]
async fn t32_raised_notice() {
    let w = world("t32");
    let a = A::start(&w, "o8-t32", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &w.repo).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let chat = starts(&a, &mut c, &w.repo, "auto", None, "current").await;
    let _ = clone_of(&a, &chat).await;
    drop(c);
    let raised = Opts {
        notice: Some(AUTO_NOTICE_VERSION + 1),
        ..Opts::default()
    };
    let a = a.restart(&w, &raised).await;
    let mut c = a.ready().await;
    started_in(&a, &mut c, &chat, "auto", "raised").await;
    let causes = json!(["noticeChanged"]);
    assert_eq!(info(&mut c, &chat).await.0["autoDegraded"], causes);
    let why = Some(("auto", "noticeNotAcknowledged"));
    let _ = starts(&a, &mut c, &w.repo, "ask", why, "raised").await;
    script(&a, vec![rs("git push")]);
    let prompt = to_prompt(&a, &mut c, &chat).await;
    let stop = json!({ "kind": "degraded", "causes": causes });
    assert_eq!(prompt["stop"], stop);
    answered(&mut c, &chat, &prompt, "deny").await;
    let _ = finish(&a, &mut c, &chat).await;
    assert_eq!(a.fj.calls(), 0);
    let r = ack_at(&mut c, &p, AUTO_NOTICE_VERSION + 1).await;
    assert_eq!(r["result"], json!({}), "{r}");
    assert_eq!(info(&mut c, &chat).await.0["autoDegraded"], json!([]));
    assert_eq!(stored(&a, &chat, "modeChanged").len(), 1);
    let _ = starts(&a, &mut c, &w.repo, "auto", None, "accepted").await;
}
