//! The order of a delete (UC4, P2.2 Y9): U2-70.

use std::path::{Path, PathBuf};

use svapna_daemon_lib::test_support::DeleteStep;

use crate::s::*;

/// A chat to delete: an unused one for `ifUnused`, one whose work was brought back for a plain delete.
async fn a_chat(l: &L, c: &mut Client, unused: bool) -> (String, PathBuf) {
    let (chat, clone) = copied(l, c).await;
    if !unused {
        works(l, c, &chat).await;
        brought(l);
    }
    (chat, clone)
}

/// The chat is listed with its copy byte for byte whole, and the file has no entry.
async fn whole(l: &L, c: &mut Client, chat: &str, clone: &Path, was: &Snap, at: &str) {
    until(60, "the entry goes", || pending(&l.d).is_empty()).await;
    assert!(is_listed(c, chat).await, "{at}");
    assert_eq!(ws(&l.d, chat).as_deref(), Some("ready"), "{at}");
    same(was, clone, at);
}

async fn gone(l: &L, c: &mut Client, chat: &str, clone: &Path, at: &str) {
    until(60, "the sweep", || {
        !clone.exists() && pending(&l.d).is_empty()
    })
    .await;
    nothing_left(l, c, chat, Some(clone), at).await;
}

/// U2-70: stopped before the record goes, the chat and its copy are whole at the next start and the same delete then works, or the chat takes a message.
#[tokio::test]
async fn u70_stopped_before_the_record_goes() {
    for unused in KINDS {
        for step in [
            DeleteStep::Claimed,
            DeleteStep::Checked,
            DeleteStep::Recorded,
        ] {
            let at = format!("ifUnused: {unused}, {step:?}");
            let l = L::new("u70b");
            let mut c = l.d.client().await;
            let (chat, clone) = a_chat(&l, &mut c, unused).await;
            let (kept, copy) = copied(&l, &mut c).await;
            break_at(&l, step);
            for (chat, clone) in [(&chat, &clone), (&kept, &copy)] {
                let before = pending(&l.d);
                let r = c.call("chat.delete", asking(chat, unused)).await;
                assert!(r.get("error").is_some(), "{at}: {r}");
                let mut want = before;
                if step == DeleteStep::Recorded {
                    want.push(clone.display().to_string());
                }
                assert_eq!(pending(&l.d), want, "{at}");
            }
            let (was, other) = (snap(&clone), snap(&copy));
            drop(c);
            let l = reopen(l, |_| {}).await;
            let mut c = l.d.client().await;
            whole(&l, &mut c, &chat, &clone, &was, &at).await;
            whole(&l, &mut c, &kept, &copy, &other, &at).await;

            let r = delete(&mut c, &asking(&chat, unused)).await;
            assert_eq!(r["result"]["deleted"], true, "{at}: {r}");
            gone(&l, &mut c, &chat, &clone, &at).await;
            l.d.tt.push(say("ok"));
            went_well(&subscribe(&mut c, &kept).await);
            went_well(&send(&mut c, &kept, "hello").await);
            idle(&mut c, &kept).await;
            assert_eq!(of(&l.d.messages(&kept), "userMessage").len(), 1);
        }
    }
}

/// U2-70: stopped once the record is gone, in the middle of the folder too, the next start finishes the delete.
#[tokio::test]
async fn u70_stopped_after_the_record_went() {
    for unused in KINDS {
        for (step, half) in [
            (DeleteStep::RecordGone, false),
            (DeleteStep::RecordGone, true),
            (DeleteStep::FolderGone, false),
        ] {
            let at = format!("ifUnused: {unused}, {step:?}, half: {half}");
            let l = L::new("u70a");
            let mut c = l.d.client().await;
            let (chat, clone) = a_chat(&l, &mut c, unused).await;
            break_at(&l, step);
            let r = c.call("chat.delete", asking(&chat, unused)).await;
            assert!(r.get("error").is_some(), "{at}: {r}");
            if step == DeleteStep::RecordGone {
                assert_eq!(pending(&l.d), [clone.display().to_string()], "{at}");
                assert!(clone.join(".git").is_dir(), "{at}");
            }
            drop(c);
            let l = reopen(l, |_| {
                if half {
                    std::fs::remove_dir_all(clone.join("src")).expect("half the copy");
                }
            })
            .await;
            let mut c = l.d.client().await;
            gone(&l, &mut c, &chat, &clone, &at).await;
            assert_eq!(clones(&l.w), [] as [String; 0], "{at}");
        }
    }
}

/// U2-70: stopped while the record goes, the chat is listed and whole or gone with its copy, never listed with half a copy, and no copy is left without a chat or an entry.
#[tokio::test]
async fn u70_stopped_while_the_record_goes() {
    for unused in KINDS {
        for how_many in 1..=8 {
            let at = format!("ifUnused: {unused}, {how_many} files gone");
            let l = L::new("u70w");
            let mut c = l.d.client().await;
            let (chat, clone) = a_chat(&l, &mut c, unused).await;
            break_at(&l, DeleteStep::Recorded);
            let r = c.call("chat.delete", asking(&chat, unused)).await;
            assert!(r.get("error").is_some(), "{at}: {r}");
            let was = snap(&clone);
            drop(c);
            let mut all = false;
            let l = reopen(l, |home| {
                all = take(&home.join("chats").join(&chat), how_many);
            })
            .await;
            let mut c = l.d.client().await;
            if is_listed(&mut c, &chat).await {
                same(&was, &clone, &at);
            } else {
                until(60, "the sweep", || !clone.exists()).await;
            }
            until(10, "its entry goes", || pending(&l.d).is_empty()).await;
            if all {
                assert!(!clone.exists(), "{at}: the record had gone");
                break;
            }
        }
    }
}

/// Removes the first `n` files of a chat in the order a delete does, its meta and then its copy's record at the end and its tasks kept; says whether that was all.
fn take(dir: &Path, n: usize) -> bool {
    let name = |p: &PathBuf| p.file_name().expect("name").to_string_lossy().into_owned();
    let entries = std::fs::read_dir(dir).expect("the chat").flatten();
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.path())
        .filter(|p| p.is_file() && !name(p).starts_with("tasks.jsonl"))
        .collect();
    files.sort_by_key(|p| (name(p) == "workspace.json", name(p) == "meta.json", name(p)));
    for file in files.iter().take(n) {
        std::fs::remove_file(file).expect("remove");
    }
    n >= files.len()
}
