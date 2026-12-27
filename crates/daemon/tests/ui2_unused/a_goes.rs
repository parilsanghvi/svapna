//! What may go (UC3, UC4): U2-65.

use std::path::Path;
use std::time::Duration;

use serde_json::json;
use svapna_protocol::WorkspaceState;

use crate::u::*;

/// The delete answers true, `chat.deleted` reaches every connection, and nothing of the chat is left.
async fn goes(
    l: &L,
    c: &mut Client,
    other: &mut Client,
    chat: &str,
    clone: Option<&Path>,
    at: &str,
) {
    let repo = snap(&l.w.repo);
    let r = leave(c, chat).await;
    assert_eq!(r["deleted"], true, "{at}: {r}");
    assert_eq!(r["cloneDeleted"], clone.is_some(), "{at}: {r}");
    for key in [
        "keptPath",
        "keptReason",
        "unbroughtCommits",
        "uncommittedChanges",
    ] {
        assert!(r.get(key).is_none(), "{at}: {r}");
    }
    told_gone(c, chat).await;
    told_gone(other, chat).await;
    nothing_left(l, c, chat, clone, at).await;
    assert!(!l.d.chat_dir(chat).exists(), "{at}: left a folder");
    same(&repo, &l.w.repo, at);
}

/// U2-65: a chat nobody has used goes, whatever its copy came to, and whether or not its mode was set, with `chat.deleted` on every connection and the user's repository untouched.
#[tokio::test]
async fn u65_a_new_chat_goes() {
    let l = L::new("u65");
    let mut c = l.d.client().await;
    let mut other = l.d.client().await;

    let (chat, clone) = copied(&l, &mut c).await;
    goes(&l, &mut c, &mut other, &chat, Some(&clone), "copy ready").await;

    let chat = read_only(&l, &mut c).await;
    goes(&l, &mut c, &mut other, &chat, None, "read-only").await;
    assert!(l.w.plain.join("a.txt").exists());

    let (chat, clone) = copied(&l, &mut c).await;
    went_well(&set_mode(&mut c, &chat, "acceptEdits").await);
    assert_eq!(info(&mut c, &chat).await["lastSeq"], 1);
    goes(&l, &mut c, &mut other, &chat, Some(&clone), "a mode set").await;

    let (chat, clone) = copied(&l, &mut c).await;
    went_well(&subscribe(&mut c, &chat).await);
    let at = "subscribed itself";
    goes(&l, &mut c, &mut other, &chat, Some(&clone), at).await;

    let (chat, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &chat).await;
    let config = config_with(&mut c, &project, &json!({ "defaultMode": "acceptEdits" })).await;
    set_config(&mut c, &project, config).await;
    let (chat, clone) = copied(&l, &mut c).await;
    assert_eq!(info(&mut c, &chat).await["mode"], "acceptEdits");
    let at = "the default mode stored";
    goes(&l, &mut c, &mut other, &chat, Some(&clone), at).await;
}

/// U2-65: a chat whose copy failed goes: once for real, and once as the record looks after a restart.
#[tokio::test]
async fn u65_a_failed_copy() {
    let l = L::new("u65f");
    let mut c = l.d.client().await;
    let mut other = l.d.client().await;
    std::fs::remove_dir(&l.w.svwt).expect("the empty clone root");
    std::fs::write(&l.w.svwt, "not a folder\n").expect("a file in its place");
    let (chat, _) = new_chat(&mut c, &l.w.repo).await;
    assert_eq!(settled(&l.d, &chat).await, "failed");
    goes(&l, &mut c, &mut other, &chat, None, "failed").await;
    std::fs::remove_file(&l.w.svwt).expect("the file");
    std::fs::create_dir(&l.w.svwt).expect("the clone root again");

    let (chat, clone) = copied(&l, &mut c).await;
    std::fs::remove_dir_all(&clone).expect("the copy");
    tamper(&l.d.daemon.store(), &chat, |r| {
        r.state = WorkspaceState::Failed;
        r.path = None;
    });
    goes(&l, &mut c, &mut other, &chat, None, "failed and gone").await;
}

/// U2-65: a copy being made stops, and an install that runs in one is ended with every process of it.
#[tokio::test]
async fn u65_a_copy_being_made_stops() {
    let l = L::new("u65p");
    let mut c = l.d.client().await;
    let hold = Hold::new(&l.w.repo, 30);
    let (chat, project) = new_chat(&mut c, &l.w.repo).await;
    let r = leave(&mut c, &chat).await;
    assert_eq!(r["deleted"], true, "{r}");
    told_gone(&mut c, &chat).await;
    nothing_left(&l, &mut c, &chat, None, "while it copies").await;
    assert_eq!(clones(&l.w), [] as [String; 0]);
    hold.release();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(clones(&l.w), [] as [String; 0], "it goes on by itself");

    let marks = l.w.base.join("marks");
    std::fs::create_dir_all(&marks).expect("marks");
    let pid_file = marks.join("pid");
    let install = format!(
        "cat /proc/$$/winpid > {}; sleep 300; true",
        crate::h24::posix(&pid_file)
    );
    let (keep, _) = copied(&l, &mut c).await;
    let config = config_with(&mut c, &project, &json!({ "install": install })).await;
    set_config(&mut c, &project, config).await;
    let (chat, _) = new_chat(&mut c, &l.w.repo).await;
    until(120, "the install starts", || {
        std::fs::read_to_string(&pid_file).is_ok_and(|t| t.trim().parse::<u32>().is_ok())
    })
    .await;
    let pid = std::fs::read_to_string(&pid_file).expect("pid");
    let pid: u32 = pid.trim().parse().expect("a process id");
    assert!(alive(pid), "the install runs");
    let r = leave(&mut c, &chat).await;
    assert_eq!(r["deleted"], true, "{r}");
    until(30, "the install is gone", || !alive(pid)).await;
    nothing_left(&l, &mut c, &chat, None, "during its install").await;
    assert_eq!(clones(&l.w).len(), 1, "the other chat's copy alone");
    assert!(is_listed(&mut c, &keep).await);
}

/// Whether a process with this id runs.
fn alive(pid: u32) -> bool {
    let filter = format!("PID eq {pid}");
    let out = std::process::Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &filter])
        .output()
        .expect("tasklist");
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

/// U2-65: another connection that had the chat open and left it, or dropped, no longer keeps it.
#[tokio::test]
async fn u65_another_window_left() {
    let l = L::new("u65o");
    let mut c = l.d.client().await;
    let chat = read_only(&l, &mut c).await;
    let mut other = l.d.client().await;
    went_well(&subscribe(&mut other, &chat).await);
    assert_eq!(leave(&mut c, &chat).await, stays());
    went_well(&on_chat(&mut other, "chat.unsubscribe", &chat).await);
    assert_eq!(leave(&mut c, &chat).await["deleted"], true);

    let chat = read_only(&l, &mut c).await;
    went_well(&subscribe(&mut other, &chat).await);
    assert_eq!(leave(&mut c, &chat).await, stays());
    other.close();
    soon_goes(&mut c, &chat).await;
}

/// The delete answers true within ten seconds: the daemon learns of a dropped connection in its own time.
pub async fn soon_goes(c: &mut Client, chat: &str) {
    for _ in 0..200 {
        let r = leave(c, chat).await;
        if r["deleted"] == true {
            return;
        }
        assert_eq!(r, stays());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the dropped connection still keeps {chat}");
}
