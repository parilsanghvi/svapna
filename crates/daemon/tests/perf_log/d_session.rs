//! T-PERF-05 and 09: the new lines hold no path or text, and a daemon session's own records keep their shape (perf Z0.1, Z0.4, Z0.5).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::{self, BringTrigger, Prepared};
use svapna_daemon_lib::provider::BodyStep;
use svapna_store::{ProjectResolver, Store};

use crate::c_model::{self, P};
use crate::h::Lab;
use crate::l::{self, Mark};
use crate::support::{D, F0, quick_429, say};

/// T-PERF-05: no new line holds a sentinel from a path, file name, commit summary, prompt or reply, the temp root, a drive path or the key.
#[test]
fn perf05_no_path_or_text() {
    let _g = l::serial();
    let mark = Mark::now();
    let lab = Lab::new("PERFPATH");
    let _ = lab.r1();
    lab.put("PERFFILE-x.txt", "x\n");
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "PERFSUM in the base"]);
    let chat = lab.chat();
    let rec = match workspace::prepare(
        &lab.env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    ) {
        Prepared::Done(r) => *r,
        Prepared::Cancelled => panic!("cancelled"),
    };
    let clone = std::path::PathBuf::from(rec.path.expect("clone"));
    crate::h::put(&clone, "PERFFILE-new.txt", "new\n");
    let task = "0193a1b2-0000-7000-8000-0000000000f5";
    let r = workspace::commit_task(
        &lab.env,
        &lab.store,
        &chat,
        None,
        task,
        "PERFSUM the summary",
        None,
    )
    .expect("commit");
    for record in [
        json!({ "type": "task", "taskId": task }),
        json!({ "type": "finished", "taskId": task, "closedAs": "done", "by": "user", "commit": r.commit }),
    ] {
        lab.store
            .append_task(&chat, record.as_object().expect("object"))
            .expect("append task");
    }
    let _ = workspace::bring_back(&lab.env, &lab.store, &chat, BringTrigger::Closed(task));
    let home = lab.base().join("probe-home");
    std::fs::create_dir_all(&home).expect("probe home");
    let resolver =
        ProjectResolver::new(std::sync::Arc::new(Store::open(&home)), lab.env.git.clone());
    let _ = resolver.resolve(&lab.repo.display().to_string());
    let key = c_model::canary_key();
    let p = P::new(
        vec![c_model::respond(
            200,
            vec![
                c_model::chunk("PERFREPLY one", None, None),
                c_model::chunk(
                    "PERFREPLY two",
                    Some("STOP"),
                    Some(c_model::usage(3, Some(1))),
                ),
                BodyStep::Chunk(Vec::new()),
            ],
        )],
        Some(&key),
    );
    let _ = p.run("PERFPROMPT please");
    let new: Vec<Value> = mark
        .all()
        .into_iter()
        .filter(|v| {
            [l::WORKSPACE, l::PROBE, l::MODEL].contains(&v["message"].as_str().unwrap_or(""))
        })
        .collect();
    let kinds: BTreeSet<&str> = new.iter().filter_map(|v| v["message"].as_str()).collect();
    assert_eq!(kinds.len(), 3, "every new message ran: {new:#?}");
    assert!(
        new.iter()
            .any(|v| v["message"] == l::PROBE && v["result"] == "repo"),
        "the probe saw the repo: {new:#?}"
    );
    assert_eq!(
        new.iter().filter(|v| v["message"] == l::WORKSPACE).count(),
        3,
        "prepare, commit_task and bring_back: {new:#?}"
    );
    let temp = std::env::temp_dir().display().to_string();
    let lab = crate::fixture::lab::base().display().to_string();
    let allowed_words = [
        "prepare",
        "commit_task",
        "bring_back",
        "ready",
        "readOnly",
        "failed",
        "cancelled",
        "ok",
        "error",
        "repo",
        "bare",
        "notRepo",
        "refused",
        "missing",
        c_model::MODEL,
    ];
    for line in &new {
        for k in l::keys(line) {
            let v = &line[&k];
            let ok = v.is_null()
                || v.is_u64()
                || (k == "slowest_git" && v.as_str().is_some_and(l::is_subcommand))
                || v.as_str()
                    .is_some_and(|s| s == chat.to_string() || allowed_words.contains(&s));
            assert!(ok, "{k} holds an unexpected value: {line}");
        }
        let text = line.to_string();
        for s in ["PERFPATH", "PERFFILE", "PERFSUM", "PERFPROMPT", "PERFREPLY"] {
            assert!(!text.contains(s), "{s} in {text}");
        }
        assert!(!text.contains(&key), "the key is in {text}");
        for root in [&temp, &lab] {
            for t in [
                root.clone(),
                root.replace('\\', "/"),
                root.replace('\\', "\\\\"),
            ] {
                assert!(!text.contains(&t), "the temp or lab root is in {text}");
            }
        }
    }
}

/// T-PERF-09 (fallback) and 08's end-to-end part: a daemon session's existing `model call` line keeps its fields, and its `model call timing` lines match its meter rows one to one.
#[test]
fn perf09_session_lines() {
    let _g = l::serial();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        let f = F0::new("perf09");
        let d = D::start("perf09");
        let mark = Mark::now();
        d.tt.push_all([say("one"), quick_429("0s"), say("two")]);
        let mut c = d.ready().await;
        let chat = d.create(&mut c, &f.repo).await;
        let _ = d.run(&mut c, &chat, "hello").await;
        let _ = d.run(&mut c, &chat, "again").await;
        let calls: Vec<Value> = mark
            .lines("model call")
            .into_iter()
            .filter(|v| v["chat"] == chat.as_str())
            .collect();
        assert_eq!(calls.len(), 2, "{calls:#?}");
        for line in &calls {
            l::exact_keys(
                line,
                &[
                    "chat",
                    "task",
                    "message_id",
                    "model",
                    "model_version",
                    "attempts",
                    "ended_with",
                ],
            );
        }
        let timing = mark.lines(l::MODEL);
        let meter: Vec<Value> = d
            .meter()
            .into_iter()
            .filter(|r| r["attempts"].as_u64().unwrap_or(0) >= 1)
            .collect();
        assert_eq!(timing.len(), meter.len(), "{timing:#?} {meter:#?}");
        for (t, m) in timing.iter().zip(&meter) {
            assert_eq!(t["attempts"], m["attempts"], "{t} {m}");
            assert_eq!(t["model"], m["model"], "{t} {m}");
        }
        assert_eq!(
            timing
                .iter()
                .map(|t| l::int(t, "attempts"))
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        let prepares: Vec<Value> = mark
            .lines(l::WORKSPACE)
            .into_iter()
            .filter(|v| v["chat"] == chat.as_str())
            .collect();
        assert!(
            prepares.iter().any(|v| v["op"] == "prepare"),
            "the daemon's prepare wrote its line: {prepares:#?}"
        );
    });
}
