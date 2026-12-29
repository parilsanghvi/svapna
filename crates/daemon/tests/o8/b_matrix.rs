//! The new chat's mode by config, notice and availability (F3, N1, N2, R2): T-O8-05, 07 to 13, 22, 39, 40.

use serde_json::{Value, json};
use svapna_protocol::{AUTO_NOTICE_VERSION, AutoAvailability};

use crate::h::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Config {
    Ok,
    NoFile,
    Held,
    Unreadable,
}

/// T-O8-05, 07, 08, 12, 39, 40 (F3, F13, A3 M7, R2, O8-A1): every default, config state, notice and availability, and the same answer as `chat.setMode auto`.
#[tokio::test]
async fn t08_matrix() {
    let w = world("t08");
    let folder = plain(&w);
    let mut a = A::start(&w, "o8-t08", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &folder).await;
    drop(c);
    let current = AUTO_NOTICE_VERSION;
    let notices = [
        ("current", Some(ack_text(current)), json!(current)),
        ("stale", Some(ack_text(1)), json!(1)),
        ("none", None, Value::Null),
        ("newer", Some(ack_text(current + 1)), Value::Null),
        ("damaged", Some("{".to_owned()), Value::Null),
    ];
    let availabilities = [
        (AutoAvailability::Off, "off"),
        (AutoAvailability::Dev, "dev"),
        (AutoAvailability::On, "on"),
    ];
    for (avail, avail_name) in availabilities {
        for (notice, text, told) in &notices {
            seed_ack(&a, &p, text.as_deref());
            let opts = Opts {
                avail: Some(avail),
                ..Opts::default()
            };
            a = a.restart(&w, &opts).await;
            let mut c = a.client().await;
            let refusal = match (avail, *notice) {
                (AutoAvailability::Off, _) => Some("autoUnavailable"),
                (_, "current") => None,
                _ => Some("noticeNotAcknowledged"),
            };
            for default in MODES {
                for config in [Config::Ok, Config::NoFile, Config::Held, Config::Unreadable] {
                    let what = format!("{default} {config:?} {notice} {avail_name}");
                    set_default(&a, &mut c, &p, default).await;
                    let why = match config {
                        Config::Ok if default == "auto" => refusal.map(|r| (default, r)),
                        Config::Ok => None,
                        Config::NoFile => {
                            no_config(&a, &mut c, &p).await;
                            None
                        }
                        Config::Held => {
                            out_edit(&a, &p, default);
                            Some((default, "configHeld"))
                        }
                        Config::Unreadable => {
                            std::fs::write(cfg(&a, &p), "v = = 1").expect("bad TOML");
                            Some((default, "configUnreadable"))
                        }
                    };
                    let taken = config == Config::Ok && why.is_none();
                    let mode = if taken { default } else { "ask" };
                    let _ = starts(&a, &mut c, &folder, mode, why, &what).await;
                }
            }
            no_config(&a, &mut c, &p).await;
            let (chat, _) = new_chat(&mut c, &folder).await;
            let (one, list) = info(&mut c, &chat).await;
            assert_eq!(list["autoAvailability"], avail_name);
            assert_eq!(one["autoNoticeVersion"], *told, "{notice}");
            let r = set_mode(&mut c, &chat, "auto").await;
            assert_eq!(reason(&r), refusal, "{notice} {avail_name}: {r}");
        }
    }
    let raised = Opts {
        notice: Some(current + 1),
        ..Opts::default()
    };
    seed_ack(&a, &p, Some(&ack_text(current + 1)));
    let a = a.restart(&w, &raised).await;
    let mut c = a.client().await;
    set_default(&a, &mut c, &p, "auto").await;
    let _ = starts(&a, &mut c, &folder, "auto", None, "the seam's version").await;
}

/// T-O8-09, 10, 11, 39 (F2, F3, S2, O1-Q10): the config is read for each new chat; a held one gives Ask and logs the acknowledged default; another project's notice doesn't count.
#[tokio::test]
async fn t11_read_for_each_chat() {
    let w = world("t11");
    let folder = plain(&w);
    let a = A::start(&w, "o8-t11", &Opts::default());
    let mut c = a.client().await;
    let first = starts(&a, &mut c, &folder, "ask", None, "a new project").await;
    let first = info(&mut c, &first).await.0;
    let p = first["projectId"].as_str().expect("project");
    assert!(!cfg(&a, p).exists() && !st(&a, p).exists());
    std::fs::create_dir_all(a.home().join("projects")).expect("projects");
    out_edit(&a, p, "auto");
    let held = Some(("unknown", "configHeld"));
    let _ = starts(&a, &mut c, &folder, "ask", held, "never recorded").await;
    std::fs::write(cfg(&a, p), "v = = 1").expect("bad TOML");
    let unreadable = Some(("unknown", "configUnreadable"));
    let _ = starts(&a, &mut c, &folder, "ask", unreadable, "never recorded").await;

    set_default(&a, &mut c, p, "acceptEdits").await;
    let _ = starts(&a, &mut c, &folder, "acceptEdits", None, "acceptEdits").await;
    set_default(&a, &mut c, p, "auto").await;
    let refused = Some(("auto", "noticeNotAcknowledged"));
    let _ = starts(&a, &mut c, &folder, "ask", refused, "no notice").await;
    ack_current(&mut c, p).await;
    let _ = starts(&a, &mut c, &folder, "auto", None, "acknowledged").await;

    let other = w.root.path.join("plain2");
    std::fs::create_dir_all(&other).expect("plain2");
    let (_, p2) = new_chat(&mut c, &other).await;
    assert_ne!(p2, p);
    set_default(&a, &mut c, &p2, "auto").await;
    let _ = starts(&a, &mut c, &other, "ask", refused, "P2").await;
    let _ = starts(&a, &mut c, &folder, "auto", None, "P").await;
    ack_current(&mut c, &p2).await;
    let _ = starts(&a, &mut c, &other, "auto", None, "P2").await;

    set_default(&a, &mut c, p, "acceptEdits").await;
    out_edit(&a, p, "auto");
    let held = Some(("acceptEdits", "configHeld"));
    let _ = starts(&a, &mut c, &folder, "ask", held, "held").await;
    accept(&a, &mut c, p).await;
    let _ = starts(&a, &mut c, &folder, "auto", None, "accepted").await;
    no_config(&a, &mut c, p).await;
    let _ = starts(&a, &mut c, &folder, "ask", None, "deleted").await;
}

/// T-O8-13, 22 (F6, N2): the first run uses the mode the chat started in; an Auto default that wasn't taken acts as Ask, never as Accept edits.
#[tokio::test]
async fn t22_first_run() {
    let w = world("t22");
    let a = A::start(&w, "o8-t22", &Opts::default());
    let mut c = a.ready().await;
    let (_, p) = new_chat(&mut c, &w.repo).await;
    let refused = Some(("auto", "noticeNotAcknowledged"));
    for (default, mode, why) in [
        ("ask", "ask", None),
        ("auto", "ask", refused),
        ("acceptEdits", "acceptEdits", None),
    ] {
        set_default(&a, &mut c, &p, default).await;
        let chat = starts(&a, &mut c, &w.repo, mode, why, default).await;
        let args = json!({ "path": "new.txt", "content": "n\n" });
        script(&a, vec![one("write_file", &args)]);
        let ev = run(&a, &mut c, &chat, always("deny")).await;
        let asked = events_of(&ev, "permissionAsked").len();
        assert_eq!(asked, usize::from(mode == "ask"), "{default}");
    }
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let chat = starts(&a, &mut c, &w.repo, "auto", None, "auto").await;
    assert_eq!(a.fj.calls(), 0, "no judge call at creation");
    a.clear_engine();
    a.fj.out(allow_l());
    script(&a, vec![rs("echo judged-22")]);
    let ev = run(&a, &mut c, &chat, never).await;
    assert_eq!(events_of(&ev, "permissionAsked").len(), 0);
    assert_eq!(a.fj.calls(), 1);
    let calls = a.engine_calls();
    assert!(calls.iter().any(|e| e.mode == svapna_policy::Mode::Auto));
    assert_eq!(stored(&a, &chat, "modeChanged").len(), 1);
    a.fj.done();
}
