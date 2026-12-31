//! The two variables of a trial, in a process of the test's own so that no other test sees them (T-D6-53, 68 b, c and g, 69, and 75).

use std::process::{Command, Stdio};

use serde_json::json;

use crate::c::C;
use crate::h::Lab;
use crate::h24::{always, clone_of, one, run_with};
use crate::lab::{Home, TK1};
use crate::login::Program;
use crate::nodes::PA;
use crate::rec::{ENDED, Nights, Pc, STARTED, end_record};
use crate::support::{all_files, canary_key, say};
use crate::trial::{file, real, trial};
use crate::w::*;

const CHILD: &str = "D6_TRIAL_CHILD";
const SWITCH: &str = "SVAPNA_DREAM_TRIAL";
const KEY: &str = "GEMINI_API_KEY";
/// The same key under a name that says nothing.
const OTHER: &str = "MY_SETTING";

/// Runs `what` in a child with these two variables and nothing of the machine's own; gives what it printed.
fn child(what: &str, switch: Option<&str>, key: Option<&str>) -> String {
    let exe = std::env::current_exe().expect("exe");
    let mut child = Command::new(exe);
    child
        .args([
            "--exact",
            "trial_child::t53_child",
            "--ignored",
            "--nocapture",
        ])
        .env(CHILD, what)
        .env_remove(SWITCH)
        .env_remove(KEY);
    if let Some(switch) = switch {
        child.env(SWITCH, switch);
    }
    if let Some(key) = key {
        child.env(OTHER, key);
        // A key under its own name is hidden by an older rule, which would hide the other name too.
        if what == "nights" {
            child.env(KEY, key);
        }
    }
    let out = child.output().expect("the child");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{switch:?}: {text}\n{err}");
    let line = text.lines().find_map(|line| line.split_once("CHILD "));
    line.unwrap_or_else(|| panic!("{text}")).1.to_owned()
}

#[test]
fn t53_only_the_right_value_starts_a_trial() {
    let key = canary_key();
    for switch in [
        None,
        Some(""),
        Some("0"),
        Some("true"),
        Some(" 1"),
        Some("1 "),
        Some("11"),
    ] {
        let said = child("nights", switch, Some(&key));
        assert_eq!(said, "sent 0, asked off, copy false", "{switch:?}");
    }
    let said = child("nights", Some("1"), Some(&key));
    assert_eq!(said, "sent 5 with the trial's, asked capped, copy true");
}

/// T-D6-68 b and c: the app has a key and both files have a yes.
#[test]
fn t68_b_and_c_no_trial_without_its_key() {
    for key in [None, Some(""), Some("   ")] {
        let said = child("nights", Some("1"), key);
        assert_eq!(said, "sent 0, asked off, copy false", "{key:?}");
    }
}

#[test]
fn t69_the_key_stays_hidden() {
    // Of no form that svapna would know as a key by itself.
    let key = canary_key().replace("AIza", "kt-").to_lowercase();
    assert_eq!(child("hidden", None, Some(&key)), "hidden");
    let said = child("shown", None, Some(&key));
    assert_eq!(said, "shown", "the control: without a trial it is no key");
}

/// T-D6-75: `main` hands its variables over, which only the real program shows; no key and no yes, so nothing is ever sent.
#[tokio::test(flavor = "multi_thread")]
async fn t75_the_real_program_hands_its_variables_over() {
    const NO_KEY: &str = "the trial nights have no key, so there is no trial";
    for (switch, lines) in [(Some("1"), 1), (None, 0)] {
        let lab = Lab::empty("t75");
        let mut command = Command::new(env!("CARGO_BIN_EXE_svapna-daemon"));
        command
            .env("SVAPNA_HOME", &lab.home)
            .env_remove(SWITCH)
            .env_remove(KEY)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(switch) = switch {
            command.env(SWITCH, switch);
        }
        let mut program = Program(command.spawn().expect("the daemon"));
        let token = lab.home.join("daemon").join("token");
        until("the token", || token.exists()).await;
        let mut c = C::new(&lab.home).await;
        program.quit(&mut c).await;
        let log = lab.home.join("logs").join("daemon.log");
        let log = std::fs::read_to_string(log).expect("the log");
        assert!(!log.is_empty(), "{switch:?}: an empty log proves nothing");
        assert_eq!(log.matches(NO_KEY).count(), lines, "{switch:?}: {log}");
        assert!(!lab.home.join("dream-trial").exists(), "{switch:?}");
    }
}

/// The process that the tests of [`child`] start.
#[test]
#[ignore = "started by the tests above"]
fn t53_child() {
    let Ok(what) = std::env::var(CHILD) else {
        return;
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let said = runtime.block_on(async {
        match what.as_str() {
            "nights" => nights().await,
            "hidden" => hidden().await,
            _ => shown().await,
        }
    });
    println!("\nCHILD {said}");
}

fn how(is_trial: bool) -> How {
    let key = std::env::var(KEY).ok();
    How {
        config: Some(config(YES)),
        trial: key.filter(|_| is_trial),
        by_variables: true,
        ..trial()
    }
}

async fn nights() -> String {
    let key = std::env::var(KEY).unwrap_or_default();
    let is_trial = std::env::var(SWITCH).is_ok_and(|switch| switch == "1") && key.len() > 30;
    let off = Off::new("t53", "22 21:55");
    file(&off, YES);
    off.pc
        .install(r"C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe");
    let mut dd = off.start(&how(is_trial)).await;
    let before = real(dd.home());
    dd.to("22 22:30").await;
    let now = if is_trial {
        "capped".to_owned()
    } else {
        dd.now().await
    };
    dd.to("22 23:00").await;
    if !is_trial {
        dd.yes();
        dd.to("24 12:00").await;
        assert_eq!(dd.now().await, "off", "after a yes in the app");
    }
    let sent = dd.tf.requests();
    let whose = match sent.first() {
        None => "",
        Some(_) if sent.iter().all(|seen| seen.api == key) => " with the trial's",
        Some(_) => " with another",
    };
    assert!(dd.pc.writes().is_empty(), "the Run value");
    assert!(dd.runs().is_empty(), "a run in the real home");
    let after = real(dd.home());
    assert_eq!((&after.0, &after.1), (&before.0, &before.1));
    let copy = dd.copy().exists();
    dd.stop().await;
    format!("sent {}{whose}, asked {now}, copy {copy}", sent.len())
}

/// A home with one chat of PA whose user wrote this.
fn said(text: &str) -> Off {
    let home = Home::new("t69");
    let pc = Pc::on(Nights {
        w: home.open(),
        home,
    });
    let chat = pc.chat(PA);
    let first = pc.say_text(&chat, STARTED, &format!("tokens=500 key=n1 end. {text}"));
    pc.open(&chat, TK1, STARTED, first);
    let finished = json!({ "type": "taskFinished", "taskId": TK1 });
    let last = pc.append(&chat, ENDED, finished);
    pc.record(&chat, end_record(TK1, ENDED, "agent", "P", last));
    let Nights { w, home } = pc.nights;
    drop(w);
    Off::on(home, "22 21:50")
}

/// What a command of the agent prints of both variables: all events of its task, and what the model is told of it.
async fn printed(dd: &mut Dd) -> (String, String) {
    let chat = dd.git_chat().await;
    clone_of(dd.d(), &chat).await.expect("a clone");
    let print = format!("printf 'A%sB%sC' \"${KEY}\" \"${OTHER}\"");
    dd.tf
        .tt
        .push(one("run_shell", &json!({ "command": print })));
    dd.tf.tt.push(say("ok"));
    let mut c = dd.d().client().await;
    let events = run_with(dd.d(), &mut c, &chat, always("allowOnce")).await;
    let last = dd.tf.tt.model_requests().pop().expect("the second turn");
    let answer = String::from_utf8_lossy(&last.raw).into_owned();
    (format!("{events:?}"), answer)
}

async fn shown() -> String {
    let key = std::env::var(OTHER).expect("the key");
    let mut dd = Off::new("t69s", "22 21:50").start(&how(false)).await;
    let (_, answer) = printed(&mut dd).await;
    assert!(answer.contains(&format!("AB{key}C")), "no key of svapna's");
    dd.drop_daemon().await;
    "shown".to_owned()
}

async fn hidden() -> String {
    let key = std::env::var(OTHER).expect("the key");
    let off = said(&format!("My key is {key} for now."));
    file(&off, YES);
    let how = How {
        real_steps: true,
        trial: Some(key.clone()),
        ..trial()
    };
    let mut dd = off.start(&how).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.keys(), ["n1"]);
    for body in dd.tf.bodies() {
        assert!(!body.contains(&key), "the key was sent");
        assert!(body.contains("[redacted:"), "{body}");
    }
    // Only now, since a dream would read this chat too.
    let (events, answer) = printed(&mut dd).await;
    assert!(answer.contains("ABC"), "the command saw something");
    assert!(!events.contains(&key), "the key on the pipe");
    let tasks = dd.tf.tt.requests();
    let has_key = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains(&key);
    assert!(
        !tasks.iter().any(|asked| has_key(&asked.raw)),
        "a task's request"
    );
    let told = dd.a.got();
    assert!(!told.iter().any(|line| line.to_string().contains(&key)));
    for (path, bytes) in all_files(dd.home()) {
        let path = path.display().to_string();
        // The user's own words stay in his chat as he wrote them.
        let is_chat = path.contains("\\chats\\");
        assert!(is_chat || !has_key(&bytes), "the key in {path}");
    }
    dd.stop().await;
    "hidden".to_owned()
}
