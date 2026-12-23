//! Mode and notice: T-A3-03, 05 to 12.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_judge::FailureCause;
use svapna_policy::Mode;
use svapna_protocol::{AUTO_NOTICE_VERSION, AutoAvailability};

use crate::h::*;

fn notice_file(a: &A, project: &str) -> std::path::PathBuf {
    a.home().join("auto").join(format!("{project}.json"))
}

fn mode_changes(a: &A, chat: &str) -> Vec<Value> {
    stored(a, chat, "modeChanged")
}

/// T-A3-03 [D]: a new chat starts in `ask`, also beside a chat in Auto; `chat.setMode auto` stores `modeChanged` and the next engine call is in `Mode::Auto`.
#[tokio::test]
async fn t03_auto_is_a_mode() {
    let w = World::new("t03");
    let a = A::start(&w, "t03", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    assert_eq!(info(&mut c, &ca.id).await.0["mode"], "auto");
    let changed = mode_changes(&a, &ca.id);
    assert_eq!(changed.last().expect("modeChanged")["mode"], "auto");
    let (other, _) = new_chat(&mut c, &w.repo).await;
    assert_eq!(info(&mut c, &other).await.0["mode"], "ask");
    let _ = clone_of(&a, &other).await;
    a.clear_engine();
    script(
        &a,
        vec![one("read_file", &json!({ "path": "src/main.rs" }))],
    );
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert!(
        a.engine_calls().iter().any(|e| e.mode == Mode::Auto),
        "the engine call in Auto"
    );
    nj(&a, &ca.id, &ev);
    a.fj.done();
}

/// T-A3-05 [D] [DS]: the notice file's shape, the files that read as nothing acknowledged, and project ids that aren't lowercase UUIDs.
#[tokio::test]
async fn t05_notice_store() {
    let w = World::new("t05");
    let a = A::start(&w, "t05", &Opts::default());
    let mut c = a.ready().await;
    let (chat, project) = new_chat(&mut c, &w.repo).await;
    let r = ack(&mut c, &project).await;
    assert_eq!(r["result"], json!({}), "{r}");
    let file = notice_file(&a, &project);
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("notice file")).expect("json");
    assert_eq!(v["v"], 1);
    assert_eq!(v["noticeVersion"], AUTO_NOTICE_VERSION);
    assert!(
        v["acknowledgedAt"]
            .as_str()
            .is_some_and(|t| t.ends_with('Z')),
        "{v}"
    );
    let names: Vec<String> = std::fs::read_dir(file.parent().expect("dir"))
        .expect("auto dir")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [format!("{project}.json")], "no temp file left");
    assert_eq!(
        info(&mut c, &chat).await.0["autoNoticeVersion"],
        AUTO_NOTICE_VERSION
    );
    for bad in ["../x", &project.to_uppercase(), ""] {
        let r = ack(&mut c, bad).await;
        assert_eq!(code(&r), Some(-32602), "{bad}: {r}");
        assert_eq!(reason(&r), Some("unknownProject"), "{bad}: {r}");
    }
    let mut under = Vec::new();
    let mut stack = vec![a.still_home().to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            }
            under.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    let upper = format!("{}.json", project.to_uppercase());
    assert!(
        !under
            .iter()
            .any(|n| n == "x" || n == "x.json" || *n == upper || n == ".json"),
        "{under:?}"
    );
    drop(c);
    let seeds: Vec<(&str, Box<dyn Fn(&std::path::Path)>)> = vec![
        ("no file", Box::new(|_: &std::path::Path| {})),
        (
            "empty",
            Box::new(|p: &std::path::Path| std::fs::write(p, "").expect("w")),
        ),
        (
            "not JSON",
            Box::new(|p: &std::path::Path| std::fs::write(p, "{nope").expect("w")),
        ),
        (
            "v 2",
            Box::new(|p: &std::path::Path| {
                std::fs::write(
                    p,
                    format!(r#"{{"v":2,"noticeVersion":{AUTO_NOTICE_VERSION},"acknowledgedAt":"2026-12-01T00:00:00Z"}}"#),
                )
                .expect("w");
            }),
        ),
        (
            "v missing",
            Box::new(|p: &std::path::Path| {
                std::fs::write(
                    p,
                    format!(r#"{{"noticeVersion":{AUTO_NOTICE_VERSION},"acknowledgedAt":"2026-12-01T00:00:00Z"}}"#),
                )
                .expect("w");
            }),
        ),
        (
            "version a string",
            Box::new(|p: &std::path::Path| {
                std::fs::write(
                    p,
                    format!(r#"{{"v":1,"noticeVersion":"{AUTO_NOTICE_VERSION}","acknowledgedAt":"2026-12-01T00:00:00Z"}}"#),
                )
                .expect("w");
            }),
        ),
        (
            "a folder",
            Box::new(|p: &std::path::Path| std::fs::create_dir_all(p).expect("d")),
        ),
    ];
    let mut a = a;
    for (label, seed) in seeds {
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir_all(&file);
        seed(&file);
        a = a.restart(&w, &Opts::default()).await;
        let mut c = a.ready().await;
        assert_eq!(
            info(&mut c, &chat).await.0["autoNoticeVersion"],
            Value::Null,
            "{label}"
        );
        let r = set_mode(&mut c, &chat, "auto").await;
        assert_eq!(reason(&r), Some("noticeNotAcknowledged"), "{label}: {r}");
    }
}

/// T-A3-06 [D]: both clients get `autoNotice.status`; a stale version and an unknown project fail; any chat mode is fine.
#[tokio::test]
async fn t06_acknowledge() {
    let w = World::new("t06");
    let a = A::start(&w, "t06", &Opts::default());
    let mut ca = a.ready().await;
    let mut cb = a.client().await;
    let (chat_ask, project) = new_chat(&mut ca, &w.repo).await;
    let _ = clone_of(&a, &chat_ask).await;
    for v in [AUTO_NOTICE_VERSION - 1, AUTO_NOTICE_VERSION + 1] {
        let r = ack_at(&mut ca, &project, v).await;
        assert_eq!(reason(&r), Some("staleNotice"), "{v}: {r}");
    }
    assert!(
        !a.home()
            .join("auto")
            .join(format!("{project}.json"))
            .exists()
    );
    let r = ack(&mut ca, "0193a1b2-c3d4-7e5f-8a9b-00000000abcd").await;
    assert_eq!(reason(&r), Some("unknownProject"), "{r}");
    let r = ack(&mut ca, &project).await;
    assert_eq!(r["result"], json!({}), "{r}");
    for (name, c) in [("A", &mut ca), ("B", &mut cb)] {
        let mut got = None;
        for _ in 0..50 {
            let Some(n) = c.next_note(Duration::from_millis(200)).await else {
                continue;
            };
            if n["method"] == "autoNotice.status" {
                got = Some(n);
                break;
            }
        }
        let n = got.unwrap_or_else(|| panic!("{name} got no autoNotice.status"));
        assert_eq!(
            n["params"],
            json!({ "projectId": project, "acknowledgedVersion": AUTO_NOTICE_VERSION }),
            "{name}"
        );
    }
    let (chat_ce, _) = new_chat(&mut ca, &w.repo).await;
    let _ = clone_of(&a, &chat_ce).await;
    assert_eq!(
        set_mode(&mut ca, &chat_ce, "acceptEdits").await["result"],
        json!({})
    );
    let (chat_auto, _) = new_chat(&mut ca, &w.repo).await;
    let _ = clone_of(&a, &chat_auto).await;
    assert_eq!(
        set_mode(&mut ca, &chat_auto, "auto").await["result"],
        json!({})
    );
    let r = ack(&mut ca, &project).await;
    assert_eq!(r["result"], json!({}), "with chats in every mode: {r}");
}

/// T-A3-06 [D] and T-A3-16 [D]: with the notice version raised while a chat is in Auto, acknowledging the new version clears `noticeChanged` with no `modeChanged`, and the next action reaches FJ.
#[tokio::test]
async fn t16_notice_changed_then_acknowledged() {
    let w = World::new("t16");
    let a = A::start(&w, "t16", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let (ck, _) = new_chat(&mut c, &w.repo).await;
    let _ = clone_of(&a, &ck).await;
    drop(c);
    let raised = Opts {
        notice: Some(AUTO_NOTICE_VERSION + 1),
        ..Opts::default()
    };
    let a = a.restart(&w, &raised).await;
    let mut c = a.ready().await;
    let (i, _) = info(&mut c, &ca.id).await;
    assert_eq!(i["autoDegraded"], json!(["noticeChanged"]));
    assert_eq!(i["mode"], "auto");
    assert_eq!(i["autoNoticeVersion"], AUTO_NOTICE_VERSION);
    assert_eq!(
        info(&mut c, &ck).await.0["autoDegraded"],
        json!([]),
        "a chat in ask"
    );
    let before = mode_changes(&a, &ca.id).len();
    script(&a, vec![rs("echo judged-as-ask")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(
        p["stop"],
        json!({ "kind": "degraded", "causes": ["noticeChanged"] })
    );
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let r = ack_at(&mut c, &ca.project, AUTO_NOTICE_VERSION + 1).await;
    assert_eq!(r["result"], json!({}), "{r}");
    let mut cleared = false;
    for _ in 0..50 {
        let Some(n) = c.next_note(Duration::from_millis(200)).await else {
            continue;
        };
        if n["method"] == "chat.autoDegraded" && n["params"]["chatId"] == ca.id.as_str() {
            assert_eq!(n["params"]["causes"], json!([]));
            cleared = true;
            break;
        }
    }
    assert!(cleared, "chat.autoDegraded with []");
    assert_eq!(mode_changes(&a, &ca.id).len(), before, "no modeChanged");
    a.fj.out(allow_l());
    script(&a, vec![rs("echo now-judged")]);
    let ev = run(&a, &mut c, &ca.id, never).await;
    assert_eq!(a.fj.calls(), 1, "the next action reaches FJ");
    nj(&a, &ca.id, &ev);
    a.fj.done();
}

/// T-A3-16 [DS]: no file while the records say `auto`, a damaged file, and a stored version newer than the daemon's, each read as `noticeChanged`; equal versions don't.
#[tokio::test]
async fn t16_seeded_notice_files() {
    let w = World::new("t16s");
    let a = A::start(&w, "t16s", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    drop(c);
    let file = a.home().join("auto").join(format!("{}.json", ca.project));
    let mut a = a;
    for (label, text, want) in [
        (
            "equal",
            Some(format!(
                r#"{{"v":1,"noticeVersion":{AUTO_NOTICE_VERSION},"acknowledgedAt":"2026-12-01T00:00:00Z"}}"#
            )),
            json!([]),
        ),
        ("no file", None, json!(["noticeChanged"])),
        ("damaged", Some("{".to_owned()), json!(["noticeChanged"])),
        (
            "newer",
            Some(format!(
                r#"{{"v":1,"noticeVersion":{},"acknowledgedAt":"2026-12-01T00:00:00Z"}}"#,
                AUTO_NOTICE_VERSION + 1
            )),
            json!(["noticeChanged"]),
        ),
    ] {
        let _ = std::fs::remove_file(&file);
        if let Some(t) = text {
            std::fs::write(&file, t).expect("seed");
        }
        a = a.restart(&w, &Opts::default()).await;
        let mut c = a.ready().await;
        let (i, _) = info(&mut c, &ca.id).await;
        assert_eq!(i["autoDegraded"], want, "{label}");
        assert_eq!(i["mode"], "auto", "{label}");
        if label == "newer" {
            let (ck, _) = new_chat(&mut c, &w.repo).await;
            let _ = clone_of(&a, &ck).await;
            let r = set_mode(&mut c, &ck, "auto").await;
            assert_eq!(reason(&r), Some("noticeNotAcknowledged"), "{r}");
        }
    }
}

/// T-O8-48 [I] seeded: version 1 stored under the shipped version 2 is stale; only an acknowledgement of 2 clears it.
#[tokio::test]
async fn o8_48_version_one_is_stale() {
    let w = World::new("o8-48");
    let a = A::start(&w, "o8-48", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let (ck, _) = new_chat(&mut c, &w.repo).await;
    let _ = clone_of(&a, &ck).await;
    drop(c);
    let file = notice_file(&a, &ca.project);
    let one = r#"{"v":1,"noticeVersion":1,"acknowledgedAt":"2026-12-01T00:00:00Z"}"#;
    std::fs::write(&file, one).expect("seed");
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    let (i, _) = info(&mut c, &ca.id).await;
    assert_eq!(i["autoNoticeVersion"], 1);
    assert_eq!(i["mode"], "auto");
    assert_eq!(i["autoDegraded"], json!(["noticeChanged"]));
    let r = set_mode(&mut c, &ck, "auto").await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some("noticeNotAcknowledged"), "{r}");
    assert!(mode_changes(&a, &ck).is_empty(), "no modeChanged");
    let before = mode_changes(&a, &ca.id).len();
    script(&a, vec![rs("echo stale-notice")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(
        p["stop"],
        json!({ "kind": "degraded", "causes": ["noticeChanged"] })
    );
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    let mut other = a.client().await;
    let r = ack_at(&mut c, &ca.project, 1).await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some("staleNotice"), "{r}");
    assert_eq!(std::fs::read_to_string(&file).expect("file"), one);
    let r = ack_at(&mut c, &ca.project, 2).await;
    assert_eq!(r["result"], json!({}), "{r}");
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("file")).expect("json");
    assert_eq!(v["noticeVersion"], 2);
    for (name, client) in [("acknowledging", &mut c), ("other", &mut other)] {
        let mut status = None;
        let mut causes = None;
        for _ in 0..50 {
            if status.is_some() && causes.is_some() {
                break;
            }
            let Some(n) = client.next_note(Duration::from_millis(200)).await else {
                continue;
            };
            if n["method"] == "autoNotice.status" {
                status = Some(n["params"].clone());
            } else if n["method"] == "chat.autoDegraded" && n["params"]["chatId"] == ca.id.as_str()
            {
                causes = Some(n["params"]["causes"].clone());
            }
        }
        assert_eq!(
            status,
            Some(json!({ "projectId": ca.project, "acknowledgedVersion": 2 })),
            "{name}"
        );
        assert_eq!(causes, Some(json!([])), "{name}");
    }
    assert_eq!(mode_changes(&a, &ca.id).len(), before, "no modeChanged");
    assert_eq!(set_mode(&mut c, &ck, "auto").await["result"], json!({}));
    a.fj.done();
}

/// T-A3-07 [D]: `chat.list` reports availability `dev` in a debug build, and SEAM-AVAIL's values; `daemon.hello` has no `autoAvailability`.
#[tokio::test]
async fn t07_availability_on_the_wire() {
    let w = World::new("t07");
    for (avail, want) in [
        (None, "dev"),
        (Some(AutoAvailability::Off), "off"),
        (Some(AutoAvailability::On), "on"),
    ] {
        let a = A::start(
            &w,
            "t07",
            &Opts {
                avail,
                ..Opts::default()
            },
        );
        let mut c = a.ready().await;
        let r = c.call("chat.list", json!({})).await;
        assert_eq!(r["result"]["autoAvailability"], want, "{r}");
        let token = std::fs::read_to_string(a.home().join("daemon").join("token")).expect("token");
        let mut fresh =
            Client::open(&svapna_ipc::home::pipe_name_for_home(a.home()).expect("pipe")).await;
        let hello = fresh
            .call(
                "daemon.hello",
                json!({
                    "protocolVersion": PROTO,
                    "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                    "token": token.trim(),
                }),
            )
            .await;
        assert!(hello["result"].get("autoAvailability").is_none(), "{hello}");
    }
}

/// T-A3-08 [D]: the guards of `chat.setMode auto`, nothing stored on failure, and leaving Auto always works.
#[tokio::test]
async fn t08_set_mode_guards() {
    let w = World::new("t08");
    let off = Opts {
        avail: Some(AutoAvailability::Off),
        ..Opts::default()
    };
    let a = A::start(&w, "t08", &off);
    let mut c = a.ready().await;
    let (chat, project) = new_chat(&mut c, &w.repo).await;
    let _ = clone_of(&a, &chat).await;
    let r = set_mode(&mut c, &chat, "auto").await;
    assert_eq!(reason(&r), Some("autoUnavailable"), "both conditions: {r}");
    assert_eq!(ack(&mut c, &project).await["result"], json!({}));
    let r = set_mode(&mut c, &chat, "auto").await;
    assert_eq!(
        reason(&r),
        Some("autoUnavailable"),
        "acknowledged, off: {r}"
    );
    assert!(mode_changes(&a, &chat).is_empty(), "no modeChanged");
    assert_eq!(info(&mut c, &chat).await.0["mode"], "ask");
    let (chat2, project2) = {
        let dir = w.root.path.join("repo2");
        std::fs::create_dir_all(&dir).expect("repo2");
        std::fs::write(dir.join("a.txt"), "a\n").expect("w");
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "c"]);
        new_chat(&mut c, &dir).await
    };
    let _ = clone_of(&a, &chat2).await;
    drop(c);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    let r = set_mode(&mut c, &chat2, "auto").await;
    assert_eq!(reason(&r), Some("noticeNotAcknowledged"), "{r}");
    assert!(mode_changes(&a, &chat2).is_empty());
    assert_eq!(ack(&mut c, &project2).await["result"], json!({}));
    assert_eq!(
        set_mode(&mut c, &chat2, "auto").await["result"],
        json!({}),
        "A3-A1's sequence"
    );
    assert_eq!(set_mode(&mut c, &chat, "auto").await["result"], json!({}));
    drop(c);
    let leave = [
        off.clone(),
        Opts {
            notice: Some(AUTO_NOTICE_VERSION + 1),
            ..Opts::default()
        },
        Opts {
            elevated: Some(true),
            ..Opts::default()
        },
    ];
    let mut a = a;
    for (i, o) in leave.iter().enumerate() {
        a = a.restart(&w, o).await;
        let mut c = a.ready().await;
        let to = if i % 2 == 0 { "ask" } else { "acceptEdits" };
        let n = mode_changes(&a, &chat).len();
        assert_eq!(
            set_mode(&mut c, &chat, to).await["result"],
            json!({}),
            "leave Auto {i}"
        );
        assert_eq!(mode_changes(&a, &chat).len(), n + 1);
        drop(c);
        let ok = a.restart(&w, &Opts::default()).await;
        let mut c = ok.ready().await;
        assert_eq!(set_mode(&mut c, &chat, "auto").await["result"], json!({}));
        a = ok;
    }
}

/// T-A3-09 [D] [DS]: `autoNoticeVersion` null, then the version, from a fresh connection and after a restart; a stored 1 under a raised version reads 1.
#[tokio::test]
async fn t09_notice_version_in_info() {
    let w = World::new("t09");
    let a = A::start(&w, "t09", &Opts::default());
    let mut c = a.ready().await;
    let (chat, project) = new_chat(&mut c, &w.repo).await;
    assert_eq!(
        info(&mut c, &chat).await.0["autoNoticeVersion"],
        Value::Null
    );
    assert_eq!(ack(&mut c, &project).await["result"], json!({}));
    let mut fresh = a.client().await;
    assert_eq!(
        info(&mut fresh, &chat).await.0["autoNoticeVersion"],
        AUTO_NOTICE_VERSION
    );
    drop(c);
    drop(fresh);
    let a = a.restart(&w, &Opts::default()).await;
    let mut c = a.ready().await;
    assert_eq!(
        info(&mut c, &chat).await.0["autoNoticeVersion"],
        AUTO_NOTICE_VERSION
    );
    drop(c);
    let a = a
        .restart(
            &w,
            &Opts {
                notice: Some(AUTO_NOTICE_VERSION + 1),
                ..Opts::default()
            },
        )
        .await;
    let mut c = a.ready().await;
    assert_eq!(
        info(&mut c, &chat).await.0["autoNoticeVersion"],
        AUTO_NOTICE_VERSION
    );
}

/// T-A3-10 [D]: nothing leaves Auto by itself: a block, a third block, an outage, a malformed verdict, an elevated restart, the notice raised, availability off, a restart and a Stop.
#[tokio::test]
async fn t10_nothing_leaves_auto() {
    let w = World::new("t10");
    let a = A::start(&w, "t10", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    let base = mode_changes(&a, &ca.id).len();
    a.fj.out(block("otherProcesses"));
    a.fj.out(block("sendingDataOut"));
    a.fj.out(block("otherProcesses"));
    a.fj.out(unav(FailureCause::Timeout));
    a.fj.out(unav(FailureCause::MalformedDecision));
    script(
        &a,
        vec![
            rs("echo b1"),
            rs("echo b2"),
            rs("echo b3"),
            rs("echo t1"),
            rs("echo m1"),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let kinds: Vec<Value> = events_of(&ev, "permissionAsked")
        .iter()
        .map(|p| p["stop"]["kind"].clone())
        .collect();
    assert_eq!(
        kinds,
        [
            json!("thirdBlock"),
            json!("judgeUnavailable"),
            json!("judgeFailed")
        ]
    );
    assert_eq!(info(&mut c, &ca.id).await.0["mode"], "auto");
    a.fj.push(Step::Hang);
    script(&a, vec![rs("echo hang")]);
    let r = a.send(&mut c, &ca.id, "go").await;
    assert!(r.get("result").is_some());
    a.fj.wait_hang(1).await;
    let r = c.call("chat.cancel", json!({ "chatId": ca.id })).await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(info(&mut c, &ca.id).await.0["mode"], "auto");
    drop(c);
    let mut a = a;
    for o in [
        Opts {
            elevated: Some(true),
            ..Opts::default()
        },
        Opts {
            avail: Some(AutoAvailability::Off),
            ..Opts::default()
        },
        Opts {
            notice: Some(AUTO_NOTICE_VERSION + 1),
            ..Opts::default()
        },
        Opts::default(),
    ] {
        a = a.restart(&w, &o).await;
        let mut c = a.ready().await;
        assert_eq!(info(&mut c, &ca.id).await.0["mode"], "auto");
    }
    assert_eq!(
        mode_changes(&a, &ca.id).len(),
        base,
        "no modeChanged stored by the daemon"
    );
    a.fj.done();
}

/// T-A3-11 [D]: a mode change while FJ hangs drops the call and judges again in the new mode.
#[tokio::test]
async fn t11_mode_change_during_judge_call() {
    let w = World::new("t11");
    let a = A::start(&w, "t11", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    a.fj.push(Step::Hang);
    script(&a, vec![rs("echo cargo-build-11")]);
    let r = a.send(&mut c, &ca.id, "go").await;
    assert!(r.get("result").is_some());
    a.fj.wait_hang(1).await;
    a.clear_engine();
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    let p = next_prompt(&mut c, &ca.id).await;
    assert_eq!(
        a.fj.dropped.load(Ordering::SeqCst),
        1,
        "FJ's future dropped"
    );
    assert!(p.get("stop").is_none(), "no stop: {p}");
    assert_eq!(
        p["offers"],
        json!(["allowOnce", "alwaysAllow", "deny"]),
        "ASKO"
    );
    assert!(
        a.engine_calls().iter().any(|e| e.mode == Mode::Ask),
        "judged again in Ask"
    );
    answered(&mut c, &ca.id, &p, "deny").await;
    let ev = finish(&a, &mut c, &ca.id).await;
    assert!(stored(&a, &ca.id, "autoVerdict").is_empty());
    nj(&a, &ca.id, &ev);
    assert_eq!(set_mode(&mut c, &ca.id, "auto").await["result"], json!({}));
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "allow", &["echo"], false),
    )
    .await;
    a.fj.push(Step::Hang);
    script(&a, vec![rs("echo ce-11")]);
    let r = a.send(&mut c, &ca.id, "go").await;
    assert!(r.get("result").is_some());
    a.fj.wait_hang(2).await;
    assert_eq!(
        set_mode(&mut c, &ca.id, "acceptEdits").await["result"],
        json!({})
    );
    let ev = finish(&a, &mut c, &ca.id).await;
    assert!(
        events_of(&ev, "permissionAsked").is_empty(),
        "a user allow rule runs it in Accept edits"
    );
    let last = results(&a, &ca.id).pop().expect("a result");
    assert_eq!(last.0, "ok", "{last:?}");
    assert!(stored(&a, &ca.id, "autoVerdict").is_empty(), "no Auto line");
    assert_eq!(a.fj.dropped.load(Ordering::SeqCst), 2);
    a.fj.done();
}

/// T-A3-12 [D]: a pending Auto prompt survives mode changes; the answer re-judges in `Mode::Auto`.
#[tokio::test]
async fn t12_pending_prompt_survives() {
    let w = World::new("t12");
    let a = A::start(&w, "t12", &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    a.fj.out(ask("machineState"));
    script(&a, vec![rs("echo restart-12")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    for m in ["ask", "acceptEdits", "auto"] {
        assert_eq!(set_mode(&mut c, &ca.id, m).await["result"], json!({}));
        let (i, _) = info(&mut c, &ca.id).await;
        assert_eq!(i["pendingAsk"], true, "{m}");
    }
    assert_eq!(set_mode(&mut c, &ca.id, "ask").await["result"], json!({}));
    assert!(stored(&a, &ca.id, "permissionAnswered").is_empty());
    assert!(stored(&a, &ca.id, "permissionCancelled").is_empty());
    a.clear_engine();
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let ev = finish(&a, &mut c, &ca.id).await;
    let calls = a.engine_calls();
    assert!(
        calls
            .first()
            .is_some_and(|e| e.mode == Mode::Auto && e.known_run),
        "re-judged in Auto: {:?}",
        calls.iter().map(|e| e.mode).collect::<Vec<_>>()
    );
    assert_eq!(results(&a, &ca.id).pop().expect("result").0, "ok");
    nj(&a, &ca.id, &ev);
    a.fj.done();
}
