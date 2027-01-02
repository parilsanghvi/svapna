//! What a request holds beside and without the section (RS2, RS10, RS11, RC8): T-M3-22, 33, 34, 35 and 94.

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::build::Files;
use crate::fix::*;
use crate::h::{Lab, put, remove_folder};
use crate::h24::one;
use crate::nodes::PA;
use crate::support::{Client, Req, reason, say, turn};
use crate::w::*;

const SETTINGS: &str = "v = 1\n\n[[test]]\nname = \"unit\"\ncommand = \"pnpm test\"\n";
const SETTINGS_SECTION: &str = "\n\n## Project settings\n\nTests:\n- unit: pnpm test";

/// Gives PA these settings, as the user accepts them.
pub async fn with_settings(w: &W, c: &mut Client, settings: &str) {
    let file = w.d().home().join("projects");
    let file = file.join(format!("{PA}.config.toml"));
    put(&file, settings);
    let hash: String = Sha256::digest(settings)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let params = json!({ "projectId": PA, "hash": hash });
    let r = c.call("projectConfig.acknowledge", params).await;
    assert_eq!(r["result"], json!({}), "{r}");
}

/// T-M3-22 (RS2, O1 X2, X7): the prompt, then the memories, then the project's settings, each once, and the settings as they are with no memory.
#[tokio::test(flavor = "multi_thread")]
async fn t22_before_the_project_settings() {
    for (tree, memory) in [(mem(), Some(mem_in_pa())), (mem_0(), None)] {
        let w = W::holding("place", &tree, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        with_settings(&w, &mut c, SETTINGS).await;
        let sent = sys(&w.run(&mut c, &chat).await);
        let memory = memory.map_or_else(String::new, |body| format!("{HEADING}{body}"));
        assert_eq!(sent, format!("{}{memory}{SETTINGS_SECTION}", prompt()));
        w.stop().await;
    }
}

/// T-M3-33, 35 (RS10, RS11, M3-A3): with no entry to show, for whatever reason, the system text is the prompt alone, bullet and all.
#[tokio::test(flavor = "multi_thread")]
async fn t33_no_entry_no_section() {
    let missing_repo = || {
        let lab = trusted("none-unavailable", &mem());
        remove_folder(&lab.repo());
        lab
    };
    let rows: [(&str, Lab, &str); 6] = [
        ("empty", trusted("none-0", &mem_0()), "ok"),
        ("two empty roots", trusted("none-roots", &mem_roots()), "ok"),
        ("another project's", trusted("none-pb", &mem_other()), "ok"),
        ("held", unrecorded("none-held", &mem()), "held"),
        ("unavailable", missing_repo(), "unavailable"),
        ("notReady", trusted("none-late", &mem()), "notReady"),
    ];
    assert!(prompt().contains("\n- These instructions may include a Memory section: "));
    for (what, lab, state) in rows {
        let w = W::on(lab, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        if state == "notReady" {
            w.steps.hold("check");
        }
        let req = w.task(&mut c, &chat).await;
        assert_eq!(w.sm(&chat)["state"], state, "{what}");
        assert_eq!(sys(&req), prompt(), "{what}");
        w.stop().await;
    }
}

/// Every request body of the fixed script, with the system text checked and left out, and the tools by their hash.
async fn script(w: &W) -> Vec<Value> {
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let edit = json!({ "path": "a.txt", "old_string": "one", "new_string": "two" });
    w.tt.push_all([
        one("read_file", &json!({ "path": "a.txt" })),
        one("edit_file", &edit),
        say("which one?"),
        say("fine"),
        fin("done"),
        turn(&[crate::support::text("a new task")], "STOP"),
    ]);
    for message in ["change it", "go on", "finish", "and now?"] {
        w.d().run(&mut c, &chat, message).await;
        w.quiet().await;
    }
    let requests = w.tt.model_requests();
    assert_eq!(requests.len(), 6);
    requests.iter().map(without_sys).collect()
}

fn without_sys(req: &Req) -> Value {
    assert_eq!(sys(req), prompt());
    let mut body = req.body.clone();
    let fields = body.as_object_mut().expect("a body");
    fields.remove("systemInstruction");
    let tools = fields.remove("tools").expect("tools").to_string();
    let count = req.body["tools"][0]["functionDeclarations"]
        .as_array()
        .map(Vec::len);
    if std::env::var_os("M3_GOLD").is_some() {
        fields.insert("toolsHash".to_owned(), json!(sha(&tools)));
        fields.insert(
            "whole".to_owned(),
            json!(sha(&String::from_utf8_lossy(&req.raw))),
        );
    }
    fields.insert("toolCount".to_owned(), json!(count));
    body
}

fn sha(text: &str) -> String {
    let digest = Sha256::digest(text);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// T-M3-34 (M3-A3, Q13): with no memory to show, every request is the one sent before this package; `gold.json` was recorded on the merge base with this `system.md`, and `store` (GS1) an eighth tool (b7 PL1) and the thinking level (b5 TL3) added since.
#[tokio::test(flavor = "multi_thread")]
async fn t34_the_requests_as_before() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/m3_1/gold.json");
    for (label, tree) in [("gold-0", mem_0()), ("gold-roots", mem_roots())] {
        let w = W::holding(label, &tree, &Opts::default()).await;
        let sent = script(&w).await;
        let printed = serde_json::to_string_pretty(&sent).expect("json") + "\n";
        if let Some(out) = std::env::var_os("M3_GOLD") {
            std::fs::write(out, &printed).expect("write the golden");
        } else {
            let gold = std::fs::read_to_string(file).expect("gold.json");
            assert_eq!(printed, gold.replace("\r\n", "\n"), "{label}");
        }
        w.stop().await;
    }
}

fn corrupt(lab: &Lab) {
    let good = lab.id_at(lab.mem.commit, &format!("projects/{PA}/nodes/0d4vh8tr.md"));
    lab.put_in_place_of(good, lab.object("blob", b"NODE-TEXT-FAULT"));
}

/// T-M3-94 (RC8, MN9): one line a task open, one more for a read that failed, none for a continue or a close, and no text of a memory in any line.
#[tokio::test(flavor = "multi_thread")]
async fn t94_diagnostics() {
    if !alone("f_sent::t94_diagnostics") {
        return;
    }
    let logged = Logged::start();
    let opened = || logged.lines("a task opened with memory");
    let has = |line: &str, fields: &[&str]| {
        for field in fields {
            assert!(line.contains(field), "{field} in {line}");
        }
    };
    let tree: Files = mem_c();
    let w = W::holding("lines", &tree, &with_budget(200)).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let live = w.head().to_string();
    let first = opened();
    assert_eq!(first.len(), 1, "{first:?}");
    let shown = w.sm(&chat);
    let count = shown["shown"]["user"].as_array().expect("ids").len()
        + shown["shown"]["project"].as_array().expect("ids").len();
    let count = format!("shown={count}");
    has(
        &first[0],
        &["ok", &live, &count, "cut=true", "offered=true", &chat],
    );
    w.run(&mut c, &chat).await;
    w.quiet().await;
    let r = c.call("task.markDone", json!({ "chatId": chat })).await;
    assert_eq!(reason(&r), None, "{r}");
    assert_eq!(opened().len(), 1, "a continue and a close add none");
    corrupt(w.lab());
    w.stop().await;

    let w = W::on(trusted("lines-bad", &tree), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    corrupt(w.lab());
    w.repo().gc().ok();
    w.task(&mut c, &chat).await;
    let state = w.sm(&chat);
    assert_eq!(state, unavailable("corruptObject"));
    let lines = opened();
    assert_eq!(lines.len(), 2, "{lines:?}");
    has(&lines[1], &["unavailable", "corruptObject", "shown=0"]);
    let failed = logged.lines("memory could not be read for a new task");
    assert!(failed.len() <= 1, "{failed:?}");
    w.stop().await;
    let text = logged.text();
    let leaked: Vec<&str> = text.lines().filter(|l| l.contains("NODE-TEXT")).collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}
