//! What a task with 11 MB of pictures holds between its requests (T-PC-28), in a process of its own.

use std::process::Command;
use std::sync::{Arc, Mutex};

use svapna_agent::RunOutcome;

use crate::gm::{self, one, rf};
use crate::rig::{HELIUM, Hook, Rig, With, lock};
use crate::runs::{BOTH, add};

const JOB: &str = "SVAPNA_B8_BETWEEN_REQUESTS";
const MB: f64 = 1_048_576.0;

/// This process's memory now, in MB.
fn now() -> f64 {
    let id = std::process::id();
    let script = format!("(Get-Process -Id {id}).PrivateMemorySize64");
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("powershell");
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse::<f64>().expect("a number") / MB
}

/// T-PC-28 (MG3): after each answer and before the next request, memory is back within 5 MB of its value before the first.
#[test]
fn t28_nothing_is_kept_between_requests() {
    let out = Command::new(std::env::current_exe().expect("this test"))
        .args(["memory::child", "--exact", "--ignored", "--nocapture"])
        .env(JOB, "1")
        .output()
        .expect("a child");
    let text = String::from_utf8_lossy(&out.stdout);
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}{errors}");
    assert!(text.contains("LOOKED"), "{text}{errors}");
}

/// The run of the test above.
#[tokio::test]
#[ignore = "started by the test above"]
async fn child() {
    if std::env::var_os(JOB).is_none() {
        return;
    }
    let rig = Rig::reading("b8t28m", [], BOTH);
    let chat = rig.chat_on(HELIUM);
    for (number, bytes) in [(1, 5_000_000), (2, 5_000_000), (3, 1_000_000)] {
        add(&rig, &chat, number, bytes);
    }
    rig.gm.push((0..4).map(|_| one(rf("a.txt"))));
    rig.gm.push([gm::say("Seen.")]);
    let after: Arc<Mutex<Vec<f64>>> = Arc::default();
    let seen = Arc::clone(&after);
    let hook: Hook = Box::new(move |event, _| {
        if event["type"] == "toolResult" {
            lock(&seen).push(now());
        }
    });
    let with = With {
        hook: Some(hook),
        stops_in_tool: false,
    };
    let before = now();
    let ran = rig.run(&chat, Some("look"), with).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    rig.done();
    // The stand-in keeps every request's bytes.
    let mut kept = 0.0;
    let mut over = Vec::new();
    for (after, (_, body)) in lock(&after).iter().zip(rig.gm.raw()) {
        assert!(body.len() > 14_000_000, "the pictures are in it");
        kept += f64::from(u32::try_from(body.len()).expect("small")) / MB;
        over.push(after - before - kept);
    }
    assert_eq!(over.len(), 4);
    println!("LOOKED {over:.1?}");
    assert!(
        over.iter().all(|over| *over > -10.0),
        "the reading is wrong"
    );
    assert!(over.iter().all(|over| *over < 5.0), "{over:.1?} MB");
}
