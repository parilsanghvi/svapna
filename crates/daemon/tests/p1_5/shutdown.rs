//! Running tasks, replace and Quit (P1.5-A5, A10, T1 to T3, N4, W7, W9,
//! W17): T-P1.5-54 to 58, 60, 77, 79.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::ResumeGate;

use crate::h::*;

fn newer() -> Value {
    json!({ "semver": "999.0.0", "buildId": "p15-newer" })
}

fn this() -> Value {
    json!({ "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") })
}

async fn raw(d: &D) -> Client {
    Client::open(&svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe")).await
}

async fn hello(c: &mut Client, d: &D, proto: u32) -> Value {
    let token = std::fs::read_to_string(d.home().join("daemon").join("token")).expect("token");
    c.call(
        "daemon.hello",
        json!({ "protocolVersion": proto, "clientVersion": this(), "token": token.trim() }),
    )
    .await
}

/// Holds a chat's answer on a gate after its first chunk.
async fn hold(d: &D, c: &mut Client, f: &F0) -> (String, Arc<tokio::sync::Semaphore>) {
    let chat = d.create(c, &f.repo).await;
    let g = gate();
    d.tt.push(say("held").with_step(1, Step::Gate(Arc::clone(&g))));
    let r = d.send(c, &chat, "hold").await;
    assert!(r.get("result").is_some(), "{r}");
    wait_record(d, &chat, "messageStarted", Duration::from_secs(5)).await;
    (chat, g)
}

/// T-P1.5-54: `runningTasks` is the real count, in hello and in -32003's
/// data (T1, R5, H4, K13).
#[tokio::test]
async fn t54_running_tasks() {
    let f = F0::new("p15t54");
    let d = start("p15t54", &Opts::default());
    let mut c = d.client().await;
    let mut probe = raw(&d).await;
    assert_eq!(
        hello(&mut probe, &d, PROTO).await["result"]["runningTasks"],
        0
    );
    let (x, gx) = hold(&d, &mut c, &f).await;
    let mut probe = raw(&d).await;
    assert_eq!(
        hello(&mut probe, &d, PROTO).await["result"]["runningTasks"],
        1
    );
    for p in [PROTO - 1, PROTO + 1] {
        let mut m = raw(&d).await;
        let r = hello(&mut m, &d, p).await;
        assert_eq!(code(&r), Some(-32003), "{r}");
        assert_eq!(r["error"]["data"]["runningTasks"], 1, "{r}");
    }
    let mut c2 = d.client().await;
    let (y, _gy) = hold(&d, &mut c2, &f).await;
    assert_eq!(d.daemon.running_tasks(), 2);
    let r = cancel(&mut c, &y).await;
    assert_eq!(r["result"], json!({}));
    let _ = d.collect(&mut c2, &y).await;
    settle_claim(&d, 1).await;
    gx.add_permits(1);
    let _ = d.collect(&mut c, &x).await;
    settle_claim(&d, 0).await;
    let mut probe = raw(&d).await;
    assert_eq!(
        hello(&mut probe, &d, PROTO).await["result"]["runningTasks"],
        0
    );
}

async fn settle_claim(d: &D, n: u32) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while d.daemon.running_tasks() != n {
        assert!(
            Instant::now() < deadline,
            "running tasks {} not {n}",
            d.daemon.running_tasks()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// T-P1.5-55: a replace is refused while an answer runs, on a normal and a
/// -32003 connection; the answer carries on (T2, N4).
#[tokio::test]
async fn t55_replace_refused_while_running() {
    let f = F0::new("p15t55");
    let d = start("p15t55", &Opts::default());
    let mut c = d.client().await;
    let (chat, g) = hold(&d, &mut c, &f).await;
    let token = std::fs::read(d.home().join("daemon").join("token")).expect("token");
    let mut b = d.client().await;
    let r = b
        .call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer() }),
        )
        .await;
    assert_eq!(code(&r), Some(-32005), "{r}");
    let mut m = raw(&d).await;
    let _ = hello(&mut m, &d, PROTO + 1).await;
    let r = m
        .call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer() }),
        )
        .await;
    assert_eq!(code(&r), Some(-32005), "{r}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(d.daemon.is_running());
    assert_eq!(
        std::fs::read(d.home().join("daemon").join("token")).ok(),
        Some(token)
    );
    g.add_permits(1);
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
}

/// T-P1.5-56: a replace is refused while a resume is queued; accepted once
/// it has run (T2, R5, W6, W7).
#[tokio::test]
async fn t56_replace_refused_while_queued() {
    let r = ref_ra("p15t56").await;
    let gate = ResumeGate::new();
    let d = seeded(&r, 10, Usage::Dropped, &Opts::gated(&gate));
    d.tt.push(say("Done."));
    let mut b = d.client().await;
    let res = b
        .call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer() }),
        )
        .await;
    assert_eq!(code(&res), Some(-32005), "N4: {res}");
    gate.open();
    settle(&d, &r.chat).await;
    assert_eq!(bodies(&d).len(), 1, "the resume ran");
    let res = b
        .call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer() }),
        )
        .await;
    assert_eq!(res["result"], json!({}), "{res}");
}

/// T-P1.5-57: replaced once idle; after the replace is accepted,
/// `chat.send` gets `shuttingDown` (or a closed pipe) and `chat.resume`
/// `shuttingDown` (T2, W9).
#[tokio::test]
async fn t57_replace_then_shutting_down() {
    let r = ref_ra("p15t57").await;
    let d = seeded(&r, 10, Usage::Dropped, &Opts::no_resume());
    let mut a = d.client().await;
    let mut b = d.client().await;
    let mut c = d.client().await;
    let before = d.messages(&r.chat);
    let res = a
        .call(
            "daemon.shutdown",
            json!({ "reason": "replace", "clientVersion": newer() }),
        )
        .await;
    assert_eq!(res["result"], json!({}), "{res}");
    let (s, z) = tokio::join!(
        b.try_call(
            "chat.send",
            json!({ "chatId": r.chat, "message": [{ "text": "x", "origin": "typed" }] })
        ),
        c.try_call("chat.resume", json!({ "chatId": r.chat }))
    );
    // T2: `shuttingDown`, or the pipe already closed (no answer).
    if let Some(s) = &s {
        assert_eq!(reason(s), Some("shuttingDown"), "{s}");
    }
    if let Some(z) = &z {
        assert_eq!(reason(z), Some("shuttingDown"), "W9: {z}");
    }
    assert_eq!(
        d.messages(&r.chat),
        before,
        "nothing stored after the replace"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while d.daemon.is_running() {
        assert!(
            Instant::now() < deadline,
            "the daemon did not exit within 5 s"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!d.home().join("daemon").join("token").exists());
    assert!(d.tt.requests().is_empty());
}

/// T-P1.5-58: a replace and a `chat.send` sent together: never both
/// accepted (T2, N4).
#[tokio::test]
async fn t58_replace_races_send() {
    let f = F0::new("p15t58");
    for i in 0..12u64 {
        let d = start(&format!("p15t58-{i}"), &Opts::default());
        let mut a = d.client().await;
        let mut b = d.client().await;
        let chat = d.create(&mut b, &f.repo).await;
        d.tt.push(say("done"));
        let delay = Duration::from_micros(i % 4 * 500);
        let (rep, snd) = tokio::join!(
            async {
                if i % 2 == 0 {
                    tokio::time::sleep(delay).await;
                }
                a.call(
                    "daemon.shutdown",
                    json!({ "reason": "replace", "clientVersion": newer() }),
                )
                .await
            },
            async {
                if i % 2 == 1 {
                    tokio::time::sleep(delay).await;
                }
                b.try_call(
                    "chat.send",
                    json!({ "chatId": chat, "message": [{ "text": "x", "origin": "typed" }] }),
                )
                .await
                .unwrap_or(Value::Null)
            }
        );
        let replaced = rep.get("result").is_some();
        let sent = snd.get("result").is_some();
        assert!(
            !(replaced && sent),
            "iteration {i}: both accepted: {rep} {snd}"
        );
        assert!(replaced || sent, "iteration {i}: neither: {rep} {snd}");
        if replaced {
            assert!(
                snd.is_null() || reason(&snd) == Some("shuttingDown"),
                "{snd}"
            );
            assert_eq!(d.messages(&chat).len(), 0);
        } else {
            assert_eq!(code(&rep), Some(-32005), "{rep}");
            settle(&d, &chat).await;
            let _ = stop(d).await;
        }
    }
}

/// T-P1.5-60: the ipc client finds an older daemon busy with a real task
/// and leaves it running (P1.1 C3, A9).
#[tokio::test]
async fn t60_client_sees_busy_daemon() {
    let f = F0::new("p15t60");
    let d = start("p15t60", &Opts::default());
    let mut c = d.client().await;
    let (chat, g) = hold(&d, &mut c, &f).await;
    let mut config = svapna_ipc::ClientConfig::new(svapna_protocol::BuildVersion {
        semver: "999.0.0".to_owned(),
        build_id: "p15-newer".to_owned(),
    });
    config.home = Some(d.home().to_path_buf());
    config.owner_check = Arc::new(svapna_ipc::CurrentUserOwnerCheck);
    let conn = svapna_ipc::connect_or_start(config).await.expect("connect");
    assert!(
        matches!(
            conn.notice,
            Some(svapna_ipc::ConnectNotice::OlderDaemonBusy)
        ),
        "{:?}",
        conn.notice
    );
    assert!(d.daemon.is_running());
    g.add_permits(1);
    let ev = d.collect(&mut c, &chat).await;
    assert_eq!(
        ev.last().map(|e| e.1["state"].clone()),
        Some(json!("waiting"))
    );
}

/// T-P1.5-77, 79: Quit mid-answer stops every answer like Stop; `{}` comes
/// after the Stop records; subscribers get them before their pipes close;
/// the daemon exits within 5 s; after a restart nothing resumes (T3, W17).
#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one case: two chats, Quit, the checks and a restart"
)]
async fn t77_quit_mid_answer() {
    for mismatched in [false, true] {
        let f = F0::new("p15t77");
        let hg = HookGate::new();
        let d = start(
            &format!("p15t77{mismatched}"),
            &Opts {
                hook: Some(hg.hook()),
                ..Opts::default()
            },
        );
        let mut a = d.client().await;
        let x = d.create(&mut a, &f.repo).await;
        let y = d.create(&mut a, &f.repo).await;
        d.tt.route(|body| {
            let last = body["contents"].as_array()?.last()?["parts"][0]["text"].as_str()?;
            if last == "text" {
                Some(say("Hel").with_step(1, Step::Gate(gate())))
            } else {
                Some(turn(
                    &[
                        call("search", &json!({ "pattern": "line" })),
                        call("list", &json!({})),
                    ],
                    "STOP",
                ))
            }
        });
        let mut b = d.client().await;
        for chat in [&x, &y] {
            let _ = subscribe(&mut b, chat, 0).await;
        }
        let _ = d.send(&mut a, &x, "text").await;
        let _ = d.send(&mut a, &y, "search").await;
        wait_record(&d, &x, "textDelta", Duration::from_secs(5)).await;
        hg.wait_hit().await;
        let release = hg.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            release.release();
        });
        let mut q = if mismatched {
            let mut m = raw(&d).await;
            let _ = hello(&mut m, &d, PROTO + 1).await;
            m
        } else {
            d.client().await
        };
        let t0 = Instant::now();
        let r = q
            .call(
                "daemon.shutdown",
                json!({ "reason": "userQuit", "clientVersion": this() }),
            )
            .await;
        assert_eq!(r["result"], json!({}), "{r}");
        for chat in [&x, &y] {
            let recs = d.messages(chat);
            assert_eq!(
                briefs(&recs[recs.len() - 2..]),
                user_end(),
                "W17: answered before {chat} stopped"
            );
        }
        let yr = d.messages(&y);
        assert!(
            yr.iter()
                .any(|r| brief(r) == format!("toolResult error {INTERRUPTED}")),
            "{yr:#?}"
        );
        assert!(
            yr.iter()
                .any(|r| brief(r) == format!("toolResult notRun {NOT_RUN_USER}"))
        );
        for chat in [&x, &y] {
            let recs = d.messages(chat);
            let got = events_upto(&mut b, chat, recs.len() as u64).await;
            check_sub(&recs, &got, 0, "W17: subscribers get the Stop");
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while d.daemon.is_running() {
            assert!(Instant::now() < deadline, "P1.1 L3: no exit within 5 s");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(t0.elapsed() < Duration::from_secs(5));
        assert!(!d.home().join("daemon").join("token").exists());
        assert_eq!(meter_of(&d, &x).len(), 1, "L5");
        let requests = d.tt.model_requests().len();
        let D {
            daemon,
            tt,
            keys,
            home,
            key,
        } = d;
        drop(daemon);
        let d = start_on(home, tt, keys, key, &Opts::default());
        repaired(&d).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            d.tt.model_requests().len(),
            requests,
            "T3: something resumed after Quit"
        );
        for chat in [&x, &y] {
            assert_eq!(d.meta(chat)["state"], "stopped");
            assert!(!d.messages(chat).iter().any(|r| r["type"] == "resumed"));
        }
        assert_eq!(d.daemon.running_tasks(), 0);
    }
}
