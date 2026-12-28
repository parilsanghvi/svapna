//! What needs a process of its own: the priority of the dream's thread (T-D6-52, P6), and what the log holds of a dream (QUIET).

use std::process::{Command, Stdio};
use std::time::Duration;

use crate::lab::MARK;
use crate::login::powershell;
use crate::w::*;

/// How many threads of this process work behind everything else.
fn behind() -> String {
    let id = std::process::id();
    powershell(&format!(
        "@((Get-Process -Id {id}).Threads | Where-Object {{ $_.PriorityLevel -eq 'BelowNormal' }}).Count"
    ))
}

#[test]
fn t52_the_thread_and_the_log() {
    // Both processes set up the shared lab folder; done here first, or they meet at git's config lock (#353).
    drop(Off::new("t52-first", "22 21:55"));
    let own = std::env::current_exe().expect("this program");
    let out = Command::new(own)
        .args(["--exact", "alone::t52_child", "--ignored", "--nocapture"])
        .stdin(Stdio::null())
        .output()
        .expect("the child");
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "t52_the_thread_and_the_log starts it in a process of its own"]
async fn t52_child() {
    let off = Off::new("t52", "22 21:55");
    let file = off.home.lab.home.join("logs").join("daemon.log");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
    svapna_daemon_lib::log::init(&file).expect("the log");
    let dd = off.start(&How::default()).await;
    dd.script.hold("labels");
    dd.to("22 22:06:59").await;
    dd.fc.advance(Duration::from_secs(1));
    until("a step of its own", || dd.script.is_held()).await;
    assert_eq!(behind(), "1", "a step");
    dd.script.release();
    dd.script.hold("build");
    until("the next question", || dd.tf.sent().len() == 2).await;
    dd.to("22 22:14:59").await;
    dd.fc.advance(Duration::from_secs(1));
    until("the commit", || dd.script.is_held()).await;
    assert_eq!(behind(), "0", "tasks may wait for memory's lock");
    dd.script.release();
    until("the end", || dd.script.built() == 1).await;
    dd.to("22 22:20").await;
    assert_eq!(behind(), "1", "after it");
    let key = dd.d().key.clone();
    let _home = dd.stop().await;
    let log = std::fs::read_to_string(&file).expect("the log");
    assert_eq!(log.matches("a dream call ended").count(), 5, "{log}");
    for secret in [MARK, &key, "DREAM-TEXT"] {
        assert!(!log.contains(secret), "{log}");
    }
}
