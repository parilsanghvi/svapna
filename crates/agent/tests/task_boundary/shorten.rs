//! What gets shortened and where the boundary is (CB1 to CB7), over stored records: T-CB-01 to 08, 11, 12, 14, 15 (the [U] parts).

use serde_json::{Value, json};
use svapna_agent::history::{SHORTEN_OVER_TOKENS, SHORTENED_PREFIX, argument_stub, result_stub};

use crate::support::*;

/// T1 with one call of `tool` and an `ok` result, closed by `finish_task`, then T2's message; answers the chat and T2's message seq.
fn two_tasks(tool: &str, args: &Value, copy: &Value, display: Option<&str>) -> (Chat, u64) {
    let mut c = Chat::default();
    c.user("t1", "one");
    let ids = c.turn(None, &[(tool, args.clone())]);
    c.result(&ids[0], tool, copy, display);
    c.finish("t1", "\"a.txt\"");
    let s2 = c.user("t2", "two");
    (c, s2)
}

/// The arguments T1's call is sent with in T2's first request.
fn sent_args(tool: &str, args: &Value, display: Option<&str>) -> Value {
    let (c, s2) = two_tasks(
        tool,
        args,
        &json!({ "type": "ok", "output": "done" }),
        display,
    );
    call_args(&c.contents(s2), "G1")
}

/// T1's call's `functionResponse` in T2's first request, and as FULL sends it.
fn sent_response(tool: &str, copy: &Value, display: Option<&str>) -> (Value, Value) {
    let (c, s2) = two_tasks(tool, &json!({ "path": "a.txt" }), copy, display);
    (response(&c.contents(s2), "G1"), response(&c.full(), "G1"))
}

/// A string that makes `{ id: G1, name, response: { key: s } }` exactly `target` bytes.
fn sized(name: &str, key: &str, target: usize) -> String {
    let frame = json_len(&json!({ "id": "G1", "name": name, "response": { key: "" } }));
    "x".repeat(target - frame)
}

/// T-CB-01, 15 a (CB1, CB7): T1's long content is a stub in T2's requests; T2's own entries stay in full in every later request of T2, a continued one included; nothing is stubbed while the first task is open.
#[test]
fn t01_t15_boundary() {
    let mut c = Chat::default();
    let s1 = c.user("t1", "one");
    let w1 = c.turn(
        None,
        &[(
            "write_file",
            json!({ "path": "src/big.txt", "content": big(4000) }),
        )],
    );
    c.ok(&w1[0], "write_file", "ok", "wrote src/big.txt (50 lines)");
    assert!(
        !has_stub(&c.contents(s1)),
        "the open task is never shortened"
    );
    c.finish("t1", "\"src/big.txt\"");
    let s2 = c.user("t2", "two");
    let first = c.contents(s2);
    assert_eq!(
        call_args(&first, "G1")["content"],
        json!(argstub("wrote src/big.txt (50 lines)"))
    );
    let w2 = c.turn(
        None,
        &[(
            "write_file",
            json!({ "path": "src/big2.txt", "content": big(4000) }),
        )],
    );
    c.ok(&w2[0], "write_file", "ok", "wrote src/big2.txt (50 lines)");
    c.turn(Some("more?"), &[]);
    c.state("t2", "waiting");
    c.user("t2", "three");
    let later = c.contents(s2);
    assert_eq!(call_args(&later, "G3")["content"], json!(big(4000)), "CB7");
    assert_eq!(
        later[..first.len()],
        first[..],
        "T1's stubs are the same in every T2 request"
    );
    let changes = diff(&c.full(), &later);
    assert_eq!(changes.len(), 1, "only T1's content");
    assert!(changes[0].path.ends_with(".functionCall.args.content"));
}

/// T-CB-02 (CB2, CB-A5, H2): `write_file.content` over 500 estimated tokens: raw UTF-8 bytes for strings, JSON bytes for other values.
#[test]
fn t02_content_threshold() {
    assert_eq!(SHORTEN_OVER_TOKENS, 500);
    let d = "wrote a.txt (20 lines)";
    let quotes = format!("{}{}", big(1400), "\"".repeat(200));
    let lfs = format!("{}{}", "x".repeat(1450), "\n".repeat(30));
    let array = |n: usize| json!(["x".repeat(n - 4)]);
    let rows = [
        ("a", json!(big(1500)), false),
        ("b", json!(big(1501)), true),
        ("c", json!(wide(750)), false),
        ("d", json!(wide(751)), true),
        ("e", json!(quotes), true),
        ("f", json!(lfs), false),
        ("g over", array(1600), true),
        ("g at", array(1500), false),
    ];
    for (row, content, stubbed) in rows {
        let args = json!({ "path": "a.txt", "content": content.clone() });
        let sent = sent_args("write_file", &args, Some(d));
        let want = if stubbed { json!(argstub(d)) } else { content };
        assert_eq!(sent["content"], want, "{row}");
        assert_eq!(sent["path"], "a.txt", "{row}");
    }
}

/// T-CB-03 (CB2, CB4): `edit_file`'s two strings are judged one by one, each stub the call's display.
#[test]
fn t03_edit_strings_one_by_one() {
    let d = "edited src/a.txt (+20 −1 lines)";
    let want = |n: usize| {
        if n > 1500 {
            json!(argstub(d))
        } else {
            json!(big(n))
        }
    };
    for (old, new) in [(100, 2000), (2000, 100), (2000, 2000), (1500, 1500)] {
        let args = json!({ "path": "src/a.txt", "oldString": big(old), "newString": big(new) });
        let sent = sent_args("edit_file", &args, Some(d));
        assert_eq!(sent["oldString"], want(old), "{old} {new}");
        assert_eq!(sent["newString"], want(new), "{old} {new}");
        assert_eq!(sent["path"], "src/a.txt");
    }
}

/// T-CB-04 (CB2, CB4, H4): a long `run_shell.command` becomes CMDSTUB, never ARGSTUB; its other arguments stay.
#[test]
fn t04_command_stub() {
    let d = "ran cat > out.txt <<'EOF' (exit 0, 0.4 s)";
    let heredoc = format!("cat > out.txt <<'EOF'\n{}\nEOF", big(3000));
    for (row, command, stubbed) in [
        ("heredoc", heredoc, true),
        ("1500", "x".repeat(1500), false),
        ("1501", "x".repeat(1501), true),
    ] {
        let args =
            json!({ "command": command.clone(), "description": "a check", "timeoutSeconds": 30 });
        let sent = sent_args("run_shell", &args, Some(d));
        if stubbed {
            assert_eq!(sent["command"], json!(cmdstub(d)), "{row}");
            assert!(cmdstub(d).len() <= 1500, "{row}: the stub stays short");
        } else {
            assert_eq!(sent["command"], json!(command), "{row}");
        }
        assert_eq!(sent["description"], "a check", "{row}");
        assert_eq!(sent["timeoutSeconds"], 30, "{row}");
    }
}

/// T-CB-05 (CB2, CB-A3, CN2): DIFF against FULL is exactly the two long values; signatures, ids, names, other arguments and part order are as FULL sends them; long paths and patterns are never stubbed.
#[test]
fn t05_rest_of_a_call_byte_for_byte() {
    let mut c = Chat::default();
    c.user("t1", "one");
    let calls = [
        (
            "write_file",
            json!({ "path": "a.txt", "content": big(3000) }),
        ),
        ("read_file", json!({ "path": "a.txt" })),
        (
            "edit_file",
            json!({ "path": "b.txt", "oldString": big(2000), "newString": big(10) }),
        ),
        (
            "write_file",
            json!({ "path": "p".repeat(2000), "content": "short" }),
        ),
        ("search", json!({ "pattern": "q".repeat(3000) })),
        ("read_file", json!({ "path": "r".repeat(2000) })),
    ];
    let ids = c.turn(Some("Writing."), &calls);
    for (id, (name, _)) in ids.iter().zip(&calls) {
        c.ok(id, name, "ok", &format!("{name} done"));
    }
    c.finish("t1", "\"a.txt\", \"b.txt\"");
    let s2 = c.user("t2", "two");
    let sent = c.contents(s2);
    let full = c.full();
    let changes = diff(&full, &sent);
    let paths: Vec<&str> = changes.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(
        paths[0].ends_with("parts[1].functionCall.args.content"),
        "{paths:?}"
    );
    assert!(
        paths[1].ends_with("parts[3].functionCall.args.oldString"),
        "{paths:?}"
    );
    let model = sent
        .iter()
        .find(|m| m["parts"][0]["text"] == "Writing.")
        .expect("T1's model content");
    assert_eq!(model["parts"].as_array().map(Vec::len), Some(7));
    assert_eq!(model["parts"][1]["thoughtSignature"], json!(sig()));
    assert_eq!(model["parts"][1]["functionCall"]["id"], "G1");
}

/// T-CB-06 (CB3, CB4, H2): a result is judged by its `functionResponse` as sent; over 500 it keeps its id, name and outcome with RESSTUB as its text.
#[test]
fn t06_result_threshold() {
    let d = "read a.txt (40 lines)";
    for (target, stubbed) in [(1500, false), (1501, true)] {
        let copy = json!({ "type": "ok", "output": sized("read_file", "output", target) });
        let (sent, full) = sent_response("read_file", &copy, Some(d));
        assert_eq!(json_len(&full), target, "the frame is as sent");
        let want = if stubbed {
            json!({ "id": "G1", "name": "read_file", "response": { "output": resstub(d) } })
        } else {
            full
        };
        assert_eq!(sent, want, "a {target}");
    }
    let r = "ran CMD (exit 1, 0.4 s)";
    for (row, copy) in [
        ("b", json!({ "type": "ok", "output": big(5000) })),
        ("c", json!({ "type": "error", "message": big(5000) })),
    ] {
        let (sent, _) = sent_response("run_shell", &copy, Some(r));
        let key = if row == "b" { "output" } else { "error" };
        assert_eq!(sent["response"], json!({ key: resstub(r) }), "{row}");
        assert_eq!(sent["id"], "G1", "{row}");
        assert_eq!(sent["name"], "run_shell", "{row}");
    }
    for name in ["search", "list", "edit_file"] {
        let copy = json!({ "type": "ok", "output": big(2000) });
        let (sent, _) = sent_response(name, &copy, Some("long"));
        assert_eq!(
            sent["response"]["output"],
            json!(resstub("long")),
            "d {name}"
        );
    }
    for text in [
        "denied: the rules refuse this",
        "not run: the task was being finished",
    ] {
        let copy = json!({ "type": "error", "message": text });
        let (sent, full) = sent_response("write_file", &copy, Some("w"));
        assert_eq!(sent, full, "e: {text}");
    }
}

/// T-CB-07 (CB4): the stub texts, the tool's name when no display is stored, displays embedded as stored.
#[test]
fn t07_stub_wording() {
    assert_eq!(SHORTENED_PREFIX, PFX);
    assert_eq!(
        argument_stub("write_file", "wrote src/ui-html.js (961 lines)"),
        "[shortened by svapna: wrote src/ui-html.js (961 lines), from an earlier task. Read the file if you need its current text.]"
    );
    assert_eq!(
        argument_stub("run_shell", "ran npm test (exit 1, 3.8 s)"),
        "[shortened by svapna: a long command from an earlier task, ran npm test (exit 1, 3.8 s).]"
    );
    assert_eq!(
        result_stub("ran npm test (exit 1, 3.8 s)"),
        "[shortened by svapna: ran npm test (exit 1, 3.8 s), from an earlier task. Run or read it again if you need it.]"
    );
    let args = json!({ "path": "a.txt", "content": big(3000) });
    assert_eq!(
        sent_args("write_file", &args, None)["content"],
        "[shortened by svapna: write_file, from an earlier task. Read the file if you need its current text.]",
        "b: no display"
    );
    let copy = json!({ "type": "ok", "output": big(5000) });
    let (sent, _) = sent_response("run_shell", &copy, None);
    assert_eq!(
        sent["response"]["output"],
        "[shortened by svapna: run_shell, from an earlier task. Run or read it again if you need it.]",
        "b: no display"
    );
    let odd = "wrote \"q\\uote\"\nünï 日本.txt (2 lines)";
    let sent = sent_args("write_file", &args, Some(odd));
    assert_eq!(sent["content"], json!(argstub(odd)), "c");
    let text = serde_json::to_string(&sent).expect("json");
    assert_eq!(serde_json::from_str::<Value>(&text).expect("valid"), sent);
    assert!(!text.contains(&big(3000)), "no byte of the value");
}

/// T-CB-08 (CB5, CN2): user text, model text, re-asks, harness notes and the whole `finish_task` call and result are never shortened; a long write in the finishing turn is.
#[test]
fn t08_never_shortened() {
    for close in ["fin", "markDone", "discard"] {
        let mut c = Chat::default();
        c.user("t1", &big(4000));
        let ids = c.turn(Some(big(4000).as_str()), &[("list", json!({}))]);
        c.ok(&ids[0], "list", "ok", "list . (1 entries)");
        c.push(json!({ "type": "layer1Reask", "attempt": 1, "error": big(3000) }));
        c.note("t1", Some("reminder"), &big(3000));
        c.note("t1", None, &big(3000));
        let write = (
            "write_file",
            json!({ "path": "a.txt", "content": big(3000) }),
        );
        let summary = "s".repeat(2000);
        if close == "fin" {
            let fin = ("finish_task", json!({ "summary": summary }));
            let ids = c.turn(None, &[write, fin]);
            c.ok(&ids[0], "write_file", "ok", "wrote a.txt (38 lines)");
            c.closed_by_agent("t1", &ids[1], "\"a.txt\"");
        } else {
            let ids = c.turn(None, &[write]);
            c.ok(&ids[0], "write_file", "ok", "wrote a.txt (38 lines)");
            let (state, kind, text) = if close == "markDone" {
                ("finished", "closed", CLOSED_NOTE)
            } else {
                ("discarded", "discarded", DISCARDED_NOTE)
            };
            c.state("t1", state);
            c.note("t1", Some(kind), text);
        }
        let s2 = c.user("t2", "two");
        let sent = c.contents(s2);
        let changes = diff(&c.full(), &sent);
        assert_eq!(changes.len(), 1, "{close}: only the write's content");
        assert!(
            changes[0].path.ends_with(".functionCall.args.content"),
            "{close}"
        );
        assert_eq!(changes[0].new, json!(argstub("wrote a.txt (38 lines)")));
    }
}

/// T-CB-11, 14 (CB6, H1): T2's first request is T1's last request shortened, then T1's finishing turn (its long content stubbed though never sent in full), its results, the handoff note and the message.
#[test]
fn t11_t14_across_the_boundary() {
    let mut c = Chat::default();
    let s1 = c.user("t1", "one");
    let ids = c.turn(
        None,
        &[
            (
                "write_file",
                json!({ "path": "a.txt", "content": big(3000) }),
            ),
            ("run_shell", json!({ "command": "printf" })),
        ],
    );
    c.ok(&ids[0], "write_file", "ok", "wrote a.txt (38 lines)");
    c.ok(
        &ids[1],
        "run_shell",
        &big(5000),
        "ran printf (exit 0, 0.1 s)",
    );
    let n = c.contents(s1);
    let ids = c.turn(
        None,
        &[
            (
                "write_file",
                json!({ "path": "b.txt", "content": big(3000) }),
            ),
            ("run_shell", json!({ "command": "exit 0" })),
            ("finish_task", json!({ "summary": "t1" })),
        ],
    );
    c.ok(&ids[0], "write_file", "ok", "wrote b.txt (38 lines)");
    c.ok(&ids[1], "run_shell", "", "ran exit 0 (exit 0, 0.1 s)");
    c.closed_by_agent("t1", &ids[2], "\"a.txt\", \"b.txt\"");
    let s2 = c.user("t2", "two");
    let next = c.contents(s2);
    assert_eq!(next.len(), n.len() + 4, "turn, results, note, message");
    let changes = diff(&n, &next[..n.len()]);
    let news: Vec<Value> = changes.iter().map(|x| x.new.clone()).collect();
    assert_eq!(
        news,
        [
            json!(argstub("wrote a.txt (38 lines)")),
            json!(resstub("ran printf (exit 0, 0.1 s)"))
        ],
        "C3+: SHORT(n)"
    );
    assert_eq!(
        call_args(&next, "G3")["content"],
        json!(argstub("wrote b.txt (38 lines)")),
        "H1, T-CB-14"
    );
    assert_eq!(
        response(&next, "G4")["response"]["output"],
        "",
        "short result in full"
    );
    assert_eq!(
        next[n.len() + 2]["parts"][0]["text"],
        json!(handoff("\"a.txt\", \"b.txt\""))
    );
    assert_eq!(next[n.len() + 3]["parts"][0]["text"], "two");
}

/// T-CB-12 (CB6): T1's entries are the same in every request of T2 and T3; T3's first request changes only T2's entries, which T3's later requests send the same way.
#[test]
fn t12_older_tasks_stay_identical() {
    let mut c = Chat::default();
    c.user("t1", "one");
    let w = c.turn(
        None,
        &[(
            "write_file",
            json!({ "path": "a.txt", "content": big(3000) }),
        )],
    );
    c.ok(&w[0], "write_file", "ok", "wrote a.txt (38 lines)");
    c.finish("t1", "\"a.txt\"");
    let s2 = c.user("t2", "two");
    let t1_len = c.contents(s2).len() - 1;
    let w = c.turn(
        None,
        &[
            (
                "write_file",
                json!({ "path": "b.txt", "content": big(3000) }),
            ),
            ("run_shell", json!({ "command": "printf" })),
        ],
    );
    c.ok(&w[0], "write_file", "ok", "wrote b.txt (38 lines)");
    c.ok(&w[1], "run_shell", &big(5000), "ran printf (exit 0, 0.1 s)");
    let t2_last = c.contents(s2);
    c.finish("t2", "\"b.txt\"");
    let s3 = c.user("t3", "three");
    let t3_first = c.contents(s3);
    assert_eq!(t3_first[..t1_len], t2_last[..t1_len], "T1's entries");
    let changes = diff(&t2_last, &t3_first[..t2_last.len()]);
    assert_eq!(changes.len(), 2, "T2's content and result");
    assert!(
        changes
            .iter()
            .all(|x| x.new.as_str().is_some_and(|s| s.starts_with(PFX)))
    );
    let w = c.turn(
        None,
        &[(
            "write_file",
            json!({ "path": "c.txt", "content": big(3000) }),
        )],
    );
    c.ok(&w[0], "write_file", "ok", "wrote c.txt (38 lines)");
    let t3_later = c.contents(s3);
    assert_eq!(t3_later[..t3_first.len()], t3_first[..], "C3 within T3");
}

/// T-CB-15 a, b, e (CB7): a task that stays open across a wait, a Stop or a quota stop and a new message is never shortened.
#[test]
fn t15_open_task_never_shortened() {
    for end in ["waiting", "userStopped", "quotaExhausted"] {
        let mut c = Chat::default();
        let s1 = c.user("t1", "one");
        let w = c.turn(
            None,
            &[
                (
                    "write_file",
                    json!({ "path": "a.txt", "content": big(3000) }),
                ),
                ("run_shell", json!({ "command": "printf" })),
            ],
        );
        c.ok(&w[0], "write_file", "ok", "wrote a.txt (38 lines)");
        c.ok(&w[1], "run_shell", &big(5000), "ran printf (exit 0, 0.1 s)");
        if end == "waiting" {
            c.turn(Some("done?"), &[]);
            c.state("t1", "waiting");
        } else {
            c.push(json!({ "type": "error", "kind": end, "message": "stopped" }));
            c.push(
                json!({ "type": "taskState", "taskId": "t1", "state": "stopped", "reason": end }),
            );
        }
        c.user("t1", "go on");
        let sent = c.contents(s1);
        assert!(!has_stub(&sent), "{end}");
        assert_eq!(sent, c.full(), "{end}");
    }
}
