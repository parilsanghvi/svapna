//! One gate end to end, and the records of a passed run: T-O3-41, 42 and 86.

use serde_json::json;

use crate::h::*;

/// T-O3-41, 86 (T5, T6, D1, D2, D3, D5, P1 to P3): a task that changes a file, one passing check, one commit, and each record as the spec gives it.
#[tokio::test]
async fn t41_one_passing_check_closes_the_task() {
    let g = G::new("t41");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.set(&mut c, &chat, &cfg(vec![pass("unit")], vec![])).await;
    let hash = g.config_hash(&chat);
    let ev = g.task(&mut c, &chat, []).await;
    let task = task_of(&ev);
    let call = of_type(&ev, "toolCall")
        .into_iter()
        .find(|e| e["name"] == "finish_task")
        .expect("finish_task")["callId"]
        .clone();
    let tests = layer("tests", "passed", &[check_end("unit", "passed", Some(0))]);
    let stored: Vec<_> = g.gates(&chat).iter().map(fixed).collect();
    let seq = stored[0]["seq"].as_u64().expect("seq");
    assert_eq!(
        stored,
        [
            json!({
                "v": 1, "seq": seq, "storedAt": "T", "type": "gateStarted", "taskId": task, "run": 1, "callId": call,
                "configHash": hash, "gateRetries": 2, "escalation": "ask", "startedAt": "T",
                "tree": g.seams.judged()[0].tree, "filesChanged": 1,
            }),
            json!({
                "v": 1, "seq": seq + 1, "storedAt": "T", "type": "gateProgress", "taskId": task, "run": 1,
                "layer": "tests", "name": "unit", "index": 1, "count": 1,
            }),
            json!({
                "v": 1, "seq": seq + 2, "storedAt": "T", "type": "gateFinished", "taskId": task, "run": 1,
                "result": "passed", "layers": [tests],
            }),
        ]
    );
    let sent = of_type(&ev, "gateStarted");
    assert_eq!(
        sent,
        [&json!({ "type": "gateStarted", "taskId": task, "run": 1, "callId": call })],
        "D2: the knobs, the hash and the time are never sent"
    );
    let (rec, commit) = closed_on(
        &g.d,
        &chat.id,
        Some(&chat.clone),
        &task,
        "agent",
        "done",
        &[("src/a.txt", "modified")],
    );
    let commit = commit.expect("a commit");
    assert_eq!(tree(&chat.clone, &commit), g.seams.judged()[0].tree, "T5");
    let surface = json!({ "flag": "none", "causes": [] });
    let done = g.task_finished(&chat);
    assert_eq!(done["checks"], "ran");
    assert_eq!(
        fixed(&done["gate"]),
        json!({
            "runs": 1, "failedRuns": 0, "last": "passed", "layers": [tests],
            "changedByChecks": [], "surface": surface,
        })
    );
    assert_eq!(
        fixed(&rec["gate"]),
        json!({
            "ran": true,
            "runs": [{ "run": 1, "result": "passed", "startedAt": "T", "layers": [tests] }],
            "failedRuns": 0, "allowance": 2, "changedByChecks": [],
            "surface": { "flag": "none", "raisesFloor": false, "causes": [] },
            "testFilesAtStart": rec["gate"]["testFilesAtStart"], "cardAnswers": [],
            "review": {
                "level": "approve",
                "reasons": [
                    { "row": "riskyPath", "level": "approve", "paths": ["src/a.txt"], "omitted": 0 },
                ],
                "minimum": "auto", "configState": "ok", "guardPaths": [], "guardPathsOmitted": 0,
            },
        }),
        "O6 D2: every path of this checkout is risky"
    );
    let log: Vec<_> = g.logged(&chat).iter().map(fixed).collect();
    assert_eq!(log.len(), 1, "{log:#?}");
    for (key, value) in json!({
        "type": "gateCheck", "taskId": task, "run": 1, "layer": "tests", "name": "unit",
        "outcome": "passed", "exitCode": 0, "timedOut": false, "stopped": false,
        "leftoversStopped": false, "shell": "bash", "durationMs": 0, "output": "PASS-OUT\n",
    })
    .as_object()
    .expect("fields")
    {
        assert_eq!(&log[0][key], value, "C10: {key}: {}", log[0]);
    }
    g.audit(&chat, &ev);
}

/// T-O3-01 (NC): the scan for a check's command finds one in each of the files the chat keeps, so finding none means something.
#[tokio::test]
async fn t01_the_scan_finds_a_canary() {
    let g = G::new("t01");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.no_command(&chat);
    for file in ["messages.jsonl", "tasks.jsonl", "log.jsonl"] {
        let path = g.d.chat_dir(&chat.id).join(file);
        let before = std::fs::read(&path).unwrap_or_default();
        let planted = format!("{{\"type\":\"gateFinished\",\"x\":\"{CANARY}7\"}}\n");
        std::fs::write(&path, [&before, planted.as_bytes()].concat()).expect("plant");
        let scan = std::panic::AssertUnwindSafe(|| g.no_command(&chat));
        assert!(std::panic::catch_unwind(scan).is_err(), "{file}");
        std::fs::write(&path, before).expect("restore");
    }
}
