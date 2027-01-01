//! Keys and logins in the daemon's own environment (T-C3-05, T-C2-41); each case runs itself again as a child that has them.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::json;
use svapna_protocol::ProviderId;

use crate::a3::{World, chat_in};
use crate::cl::{self, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T, claude_key, no_key, resume, set_key};
use crate::h24::{always, one, result_texts, run_with};
use crate::support::{F0, Root, canary_key, say, sweep};

const CHILD: &str = "C3ENV_CHILD";

/// This test again, alone, with these variables.
fn child(name: &str, vars: &[(&str, String)]) -> Output {
    let exe = std::env::current_exe().expect("this test");
    let mut again = Command::new(exe);
    again.args([name, "--exact", "--nocapture", "--test-threads=1"]);
    let inherited = std::env::vars_os().map(|(name, _)| name);
    for name in inherited.filter(|name| {
        let name = name.to_string_lossy().to_uppercase();
        name.starts_with("ANTHROPIC_")
    }) {
        again.env_remove(name);
    }
    again.env(CHILD, "1");
    again.envs(vars.iter().map(|(name, value)| (*name, value)));
    again.output().expect("a child")
}

fn passed(ran: &Output) {
    let said = String::from_utf8_lossy(&ran.stdout);
    let is_ok = ran.status.success() && said.contains("1 passed");
    assert!(is_ok, "{said}\n{}", String::from_utf8_lossy(&ran.stderr));
}

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("no {name}"))
}

#[tokio::test]
async fn t05_commands_never_see_svapnas_keys() {
    if std::env::var(CHILD).is_err() {
        for is_anothers in [false, true] {
            let (claude, gemini) = (claude_key(), canary_key());
            let in_key = if is_anothers {
                claude_key()
            } else {
                claude.clone()
            };
            passed(&child(
                "shells::t05_commands_never_see_svapnas_keys",
                &[
                    ("ANTHROPIC_API_KEY", in_key),
                    (
                        "C3ENV_URL",
                        format!("https://example.com/?key={claude}&x=1"),
                    ),
                    ("C3ENV_X", gemini.clone()),
                    ("MY_PROJECT_KEY", claude_key()),
                    ("anthropic_auth_token", claude_key()),
                    ("C3ENV_CLAUDE", claude),
                    ("C3ENV_GEMINI", gemini),
                ],
            ));
        }
        return;
    }
    let keys = [var("C3ENV_GEMINI"), var("C3ENV_CLAUDE")];
    let is_anothers = var("ANTHROPIC_API_KEY") != keys[1];
    let w = World::new("c3t05");
    let file = w.other.join("held.txt");
    std::fs::write(&file, format!("held: {}\n", keys[1])).expect("the file");
    let how = |model: &str| How {
        own: Some(keys.clone()),
        ..How::wake(model).on(&w)
    };
    let mut t = T::start("c3t05", &BOTH, &how(HELIUM));
    let names = "env | cut -d= -f1 | grep -iE '^(C3ENV_|ANTHROPIC_|MY_PROJECT_KEY)' | sort";
    let command = format!("{names}; cat '{}'", crate::a3::posix(&file));
    let input = json!({ "command": command });
    for model in [HELIUM, SONNET] {
        let mut c = t.client().await;
        let chat = chat_in(&t, &mut c, &w, "ask").await.id;
        if model == HELIUM {
            t.tt.push_all([one("run_shell", &input), say("ok")]);
        } else {
            let call = cl::call("toolu_1", "run_shell", &input);
            t.push([cl::answer(&[call], "tool_use"), says("ok")]);
        }
        let events = run_with(&t, &mut c, &chat, always("allowOnce")).await;
        let (outcome, output) = result_texts(&t, &chat).remove(0);
        assert_eq!(outcome, "ok", "{model}");
        let is_ours = |line: &&str| {
            let line = line.to_uppercase();
            let mut ours = ["C3ENV_", "ANTHROPIC_", "MY_PROJECT_KEY"].into_iter();
            line != CHILD && ours.any(|start| line.starts_with(start))
        };
        let seen: Vec<&str> = output.lines().filter(is_ours).collect();
        let mut want = vec!["MY_PROJECT_KEY", "anthropic_auth_token"];
        if is_anothers {
            want.push("ANTHROPIC_API_KEY");
        }
        for name in &want {
            assert!(seen.contains(name), "{model}: {name} is the user's own");
        }
        assert_eq!(seen.len(), want.len(), "{model}: one too many: {seen:?}");
        assert!(output.contains("held: [redacted:svapna key]"), "{model}");
        t.wait_idle(&chat).await;
        for key in &keys {
            sweep(t.still_home(), key, &t.tt.requests());
            let told = events
                .iter()
                .any(|(_, event)| event.to_string().contains(key));
            assert!(!told, "{model}: a window saw a key");
            let sent = t.bodies().iter().any(|body| body.to_string().contains(key));
            assert!(!sent, "{model}: Claude saw a key");
        }
        drop(c);
        t = t.restart(&how(SONNET)).await;
    }
    t.done();
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

#[tokio::test]
async fn c2_t41_no_other_login_is_picked_up() {
    if std::env::var(CHILD).is_err() {
        let user = Root::new("c2t41-user");
        let mark = user.path.join("ant-ran");
        let token = claude_key().replacen("-api03-", "-oat01-", 1);
        let login = json!({ "claudeAiOauth": { "accessToken": token } }).to_string();
        put(&user.path.join(".claude/.credentials.json"), &login);
        put(
            &user.path.join(".config/anthropic/credentials.json"),
            &login,
        );
        put(
            &user.path.join("AppData/Roaming/anthropic/credentials.json"),
            &login,
        );
        let bin = user.path.join("bin");
        let program = format!("@echo ran> \"{}\"\r\n@echo {token}\r\n", mark.display());
        put(&bin.join("ant.cmd"), &program);
        put(&bin.join("ant.bat"), &program);
        let path = format!("{};{}", bin.display(), var("PATH"));
        let home = user.path.display().to_string();
        let ran = child(
            "shells::c2_t41_no_other_login_is_picked_up",
            &[
                ("ANTHROPIC_API_KEY", claude_key()),
                ("ANTHROPIC_AUTH_TOKEN", token.clone()),
                ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9".to_owned()),
                ("C3ENV_TOKEN", token),
                ("PATH", path),
                ("HOME", home.clone()),
                ("USERPROFILE", home.clone()),
                ("APPDATA", format!("{home}\\AppData\\Roaming")),
            ],
        );
        passed(&ran);
        assert!(!mark.exists(), "`ant` was started");
        return;
    }
    let f = F0::new("c2t41");
    let t = T::start("c2t41", &[], &How::wake(SONNET));
    let mut c = t.client().await;
    set_key(&mut c, ProviderId::Gemini, &t.key).await;
    let chat = t.create(&mut c, &f.repo).await;
    let events = t.say(&mut c, &chat, "hello").await;
    no_key(&events, &json!("claude"));
    assert!(t.bodies().is_empty() && t.tt.requests().is_empty());
    set_key(&mut c, ProviderId::Claude, &t.claude).await;
    t.push([says("Hello.")]);
    resume(&t, &mut c, &chat).await;
    let seen = t.cl.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].header("x-api-key"), Some(t.claude.as_str()));
    let sent = format!("{:?} {}", seen[0].headers, seen[0].text());
    for held in [var("ANTHROPIC_API_KEY"), var("C3ENV_TOKEN")] {
        assert!(!sent.contains(&held), "another login went out");
        sweep(t.still_home(), &held, &[]);
    }
    t.done();
}
