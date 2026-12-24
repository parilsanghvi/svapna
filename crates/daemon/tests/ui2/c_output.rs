//! The end of a failing check's output (GC4) on the wire and in the files: U2-18, 19, 21 to 23.

use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::j::{J, judged, only_criteria};
use crate::w::*;

/// What a check prints, and only ever in its own output.
const PRINTED: &str = "PRINTED-6b2e";

/// A check that prints the mark `file` and fails.
fn prints(g: &G, file: &str, text: &str) -> svapna_protocol::ProjectCheck {
    std::fs::write(g.mark(file), text).expect("the output");
    ck("lint", &format!("cat {}; exit 1", g.at(file)))
}

fn numbered(from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|n| format!("line {n}")).collect()
}

/// The last failed run's `failedOutput`, the same as sent live, in `chat.get` and on a replay; null when the key is absent.
async fn output_of(g: &G, c: &mut Client, chat: &Chat, ev: &[(u64, Value)]) -> Value {
    let stored = g.finished(chat).pop().expect("a gate run");
    let own = |e: &Value| e.get("failedOutput").cloned().unwrap_or(Value::Null);
    let out = own(&stored);
    assert_eq!(stored.get("failedOutput").is_some(), !out.is_null());
    let live = of_type(ev, "gateFinished").pop().expect("the live event");
    assert_eq!(own(live), out, "live");
    let of = |events: &[Value]| {
        let found = events.iter().rfind(|e| e["seq"] == stored["seq"]);
        own(&found.expect("the event")["event"])
    };
    let got = get(c, &chat.id).await;
    assert_eq!(of(got["events"].as_array().expect("events")), out);
    assert_eq!(of(&replayed(g, chat).await), out, "a replay");
    out
}

/// U2-18: the last 20 lines, cut or not, are the same stored, live, in `chat.get` and on a replay.
#[tokio::test]
async fn u18_the_same_everywhere() {
    let g = G::new("u18");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let rows = [
        (numbered(1, 3), json!({ "text": "line 1\nline 2\nline 3" })),
        (
            numbered(1, 30),
            json!({ "text": numbered(11, 30).join("\n"), "cut": true }),
        ),
    ];
    for (n, (lines, want)) in rows.into_iter().enumerate() {
        let text = lines.join("\n") + "\n\n  \n";
        let check = prints(&g, "out", &text);
        let ev = if n == 0 {
            g.set(&mut c, &chat, &allowing(5, cfg(vec![check], vec![])))
                .await;
            g.task(&mut c, &chat, [say("it failed")]).await
        } else {
            g.retry(&mut c, &chat, &cfg(vec![check], vec![]), true)
                .await
        };
        assert_eq!(output_of(&g, &mut c, &chat, &ev).await, want);
        g.audit(&chat, &ev);
        idle(&mut c, &chat.id).await;
    }
}

/// U2-19: a key svapna holds, printed on the last line and across the 2,000 cut, is redacted before the cut.
#[tokio::test]
async fn u19_redacted_before_the_cut() {
    let g = G::new("u19");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let key = g.d.key.clone();
    let middle = key.len() / 2;
    let rows = [
        format!("before\n{key}\n"),
        format!("before {key}{}\n", "x".repeat(2_000 - middle)),
    ];
    for (n, text) in rows.into_iter().enumerate() {
        let check = prints(&g, "out", &text);
        let config = cfg(vec![check], vec![]);
        let ev = if n == 0 {
            g.set(&mut c, &chat, &allowing(5, config)).await;
            g.task(&mut c, &chat, [say("it failed")]).await
        } else {
            g.retry(&mut c, &chat, &config, true).await
        };
        let out = output_of(&g, &mut c, &chat, &ev).await;
        let shown = word(&out["text"]);
        for i in 0..key.len() - 6 {
            assert!(!shown.contains(&key[i..i + 6]), "row {n}: {shown}");
        }
        if n == 0 {
            assert!(shown.contains("[redacted:"), "{shown}");
        }
        g.audit(&chat, &ev);
        idle(&mut c, &chat.id).await;
    }
    std::fs::remove_file(g.mark("out")).expect("the mark");
}

/// U2-21: no field for a check that printed nothing, only blanks or only colours, for a passed run, one that couldn't start, or one whose earlier check printed and passed.
#[tokio::test]
async fn u21_absent_for_the_checks() {
    let g = G::new("u21");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let quiet = || ex("lint", 1);
    let rows: Vec<(&str, ProjectConfig)> = vec![
        ("nothing printed", cfg(vec![quiet()], vec![])),
        (
            "only blanks",
            cfg(vec![ck("lint", r"printf '\n \t\n\n'; exit 1")], vec![]),
        ),
        (
            "only colours",
            cfg(
                vec![ck("lint", r"printf '\033[31m\033[0m'; exit 1")],
                vec![],
            ),
        ),
        (
            "an earlier check printed",
            cfg(vec![pass("unit"), quiet()], vec![]),
        ),
        (
            "no folder to start in",
            cfg(vec![in_folder(fail("lint"), "nowhere")], vec![]),
        ),
    ];
    for (n, (name, config)) in rows.into_iter().enumerate() {
        let ev = if n == 0 {
            g.set(&mut c, &chat, &allowing(10, config)).await;
            g.task(&mut c, &chat, [say("it failed")]).await
        } else {
            g.retry(&mut c, &chat, &config, true).await
        };
        assert_eq!(g.finished(&chat).pop().expect("a run")["result"], "failed");
        let out = output_of(&g, &mut c, &chat, &ev).await;
        assert_eq!(out, Value::Null, "{name}");
        idle(&mut c, &chat.id).await;
    }
    let ev = g
        .retry(&mut c, &chat, &cfg(vec![pass("lint")], vec![]), false)
        .await;
    assert_eq!(g.finished(&chat).pop().expect("a run")["result"], "passed");
    assert_eq!(output_of(&g, &mut c, &chat, &ev).await, Value::Null);
    g.audit(&chat, &ev);
}

/// U2-21: no field when the completion judge says no, though a check printed and passed before it.
#[tokio::test]
async fn u21_absent_for_the_judge() {
    let j = J::new("u21");
    let mut c = j.d.client().await;
    let chat = j.chat(&mut c).await;
    let config = judged(cfg(vec![pass("unit")], vec![]));
    j.set(&mut c, &chat, &allowing(0, config)).await;
    j.says(&["NOT_DONE The empty input is not handled."]);
    let ev = j.task(&mut c, &chat, []).await;
    assert_eq!(j.finished(&chat)[0]["result"], "failed");
    let out = output_of(&j, &mut c, &chat, &ev).await;
    assert_eq!(out, Value::Null);
    j.audit(&chat, &ev);
}

/// U2-21: no field for a run that a Stop, Mark done or a crash ended, though its check had printed.
#[tokio::test]
async fn u21_absent_when_the_run_did_not_fail() {
    let g = G::with("u21s", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let printing = |g: &G, name: &str| {
        let command = format!("echo {PRINTED}; {}", g.waiting(name));
        cfg(vec![ck("lint", &command)], vec![])
    };
    let mut chats = Vec::new();
    for (name, want) in [
        ("stopped", "stopped"),
        ("cancelled", "cancelled"),
        ("cut", "cutOff"),
    ] {
        let chat = g.chat(&mut c).await;
        g.set(&mut c, &chat, &printing(&g, name)).await;
        let turns = vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")];
        g.begin(&mut c, &chat, turns).await;
        g.started(&mut c, &chat, name).await;
        match name {
            "stopped" => g.stop(&mut c, &chat).await,
            "cancelled" => {
                let r = act(&mut c, "markDone", &chat.id).await;
                assert!(r.get("result").is_some(), "{r}");
            }
            _ => {}
        }
        if name != "cut" {
            idle(&mut c, &chat.id).await;
        }
        chats.push((chat, want));
    }
    drop(c);
    let g = g.crash("u21s").await;
    for (chat, want) in &chats {
        let end = g.finished(chat).pop().expect("a gate run");
        assert_eq!(end["result"], *want, "{end}");
        assert!(end.get("failedOutput").is_none(), "{want}: {end}");
    }
}

/// U2-21 on the real timer, on demand: a check that printed and passed its limit has the field.
#[tokio::test]
#[ignore = "ui2_heavy: runs a check for a whole minute"]
async fn u21_ui2_heavy_a_timed_out_check_has_it() {
    let g = G::new("u21h");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let mut slow = ck("slow", "echo partial; sleep 300");
    slow.timeout_minutes = 1;
    g.set(&mut c, &chat, &allowing(0, cfg(vec![slow], vec![])))
        .await;
    let turns = vec![calls(&[ed("src/a.txt", "a2", "A2")]), fin("x")];
    g.begin(&mut c, &chat, turns).await;
    let mut ev = Vec::new();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(240);
    while g.finished(&chat).is_empty() {
        assert!(std::time::Instant::now() < end, "the check never timed out");
        if let Some(n) = c
            .chat_event(&chat.id, std::time::Duration::from_millis(500))
            .await
        {
            let e = n["event"].clone();
            if e["type"] == "permissionAsked" {
                answer(&mut c, &chat.id, &e, "allowOnce").await;
            }
            ev.push((n["seq"].as_u64().expect("seq"), e));
        }
    }
    ev.extend(g.rest(&mut c, &chat).await);
    let out = output_of(&g, &mut c, &chat, &ev).await;
    assert_eq!(out, json!({ "text": "partial" }));
}

/// The lines of a chat's file that hold `what`, each as its type.
fn holding(g: &G, chat: &Chat, file: &str, what: &str) -> Vec<Value> {
    let path = g.d.chat_dir(&chat.id).join(file);
    jsonl(&path)
        .into_iter()
        .filter(|r| r.to_string().contains(what))
        .collect()
}

/// U2-22: the output is in `gateFinished` and `finish_task`'s result, and in the log's `gateCheck` and whole result as before; the task's records, the chat's meta and svapna's own log have none.
#[tokio::test]
async fn u22_where_it_is_kept() {
    let g = G::new("u22");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let check = prints(&g, "out", &format!("{PRINTED}\n"));
    g.to_card(&mut c, &chat, cfg(vec![check], vec![])).await;
    let r = g.answer_card(&mut c, &chat, "markDone").await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    g.settled(&chat).await;

    let mut kept = holding(&g, &chat, "messages.jsonl", PRINTED);
    let types: Vec<String> = kept.iter().map(|r| word(&r["type"])).collect();
    assert_eq!(types, ["gateFinished", "toolResult"]);
    assert_eq!(kept[0]["failedOutput"], json!({ "text": PRINTED }));
    kept[0]["failedOutput"].take();
    assert!(!kept[0].to_string().contains(PRINTED), "{}", kept[0]);
    assert_eq!(kept[1]["name"], "finish_task");
    let logged = holding(&g, &chat, "log.jsonl", PRINTED);
    let types: Vec<String> = logged.iter().map(|r| word(&r["type"])).collect();
    assert_eq!(types, ["gateCheck", "toolCall"], "{logged:#?}");
    let said = &g.answers(&chat)[0].1;
    assert_eq!(
        said.trim_end_matches('\n'),
        format!(
            "Task not finished: the check \"lint\" under Tests failed with exit code 1. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.\nOutput:\n{PRINTED}"
        ),
        "O3 F1's text"
    );

    assert_eq!(holding(&g, &chat, "tasks.jsonl", PRINTED), [] as [Value; 0]);
    for r in g.d.tasks(&chat.id) {
        assert!(!r.to_string().contains("failedOutput"), "{r}");
    }
    let done = g.task_finished(&chat).to_string();
    assert!(!done.contains("failedOutput"), "{done}");
    let meta = std::fs::read(g.d.chat_dir(&chat.id).join("meta.json")).expect("meta");
    let log = std::fs::read(diagnostics()).expect("the log");
    for (what, bytes) in [("meta.json", meta), ("svapna's log", log)] {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(PRINTED), "{what}");
    }
    g.audit(&chat, &[]);
}

/// U2-23: a result that repair writes says the output isn't shown, the same with the field as without it, and no later request of any role holds the output.
#[tokio::test]
async fn u23_repair_never_reads_it() {
    let j = J::with("u23", with_config(NO_RESUME));
    let mut c = j.d.client().await;
    let mut chats = Vec::new();
    for _ in 0..2 {
        let chat = j.chat(&mut c).await;
        let check = prints(&j, "out", &format!("{PRINTED}\n"));
        let config = allowing(3, judged(cfg(vec![check], vec![])));
        j.set(&mut c, &chat, &config).await;
        j.task(&mut c, &chat, [say("it failed")]).await;
        idle(&mut c, &chat.id).await;
        chats.push(chat);
    }
    let cut = |home: &Path| {
        for (n, chat) in chats.iter().enumerate() {
            let at = jsonl(&home.join("chats").join(&chat.id).join("messages.jsonl"))
                .iter()
                .find(|r| r["type"] == "gateFinished")
                .and_then(|r| r["seq"].as_u64())
                .expect("the run's end");
            cut_after(home, &chat.id, at);
            if n == 1 {
                aged(home, &chat.id);
            }
        }
    };
    drop(c);
    let j = j.restart(cut).await;
    let ran = j.finished(&chats[0]).pop().expect("a run");
    assert_eq!(ran["failedOutput"]["text"], PRINTED, "still in its record");
    let repaired: Vec<_> = chats.iter().map(|chat| j.answers(chat)).collect();
    assert_eq!(repaired[0], repaired[1]);
    assert!(repaired[0][0].1.contains("shown"), "{repaired:?}");
    assert!(!repaired[0][0].1.contains(PRINTED), "{repaired:?}");

    let mut c = j.d.client().await;
    let before = j.d.tt.requests().len();
    for chat in &chats {
        j.set(&mut c, chat, &only_criteria()).await;
        j.says(&["DONE"]);
        j.d.tt.push(fin("again"));
        let ev = j.go(&mut c, chat).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
        idle(&mut c, &chat.id).await;
        j.d.tt.push(say("hello"));
        j.go(&mut c, chat).await;
        idle(&mut c, &chat.id).await;
    }
    let later = j.d.tt.requests().split_off(before);
    assert!(later.len() >= 6, "{}", later.len());
    for r in &later {
        let raw = String::from_utf8_lossy(&r.raw);
        assert!(!raw.contains(PRINTED), "{raw}");
    }
}
