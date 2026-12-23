//! An old entry takes no work (UC4, P2.2 X2, Y10): U2-96.

use std::path::Path;
use std::sync::{Arc, Mutex};

use svapna_daemon_lib::test_support::DeleteStep;

use crate::s::*;

/// The chat works, keeps an edit too and is deleted by hand, which keeps the copy; two more starts leave the folder whole, and no entry names it.
async fn work_survives(l: L, chat: &str, clone: &Path, at: &str) {
    let mut c = l.d.client().await;
    until(60, "the entry goes", || pending(&l.d).is_empty()).await;
    works(&l, &mut c, chat).await;
    put(clone, "left.txt", "an edit left in it\n");
    let r = delete(&mut c, &asking(chat, false)).await;
    assert_eq!(r["result"]["deleted"], true, "{at}: {r}");
    assert_eq!(r["result"]["keptReason"], "unbroughtWork", "{at}: {r}");
    let was = snap(clone);
    let mut l = l;
    for start in ["the second", "the third"] {
        assert_eq!(pending(&l.d), [] as [String; 0], "{at}, before {start}");
        drop(c);
        l = reopen(l, |_| {}).await;
        c = l.d.client().await;
        assert!(!is_listed(&mut c, chat).await);
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        same(&was, clone, &format!("{at}, {start} start"));
    }
    assert_eq!(pending(&l.d), [] as [String; 0], "{at}, at the end");
}

/// U2-96: an entry that a cut-off delete left, however it is spelled, is gone after the next start, so work made later is never swept; entries of other, deleted chats are worked off.
#[tokio::test]
async fn u96_after_a_crash() {
    type Spell = fn(&str) -> String;
    let spellings: [(&str, Spell); 4] = [
        ("as written", str::to_owned),
        ("forward slashes", |p| p.replace('\\', "/")),
        ("another case", str::to_uppercase),
        ("verbatim", |p| format!(r"\\?\{p}")),
    ];
    for unused in KINDS {
        for (name, spell) in spellings {
            let at = format!("ifUnused: {unused}, {name}");
            let l = L::new("u96c");
            let mut c = l.d.client().await;
            let (chat, clone) = copied(&l, &mut c).await;
            break_at(&l, DeleteStep::Recorded);
            let r = c.call("chat.delete", asking(&chat, unused)).await;
            assert!(r.get("error").is_some(), "{at}: {r}");
            let entry = clone.display().to_string();
            assert_eq!(pending(&l.d), std::slice::from_ref(&entry), "{at}");
            let store = l.d.daemon.store();
            store.remove_pending_delete(&entry).expect("respell");
            store.add_pending_delete(&spell(&entry)).expect("respell");
            let dead = l.w.svwt.join("dead");
            put(&dead, "a.txt", "a deleted chat's copy\n");
            let dead_entry = dead.display().to_string();
            store.add_pending_delete(&dead_entry).expect("another");
            drop((c, store));
            let l = reopen(l, |_| {}).await;
            until(60, "the dead chat's copy goes", || !dead.exists()).await;
            work_survives(l, &chat, &clone, &at).await;
        }
    }
}

/// U2-96 (Q5): with no crash, a record that can't be removed because a program holds it leaves the chat and takes the entry back at once.
#[tokio::test]
async fn u96_the_record_is_held() {
    for unused in KINDS {
        let at = format!("ifUnused: {unused}");
        let l = L::new("u96h");
        let mut c = l.d.client().await;
        let (chat, clone) = copied(&l, &mut c).await;
        let files: Arc<Mutex<Vec<std::fs::File>>> = Arc::default();
        let (dir, kept) = (l.d.chat_dir(&chat), Arc::clone(&files));
        let first = chat.clone();
        l.d.daemon.on_delete_step(Arc::new(move |chat, step| {
            let mut held = kept.lock().expect("held");
            if chat.as_str() == first && step == DeleteStep::Recorded && held.is_empty() {
                held.extend(hold_all(&dir));
            }
        }));
        let was = snap(&clone);
        let r = c.call("chat.delete", asking(&chat, unused)).await;
        assert!(!files.lock().expect("held").is_empty(), "{at}: the step");
        if unused {
            assert_eq!(r["result"], stays(), "{at}: {r}");
        } else {
            assert!(r.get("error").is_some(), "{at}: {r}");
        }
        assert!(is_listed(&mut c, &chat).await, "{at}");
        assert_eq!(pending(&l.d), [] as [String; 0], "{at}");
        same(&was, &clone, &at);
        files.lock().expect("held").clear();
        drop(c);
        let l = reopen(l, |_| {}).await;
        work_survives(l, &chat, &clone, &at).await;
    }
}

/// U2-70, 96: when a program takes one of the chat's files after the check, the chat stays with its copy or both are gone by the next start; the copy is never left on its own.
#[tokio::test]
async fn u96_one_file_is_held() {
    for unused in KINDS {
        let at = format!("ifUnused: {unused}");
        let l = L::new("u96o");
        let mut c = l.d.client().await;
        let (chat, clone) = copied(&l, &mut c).await;
        let file = l.d.chat_dir(&chat).join("queue.json");
        std::fs::write(&file, "{\"v\":1,\"pending\":[],\"returned\":[]}").expect("a queue");
        let held: Arc<Mutex<Option<std::fs::File>>> = Arc::default();
        let kept = Arc::clone(&held);
        l.d.daemon.on_delete_step(Arc::new(move |_, step| {
            if step == DeleteStep::Recorded {
                *kept.lock().expect("held") = Some(hold_one(&file));
            }
        }));
        let was = snap(&clone);
        let r = c.call("chat.delete", asking(&chat, unused)).await;
        assert!(
            held.lock().expect("held").take().is_some(),
            "{at}: the step"
        );
        assert_ne!(r["result"]["deleted"], true, "{at}: {r}");
        drop(c);
        let l = reopen(l, |_| {}).await;
        let mut c = l.d.client().await;
        if is_listed(&mut c, &chat).await {
            same(&was, &clone, &at);
        } else {
            until(30, "a copy with no chat goes", || !clone.exists()).await;
        }
        until(10, "its entry goes", || pending(&l.d).is_empty()).await;
    }
}

/// Opens every file of a chat so that others can read it and not remove it.
fn hold_all(dir: &Path) -> Vec<std::fs::File> {
    let entries = std::fs::read_dir(dir).expect("the chat").flatten();
    entries
        .filter(|e| e.path().is_file())
        .map(|e| hold_one(&e.path()))
        .collect()
}

fn hold_one(file: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(file)
        .expect("hold")
}
