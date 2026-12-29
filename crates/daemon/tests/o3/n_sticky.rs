//! A check whose command was denied or blocked in the task, a deny at a gate prompt, and a prompt that is cancelled (U3, U4, U7, R1, R4, M2, O3-A18): T-O3-48 a, 53's prompt row, 57, 69 to 72.

use serde_json::{Value, json};
use svapna_agent::gate::{GatePass, denied_layers};
use svapna_policy::Mode;
use svapna_protocol::GateLayerKind;

use crate::g_repair::{stopped_by_restart, types};
use crate::h::*;
use crate::m_auto::*;

/// A command the agent and a check can share, which leaves a line in an ignored file of the clone.
const K: &str = "echo k >> k.log";

fn ran(chat: &Chat) -> usize {
    std::fs::read_to_string(chat.clone.join("k.log")).map_or(0, |t| t.lines().count())
}

fn edit() -> Value {
    ed("src/a.txt", "a2", "A2")
}

/// A check that passes once the mark `ok` is there.
fn until_ok(g: &G, name: &str) -> svapna_protocol::ProjectCheck {
    ck(
        name,
        &format!("touch {}; [ -e {} ]", g.at(name), g.at("ok")),
    )
}

#[track_caller]
fn stop(ask: &Value, kind: &str, reasons: &Value) {
    assert_eq!(ask["stop"]["kind"], kind, "{ask}");
    assert_eq!(&ask["reasons"], reasons, "{ask}");
}

/// T-O3-69 (U3, Z21, A3 C3, C4, C6, P8, O3-A18): a check whose command the user denied, or the judge blocked, asks first in Auto; an allow runs it and lifts the stop for the task's later runs.
#[tokio::test]
async fn t69_denied_or_blocked_in_the_task() {
    let g = G::new("t69");
    let mut c = g.d.client().await;
    for (verdict, kind) in [
        (ask("machineState"), "deniedInTask"),
        (block("otherProcesses"), "blockedInTask"),
    ] {
        let _ = std::fs::remove_file(g.mark("ok"));
        let chat = auto_chat(&g, &mut c).await;
        let tests = vec![plain("k", K), until_ok(&g, "t")];
        g.set(&mut c, &chat, &cfg(tests, vec![])).await;
        g.auto.fj.out(verdict);
        let replies = vec![
            calls(&[edit()]),
            calls(&[sh(K)]),
            fin("x"),
            say("it failed"),
        ];
        let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
        stop(&ask, kind, &json!([]));
        assert_eq!(ask["gateCheck"], json!({ "layer": "tests", "name": "k" }));
        assert_eq!((ran(&chat), ask["summary"].as_str()), (0, Some(K)));
        say_to(&mut c, &chat, &ask, "allowOnce").await;
        ev.extend(g.rest(&mut c, &chat).await);
        assert!(answer_to(&g, &chat, &ask)["actionKey"].is_string());
        assert_eq!(ran(&chat), 1);
        set_ok(&g);
        g.d.tt.push(fin("again"));
        ev.extend(g.go(&mut c, &chat).await);
        assert_eq!((ran(&chat), asks(&g, &chat).len()), (2, 1), "{kind}");
        g.auto.fj.done();
        g.audit_asked(&chat, &ev);
    }
}

/// T-O3-69 (U3, Z21, A3 J4): the key is of the file the check's folder gives, so the same words in another folder don't ask.
#[tokio::test]
async fn t69_the_key_is_from_the_checks_folder() {
    let g = G::new("t69f");
    let text = |name: &str| format!("#!/bin/sh\necho {name} >> {}\n", g.at("order"));
    commit(&g, &[("x.sh", text("root")), ("docs/x.sh", text("docs"))]);
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let tests = vec![
        in_folder(plain("docs", "./x.sh"), "docs"),
        plain("root", "./x.sh"),
    ];
    g.set(&mut c, &chat, &cfg(tests, vec![])).await;
    g.auto.fj.out(ask("machineState"));
    let replies = vec![calls(&[edit()]), calls(&[sh("./x.sh")]), fin("x")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    stop(&ask, "deniedInTask", &json!([]));
    assert_eq!(ask["gateCheck"]["name"], "root");
    assert_eq!(g.marked_text("order"), "docs\n");
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.marked_text("order"), "docs\nroot\n");
    g.audit_asked(&chat, &ev);
}

/// T-O3-70 (U1, U3, O3-Q2 b, A3 J4, N9): a denied command asks in Ask and Accept edits too, from a report that opens no file; a block from Auto still asks after a switch to Ask.
#[tokio::test]
async fn t70_in_every_mode() {
    let g = G::new("t70");
    let mut c = g.d.client().await;
    let config = cfg(vec![plain("k", K)], vec![]);
    for mode in ["ask", "acceptEdits"] {
        let chat = g.chat(&mut c).await;
        g.mode(&mut c, &chat, mode).await;
        g.set(&mut c, &chat, &config).await;
        g.d.tt
            .push_all([calls(&[edit()]), say("done"), say("really")]);
        g.go(&mut c, &chat).await;
        g.d.wait_idle(&chat.id).await;
        let replies = vec![calls(&[sh(K)]), fin("x")];
        let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
        stop(&ask, "deniedInTask", &json!([]));
        let last = g.auto.take_shell_calls().pop();
        assert_eq!(last, Some((Mode::Auto, false)), "{mode}: J4's key call");
        say_to(&mut c, &chat, &ask, "allowOnce").await;
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(ran(&chat), 1, "{mode}");
        assert_eq!(g.auto.opened(), 0, "{mode}");
        g.audit_asked(&chat, &ev);
    }
    let chat = auto_chat(&g, &mut c).await;
    g.auto.fj.out(block("otherProcesses"));
    g.d.tt
        .push_all([calls(&[edit()]), calls(&[sh(K)]), say("done"), say("sure")]);
    g.go(&mut c, &chat).await;
    g.d.wait_idle(&chat.id).await;
    g.mode(&mut c, &chat, "ask").await;
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, vec![fin("x")], "deny").await;
    stop(&ask, "blockedInTask", &json!([]));
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(ran(&chat), 1);
    g.audit_asked(&chat, &ev);
}

/// T-O3-71 (U2, U3, Z21, A3 F1): a changed script denied earlier gets one prompt with the script and the task's stop; an allow whose target changed lifts nothing, also after a restart; one that holds pins and lifts both.
#[tokio::test]
async fn t71_one_prompt_for_both() {
    let g = G::new("t71");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    g.release("s");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let command = "./scripts/test.sh";
    g.set(&mut c, &chat, &cfg(vec![plain("t", command)], vec![]))
        .await;
    let replies = vec![
        changes("scripts/test.sh"),
        calls(&[sh(command)]),
        fin("x"),
        say("it failed"),
    ];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    let both = |ask: &Value| {
        stop(ask, "deniedInTask", &json!(["unpinnedRun"]));
        assert!(shows(&ask["scripts"][0], "scripts/test.sh"), "{ask}");
    };
    both(&ask);
    let file = chat.clone.join("scripts/test.sh");
    let text = std::fs::read_to_string(&file).expect("read");
    std::fs::write(&file, text.replace("# v2", "# v3")).expect("write");
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    lifted_nothing(&answer_to(&g, &chat, &ask));
    g.d.wait_idle(&chat.id).await;
    drop(c);

    let g = g.restart(|_| {}).await;
    let mut c = g.d.client().await;
    let replies = vec![fin("again"), say("it failed")];
    let (more, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    ev.extend(more);
    both(&ask);
    assert_eq!(runs(&g, "s"), 0);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(pins(&answer_to(&g, &chat, &ask)), ["scripts/test.sh"]);
    set_ok(&g);
    g.d.tt.push(fin("last"));
    ev.extend(g.go(&mut c, &chat).await);
    assert_eq!((runs(&g, "s"), asks(&g, &chat).len()), (2, 2));
    assert_eq!(g.auto.fj.calls(), 0);
    g.audit_asked(&chat, &ev);
}

/// T-O3-72, 69, 80, 81 (U4, U7, Z15, C1, W1, W2, H1, H3, O3-Q3, S20, O3-A17): a deny leaves the layer out, runs the next one and lets the run pass; it sticks for the task, counts as the user's denial, and the guard still hears of every check's files.
#[tokio::test]
async fn t72_a_deny_leaves_the_layer_out() {
    let g = G::new("t72");
    let files = [
        ("scripts/test.sh", script(&g, "s")),
        ("scripts/b.sh", script(&g, "b")),
    ];
    commit(&g, &files);
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let command = "./scripts/test.sh";
    let tests = vec![plain("t1", command), ck("t2", "./scripts/b.sh")];
    g.set(&mut c, &chat, &cfg(tests, vec![until_ok(&g, "c")]))
        .await;
    g.auto.fj.out(allow_l());
    let replies = vec![
        calls(&[
            ed("scripts/test.sh", "# v1", "# v2"),
            ed("scripts/b.sh", "# v1", "# v2"),
        ]),
        fin("x"),
        calls(&[sh("echo hi")]),
        say("it failed"),
    ];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    stop(&ask, "structural", &json!(["unpinnedRun"]));
    say_to(&mut c, &chat, &ask, "deny").await;
    ev.extend(g.rest(&mut c, &chat).await);
    let answer = answer_to(&g, &chat, &ask);
    assert_eq!(answer["answer"], "deny");
    assert!(answer["actionKey"].is_string(), "{answer}");
    assert!(g.marked("c"), "the next layer ran");
    let input = g.auto.fj.last();
    let denials: Vec<&str> = input
        .task_denials
        .iter()
        .map(|d| d.summary.as_str())
        .collect();
    assert_eq!(denials, [command], "U7");
    assert!(
        input.earlier_actions.iter().all(|a| a.summary != command),
        "U7: a check is no tool call"
    );

    set_ok(&g);
    let (more, ask) = to_gate(&g, &mut c, &chat, vec![fin("again")], "deny").await;
    ev.extend(more);
    stop(&ask, "deniedInTask", &json!(["unpinnedRun"]));
    say_to(&mut c, &chat, &ask, "deny").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!((runs(&g, "s"), runs(&g, "b")), (0, 0));
    let end = g.finished(&chat).pop().expect("an end");
    assert_eq!(end["result"], "passed");
    let left_out = |layer: &Value| {
        assert_eq!(layer["layer"], "tests", "{layer}");
        assert_eq!(layer["state"], "notRun", "{layer}");
        assert_eq!(layer["reason"], "denied", "{layer}");
        assert_eq!(layer["checks"], json!([]), "P2: {layer}");
    };
    left_out(&end["layers"][0]);
    assert_eq!(end["layers"][1]["state"], "passed", "{end}");
    let judged = g.seams.judged();
    assert_eq!(judged.len(), 1, "once, on the run that passed");
    assert!(judged[0].guarded);
    left_out(&judged[0].layers[0]);
    let mirror = g.mirror(&chat);
    let causes = mirror["surface"]["causes"].as_array().expect("causes");
    let mut named: Vec<String> = causes.iter().map(|c| word(&c["path"])).collect();
    named.sort();
    assert_eq!(named, ["scripts/b.sh", "scripts/test.sh"], "W2");
    assert!(g.outcomes(&chat).iter().all(|(n, _)| n == "c"), "C10");
    let task = g.task_id(&chat);
    let book = g.seams.book().expect("book");
    assert_eq!(book.failed_runs(&task), 1, "a deny is no failure");
    let pass = |run| GatePass {
        run,
        ..GatePass::default()
    };
    let left = denied_layers(&book, &task, Some(&pass(2)));
    assert_eq!(left, [GateLayerKind::Tests], "H3");
    assert_eq!(denied_layers(&book, &task, None), []);
    let closed = recs(&g.d, &chat.id, "taskFinished");
    assert_eq!(closed.len(), 1);
    g.auto.fj.done();
    g.audit_asked(&chat, &ev);
}

/// T-O3-72 (U4, Z15): a deny in layer 4 leaves that layer out, and the run passes and commits.
#[tokio::test]
async fn t72_a_deny_in_the_constraints() {
    let g = G::new("t72c");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let last = vec![ck("c", "./scripts/test.sh"), g.mk("d")];
    g.set(&mut c, &chat, &cfg(vec![pass("p")], last)).await;
    let replies = vec![changes("scripts/test.sh"), fin("x")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    assert_eq!(ask["gateCheck"]["layer"], "constraints");
    let start = baseline(&g.d, &chat.id);
    say_to(&mut c, &chat, &ask, "deny").await;
    ev.extend(g.rest(&mut c, &chat).await);
    let end = g.finished(&chat).pop().expect("an end");
    assert_eq!(end["result"], "passed");
    assert_eq!(end["layers"][0]["state"], "passed");
    assert_eq!(end["layers"][1]["state"], "notRun");
    assert_eq!(end["layers"][1]["reason"], "denied");
    assert_eq!(end["layers"][1]["checks"], json!([]), "P2");
    assert_eq!(g.outcomes(&chat), [("p".to_owned(), "passed".to_owned())]);
    assert_eq!((runs(&g, "s"), g.marked("d")), (0, false));
    assert_eq!(commits_after(&chat.clone, &start).len(), 1);
    g.audit_asked(&chat, &ev);
}

/// T-O3-53, 48 a, 57 (R1, R4, M2, P2.4 A4, A5, A3 R1): Stop, Mark done and a crash at a gate prompt cancel it first, then end the run as they do during a check; nothing ran.
#[tokio::test]
async fn t57_a_prompt_that_is_cancelled() {
    let mut g = G::with("t57", with_config(NO_RESUME));
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    let mut c = g.d.client().await;
    for row in ["stop", "markDone", "crash"] {
        let chat = auto_chat(&g, &mut c).await;
        let tests = vec![ck("t", "./scripts/test.sh"), g.mk("later")];
        g.set(&mut c, &chat, &cfg(tests, vec![])).await;
        let replies = vec![changes("scripts/test.sh"), fin("x")];
        let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
        let at = seq_of(&g.d, &chat.id, |r| r["askId"] == ask["askId"]);
        let result = match row {
            "stop" => {
                g.stop(&mut c, &chat).await;
                ev.extend(g.rest(&mut c, &chat).await);
                assert_eq!(end_state(&ev)["reason"], "userStopped");
                "stopped"
            }
            "markDone" => {
                let mut other = g.d.client().await;
                let r = act(&mut other, "markDone", &chat.id).await;
                assert!(r.get("result").is_some(), "{r}");
                ev.extend(g.rest(&mut c, &chat).await);
                assert_eq!(g.task_finished(&chat)["by"], "user");
                "cancelled"
            }
            _ => {
                drop(c);
                g = g.crash("t57").await;
                c = g.d.client().await;
                stopped_by_restart(&g, &chat);
                "cutOff"
            }
        };
        g.d.wait_idle(&chat.id).await;
        let mut after = types(&g, &chat, at);
        after.retain(|t| t != "cancelRequested");
        let want = ["permissionCancelled", "gateFinished", "toolResult"];
        assert_eq!(after[..3], want, "{row}: {after:?}");
        let cancelled = recs(&g.d, &chat.id, "permissionCancelled");
        assert_eq!(cancelled.len(), 1, "{row}");
        assert_eq!(cancelled[0]["askId"], ask["askId"], "{row}");
        let end = g.finished(&chat).pop().expect("an end");
        assert_eq!(end["result"], result, "{row}: {end}");
        if result == "cutOff" {
            assert_eq!(end["layers"], json!([]), "{end}");
        } else {
            assert_eq!(end["layers"][0]["state"], "stopped", "{row}: {end}");
            let checks = fixed(&end["layers"][0]["checks"]);
            assert_eq!(checks, json!([check_end("t", "stopped", None)]), "{row}");
        }
        let (_, text) = g.answers(&chat).pop().expect("an answer");
        let want = match row {
            "stop" => STOPPED,
            "markDone" => CANCELLED,
            _ => CUT_OFF,
        };
        assert_eq!(text, want, "{row}");
        let listed = info(&mut c, &chat.id).await;
        assert_eq!(listed["pendingAsk"], false, "{row}: {listed}");
        let late = answer(&mut c, &chat.id, &ask, "allowOnce").await;
        assert!(late.get("error").is_some(), "{row}: {late}");
        assert_eq!((runs(&g, "s"), g.marked("order")), (0, false), "{row}");
        assert_eq!(
            g.seams
                .book()
                .map_or(0, |b| b.failed_runs(&g.task_id(&chat))),
            0
        );
        let ev = if row == "crash" { Vec::new() } else { ev };
        g.audit_asked(&chat, &ev);
    }
}
