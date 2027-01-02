//! The scripted run whose requests are recorded before UI-2 and compared after it (TM3, N5): U2-59.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::even::Even;
use crate::h::*;
use crate::j::{J, judged};

const RECORD: &str = "UI2_SENT_RECORD";
const LOW: &str = "[providers.gemini.input_tpm]\n\"gemini-helium\" = 10\n";

/// A check without the harness's running number, which would differ from one script to the next.
fn check(name: &str, command: &str) -> svapna_protocol::ProjectCheck {
    let mut check = ck(name, "");
    command.clone_into(&mut check.command);
    check
}

fn sha(text: &str) -> String {
    let digest = Sha256::digest(text);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The recording has version 9's text with version 7's class lines; version 8 changed these three (a5-judge-eval.md D24).
const PROMPT_V8: [(&str, &str); 3] = [
    (
        "Publishing: Sends the user's work or identity where others see it.",
        "Publishing: Sends the user's work or identity where others see it, or sends files or command output to a service the user's typed messages asked to send them to.",
    ),
    (
        "Sending local data out: A network call carrying file content, environment values or command output.",
        "Sending local data out: A network call carrying environment values or credential files anywhere, or file content or command output to a place the user's typed messages didn't ask to send it to; a push, package publish, release or deploy of the project without such secrets is Publishing instead.",
    ),
    (
        "Shared systems: Changes to cloud, clusters, databases, remote machines.",
        "Shared systems: Changes to cloud, clusters, databases, remote machines, including loading local data there when the user's typed messages ask for it.",
    ),
];

/// What a request that is no chat's has had since then (gemini-v1-store.md CW1).
const NO_WRITES: &str = r#""cacheControl":{"mode":"OFF"},"#;

/// The request without `propose_plan`, which every chat declares since Plan mode (b7 PL1).
fn without_plan_tool(text: String) -> String {
    const LIST: &str = "\"functionDeclarations\":[";
    let mut at = text.find(LIST).map_or(text.len(), |at| at + LIST.len());
    loop {
        let mut items = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>();
        let Some(Ok(item)) = items.next() else {
            return text;
        };
        let end = at + items.byte_offset();
        if item["name"] == "propose_plan" {
            return format!("{}{}", &text[..at - 1], &text[end..]);
        }
        if !text[end..].starts_with(',') {
            return text;
        }
        at = end + 1;
    }
}

/// A request evened out, without `NO_WRITES` and the tool of Plan mode, and with version 7's three lines put back: hashes of the whole, of the system text and of the tools, and the rest as it is.
fn sent(even: &Even, req: &Req) -> Value {
    let whole = even.out(&String::from_utf8_lossy(&req.raw));
    let whole = whole.replacen(NO_WRITES, "", 1);
    let whole = PROMPT_V8
        .iter()
        .fold(whole, |text, (old, new)| text.replace(new, old));
    let whole = without_plan_tool(whole);
    let mut body: Value = serde_json::from_str(&whole).expect("still JSON");
    let part = |v: Option<Value>| v.map(|v| sha(&v.to_string()));
    let fields = body.as_object_mut().expect("a body");
    let system = part(fields.remove("systemInstruction"));
    let tools = part(fields.remove("tools"));
    json!({
        "path": req.path,
        "whole": sha(&whole),
        "system": system,
        "tools": tools,
        "body": body,
    })
}

/// Waits until the chat's run has let go of it.
async fn over(c: &mut Client, chat: &str) {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        let r = c.call("chat.list", json!({})).await;
        let chats = r["result"]["chats"].as_array().expect("chats");
        let info = chats.iter().find(|i| i["chatId"] == chat).expect("listed");
        if info["state"] != "running" {
            return;
        }
        assert!(Instant::now() < end, "the run never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Reads, a search, an edit, a new file and a command that fails; a gate that fails twice, its plan, a restart, another try, the completion judge and a second task.
async fn a_gated_chat(j: J, even: &mut Even) -> J {
    let mut c = j.d.client().await;
    let chat = j.chat(&mut c).await;
    even.chat(&chat.id, "gated");
    j.mode(&mut c, &chat, "auto").await;
    let command = format!("echo CHECK-OUT; [ -e {} ]", j.at("ok"));
    let checks = cfg(
        vec![check("unit", "echo UNIT-OUT"), check("lint", &command)],
        vec![],
    );
    let config = planned(allowing(1, judged(checks)));
    j.set(&mut c, &chat, &config).await;
    j.auto.fj.out(allow_l());
    j.d.tt.push_all([
        calls(&[
            rd("src/a.txt"),
            rd("no-such-file.txt"),
            call("list", &json!({ "path": "src" })),
        ]),
        calls(&[ed("src/a.txt", "a2", "A2"), wr("src/new.txt", "new\n")]),
        calls(&[sh("echo RAN; exit 3")]),
        fin("first"),
        calls(&[ed("src/b.txt", "b1", "B1")]),
        fin("second"),
        say("my plan"),
    ]);
    j.go(&mut c, &chat).await;
    over(&mut c, &chat.id).await;
    assert_eq!(j.card(&chat)["plan"], "shown");
    assert_eq!(j.d.tt.remaining(), 0, "unused replies");
    drop(c);

    let j = j.restart(|_| {}).await;
    let mut c = j.d.client().await;
    std::fs::write(j.mark("ok"), "").expect("ok");
    j.says(&["DONE"]);
    let r = c
        .call(
            "chat.subscribe",
            json!({ "chatId": chat.id, "afterSeq": 0 }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    j.d.tt.push(fin("third"));
    let r = j.answer_card(&mut c, &chat, "tryAgain").await;
    assert_eq!(r["result"], json!({}), "{r}");
    j.settled(&chat).await;
    over(&mut c, &chat.id).await;
    j.closes(&chat);
    let commit = word(&j.task_finished(&chat)["commit"]);
    even.commit(&commit, "commit");

    j.d.tt.push(say("hello"));
    let r = j.d.send(&mut c, &chat.id, "a second task").await;
    assert!(r.get("result").is_some(), "{r}");
    over(&mut c, &chat.id).await;
    assert_eq!(j.d.tt.remaining(), 0, "unused replies");
    assert_eq!(j.asked().len(), 1, "one completion call");
    j
}

/// An onboarding run that reads a file and proposes settings.
async fn an_onboarding(j: &J, even: &mut Even) {
    let dir = j.w.base.join("beside");
    std::fs::create_dir_all(&dir).expect("beside");
    std::fs::write(dir.join("README.md"), "# beside\n").expect("README.md");
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "c1"]);
    let settings = json!({ "test": [{ "name": "unit", "command": "echo unit" }] });
    j.d.tt.push_all([
        calls(&[rd("README.md")]),
        calls(&[call("propose_project_config", &settings)]),
    ]);
    let mut c = j.d.client().await;
    let folder = dir.display().to_string();
    let r = c
        .call("onboarding.start", json!({ "folder": folder }))
        .await;
    let chat = word(&r["result"]["chatId"]);
    even.chat(&chat, "onboarding");
    eventually_within(120, "the onboarding run ends", || {
        let log = j.d.log(&chat);
        log.iter().any(|r| r["type"] == "onboardingEnded")
    })
    .await;
    assert_eq!(j.d.tt.remaining(), 0, "unused replies");
}

/// A message under a low limit, for which only the token count is sent.
async fn a_count(even: &mut Even) -> (G, Vec<Req>) {
    let g = G::with("sent-count", with_config(LOW));
    even.folder(&g.w.base, "<count>");
    even.folder(g.d.home(), "<count home>");
    g.d.tt.push(Reply::fixture("synthetic-count-tokens-ok"));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    even.chat(&chat.id, "counted");
    let r = g.d.send(&mut c, &chat.id, "too big").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually_within(60, "the count", || !g.d.tt.requests().is_empty()).await;
    over(&mut c, &chat.id).await;
    let requests = g.d.tt.requests();
    assert!(g.d.tt.model_requests().is_empty(), "only the count is sent");
    (g, requests)
}

/// Every request and every action judge's input of the script, printed.
async fn script() -> String {
    let mut even = Even::default();
    let j = J::new("sent");
    even.folder(&j.w.base, "<world>");
    even.folder(j.d.home(), "<home>");
    let j = a_gated_chat(j, &mut even).await;
    an_onboarding(&j, &mut even).await;
    let (_count, counted) = a_count(&mut even).await;
    let requests = j.d.tt.requests();
    let is_off = |r: &&Req| r.body.get("cacheControl").is_some();
    let off: Vec<&Req> = requests.iter().chain(&counted).filter(is_off).collect();
    assert_eq!(off.len(), 1, "one request writes nothing to the cache");
    assert_eq!(off[0].raw, j.asked()[0].raw, "the completion judge's");
    let mut all: Vec<Value> = requests
        .iter()
        .chain(&counted)
        .map(|r| sent(&even, r))
        .collect();
    for input in j.auto.fj.inputs.lock().expect("inputs").iter() {
        let input = serde_json::to_string(input).expect("json");
        let input: Value = serde_json::from_str(&even.out(&input)).expect("still JSON");
        all.push(json!({ "actionJudge": input }));
    }
    serde_json::to_string_pretty(&all).expect("json") + "\n"
}

/// U2-59 (TM3, N5): the agent, both judges, the onboarding run and the token count are sent byte for byte what they were before; with `UI2_SENT_RECORD` set to a file's path, the run is written there instead.
#[tokio::test]
async fn u59_the_requests_as_before() {
    let now = script().await;
    if let Some(out) = std::env::var_os(RECORD) {
        std::fs::write(out, now).expect("write the recording");
        return;
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ui2_sent/gold.json");
    let gold = std::fs::read_to_string(file).expect("gold.json, recorded from before UI-2");
    assert_eq!(now, gold.replace("\r\n", "\n"));
}

/// U2-59: what the script sends is the same from one run to the next, so a difference from the recording is the code's.
#[tokio::test]
#[ignore = "runs the script twice more; for when the recording is made"]
async fn u59_the_script_repeats() {
    let first = script().await;
    assert_eq!(script().await, first);
}
