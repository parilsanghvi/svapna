//! Cached tokens and prefix stability (P1.5-A7, C1 to C3, W5, W20): T-P1.5-63 to 65, 68, 69.

use serde_json::{Value, json};

use crate::h::*;

/// A one-text answer whose final chunk carries `usage`.
fn answer_with(usage: &Value) -> Reply {
    let mut fin = chunk(&[], Some("STOP"));
    fin["usageMetadata"] = usage.clone();
    Reply::sse(&[chunk(&[text("ok")], None), fin])
}

/// T-P1.5-63, 64: `cachedContentTokenCount` maps to `cachedInputTokens` (0 absent, null without usage, merged per field, V8) in meter, log and totals.
#[tokio::test]
async fn t63_t64_cached_tokens() {
    let f = F0::new("p15t63");
    let d = start("p15t63", &Opts::default());
    d.tt.push(answer_with(&json!({
        "promptTokenCount": 100, "toolUsePromptTokenCount": 4, "cachedContentTokenCount": 60,
        "candidatesTokenCount": 5, "totalTokenCount": 109
    })));
    d.tt.push(answer_with(
        &json!({ "promptTokenCount": 10, "candidatesTokenCount": 5, "totalTokenCount": 15 }),
    ));
    let mut cut = Reply::sse(&[chunk(&[text("a")], None)]);
    cut.steps.push(Step::Fail);
    d.tt.push(cut);
    let mut early = chunk(&[text("e")], None);
    early["usageMetadata"] = json!({ "promptTokenCount": 30, "cachedContentTokenCount": 7 });
    let mut fin = chunk(&[], Some("STOP"));
    fin["usageMetadata"] =
        json!({ "promptTokenCount": 30, "candidatesTokenCount": 2, "totalTokenCount": 32 });
    d.tt.push(Reply::sse(&[early, fin]));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    for m in ["one", "two", "three", "four"] {
        let _ = d.run(&mut c, &chat, m).await;
        settle(&d, &chat).await;
    }
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 4, "{rows:#?}");
    let cached: Vec<Value> = rows
        .iter()
        .map(|r| r["cachedInputTokens"].clone())
        .collect();
    assert_eq!(
        cached,
        [json!(60), json!(0), Value::Null, json!(7)],
        "C1, V8"
    );
    assert_eq!(
        rows[0]["inputTokens"], 104,
        "C1: a part of inputTokens, not added"
    );
    for r in &rows {
        assert_eq!(r["v"], 1, "C2: rows stay v 1");
    }
    let logs: Vec<Value> = d
        .log(&chat)
        .into_iter()
        .filter(|l| l["type"] == "modelCall")
        .map(|l| l["usage"]["cachedInputTokens"].clone())
        .collect();
    assert_eq!(logs, cached, "C2: the log record");
    let totals = |d: &D| -> Value {
        let t: Value = serde_json::from_str(
            &std::fs::read_to_string(d.home().join("usage").join("gemini.json")).expect("totals"),
        )
        .expect("json");
        assert_eq!(t["v"], 1, "W20");
        t["days"]
            .as_object()
            .expect("days")
            .values()
            .next()
            .expect("day")["wake"]
            .clone()
    };
    assert_eq!(totals(&d)["cachedInputTokens"], 67, "C2, W20: null as 0");
    let d = {
        let (home, tt, keys, key) = stop(d).await;
        std::fs::remove_file(home.path.join("usage").join("gemini.json")).expect("remove totals");
        start_on(home, tt, keys, key, &Opts::default())
    };
    let mut c = d.client().await;
    d.tt.push(answer_with(&json!({ "promptTokenCount": 10, "cachedContentTokenCount": 3, "candidatesTokenCount": 1, "totalTokenCount": 11 })));
    let _ = d.run(&mut c, &chat, "five").await;
    settle(&d, &chat).await;
    assert_eq!(
        totals(&d)["cachedInputTokens"],
        70,
        "U3: rebuilt from the rows"
    );
}

/// T-P1.5-65: pre-P1.5 meter rows read as null and total as 0; new rows append to the same file (C2, W20).
#[tokio::test]
async fn t65_old_rows() {
    let f = F0::new("p15t65");
    let d = start("p15t65", &Opts::default());
    d.tt.push(say("a"));
    d.tt.push(say("b"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "one").await;
    let _ = d.run(&mut c, &chat, "two").await;
    settle(&d, &chat).await;
    let (home, tt, keys, key) = stop(d).await;
    let meter = home.path.join("usage").join("meter");
    for e in std::fs::read_dir(&meter)
        .expect("meter")
        .filter_map(Result::ok)
    {
        let rows: Vec<Value> = jsonl(&e.path())
            .into_iter()
            .map(|mut r| {
                r.as_object_mut().expect("row").remove("cachedInputTokens");
                r
            })
            .collect();
        let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
        std::fs::write(e.path(), text).expect("write");
    }
    let totals_path = home.path.join("usage").join("gemini.json");
    let mut t: Value =
        serde_json::from_str(&std::fs::read_to_string(&totals_path).expect("t")).expect("j");
    for day in t["days"].as_object_mut().expect("days").values_mut() {
        for role in day.as_object_mut().expect("roles").values_mut() {
            role.as_object_mut()
                .expect("role")
                .remove("cachedInputTokens");
        }
    }
    std::fs::write(&totals_path, t.to_string()).expect("write totals");
    let d = start_on(home, tt, keys, key, &Opts::default());
    let mut c = d.client().await;
    d.tt.push(say("c"));
    let _ = d.run(&mut c, &chat, "three").await;
    settle(&d, &chat).await;
    let rows = meter_of(&d, &chat);
    assert_eq!(rows.len(), 3);
    let t: Value =
        serde_json::from_str(&std::fs::read_to_string(&totals_path).expect("t")).expect("j");
    let wake = &t["days"]
        .as_object()
        .expect("days")
        .values()
        .next()
        .expect("day")["wake"];
    assert_eq!(wake["calls"], 3, "{t}");
    assert_eq!(
        wake["cachedInputTokens"], 0,
        "W20: a missing field reads 0: {t}"
    );
    let (home, tt, keys, key) = stop(d).await;
    std::fs::remove_file(&totals_path).expect("rm");
    let d = start_on(home, tt, keys, key, &Opts::default());
    let mut c = d.client().await;
    d.tt.push(say("d"));
    let _ = d.run(&mut c, &chat, "four").await;
    settle(&d, &chat).await;
    let t: Value =
        serde_json::from_str(&std::fs::read_to_string(&totals_path).expect("t")).expect("j");
    let wake = &t["days"]
        .as_object()
        .expect("days")
        .values()
        .next()
        .expect("day")["wake"];
    assert_eq!(wake["calls"], 4, "rebuilt with the old rows: {t}");
    assert_eq!(wake["cachedInputTokens"], 0);
}

/// Whether `v` holds an object key `key` at any depth.
fn holds_key(v: &Value, key: &str) -> bool {
    match v {
        Value::Object(m) => m.contains_key(key) || m.values().any(|x| holds_key(x, key)),
        Value::Array(a) => a.iter().any(|x| holds_key(x, key)),
        _ => false,
    }
}

/// T-P1.5-68: C3 across tool turns, a layer 1 re-ask and a malformed turn with no part (W5: the note is a new content); T-GV-14, 15: `store: false` on every request, never stored or sent as an event.
#[tokio::test]
async fn t68_c3_tool_turns_and_reasks() {
    let f = F0::new("p15t68");
    let d = start("p15t68", &Opts::default());
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(turn(&[call("no_such_tool", &json!({}))], "STOP"));
    d.tt.push(turn(
        &[call("read_file", &json!({ "path": "README.md" }))],
        "STOP",
    ));
    d.tt.push(Reply::fixture("synthetic-finish-malformed-function-call"));
    d.tt.push(say("done"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    grammar(&ev);
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 5, "{:#?}", d.messages(&chat));
    c3_all(&reqs, "t68");
    for m in d.messages(&chat) {
        assert!(!holds_key(&m, "store"), "GS1: store persisted: {m}");
    }
    for (seq, e) in &ev {
        assert!(!holds_key(e, "store"), "GS1: store in event {seq}: {e}");
    }
    let last = reqs[4]["contents"].as_array().expect("contents");
    let roles: Vec<&str> = last
        .iter()
        .map(|x| x["role"].as_str().unwrap_or_default())
        .collect();
    assert!(
        roles.windows(2).any(|w| w == ["user", "user"]),
        "W5: the note after the empty turn is its own content: {roles:?}"
    );
    d.check_all(&chat, &ev);
}

/// T-P1.5-69: C3 across a provider error and continue.
#[tokio::test]
async fn t69_c3_error_and_continue() {
    let f = F0::new("p15t69");
    let d = start("p15t69", &Opts::default());
    d.tt.push(turn(&[call("list", &json!({}))], "STOP"));
    d.tt.push(Reply::fixture("synthetic-429-per-day"));
    d.tt.push(say("again"));
    let mut c = d.client().await;
    let chat = d.create(&mut c, &f.repo).await;
    let _ = d.run(&mut c, &chat, "go").await;
    let _ = d.run(&mut c, &chat, "continue").await;
    let reqs = bodies(&d);
    assert_eq!(reqs.len(), 3);
    c3_all(&reqs, "t69");
}
