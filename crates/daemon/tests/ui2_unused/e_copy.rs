//! A copy worth keeping keeps its chat (UC4, P2.2 X2): U2-69.

use std::path::Path;
use std::time::Duration;

use serde_json::json;
use svapna_protocol::WorkspaceState;

use crate::b_stays::lock;
use crate::u::*;

/// The delete answers false, touches neither the copy nor the list, and the chat still opens, lists and takes a message.
async fn kept(l: &L, c: &mut Client, chat: &str, clone: &Path, at: &str) {
    let was = snap(clone);
    assert_eq!(leave(c, chat).await, stays(), "{at}");
    same(&was, clone, at);
    assert_eq!(pending(&l.d), [] as [String; 0], "{at}");
    assert!(heard(c, chat).await.iter().all(|m| m != "chat.deleted"));
    assert!(is_listed(c, chat).await, "{at}");
    went_well(&subscribe(c, chat).await);
    went_well(&send(c, chat, "hello").await);
    idle(c, chat).await;
    assert_eq!(of(&l.d.messages(chat), "userMessage").len(), 1, "{at}");
}

/// U2-69: a new, an edited or a deleted file, a copy svapna can't trust, and a path that isn't its own copy each keep the chat.
#[tokio::test]
async fn u69_work_in_the_copy() {
    let l = L::new("u69");
    l.d.tt.route(|_| Some(say("ok")));
    let mut c = l.d.client().await;

    let (chat, clone) = copied(&l, &mut c).await;
    put(&clone, "new.txt", "new\n");
    kept(&l, &mut c, &chat, &clone, "a new file").await;

    let (chat, clone) = copied(&l, &mut c).await;
    put(&clone, "src/a.js", "// edited\n");
    kept(&l, &mut c, &chat, &clone, "an edited file").await;

    let (chat, clone) = copied(&l, &mut c).await;
    std::fs::remove_file(clone.join("src").join("a.js")).expect("a.js");
    kept(&l, &mut c, &chat, &clone, "a deleted file").await;

    let (chat, clone) = copied(&l, &mut c).await;
    tamper(&l.d.daemon.store(), &chat, |r| {
        r.state = WorkspaceState::Damaged;
    });
    let was = snap(&clone);
    assert_eq!(leave(&mut c, &chat).await, stays(), "damaged");
    same(&was, &clone, "damaged");
    assert!(is_listed(&mut c, &chat).await);
}

/// U2-69: a recorded path that is the user's checkout, or a link in the clone root, keeps the chat, and nothing there is touched.
#[tokio::test]
async fn u69_a_path_that_is_not_its_copy() {
    let l = L::new("u69p");
    let mut c = l.d.client().await;
    put(&l.w.victim, "v.txt", "victim\n");
    let link = l.w.svwt.join("linked");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&l.w.victim)
        .output()
        .expect("mklink");
    assert!(made.status.success(), "{made:?}");
    for to in [&l.w.repo, &link] {
        let at = to.display().to_string();
        let (chat, _) = copied(&l, &mut c).await;
        tamper(&l.d.daemon.store(), &chat, |r| r.path = Some(at.clone()));
        let (repo, victim) = (snap(&l.w.repo), snap(&l.w.victim));
        assert_eq!(leave(&mut c, &chat).await, stays(), "{at}");
        same(&repo, &l.w.repo, &at);
        same(&victim, &l.w.victim, &at);
        assert_eq!(pending(&l.d), [] as [String; 0], "{at}");
        assert!(is_listed(&mut c, &chat).await, "{at}");
    }
    std::fs::remove_dir(&link).expect("the link");
}

/// U2-69: a changed file that another program holds open can't be judged, so the chat stays; once let go and as it was, it goes.
#[tokio::test]
async fn u69_a_held_changed_file() {
    let l = L::new("u69h");
    let mut c = l.d.client().await;
    let (chat, clone) = copied(&l, &mut c).await;
    let file = clone.join("src").join("a.js");
    let later = std::time::SystemTime::now() + Duration::from_secs(3_600);
    let open = std::fs::OpenOptions::new().write(true).open(&file);
    open.expect("open").set_modified(later).expect("a new time");
    let held = lock(&file);
    assert_eq!(leave(&mut c, &chat).await, stays(), "held");
    assert_eq!(pending(&l.d), [] as [String; 0]);
    drop(held);
    assert!(clone.join(".git").is_dir());
    assert_eq!(leave(&mut c, &chat).await["deleted"], true, "let go");
    assert!(!clone.exists());
}

/// U2-69: what isn't work goes with the chat: an install's committed changes, copied ignored files, edited by hand or not, an ignored file made by hand, and a copy that is already gone (Q5).
#[tokio::test]
async fn u69_nothing_worth_keeping() {
    let l = L::new("u69n");
    let mut c = l.d.client().await;
    let (chat, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &chat).await;
    let clone = clone_dir(&l.d, &chat);
    put(&clone, "cache/made.bin", "by hand\n");
    assert_eq!(leave(&mut c, &chat).await["deleted"], true, "ignored");
    assert!(!clone.exists());

    let (chat, clone) = copied(&l, &mut c).await;
    std::fs::remove_dir_all(&clone).expect("the copy");
    let r = leave(&mut c, &chat).await;
    assert_eq!(r["deleted"], true, "the copy is gone: {r}");
    nothing_left(&l, &mut c, &chat, Some(&clone), "the copy is gone").await;

    let install = "echo gen > gen.txt; echo '# more' >> README.md";
    for (at, changes, edit) in [
        ("an install", json!({ "install": install }), false),
        (
            "copied files",
            json!({ "install": "", "copyIgnored": [".env.local", "cache/**"] }),
            false,
        ),
        (
            "both, and one edited",
            json!({ "install": install, "copyIgnored": [".env.local"] }),
            true,
        ),
    ] {
        let config = config_with(&mut c, &project, &changes).await;
        set_config(&mut c, &project, config).await;
        let (chat, clone) = copied(&l, &mut c).await;
        let installed = changes["install"] == install;
        assert_eq!(clone.join("gen.txt").exists(), installed, "{at}");
        let copies = changes["copyIgnored"].is_array();
        assert_eq!(clone.join(".env.local").exists(), copies, "{at}");
        if edit {
            put(&clone, ".env.local", "LOCAL=2\n");
        }
        let r = leave(&mut c, &chat).await;
        assert_eq!(r["deleted"], true, "{at}: {r}");
        nothing_left(&l, &mut c, &chat, Some(&clone), at).await;
    }
}

/// U2-70, 96 (UC4): a delete that fails before the record goes, or whose copy X2 keeps, writes no entry for the copy and takes away an older one.
#[tokio::test]
async fn u96_a_delete_that_does_not_go_clears_the_entry() {
    let l = L::new("u96k");
    let mut c = l.d.client().await;
    let mut left = Vec::new();
    for fails in [true, false] {
        for unused in [true, false] {
            let (chat, clone) = copied(&l, &mut c).await;
            went_well(&set_mode(&mut c, &chat, "acceptEdits").await);
            let entry = clone.display().to_string();
            let store = l.d.daemon.store();
            store.add_pending_delete(&entry).expect("an old entry");
            let held = if fails {
                Some(readable(&l.d.chat_dir(&chat).join("messages.jsonl")))
            } else {
                put(&clone, "new.txt", "new\n");
                None
            };
            let p = json!({ "chatId": chat, "ifUnused": unused });
            let r = c.call("chat.delete", p).await;
            if unused {
                assert_eq!(r["result"], stays(), "{r}");
            } else if fails {
                assert!(r.get("error").is_some(), "{r}");
            } else {
                assert_eq!(r["result"]["keptReason"], "unbroughtWork", "{r}");
            }
            drop(held);
            assert!(clone.join(".git").is_dir());
            assert_eq!(is_listed(&mut c, &chat).await, unused || fails);
            if pending(&l.d).contains(&entry) {
                left.push(format!("ifUnused: {unused}, a file held: {fails}"));
            }
            store.remove_pending_delete(&entry).expect("the entry");
        }
    }
    assert_eq!(left, [] as [String; 0], "the old entry is still there");
}

/// Opens a file so that others can read it and not remove it.
pub fn readable(file: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(file)
        .expect("hold")
}

/// U2-70 (P2.2 X3): with an unchanged file held open the chat goes at once and its folder at the next start.
#[tokio::test]
async fn u70_a_held_unchanged_file() {
    let l = L::new("u70h");
    let mut c = l.d.client().await;
    let (chat, clone) = copied(&l, &mut c).await;
    put(&clone, "cache/held.bin", "held\n");
    let held = lock(&clone.join("cache").join("held.bin"));
    let r = leave(&mut c, &chat).await;
    assert_eq!(r["deleted"], true, "{r}");
    assert!(!is_listed(&mut c, &chat).await);
    assert_eq!(pending(&l.d), [clone.display().to_string()]);
    drop((held, c));
    let l = l.restart(&Opts::default()).await;
    let mut c = l.d.client().await;
    until(60, "the start-up sweep", || !clone.exists()).await;
    until(10, "its entry goes", || pending(&l.d).is_empty()).await;
    nothing_left(&l, &mut c, &chat, Some(&clone), "swept").await;
}
