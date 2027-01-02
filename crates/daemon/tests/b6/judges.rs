//! Auto's check and the check at a task's end, when the limit of their provider is reached or can't be read (T-USE-33 and 34).

use serde_json::json;
use svapna_agent::shell::{Shell, ShellLocatorInputs};
use svapna_protocol::ProviderId;
use svapna_store::ModelCall;

use crate::a3::{always, events_of, never, rs};
use crate::cl;
use crate::day::*;
use crate::h::{BOTH, How, T, last};
use crate::looks::{
    auto, card, checked_on_claude, checked_on_gemini, end_check, judged, runs, writes,
};
use crate::support::{Root, call, say, turn};

fn use_up(t: &T, provider: ProviderId, calls: u64) {
    let row: ModelCall = row(provider, "wake", calls, 0);
    t.daemon.store().record_model_call(&row).expect("a row");
}

/// The chat's model is at one provider, and both checks are at the other.
fn apart(checker: ProviderId, limits: &str) -> How {
    let (chat, strong) = (model_of(other(checker)), model_of(checker));
    let lines = format!(
        "wake = \"{chat}\"\njudgeLight = \"off\"\njudgeStrong = \"{strong}\"\ncompletionJudge = \"{strong}\"\n\n[daily_limits]\n{limits}"
    );
    How::with(&lines).released()
}

/// The agent runs this command and then says that it is done.
fn plays(t: &T, agent: ProviderId, id: &str, command: &str) {
    match agent {
        ProviderId::Gemini => t.tt.push_all([rs(command), say("Done.")]),
        ProviderId::Claude => t.push([runs(id, command), cl::says("Done.")]),
    }
}

fn checks(t: &T, checker: ProviderId) -> usize {
    match checker {
        ProviderId::Gemini => checked_on_gemini(t).len(),
        ProviderId::Claude => checked_on_claude(t).len(),
    }
}

/// A Git Bash that is found and never started, since no command of the test may run.
fn a_bash(git: &Root) -> Shell {
    for file in ["env.exe", "bash.exe"] {
        git.write(&format!("usr/bin/{file}"), "");
    }
    git.write(
        "etc/fstab",
        "none / cygdrive binary,posix=0,noacl,user 0 0\n",
    );
    Shell::locate(&ShellLocatorInputs {
        machine_install_path: Some(git.path.clone().into()),
        ..ShellLocatorInputs::default()
    })
}

/// The user is asked as in Ask mode, and told why; with room again the next command is checked again.
#[tokio::test]
async fn use33_the_card_says_why() {
    for checker in BOTH {
        let key = checker.as_str();
        for (limits, cause) in [
            (format!("{key}_calls = 2\n"), "dailyLimit"),
            (format!("{key}_calls = true\n"), "limitUnreadable"),
        ] {
            let git = Root::new("use33-git");
            let how = How {
                shell: Some(a_bash(&git)),
                ..apart(checker, &limits)
            };
            let (_w, t, mut c, chat) = auto("use33", how).await;
            use_up(&t, checker, 2);
            plays(&t, other(checker), "toolu_1", "echo one");
            let events = crate::a3::run(&t, &mut c, &chat.id, always("deny")).await;
            let stop = json!({ "kind": "judgeUnavailable", "cause": cause, "limit": key });
            let card = card(&events);
            assert_eq!(card["stop"], stop, "{card}");
            assert_eq!(checks(&t, checker), 0);
            let verdict = &events_of(&events, "autoVerdict");
            assert!(
                verdict
                    .iter()
                    .all(|verdict| verdict["outcome"] != "allowed"),
                "{verdict:?}"
            );
            t.wait_idle(&chat.id).await;
            let (listed, _) = crate::a3::info(&mut c, &chat.id).await;
            assert_eq!(listed["mode"], "auto", "{listed}");

            limit(&mut c, checker, Some(3), None).await;
            plays(&t, other(checker), "toolu_2", "echo two");
            match checker {
                ProviderId::Gemini => t.tt.push(say("BLOCK sendingDataOut")),
                ProviderId::Claude => t.push([cl::says("BLOCK sendingDataOut")]),
            }
            let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
            assert_eq!(
                events_of(&events, "autoVerdict")[0]["outcome"],
                "blocked",
                "{events:?}"
            );
            assert_eq!(checks(&t, checker), 1);
            t.done();
        }
    }
}

/// The task closes and commits all the same, and its check says why it couldn't run.
#[tokio::test]
async fn use34_the_end_check_says_why() {
    for checker in BOTH {
        let key = checker.as_str();
        for (limits, cause) in [
            (format!("{key}_calls = 2\n"), "dailyLimit"),
            (format!("{key}_tokens = 0\n"), "limitUnreadable"),
        ] {
            let (_w, t, mut c, chat) = judged("use34", apart(checker, &limits)).await;
            use_up(&t, checker, 2);
            match other(checker) {
                ProviderId::Gemini => {
                    let file = json!({ "path": "src/new.rs", "content": "// new\n" });
                    let done = json!({ "summary": "All of it." });
                    for (name, input) in [("write_file", file), ("finish_task", done)] {
                        t.tt.push(turn(&[call(name, &input)], "STOP"));
                    }
                }
                ProviderId::Claude => t.push([writes("toolu_1"), finish("toolu_2")]),
            }
            let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
            assert_eq!(last(&events, "taskState")["state"], "finished");
            assert!(last(&events, "taskFinished")["commit"].is_string());
            let check = end_check(&t, &chat.id);
            assert_eq!(check["state"], "couldNotRun", "{check}");
            assert_eq!(check["verdict"]["cause"], cause, "{check}");
            let used = t.daemon.store().used_today(checker.into());
            assert_eq!(
                used.expect("the meter").used.calls,
                2,
                "no place is left behind"
            );
            t.done();
        }
    }
}

fn finish(id: &str) -> cl::Reply {
    let call = cl::call(id, "finish_task", &json!({ "summary": "All of it." }));
    cl::answer(&[call], "tool_use")
}
