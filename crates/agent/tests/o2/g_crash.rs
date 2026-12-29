//! A process killed during the ignored copy, and what the next start leaves: T-O2-21, 23, recovery half.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use svapna_agent::workspace::{
    PrepareRequest, WorkspaceEnv, prepare_clone, recover_at_start, sweep_pending_deletes,
};
use svapna_agent::{CancelToken, seams};
use svapna_protocol::WorkspaceState;
use svapna_store::{ChatId, Store};

use crate::w::*;

const CHILD_LAB: &str = "SVAPNA_O2_CHILD_LAB";
const CHILD_CHAT: &str = "SVAPNA_O2_CHILD_CHAT";

/// Past what the copy holds in memory, so it writes a partial file.
const BIG: u64 = 9 * 1024 * 1024;

/// T-O2-21: a real kill in the middle of a file leaves a `preparing` record; the next start fails the attempt and deletes both folders and nothing else, and the attempt after it copies again (L2, Y9).
#[test]
fn t21_killed_during_the_copy() {
    let w = W::new("t21k");
    let big = vec![7_u8; usize::try_from(BIG).expect("size")];
    w.lab.put("node_modules/big.bin", big);
    let other = w.copy(&[".env"]);
    let kept = snap(&other.clone());
    let chat = w.lab.chat();
    let at = w.lab.base().join("child-is-there");
    let mut child = Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", "g_crash::o2_child", "--ignored", "--nocapture"])
        .env(CHILD_LAB, w.lab.base())
        .env(CHILD_CHAT, chat.as_str())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the child");
    let end = Instant::now() + Duration::from_secs(60);
    while !at.exists() {
        let early = child.try_wait().expect("wait");
        assert!(early.is_none(), "the child ended early: {early:?}");
        assert!(Instant::now() < end, "the child never reached the copy");
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().expect("kill");
    child.wait().expect("wait");
    let short = chat.short().to_string();
    let (clone, staging) = (
        w.lab.svwt.join(&short),
        w.lab.svwt.join(format!("{short}.copy")),
    );
    assert_eq!(w.lab.record(&chat).state, WorkspaceState::Preparing);
    let partial: u64 = sizes(&staging, "").values().sum();
    assert!(partial > 0 && partial < BIG, "{partial} bytes staged");
    assert!(clone.join(".env").is_file());
    assert!(!clone.join("node_modules/big.bin").exists());
    assert_eq!(recover_at_start(&w.lab.env, &w.lab.store), 1);
    sweep_pending_deletes(&w.lab.env, &w.lab.store);
    let rec = w.lab.record(&chat);
    assert_eq!((rec.state, rec.attempts), (WorkspaceState::Failed, 1));
    assert!(rec.path.is_none() && rec.copied_items.is_none());
    assert_eq!(w.clones(), [other.chat.short().to_string()]);
    same_snap(&kept, &snap(&other.clone()), "the other chat's clone");
    let again = w.attempt_for(&w.lab.env, &chat, rec.attempts, &|| {
        listing(&[".env", "node_modules/"])
    });
    assert_eq!(again.rec.state, WorkspaceState::Ready, "{:?}", again.rec);
    w.check(&again);
}

/// The process [`t21_killed_during_the_copy`] kills: it makes the clone and stops for good inside the big file.
#[test]
#[ignore = "started by t21_killed_during_the_copy"]
fn o2_child() {
    let (Some(base), Ok(chat)) = (std::env::var_os(CHILD_LAB), std::env::var(CHILD_CHAT)) else {
        return;
    };
    let base = PathBuf::from(base);
    let env = WorkspaceEnv {
        git: Some(git_exe()),
        home: base.join("home"),
        clones_root: base.join("svwt"),
        global_excludes: Some(base.join("global-ignore")),
    };
    let store = Store::open(&env.home);
    let chat = ChatId::parse(&chat).expect("chat");
    let at = base.join("child-is-there");
    seams::set_copy_chunk_hook(Some(Box::new(move |src, copied| {
        if src.ends_with("big.bin") && copied > BIG - 1024 * 1024 {
            std::fs::write(&at, "there").expect("marker");
            std::thread::sleep(Duration::from_secs(120));
        }
    })));
    let request = PrepareRequest {
        folder: &base.join("repo"),
        attempts: 0,
        cancel: &CancelToken::new(),
        config: Some(&|| listing(&[".env", "node_modules/"])),
        install: None,
    };
    let _ = prepare_clone(&env, &store, &chat, &request, &mut |_| {});
}

/// T-O2-21: a staging folder no `preparing` chat owns is removed at the next start too, and the clone beside it stays (L2, SQ12).
#[test]
fn t21_stray_staging_folder() {
    let w = W::new("t21s");
    let done = w.copy(&[".env"]);
    let before = snap(&done.clone());
    let short = done.chat.short().to_string();
    for name in [format!("{short}.copy"), "0badc0de.copy".to_owned()] {
        put(&w.lab.svwt.join(name), "left.tmp", "left\n");
    }
    recover_at_start(&w.lab.env, &w.lab.store);
    sweep_pending_deletes(&w.lab.env, &w.lab.store);
    same_snap(&before, &snap(&done.clone()), "the clone");
    assert_eq!(w.clones(), [short]);
}
