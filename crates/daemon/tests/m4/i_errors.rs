//! Refusals, secrets and the log (ER, SL, LG): T-M4-136, 137, 160, 163, 164.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_agent::shell::{AgentJob, HeldKeys, RunRequest, Shell, Timeout, redaction_values};
use svapna_memory::Kind;
use svapna_protocol::Secret;

use crate::build::Files;
use crate::client::C;
use crate::fixtures::*;
use crate::h::snap;
use crate::nodes::PA;
use crate::q_counts::{chat_no, opened_as, put_chat};
use crate::support::{encodings, holds};
use crate::w::{Keys, Logged, Moved, Opts, W, alone, look_after};

/// T-M4-136: memory and a command are kept clear of the same values, under the same names.
#[test]
fn t136_the_same_list_as_a_commands() {
    let long = secret();
    let forty = format!("{long}{}", &long[..16]);
    let env = [
        ("API_KEY", "7chars!".to_owned()),
        ("my_token", "8chars!!".to_owned()),
        ("DB_PASSWORD", forty.clone()),
        ("TOKENS", "not-a-secret-name-1".to_owned()),
        ("OTHER_TOKEN", String::new()),
    ];
    let set: Vec<(&str, &str)> = env
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    if !alone("i_errors::t136_the_same_list_as_a_commands", &set) {
        return;
    }
    let held = ["held-key-one-1234", "held-key-two-5678"].map(|key| Secret::new(key.to_owned()));
    let list = redaction_values(&held);
    let lab = crate::h::Lab::empty("same-list");
    let mut values: Vec<String> = env.iter().map(|(_, value)| value.clone()).collect();
    values.retain(|value| !value.is_empty());
    values.extend([
        "held-key-one-1234".to_owned(),
        "held-key-two-5678".to_owned(),
    ]);
    let command: Vec<String> = values
        .iter()
        .map(|value| format!("echo '{value}'"))
        .collect();
    let ran = svapna_agent::shell::run(&RunRequest {
        command: &command.join("; "),
        shell: &Shell::detect(),
        workspace: &lab.dir,
        start_folder: "",
        timeout: Timeout {
            requested_seconds: Some(30),
            default_seconds: 30,
            max_seconds: 60,
        },
        held_keys: HeldKeys::Known(&held),
        agent_job: &AgentJob::new().expect("a job"),
        stop: &|| false,
        git_login_off: false,
        also_hidden: &[],
    });
    assert!(ran.ok, "{}", ran.model_text);
    let mut names = BTreeSet::new();
    for value in &values {
        let of_memory = list.iter().find(|(_, known)| known == value);
        let shown = ran.model_text.contains(value.as_str());
        assert_eq!(of_memory.is_none(), shown, "{value}: {}", ran.model_text);
        if let Some((name, _)) = of_memory {
            assert!(
                ran.model_text.contains(&format!("[redacted:{name}]")),
                "{name}"
            );
            names.insert(name.clone());
        }
    }
    assert!(
        names.contains("my_token") && names.contains("DB_PASSWORD"),
        "{names:?}"
    );
    assert!(
        !names.contains("TOKENS") && !names.contains("API_KEY"),
        "{names:?}"
    );
    assert!(names.contains("svapna key"), "{names:?}");
}

/// T-M4-137: a secret that lies in memory or in an outside change is in no error, status, notification or log line.
#[tokio::test(flavor = "multi_thread")]
async fn t137_no_secret_leaves() {
    let value = secret();
    if !alone(
        "i_errors::t137_no_secret_leaves",
        &[("GITHUB_TOKEN", &value)],
    ) {
        return;
    }
    let log = Logged::start();
    let keys = Keys::default();
    let opts = Opts {
        keys,
        ..Opts::default()
    };
    let at = format!("PA/nodes/{A4}");
    let tree = mv().with(|t| t.edit(&at, |n| n.body = format!("stored {value}\n")));
    let w = W::on(trusted("sweep", &tree), &opts).await;
    let mut a = w.client().await;
    let node = a.ok("node", with_id(project(PA), A4)).await;
    assert_eq!(
        node["node"]["body"],
        json!(format!("stored {value}\n")),
        "as stored"
    );
    let new = tree.with(|t| {
        t.edit(&at, |n| n.title = format!("title {value}"));
        t.add(
            "PA/nodes/x1x2x3x4",
            m(&value, Kind::ProjectPointer, Vec::new()),
        );
    });
    let mut changes = between(&tree, &new);
    changes.push(put_raw(&format!("{value}/{value}.md"), b"x\n"));
    changes.push(put_raw(
        &path("PA/nodes/y1y2y3y4"),
        value.repeat(3_000).as_bytes(),
    ));
    let live = outside_with(w.lab(), w.head(), changes);
    let change = a.ok("outsideChange", json!({})).await;
    for file in change["files"].as_array().expect("files") {
        assert!(!file.to_string().contains(&value), "{file}");
    }
    let shown = json!({ "kind": "at", "commit": live.to_string() });
    let last = w.head().to_string();
    let file = |of: &str| json!({ "live": shown, "last": last, "path": of });
    let mut wrong = Vec::new();
    for (method, params) in [
        ("graph", json!({ "scope": { "kind": value } })),
        (
            "graph",
            json!({ "scope": { "kind": "project", "projectId": value } }),
        ),
        ("node", with_id(project(PA), &value)),
        ("node", json!({ "scope": value, "id": { "x": value } })),
        ("version", {
            let mut params = with_id(project(PA), A4);
            params["commit"] = json!(value);
            params
        }),
        ("outsideChange", json!({ "after": [value] })),
        ("outsideFile", file(&value)),
        ("outsideFile", file(&format!("{value}/{value}.md"))),
        ("outsideFile", file(&path("PA/nodes/y1y2y3y4"))),
        ("outsideFile", json!({ "live": value, "path": value })),
    ] {
        let got = a.call(&format!("memory.{method}"), params).await;
        assert!(got.get("error").is_some(), "{got}");
        wrong.push(got);
    }
    let errors = wrong.iter().map(Value::to_string);
    let told = a.statuses().into_iter().map(|status| status.to_string());
    let status = a.ok("getStatus", json!({})).await.to_string();
    for text in errors.chain(told).chain([status, log.text()]) {
        assert!(!holds(text.as_bytes(), &value), "{text}");
    }
    assert!(encodings(&value).len() > 1);
    assert!(!log.text().contains("GITHUB_TOKEN"), "a name from the list");
    assert!(!log.lines("memory method").is_empty(), "the log was read");
    assert!(w.tt.model_requests().is_empty());
    w.stop().await;
}

/// Each PR1 and PR3 method once with an answer and once refused.
async fn both_ways(a: &mut C, w: &W) -> Vec<(String, String)> {
    let mut want = Vec::new();
    let live = json!({ "kind": "at", "commit": w.live() });
    let last = w.head().to_string();
    let node = |id: &str| with_id(project(PA), id);
    let version = |id: &str| {
        let mut params = node(id);
        params["commit"] = json!(last);
        params
    };
    let file = |of: &str| json!({ "live": live, "last": last, "path": of });
    let mut not_its_own = node(A4);
    not_its_own["commit"] = live["commit"].clone();
    for (method, params, outcome) in [
        ("getStatus", json!({}), "ok"),
        ("getStatus", json!(["NODE-TEXT"]), "invalidParams"),
        ("scopes", json!({}), "ok"),
        ("graph", project(PA), "ok"),
        ("graph", project("NODE-TEXT"), "unknownProject"),
        ("node", node(A4), "ok"),
        ("node", node(TS), "deletedMemory"),
        ("history", node(A4), "ok"),
        ("history", node("root"), "unknownMemory"),
        ("version", version(A4), "ok"),
        ("version", not_its_own, "unknownVersion"),
        ("deleted", project(PA), "ok"),
        ("deleted", node("NODE-TEXT"), "invalidParams"),
        ("outsideChange", json!({}), "ok"),
        ("outsideChange", json!({ "after": 7 }), "invalidParams"),
        ("outsideFile", file(&path(&format!("PA/nodes/{A2}"))), "ok"),
        ("outsideFile", file("NODE-TEXT"), "unknownPath"),
        ("counts", project(PA), "ok"),
        ("counts", project("NODE-TEXT"), "unknownProject"),
        ("chatNotices", json!({ "chatId": chat_no(0) }), "ok"),
        (
            "chatNotices",
            json!({ "chatId": chat_no(1) }),
            "unknownChat",
        ),
    ] {
        let got = a.call(&format!("memory.{method}"), params).await;
        assert_eq!(
            got.get("result").is_some(),
            outcome == "ok",
            "{method}: {got}"
        );
        want.push((format!("memory.{method}"), outcome.to_owned()));
    }
    want
}

/// T-M4-163, 164: a refusal's message is fixed; each method logs one line with nothing of memory in it, and writes no file.
#[tokio::test(flavor = "multi_thread")]
async fn t163_t164_messages_and_lines() {
    if !alone("i_errors::t163_t164_messages_and_lines", &[]) {
        return;
    }
    let log = Logged::start();
    let tree: Files = mv();
    let w = W::holding("log-lines", &tree).await;
    let new = tree.with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    w.outside(&tree, &new);
    let mut a = w.client().await;
    a.ok("getStatus", json!({})).await;
    let task = [opened_as("t-1", "held", None)];
    put_chat(&w.lab().home, &chat_no(0), PA, &task);
    let before = snap(&w.lab().home);
    let lines = log.lines("memory method").len();
    let want = both_ways(&mut a, &w).await;
    let after = log.lines("memory method").split_off(lines);
    assert_eq!(after.len(), want.len(), "{after:#?}");
    for (line, (method, outcome)) in after.iter().zip(&want) {
        for part in [
            format!("method=\"{method}\""),
            format!("outcome=\"{outcome}\""),
        ] {
            assert!(line.contains(&part), "{part}: {line}");
        }
        assert!(line.contains(" ms="), "{line}");
    }
    let messages: BTreeSet<String> = a
        .got()
        .iter()
        .filter_map(|got| got.line["error"]["message"].as_str().map(str::to_owned))
        .collect();
    let fixed = ["Invalid params", "Memory refused"].map(str::to_owned);
    assert_eq!(messages, fixed.into());
    let errors = a
        .got()
        .into_iter()
        .filter(|got| got.line.get("error").is_some());
    for got in errors {
        assert!(!got.line.to_string().contains("NODE-TEXT"), "{}", got.line);
    }
    let last = w.live();
    let words = [
        "NODE-TEXT",
        PA,
        A4,
        A2,
        TS,
        "Snapshot flag",
        "nodes/",
        "Small commits",
    ];
    for line in log.lines("memory") {
        for word in words {
            assert!(!line.contains(word), "{word}: {line}");
        }
    }
    let changed = |path: &String| !path.starts_with("memory.git") && !path.starts_with("daemon");
    let now = snap(&w.lab().home);
    let paths: BTreeSet<&String> = before
        .keys()
        .chain(now.keys())
        .filter(|p| changed(p))
        .collect();
    for path in paths {
        assert_eq!(before.get(path), now.get(path), "{path}");
    }
    assert_eq!(w.live(), last);
    w.stop().await;
}

/// T-M4-17, 164: a tidy logs one line.
#[tokio::test(flavor = "multi_thread")]
async fn t164_one_line_a_tidy() {
    if !alone("i_errors::t164_one_line_a_tidy", &[]) {
        return;
    }
    let log = Logged::start();
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let w = W::on(trusted("one-line", &mv()), &opts).await;
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    w.write(&mv(), &new, svapna_memory::Action::Pin);
    let before = log.text().lines().count();
    let look = std::time::Duration::from_mins(10);
    assert_eq!(look_after(&clock, &w.steps, look).await, "Tidied");
    let text = log.text();
    let since: Vec<&str> = text
        .lines()
        .skip(before)
        .filter(|line| line.contains("memory"))
        .collect();
    let infos = since
        .iter()
        .filter(|line| !line.contains("TRACE") && !line.contains("DEBUG"));
    assert_eq!(infos.count(), 1, "{since:#?}");
    w.stop().await;
}

/// T-M4-160: a file svapna can't get at while it reads is its own failure, said plainly, and the daemon goes on.
#[tokio::test(flavor = "multi_thread")]
async fn t160_svapnas_own_failures() {
    if !alone("i_errors::t160_svapnas_own_failures", &[]) {
        return;
    }
    let log = Logged::start();
    let lab = trusted("own-failure", &mv());
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let mut a = w.client().await;
    a.state("ok").await;
    let told = a.statuses();
    let good = a.ok("history", with_id(project(PA), A4)).await;
    let lines = log.text().lines().count();
    spy.on("fail", "rev-list", &json!(128));
    let got = a.call("memory.history", with_id(project(PA), A4)).await;
    assert_eq!(
        got["error"],
        json!({ "code": -32603, "message": "Internal error" })
    );
    spy.rule("fail", json!({}));
    let text = log.text();
    let since: Vec<&str> = text.lines().skip(lines).collect();
    let errors: Vec<&&str> = since.iter().filter(|line| line.contains("ERROR")).collect();
    assert_eq!(errors.len(), 1, "{since:#?}");
    assert!(errors[0].contains("kind=\"git\""), "{}", errors[0]);
    for word in ["NODE-TEXT", PA, A4, "nodes/", "the spy was told"] {
        assert!(!since.iter().any(|line| line.contains(word)), "{since:#?}");
    }
    assert_eq!(a.statuses(), told, "memory is as it was");
    assert_eq!(a.ok("history", with_id(project(PA), A4)).await, good);
    a.ok("getStatus", json!({})).await;
    let list = a.call("chat.list", json!({})).await;
    assert!(list.get("result").is_some(), "{list}");
    w.stop().await;
}
