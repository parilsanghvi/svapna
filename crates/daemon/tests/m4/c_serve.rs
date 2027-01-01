//! How the methods are served (SV): T-M4-20, 21, 23, 24, 26, 27, 30, 31.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::Kind;

use crate::build::{Files, conflicts, nth, opens};
use crate::client::refusal;
use crate::fixtures::*;
use crate::h24::{Probe, World, always, clone_chat, hello_frame, one, run_with};
use crate::nodes::{PA, PB};
use crate::q_counts::{chat_no, opened_as, put_chat};
use crate::support::{Step, call, gate, say, turn};
use crate::w::{Opts, W, until};

const GRAPH: &str = "called memory.graph";

/// Every method of this PR with params that would be answered.
fn all_methods(live: &str) -> Vec<(&'static str, Value)> {
    let mut version = with_id(project(PA), A4);
    version["commit"] = json!(live);
    vec![
        ("getStatus", json!({})),
        ("scopes", json!({})),
        ("graph", project(PA)),
        ("node", with_id(project(PA), A4)),
        ("history", with_id(project(PA), A4)),
        ("version", version),
        ("deleted", project(PA)),
        ("outsideChange", json!({})),
        (
            "outsideFile",
            json!({ "live": { "kind": "at", "commit": live }, "path": "user/root.md" }),
        ),
    ]
}

/// The methods that change memory, preview a change, look into a checkout or read task records, with params that would be answered.
fn new_methods(live: &str) -> Vec<(&'static str, Value)> {
    let mut all = crate::n_saves::eleven(live, None, "ok", live, None);
    let shown = json!({ "live": { "kind": "at", "commit": live }, "checkId": "x" });
    all.extend([
        ("deletePreview", with_id(project(PA), A4)),
        ("restorePreview", with_id(project(PA), A4)),
        ("checkOutside", shown),
        (
            "checkCodeRefs",
            json!({ "projectId": PA, "commit": live, "checkId": "x" }),
        ),
        ("head", json!({ "projectId": PA })),
        ("counts", project(PA)),
        ("chatNotices", json!({ "chatId": chat_no(0) })),
    ]);
    all
}

fn frame(id: usize, method: &str, params: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": format!("memory.{method}"), "params": params })
}

/// What the probe got: the refusal of the connection and nothing else.
fn assert_refused(what: &str, out: &str) {
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first = first.unwrap_or_else(|| panic!("{what}: {out}"));
    let first: Value = serde_json::from_str(first).unwrap_or_else(|e| panic!("{what}: {e}: {out}"));
    assert_eq!(first["error"]["code"], -32004, "{what}: {out}");
    assert!(first["id"].is_null(), "{what}: {out}");
    for never in ["\"result\"", "memory.status", "-32700", "-32001", "-32011"] {
        assert!(!out.contains(never), "{what}: {never}: {out}");
    }
}

/// T-M4-20: no process of the agent's reaches a memory method, whatever it sends first.
#[tokio::test(flavor = "multi_thread")]
async fn t20_agent_processes_reach_no_method() {
    let world = World::new("m4-t20");
    let opts = Opts {
        clones: Some(world.svwt.clone()),
        ..Opts::default()
    };
    let w = W::on(trusted("probe", &mv()), &opts).await;
    let live = w.live();
    let objects = w.lab().hg(&["count-objects", "-v"]);
    let mut c = w.chat_client().await;
    let (chat, _, _) = clone_chat(w.d(), &mut c, &world).await;
    let mut a = w.client().await;
    let mut methods = all_methods(&live);
    methods.extend(new_methods(&live));
    methods.push(("cancelCheck", json!({ "checkId": "x" })));
    let mut hello_first = vec![hello_frame()];
    let numbered = methods.iter().enumerate();
    hello_first.extend(numbered.map(|(k, (name, params))| frame(k + 2, name, params)));
    let probe = |name: &str, frames: &[Value]| Probe::new(&world, w.d(), name, frames);
    let direct = probe("direct", &hello_first);
    let bare = probe("bare", &[frame(1, "graph", &project(PA))]);
    let garbage = probe("garbage", &[json!("x".repeat(60_000)), hello_frame()]);
    let nested = probe("nested", &hello_first);
    let left = probe("left", &hello_first);
    let commands = [
        direct.command(),
        bare.command(),
        garbage.command(),
        format!("bash -c \"{}\"", nested.command()),
        format!("{} > /dev/null 2>&1 & sleep 6", left.command()),
    ];
    let runs = commands.map(|command| one("run_shell", &json!({ "command": command })));
    w.tt.push_all(runs);
    w.tt.push(say("ok"));
    let before = w.steps.log().len();
    let working = tokio::spawn(async move {
        let mut answered = 0;
        for _ in 0..20 {
            a.ok("graph", project(PA)).await;
            answered += 1;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        answered
    });
    run_with(w.d(), &mut c, &chat, always("allowOnce")).await;
    assert_eq!(working.await.expect("the app's own reads"), 20);
    for (what, probe) in [
        ("hello then every method", &direct),
        ("no hello", &bare),
        ("garbage first", &garbage),
        ("a grandchild", &nested),
        ("left in the background", &left),
    ] {
        assert_refused(what, &probe.output());
    }
    let calls: Vec<String> = w.steps.log().split_off(before);
    let others = calls
        .iter()
        .filter(|step| step.starts_with("called ") && *step != GRAPH);
    assert_eq!(others.count(), 0, "{calls:?}");
    assert_eq!(calls.iter().filter(|step| *step == GRAPH).count(), 20);
    assert_eq!(w.live(), live);
    assert_eq!(w.lab().hg(&["count-objects", "-v"]), objects);
    w.stop().await;
}

/// T-M4-21: an agent that calls a tool of that name gets the unknown-tool error.
#[tokio::test(flavor = "multi_thread")]
async fn t21_no_such_tool() {
    let w = W::mv("tools").await;
    let live = w.live();
    let folder = chat_folder(w.lab());
    let mut c = w.chat_client().await;
    let chat = w.d().create(&mut c, &folder).await;
    let names = [
        "memory.create",
        "memory_create",
        "memory.acknowledge",
        "memory.graph",
    ];
    for name in names {
        w.tt.push(turn(&[call(name, &project(PA))], "STOP"));
        w.tt.push(say("ok"));
        let before = w.d().messages(&chat).len();
        w.d().run(&mut c, &chat, "go").await;
        let messages = w.d().messages(&chat).split_off(before);
        let text = json!(messages).to_string();
        assert!(text.contains("unknown tool"), "{name}: {text}");
        let list = text.split("the tools are ").nth(1).expect("the list");
        let list = list.split('"').next().expect("its end");
        assert!(!list.contains("memory."), "{name}: {list}");
        let tail = "run_shell, finish_task, propose_plan, memory_open and memory_applied";
        assert!(list.ends_with(tail), "{name}: {list}");
    }
    for request in w.tt.model_requests() {
        let declared = request.body["tools"].to_string();
        assert!(!declared.contains("memory."), "{declared}");
    }
    assert_eq!(w.live(), live);
    let called = w.steps.log();
    assert!(
        !called.iter().any(|step| step.starts_with("called ")),
        "{called:?}"
    );
    w.stop().await;
}

/// T-M4-23: a slow memory method holds up nothing else on its connection, a Stop included.
#[tokio::test(flavor = "multi_thread")]
async fn t23_a_slow_method_holds_up_nothing() {
    let w = W::mv("slow").await;
    let folder = chat_folder(w.lab());
    let mut c = w.chat_client().await;
    let chat = w.d().create(&mut c, &folder).await;
    let mut a = w.client().await;
    w.tt.push(say("never said").with_step(0, Step::Gate(gate())));
    a.say(&chat, "hello").await;
    until("the request", || !w.tt.model_requests().is_empty()).await;
    w.steps.hold(GRAPH);
    let held = a.send("memory.graph", project(PA)).await;
    w.steps.held(GRAPH, 1).await;
    let stop = a.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(stop.get("result").is_some(), "{stop}");
    let list = a.call("chat.list", json!({})).await;
    assert!(list.get("result").is_some(), "{list}");
    let answer = json!({ "chatId": chat, "askId": "none", "answer": "deny" });
    let answer = a.call("permission.answer", answer).await;
    assert!(answer.get("error").is_some(), "{answer}");
    until("the loop stops", || w.daemon().running_tasks() == 0).await;
    assert!(a.has(held).is_none());
    assert_eq!(w.steps.waiting(GRAPH), 1);
    w.steps.release_all();
    let graph = a.answer(held).await.line;
    assert!(graph.get("result").is_some(), "{graph}");
    w.stop().await;
}

/// T-M4-24: memory's answers come when they are ready, and the others in the order they were asked.
#[tokio::test(flavor = "multi_thread")]
async fn t24_order_of_answers() {
    let w = W::mv("order").await;
    let mut a = w.client().await;
    w.steps.hold(GRAPH);
    let first = a.send("memory.graph", project(PA)).await;
    w.steps.held(GRAPH, 1).await;
    w.steps.let_later(GRAPH);
    let other = a.ok("graph", project(PB)).await;
    assert_eq!(other["scope"], project(PB)["scope"]);
    assert_eq!(a.ok("node", with_id(user(), U1)).await["node"]["id"], U1);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok");
    assert!(a.has(first).is_none());
    w.steps.release_all();
    let graph = a.answer(first).await.line;
    assert_eq!(graph["result"]["scope"], project(PA)["scope"]);

    let mut plain = Vec::new();
    let mut memory = Vec::new();
    for k in 0..20 {
        let method = ["chat.list", "provider.hasKey", "no.such"][k % 3];
        plain.push(a.send(method, json!({ "provider": "gemini" })).await);
        if k % 5 == 0 {
            memory.push((a.send("memory.graph", project(PA)).await, PA));
            memory.push((a.send("memory.graph", project(PB)).await, PB));
        }
    }
    for (id, of) in &memory {
        let got = a.answer(*id).await.line;
        assert_eq!(got["result"]["scope"], project(of)["scope"]);
    }
    a.answer(*plain.last().expect("a request")).await;
    let ids: Vec<i64> = a
        .got()
        .iter()
        .filter_map(|got| got.line["id"].as_i64())
        .collect();
    let in_order: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| plain.contains(id))
        .collect();
    assert_eq!(in_order, plain);
    for (id, _) in &memory {
        assert_eq!(ids.iter().filter(|got| *got == id).count(), 1);
    }
    w.stop().await;
}

/// T-M4-26: eight run at once on a connection, the ninth is refused, and another connection isn't.
#[tokio::test(flavor = "multi_thread")]
async fn t26_eight_at_once() {
    let w = W::mv("eight").await;
    let mut a = w.client().await;
    let mut b = w.client().await;
    w.steps.hold(GRAPH);
    let mut held = Vec::new();
    for _ in 0..8 {
        held.push(a.send("memory.graph", project(PA)).await);
    }
    w.steps.held(GRAPH, 8).await;
    w.steps.let_later(GRAPH);
    for (method, params) in [("graph", project(PA)), ("getStatus", json!({}))] {
        let ninth = a.no(method, params).await;
        assert_eq!(ninth, json!({ "reason": "busy" }), "{method}");
    }
    assert_eq!(w.steps.count(GRAPH), 8, "the ninth never began");
    b.ok("graph", project(PA)).await;
    assert!(held.iter().all(|id| a.has(*id).is_none()));
    w.steps.let_one(GRAPH);
    until("one answer", || held.iter().any(|id| a.has(*id).is_some())).await;
    a.ok("graph", project(PA)).await;
    w.steps.release_all();
    for id in held {
        let got = a.answer(id).await.line;
        assert!(got.get("result").is_some(), "{got}");
    }
    w.stop().await;
}

/// A project of memories with these titles and this many links each.
fn wide(count: usize, open: usize, conflict: usize, title: impl Fn(usize) -> String) -> Files {
    let ids: Vec<String> = (0..count).map(|k| nth('a', k)).collect();
    let mut tree = Files::default();
    tree.root("user", []);
    tree.root("PA", ids.iter().take(open).map(String::as_str));
    for (k, id) in ids.iter().enumerate() {
        let after = |from: usize, n: usize| (from..from + n).map(|j| ids[j % count].as_str());
        let mut links = opens(after(open * (k + 1), open).filter(|to| to != id));
        links.extend(conflicts(after(k + 1, conflict)));
        let node = m("Wide", Kind::ProjectConvention, links);
        let node = svapna_memory::NodeFile {
            title: title(k),
            summary: "s".to_owned(),
            open_when: "w".to_owned(),
            body: String::new(),
            ..node
        };
        tree.add(&format!("PA/nodes/{id}"), node);
    }
    tree
}

/// T-M4-27: the largest honest answers arrive.
#[tokio::test(flavor = "multi_thread")]
async fn t27_the_largest_honest_answers() {
    let tree = wide(500, 10, 2, |k| format!("{}{k:03}", "\u{1f600}".repeat(77)));
    let w = W::holding("wide", &tree).await;
    let mut a = w.client().await;
    let id = a.send("memory.graph", project(PA)).await;
    let got = a.answer(id).await;
    assert_eq!(
        got.line["result"]["items"].as_array().map(Vec::len),
        Some(500)
    );
    assert!(
        got.bytes > 500 * 700 && got.bytes < 1 << 20,
        "{} bytes",
        got.bytes
    );

    let title = |k: usize| format!("{k:04}{}", "\u{1f600}".repeat(76));
    let mut new = tree.clone();
    for k in 0..1_000 {
        let node = m("New", Kind::ProjectConvention, Vec::new());
        let node = svapna_memory::NodeFile {
            title: title(k),
            ..node
        };
        new.add(&format!("PB/nodes/{}", nth('b', k)), node);
    }
    let mut changes = between(&tree, &new);
    for k in 0..100 {
        let name = format!("{k:03}{}", "y".repeat(1_021));
        changes.push(put_raw(&name, b"text\n"));
    }
    outside_with(w.lab(), w.head(), changes);
    let id = a.send("memory.outsideChange", json!({})).await;
    let got = a.answer(id).await;
    let result = &got.line["result"];
    let files = result["files"].as_array().expect("files");
    assert_eq!(files.len(), 1_000, "{}", result["more"]);
    let titled = files.iter().filter(|file| file["title"].is_string());
    assert_eq!(titled.count(), 1_000);
    let unexpected = result["unexpected"].as_array().expect("unexpected");
    assert_eq!(unexpected.len(), 100);
    assert!(
        unexpected
            .iter()
            .all(|u| u["path"].as_str().map(str::len) == Some(1_024))
    );
    assert!(
        got.bytes > 500_000 && got.bytes < 1 << 20,
        "{} bytes",
        got.bytes
    );
    w.stop().await;
}

/// T-M4-27: 4 MiB goes out whole and one byte more is svapna's own failure, with the connection left as it was.
#[tokio::test(flavor = "multi_thread")]
async fn t27_four_mebibytes() {
    const MAX: usize = 4_194_304;
    let project_no = |k: usize| format!("{k:08x}-1b7d-4e8a-9c0f-5d6e7f8a9b0c");
    let mut tree = Files::default();
    tree.root("user", []);
    for k in 0..999 {
        tree.root(&project_no(k), []);
    }
    let w = W::holding("four-mebibytes", &tree).await;
    let records = w.lab().home.join("projects");
    let folder_of = |k: usize, length: usize| {
        let record = json!({
            "v": 1, "projectId": project_no(k), "rootCommits": [],
            "lastKnownPath": "x".repeat(length), "createdAt": "2026-12-18T09:00:00Z",
        });
        let file = records.join(format!("{}.json", project_no(k)));
        crate::h::put(&file, record.to_string());
    };
    for k in 0..999 {
        folder_of(k, 4_000);
    }
    let mut a = w.client().await;
    for _ in 0..10 {
        a.ok("getStatus", json!({})).await;
    }
    let scopes = async |a: &mut crate::client::C| {
        let id = a.send("memory.scopes", json!({})).await;
        assert!((10..100).contains(&id), "an id of two figures");
        a.answer(id).await
    };
    let first = scopes(&mut a).await;
    assert!(first.line.get("result").is_some(), "{}", first.line);
    let left = MAX - (first.bytes - 1);
    folder_of(0, 4_000 + left);
    let whole = scopes(&mut a).await;
    assert_eq!(whole.bytes - 1, MAX);
    assert_eq!(
        whole.line["result"]["scopes"].as_array().map(Vec::len),
        Some(1_000)
    );
    folder_of(0, 4_001 + left);
    let refused = scopes(&mut a).await.line;
    assert_eq!(
        refused["error"],
        json!({ "code": -32603, "message": "Internal error" })
    );
    a.ok("graph", user()).await;
    w.stop().await;
}

/// T-M4-30: a connection's reads end with it, each before the next thing it would read.
#[tokio::test(flavor = "multi_thread")]
async fn t30_a_closed_connection() {
    let mut tree = mv();
    for k in 0..20 {
        tree.old_tomb(&format!("PA/tombstones/{}", nth('d', k)));
    }
    let lab = trusted("closed", &tree);
    put_chat(
        &lab.home,
        &chat_no(0),
        PA,
        &[opened_as("t-1", "held", None)],
    );
    let spy = lab.spy();
    let opts = Opts {
        git: Some(spy.located()),
        ..Opts::default()
    };
    let w = W::on(lab, &opts).await;
    let at = |id: &str| {
        w.lab()
            .id_at(w.head(), &path(&format!("PA/tombstones/{id}")))
    };
    let held = spy.hold(at(&nth('d', 5)));
    let mut a = w.client().await;
    let mut b = w.client().await;
    a.send("memory.deleted", project(PA)).await;
    held.wait();
    spy.forget();
    drop(a);
    tokio::time::sleep(Duration::from_millis(500)).await;
    held.release();
    w.steps.seen("ended memory.deleted cancelled", 1).await;
    let asked = spy.asks();
    let next = at(&nth('d', 7)).to_string();
    assert!(
        !asked.iter().any(|ask| ask.id.contains(&next)),
        "it read on"
    );
    let all = b.ok("deleted", project(PA)).await;
    assert_eq!(all["items"].as_array().map(Vec::len), Some(21));

    let mut ends = Vec::new();
    let now = w.head();
    let mut methods = all_methods(&now.to_string());
    methods.extend(new_methods(&now.to_string()));
    for (method, params) in methods.clone() {
        let mut a = w.client().await;
        let step = format!("called memory.{method}");
        w.steps.hold(&step);
        a.send(&format!("memory.{method}"), params).await;
        w.steps.held(&step, 1).await;
        drop(a);
        tokio::time::sleep(Duration::from_millis(500)).await;
        w.steps.release_all();
        let of_it = format!("ended memory.{method} ");
        let all = || {
            let log = w.steps.log().into_iter();
            log.filter(|s| s.starts_with(&of_it)).collect::<Vec<_>>()
        };
        let before = usize::from(method == "deleted") * 2;
        until("its end", || all().len() > before).await;
        ends.extend(all().pop());
    }
    let cancelled = methods.iter();
    let cancelled = cancelled.map(|(m, _)| format!("ended memory.{m} cancelled"));
    assert_eq!(ends, cancelled.collect::<Vec<_>>());
    assert_eq!(w.live(), now.to_string(), "none of them changed anything");
    w.stop().await;
}

/// T-M4-31: every `more` is a number, but in the two answers whose list ends with a flag.
#[tokio::test(flavor = "multi_thread")]
async fn t31_more_is_a_number() {
    let w = W::mv("more").await;
    let mut a = w.client().await;
    let scopes = a.ok("scopes", json!({})).await;
    assert_eq!(scopes["more"], json!(0));
    let node = a.ok("node", with_id(user(), U1)).await;
    assert_eq!(node["linkedFromMore"], json!(0));
    let history = a.ok("history", with_id(project(PA), A4)).await;
    assert_eq!(history["more"], json!(false));
    let deleted = a.ok("deleted", project(PA)).await;
    assert_eq!(deleted["more"], json!(false));
    let chat = a.chat(&chat_folder(w.lab())).await;
    let notices = a.ok("chatNotices", json!({ "chatId": chat })).await;
    assert_eq!(notices["more"], json!(0));
    let counts = a.ok("counts", project(PA)).await;
    assert!(counts.get("more").is_none(), "it leaves nothing out");
    let new = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.pinned = true));
    w.outside(&mv(), &new);
    let change = a.ok("outsideChange", json!({})).await;
    assert_eq!(change["more"], json!(0));
    assert_eq!(change["unexpectedMore"], json!(0));
    w.stop().await;
}

/// T-M4-28: `starting` is waited for up to the read's own limit, and `getStatus` waits for nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t28_t48_reads_while_starting() {
    let opts = Opts::default();
    opts.steps.hold("repo FirstRecorded");
    let w = W::starting(fresh("starting"), &opts);
    let mut a = w.client().await;
    let mut b = w.client().await;
    w.steps.held("repo FirstRecorded", 1).await;
    let begun = Instant::now();
    let slow = b.send("memory.outsideChange", json!({})).await;
    let mut sent = Vec::new();
    for (name, params) in all_methods(&"0".repeat(64)) {
        if name != "getStatus" && name != "outsideChange" {
            sent.push((name, a.send(&format!("memory.{name}"), params).await));
        }
    }
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "starting");
    assert!(begun.elapsed() < Duration::from_secs(5));
    for (name, id) in sent {
        let got = a.answer(id).await;
        assert_eq!(
            refusal(&got.line),
            json!({ "reason": "notReady" }),
            "{name}"
        );
        let took = got.at - begun;
        assert!(took >= Duration::from_millis(9_980), "{name}: {took:?}");
        assert!(took < Duration::from_secs(15), "{name}: {took:?}");
    }
    let got = b.answer(slow).await;
    assert_eq!(refusal(&got.line), json!({ "reason": "notReady" }));
    assert!(got.at - begun >= Duration::from_millis(19_980));
    let late = a.send("memory.scopes", json!({})).await;
    let outside = a.send("memory.outsideChange", json!({})).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(a.has(late).is_none() && a.has(outside).is_none());
    w.steps.release_all();
    let scopes = a.answer(late).await.line;
    assert_eq!(
        scopes["result"]["scopes"].as_array().map(Vec::len),
        Some(1),
        "{scopes}"
    );
    let refused = refusal(&a.answer(outside).await.line);
    assert_eq!(
        (&refused["reason"], &refused["status"]["state"]),
        (&json!("notHeld"), &json!("ok"))
    );
    w.stop().await;
}
