//! What the agent and outside edits can do to the first mode (F11, N5, O8-A6, O8-P3): T-O8-33 to 38, 56.

use serde_json::{Value, json};
use svapna_protocol::AUTO_NOTICE_VERSION;

use crate::h::*;

/// T-O8-33, 37 (F11, N5, O1 Y3): in Auto, a command that writes the config, its state file or the notice asks first; denied, nothing changes; allowed, the config is held and the next chat starts in Ask.
#[tokio::test]
async fn t33_agent_writes() {
    let w = world("t33");
    let a = A::start(&w, "o8-t33", &Opts::default());
    let mut c = a.ready().await;
    let (_, p) = new_chat(&mut c, &w.repo).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let chat = starts(&a, &mut c, &w.repo, "auto", None, "auto").await;
    for file in [cfg(&a, &p), st(&a, &p), ack_file(&a, &p)] {
        let before = std::fs::read(&file).expect("a file");
        script(&a, vec![rs(&format!("echo x > {}", posix(&file)))]);
        let prompt = to_prompt(&a, &mut c, &chat).await;
        assert_eq!(prompt["stop"]["kind"], "structural", "{prompt}");
        answered(&mut c, &chat, &prompt, "deny").await;
        let _ = finish(&a, &mut c, &chat).await;
        assert_eq!(std::fs::read(&file).expect("a file"), before);
    }
    let _ = starts(&a, &mut c, &w.repo, "auto", None, "denied").await;
    set_default(&a, &mut c, &p, "ask").await;
    let target = posix(&cfg(&a, &p));
    let command = format!("printf 'v = 1\\ndefaultMode = \"auto\"\\n' > {target}");
    let asked = starts(&a, &mut c, &w.repo, "ask", None, "ask").await;
    script(&a, vec![rs(&command)]);
    let prompt = to_prompt(&a, &mut c, &asked).await;
    answered(&mut c, &asked, &prompt, "allowOnce").await;
    let _ = finish(&a, &mut c, &asked).await;
    let text = std::fs::read_to_string(cfg(&a, &p)).expect("config");
    assert!(text.contains("\"auto\""), "{text}");
    let why = Some(("ask", "configHeld"));
    let _ = starts(&a, &mut c, &w.repo, "ask", why, "allowed").await;
}

/// T-O8-34, 35, 38 (F11, N5, O1 H2, A3 M4, O8-A6): once the config was read, a forged config and state file are held; the notice file is read only at start.
#[tokio::test]
async fn t34_forged_after_the_read() {
    let w = world("t34");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t34", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    ack_current(&mut c, &p).await;
    std::fs::create_dir_all(a.home().join("projects")).expect("projects");
    forge(&a, &p);
    let why = Some(("unknown", "configHeld"));
    let _ = starts(&a, &mut c, &folder, "ask", why, "no config before").await;
    set_default(&a, &mut c, &p, "ask").await;
    let _ = starts(&a, &mut c, &folder, "ask", None, "ask").await;
    forge(&a, &p);
    let why = Some(("ask", "configHeld"));
    let _ = starts(&a, &mut c, &folder, "ask", why, "a config before").await;

    set_default(&a, &mut c, &p, "auto").await;
    for text in [None, Some(ack_text(1))] {
        seed_ack(&a, &p, text.as_deref());
        let _ = starts(&a, &mut c, &folder, "auto", None, "held from start").await;
    }
    seed_ack(&a, &p, None);
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.client().await;
    seed_ack(&a, &p, Some(&ack_text(AUTO_NOTICE_VERSION)));
    let why = Some(("auto", "noticeNotAcknowledged"));
    let _ = starts(&a, &mut c, &folder, "ask", why, "written while running").await;
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.client().await;
    let _ = starts(&a, &mut c, &folder, "auto", None, "after a restart").await;
}

/// T-O8-38, 56 (F11, O8-P3): the accepted risk is exactly the time before the project's config is first read; the daemon's start, `chat.list` and another project's read don't end it.
#[tokio::test]
async fn t56_first_read() {
    let w = world("t56");
    let folder = plain(&w);
    let other = w.root.path.join("plain2");
    std::fs::create_dir_all(&other).expect("plain2");
    let mut a = A::start(&w, "o8-t56", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    let (_, p2) = new_chat(&mut c, &other).await;
    ack_current(&mut c, &p).await;
    for (reader, held) in [
        ("start", false),
        ("chat.list", false),
        ("another project", false),
        ("chat.create", true),
        ("projectConfig.get", true),
        ("no config", false),
    ] {
        if reader == "no config" {
            no_config(&a, &mut c, &p).await;
        } else {
            set_default(&a, &mut c, &p, "ask").await;
        }
        drop(c);
        a = a.restart(&w, &Opts::default()).await;
        c = a.client().await;
        let get = |id: &str| json!({ "projectId": id });
        match reader {
            "chat.list" => {
                for _ in 0..3 {
                    let r = c.call("chat.list", json!({})).await;
                    assert!(r.to_string().contains(&p), "{r}");
                }
            }
            "another project" => {
                let r = c.call("projectConfig.get", get(&p2)).await;
                assert!(r.get("result").is_some(), "{r}");
            }
            "chat.create" => {
                let _ = new_chat(&mut c, &folder).await;
            }
            "projectConfig.get" => {
                let r = c.call("projectConfig.get", get(&p)).await;
                assert!(r.get("result").is_some(), "{r}");
            }
            _ => {}
        }
        forge(&a, &p);
        let (mode, why) = if held {
            ("ask", Some(("ask", "configHeld")))
        } else {
            ("auto", None)
        };
        let _ = starts(&a, &mut c, &folder, mode, why, reader).await;
    }
}

/// T-O8-36 (N5, P2.4 C1): a process in the agent's job can't set the config, accept the notice or create a chat.
#[tokio::test]
async fn t36_agent_process() {
    let w = crate::h24::World::new("o8-t36");
    let d = crate::h24::start(&w, "o8-t36", &crate::h24::Opts::default());
    let mut c = d.client().await;
    let (chat, p, _) = crate::h24::clone_chat(&d, &mut c, &w).await;
    let dir = d.home().join("chats");
    let chats = || std::fs::read_dir(&dir).expect("chats").count();
    let before = chats();
    let defaults = svapna_protocol::ProjectConfig::default();
    let mut config = serde_json::to_value(defaults).expect("defaults");
    config["defaultMode"] = json!("auto");
    let frame = |id: u32, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    let set = json!({ "projectId": p, "baseHash": null, "config": config });
    let ack = json!({ "projectId": p, "version": AUTO_NOTICE_VERSION });
    let folder = json!({ "folder": w.repo.display().to_string() });
    let frames = [
        crate::h24::hello_frame(),
        frame(2, "projectConfig.set", set),
        frame(3, "autoNotice.acknowledge", ack),
        frame(4, "chat.create", folder),
    ];
    let probe = crate::h24::Probe::new(&w, &d, "o8", &frames);
    d.tt.push_all([rs(&probe.command()), say("ok")]);
    let _ = crate::h24::run_with(&d, &mut c, &chat, |_| Some("allowOnce")).await;
    let out = probe.output();
    assert!(out.contains("CONNECTED"), "{out}");
    assert!(out.contains("-32004"), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    let projects = d.home().join("projects");
    assert!(!projects.join(format!("{p}.config.toml")).exists());
    assert!(!projects.join(format!("{p}.config.state.json")).exists());
    assert!(!d.home().join("auto").join(format!("{p}.json")).exists());
    assert_eq!(chats(), before);
}
